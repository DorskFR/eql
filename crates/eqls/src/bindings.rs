use crate::{
    characters::data::{CharacterSummary, CharacterView, LoadoutView},
    devices::data::{DeviceSummary, SessionLog, SessionSummary},
    events::data::EventView,
    fights::data::FightView,
    harvest::data::HarvestView,
    inventory::data::{BisSlot, InventoryEntryView, InventoryView, StatsView},
    items::data::ItemRecord,
    layouts::data::{LayoutBody, LayoutSummary, LayoutView},
    stats::{BaseAttributes, GearStats, ItemClasses, VitalsEstimate, WeaponSummary},
    wiki::{ItemEffect, ItemStats},
};
use eql_core::{
    api::LogEventKind,
    inventory::InventoryEntry,
    layout::{Layout, Style},
};
use std::path::Path;
use ts_rs::{Config, TS};

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../web/src/lib/api-types.ts"
);

/// The payload is an event without its tag, so any field may be missing.
const EVENT_PAYLOAD: &str = "\
type Field<T, K extends PropertyKey> = T extends unknown ? (K extends keyof T ? T[K] : never) : never;
type Fields<T> = T extends unknown ? keyof T : never;

export type LogEventPayload = {
\t[K in Exclude<Fields<LogEventKind>, 'kind'>]?: Field<LogEventKind, K>;
};
";

macro_rules! declarations {
    ($config:expr, $($ty:ty),+ $(,)?) => {
        [$(format!("export {}\n", <$ty>::decl($config))),+].join("\n")
    };
}

fn render() -> String {
    let config = Config::new().with_large_int("number");
    let types = declarations!(
        &config,
        BaseAttributes,
        BisSlot,
        CharacterSummary,
        CharacterView,
        DeviceSummary,
        EventView,
        FightView,
        GearStats,
        HarvestView,
        InventoryEntry,
        InventoryEntryView,
        InventoryView,
        ItemClasses,
        ItemEffect,
        ItemRecord,
        ItemStats,
        Layout,
        LayoutBody,
        LayoutSummary,
        LayoutView,
        LoadoutView,
        LogEventKind,
        SessionLog,
        SessionSummary,
        StatsView,
        Style,
        VitalsEstimate,
        WeaponSummary,
    );
    format!("// Generated from the Rust structs: UPDATE_BINDINGS=1 cargo test -p eqls bindings\n\n{types}\n{EVENT_PAYLOAD}")
}

#[test]
fn bindings_match_the_structs() {
    let rendered = render();
    if std::env::var_os("UPDATE_BINDINGS").is_some() {
        std::fs::write(FILE, &rendered).unwrap();
    }
    let committed = std::fs::read_to_string(Path::new(FILE)).unwrap_or_default();
    assert!(
        committed == rendered,
        "web/src/lib/api-types.ts is stale: run UPDATE_BINDINGS=1 cargo test -p eqls bindings"
    );
}
