use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ItemRecord {
    pub id: i64,
    pub game_id: Option<i64>,
    pub name: String,
    #[cfg_attr(test, ts(as = "crate::wiki::ItemStats"))]
    pub stats: serde_json::Value,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub scraped_at: OffsetDateTime,
    #[serde(skip)]
    pub from_dump: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub upgrade: Option<u32>,
}

#[derive(Deserialize)]
pub struct ItemSearch {
    #[serde(default)]
    pub q: String,
}
