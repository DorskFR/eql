import { beforeEach, expect, test, vi } from 'vitest';

const KEY = 'eql.machine-token';
let stored: Map<string, string>;

async function visit() {
	vi.resetModules();
	return (await import('./access.svelte.ts')).machineToken;
}

beforeEach(() => {
	stored = new Map([[KEY, 's3cret']]);
	vi.stubGlobal('localStorage', {
		getItem: (key: string) => stored.get(key) ?? null,
		setItem: (key: string, value: string) => stored.set(key, value),
		removeItem: (key: string) => stored.delete(key)
	});
});

test('a device the server knows loses the stored token and needs none', async () => {
	const token = await visit();
	token.learn(false);
	expect(stored.has(KEY)).toBe(false);
	expect(token.value).toBe('');
	expect(token.ready).toBe(true);
});

test.each([true, undefined])('the token stays when the server answers %s', async (answer) => {
	const token = await visit();
	token.learn(answer);
	expect(stored.get(KEY)).toBe('s3cret');
	expect(token.needed).toBe(true);
	expect(token.ready).toBe(true);
	token.value = '';
	expect(token.ready).toBe(false);
});

test('nothing is sent before the server has answered', async () => {
	const token = await visit();
	expect(token.ready).toBe(false);
	expect(stored.get(KEY)).toBe('s3cret');
});

test('a typed token is kept only once it was used', async () => {
	stored.clear();
	const token = await visit();
	token.learn(true);
	token.value = 'typed';
	expect(stored.has(KEY)).toBe(false);
	token.remember();
	expect(stored.get(KEY)).toBe('typed');
});
