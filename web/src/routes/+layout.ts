import { uiConfig } from '#lib/ui-config.svelte.ts';

export const ssr = false;
export const prerender = false;
export const trailingSlash = 'ignore';

export const load = () => uiConfig.start();
