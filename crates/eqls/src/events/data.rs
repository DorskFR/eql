use serde::Serialize;
use time::OffsetDateTime;

#[derive(Serialize)]
pub struct EventsAccepted {
    pub character_id: i64,
    pub events: usize,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct EventView {
    pub id: i64,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub at: OffsetDateTime,
    pub kind: String,
    #[cfg_attr(test, ts(type = "LogEventPayload"))]
    pub payload: serde_json::Value,
}
