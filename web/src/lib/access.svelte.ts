const TOKEN_KEY = 'eql.machine-token';

const storage = () => (typeof localStorage === 'undefined' ? undefined : localStorage);

/** The server's machine token, which a page needs unless the server knows this device. */
class MachineToken {
	value = $state(storage()?.getItem(TOKEN_KEY) ?? '');
	/** `undefined` until the server has answered. */
	needed = $state<boolean>();
	/** Whether a request that needs access may be sent. */
	ready = $derived(this.needed === false || (this.needed === true && this.value !== ''));

	/** A server that does not say, or does not answer, still wants the token. */
	learn(needed: boolean | undefined) {
		this.needed = needed ?? true;
		if (this.needed) return;
		this.value = '';
		this.remember();
	}

	remember() {
		if (this.value) storage()?.setItem(TOKEN_KEY, this.value);
		else storage()?.removeItem(TOKEN_KEY);
	}
}

export const machineToken = new MachineToken();
