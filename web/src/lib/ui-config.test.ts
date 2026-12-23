import { afterEach, beforeEach, expect, test, vi } from 'vitest';

const PAGE = 'https://eql.example';
const KEY = 'eql.machine-token';
let stored: Map<string, string>;
let answers: (() => Promise<Response>)[];

/** Loads the root layout's `load` as the router does, with the server's answers queued. */
async function open(...queued: (() => Promise<Response>)[]) {
	answers = queued;
	vi.resetModules();
	const { access } = await import('./access.svelte.ts');
	const { uiConfig } = await import('./ui-config.svelte.ts');
	const { load } = await import('../routes/+layout.ts');
	load();
	load();
	await vi.advanceTimersByTimeAsync(0);
	return { access, uiConfig };
}

const says = (editOrigin?: string | null) => async () =>
	Response.json({ hmmEndpoint: 'https://feedback.example', editOrigin });
const fails = async () => new Response('', { status: 503 });

beforeEach(() => {
	vi.useFakeTimers();
	stored = new Map([[KEY, 's3cret']]);
	vi.stubGlobal('localStorage', {
		getItem: (key: string) => stored.get(key) ?? null,
		setItem: (key: string, value: string) => stored.set(key, value),
		removeItem: (key: string) => stored.delete(key)
	});
	vi.stubGlobal('location', { origin: PAGE });
	vi.stubGlobal(
		'fetch',
		vi.fn(() => answers.shift()?.())
	);
});
afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
});

test('a stored token goes, whatever the server says', async () => {
	for (const answer of [says(PAGE), says(null), fails]) {
		stored.set(KEY, 's3cret');
		await open(answer);
		expect(stored.has(KEY)).toBe(false);
	}
});

test('things may be changed where the server names this very page', async () => {
	const { access, uiConfig } = await open(says(PAGE));
	expect(access.mayEdit).toBe(true);
	expect(uiConfig.hmmEndpoint).toBe('https://feedback.example');
	expect(fetch).toHaveBeenCalledOnce();
});

test.each([null, undefined, 'https://other.example', `${PAGE}:443`, 'http://eql.example'])(
	'nothing may be changed when the server names %s',
	async (origin) => {
		const { access } = await open(says(origin));
		expect(access.mayEdit).toBe(false);
	}
);

test('after a failed answer nothing may be changed, and it is asked for again', async () => {
	const { access } = await open(fails, () => Promise.reject(new TypeError('offline')), says(PAGE));
	expect(access.mayEdit).toBe(false);
	await vi.advanceTimersByTimeAsync(5_000);
	expect(access.mayEdit).toBe(false);
	await vi.advanceTimersByTimeAsync(10_000);
	expect(access.mayEdit).toBe(true);
	expect(fetch).toHaveBeenCalledTimes(3);
});

test('an unreachable server is asked less and less often, but at least every minute', async () => {
	await open(...Array(20).fill(fails));
	const waits: number[] = [];
	for (let asked = 1, waited = 0; waits.length < 6; ) {
		await vi.advanceTimersByTimeAsync(1_000);
		waited += 1;
		const now = vi.mocked(fetch).mock.calls.length;
		if (now === asked) continue;
		waits.push(waited);
		asked = now;
		waited = 0;
	}
	expect(waits).toEqual([5, 10, 20, 40, 60, 60]);
});

test('a server that never answers is given up on', async () => {
	const timeout = vi.spyOn(AbortSignal, 'timeout').mockImplementation((ms) => {
		const controller = new AbortController();
		setTimeout(() => controller.abort(), ms);
		return controller.signal;
	});
	vi.stubGlobal(
		'fetch',
		vi.fn(
			(_: string, init?: RequestInit) =>
				new Promise((_resolve, reject) => {
					init?.signal?.addEventListener('abort', () => reject(new Error('timed out')));
				})
		)
	);
	const { access } = await open();
	expect(access.mayEdit).toBeUndefined();
	await vi.advanceTimersByTimeAsync(5_000);
	expect(access.mayEdit).toBe(false);
	timeout.mockRestore();
});
