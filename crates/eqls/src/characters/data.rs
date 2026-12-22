use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Serialize)]
pub struct CharacterSummary {
    pub name: String,
    pub server: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_snapshot_at: Option<OffsetDateTime>,
    pub snapshot_count: i64,
}

#[derive(Serialize)]
pub struct CharacterView {
    pub name: String,
    pub server: String,
    pub level: Option<i32>,
    pub race: Option<String>,
    pub classes: Vec<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub identity_at: Option<OffsetDateTime>,
    pub loadouts: Vec<LoadoutView>,
}

#[derive(Serialize)]
pub struct LoadoutView {
    pub key: String,
    pub classes: Vec<String>,
    pub level: Option<i32>,
    #[serde(with = "time::serde::rfc3339")]
    pub first_seen_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_seen_at: OffsetDateTime,
    pub snapshot_count: i64,
    #[serde(with = "time::serde::rfc3339::option")]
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
