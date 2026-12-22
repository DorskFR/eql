use super::{
    data::{BisSlot, InventoryEntryView, InventoryView, Snapshot, StatsView, UploadAccepted},
    resource,
};
use crate::{
    bis, characters,
    error::AppError,
    itemdump,
    items::{
        self,
        data::ItemRecord,
        resource::fold_name,
        service::{item_from_dump, name_candidates, resolve_item},
    },
    page::captured_at,
    stats::{self, derive_gear_stats, is_equipped_location},
    wiki::ItemStats,
};
use eql_core::{api::InventoryUpload, inventory::InventoryEntry};
use sqlx::PgPool;
use time::OffsetDateTime;

pub async fn store(
    pool: &PgPool,
    now: OffsetDateTime,
    upload: InventoryUpload,
) -> Result<UploadAccepted, AppError> {
    characters::service::check_identity(&upload.character, &upload.server)?;
    if upload.entries.is_empty() {
        return Err(AppError::EmptyEntries);
    }
    let captured_at = captured_at(upload.captured_at, now)?;

    let mut tx = pool.begin().await?;
    let character_id =
        characters::resource::upsert(&mut tx, &upload.character, &upload.server).await?;
    let snapshot_id = resource::insert(
        &mut tx,
        character_id,
        captured_at,
        &upload.entries,
        upload.raw.as_deref(),
    )
    .await?;
    characters::resource::attribute_snapshots(&mut tx, character_id).await?;
    tx.commit().await?;

    tracing::info!(
        character = %upload.character,
        server = %upload.server,
        entries = upload.entries.len(),
        snapshot_id,
        "stored inventory snapshot"
    );
    Ok(UploadAccepted {
        character_id,
        snapshot_id,
        entries: upload.entries.len(),
        captured_at,
    })
}

async fn snapshot(
    pool: &PgPool,
    server: &str,
    name: &str,
    loadout: Option<&str>,
) -> Result<Snapshot, AppError> {
    resource::latest(pool, server, name, loadout)
        .await?
        .ok_or(AppError::NotFound)
}

pub async fn latest(
    pool: &PgPool,
    server: &str,
    name: &str,
    loadout: Option<&str>,
) -> Result<InventoryView, AppError> {
    let snapshot = snapshot(pool, server, name, loadout).await?;
    Ok(InventoryView {
        character: snapshot.character,
        server: snapshot.server,
        captured_at: snapshot.captured_at,
        loadout: snapshot.loadout,
        classes: snapshot.classes,
        entries: join_items(pool, snapshot.entries).await?,
    })
}

