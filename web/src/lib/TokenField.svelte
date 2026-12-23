<script lang="ts">
	import { Field, Input, Text } from '@dorsk/tsumikit';
	import type { ComponentProps } from 'svelte';
	import { machineToken } from './access.svelte.ts';
	import { m } from './paraglide/messages.js';

	interface Props {
		id: string;
		hint: string;
		size?: ComponentProps<typeof Input>['size'];
		error?: string;
	}

	let { id, hint, size, error }: Props = $props();
</script>

{#if machineToken.needed}
	<Field label={m.common_machine_token()} for={id} {hint} error={error || undefined}>
		<Input {id} type="password" bind:value={machineToken.value} mono {size} />
	</Field>
{:else if error}
	<Text tone="danger">{error}</Text>
{/if}
