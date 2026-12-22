use super::{
    data::{EventView, EventsAccepted},
    resource,
};
use crate::{
    characters::{
        self,
        data::{Identity, Sighting},
    },
    error::AppError,
    page::Page,
};
use eql_core::api::{LogBatch, LogEvent, LogEventKind};
use sqlx::PgPool;
use time::OffsetDateTime;

/// The daemon replays a batch it never saw accepted, so duplicates are expected
/// and harmless: rows are append-only and the UI reads them newest-first.
pub async fn store(pool: &PgPool, batch: LogBatch) -> Result<EventsAccepted, AppError> {
    characters::service::check_identity(&batch.character, &batch.server)?;
    if batch.events.is_empty() {
        return Err(AppError::EmptyEvents);
    }

    let mut ats = Vec::with_capacity(batch.events.len());
    let mut kinds = Vec::with_capacity(batch.events.len());
    let mut payloads = Vec::with_capacity(batch.events.len());
    for event in &batch.events {
        ats.push(
            OffsetDateTime::from_unix_timestamp(event.at)
                .map_err(|_| AppError::BadCapturedAt(event.at))?,
        );
        kinds.push(event.kind.tag().to_string());
        payloads.push(payload_of(&event.kind));
    }

    let mut tx = pool.begin().await?;
    let character_id =
        characters::resource::upsert(&mut tx, &batch.character, &batch.server).await?;
    resource::insert(&mut tx, character_id, &ats, &kinds, &payloads).await?;
    if let Some(who) = newest_identity(&batch.events) {
        characters::resource::update_identity(&mut tx, character_id, &who).await?;
    }
    for who in sightings(&batch.events) {
        characters::resource::record_loadout(&mut tx, character_id, &who).await?;
    }
    characters::resource::attribute_snapshots(&mut tx, character_id).await?;
    tx.commit().await?;

    tracing::info!(
        character = %batch.character,
        server = %batch.server,
        events = batch.events.len(),
        "stored log events"
    );
    Ok(EventsAccepted {
        character_id,
        events: batch.events.len(),
    })
}

pub async fn list(
    pool: &PgPool,
    server: &str,
    name: &str,
    page: &Page,
) -> Result<Vec<EventView>, AppError> {
    let before = page.before()?;
    Ok(resource::page(pool, server, name, before, page.limit(100, 500)).await?)
}

/// A batch can replay an old `/who`; the newest row in it wins.
pub fn newest_identity(events: &[LogEvent]) -> Option<Identity> {
    events
        .iter()
        .filter_map(|event| match &event.kind {
            LogEventKind::Who {
                level,
                classes,
                race,
            } => {
                let at = OffsetDateTime::from_unix_timestamp(event.at).ok()?;
                Some(Identity {
                    at,
                    level: i32::try_from(*level).ok()?,
                    classes: classes.clone(),
                    race: race.clone(),
                })
            }
            _ => None,
        })
        .max_by_key(|who| who.at)
}

/// Every `/who` in the batch, not just the newest: an old one still proves the
/// loadout existed.
pub fn sightings(events: &[LogEvent]) -> Vec<Sighting> {
    events
        .iter()
        .filter_map(|event| match &event.kind {
            LogEventKind::Who { level, classes, .. } if !classes.is_empty() => Some(Sighting {
                at: OffsetDateTime::from_unix_timestamp(event.at).ok()?,
                level: i32::try_from(*level).ok()?,
                classes: classes.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// The kind tag rides in its own column, so it is stripped from the payload.
pub fn payload_of(kind: &LogEventKind) -> serde_json::Value {
    let mut value = serde_json::to_value(kind).unwrap_or_else(|_| serde_json::json!({}));
    if let Some(object) = value.as_object_mut() {
        object.remove("kind");
    }
    value
}
