use serde::Serialize;
use time::OffsetDateTime;

#[derive(Serialize)]
pub struct HarvestAccepted {
    pub character_id: i64,
    pub kind: String,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HarvestView {
    pub character: String,
    pub server: String,
    pub kind: String,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub captured_at: OffsetDateTime,
    #[cfg_attr(test, ts(type = "unknown"))]
    pub doc: serde_json::Value,
}
