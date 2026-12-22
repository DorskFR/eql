use super::data::HarvestView;
use sqlx::{types::Json as SqlJson, PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

/// One row per (character, kind): the companion app rewrites the whole file on
/// every change, so older copies are strictly redundant.
pub async fn upsert(
    tx: &mut Transaction<'_, Postgres>,
    character_id: i64,
    kind: &str,
    captured_at: OffsetDateTime,
    doc: &serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into harvest_docs (character_id, kind, captured_at, doc) values ($1, $2, $3, $4) \
         on conflict (character_id, kind) do update set captured_at = excluded.captured_at, \
             doc = excluded.doc, created_at = now()",
    )
    .bind(character_id)
    .bind(kind)
    .bind(captured_at)
    .bind(SqlJson(doc))
    .execute(&mut **tx)
    .await
    .map(drop)
}

pub async fn latest(
    pool: &PgPool,
    server: &str,
    name: &str,
    kind: &str,
) -> Result<Option<HarvestView>, sqlx::Error> {
    let row = sqlx::query(
        "select c.name, c.server, h.kind, h.captured_at, h.doc \
         from harvest_docs h \
         join characters c on c.id = h.character_id \
         where lower(c.server) = lower($1) and lower(c.name) = lower($2) and h.kind = $3",
    )
    .bind(server)
    .bind(name)
    .bind(kind)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };

    let doc: SqlJson<serde_json::Value> = row.try_get("doc")?;
    Ok(Some(HarvestView {
        character: row.try_get("name")?,
        server: row.try_get("server")?,
        kind: row.try_get("kind")?,
        captured_at: row.try_get("captured_at")?,
        doc: doc.0,
    }))
}
