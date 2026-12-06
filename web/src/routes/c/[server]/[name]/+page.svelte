<script lang="ts">
	import { page } from '$app/state';
	import { SvelteSet } from 'svelte/reactivity';
	import {
		AutoGrid,
		Badge,
		Button,
		Card,
		Cluster,
		CodeBlock,
		DataTable,
		EmptyState,
		Heading,
		Icon,
		Metric,
		Popover,
		Progress,
		Spinner,
		Stack,
		Tabs,
		Text,
		Timestamp,
		type Column,
		type TabItem
	} from '@dorsk/tsumikit';
	import type { InventoryEntry, ItemClasses, ItemStats, LogEvent, WeaponSummary } from '#lib/api.ts';
	import {
		type BuildRow,
		coin,
		type DropRow,
		duration,
		percent,
		projectAlltime,
		projectAtlas,
		projectQuest,
		type QuestRow,
		rawJson,
		type ShareRow,
		type ZoneRow
	} from '#lib/harvest.ts';
	import { collapseLocations, describeEvent, eventTone } from '#lib/events.ts';
	import {
		type AbilityRow,
		categoryTone,
		clock,
		enemyList,
		type FightRow,
		projectFights
	} from '#lib/fights.ts';
	import ItemDetail from '#lib/ItemDetail.svelte';
	import { bags, filled, groupEntries, paperdoll } from '#lib/inventory.ts';
	import {
		ATTRIBUTES,
		attributeTotals,
		damageDelay,
		equippedTotals,
		gearPairs,
		iconUrl,
		RESISTS,
		wikiUrl,
		type StatRow,
		weaponDamageDelay,
		weaponRatio
	} from '#lib/items.ts';
	import { m } from '#lib/paraglide/messages.js';
	import {
		useBis,
		useCharacter,
		useEvents,
		useFights,
		useHarvest,
		useInventory,
		useStats
	} from '#lib/queries.ts';

	const server = $derived(page.params.server ?? '');
	const name = $derived(page.params.name ?? '');
	const picked = $derived(page.url.searchParams.get('loadout') ?? '');

	const inventory = useInventory(
		() => server,
		() => name,
		() => picked
	);

	const gear = useStats(
		() => server,
		() => name,
		() => picked
	);

	const events = useEvents(
		() => server,
		() => name
	);

	const character = useCharacter(
		() => server,
		() => name
	);

	const who = $derived(character.data?.identity_at ? character.data : null);
	const loadouts = $derived(character.data?.loadouts ?? []);
	/** The profile on screen belongs to the loadout its snapshot was taken in,
	 *  which is not always the one the character is wearing right now. */
	const shown = $derived(loadouts.find((entry) => entry.key === inventory.data?.loadout) ?? null);
	const classes = $derived((shown?.classes ?? who?.classes ?? []).join('/'));
	const shownLevel = $derived(shown?.level ?? who?.level);
	const identityLine = $derived(
		who
			? [m.char_level_classes({ level: shownLevel ?? '', classes }).trim(), who.race, server].filter(Boolean).join(' · ')
			: ''
	);
	const loadoutHref = (key: string) => `?loadout=${encodeURIComponent(key)}`;

	const eventRows = $derived(collapseLocations(events.data?.pages.flat() ?? []));
	const loggedLevel = $derived(
		eventRows.reduce(
			(max, event) => (event.kind === 'level' ? Math.max(max, event.payload.level ?? 0) : max),
			0
		)
	);
	const level = $derived(who?.level ?? loggedLevel);

	const fightPages = useFights(
		() => server,
		() => name
	);

	const fights = $derived(projectFights(fightPages.data?.pages.flat()));
	const openFights = new SvelteSet<string>();

	function toggleFight(key: string) {
		if (!openFights.delete(key)) openFights.add(key);
	}

	const atlasDoc = useHarvest(
		() => server,
		() => name,
		'atlas'
	);
	const questDoc = useHarvest(
		() => server,
		() => name,
		'quest'
	);
	const alltimeDoc = useHarvest(
		() => server,
		() => name,
		'alltime'
	);

	const atlas = $derived(projectAtlas(atlasDoc.data?.doc));
	const quests = $derived(projectQuest(questDoc.data?.doc));
	const alltime = $derived(projectAlltime(alltimeDoc.data?.doc));

	const zoneColumns: Column<ZoneRow>[] = [
		{ key: 'zone', label: m.char_zone(), sortable: true },
		{ key: 'kills', label: m.char_kills(), align: 'right', sortable: true },
		{ key: 'group_kills', label: m.char_group_kills(), align: 'right', sortable: true },
		{ key: 'loots', label: m.char_loots(), align: 'right', sortable: true },
		{
			key: 'coin_copper',
			label: m.char_coin(),
			align: 'right',
			sortable: true,
			get: (row) => coin(row.coin_copper)
		},
		{ key: 'mobs', label: m.char_mobs_seen(), align: 'right', sortable: true }
	];

	const dropColumns: Column<DropRow>[] = [
		{ key: 'item', label: m.char_item(), sortable: true },
		{ key: 'mob', label: m.char_from(), sortable: true },
		{ key: 'zone', label: m.char_zone(), sortable: true },
		{ key: 'count', label: m.char_count(), align: 'right', sortable: true },
		{
			key: 'sold_copper',
			label: m.char_sold_for(),
			align: 'right',
			sortable: true,
			get: (row) => coin(row.sold_copper)
		}
	];

	const questColumns: Column<QuestRow>[] = [
		{ key: 'quest', label: m.char_quest(), sortable: true },
		{ key: 'have', label: m.char_have(), align: 'right', sortable: true },
		{
			key: 'need',
			label: m.char_need(),
			align: 'right',
			sortable: true,
			get: (row) => (row.need === null ? '—' : String(row.need))
		},
		{ key: 'ratio', label: m.char_progress() },
		{ key: 'flags', label: '' }
	];

	const count = (value: number) => value.toLocaleString();
	const rate = (value: number | null) => (value === null ? '—' : value.toFixed(1));

	const buildColumns: Column<BuildRow>[] = [
		{ key: 'build', label: m.char_build(), sortable: true, width: '11rem' },
		{
			key: 'damage',
			label: m.char_damage(),
			align: 'right',
			sortable: true,
			get: (row) => count(row.damage)
		},
		{ key: 'dps', label: m.char_dps(), align: 'right', sortable: true, get: (row) => rate(row.dps) },
		{ key: 'kills', label: m.char_kills(), align: 'right', sortable: true },
		{ key: 'deaths', label: m.char_deaths(), align: 'right', sortable: true },
		{
			key: 'kill_death',
			label: m.char_kill_death(),
			align: 'right',
			sortable: true,
			get: (row) => rate(row.kill_death)
		},
		{ key: 'hits', label: m.char_hits(), align: 'right', sortable: true, get: (row) => count(row.hits) },
		{
			key: 'accuracy',
			label: m.char_accuracy(),
			align: 'right',
			sortable: true,
			get: (row) => percent(row.accuracy)
		},
		{
			key: 'crit_rate',
			label: m.char_crit_rate(),
			align: 'right',
			sortable: true,
			get: (row) => percent(row.crit_rate)
		},
		{ key: 'biggest', label: m.char_biggest_hit(), align: 'right', sortable: true },
		{
			key: 'combat_secs',
			label: m.char_in_combat(),
			align: 'right',
			sortable: true,
			get: (row) => duration(row.combat_secs)
		}
	];

	const abilityColumns: Column<AbilityRow>[] = [
		{ key: 'name', label: m.char_ability(), sortable: true },
		{ key: 'category', label: m.char_type() },
		{
			key: 'total',
			label: m.char_damage(),
			align: 'right',
			sortable: true,
			get: (row) => count(row.total)
		},
		{ key: 'share', label: m.char_share_of_fight() },
		{ key: 'hits', label: m.char_hits(), align: 'right', sortable: true },
		{ key: 'crits', label: m.char_crits(), align: 'right', sortable: true },
		{
			key: 'average',
			label: m.char_average(),
			align: 'right',
			sortable: true,
			get: (row) => rate(row.average)
		},
		{ key: 'biggest', label: m.char_biggest(), align: 'right', sortable: true }
	];

	const eventColumns: Column<LogEvent>[] = [
		{ key: 'at', label: m.char_when() },
		{ key: 'kind', label: m.char_event() },
		{ key: 'detail', label: m.char_detail(), get: describeEvent }
	];

	const stats = $derived(gear.data?.stats);
	const base = $derived(gear.data?.base);
	const vitals = $derived(gear.data?.vitals);
	const attributes = $derived(stats ? gearPairs(stats, ATTRIBUTES) : []);
	const totalAttributes = $derived(base && stats ? attributeTotals(base, stats) : []);
	const resists = $derived(stats ? gearPairs(stats, RESISTS) : []);
	const restricted = $derived(
		(stats?.item_classes.filter((item) => item.classes.length) ?? []).map((item, index) => ({
			...item,
			key: String(index)
		}))
	);

	const signed = (value: number) => (value > 0 ? `+${value}` : String(value));

	const classColumns: Column<ItemClasses>[] = [
		{ key: 'location', label: m.char_slot(), sortable: true },
		{ key: 'name', label: m.char_item(), sortable: true },
		{ key: 'classes', label: m.char_usable_by(), get: (row) => row.classes.join(' ') }
	];

	const coverLabel = (needed: number | null) =>
		needed === null
			? m.char_cover_none()
			: needed === 0
				? m.char_cover_unrestricted()
				: m.char_classes_needed({ n: needed });

	const keyedEntries = $derived(
		(inventory.data?.entries ?? []).map((entry, index) => ({ ...entry, key: String(index) }))
	);
	const groups = $derived(groupEntries(keyedEntries));
	const general = $derived(filled(groups.general));
	const bank = $derived(filled(groups.bank));
	const totals = $derived(equippedTotals(groups.equipped));
	const slotRows = $derived(paperdoll(groups.equipped));
	const generalBags = $derived(bags(keyedEntries.filter((e) => e.location.startsWith('General'))));
	const bankBags = $derived(
		bags(keyedEntries.filter((e) => e.location.startsWith('Bank') || e.location.startsWith('SharedBank')))
	);

	const shortName = (value: string) => value.replace(/ \+\d+$/, '');

	function tooltipLines(entry: InventoryEntry): string[] {
		const s = entry.item?.stats;
		if (!s) return [];
		const lines: string[] = [];
		const pair = (label: string, value: number | null | undefined) => {
			if (value) lines.push(`${label} ${signed(value)}`);
		};
		if (s.damage || s.delay) lines.push(m.char_tooltip_dmg_dly({ damage: s.damage ?? '?', delay: s.delay ?? '?' }));
		pair(m.common_stat_ac(), s.ac);
		pair(m.common_stat_hp(), s.hp);
		pair(m.common_stat_mana_caps(), s.mana);
		for (const [key, label] of ATTRIBUTES) pair(label, s[key as keyof ItemStats] as number | null);
		for (const [key, label] of RESISTS)
			pair(m.common_stat_resist({ resist: label.toUpperCase() }), s[key as keyof ItemStats] as number | null);
		if (s.weight) lines.push(m.char_tooltip_weight({ weight: s.weight }));
		if (s.classes.length) lines.push(s.classes.join(' '));
		return lines;
	}

	const rowKey = (entry: InventoryEntry & { key: string }) => entry.key;

	const brokenIcons = new SvelteSet<string>();

	const tabs: TabItem[] = $derived([
		{ id: 'stats', label: m.char_tab_stats(), icon: 'star' },
		{ id: 'bis', label: m.char_tab_bis(), icon: 'search' },
		{ id: 'general', label: m.char_tab_general({ n: general.length }), icon: 'archive' },
		{ id: 'bank', label: m.char_tab_bank({ n: bank.length }), icon: 'lock' },
		{ id: 'events', label: m.char_tab_events(), icon: 'clock' },
		{ id: 'fights', label: m.char_tab_fights(), icon: 'list' },
		{ id: 'atlas', label: m.char_tab_atlas(), icon: 'grid' },
		{ id: 'quests', label: m.char_tab_quests(), icon: 'bookmark' },
		{ id: 'alltime', label: m.char_tab_lifetime(), icon: 'live' }
	]);

	let tab = $state('general');

	const bis = useBis(
		() => server,
		() => name,
		() => picked,
		() => tab === 'bis'
	);

	const equippedBases = $derived(
		new Set(
			filled(groups.equipped).map((entry) =>
				(entry.item?.name ?? shortName(entry.name)).toLowerCase()
			)
		)
	);

	function candidateLine(stats: ItemStats): string {
		const parts: string[] = [];
		if (stats.damage || stats.delay) {
			const r = stats.damage && stats.delay ? ` (${(stats.damage / stats.delay).toFixed(2)})` : '';
			parts.push(`${stats.damage ?? '?'}/${stats.delay ?? '?'}${r}`);
		}
		const pair = (label: string, value: number | null) => {
			if (value) parts.push(`${label} ${signed(value)}`);
		};
		pair(m.common_stat_ac(), stats.ac);
		pair(m.common_stat_hp(), stats.hp);
		pair(m.common_stat_mana_caps(), stats.mana);
		pair(m.char_stat_haste_caps(), stats.haste);
		for (const [key, label] of ATTRIBUTES) pair(label, stats[key] as number | null);
		return parts.join(' · ');
	}

	const candidateClasses = (stats: ItemStats) => stats.classes.join(' ');
