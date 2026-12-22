use super::data::{FightMeta, FightView};
use sqlx::{types::Json as SqlJson, PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

/// Fights are history: rows accumulate, and a fight the server already has is
/// a no-op on `(character_id, start_wall)`. The number of rows added.
pub async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    character_id: i64,
    meta: &FightMeta,
    started_at: OffsetDateTime,
    fight: &serde_json::Value,
) -> Result<u64, sqlx::Error> {
    sqlx::query(
        "insert into fights (character_id, start_wall, started_at, zone, span, active_secs, \
             dmg_out, dmg_in, heal_out, kills, deaths, enemies, fight) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) \
         on conflict (character_id, start_wall) do nothing",
    )
    .bind(character_id)
    .bind(meta.start_wall)
    .bind(started_at)
    .bind(meta.zone.as_deref())
    .bind(meta.span)
    .bind(meta.active_secs)
    .bind(meta.dmg_out_you)
    .bind(meta.dmg_in_you)
    .bind(meta.heal_out)
    .bind(meta.kills)
    .bind(meta.deaths)
    .bind(&meta.enemies)
    .bind(SqlJson(fight))
    .execute(&mut **tx)
    .await
    .map(|done| done.rows_affected())
}

pub async fn page(
    pool: &PgPool,
    server: &str,
    name: &str,
    before: Option<OffsetDateTime>,
    limit: i64,
) -> Result<Vec<FightView>, sqlx::Error> {
    let rows = sqlx::query(
        "select f.id, f.started_at, f.start_wall, f.fight \
         from fights f \
         join characters c on c.id = f.character_id \
         where lower(c.server) = lower($1) and lower(c.name) = lower($2) \
           and ($3::timestamptz is null or f.started_at < $3) \
         order by f.started_at desc, f.id desc \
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
            let fight: SqlJson<serde_json::Value> = row.try_get("fight")?;
            Ok(FightView {
                id: row.try_get("id")?,
                started_at: row.try_get("started_at")?,
                start_wall: row.try_get("start_wall")?,
                fight: fight.0,
            })
        })
        .collect()
}
