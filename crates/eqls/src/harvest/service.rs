use super::{
    data::{HarvestAccepted, HarvestView},
    resource,
};
use crate::{characters, error::AppError, page::captured_at};
use eql_core::api::{HarvestDoc, HARVEST_KINDS};
use sqlx::PgPool;
use time::OffsetDateTime;

fn known_kind(raw: &str) -> Option<String> {
    let kind = raw.trim().to_lowercase();
    HARVEST_KINDS.contains(&kind.as_str()).then_some(kind)
}

pub async fn store(
    pool: &PgPool,
    now: OffsetDateTime,
    upload: HarvestDoc,
) -> Result<HarvestAccepted, AppError> {
    characters::service::check_identity(&upload.character, &upload.server)?;
    let Some(kind) = known_kind(&upload.kind) else {
        return Err(AppError::UnknownHarvestKind(upload.kind));
    };
    if upload.doc.is_null() {
        return Err(AppError::EmptyHarvestDoc);
    }
    let captured_at = captured_at(upload.captured_at, now)?;

    let mut tx = pool.begin().await?;
    let character_id =
        characters::resource::upsert(&mut tx, &upload.character, &upload.server).await?;
    resource::upsert(&mut tx, character_id, &kind, captured_at, &upload.doc).await?;
    tx.commit().await?;

    tracing::info!(
        character = %upload.character,
        server = %upload.server,
        %kind,
        "stored harvest doc"
    );
    Ok(HarvestAccepted {
        character_id,
        kind,
        captured_at,
    })
}

pub async fn latest(
    pool: &PgPool,
    server: &str,
    name: &str,
    kind: &str,
) -> Result<HarvestView, AppError> {
    let kind =
        known_kind(kind).ok_or_else(|| AppError::UnknownHarvestKind(kind.trim().to_lowercase()))?;
    resource::latest(pool, server, name, &kind)
        .await?
        .ok_or(AppError::NotFound)
}
