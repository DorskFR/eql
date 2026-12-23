<script lang="ts">
	import { goto } from '$app/navigation';
	import {
		Badge,
		Button,
		Card,
		Cluster,
		DataTable,
		EmptyState,
		Field,
		Heading,
		Input,
		Modal,
		Spinner,
		Stack,
		Text,
		Timestamp,
		type Column
	} from '@dorsk/tsumikit';
	import { machineToken } from '#lib/access.svelte.ts';
	import { endpoints, type LayoutSummary } from '#lib/api.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { useLayouts } from '#lib/queries.ts';

	const layouts = useLayouts();

	let creating = $state(false);
	let newName = $state('dorskui');
	let busy = $state(false);
	let error = $state('');

	const columns: Column<LayoutSummary>[] = [
		{ key: 'name', label: m.layouts_col_layout(), sortable: true },
		{ key: 'windows', label: m.layouts_col_windows(), align: 'right', sortable: true },
		{ key: 'screen_w', label: m.layouts_col_screen(), sortable: true },
		{ key: 'updated_at', label: m.layouts_col_updated(), sortable: true }
	];

	async function cloneDefault() {
		error = '';
		busy = true;
		try {
			machineToken.remember();
			await endpoints.cloneDefault(machineToken.value, newName.trim());
			creating = false;
			await goto(`/layouts/${encodeURIComponent(newName.trim())}`);
		} catch (cause) {
			error = cause instanceof Error ? cause.message : String(cause);
		} finally {
			busy = false;
		}
	}
</script>

<Stack gap="var(--sp-4)">
	<Cluster justify="space-between">
		<Heading level={2}>{m.layouts_title()}</Heading>
		<Cluster gap="var(--sp-2)">
			{#if layouts.isFetching}<Spinner label={m.common_refreshing()} />{/if}
			<Button variant="primary" onclick={() => (creating = true)}>{m.layouts_clone_default()}</Button>
		</Cluster>
	</Cluster>

	{#if layouts.isPending}
		<Card>
			<Cluster gap="var(--sp-2)">
				<Spinner />
				<Text tone="muted">{m.layouts_loading()}</Text>
			</Cluster>
		</Card>
	{:else if layouts.isError}
		<EmptyState
			title={m.layouts_error_title()}
			description={layouts.error.message}
			icon="alert-circle"
			tone="danger"
			actionLabel={m.common_retry()}
			onAction={() => layouts.refetch()}
		/>
	{:else if layouts.data.length === 0}
		<EmptyState
			title={m.layouts_empty_title()}
			description={m.layouts_empty_description()}
			icon="grid"
			actionLabel={m.layouts_clone_default()}
			onAction={() => (creating = true)}
		/>
	{:else}
		<Card padding="none">
			<DataTable
				{columns}
				rows={layouts.data}
				rowKey={(row) => row.name}
				onrowclick={(row) => goto(`/layouts/${encodeURIComponent(row.name)}`)}
				cellSnippets={{ screen_w: screen, updated_at: updated }}
			/>
		</Card>
	{/if}
</Stack>

{#snippet screen(row: LayoutSummary)}
	<Badge tone="neutral" mono>{row.screen_w}×{row.screen_h}</Badge>
{/snippet}

{#snippet updated(row: LayoutSummary)}
	<Timestamp value={row.updated_at} mode="relative" />
{/snippet}

{#if creating}
	<Modal title={m.layouts_clone_title()} onclose={() => (creating = false)}>
		{#snippet body()}
			<Stack gap="var(--sp-3)">
				<Field label={m.layouts_name_label()} for="new-layout-name">
					<Input id="new-layout-name" bind:value={newName} mono />
				</Field>
				{#if machineToken.needed}
					<Field
						label={m.common_machine_token()}
						for="new-layout-token"
						hint={m.layouts_token_hint()}
						error={error || undefined}
					>
						<Input id="new-layout-token" type="password" bind:value={machineToken.value} mono />
					</Field>
				{:else if error}
					<Text tone="danger">{error}</Text>
				{/if}
			</Stack>
		{/snippet}
		{#snippet footer()}
			<Cluster justify="flex-end" gap="var(--sp-2)">
				<Button variant="ghost" onclick={() => (creating = false)}>{m.layouts_cancel()}</Button>
				<Button
					variant="primary"
					disabled={busy || !newName.trim() || !machineToken.ready}
					onclick={cloneDefault}
				>
					{busy ? m.layouts_creating() : m.layouts_create()}
				</Button>
			</Cluster>
		{/snippet}
	</Modal>
{/if}
