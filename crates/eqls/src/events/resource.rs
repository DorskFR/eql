use super::data::EventView;
use sqlx::{types::Json as SqlJson, PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

/// One entry per event in each list.
pub async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    character_id: i64,
    ats: &[OffsetDateTime],
    kinds: &[String],
    payloads: &[serde_json::Value],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into log_events (character_id, at, kind, payload) \
         select $1, * from unnest($2::timestamptz[], $3::text[], $4::jsonb[])",
    )
    .bind(character_id)
    .bind(ats)
    .bind(kinds)
    .bind(payloads)
    .execute(&mut **tx)
    .await
    .map(drop)
}

pub async fn page(
    pool: &PgPool,
    server: &str,
    name: &str,
    before: Option<OffsetDateTime>,
    limit: i64,
) -> Result<Vec<EventView>, sqlx::Error> {
    let rows = sqlx::query(
        "select e.id, e.at, e.kind, e.payload \
         from log_events e \
         join characters c on c.id = e.character_id \
         where lower(c.server) = lower($1) and lower(c.name) = lower($2) \
           and ($3::timestamptz is null or e.at < $3) \
         order by e.at desc, e.id desc \
         limit $4",
    )
    .bind(server)
    .bind(name)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|row| {
            let payload: SqlJson<serde_json::Value> = row.try_get("payload")?;
            Ok(EventView {
                id: row.try_get("id")?,
                at: row.try_get("at")?,
                kind: row.try_get("kind")?,
                payload: payload.0,
            })
        })
        .collect()
}
