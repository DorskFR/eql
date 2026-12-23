const TOKEN_KEY = 'eql.machine-token';

/** Browsers can block storage, and then throw on the mere mention of it. */
function stored(use: (storage: Storage) => unknown): string {
	try {
		return String(use(localStorage) ?? '');
	} catch {
		return '';
	}
}

/** The server's machine token, which a page needs unless the server vouches for this device. */
class MachineToken {
	value = $state(stored((storage) => storage.getItem(TOKEN_KEY)));
	/** `undefined` until the server has answered or failed to. */
	needed = $state<boolean>();
	/** Whether a request that needs access may be sent. */
	ready = $derived(this.needed === false || (this.needed === true && this.value !== ''));

	learn(needed: boolean) {
		this.needed = needed;
		if (needed) return;
		this.value = '';
		this.remember();
	}

	remember() {
		stored((storage) =>
			this.value ? storage.setItem(TOKEN_KEY, this.value) : storage.removeItem(TOKEN_KEY)
		);
	}
}

export const machineToken = new MachineToken();
