<script lang="ts">
	import { Timestamp } from '@dorsk/tsumikit';
	import '#lib/eq-skin.css';
	import type { ItemStats } from '#lib/api.ts';
	import { ATTRIBUTES, iconUrl, itemPath, flags, ratio, RESISTS, wikiUrl } from '#lib/items.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { useItem } from '#lib/queries.ts';

	let { key, pageLink = false }: { key: string; pageLink?: boolean } = $props();

	const item = useItem(() => key);

	const stats = $derived(item.data?.stats);
	const icon = $derived(iconUrl(stats));
	let brokenIcon = $state('');

	const title = $derived(
		item.data ? `${item.data.name}${item.data.upgrade ? ` +${item.data.upgrade}` : ''}` : key
	);

	const signed = (value: number) => (value > 0 ? `+${value}` : String(value));

	const statLine = (s: ItemStats, keys: readonly (readonly [keyof ItemStats, string])[]) =>
		keys
			.map(([k, label]) => ({ label, value: s[k] as number | null }))
			.filter((pair) => pair.value)
			.map((pair) => `${pair.label}: ${signed(pair.value as number)}`)
			.join('  ');

	const vitalsLine = (s: ItemStats) =>
		statLine(s, [
			['hp', m.common_stat_hp()],
			['mana', m.common_stat_mana_caps()],
			['endurance', m.item_stat_end()],
			['hp_regen', m.item_stat_hp_regen()],
			['mana_regen', m.item_stat_mana_regen()]
		] as const);

	const resistLine = (s: ItemStats) =>
		statLine(s, RESISTS.map(([k, label]) => [k, m.common_stat_resist({ resist: label.toUpperCase() })] as const));
</script>

