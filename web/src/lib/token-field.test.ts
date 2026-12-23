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
