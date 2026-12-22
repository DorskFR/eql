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
pub struct HarvestView {
    pub character: String,
    pub server: String,
    pub kind: String,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    pub doc: serde_json::Value,
}
