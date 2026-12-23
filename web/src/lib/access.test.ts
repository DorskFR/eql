import { render } from 'svelte/server';
import { afterEach, expect, test, vi } from 'vitest';
import Devices from '../routes/devices/+page.svelte';
import { access, forgetOldToken } from './access.svelte.ts';

afterEach(() => vi.unstubAllGlobals());

test('a browser that blocks storage still gets the page', () => {
	Object.defineProperty(globalThis, 'localStorage', {
		configurable: true,
		get() {
			throw new DOMException('blocked', 'SecurityError');
		}
	});
	expect(forgetOldToken).not.toThrow();
});

test('the device logs are offered only where the server gives them out', () => {
	for (const [mayEdit, offered, refused] of [
		[undefined, false, false],
		[true, true, false],
		[false, false, true]
	] as const) {
		access.mayEdit = mayEdit;
		const { body } = render(Devices);
		expect(body.includes('<button')).toBe(offered);
		expect(body.includes('Not on this device')).toBe(refused);
	}
});

test('no source of the page knows a token', () => {
	const sources = import.meta.glob<string>(
		['../**/*.{ts,svelte}', '!../**/*.test.ts', '!./paraglide/**', '!./access.svelte.ts'],
		{ query: '?raw', import: 'default', eager: true }
	);
	expect(Object.keys(sources).length).toBeGreaterThan(10);
	for (const [path, source] of Object.entries(sources))
		expect(source, path).not.toMatch(/authorization|machine.?token|type="password"/i);
});
