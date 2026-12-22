use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Deserialize)]
pub struct FightsUpload {
    pub character: String,
    pub server: String,
    pub fights: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
pub struct FightMeta {
    pub start_wall: f64,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub span: f64,
    #[serde(default)]
    pub active_secs: f64,
    #[serde(default)]
    pub dmg_out_you: i64,
    #[serde(default)]
    pub dmg_in_you: i64,
    #[serde(default)]
    pub heal_out: i64,
    #[serde(default)]
    pub kills: i32,
    #[serde(default)]
    pub deaths: i32,
    #[serde(default)]
    pub enemies: Vec<String>,
}

#[derive(Serialize)]
pub struct FightsAccepted {
    pub received: usize,
    pub stored: usize,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FightView {
    pub id: i64,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub started_at: OffsetDateTime,
    pub start_wall: f64,
    #[cfg_attr(test, ts(type = "unknown"))]
    pub fight: serde_json::Value,
}
