use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Deserialize)]
pub struct DeviceLogUpload {
    pub device: String,
    pub session: String,
    pub seq: i64,
    #[serde(default)]
    pub dropped: i64,
    pub at: Option<i64>,
    pub lines: Vec<String>,
}

#[derive(Serialize)]
pub struct DeviceLogAccepted {
    pub stored: usize,
}

#[derive(Serialize)]
pub struct DeviceSummary {
    pub device: String,
    pub sessions: i64,
    pub lines: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub last_at: OffsetDateTime,
}

#[derive(Serialize)]
pub struct SessionSummary {
    pub session: String,
    pub lines: i64,
    pub dropped: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_at: OffsetDateTime,
}

#[derive(Serialize)]
pub struct SessionLog {
    pub device: String,
    pub session: String,
    pub dropped: i64,
    pub lines: Vec<String>,
}
