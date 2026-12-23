<script lang="ts">
	import '@dorsk/tsumikit/styles/app.css';
	import { QueryClient, QueryClientProvider } from '@tanstack/svelte-query';
	import { page } from '$app/state';
	import { Hmm } from '@dorsk/hmm';
	import { Cluster, Container, Link, Stack, THEME_PREPAINT, ThemePicker } from '@dorsk/tsumikit';
	import { machineToken } from '#lib/access.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';

	let { children } = $props();

	const uiVersion = __UI_VERSION__;

	const queryClient = new QueryClient({
		defaultOptions: {
			queries: { retry: 1, staleTime: 5_000, refetchOnWindowFocus: false }
		}
	});

	let serverVersion = $state('');
	let hmmEndpoint = $state<string | null>(null);
	$effect(() => {
		fetch('/api/v1/version')
			.then((r) => r.json())
			.then((v: { version: string }) => (serverVersion = v.version))
			.catch(() => {});
		fetch('/api/v1/ui-config')
			.then((r) => r.json())
			.then((c: { hmmEndpoint: string | null; tokenNeeded?: boolean }) => {
				hmmEndpoint = c.hmmEndpoint;
				machineToken.learn(c.tokenNeeded);
			})
			.catch(() => machineToken.learn(undefined));
	});
</script>

<svelte:head>
	{@html `<script>${THEME_PREPAINT}</` + `script>`}
</svelte:head>

<QueryClientProvider client={queryClient}>
	<Container pad>
		<Stack gap="var(--sp-4)">
			<Cluster justify="space-between" align="start">
				<Cluster gap="var(--sp-4)">
					<div class="brand">
						<a href="/" class="home">
							<img src="/favicon.svg" alt="" width="28" height="28" />
							<span class="name">{m.app_name()}</span>
						</a>
						<span class="versions">
							{m.version_server({ version: serverVersion || '…' })} ·
							{m.version_ui({ version: uiVersion })}
						</span>
					</div>
					<Link href="/layouts">{m.nav_layouts()}</Link>
					<Link href="/devices">{m.nav_devices()}</Link>
				</Cluster>
				<ThemePicker />
			</Cluster>
			{@render children()}
		</Stack>
	</Container>
</QueryClientProvider>
{#if hmmEndpoint}
	<Hmm
		projectKey="eql"
		endpoint={hmmEndpoint}
		launcher={{ form: 'edge', side: 'right', align: 'center' }}
		context={() => ({ route: page.url.pathname, serverVersion, uiVersion })}
	/>
{/if}

<style>
	.brand {
		display: grid;
		gap: var(--sp-0-5);
	}

	.home {
		display: inline-flex;
		align-items: center;
		gap: var(--sp-2);
		color: inherit;
		text-decoration: none;
	}

	.name {
		font-size: var(--fs-lg);
		font-weight: 700;
	}

	.versions {
		font-size: var(--fs-xs);
		color: var(--text-muted);
		font-variant-numeric: tabular-nums;
	}
</style>
