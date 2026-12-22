//! A page of history, newest first: `limit` rows older than `before`.

use crate::error::AppError;
use serde::Deserialize;
use time::OffsetDateTime;

#[derive(Deserialize)]
pub struct Page {
    pub limit: Option<i64>,
    pub before: Option<String>,
}

impl Page {
    pub fn limit(&self, default: i64, most: i64) -> i64 {
        self.limit.unwrap_or(default).clamp(1, most)
    }

    pub fn before(&self) -> Result<Option<OffsetDateTime>, AppError> {
        self.before
            .as_deref()
            .filter(|cursor| !cursor.is_empty())
            .map(|cursor| {
                OffsetDateTime::parse(cursor, &time::format_description::well_known::Rfc3339)
                    .map_err(|_| AppError::BadCursor(cursor.to_string()))
            })
            .transpose()
    }
}

/// The time an upload names, or the server's when it names none.
pub fn captured_at(unix: Option<i64>, now: OffsetDateTime) -> Result<OffsetDateTime, AppError> {
    match unix {
        Some(secs) => {
            OffsetDateTime::from_unix_timestamp(secs).map_err(|_| AppError::BadCapturedAt(secs))
        }
        None => Ok(now),
    }
}
