import { machineToken } from './access.svelte.ts';

const ANSWER_MS = 5_000;
const FIRST_RETRY_MS = 5_000;
const LAST_RETRY_MS = 60_000;

interface Answer {
	hmmEndpoint: string | null;
	/** Where this device needs no token; the server checks writes against exactly this origin. */
	tokenFreeOrigin?: string | null;
}

class UiConfig {
	hmmEndpoint = $state<string | null>(null);
	#started = false;
	#retryMs = FIRST_RETRY_MS;

	start() {
		if (this.#started) return;
		this.#started = true;
		void this.#ask();
	}

	async #ask() {
		try {
			const response = await fetch('/api/v1/ui-config', { signal: AbortSignal.timeout(ANSWER_MS) });
			if (!response.ok) throw new Error(response.statusText);
			const answer: Answer = await response.json();
			this.hmmEndpoint = answer.hmmEndpoint;
			machineToken.learn(answer.tokenFreeOrigin !== location.origin);
		} catch {
			machineToken.learn(true);
			setTimeout(() => this.#ask(), this.#retryMs);
			this.#retryMs = Math.min(this.#retryMs * 2, LAST_RETRY_MS);
		}
	}
}

export const uiConfig = new UiConfig();
