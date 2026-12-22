use eql_core::layout::{Layout, Style};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Serialize)]
pub struct LayoutSummary {
    pub name: String,
    pub screen_w: i32,
    pub screen_h: i32,
    pub windows: usize,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Serialize)]
pub struct LayoutView {
    pub name: String,
    pub screen_w: i32,
    pub screen_h: i32,
    pub layout: Layout,
    #[serde(skip_serializing_if = "Style::is_default")]
    pub style: Style,
    pub problems: Vec<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct LayoutBody {
    pub screen_w: i32,
    pub screen_h: i32,
    pub layout: Layout,
    #[serde(default)]
    pub style: Style,
}

#[derive(Deserialize)]
pub struct BundleQuery {
    pub skin: Option<String>,
}

pub struct Bundle {
    pub skin: String,
    pub zip: Vec<u8>,
}
