/** Earlier versions kept the server's machine token here, where any script could read it. */
const OLD_TOKEN_KEY = 'eql.machine-token';

export function forgetOldToken() {
	try {
		localStorage.removeItem(OLD_TOKEN_KEY);
	} catch {
		// Browsers can block storage, and then nothing was stored either.
	}
}

/** Whether the server lets this device change things; `undefined` until it has answered. */
class Access {
	mayEdit = $state<boolean>();
}

export const access = new Access();
