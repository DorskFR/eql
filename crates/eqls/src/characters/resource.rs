use super::data::{CharacterSummary, CharacterView, Identity, LoadoutView, Sighting};
use sqlx::{PgPool, Postgres, Row, Transaction};

pub async fn upsert(
    tx: &mut Transaction<'_, Postgres>,
    name: &str,
    server: &str,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "insert into characters (name, server) values ($1, $2) \
         on conflict (name, server) do update set name = excluded.name \
         returning id",
    )
    .bind(name.trim())
    .bind(server.trim())
    .fetch_one(&mut **tx)
    .await
}

/// A batch can replay an old `/who`: the row refuses to go backwards.
pub async fn update_identity(
    tx: &mut Transaction<'_, Postgres>,
    character_id: i64,
    who: &Identity,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update characters set level = $2, classes = $3, race = $4, identity_at = $5 \
         where id = $1 and (identity_at is null or identity_at <= $5)",
    )
    .bind(character_id)
    .bind(who.level)
    .bind(&who.classes)
    .bind(&who.race)
    .bind(who.at)
    .execute(&mut **tx)
    .await
    .map(drop)
}

/// Class order is however the game printed it, so identity is the sorted set.
pub async fn record_loadout(
    tx: &mut Transaction<'_, Postgres>,
    character_id: i64,
    who: &Sighting,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into character_loadouts \
             (character_id, classes, level, first_seen_at, last_seen_at) \
         values ($1, $2, $3, $4, $4) \
         on conflict (character_id, class_key) do update set \
             classes = case when excluded.last_seen_at >= character_loadouts.last_seen_at \
                            then excluded.classes else character_loadouts.classes end, \
             level = case when excluded.last_seen_at >= character_loadouts.last_seen_at \
                          then excluded.level else character_loadouts.level end, \
             first_seen_at = least(character_loadouts.first_seen_at, excluded.first_seen_at), \
             last_seen_at = greatest(character_loadouts.last_seen_at, excluded.last_seen_at)",
    )
    .bind(character_id)
    .bind(&who.classes)
    .bind(who.level)
    .bind(who.at)
    .execute(&mut **tx)
    .await
    .map(drop)
}

/// Snapshots and `/who` rows arrive on independent schedules, so attribution is
/// redone for the whole character whenever either side gains a row.
pub async fn attribute_snapshots(
    tx: &mut Transaction<'_, Postgres>,
    character_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("select attribute_snapshots($1)")
        .bind(character_id)
        .execute(&mut **tx)
        .await
        .map(drop)
}

/// The character with its row id; its loadouts are read apart.
pub async fn find(
    pool: &PgPool,
    server: &str,
    name: &str,
) -> Result<Option<(i64, CharacterView)>, sqlx::Error> {
    let row = sqlx::query(
        "select id, name, server, level, race, classes, identity_at from characters \
         where lower(server) = lower($1) and lower(name) = lower($2) limit 1",
    )
    .bind(server)
    .bind(name)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let view = CharacterView {
        loadouts: Vec::new(),
        name: row.try_get("name")?,
        server: row.try_get("server")?,
        level: row.try_get("level")?,
        race: row.try_get("race")?,
        classes: row
            .try_get::<Option<Vec<String>>, _>("classes")?
            .unwrap_or_default(),
        identity_at: row.try_get("identity_at")?,
    };
    Ok(Some((row.try_get("id")?, view)))
}

pub async fn loadouts_of(
    pool: &PgPool,
    character_id: i64,
) -> Result<Vec<LoadoutView>, sqlx::Error> {
    let rows = sqlx::query(
        "select l.class_key, l.classes, l.level, l.first_seen_at, l.last_seen_at, \
                count(s.id) as snapshot_count, max(s.captured_at) as last_snapshot_at \
         from character_loadouts l \
         left join inventory_snapshots s on s.loadout_id = l.id \
         where l.character_id = $1 \
         group by l.id \
         order by l.last_seen_at desc",
    )
    .bind(character_id)
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|row| {
            Ok(LoadoutView {
                key: row.try_get("class_key")?,
                classes: row.try_get("classes")?,
                level: row.try_get("level")?,
                first_seen_at: row.try_get("first_seen_at")?,
                last_seen_at: row.try_get("last_seen_at")?,
                snapshot_count: row.try_get("snapshot_count")?,
                last_snapshot_at: row.try_get("last_snapshot_at")?,
            })
        })
        .collect()
}

pub async fn list(pool: &PgPool) -> Result<Vec<CharacterSummary>, sqlx::Error> {
    let rows = sqlx::query(
        "select c.name, c.server, max(s.captured_at) as last_snapshot_at, \
                count(s.id) as snapshot_count \
         from characters c \
         left join inventory_snapshots s on s.character_id = c.id \
         group by c.id, c.name, c.server \
         order by c.server asc, c.name asc",
    )
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|row| {
            Ok(CharacterSummary {
                name: row.try_get("name")?,
                server: row.try_get("server")?,
                last_snapshot_at: row.try_get("last_snapshot_at")?,
                snapshot_count: row.try_get("snapshot_count")?,
            })
        })
        .collect()
}
