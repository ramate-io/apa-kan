// Invoke WebAuthn directly from DOM actions. The account and credential
// encodings and the host-gated wrapped seed are compatible with #109.
import {
	access, authorized, fromPhrase, identify, phrase, prfInput, request, submit, unwrap, wrap,
} from "./api.js";

const FORMAT = "apa-kan/signing-key/v1";
const ALGORITHM = "ML-DSA-65";
const RETRY = "apakan.backup.retry.v1";
const hex = bytes => Array.from(new Uint8Array(bytes), b => b.toString(16).padStart(2, "0")).join("");
function bytes(id) {
	if (!/^(?:[a-f0-9]{2})+$/.test(id)) throw Error("Invalid credential identifier.");
	return Uint8Array.from(id.match(/../g), pair => parseInt(pair, 16));
}
const descriptor = id => ({type: "public-key", id: bytes(id)});

function options() {
	if (!isSecureContext || !window.PublicKeyCredential || !navigator.credentials) {
		throw Error("Passkeys need a secure site and compatible browser. Try a recovery phrase or device link.");
	}
	return {
		challenge: crypto.getRandomValues(new Uint8Array(32)),
		extensions: {prf: {eval: {first: prfInput()}}},
		timeout: 60000,
	};
}

async function credential(method, publicKey) {
	try {
		const result = await navigator.credentials[method]({publicKey});
		if (!result?.rawId?.byteLength) throw Error();
		const first = result.getClientExtensionResults().prf?.results?.first;
		return {
			id: hex(result.rawId),
			account: result.response.userHandle ? hex(result.response.userHandle) : undefined,
			prf: first?.byteLength === 32 ? hex(first) : undefined,
		};
	} catch (error) {
		switch (error.name) {
		case "SecurityError": throw Error("Open the original Apa Kan site to use your passkey.");
		case "InvalidStateError": throw Error("A passkey is already saved here. Choose another provider.");
		case "NotSupportedError": throw Error("This provider can’t use a compatible passkey. Try another provider.");
		default: throw Error("Passkey cancelled or unavailable. Choose a compatible passkey and try again.");
		}
	}
}

function create(account, existing) {
	const short = account.slice(0, 8);
	return credential("create", {
		...options(),
		rp: {name: "Apa Kan", id: location.hostname},
		user: {id: bytes(account), name: "apa-kan-" + short, displayName: "Apa Kan " + short},
		pubKeyCredParams: [-7, -257, -8].map(alg => ({type: "public-key", alg})),
		authenticatorSelection: {residentKey: "required", requireResidentKey: true, userVerification: "required"},
		excludeCredentials: existing.map(b => descriptor(b.credential_id)),
	});
}

async function assertion(id, account) {
	const result = await credential("get", {
		...options(), rpId: location.hostname, userVerification: "required",
		allowCredentials: id ? [descriptor(id)] : [],
	});
	if ((id && id !== result.id) || (account && result.account && result.account !== account)
		|| (!account && result.account?.length !== 64)) {
		throw Error("Choose the passkey for the intended Apa Kan account.");
	}
	if (!result.prf) {
		throw Object.assign(Error("This passkey does not provide PRF encryption. Try another provider or use a recovery phrase."), {unsupportedPrf: true});
	}
	return result;
}

// The retry hint is public metadata only. A new assertion is required for
// every retry. Storage failure here must not prevent backup or local access.
export function retryCredential(identity) {
	try {
		const retry = JSON.parse(sessionStorage.getItem(RETRY));
		if (retry?.account === identity.account && retry.vk === identity.vk) return retry.id;
	} catch {}
}

function remember({account, vk}, id) {
	try {
		if (id) sessionStorage.setItem(RETRY, JSON.stringify({account, vk, id}));
		else sessionStorage.removeItem(RETRY);
	} catch {}
}

async function fetchBackup(account, {id, prf}) {
	const wrapped = await request("/v1/accounts/" + account + "/passkeys/" + id, {
		access_key: access(account, id, prf),
	});
	if (wrapped.credential_id !== id) throw Error("The backup belongs to a different passkey.");
	return wrapped;
}

function decrypt(wrapped, account, prf, expectedVk) {
	let identity;
	try {
		identity = identify(unwrap(wrapped, account, prf), account);
	} catch {
		throw Error("This passkey could not unlock the encrypted backup.");
	}
	if (expectedVk && identity.vk !== expectedVk) throw Error("The backup contains a different signing key.");
	return identity;
}

async function confirmed(identity, key) {
	const {account, vk} = identity;
	const wrapped = await fetchBackup(account, key);
	decrypt(wrapped, account, key.prf, vk);
	return {account, vk, credential_id: key.id, wrapped};
}

export async function backup(identity, credentialId, existing = []) {
	const {account, seed, vk} = identity;
	// Some providers only support PRF on get(), even if create() reported
	// prf.enabled. Never derive a wrapping key from the capability flag.
	let key = credentialId ? await assertion(credentialId, account) : await create(account, existing);
	remember(identity, key.id);
	try {
		if (!key.prf) key = await assertion(key.id, account);
		const profile = await authorized(identity);
		const previous = profile.passkeys.find(b => b.credential_id === key.id);
		// A lost response may mean a successful commit. Reconcile via the
		// authenticated read instead of overwriting an existing credential.
		if (previous && previous.signer_vk !== vk) throw Error("This passkey belongs to another signing key.");
		if (!previous) {
			const wrapped = wrap(seed, account, key.id, key.prf);
			await submit(identity, {type: "account.set_passkey_backup", wrapped});
		}
		const locked = await confirmed(identity, key);
		remember(identity);
		return locked;
	} catch (error) {
		if (error.unsupportedPrf) {
			remember(identity);
			throw error;
		}
		throw Object.assign(Error("Backup not confirmed. " + error.message), {credential_id: key.id});
	}
}

// Prove the new local lock can be opened before discarding automatic access.
export async function protect(identity, credentialId) {
	const key = await assertion(credentialId, identity.account);
	await authorized(identity);
	return confirmed(identity, key);
}

export async function unlock({account, credential_id, wrapped, vk}) {
	const key = await assertion(credential_id, account);
	// Older protected accounts may have only the legacy marker.
	wrapped ??= await fetchBackup(account, key);
	if (wrapped.credential_id !== key.id) throw Error("The saved passkey does not match.");
	return decrypt(wrapped, account, key.prf, vk);
}

export async function restore() {
	const key = await assertion();
	const wrapped = await fetchBackup(key.account, key);
	const identity = decrypt(wrapped, key.account, key.prf);
	await authorized(identity);
	return identity;
}

export function exportKey({account, vk, seed}) {
	return JSON.stringify({format: FORMAT, algorithm: ALGORITHM, account, vk, words: phrase(seed)});
}

export function restoreWords({words, account}) {
	return identify(fromPhrase(words), account?.trim().toLowerCase() || undefined);
}

export function importKey(text) {
	try {
		const data = JSON.parse(text);
		if (data.format !== FORMAT || data.algorithm !== ALGORITHM || typeof data.words !== "string"
			|| !/^[a-f0-9]{64}$/.test(data.account)) throw Error();
		const identity = restoreWords(data);
		if (identity.vk !== data.vk) throw Error();
		return identity;
	} catch {
		// Never surface parser messages containing excerpts of secret input.
		throw Error("Check the exported account, signing key and recovery words.");
	}
}
