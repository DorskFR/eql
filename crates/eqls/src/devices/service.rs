use super::{
    data::{DeviceLogAccepted, DeviceLogUpload, DeviceSummary, SessionLog, SessionSummary},
    resource,
};
use crate::{error::AppError, page::captured_at};
use sqlx::PgPool;
use time::OffsetDateTime;

/// Diagnostics are worth keeping only as long as a bug hunt lasts, and nothing
/// else in the schema expires on its own.
const DEVICE_LOG_DAYS: i32 = 14;

pub async fn store(
    pool: &PgPool,
    now: OffsetDateTime,
    upload: DeviceLogUpload,
) -> Result<DeviceLogAccepted, AppError> {
    let (device, session) = (upload.device.trim(), upload.session.trim());
    if device.is_empty() || session.is_empty() {
        return Err(AppError::EmptyDevice);
    }
    if upload.lines.is_empty() {
        return Err(AppError::EmptyLogLines);
    }
    let at = captured_at(upload.at, now)?;
    let stored = resource::insert(pool, device, session, at, &upload).await? as usize;
    resource::delete_older_than(pool, DEVICE_LOG_DAYS).await?;
    Ok(DeviceLogAccepted { stored })
}

pub async fn list(pool: &PgPool) -> Result<Vec<DeviceSummary>, AppError> {
    Ok(resource::list(pool).await?)
}

pub async fn sessions(pool: &PgPool, device: &str) -> Result<Vec<SessionSummary>, AppError> {
    Ok(resource::sessions(pool, device).await?)
}

pub async fn session(pool: &PgPool, device: &str, session: &str) -> Result<SessionLog, AppError> {
    resource::session(pool, device, session)
        .await?
        .ok_or(AppError::NotFound)
}
