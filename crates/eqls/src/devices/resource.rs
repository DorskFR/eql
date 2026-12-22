use super::data::{DeviceLogUpload, DeviceSummary, SessionLog, SessionSummary};
use sqlx::{types::Json as SqlJson, PgPool, Row};
use time::OffsetDateTime;

/// The number of rows added: a chunk already stored is a no-op.
pub async fn insert(
    pool: &PgPool,
    device: &str,
    session: &str,
    at: OffsetDateTime,
    upload: &DeviceLogUpload,
) -> Result<u64, sqlx::Error> {
    sqlx::query(
        "insert into device_logs (device, session, seq, at, dropped, lines) \
         values ($1, $2, $3, $4, $5, $6) on conflict (device, session, seq) do nothing",
    )
    .bind(device)
    .bind(session)
    .bind(upload.seq)
    .bind(at)
    .bind(upload.dropped)
    .bind(SqlJson(&upload.lines))
    .execute(pool)
    .await
    .map(|done| done.rows_affected())
}

pub async fn delete_older_than(pool: &PgPool, days: i32) -> Result<(), sqlx::Error> {
    sqlx::query("delete from device_logs where at < now() - make_interval(days => $1::int)")
        .bind(days)
        .execute(pool)
        .await
        .map(drop)
}

pub async fn list(pool: &PgPool) -> Result<Vec<DeviceSummary>, sqlx::Error> {
    let rows = sqlx::query(
        "select device, count(distinct session) as sessions, \
                coalesce(sum(jsonb_array_length(lines)), 0) as lines, max(at) as last_at \
         from device_logs group by device order by max(at) desc",
    )
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(DeviceSummary {
                device: row.try_get("device")?,
                sessions: row.try_get("sessions")?,
                lines: row.try_get("lines")?,
                last_at: row.try_get("last_at")?,
            })
        })
        .collect()
}

pub async fn sessions(pool: &PgPool, device: &str) -> Result<Vec<SessionSummary>, sqlx::Error> {
    let rows = sqlx::query(
        "select session, coalesce(sum(jsonb_array_length(lines)), 0) as lines, \
                coalesce(sum(dropped), 0)::bigint as dropped, min(at) as started_at, max(at) as last_at \
         from device_logs where device = $1 group by session order by max(at) desc limit 200",
    )
    .bind(device)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(SessionSummary {
                session: row.try_get("session")?,
                lines: row.try_get("lines")?,
                dropped: row.try_get("dropped")?,
                started_at: row.try_get("started_at")?,
                last_at: row.try_get("last_at")?,
            })
        })
        .collect()
}

pub async fn session(
    pool: &PgPool,
    device: &str,
    session: &str,
) -> Result<Option<SessionLog>, sqlx::Error> {
    let rows = sqlx::query(
        "select dropped, lines from device_logs \
         where device = $1 and session = $2 order by seq asc",
    )
    .bind(device)
    .bind(session)
    .fetch_all(pool)
    .await?;
    if rows.is_empty() {
        return Ok(None);
    }
    let mut lines = Vec::new();
    let mut dropped = 0i64;
    for row in &rows {
        dropped += row.try_get::<i64, _>("dropped")?;
        let chunk: SqlJson<Vec<String>> = row.try_get("lines")?;
        lines.extend(chunk.0);
    }
    Ok(Some(SessionLog {
        device: device.to_string(),
        session: session.to_string(),
        dropped,
        lines,
    }))
}
