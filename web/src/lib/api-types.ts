// Generated from the Rust structs: UPDATE_BINDINGS=1 cargo test -p eqls bindings

export type BaseAttributes = { str: number, sta: number, agi: number, dex: number, wis: number, int: number, cha: number, };

export type BisSlot = { slot: string, candidates: Array<ItemRecord>, };

export type CharacterSummary = { name: string, server: string, last_snapshot_at: string | null, snapshot_count: number, };

export type CharacterView = { name: string, server: string, level: number | null, race: string | null, classes: Array<string>, identity_at: string | null, loadouts: Array<LoadoutView>, };

export type DeviceSummary = { device: string, sessions: number, lines: number, last_at: string, };

export type EventView = { id: number, at: string, kind: string, payload: LogEventPayload, };

export type FightView = { id: number, started_at: string, start_wall: number, fight: unknown, };

export type GearStats = { ac: number, hp: number, mana: number, endurance: number, hp_regen: number, mana_regen: number, str: number, sta: number, agi: number, dex: number, wis: number, int: number, cha: number, sv_fire: number, sv_cold: number, sv_magic: number, sv_disease: number, sv_poison: number, haste: number, weight: number, equipped_count: number, known_items: number, unknown_items: number, primary: WeaponSummary | null, secondary: WeaponSummary | null, usable_by: Array<string>, no_single_class_can_use_all: boolean, min_classes_needed: number | null, item_classes: Array<ItemClasses>, };

export type HarvestView = { character: string, server: string, kind: string, captured_at: string, doc: unknown, };

export type InventoryEntry = { location: string, name: string, id: number, count: number, slots: number, };

export type InventoryEntryView = { item?: ItemRecord, upgrade?: number, location: string, name: string, id: number, count: number, slots: number, };

export type InventoryView = { character: string, server: string, captured_at: string, loadout: string | null, classes: Array<string>, entries: Array<InventoryEntryView>, };

export type ItemClasses = { location: string, name: string, classes: Array<string>, };

export type ItemEffect = { kind: string, name: string, restriction: string | null, casting_time: string | null, level: number | null, cooldown_seconds: number | null, };

export type ItemRecord = { id: number, game_id: number | null, name: string, stats: ItemStats, scraped_at: string, upgrade?: number, };

export type ItemStats = { name: string, icon: number | null, slots: Array<string>, classes: Array<string>, races: Array<string>, deity: string | null, item_type: string | null, ac: number | null, hp: number | null, mana: number | null, endurance: number | null, hp_regen: number | null, mana_regen: number | null, str: number | null, sta: number | null, agi: number | null, dex: number | null, wis: number | null, int: number | null, cha: number | null, sv_fire: number | null, sv_cold: number | null, sv_magic: number | null, sv_disease: number | null, sv_poison: number | null, damage: number | null, delay: number | null, backstab: number | null, range: number | null, haste: number | null, weight: number | null, size: string | null, capacity: number | null, size_capacity: string | null, weight_reduction: number | null, charges: number | null, required_level: number | null, magic: boolean, lore: boolean, no_drop: boolean, no_trade: boolean, temporary: boolean, expendable: boolean, quest_item: boolean, effects: Array<ItemEffect>, focus_effect: string | null, era: string | null, unparsed: Array<string>, };

export type Layout = { [key in string]: [number, number, number, number] };

export type LayoutBody = { screen_w: number, screen_h: number, layout: Layout, style?: Partial<Style>, };

export type LayoutSummary = { name: string, screen_w: number, screen_h: number, windows: number, updated_at: string, };

export type LayoutView = { name: string, screen_w: number, screen_h: number, layout: Layout, style?: Style, problems: Array<string>, updated_at: string, };

export type LoadoutView = { key: string, classes: Array<string>, level: number | null, first_seen_at: string, last_seen_at: string, snapshot_count: number, last_snapshot_at: string | null, };

export type LogEventKind = { "kind": "loot", item: string, } | { "kind": "level", level: number, } | { "kind": "zone", zone: string, } | { "kind": "death", killer?: string | null, } | { "kind": "location", y: number, x: number, z: number, } | { "kind": "skill", skill: string, value: number, } | { "kind": "who", level: number, classes: Array<string>, race?: string | null, };

export type SessionLog = { device: string, session: string, dropped: number, lines: Array<string>, };

export type SessionSummary = { session: string, lines: number, dropped: number, started_at: string, last_at: string, };

export type StatsView = { character: string, server: string, captured_at: string, loadout: string | null, classes: Array<string>, race: string | null, base?: BaseAttributes, level?: number, vitals?: VitalsEstimate, stats: GearStats, equipped: Array<InventoryEntryView>, };

export type Style = { font_shift: number, gem: number | null, hidden: Array<string>, bare: Array<string>, };

export type VitalsEstimate = { hp: number, mana: number | null, };

export type WeaponSummary = { name: string, item_type: string | null, damage: number | null, delay: number | null, ratio: number | null, };

type Field<T, K extends PropertyKey> = T extends unknown ? (K extends keyof T ? T[K] : never) : never;
type Fields<T> = T extends unknown ? keyof T : never;

export type LogEventPayload = {
	[K in Exclude<Fields<LogEventKind>, 'kind'>]?: Field<LogEventKind, K>;
};
