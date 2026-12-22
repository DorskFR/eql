use super::data::ItemRecord;
use sqlx::{postgres::PgRow, types::Json as SqlJson, PgPool, Row};

fn item_from_row(row: &PgRow) -> Result<ItemRecord, sqlx::Error> {
    let stats: SqlJson<serde_json::Value> = row.try_get("stats")?;
    Ok(ItemRecord {
        id: row.try_get("id")?,
        game_id: row.try_get("game_id")?,
        name: row.try_get("name")?,
        stats: stats.0,
        scraped_at: row.try_get("scraped_at")?,
        from_dump: false,
        upgrade: None,
    })
}

fn records(rows: &[PgRow]) -> Result<Vec<ItemRecord>, sqlx::Error> {
    rows.iter().map(item_from_row).collect()
}

/// Apostrophe variants differ between the dumps and the wiki page titles
/// ("Djarn's Amethyst Ring" vs "Djarns Amethyst Ring"), so the join folds
/// them away on both sides. `SQL_FOLD` must strip the same characters.
pub fn fold_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '`' | '\u{2019}'))
        .collect()
}

const SQL_FOLD: &str = "translate(lower(name), e'\\'`\\u2019', '')";

/// Wiki item pages carry no in-game item id, so the join is by folded name.
pub async fn named(pool: &PgPool, folded: &[String]) -> Result<Vec<ItemRecord>, sqlx::Error> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select id, game_id, name, stats, scraped_at from items where {SQL_FOLD} = any($1)"
    )))
    .bind(folded)
    .fetch_all(pool)
    .await?;
    records(&rows)
}

/// Pages named `<name> (…)` for any of the folded names.
pub async fn disambiguated(
    pool: &PgPool,
    folded: &[String],
) -> Result<Vec<ItemRecord>, sqlx::Error> {
    let patterns: Vec<String> = folded
        .iter()
        .map(|name| format!("{} (%", like_escape(name)))
        .collect();
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select id, game_id, name, stats, scraped_at from items where {SQL_FOLD} like any($1)"
    )))
    .bind(&patterns)
    .fetch_all(pool)
    .await?;
    records(&rows)
}

fn like_escape(name: &str) -> String {
    name.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub async fn by_name_or_id(
    pool: &PgPool,
    key: &str,
    id: Option<i64>,
) -> Result<Option<ItemRecord>, sqlx::Error> {
    sqlx::query(
        "select id, game_id, name, stats, scraped_at from items \
         where lower(name) = lower($1) or id = $2 or game_id = $2 limit 1",
    )
    .bind(key)
    .bind(id)
    .fetch_optional(pool)
    .await?
    .as_ref()
    .map(item_from_row)
    .transpose()
}

pub async fn search(pool: &PgPool, needle: &str) -> Result<Vec<ItemRecord>, sqlx::Error> {
    let rows = sqlx::query(
        "select id, game_id, name, stats, scraped_at from items \
         where lower(name) like '%' || $1 || '%' \
         order by position($1 in lower(name)), length(name), name limit 20",
    )
    .bind(needle)
    .fetch_all(pool)
    .await?;
    records(&rows)
}

/// Every item that fits some slot; a row that cannot be read is left out.
pub async fn equippable(pool: &PgPool) -> Result<Vec<ItemRecord>, sqlx::Error> {
    let rows = sqlx::query(
        "select id, game_id, name, stats, scraped_at from items \
         where jsonb_array_length(stats->'slots') > 0",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .filter_map(|row| item_from_row(row).ok())
        .collect())
}
