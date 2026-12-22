use super::{
    data::ItemRecord,
    resource::{self, fold_name},
};
use crate::{error::AppError, itemdump::DumpIcon, wiki::ItemStats};
use sqlx::PgPool;
use std::collections::HashMap;
use time::OffsetDateTime;

/// A real name carries at most an upgrade, a `*` and a disambiguation.
pub const MAX_PEELS: usize = 4;
pub const MAX_ITEM_KEY_BYTES: usize = 200;

/// The server decorates names ("Bronze Helm +5"); the wiki knows only base names.
pub fn upgrade_suffix(name: &str) -> Option<(&str, u32)> {
    let (base, level) = name.rsplit_once(" +")?;
    if base.is_empty() || level.is_empty() || !level.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((base, level.parse().ok()?))
}

pub fn peel_decoration(name: &str) -> Option<(String, Option<u32>)> {
    if let Some((base, level)) = upgrade_suffix(name) {
        return Some((base.to_string(), Some(level)));
    }
    if let Some(base) = name.strip_suffix('*') {
        let base = base.trim_end();
        if !base.is_empty() {
            return Some((base.to_string(), None));
        }
    }
    if name.ends_with(')') {
        if let Some((base, _)) = name.rsplit_once(" (") {
            if !base.is_empty() {
                return Some((base.to_string(), None));
            }
        }
    }
    None
}

pub fn name_candidates(name: &str) -> Vec<(String, Option<u32>)> {
    let mut candidates = vec![(name.to_lowercase(), None)];
    for _ in 0..MAX_PEELS {
        let (last, tier) = candidates.last().unwrap();
        let Some((base, level)) = peel_decoration(last) else {
            break;
        };
        let level = level.or(*tier);
        candidates.push((base, level));
    }
    candidates
}

pub fn resolve_item(
    items: &HashMap<String, ItemRecord>,
    name: &str,
) -> (Option<ItemRecord>, Option<u32>) {
    for (candidate, level) in name_candidates(name) {
        if let Some(item) = items.get(&fold_name(&candidate)) {
            return (Some(item.clone()), level);
        }
    }
    (None, None)
}

/// Stands up a record with no `items` row behind it: the dump knows a name and
/// an icon and nothing else, so `from_dump` keeps it out of the stat totals.
pub fn item_from_dump(found: &DumpIcon) -> ItemRecord {
    let stats = ItemStats {
        name: found.name.clone(),
        icon: Some(found.icon.into()),
        ..Default::default()
    };
    ItemRecord {
        id: 0,
        game_id: Some(found.game_id),
        name: found.name.clone(),
        stats: serde_json::to_value(stats).expect("item stats serialise to json"),
        scraped_at: OffsetDateTime::UNIX_EPOCH,
        from_dump: true,
        upgrade: None,
    }
}

/// The items of these names, keyed by folded name.
pub async fn by_name(
    pool: &PgPool,
    names: &[String],
) -> Result<HashMap<String, ItemRecord>, sqlx::Error> {
    if names.is_empty() {
        return Ok(HashMap::new());
    }
    let folded: Vec<String> = names.iter().map(|name| fold_name(name)).collect();
    let mut map = HashMap::new();
    for item in resource::named(pool, &folded).await? {
        map.entry(fold_name(&item.name)).or_insert(item);
    }
    Ok(map)
}

/// Some wiki pages carry a disambiguation suffix the in-game name lacks:
/// "The Tenderizer" only exists as "The Tenderizer (Weapon)". Keyed by the
/// base name; equippable variants win, then the shortest page name.
pub async fn by_variant(
    pool: &PgPool,
    names: &[String],
) -> Result<HashMap<String, ItemRecord>, sqlx::Error> {
    if names.is_empty() {
        return Ok(HashMap::new());
    }
    let folded: Vec<String> = names.iter().map(|name| fold_name(name)).collect();
    let equippable = |item: &ItemRecord| {
        item.stats
            .get("slots")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|slots| !slots.is_empty())
    };
    let mut map: HashMap<String, ItemRecord> = HashMap::new();
    for item in resource::disambiguated(pool, &folded).await? {
        let folded = fold_name(&item.name);
        let Some((base, _)) = folded.rsplit_once(" (") else {
            continue;
        };
        let wins = |challenger: &ItemRecord, holder: &ItemRecord| {
            (
                equippable(challenger),
                std::cmp::Reverse(challenger.name.len()),
            ) > (equippable(holder), std::cmp::Reverse(holder.name.len()))
        };
        if map.get(base).is_none_or(|holder| wins(&item, holder)) {
            map.insert(base.to_string(), item);
        }
    }
    Ok(map)
}

pub async fn search(pool: &PgPool, query: &str) -> Result<Vec<ItemRecord>, AppError> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Ok(Vec::new());
    }
    Ok(resource::search(pool, &needle).await?)
}

pub async fn get(pool: &PgPool, key: &str) -> Result<ItemRecord, AppError> {
    if key.len() > MAX_ITEM_KEY_BYTES {
        return Err(AppError::NotFound);
    }
    if let Some(item) = resource::by_name_or_id(pool, key, key.parse().ok()).await? {
        return Ok(item);
    }
    for (candidate, tier) in name_candidates(key) {
        let folded = fold_name(&candidate);
        let names = std::slice::from_ref(&candidate);
        let item = match by_name(pool, names).await?.remove(&folded) {
            Some(item) => Some(item),
            None => by_variant(pool, names).await?.remove(&folded),
        };
        if let Some(mut item) = item {
            if let Some(tier) = tier {
                crate::upgrade::apply_upgrade(&mut item.stats, tier);
                item.upgrade = Some(tier);
            }
            return Ok(item);
        }
    }
    Err(AppError::NotFound)
}
