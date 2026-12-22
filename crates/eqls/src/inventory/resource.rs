use super::data::Snapshot;
use eql_core::inventory::InventoryEntry;
use sqlx::{types::Json as SqlJson, PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

pub async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    character_id: i64,
    captured_at: OffsetDateTime,
    entries: &[InventoryEntry],
    raw: Option<&str>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "insert into inventory_snapshots (character_id, captured_at, entries, raw) \
         values ($1, $2, $3, $4) returning id",
    )
    .bind(character_id)
    .bind(captured_at)
    .bind(SqlJson(entries))
    .bind(raw)
    .fetch_one(&mut **tx)
    .await
}

pub async fn latest(
    pool: &PgPool,
    server: &str,
    name: &str,
    loadout: Option<&str>,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let row = sqlx::query(
        "select c.name, c.server, c.race, coalesce(l.level, c.level) as level, \
                s.captured_at, s.entries, l.class_key, l.classes \
         from characters c \
         join inventory_snapshots s on s.character_id = c.id \
         left join character_loadouts l on l.id = s.loadout_id \
         where lower(c.server) = lower($1) and lower(c.name) = lower($2) \
           and ($3::text is null or l.class_key = $3) \
         order by s.captured_at desc, s.id desc \
         limit 1",
    )
    .bind(server)
    .bind(name)
    .bind(loadout)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };

    let entries: SqlJson<Vec<InventoryEntry>> = row.try_get("entries")?;
    Ok(Some(Snapshot {
        character: row.try_get("name")?,
        server: row.try_get("server")?,
        captured_at: row.try_get("captured_at")?,
        entries: entries.0,
        loadout: row.try_get("class_key")?,
        classes: row
            .try_get::<Option<Vec<String>>, _>("classes")?
            .unwrap_or_default(),
        race: row.try_get("race")?,
        level: row.try_get::<Option<i32>, _>("level")?.map(i64::from),
    }))
}