</script>

<div class="eq">
	<Cluster justify="space-between">
		<Cluster gap="var(--sp-3)">
			<Button href="/" variant="ghost" size="sm">{m.common_back()}</Button>
			<Heading level={2}>{name}</Heading>
			{#if who}
				<Badge tone="neutral">{m.char_level_classes({ level: shownLevel ?? '', classes })}</Badge>
			{/if}
			<Badge tone="info">{server}</Badge>
		</Cluster>
		{#if inventory.data}
			<Badge tone="neutral">
				{m.char_last_synced()} <Timestamp value={inventory.data.captured_at} mode="relative" details={false} />
			</Badge>
		{/if}
	</Cluster>

	{#if loadouts.length > 1}
		<Cluster gap="var(--sp-2)">
			<Text variant="caption">{m.char_loadout()}</Text>
			{#each loadouts as entry (entry.key)}
				<Button
					href={loadoutHref(entry.key)}
					size="sm"
					variant={entry.key === shown?.key ? 'primary' : 'ghost'}
				>
					{entry.classes.join('/')}
					{entry.snapshot_count === 0 ? ` · ${m.char_no_dump()}` : ''}
				</Button>
			{/each}
		</Cluster>
	{/if}

	{#if inventory.isPending}
		<Card>
			<Cluster gap="var(--sp-2)">
				<Spinner />
				<Text tone="muted">{m.char_loading_inventory()}</Text>
			</Cluster>
		</Card>
	{:else if inventory.isError}
		<EmptyState
			title={m.char_inventory_error_title()}
			description={inventory.error.message}
			icon="alert-circle"
			tone="danger"
			actionLabel={m.common_retry()}
			onAction={() => inventory.refetch()}
		/>
	{:else}
		<div class="eq-window">
			<div class="eq-sheet">
				<aside class="eq-col">
					<div class="eq-panel eq-identity">
						<div class="eq-name">{name}</div>
						<div class="eq-sub">
							{#if who}
								{identityLine}
							{:else if level}
								{m.char_level({ level })} <span class="eq-faint">{m.char_from_logs()}</span> · {server}
							{:else}
								{server}
							{/if}
						</div>
						{#if !who}
							<div class="eq-faint">
								{m.char_identity_unknown()}
							</div>
						{/if}
					</div>

					<div class="eq-panel">
						{#if vitals && stats}
							<div class="eq-panel-title">{m.char_vitals()}</div>
							<div class="eq-vitals">
								<div class="eq-row">
									<span>{m.common_stat_hp()}</span>
									<span>
										<span class="eq-gearpart eq-green">+{stats.hp}</span>
										<b>{vitals.hp + stats.hp}</b>
									</span>
								</div>
								<div class="eq-row">
									<span>{m.common_stat_mana()}</span>
									<span>
										<span class="eq-gearpart eq-blue">+{stats.mana}</span>
										<b>{(vitals.mana ?? 0) + stats.mana}</b>
									</span>
								</div>
								<div class="eq-row"><span>{m.char_stat_end()}</span><b class="eq-tan">+{stats.endurance}</b></div>
								<div class="eq-row"><span>{m.common_stat_ac()}</span><b class="eq-green">+{stats.ac}</b></div>
								{#if stats.haste}
									<div class="eq-row"><span>{m.char_haste()}</span><b class="eq-green">{stats.haste}%</b></div>
								{/if}
							</div>
							<div class="eq-faint">
								{m.char_vitals_note()}
							</div>
						{:else}
							<div class="eq-panel-title">{m.char_vitals_from_gear()}</div>
							<div class="eq-vitals">
								<div class="eq-row"><span>{m.common_stat_hp()}</span><b class="eq-green">+{stats?.hp ?? totals.hp}</b></div>
								<div class="eq-row"><span>{m.common_stat_mana()}</span><b class="eq-blue">+{stats?.mana ?? totals.mana}</b></div>
								<div class="eq-row"><span>{m.char_stat_end()}</span><b class="eq-tan">+{stats?.endurance ?? 0}</b></div>
								<div class="eq-row"><span>{m.common_stat_ac()}</span><b class="eq-green">+{stats?.ac ?? totals.ac}</b></div>
								{#if stats?.haste}
									<div class="eq-row"><span>{m.char_haste()}</span><b class="eq-green">{stats.haste}%</b></div>
								{/if}
							</div>
						{/if}
					</div>

					<div class="eq-panel">
						{#if totalAttributes.length}
							<div class="eq-panel-title">{m.char_attributes()}</div>
							<div class="eq-vitals">
								{#each totalAttributes as attr (attr.label)}
									<div class="eq-row">
										<span>{attr.label}</span>
										<span>
											{#if attr.gear}<span class="eq-gearpart eq-green">{signed(attr.gear)}</span>{/if}
											<b>{attr.total}</b>
										</span>
									</div>
								{/each}
							</div>
							<div class="eq-faint">
								{m.char_attributes_note()}
							</div>
						{:else}
							<div class="eq-panel-title">{m.char_attributes_from_gear()}</div>
							<div class="eq-vitals">
								{#each attributes as attr (attr.label)}
									<div class="eq-row">
										<span>{attr.label}</span>
										<b class={attr.value > 0 ? 'eq-green' : 'eq-dim'}>{signed(attr.value)}</b>
									</div>
								{/each}
							</div>
						{/if}
					</div>

					<div class="eq-panel">
						<div class="eq-panel-title">{m.char_resists_from_gear()}</div>
						<div class="eq-vitals">
							{#each resists as resist (resist.label)}
								<div class="eq-row">
									<span>{m.common_stat_resist({ resist: resist.label.toUpperCase() })}</span>
									<b class={resist.value > 0 ? 'eq-green' : 'eq-dim'}>{signed(resist.value)}</b>
								</div>
							{/each}
						</div>
					</div>
				</aside>

				<section class="eq-col eq-main">
					<div class="eq-panel">
						<div class="eq-panel-title">
							{m.char_equipment()}
							<span class="eq-faint">{m.char_items_known({ known: totals.known, total: totals.known + totals.unknown })}</span>
						</div>
						<div class="eq-grid">
							{#each slotRows as row, rowIndex (rowIndex)}
								<div class="eq-grid-row">
									{#each row as slot (slot.key)}
										{@render slotCell(slot.label, slot.entry)}
									{/each}
								</div>
							{/each}
						</div>
						<div class="eq-weight">
							<span>{m.char_equipped_weight()}</span>
							<b class="eq-red">{totals.weight}</b>
						</div>
					</div>
				</section>
			</div>

			<Tabs {tabs} bind:value={tab} label={m.char_tabs_label()}>
				{#snippet panel(id)}
					<div class="eq-tabpanel">
						{#if id === 'stats'}
							{@render statsPanel()}
						{:else if id === 'bis'}
							{@render bisPanel()}
						{:else if id === 'events'}
							{@render eventsPanel()}
						{:else if id === 'fights'}
							{@render fightsPanel()}
						{:else if id === 'atlas'}
							{@render atlasPanel()}
						{:else if id === 'quests'}
							{@render questsPanel()}
						{:else if id === 'alltime'}
							{@render alltimePanel()}
						{:else if id === 'general'}
							{@render bagPanel(generalBags, m.char_general_empty())}
						{:else}
							{@render bagPanel(bankBags, m.char_bank_empty())}
						{/if}
					</div>
				{/snippet}
			</Tabs>
		</div>
	{/if}
</div>

{#snippet slotCell(label: string, entry: (InventoryEntry & { key: string }) | null)}
	{#if entry}
		{@const icon = iconUrl(entry.item?.stats)}
		<Popover bare label={entry.name} gap={4}>
			{#snippet trigger()}
				<span class="eq-slot eq-filled">
					{#if icon && !brokenIcons.has(icon)}
						<img
							class="eq-icon"
							src={icon}
							alt={shortName(entry.name)}
							width="40"
							height="40"
							loading="lazy"
							onerror={() => brokenIcons.add(icon)}
						/>
					{:else}
						<span class="eq-slot-name">{shortName(entry.name)}</span>
					{/if}
					{#if entry.upgrade}
						<span class="eq-upgrade">+{entry.upgrade}</span>
					{/if}
					<span class="eq-tooltip">
						<b>{entry.name}</b>
						{#each tooltipLines(entry) as line (line)}
							<span>{line}</span>
						{:else}
							<span class="eq-faint">{m.char_not_in_db()}</span>
						{/each}
					</span>
				</span>
			{/snippet}
			<ItemDetail key={entry.name} pageLink />
		</Popover>
	{:else}
		<div class="eq-slot"><span class="eq-slot-label">{label.toUpperCase()}</span></div>
	{/if}
{/snippet}

{#snippet bisPanel()}
	{#if bis.isPending}
		<div class="eq-panel eq-empty">{m.char_bis_loading()}</div>
	{:else if bis.isError}
		<div class="eq-panel eq-empty">{m.char_bis_error({ error: bis.error.message })}</div>
	{:else}
		<div class="eq-faint eq-bis-note">
			{m.char_bis_note({
				classes: (inventory.data?.classes ?? []).join('/') || m.char_any_class(),
				level: level ? m.char_bis_note_level({ level }) : ''
			})}
		</div>
		<div class="eq-bags">
			{#each bis.data ?? [] as slot (slot.slot)}
				<div class="eq-panel eq-bag">
					<div class="eq-panel-title">{slot.slot}</div>
					{#if slot.candidates.length === 0}
						<div class="eq-faint">{m.char_bis_no_candidates()}</div>
					{:else}
						<div class="eq-bis-list">
							{#each slot.candidates as candidate (candidate.id)}
								{@const icon = iconUrl(candidate.stats)}
								{@const owned = equippedBases.has(candidate.name.toLowerCase())}
								<div class="eq-bis-row" class:eq-bis-owned={owned}>
									{#if icon && !brokenIcons.has(icon)}
										<img
											class="eq-icon eq-bis-icon"
											src={icon}
											alt=""
											width="40"
											height="40"
											loading="lazy"
											onerror={() => brokenIcons.add(icon)}
										/>
									{:else}
										<span class="eq-bis-icon"></span>
									{/if}
									<span class="eq-bis-body">
										<span class="eq-bis-name">
											<Popover bare label={candidate.name} gap={4}>
												{#snippet trigger()}
													<span class="eq-bis-link">{candidate.name}</span>
												{/snippet}
												<ItemDetail key={candidate.name} pageLink />
											</Popover>
											{#if owned}<span class="eq-bis-tag">{m.char_bis_equipped()}</span>{/if}
											<a
												class="eq-bis-wiki"
												href={wikiUrl(candidate.name)}
												target="_blank"
												rel="noopener">{m.char_bis_wiki()}</a>
										</span>
										<span class="eq-bis-stats">{candidateLine(candidate.stats)}</span>
										{#if candidate.stats.classes.length}
											<span class="eq-faint">{candidateClasses(candidate.stats)}</span>
										{/if}
									</span>
								</div>
							{/each}
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/if}
{/snippet}

{#snippet bagPanel(list: ReturnType<typeof bags<InventoryEntry & { key: string }>>, empty: string)}
	{#if list.length === 0}
		<div class="eq-panel eq-empty">{empty}</div>
	{:else}
		<div class="eq-bags">
			{#each list as bag (bag.key)}
				<div class="eq-panel eq-bag">
					<div class="eq-panel-title">
						{bag.label}
						{#if bag.container}
							{@const containerName = bag.container.name}
							· <Popover bare label={containerName} gap={4}>
								{#snippet trigger()}
									<span class="eq-baglink">{containerName}</span>
								{/snippet}
								<ItemDetail key={containerName} pageLink />
							</Popover>
						{/if}
					</div>
					{#if bag.contents.length}
						<div class="eq-bag-grid">
							{#each bag.contents as entry (entry.key)}
								{@render slotCell('', entry)}
							{/each}
						</div>
					{:else if bag.container}
						<div class="eq-faint">{bag.container.slots ? m.char_empty_bag() : m.char_not_container()}</div>
					{/if}
				</div>
			{/each}
		</div>
	{/if}
{/snippet}

{#snippet weaponCard(label: string, weapon: WeaponSummary | null)}
	<Stack gap="var(--sp-1)">
		<Cluster gap="var(--sp-2)">
			<Text variant="caption" tone="muted">{label}</Text>
			{#if weapon}
				{@const weaponName = weapon.name}
				<Popover bare label={weaponName} gap={4}>
					{#snippet trigger()}
						<span class="eq-weaponlink">{weaponName}</span>
					{/snippet}
					<ItemDetail key={weaponName} pageLink />
				</Popover>
				{#if weapon.item_type}
					<Badge size="sm" tone="info">{weapon.item_type}</Badge>
				{/if}
			{:else}
				<Text tone="faint">{m.char_weapon_empty()}</Text>
			{/if}
		</Cluster>
		{#if weapon}
			<Cluster gap="var(--sp-2)">
				<Badge mono>{weaponDamageDelay(weapon)}</Badge>
				<Text variant="caption" tone="muted">{m.char_weapon_ratio({ ratio: weaponRatio(weapon) })}</Text>
			</Cluster>
		{/if}
	</Stack>
{/snippet}

{#snippet statsPanel()}
	{#if gear.isPending}
		<Card>
			<Cluster gap="var(--sp-2)">
				<Spinner />
				<Text tone="muted">{m.char_loading_stats()}</Text>
			</Cluster>
		</Card>
	{:else if gear.isError || !stats}
		<EmptyState
			title={m.char_stats_error_title()}
			description={gear.error?.message ?? m.char_no_snapshot()}
			icon="alert-circle"
			tone="warn"
			actionLabel={m.common_retry()}
			onAction={() => gear.refetch()}
		/>
	{:else}
		<Stack gap="var(--sp-3)">
			<Text variant="caption" tone="faint">
				{m.char_stats_note_merge()}
				{#if vitals}
					{m.char_stats_note_vitals()}
				{:else}
					{m.char_stats_note_gear_only()}
				{/if}
				{m.char_stats_known_items({ known: stats.known_items, total: stats.equipped_count })}
			</Text>

			<AutoGrid min="10rem">
				<Metric label={m.common_stat_ac()} value={stats.ac} icon="lock" tone="info" />
				{#if vitals}
					<Metric label={m.common_stat_hp()} value={vitals.hp + stats.hp} icon="heart" tone="ok" sub={m.char_from_gear({ value: stats.hp })} />
					<Metric
						label={m.common_stat_mana()}
						value={(vitals.mana ?? 0) + stats.mana}
						icon="star"
						tone="info"
						sub={m.char_from_gear({ value: stats.mana })}
					/>
				{:else}
					<Metric label={m.common_stat_hp()} value={stats.hp} icon="heart" tone="ok" />
					<Metric label={m.common_stat_mana()} value={stats.mana} icon="star" tone="info" />
				{/if}
				<Metric label={m.char_endurance()} value={stats.endurance} icon="live" />
				<Metric label={m.char_haste()} value={stats.haste} unit="%" icon="clock" sub={m.char_highest_worn()} />
				<Metric label={m.char_weight()} value={stats.weight} icon="archive" />
			</AutoGrid>

			<AutoGrid min="18rem">
				<Card>
					<Stack gap="var(--sp-3)">
						<Heading level={3} size="sm">{m.char_weapons()}</Heading>
						{@render weaponCard(m.char_primary(), stats.primary)}
						{@render weaponCard(m.char_secondary(), stats.secondary)}
					</Stack>
				</Card>
				<Card>
					<Stack gap="var(--sp-2)">
						<Cluster justify="space-between">
							<Heading level={3} size="sm">{m.char_usable_by()}</Heading>
							<Badge tone={stats.min_classes_needed === null ? 'danger' : 'neutral'}>
								{coverLabel(stats.min_classes_needed)}
							</Badge>
						</Cluster>
						{#if stats.usable_by.length}
							<Cluster gap="var(--sp-2)">
								{#each stats.usable_by as klass (klass)}
									<Badge tone="ok" size="sm">{klass}</Badge>
								{/each}
							</Cluster>
						{:else}
							<Text tone="muted" variant="caption">
								{m.char_no_single_class()}
							</Text>
						{/if}
					</Stack>
				</Card>
			</AutoGrid>

			{#if restricted.length}
				<Card padding="none">
					<DataTable
						columns={classColumns}
						rows={restricted}
						rowKey={(row) => row.key}
						empty={m.char_no_restricted_items()}
						stickyHeader
					/>
				</Card>
			{/if}
		</Stack>
	{/if}
{/snippet}

{#snippet eventsPanel()}
	{#if events.isPending}
		<Card>
			<Cluster gap="var(--sp-2)">
				<Spinner />
				<Text tone="muted">{m.char_loading_events()}</Text>
			</Cluster>
		</Card>
	{:else if events.isError}
		<EmptyState
			title={m.char_events_error_title()}
			description={events.error.message}
			icon="alert-circle"
			tone="warn"
			actionLabel={m.common_retry()}
			onAction={() => events.refetch()}
		/>
	{:else if eventRows.length === 0}
		<EmptyState
			title={m.char_events_empty_title()}
			description={m.char_events_empty_description()}
			icon="clock"
		/>
	{:else}
		<Stack gap="var(--sp-2)">
			<Card padding="none">
				<DataTable
					columns={eventColumns}
					rows={eventRows}
					rowKey={(event) => event.id}
					cellSnippets={{ at: eventWhen, kind: eventKind }}
					empty={m.char_events_empty()}
					stickyHeader
				/>
			</Card>
			<Cluster justify="space-between">
				<Text variant="caption" tone="faint">{m.char_events_count({ n: eventRows.length })}</Text>
				{#if events.hasNextPage}
					<Button
						variant="ghost"
						size="sm"
						loading={events.isFetchingNextPage}
						onclick={() => events.fetchNextPage()}
					>
						{m.common_load_older()}
					</Button>
				{/if}
			</Cluster>
		</Stack>
	{/if}
{/snippet}

{#snippet eventWhen(event: LogEvent)}
	<Timestamp value={event.at} mode="datetime" />
{/snippet}

{#snippet eventKind(event: LogEvent)}
	<Badge tone={eventTone(event)} size="sm">{event.kind}</Badge>
{/snippet}

{#snippet abilityType(row: AbilityRow)}
	<Cluster gap="var(--sp-1)">
		{#if row.category}
			<Badge tone={categoryTone(row.category)} size="sm">{row.category}</Badge>
		{:else}
			<Text tone="faint" variant="caption">—</Text>
		{/if}
		{#if row.proc}
			<Badge tone="neutral" size="sm">{m.char_proc()}</Badge>
		{/if}
	</Cluster>
{/snippet}

{#snippet abilityShare(row: AbilityRow)}
	<Cluster gap="var(--sp-2)" wrap={false}>
		<Progress value={row.share * 100} max={100} size="sm" tone="accent" />
		<Text variant="caption" tone="muted">{percent(row.share)}</Text>
	</Cluster>
{/snippet}

{#snippet fightDetail(row: FightRow)}
	<Stack gap="var(--sp-3)">
		<Cluster gap="var(--sp-2)">
			{#if row.stance}
				<Badge tone="info" size="sm">{m.char_stance({ stance: row.stance })}</Badge>
			{/if}
			{#if row.invocation}
				<Badge tone="info" size="sm">{m.char_invocation({ invocation: row.invocation })}</Badge>
			{/if}
			{#if !row.stance && !row.invocation}
				<Text variant="caption" tone="faint">{m.char_no_stance()}</Text>
			{/if}
		</Cluster>

		<AutoGrid min="9rem">
			<Metric label={m.char_damage_out()} value={count(row.dmg_out)} icon="live" tone="info" sub={m.char_dps_value({ value: rate(row.dps) })} />
			<Metric
				label={m.char_damage_taken()}
				value={count(row.dmg_in)}
				icon="heart"
				tone="danger"
				sub={m.char_per_second({ value: rate(row.taken_per_sec) })}
			/>
			<Metric label={m.char_healing_done()} value={count(row.heal_out)} icon="check-circle" tone="ok" />
			<Metric label={m.char_kills()} value={row.kills} icon="star" tone="ok" sub={m.char_deaths_count({ n: row.deaths })} />
			<Metric
				label={m.char_duration()}
				value={clock(row.span)}
				icon="clock"
				sub={m.char_active({ value: clock(row.active_secs) })}
			/>
		</AutoGrid>

		<Stack gap="var(--sp-1)">
			<Text variant="caption" tone="faint">{m.char_fought()}</Text>
			<Text variant="caption">{enemyList(row.enemies)}</Text>
			{#if row.allies.length}
				<Text variant="caption" tone="faint">{m.char_alongside({ allies: row.allies.join(', ') })}</Text>
			{/if}
		</Stack>

		{#if row.abilities.length}
			<Card padding="none">
				<DataTable
					columns={abilityColumns}
					rows={row.abilities}
					rowKey={(ability) => ability.key}
					cellSnippets={{ category: abilityType, share: abilityShare }}
					empty={m.char_no_damage_breakdown()}
				/>
			</Card>
		{:else}
			<Text variant="caption" tone="faint">
				{m.char_no_damage_landed()}
			</Text>
		{/if}

		{#if row.casts.length}
			<Stack gap="var(--sp-2)">
				<Text variant="caption" tone="faint">{m.char_spells_cast()}</Text>
				<Cluster gap="var(--sp-2)">
					{#each row.casts as cast (cast.key)}
						<Badge size="sm" tone={cast.resists ? 'warn' : 'neutral'}>
							{cast.name} ×{cast.casts}{cast.resists ? ` · ${m.char_resisted({ n: cast.resists })}` : ''}
						</Badge>
					{/each}
				</Cluster>
			</Stack>
		{/if}
	</Stack>
{/snippet}

{#snippet fightCard(row: FightRow)}
	{@const open = openFights.has(row.key)}
	<Card padding="none">
		<button
			type="button"
			class="fight-head"
			aria-expanded={open}
			onclick={() => toggleFight(row.key)}
		>
			<span class="fight-when">
				<Timestamp value={row.at} mode="datetime" />
				<span class="fight-zone">{row.zone ?? m.char_zone_unknown()}</span>
			</span>
			<span class="fight-foes">{enemyList(row.enemies)}</span>
			<span class="fight-figures">
				<span class="fight-fig"><b>{count(row.dmg_out)}</b> {m.char_fig_out()}</span>
				<span class="fight-fig"><b>{count(row.dmg_in)}</b> {m.char_fig_in()}</span>
				<span class="fight-fig"><b>{rate(row.dps)}</b> {m.char_fig_dps()}</span>
				<span class="fight-fig"><b>{row.kills}</b> {m.char_fig_kills({ n: row.kills })}</span>
				{#if row.deaths}
					<span class="fight-fig fight-bad"><b>{row.deaths}</b> {m.char_fig_deaths({ n: row.deaths })}</span>
				{/if}
				<span class="fight-fig">{clock(row.span)}</span>
			</span>
			<Icon name={open ? "chevron-up" : "chevron-down"} />
		</button>
		{#if open}
			<div class="fight-body">{@render fightDetail(row)}</div>
		{/if}
	</Card>
{/snippet}

{#snippet fightsPanel()}
	{#if fightPages.isPending}
		<Card>
			<Cluster gap="var(--sp-2)">
				<Spinner />
				<Text tone="muted">{m.char_loading_fights()}</Text>
			</Cluster>
		</Card>
	{:else if fightPages.isError}
		<EmptyState
			title={m.char_fights_error_title()}
			description={fightPages.error.message}
			icon="alert-circle"
			tone="warn"
			actionLabel={m.common_retry()}
			onAction={() => fightPages.refetch()}
		/>
	{:else if !fights.usable}
		<EmptyState
			title={m.char_fights_empty_title()}
			description={m.char_fights_empty_description()}
			icon="list"
		/>
	{:else}
		<Stack gap="var(--sp-3)">
			<Text variant="caption" tone="faint">
				{m.char_fights_note()}
			</Text>

			<AutoGrid min="10rem">
				<Metric label={m.char_fights()} value={fights.totals.fights} icon="list" />
				<Metric label={m.char_damage_out()} value={count(fights.totals.dmg_out)} icon="live" tone="info" />
				<Metric label={m.char_dps()} value={rate(fights.totals.dps)} icon="star" tone="ok" sub={m.char_while_active()} />
				<Metric
					label={m.char_damage_taken()}
					value={count(fights.totals.dmg_in)}
					icon="heart"
					tone="danger"
				/>
				<Metric label={m.char_healing_done()} value={count(fights.totals.heal_out)} icon="check-circle" />
				<Metric
					label={m.char_kills()}
					value={fights.totals.kills}
					icon="check-circle"
					tone="ok"
					sub={m.char_deaths_count({ n: fights.totals.deaths })}
				/>
			</AutoGrid>

			<Stack gap="var(--sp-2)">
				{#each fights.fights as row (row.key)}
					{@render fightCard(row)}
				{/each}
			</Stack>

			<Cluster justify="space-between">
				<Text variant="caption" tone="faint">{m.char_fights_count({ n: fights.fights.length })}</Text>
				{#if fightPages.hasNextPage}
					<Button
						variant="ghost"
						size="sm"
						loading={fightPages.isFetchingNextPage}
						onclick={() => fightPages.fetchNextPage()}
					>
						{m.common_load_older()}
					</Button>
				{/if}
			</Cluster>
		</Stack>
	{/if}
{/snippet}

{#snippet harvestState(
	query: { isPending: boolean; isError: boolean; error: Error | null; refetch: () => void },
	what: string
)}
	{#if query.isPending}
		<Card>
			<Cluster gap="var(--sp-2)">
				<Spinner />
				<Text tone="muted">{m.char_harvest_loading({ what })}</Text>
			</Cluster>
		</Card>
	{:else}
		<EmptyState
			title={m.char_harvest_empty_title({ what })}
			description={m.char_harvest_empty_description()}
			icon="archive"
			actionLabel={m.common_retry()}
			onAction={() => query.refetch()}
		/>
	{/if}
{/snippet}

{#snippet rawFallback(label: string, json: string)}
	<Card>
		<Stack gap="var(--sp-2)">
			<Text variant="caption" tone="muted">
				{m.char_raw_fallback({ label })}
			</Text>
			<CodeBlock code={json} lang="json" wrap copy />
		</Stack>
	</Card>
{/snippet}

{#snippet shareBars(rows: ShareRow[], format: (value: number) => string)}
	<Stack gap="var(--sp-2)">
		{#each rows as row (row.key)}
			<Stack gap="var(--sp-1)">
				<Cluster justify="space-between">
					<Text variant="caption">{row.label}</Text>
					<Text variant="caption" tone="muted">{format(row.value)} · {percent(row.share)}</Text>
				</Cluster>
				<Progress value={row.share * 100} max={100} size="sm" tone="accent" />
			</Stack>
		{/each}
	</Stack>
{/snippet}

{#snippet shareCard(title: string, rows: ShareRow[], format: (value: number) => string)}
	<Card>
		<Stack gap="var(--sp-3)">
			<Heading level={3} size="sm">{title}</Heading>
			{@render shareBars(rows, format)}
		</Stack>
	</Card>
{/snippet}

{#snippet buildCard(row: BuildRow)}
	<Card>
		<Stack gap="var(--sp-3)">
			<Cluster justify="space-between">
				<Heading level={4} size="sm">{row.build}</Heading>
				<Badge tone="info" size="sm" mono>{m.char_dps_value({ value: rate(row.dps) })}</Badge>
			</Cluster>
			<Cluster gap="var(--sp-3)">
				<Text variant="caption" tone="muted">{m.char_damage_value({ value: count(row.damage) })}</Text>
				<Text variant="caption" tone="muted">{m.char_kills_count({ n: row.kills })} · {m.char_deaths_count({ n: row.deaths })}</Text>
				<Text variant="caption" tone="muted">{m.char_in_combat_value({ value: duration(row.combat_secs) })}</Text>
			</Cluster>
			{#if row.sources.length}
				{@render shareBars(row.sources, count)}
			{/if}
			{#if row.stances.length}
				<Stack gap="var(--sp-2)">
					<Text variant="caption" tone="faint">{m.char_stances()}</Text>
					{@render shareBars(row.stances, duration)}
				</Stack>
			{/if}
			{#if row.invocations.length}
				<Stack gap="var(--sp-2)">
					<Text variant="caption" tone="faint">{m.char_invocations()}</Text>
					{@render shareBars(row.invocations, duration)}
				</Stack>
			{/if}
		</Stack>
	</Card>
{/snippet}

{#snippet alltimePanel()}
	{#if !alltimeDoc.data}
		{@render harvestState(alltimeDoc, m.char_what_lifetime())}
	{:else if !alltime.usable}
		{@render rawFallback(m.char_tab_lifetime(), rawJson(alltimeDoc.data))}
	{:else}
		<Stack gap="var(--sp-3)">
			<Cluster justify="space-between">
				<Text variant="caption" tone="faint">
					{m.char_alltime_note({ n: alltime.builds.length })}
				</Text>
				<Badge tone="neutral">
					{m.char_harvested()} <Timestamp value={alltimeDoc.data.captured_at} mode="relative" details={false} />
				</Badge>
			</Cluster>

			<AutoGrid min="10rem">
				<Metric label={m.char_damage()} value={count(alltime.totals.damage)} icon="live" tone="info" />
				<Metric
					label={m.char_dps()}
					value={rate(alltime.totals.dps)}
					icon="star"
					tone="ok"
					sub={m.char_while_in_combat()}
				/>
				<Metric label={m.char_kills()} value={alltime.totals.kills} icon="check-circle" tone="ok" />
				<Metric label={m.char_deaths()} value={alltime.totals.deaths} icon="x-circle" tone="danger" />
				<Metric
					label={m.char_accuracy()}
					value={percent(alltime.totals.accuracy)}
					icon="eye"
					sub={m.char_swings({
						hits: count(alltime.totals.hits),
						total: count(alltime.totals.hits + alltime.totals.misses)
					})}
				/>
				<Metric
					label={m.char_in_combat()}
					value={duration(alltime.totals.combat_secs)}
					icon="clock"
					sub={m.char_biggest_hit_value({ value: alltime.totals.biggest })}
				/>
			</AutoGrid>

			<Card padding="none">
				<DataTable
					columns={buildColumns}
					rows={alltime.builds}
					rowKey={(row) => row.key}
					empty={m.char_no_builds()}
					stickyHeader
				/>
			</Card>

			<AutoGrid min="18rem">
				{#if alltime.sources.length}
					{@render shareCard(m.char_damage_sources(), alltime.sources, count)}
				{/if}
				{#if alltime.stances.length}
					{@render shareCard(m.char_stance_time(), alltime.stances, duration)}
				{/if}
				{#if alltime.invocations.length}
					{@render shareCard(m.char_invocation_time(), alltime.invocations, duration)}
				{/if}
			</AutoGrid>

			{#if alltime.builds.length > 1}
				<Stack gap="var(--sp-2)">
					<Heading level={3} size="sm">{m.char_build_by_build()}</Heading>
					<AutoGrid min="18rem">
						{#each alltime.builds as row (row.key)}
							{@render buildCard(row)}
						{/each}
					</AutoGrid>
				</Stack>
			{/if}
		</Stack>
	{/if}
{/snippet}

{#snippet atlasPanel()}
	{#if !atlasDoc.data}
		{@render harvestState(atlasDoc, m.char_what_atlas())}
	{:else if !atlas.usable}
		{@render rawFallback(m.char_tab_atlas(), rawJson(atlasDoc.data))}
	{:else}
		<Stack gap="var(--sp-3)">
			<Cluster justify="space-between">
				<Text variant="caption" tone="faint">
					{m.char_atlas_note({ n: atlas.zones.length })}
				</Text>
				<Badge tone="neutral">
					{m.char_harvested()} <Timestamp value={atlasDoc.data.captured_at} mode="relative" details={false} />
				</Badge>
			</Cluster>

			<AutoGrid min="10rem">
				<Metric label={m.char_kills()} value={atlas.kills} icon="star" tone="ok" />
				<Metric label={m.char_group_kills()} value={atlas.group_kills} icon="users" />
				<Metric label={m.char_loots()} value={atlas.loots} icon="archive" tone="info" />
				<Metric label={m.char_coin()} value={coin(atlas.coin_copper)} icon="tag" />
			</AutoGrid>

			<Card padding="none">
				<DataTable
					columns={zoneColumns}
					rows={atlas.zones}
					rowKey={(row) => row.key}
					empty={m.char_no_zones()}
					stickyHeader
				/>
			</Card>

			{#if atlas.top_drops.length}
				<Stack gap="var(--sp-2)">
					<Heading level={3} size="sm">{m.char_top_drops()}</Heading>
					<Card padding="none">
						<DataTable
							columns={dropColumns}
							rows={atlas.top_drops}
							rowKey={(row) => row.key}
							cellSnippets={{ item: dropItem }}
							empty={m.char_no_drops()}
							stickyHeader
						/>
					</Card>
				</Stack>
			{/if}
		</Stack>
	{/if}
{/snippet}

{#snippet dropItem(row: DropRow)}
	<Popover bare label={row.item} gap={4}>
		{#snippet trigger()}
			<span class="eq-droplink">{row.item}</span>
		{/snippet}
		<ItemDetail key={row.item} pageLink />
	</Popover>
{/snippet}

{#snippet questProgress(row: QuestRow)}
	{#if row.ratio === null}
		<Text tone="faint" variant="caption">{m.char_collected({ n: row.have })}</Text>
	{:else}
		<Progress value={row.ratio * 100} max={100} size="sm" tone={row.ratio >= 1 ? 'success' : 'accent'} />
	{/if}
{/snippet}

{#snippet questFlags(row: QuestRow)}
	<Cluster gap="var(--sp-2)">
		{#if row.tracked}
			<Badge tone="info" size="sm">{m.char_tracked()}</Badge>
		{/if}
		{#if row.confirmed}
			<Badge tone="ok" size="sm">{m.char_completed()}</Badge>
		{/if}
	</Cluster>
{/snippet}

{#snippet questsPanel()}
	{#if !questDoc.data}
		{@render harvestState(questDoc, m.char_what_quest())}
	{:else if !quests.usable}
		{@render rawFallback(m.char_tab_quests(), rawJson(questDoc.data))}
	{:else}
		<Stack gap="var(--sp-3)">
			<Cluster justify="space-between">
				<Text variant="caption" tone="faint">
					{m.char_quests_note()}
				</Text>
				<Badge tone="neutral">
					{m.char_harvested()} <Timestamp value={questDoc.data.captured_at} mode="relative" details={false} />
				</Badge>
			</Cluster>

			<Cluster gap="var(--sp-3)">
				<Metric label={m.char_on_the_list()} value={quests.quests.length} icon="list" />
				<Metric label={m.char_confirmed_complete()} value={quests.confirmed} icon="check-circle" tone="ok" />
			</Cluster>

			<Card padding="none">
				<DataTable
					columns={questColumns}
					rows={quests.quests}
					rowKey={(row) => row.key}
					cellSnippets={{ ratio: questProgress, flags: questFlags }}
					empty={m.char_no_quests()}
					stickyHeader
				/>
			</Card>
		</Stack>
	{/if}
{/snippet}

<style>
	.eq {
		display: flex;
		flex-direction: column;
		gap: var(--sp-4, 1rem);
	}

	.eq-window {
		border-radius: 4px;
		--eq-gold: #96825a;
		--eq-gold-bright: #c9b37a;
		--eq-text: #d8cfae;
		--eq-green: #4ade4a;
		--eq-blue: #7db4f0;
		--eq-red: #e05252;
		--eq-panel: #1a1a1d;
		color: var(--eq-text);
		font-family: Georgia, 'Times New Roman', serif;
		background:
			radial-gradient(ellipse 80% 50% at 20% 10%, rgba(90, 90, 100, 0.25), transparent 60%),
			radial-gradient(ellipse 60% 40% at 80% 80%, rgba(70, 70, 85, 0.2), transparent 60%),
			radial-gradient(ellipse 40% 30% at 60% 30%, rgba(110, 110, 120, 0.12), transparent 70%),
			repeating-linear-gradient(
				115deg,
				#232326 0px,
				#1c1c1f 3px,
				#232327 7px,
				#18181b 11px,
				#212124 16px
			);
		border: 2px solid #3a3a3e;
		border-top-color: #55555a;
		border-left-color: #4a4a4f;
		outline: 1px solid #0c0c0e;
		box-shadow:
			inset 0 0 0 1px #0c0c0e,
			0 4px 18px rgba(0, 0, 0, 0.6);
		padding: var(--sp-3, 0.75rem);
		display: flex;
		flex-direction: column;
		gap: var(--sp-3, 0.75rem);
	}

	.eq-sheet {
		display: grid;
		grid-template-columns: minmax(13rem, 16rem) 1fr;
		gap: var(--sp-3, 0.75rem);
		align-items: start;
	}

	@media (max-width: 44rem) {
		.eq-sheet {
			grid-template-columns: 1fr;
		}
	}

	.eq-col {
		display: flex;
		flex-direction: column;
		gap: var(--sp-3, 0.75rem);
		min-width: 0;
	}

	.eq-panel {
		background: linear-gradient(160deg, #1d1d20, #151517 70%);
		border: 1px solid #060607;
		border-bottom-color: #48484d;
		border-right-color: #3c3c41;
		box-shadow:
			inset 0 1px 4px rgba(0, 0, 0, 0.7),
			inset 0 0 0 1px rgba(120, 110, 80, 0.12);
		border-radius: 2px;
		padding: 0.6rem 0.7rem;
	}

	.eq-panel-title {
		font-size: 0.72rem;
		letter-spacing: 0.08em;
		text-transform: uppercase;
		color: var(--eq-gold-bright);
		border-bottom: 1px solid rgba(150, 130, 90, 0.35);
		padding-bottom: 0.3rem;
		margin-bottom: 0.5rem;
		display: flex;
		justify-content: space-between;
		gap: 0.5rem;
		flex-wrap: wrap;
	}

	.eq-identity .eq-name {
		font-size: 1.3rem;
		color: var(--eq-gold-bright);
		text-shadow: 0 1px 2px #000;
	}

	.eq-sub {
		font-size: 0.8rem;
		color: var(--eq-text);
	}

	.eq-faint {
		color: #8a8470;
		font-size: 0.72rem;
		text-transform: none;
		letter-spacing: normal;
	}

	.eq-vitals {
		display: flex;
		flex-direction: column;
		gap: 0.15rem;
		font-size: 0.85rem;
	}

	.eq-row {
		display: flex;
		justify-content: space-between;
	}

	.eq-green {
		color: var(--eq-green);
	}
	.eq-blue {
		color: var(--eq-blue);
	}
	.eq-red {
		color: var(--eq-red);
	}
	.eq-tan {
		color: var(--eq-text);
	}
	.eq-dim {
		color: #6f6a5a;
	}

	.eq-gearpart {
		font-size: 0.7rem;
		margin-right: 0.35rem;
	}

	.eq-grid {
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
	}

	.eq-grid-row {
		display: flex;
		gap: 0.4rem;
		flex-wrap: wrap;
	}

	.eq-slot {
		position: relative;
		width: 3.5rem;
		height: 3.5rem;
		flex: 0 0 auto;
		display: flex;
		align-items: center;
		justify-content: center;
		text-align: center;
		padding: 0.25rem;
		background: linear-gradient(150deg, #212124, #101012 80%);
		border: 2px solid #050506;
		border-bottom-color: #4c4c52;
		border-right-color: #3e3e44;
		box-shadow: inset 0 2px 6px rgba(0, 0, 0, 0.8);
		border-radius: 2px;
		text-decoration: none;
	}

	.eq-slot-label {
		color: #55524a;
		font-size: 0.5rem;
		letter-spacing: 0.04em;
		overflow-wrap: anywhere;
	}

	.eq-filled {
		cursor: pointer;
	}

	.eq-filled:hover {
		outline: 1px solid var(--eq-gold-bright);
	}

	.eq-slot-name {
		color: var(--eq-text);
		font-size: 0.55rem;
		line-height: 1.1;
		overflow: hidden;
		display: -webkit-box;
		-webkit-line-clamp: 4;
		line-clamp: 4;
		-webkit-box-orient: vertical;
	}

	.eq-icon {
		width: 40px;
		height: 40px;
		image-rendering: pixelated;
	}

	.eq-upgrade {
		position: absolute;
		top: 2px;
		right: 3px;
		color: var(--eq-gold-bright);
		font-size: 0.62rem;
		text-shadow: 0 1px 1px #000;
	}

	.eq-tooltip {
		display: none;
		position: absolute;
		z-index: 30;
		bottom: calc(100% + 4px);
		left: 50%;
		transform: translateX(-50%);
		min-width: 11rem;
		max-width: 16rem;
		flex-direction: column;
		gap: 0.1rem;
		padding: 0.5rem 0.6rem;
		font-size: 0.72rem;
		text-align: left;
		color: var(--eq-text);
		background: #131315;
		border: 1px solid var(--eq-gold);
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.8);
	}

	.eq-tooltip b {
		color: var(--eq-gold-bright);
	}

	.eq-filled:hover .eq-tooltip {
		display: flex;
	}

	.eq-weight {
		margin-top: 0.6rem;
		display: flex;
		justify-content: space-between;
		font-size: 0.75rem;
		letter-spacing: 0.08em;
		border-top: 1px solid rgba(150, 130, 90, 0.35);
		padding-top: 0.4rem;
	}

	.eq-bags {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr));
		gap: 0.6rem;
	}

	.eq-bag-grid {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
	}

	.eq-baglink {
		color: var(--eq-gold-bright);
		text-decoration: none;
		cursor: pointer;
	}

	.eq-baglink:hover {
		text-decoration: underline;
	}

	.eq-weaponlink,
	.eq-droplink {
		color: var(--accent, #c9b37a);
		cursor: pointer;
	}

	.eq-weaponlink:hover,
	.eq-droplink:hover {
		text-decoration: underline;
	}

	.eq-bis-note {
		margin-bottom: 0.6rem;
	}

	.eq-bis-list {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
	}

	.eq-bis-row {
		display: flex;
		gap: 0.5rem;
		align-items: center;
		padding: 0.25rem 0.3rem;
		border: 1px solid transparent;
		border-radius: 2px;
		text-decoration: none;
		color: var(--eq-text);
	}

	.eq-bis-row:hover {
		border-color: var(--eq-gold-bright);
		background: rgba(150, 130, 90, 0.08);
	}

	.eq-bis-owned {
		background: rgba(74, 222, 74, 0.06);
	}

	.eq-bis-icon {
		width: 28px;
		height: 28px;
		flex: 0 0 auto;
	}

	.eq-bis-body {
		display: flex;
		flex-direction: column;
		gap: 0.05rem;
		min-width: 0;
	}

	.eq-bis-name {
		color: var(--eq-gold-bright);
		font-size: 0.8rem;
	}

	.eq-bis-link {
		color: var(--eq-gold-bright);
		text-decoration: none;
		cursor: pointer;
	}

	.eq-bis-link:hover {
		text-decoration: underline;
	}

	.eq-bis-wiki {
		color: #8a8470;
		font-size: 0.65rem;
		text-decoration: none;
		margin-left: 0.45rem;
	}

	.eq-bis-wiki:hover {
		color: var(--eq-gold-bright);
		text-decoration: underline;
	}

	.eq-bis-tag {
		color: var(--eq-green);
		font-size: 0.62rem;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		margin-left: 0.4rem;
	}

	.eq-bis-stats {
		font-size: 0.72rem;
	}

	.eq-empty {
		color: #8a8470;
		font-size: 0.85rem;
	}

	.eq-tabpanel {
		padding-top: var(--sp-2, 0.5rem);
	}

	.fight-head {
		width: 100%;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--sp-2, 0.5rem) var(--sp-3, 0.75rem);
		padding: var(--sp-3, 0.75rem);
		background: none;
		border: 0;
		color: inherit;
		font: inherit;
		text-align: left;
		cursor: pointer;
	}

	.fight-head:hover,
	.fight-head:focus-visible {
		background: var(--surface-2, rgba(255, 255, 255, 0.04));
	}

	.fight-when {
		display: flex;
		flex-direction: column;
		gap: 0.1rem;
		min-width: 0;
	}

	.fight-zone {
		font-size: 0.75rem;
		color: var(--text-muted, #8a8470);
	}

	.fight-foes {
		flex: 1 1 12rem;
		min-width: 0;
		font-size: 0.8rem;
		color: var(--text-muted, #8a8470);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.fight-figures {
		display: flex;
		flex-wrap: wrap;
		gap: 0.35rem 0.75rem;
		font-size: 0.8rem;
		color: var(--text-muted, #8a8470);
	}

	.fight-fig b {
		color: var(--text, inherit);
		font-variant-numeric: tabular-nums;
	}

	.fight-bad b {
		color: var(--danger, #e05252);
	}

	.fight-body {
		padding: 0 var(--sp-3, 0.75rem) var(--sp-3, 0.75rem);
	}
</style>
