import { forgetOldToken } from '#lib/access.svelte.ts';
import { uiConfig } from '#lib/ui-config.svelte.ts';

export const ssr = false;
export const prerender = false;
export const trailingSlash = 'ignore';

export const load = () => {
	forgetOldToken();
	uiConfig.start();
};
