import type {
	BisSlot,
	CharacterSummary,
	CharacterView,
	DeviceSummary,
	EventView as LogEvent,
	FightView,
	HarvestView as HarvestDoc,
	InventoryView,
	ItemRecord,
	LayoutBody,
	LayoutSummary,
	LayoutView,
	SessionLog,
	SessionSummary,
	StatsView,
	Style
} from './api-types';

export type {
	BaseAttributes,
	BisSlot,
	CharacterSummary,
	CharacterView,
	DeviceSummary,
	EventView as LogEvent,
	FightView,
	GearStats,
	HarvestView as HarvestDoc,
	InventoryEntryView as InventoryEntry,
	InventoryView,
	ItemClasses,
	ItemEffect,
	ItemRecord,
	ItemStats,
	LayoutBody,
	LayoutSummary,
	LayoutView,
	LoadoutView,
	LogEventPayload,
	SessionLog,
	SessionSummary,
	StatsView,
	VitalsEstimate,
	WeaponSummary
} from './api-types';

export type HarvestKind = 'atlas' | 'quest' | 'alltime';

export type Rect = [number, number, number, number];

export type LayoutStyle = Partial<Style>;

export class ApiError extends Error {
	status: number;
	constructor(status: number, message: string) {
		super(message);
		this.status = status;
		this.name = 'ApiError';
	}
}

function envelopeError(body: string): string | null {
	try {
		return (JSON.parse(body) as { error?: string }).error ?? null;
	} catch {
		return null;
	}
}

async function get<T>(path: string): Promise<T> {
	const response = await fetch(path);
	if (!response.ok) {
		const body = await response.text();
		throw new ApiError(response.status, envelopeError(body) || body || response.statusText);
	}
	return (await response.json()) as T;
}

async function authed<T>(
	method: string,
	path: string,
	token: string,
	body?: unknown
): Promise<T> {
	const response = await fetch(path, {
		method,
		headers: {
			...(token ? { authorization: `Bearer ${token}` } : {}),
			...(body === undefined ? {} : { 'content-type': 'application/json' })
		},
		body: body === undefined ? undefined : JSON.stringify(body)
	});
	if (!response.ok) {
		const text = await response.text();
		throw new ApiError(response.status, envelopeError(text) || text || response.statusText);
	}
	return response.status === 204 ? (null as T) : ((await response.json()) as T);
}

const loadoutQuery = (loadout?: string) =>
	loadout ? `?loadout=${encodeURIComponent(loadout)}` : '';

export const endpoints = {
	characters: () => get<CharacterSummary[]>('/api/v1/characters'),
	character: (server: string, name: string) =>
		get<CharacterView>(
			`/api/v1/characters/${encodeURIComponent(server)}/${encodeURIComponent(name)}`
		),
	inventory: (server: string, name: string, loadout?: string) =>
		get<InventoryView>(
			`/api/v1/characters/${encodeURIComponent(server)}/${encodeURIComponent(name)}/inventory${loadoutQuery(loadout)}`
		),
	stats: (server: string, name: string, loadout?: string) =>
		get<StatsView>(
			`/api/v1/characters/${encodeURIComponent(server)}/${encodeURIComponent(name)}/stats${loadoutQuery(loadout)}`
		),
	events: (server: string, name: string, limit: number, before?: string) => {
		const query = new URLSearchParams({ limit: String(limit) });
		if (before) query.set('before', before);
		return get<LogEvent[]>(
			`/api/v1/characters/${encodeURIComponent(server)}/${encodeURIComponent(name)}/events?${query}`
		);
	},
	fights: (server: string, name: string, limit: number, before?: string) => {
		const query = new URLSearchParams({ limit: String(limit) });
		if (before) query.set('before', before);
		return get<FightView[]>(
			`/api/v1/characters/${encodeURIComponent(server)}/${encodeURIComponent(name)}/fights?${query}`
		);
	},
	harvest: (server: string, name: string, kind: HarvestKind) =>
		get<HarvestDoc>(
			`/api/v1/characters/${encodeURIComponent(server)}/${encodeURIComponent(name)}/harvest/${kind}`
		),
	bis: (server: string, name: string, loadout?: string) =>
		get<BisSlot[]>(
			`/api/v1/characters/${encodeURIComponent(server)}/${encodeURIComponent(name)}/bis${loadoutQuery(loadout)}`
		),
	itemSearch: (query: string) =>
		get<ItemRecord[]>(`/api/v1/items?q=${encodeURIComponent(query)}`),
	item: (key: string) => get<ItemRecord>(`/api/v1/items/${encodeURIComponent(key)}`),
	layouts: () => get<LayoutSummary[]>('/api/v1/layouts'),
	layout: (name: string) => get<LayoutView>(`/api/v1/layouts/${encodeURIComponent(name)}`),
	layoutWindows: () => get<string[]>('/api/v1/layout-windows'),
	saveLayout: (token: string, name: string, body: LayoutBody) =>
		authed<LayoutView>('PUT', `/api/v1/layouts/${encodeURIComponent(name)}`, token, body),
	cloneDefault: (token: string, name: string) =>
		authed<LayoutView>(
			'POST',
			`/api/v1/layouts/${encodeURIComponent(name)}/clone-default`,
			token
		),
	deleteLayout: (token: string, name: string) =>
		authed<null>('DELETE', `/api/v1/layouts/${encodeURIComponent(name)}`, token),
	devices: (token: string) => authed<DeviceSummary[]>('GET', '/api/v1/devices', token),
	deviceSessions: (token: string, device: string) =>
		authed<SessionSummary[]>(
			'GET',
			`/api/v1/devices/${encodeURIComponent(device)}/sessions`,
			token
		),
	deviceSession: (token: string, device: string, session: string) =>
		authed<SessionLog>(
			'GET',
			`/api/v1/devices/${encodeURIComponent(device)}/sessions/${encodeURIComponent(session)}`,
			token
		)
};

export const bundleUrl = (name: string, skin: string) => {
	const query = skin ? `?skin=${encodeURIComponent(skin)}` : '';
	return `/api/v1/layouts/${encodeURIComponent(name)}/bundle${query}`;
};
