use serde::Serialize;
use time::OffsetDateTime;

#[derive(Serialize)]
pub struct EventsAccepted {
    pub character_id: i64,
    pub events: usize,
}

#[derive(Serialize)]
pub struct EventView {
    pub id: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub kind: String,
    pub payload: serde_json::Value,
}
