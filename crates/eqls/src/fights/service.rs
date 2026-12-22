use super::{
    data::{FightMeta, FightView, FightsAccepted, FightsUpload},
    resource,
};
use crate::{characters, error::AppError, page::Page};
use sqlx::PgPool;
use time::OffsetDateTime;

pub fn fight_meta(fight: &serde_json::Value) -> Result<(FightMeta, OffsetDateTime), AppError> {
    let meta: FightMeta =
        serde_json::from_value(fight.clone()).map_err(|err| AppError::BadFight(err.to_string()))?;
    if !meta.start_wall.is_finite() {
        return Err(AppError::BadFight("start_wall is not finite".into()));
    }
    let nanos = (meta.start_wall * 1e9).round() as i128;
    let started_at = OffsetDateTime::from_unix_timestamp_nanos(nanos).map_err(|_| {
        AppError::BadFight(format!("start_wall {} is out of range", meta.start_wall))
    })?;
    Ok((meta, started_at))
}

/// A replayed log re-posts fights the server already has.
pub async fn store(pool: &PgPool, upload: FightsUpload) -> Result<FightsAccepted, AppError> {
    characters::service::check_identity(&upload.character, &upload.server)?;
    if upload.fights.is_empty() {
        return Err(AppError::EmptyFights);
    }

    let mut parsed = Vec::with_capacity(upload.fights.len());
    for fight in &upload.fights {
        let (meta, started_at) = fight_meta(fight)?;
        parsed.push((meta, started_at, fight));
    }

    let mut tx = pool.begin().await?;
    let character_id =
        characters::resource::upsert(&mut tx, &upload.character, &upload.server).await?;
    let mut stored = 0usize;
    for (meta, started_at, fight) in &parsed {
        stored += resource::insert(&mut tx, character_id, meta, *started_at, fight).await? as usize;
    }
    tx.commit().await?;

    tracing::info!(
        character = %upload.character,
        server = %upload.server,
        received = parsed.len(),
        stored,
        "stored fights"
    );
    Ok(FightsAccepted {
        received: parsed.len(),
        stored,
    })
}

pub async fn list(
    pool: &PgPool,
    server: &str,
    name: &str,
    page: &Page,
) -> Result<Vec<FightView>, AppError> {
    let before = page.before()?;
    Ok(resource::page(pool, server, name, before, page.limit(50, 200)).await?)
}
