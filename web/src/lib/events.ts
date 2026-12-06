import type { LogEvent } from './api';
import { m } from '#lib/paraglide/messages.js';

type Tone = 'neutral' | 'info' | 'ok' | 'warn' | 'danger';

const TONES: Record<string, Tone> = {
	loot: 'ok',
	level: 'info',
	zone: 'neutral',
	death: 'danger',
	location: 'neutral',
	skill: 'info',
	who: 'info'
};

export function eventTone(event: LogEvent): Tone {
	return TONES[event.kind] ?? 'neutral';
}

const coord = (value: number | undefined) => (value === undefined ? '?' : value.toFixed(2));

export function describeEvent(event: LogEvent): string {
	const { payload } = event;
	switch (event.kind) {
		case 'loot':
			return m.char_event_loot({ item: payload.item ?? m.char_event_something() });
		case 'level':
			return m.char_event_level({ level: payload.level ?? '?' });
		case 'zone':
			return m.char_event_zone({ zone: payload.zone ?? m.char_event_new_zone() });
		case 'death':
			return payload.killer ? m.char_event_slain({ killer: payload.killer }) : m.char_event_died();
		case 'location':
			return m.char_event_location({ y: coord(payload.y), x: coord(payload.x), z: coord(payload.z) });
		case 'skill':
			return m.char_event_skill({
				skill: payload.skill ?? m.char_event_a_skill(),
				value: payload.value ?? '?'
			});
		case 'who':
			return `${m.char_level_classes({
				level: payload.level ?? '?',
				classes: (payload.classes ?? []).join('/')
			})}${payload.race ? ` ${payload.race}` : ''}`.trim();
		default:
			return event.kind;
	}
}

/** Keeps only the newest row of each run of consecutive location rows. */
export function collapseLocations<T extends { kind: string }>(rows: T[]): T[] {
	return rows.filter(
		(row, index) => row.kind !== 'location' || rows[index - 1]?.kind !== 'location'
	);
}
