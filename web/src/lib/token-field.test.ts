import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import Devices from '../routes/devices/+page.svelte';
import { machineToken } from './access.svelte.ts';
import TokenField from './TokenField.svelte';

const field = (error?: string) =>
	render(TokenField, { props: { id: 'token', hint: 'hint', error } }).body;

test('the field shows only where the token is needed', () => {
	for (const [needed, shown] of [
		[undefined, false],
		[true, true],
		[false, false]
	] as const) {
		machineToken.needed = needed;
		expect(field().includes('type="password"')).toBe(shown);
		expect(render(Devices).body.includes('devices-token')).toBe(shown);
	}
});

test('an error shows with and without the field', () => {
	for (const needed of [true, false]) {
		machineToken.needed = needed;
		expect(field('no such layout')).toContain('no such layout');
	}
});

test('every page that sends the token has the field', () => {
	const pages = import.meta.glob<string>('../routes/**/*.svelte', {
		query: '?raw',
		import: 'default',
		eager: true
	});
	const sending = Object.keys(pages).filter((path) => pages[path].includes('machineToken.value'));
	expect(sending.sort()).toEqual([
		'../routes/devices/+page.svelte',
		'../routes/layouts/+page.svelte',
		'../routes/layouts/[name]/+page.svelte'
	]);
	for (const path of sending) expect(pages[path], path).toMatch(/<TokenField\s/);
});
