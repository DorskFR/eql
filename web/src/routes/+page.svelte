<script lang="ts">
	import { goto } from '$app/navigation';
	import {
		Badge,
		Card,
		Cluster,
		DataTable,
		EmptyState,
		Heading,
		Spinner,
		Stack,
		Text,
		Timestamp,
		type Column
	} from '@dorsk/tsumikit';
	import type { CharacterSummary } from '#lib/api.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { useCharacters } from '#lib/queries.ts';

	const characters = useCharacters();

	const columns: Column<CharacterSummary>[] = [
		{ key: 'name', label: m.home_col_character(), sortable: true },
		{ key: 'server', label: m.home_col_server(), sortable: true },
		{ key: 'last_snapshot_at', label: m.home_col_last_synced(), sortable: true },
		{ key: 'snapshot_count', label: m.home_col_snapshots(), align: 'right', sortable: true }
	];

	const detailPath = (row: CharacterSummary) =>
		`/c/${encodeURIComponent(row.server)}/${encodeURIComponent(row.name)}`;
</script>

<Stack gap="var(--sp-4)">
	<Cluster justify="space-between">
		<Heading level={2}>{m.home_title()}</Heading>
		{#if characters.isFetching}
			<Spinner label={m.common_refreshing()} />
		{/if}
	</Cluster>

	{#if characters.isPending}
		<Card>
			<Cluster gap="var(--sp-2)">
				<Spinner />
				<Text tone="muted">{m.home_loading()}</Text>
			</Cluster>
		</Card>
	{:else if characters.isError}
		<EmptyState
			title={m.home_error_title()}
			description={characters.error.message}
			icon="alert-circle"
			tone="danger"
			actionLabel={m.common_retry()}
			onAction={() => characters.refetch()}
		/>
	{:else}
		<Card padding="none">
			<DataTable
				{columns}
				rows={characters.data}
				rowKey={(row) => `${row.server}/${row.name}`}
				onrowclick={(row) => goto(detailPath(row))}
				cellSnippets={{ last_snapshot_at: lastSynced, snapshot_count: snapshotCount }}
				empty={m.home_empty()}
			/>
		</Card>
	{/if}
</Stack>

{#snippet lastSynced(row: CharacterSummary)}
	{#if row.last_snapshot_at}
		<Timestamp value={row.last_snapshot_at} mode="relative" />
	{:else}
		<Text tone="faint">{m.home_never()}</Text>
	{/if}
{/snippet}

{#snippet snapshotCount(row: CharacterSummary)}
	<Badge tone={row.snapshot_count > 0 ? 'ok' : 'neutral'} mono>{row.snapshot_count}</Badge>
{/snippet}
