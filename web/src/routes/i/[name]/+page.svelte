<script lang="ts">
	import { page } from '$app/state';
	import '#lib/eq-skin.css';
	import ItemDetail from '#lib/ItemDetail.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const key = $derived(page.params.name ?? '');
</script>

<div class="eq-skin eq-window eq-inspect">
	<a class="eq-back" href="/">{m.item_back()}</a>
	<ItemDetail {key} />
</div>

<style>
	.eq-inspect {
		max-width: 34rem;
		margin: 0 auto;
	}

	.eq-back {
		color: var(--eq-gold-bright);
		font-size: 0.8rem;
		text-decoration: none;
		align-self: flex-start;
	}

	.eq-back:hover {
		text-decoration: underline;
	}
</style>
