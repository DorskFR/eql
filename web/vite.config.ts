import { paraglideVitePlugin } from '@inlang/paraglide-js';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';
import pkg from './package.json' with { type: 'json' };

declare const process: { env: Record<string, string | undefined> };

export default defineConfig({
	plugins: [
		paraglideVitePlugin({
			project: './project.inlang',
			outdir: './src/lib/paraglide',
			strategy: ['baseLocale'],
			disableAsyncLocalStorage: true,
			outputStructure: 'message-modules'
		}),
		sveltekit({
			preprocess: vitePreprocess(),
			adapter: adapter({ fallback: 'index.html' })
		})
	],
	define: {
		__UI_VERSION__: JSON.stringify(pkg.version)
	},
	server: {
		host: true,
		port: 5273,
		proxy: process.env.EQL_PROXY
			? { '/api': { target: process.env.EQL_PROXY, changeOrigin: true, secure: true } }
			: undefined
	}
});
