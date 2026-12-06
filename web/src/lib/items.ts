import type { BaseAttributes, GearStats, InventoryEntry, ItemStats, WeaponSummary } from './api';
import { m } from '#lib/paraglide/messages.js';

export function itemPath(name: string): string {
	return `/i/${encodeURIComponent(name)}`;
}

/** eqlwiki's article path is `/$1` (no `/wiki/` prefix), per its siteinfo API. */
export function wikiUrl(name: string): string {
	return `https://eqlwiki.com/${encodeURIComponent(name.replaceAll(' ', '_'))}`;
}

export function iconUrl(stats: ItemStats | undefined): string | null {
	return stats?.icon ? `/api/v1/icons/${stats.icon}.png` : null;
}

export function damageDelay(stats: ItemStats | undefined): string {
	if (!stats?.damage && !stats?.delay) return '';
	return `${stats.damage ?? '?'}/${stats.delay ?? '?'}`;
}

export function ratio(stats: ItemStats | undefined): string {
	if (!stats?.damage || !stats?.delay) return '';
	return (stats.damage / stats.delay).toFixed(2);
}

export interface EquippedTotals {
	ac: number;
	hp: number;
	mana: number;
	weight: number;
	known: number;
	unknown: number;
}

export function equippedTotals(entries: InventoryEntry[]): EquippedTotals {
	const totals: EquippedTotals = { ac: 0, hp: 0, mana: 0, weight: 0, known: 0, unknown: 0 };
	for (const entry of entries) {
		if (entry.name === 'Empty') continue;
		const stats = entry.item?.stats;
		if (!stats) {
			totals.unknown += 1;
			continue;
		}
		totals.known += 1;
		totals.ac += stats.ac ?? 0;
		totals.hp += stats.hp ?? 0;
		totals.mana += stats.mana ?? 0;
		totals.weight += stats.weight ?? 0;
	}
	totals.weight = Math.round(totals.weight * 10) / 10;
	return totals;
}

export const RESISTS = [
	['sv_fire', m.item_resist_fire()],
	['sv_cold', m.item_resist_cold()],
	['sv_magic', m.item_resist_magic()],
	['sv_disease', m.item_resist_disease()],
	['sv_poison', m.item_resist_poison()]
] as const;

export const ATTRIBUTES = [
	['str', m.item_attr_str()],
	['sta', m.item_attr_sta()],
	['agi', m.item_attr_agi()],
	['dex', m.item_attr_dex()],
	['wis', m.item_attr_wis()],
	['int', m.item_attr_int()],
	['cha', m.item_attr_cha()]
] as const;

export function pairs(
	stats: ItemStats,
	keys: readonly (readonly [keyof ItemStats, string])[]
): { label: string; value: number }[] {
	return keys
		.map(([key, label]) => ({ label, value: stats[key] as number | null }))
		.filter((pair): pair is { label: string; value: number } => Boolean(pair.value));
}

export interface StatRow {
	label: string;
	value: number;
}

export function gearPairs(
	stats: GearStats,
	keys: readonly (readonly [keyof GearStats, string])[]
): StatRow[] {
	return keys.map(([key, label]) => ({ label, value: stats[key] as number }));
}

export interface TotalRow {
	label: string;
	total: number;
	gear: number;
}

export function attributeTotals(base: BaseAttributes, stats: GearStats): TotalRow[] {
	return ATTRIBUTES.map(([key, label]) => ({
		label,
		total: base[key] + stats[key],
		gear: stats[key]
	}));
}

export function weaponRatio(weapon: WeaponSummary): string {
	return weapon.ratio === null ? '—' : weapon.ratio.toFixed(2);
}

export function weaponDamageDelay(weapon: WeaponSummary): string {
	return `${weapon.damage ?? '?'}/${weapon.delay ?? '?'}`;
}

export function flags(stats: ItemStats): string[] {
	const named: [boolean, string][] = [
		[stats.magic, m.item_flag_magic()],
		[stats.lore, m.item_flag_lore()],
		[stats.no_drop, m.item_flag_no_drop()],
		[stats.no_trade, m.item_flag_no_trade()],
		[stats.quest_item, m.item_flag_quest()],
		[stats.temporary, m.item_flag_temporary()],
		[stats.expendable, m.item_flag_expendable()]
	];
	return named.filter(([on]) => on).map(([, label]) => label);
}