async fn join_items(
    pool: &PgPool,
    entries: Vec<InventoryEntry>,
) -> Result<Vec<InventoryEntryView>, sqlx::Error> {
    let mut names: Vec<String> = entries
        .iter()
        .filter(|entry| !entry.is_empty_slot())
        .flat_map(|entry| {
            name_candidates(&entry.name)
                .into_iter()
                .map(|(candidate, _)| candidate)
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut found = items::service::by_name(pool, &names).await?;
    let misses: Vec<String> = names
        .iter()
        .filter(|name| !found.contains_key(&fold_name(name)))
        .cloned()
        .collect();
    for (base, item) in items::service::by_variant(pool, &misses).await? {
        found.entry(base).or_insert(item);
    }

    let mut views: Vec<InventoryEntryView> = entries
        .into_iter()
        .map(|entry| {
            let (mut item, upgrade) = resolve_item(&found, &entry.name);
            if let (Some(item), Some(tier)) = (item.as_mut(), upgrade) {
                if !item.from_dump {
                    crate::upgrade::apply_upgrade(&mut item.stats, tier);
                }
            }
            InventoryEntryView {
                item,
                upgrade,
                entry,
            }
        })
        .collect();
    fill_dump_icons(pool, &mut views).await?;
    Ok(views)
}

fn wants_dump_icon(view: &InventoryEntryView) -> bool {
    !view.entry.is_empty_slot()
        && view.item.as_ref().is_none_or(|item| {
            item.stats
                .get("icon")
                .is_none_or(serde_json::Value::is_null)
        })
}

async fn fill_dump_icons(
    pool: &PgPool,
    views: &mut [InventoryEntryView],
) -> Result<(), sqlx::Error> {
    let mut keys: Vec<String> = views
        .iter()
        .filter(|view| wants_dump_icon(view))
        .flat_map(|view| {
            name_candidates(&view.entry.name)
                .into_iter()
                .map(|(candidate, _)| itemdump::name_key(&candidate))
        })
        .collect();
    keys.sort_unstable();
    keys.dedup();

    let dump = itemdump::lookup(pool, &keys).await?;
    if dump.is_empty() {
        return Ok(());
    }
    for view in views.iter_mut().filter(|view| wants_dump_icon(view)) {
        let found = name_candidates(&view.entry.name)
            .into_iter()
            .find_map(|(candidate, level)| {
                dump.get(&itemdump::name_key(&candidate))
                    .map(|found| (found, level))
            });
        let Some((found, level)) = found else {
            continue;
        };
        match view.item.as_mut() {
            Some(item) => {
                if let Some(stats) = item.stats.as_object_mut() {
                    stats.insert("icon".into(), found.icon.into());
                }
            }
            None => {
                view.item = Some(item_from_dump(found));
                view.upgrade = level;
            }
        }
    }
    Ok(())
}

pub async fn stats(
    pool: &PgPool,
    server: &str,
    name: &str,
    loadout: Option<&str>,
) -> Result<StatsView, AppError> {
    let snapshot = snapshot(pool, server, name, loadout).await?;
    let views = join_items(pool, snapshot.entries).await?;

    let pairs: Vec<(InventoryEntry, Option<ItemStats>)> = views
        .iter()
        .map(|view| {
            let stats = view
                .item
                .as_ref()
                .filter(|item| !item.from_dump)
                .and_then(|item| serde_json::from_value(item.stats.clone()).ok());
            (view.entry.clone(), stats)
        })
        .collect();

    let base = snapshot.race.as_deref().and_then(|race| {
        stats::base_attributes(race, snapshot.classes.first().map(String::as_str))
    });

    let gear = derive_gear_stats(&pairs);
    let vitals = match (base.as_ref(), snapshot.level) {
        (Some(base), Some(level)) => stats::estimate_vitals(
            &snapshot.classes,
            level,
            base.sta + gear.sta,
            base.intelligence + gear.intelligence,
            base.wis + gear.wis,
        ),
        _ => None,
    };

    Ok(StatsView {
        character: snapshot.character,
        server: snapshot.server,
        captured_at: snapshot.captured_at,
        loadout: snapshot.loadout,
        classes: snapshot.classes,
        race: snapshot.race,
        base,
        level: snapshot.level,
        vitals,
        stats: gear,
        equipped: views
            .into_iter()
            .filter(|view| {
                !view.entry.is_empty_slot() && is_equipped_location(&view.entry.location)
            })
            .collect(),
    })
}

const BIS_LIMIT: usize = 6;

pub async fn best_in_slot(
    pool: &PgPool,
    server: &str,
    name: &str,
    loadout: Option<&str>,
) -> Result<Vec<BisSlot>, AppError> {
    let snapshot = snapshot(pool, server, name, loadout).await?;
    let items: Vec<(ItemRecord, ItemStats)> = items::resource::equippable(pool)
        .await?
        .into_iter()
        .filter_map(|record| {
            let stats: ItemStats = serde_json::from_value(record.stats.clone()).ok()?;
            Some((record, stats))
        })
        .filter(|(_, stats)| {
            !stats.temporary
                && bis::in_classic_era(stats.era.as_deref())
                && (snapshot.classes.is_empty()
                    || bis::usable_by(&stats.classes, &snapshot.classes))
                && bis::level_ok(stats.required_level, snapshot.level)
        })
        .collect();
    let slots = bis::SLOTS
        .iter()
        .map(|(label, tokens)| {
            let mut matching: Vec<&(ItemRecord, ItemStats)> = items
                .iter()
                .filter(|(_, stats)| bis::fits_slot(&stats.slots, tokens))
                .collect();
            matching
                .sort_by_key(|(_, stats)| std::cmp::Reverse(bis::rank(stats, *label == "Primary")));
            BisSlot {
                slot: (*label).to_string(),
                candidates: matching
                    .into_iter()
                    .take(BIS_LIMIT)
                    .map(|(record, _)| record.clone())
                    .collect(),
            }
        })
        .collect();
    Ok(slots)
}
