use crate::{
    items::data::ItemRecord,
    stats::{self, GearStats},
};
use eql_core::inventory::InventoryEntry;
use serde::Serialize;
use time::OffsetDateTime;

#[derive(Serialize)]
pub struct UploadAccepted {
    pub character_id: i64,
    pub snapshot_id: i64,
    pub entries: usize,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Serialize)]
pub struct InventoryView {
    pub character: String,
    pub server: String,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    pub loadout: Option<String>,
    pub classes: Vec<String>,
    pub entries: Vec<InventoryEntryView>,
}

#[derive(Serialize)]
pub struct InventoryEntryView {
    #[serde(flatten)]
    pub entry: InventoryEntry,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<ItemRecord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upgrade: Option<u32>,
}

pub struct Snapshot {
    pub character: String,
    pub server: String,
    pub captured_at: OffsetDateTime,
    pub entries: Vec<InventoryEntry>,
    pub loadout: Option<String>,
    pub classes: Vec<String>,
    pub race: Option<String>,
    pub level: Option<i64>,
}

#[derive(Serialize)]
pub struct StatsView {
    pub character: String,
    pub server: String,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    pub loadout: Option<String>,
    pub classes: Vec<String>,
    pub race: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<stats::BaseAttributes>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vitals: Option<stats::VitalsEstimate>,
    pub stats: GearStats,
    pub equipped: Vec<InventoryEntryView>,
}

#[derive(Serialize)]
pub struct BisSlot {
    pub slot: String,
    pub candidates: Vec<ItemRecord>,
}
