use eql_core::layout::{Layout, Style};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LayoutSummary {
    pub name: String,
    pub screen_w: i32,
    pub screen_h: i32,
    pub windows: usize,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub updated_at: OffsetDateTime,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LayoutView {
    pub name: String,
    pub screen_w: i32,
    pub screen_h: i32,
    pub layout: Layout,
    #[serde(skip_serializing_if = "Style::is_default")]
    #[cfg_attr(test, ts(optional, as = "Option<Style>"))]
    pub style: Style,
    pub problems: Vec<String>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub updated_at: OffsetDateTime,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LayoutBody {
    pub screen_w: i32,
    pub screen_h: i32,
    pub layout: Layout,
    #[serde(default)]
    #[cfg_attr(test, ts(optional, type = "Partial<Style>"))]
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
