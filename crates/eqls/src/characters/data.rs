use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CharacterSummary {
    pub name: String,
    pub server: String,
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub last_snapshot_at: Option<OffsetDateTime>,
    pub snapshot_count: i64,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CharacterView {
    pub name: String,
    pub server: String,
    pub level: Option<i32>,
    pub race: Option<String>,
    pub classes: Vec<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub identity_at: Option<OffsetDateTime>,
    pub loadouts: Vec<LoadoutView>,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LoadoutView {
    pub key: String,
    pub classes: Vec<String>,
    pub level: Option<i32>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub first_seen_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub last_seen_at: OffsetDateTime,
    pub snapshot_count: i64,
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub last_snapshot_at: Option<OffsetDateTime>,
}

#[derive(Debug, PartialEq)]
pub struct Identity {
    pub at: OffsetDateTime,
    pub level: i32,
    pub classes: Vec<String>,
    pub race: Option<String>,
}

pub struct Sighting {
    pub at: OffsetDateTime,
    pub level: i32,
    pub classes: Vec<String>,
}

#[derive(Deserialize)]
pub struct LoadoutQuery {
    pub loadout: Option<String>,
}