{#if item.isPending}
	<div class="eq-skin eq-panel eq-faint">{m.item_loading()}</div>
{:else if item.isError || !stats}
	<div class="eq-skin eq-panel">
		<div class="eq-title">{decodeURIComponent(key)}</div>
		<div class="eq-faint">
			{m.item_not_found()}
		</div>
	</div>
{:else}
	<div class="eq-skin eq-panel">
		<div class="eq-head">
			{#if icon && brokenIcon !== icon}
				<img
					class="eq-icon"
					src={icon}
					alt=""
					width="40"
					height="40"
					onerror={() => (brokenIcon = icon)}
				/>
			{/if}
			<span class="eq-title">{title}</span>
		</div>

		{#if flags(stats).length}
			<div class="eq-line eq-flags">{flags(stats).map((f) => f.toUpperCase()).join('  ')}</div>
		{/if}
		{#if stats.slots.length}
			<div class="eq-line">{m.item_slot({ slots: stats.slots.join(' ') })}</div>
		{/if}
		{#if stats.item_type}
			<div class="eq-line">
				{m.item_skill({ skill: stats.item_type })}{stats.delay ? `  ${m.item_atk_delay({ delay: stats.delay })}` : ''}
			</div>
		{/if}
		{#if stats.damage}
			<div class="eq-line">{m.item_dmg({ damage: stats.damage })}{ratio(stats) ? `  ${m.item_ratio({ ratio: ratio(stats) })}` : ''}</div>
		{/if}
		{#if stats.backstab}
			<div class="eq-line">{m.item_backstab({ damage: stats.backstab })}</div>
		{/if}
		{#if stats.range}
			<div class="eq-line">{m.item_range({ range: stats.range })}</div>
		{/if}
		{#if stats.ac}
			<div class="eq-line">{m.item_ac({ ac: stats.ac })}</div>
		{/if}
		{#if statLine(stats, ATTRIBUTES)}
			<div class="eq-line">{statLine(stats, ATTRIBUTES)}</div>
		{/if}
		{#if vitalsLine(stats)}
			<div class="eq-line">{vitalsLine(stats)}</div>
		{/if}
		{#if resistLine(stats)}
			<div class="eq-line">{resistLine(stats)}</div>
		{/if}
		{#if stats.haste}
			<div class="eq-line">{m.item_haste({ haste: stats.haste })}</div>
		{/if}
		{#if stats.weight_reduction}
			<div class="eq-line">{m.item_weight_reduction({ value: stats.weight_reduction })}</div>
		{/if}
		{#if stats.capacity}
			<div class="eq-line">
				{m.item_capacity({ capacity: stats.capacity })}{stats.size_capacity
					? `  ${m.item_size_capacity({ capacity: stats.size_capacity })}`
					: ''}
			</div>
		{/if}
		{#if stats.charges}
			<div class="eq-line">{m.item_charges({ charges: stats.charges })}</div>
		{/if}
		{#if stats.weight !== null || stats.size}
			<div class="eq-line">
				{stats.weight !== null ? m.item_weight({ weight: stats.weight }) : ''}{stats.size
					? `  ${m.item_size({ size: stats.size })}`
					: ''}
			</div>
		{/if}
		<div class="eq-line">{m.item_class({ classes: stats.classes.length ? stats.classes.join(' ') : m.item_all() })}</div>
		<div class="eq-line">{m.item_race({ races: stats.races.length ? stats.races.join(' ') : m.item_all() })}</div>
		{#if stats.deity}
			<div class="eq-line">{m.item_deity({ deity: stats.deity })}</div>
		{/if}

		{#each stats.effects as effect (effect.name)}
			<div class="eq-line eq-effect">
				{effect.kind === 'worn' ? m.item_worn_effect({ name: effect.name }) : m.item_effect({ name: effect.name })}
				{#if effect.casting_time}{m.item_casting_time({ time: effect.casting_time })}{/if}
				{#if effect.level}{m.item_effect_level({ level: effect.level })}{/if}
				{#if effect.cooldown_seconds}{m.item_cooldown({ seconds: effect.cooldown_seconds })}{/if}
				{#if effect.restriction}<span class="eq-faint"> {effect.restriction}</span>{/if}
			</div>
		{/each}
		{#if stats.focus_effect}
			<div class="eq-line eq-effect">{m.item_focus_effect({ name: stats.focus_effect })}</div>
		{/if}
		{#if stats.required_level}
			<div class="eq-line">{m.item_required_level({ level: stats.required_level })}</div>
		{/if}
		{#if stats.era}
			<div class="eq-line eq-faint">{m.item_era({ era: stats.era })}</div>
		{/if}

		<div class="eq-foot">
			{#if item.data?.upgrade}
				<span>{m.item_merge_tier({ tier: item.data.upgrade })}</span>
			{/if}
			{#if item.data}
				<a class="eq-wikilink" href={wikiUrl(item.data.name)} target="_blank" rel="noopener">
					{m.item_view_wiki()}
				</a>
			{/if}
			{#if pageLink}
				<a class="eq-wikilink" href={itemPath(key)}>{m.item_open_page()}</a>
			{/if}
			<span>
				{m.item_scraped()} <Timestamp value={item.data?.scraped_at ?? ''} mode="relative" details={false} />
			</span>
		</div>
	</div>
{/if}

<style>
	.eq-panel {
		color: var(--eq-text);
		/* tsumikit-lint-ignore no-raw-font -- the game's own typeface, not the theme's */
		font-family: var(--eq-font);
		background: var(--eq-inspect);
		border: 1px solid var(--eq-gold);
		box-shadow: var(--eq-inspect-shadow);
		padding: var(--sp-3) var(--sp-3);
		display: flex;
		flex-direction: column;
		gap: var(--sp-1);
		font-size: 0.85rem;
	}

	.eq-head {
		display: flex;
		align-items: center;
		gap: var(--sp-2);
		margin-bottom: var(--sp-1);
	}

	.eq-title {
		color: var(--eq-gold-bright);
		font-size: 1.05rem;
		text-shadow: 0 1px 2px var(--eq-text-shadow);
	}

	.eq-icon {
		width: 40px;
		height: 40px;
		image-rendering: pixelated;
	}

	.eq-line {
		line-height: 1.35;
	}

	.eq-flags {
		letter-spacing: 0.04em;
	}

	.eq-effect {
		color: var(--eq-gold-bright);
	}

	.eq-faint {
		color: var(--eq-faint);
		font-size: 0.75rem;
	}

	.eq-foot {
		margin-top: var(--sp-2);
		padding-top: var(--sp-2);
		border-top: 1px solid var(--eq-rule);
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: var(--sp-1) var(--sp-2);
		color: var(--eq-faint);
		font-size: 0.72rem;
	}

	.eq-wikilink {
		color: var(--eq-faint);
		text-decoration: none;
	}

	.eq-wikilink:hover {
		color: var(--eq-gold-bright);
		text-decoration: underline;
	}
</style>
