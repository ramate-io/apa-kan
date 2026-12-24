// Single writer across tabs, including migration and the register/reconcile window.
// The legacy database remains at v1 so open legacy tabs cannot block an upgrade.
import { generate, identify, submit, view } from "./api.js";

const PLAIN = "apakan.key.v1";
const MARKER = "apakan.passkey.v1";
const ACTIVE = "identity:active";
const PENDING = "identity:pending";
const STAGED = "identity:staged";
const ACCOUNT = /^[0-9a-f]{64}$/;
const CONFLICT = "This browser’s account changed. Reload before trying again.";
const CORRUPT = "Could not verify this browser’s saved key. Keep site data and retry.";
export const channel = typeof BroadcastChannel === "function"
	? new BroadcastChannel("apakan.identity") : null;

function exclusive(run) {
	if (!navigator.locks || !crypto.subtle || !globalThis.isSecureContext) {
		throw new Error("Secure browser storage needs HTTPS and a current browser.");
	}
	return navigator.locks.request("apakan.identity", run).catch(error => {
		if (error?.name === "QuotaExceededError") throw new Error("Browser storage is full. Free space and retry.");
		if (error?.name === "AbortError") throw new Error("Browser storage was interrupted. Retry.");
		if (error instanceof DOMException) throw new Error("Browser storage is unavailable. Allow site data and retry.");
		throw error;
	});
}

// A request succeeding does not guarantee that its transaction committed.
async function transaction(mode, run) {
	const db = await new Promise((resolve, reject) => {
		const open = indexedDB.open("apakan", 1);
		open.onupgradeneeded = () => open.result.createObjectStore("keys");
		open.onsuccess = () => resolve(open.result);
		open.onerror = () => reject(open.error);
	});
	try {
		return await new Promise((resolve, reject) => {
			const tx = db.transaction("keys", mode, { durability: "strict" });
			let request;
			tx.oncomplete = () => resolve(request?.result);
			tx.onabort = () => reject(tx.error || new DOMException("Interrupted", "AbortError"));
			try {
				request = run(tx.objectStore("keys"));
			} catch (error) {
				tx.abort();
				reject(error);
			}
		});
	} finally {
		db.close();
	}
}

const read = key => transaction("readonly", store => store.get(key));
const write = run => transaction("readwrite", run);
async function persistent(request = false) {
	try {
		if (await navigator.storage.persisted()) return true;
		// A permission prompt can remain unanswered indefinitely (Firefox).
		return request && await Promise.race([navigator.storage.persist(),
			new Promise(resolve => setTimeout(() => resolve(false), 2000))]);
	} catch {
		return false;
	}
}

function params({ slot, account, vk, iv }) {
	const additionalData = new TextEncoder().encode(JSON.stringify(["apakan.identity.v1", slot, account, vk]));
	return { name: "AES-GCM", iv, additionalData };
}

async function seal(slot, { seed, account, vk }, metadata = {}) {
	const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
	const record = { v: 1, slot, account, vk, key, iv: crypto.getRandomValues(new Uint8Array(12)) };
	const bytes = new TextEncoder().encode(JSON.stringify({ seed, metadata }));
	record.ciphertext = await crypto.subtle.encrypt(params(record), key, bytes);
	return record;
}

async function unseal(slot, record) {
	try {
		if (!record || record.v !== 1 || record.slot !== slot || record.key.extractable) throw new Error();
		const plain = await crypto.subtle.decrypt(params(record), record.key, record.ciphertext);
		const { seed, metadata } = JSON.parse(new TextDecoder().decode(plain));
		const identity = identify(seed, record.account);
		if (identity.vk !== record.vk || identity.account !== record.account) throw new Error();
		return { identity, ...metadata };
	} catch {
		throw new Error(CORRUPT);
	}
}

function protectedRecord(account, credential_id, wrapped, vk) {
	if (!ACCOUNT.test(account) || !/^(?:[0-9a-f]{2})+$/.test(credential_id) ||
		(wrapped && wrapped.credential_id !== credential_id)) throw new Error(CORRUPT);
	return { v: 1, locked: { account, credential_id, wrapped, vk } };
}

// Stage and reread the structured clone from a fresh database connection.
// Only a verified candidate replaces the active copy in one atomic commit.
async function replace(slot, candidate, retirePending = false) {
	candidate.revision = crypto.randomUUID();
	await write(store => store.put(candidate, STAGED));
	const copy = await read(STAGED);
	if (copy?.revision !== candidate.revision) throw new Error(CORRUPT);
	if (candidate.locked) {
		if (JSON.stringify(copy.locked) !== JSON.stringify(candidate.locked)) throw new Error(CORRUPT);
	} else {
		await unseal(slot, copy);
	}
	await write(store => {
		store.put(copy, slot);
		store.delete(STAGED);
		if (retirePending) store.delete(PENDING);
	});
	if (slot === ACTIVE) {
		activeRevision = copy.revision;
		channel?.postMessage("changed");
	} else {
		pendingRevision = copy.revision;
	}
	if (retirePending) pendingRevision = undefined;
}

// Prevent a stale settings tab from overwriting a newer import, lock or claim.
let activeRevision, pendingRevision;
async function unchanged() {
	if ((await read(ACTIVE))?.revision !== activeRevision ||
		(await read(PENDING))?.revision !== pendingRevision ||
		localStorage.getItem(PLAIN) !== null || localStorage.getItem(MARKER) !== null) {
		throw new Error(CONFLICT);
	}
}

async function migrate(active) {
	const plain = localStorage.getItem(PLAIN);
	const marker = localStorage.getItem(MARKER);
	if (plain !== null && marker !== null) throw new Error(CONFLICT);
	if (plain !== null) {
		let identity;
		try {
			identity = identify(plain.trim());
		} catch {
			throw new Error(CORRUPT);
		}
		if (!active) {
			await replace(ACTIVE, await seal(ACTIVE, identity, { label: "" }));
			active = await read(ACTIVE);
		}
		// Also handles interruption between a successful commit and cleanup.
		const saved = await unseal(ACTIVE, active);
		if (saved.identity.vk !== identity.vk || saved.identity.account !== identity.account ||
			localStorage.getItem(PLAIN) !== plain) throw new Error(CONFLICT);
		localStorage.removeItem(PLAIN);
	} else if (marker !== null || !active) {
		let legacy;
		try {
			if (marker !== null) legacy = JSON.parse(marker);
			else {
				const keys = await transaction("readonly", store => store.getAllKeys());
				const accounts = keys.filter(key => ACCOUNT.test(key));
				if (!accounts.length) return;
				// A cleared marker must never turn a protected identity into a guest.
				if (accounts.length > 1) throw new Error();
				legacy = { account: accounts[0] };
			}
			if (!ACCOUNT.test(legacy.account)) throw new Error();
		} catch {
			throw new Error(CORRUPT);
		}
		const raw = await read(legacy.account);
		let wrapped;
		try {
			if (raw !== undefined) wrapped = JSON.parse(raw);
		} catch {
			throw new Error(CORRUPT);
		}
		const credential = legacy.credential_id ?? wrapped?.credential_id;
		if (!active) {
			await replace(ACTIVE, protectedRecord(legacy.account, credential, wrapped));
			active = await read(ACTIVE);
		}
		if (active?.locked?.account !== legacy.account || active.locked.credential_id !== credential ||
			localStorage.getItem(MARKER) !== marker) throw new Error(CONFLICT);
		localStorage.removeItem(MARKER);
	}
}

export function load() {
	return exclusive(async () => {
		// An interrupted pre-commit write was never promoted or registered.
		if (await read(STAGED)) await write(store => store.delete(STAGED));
		await migrate(await read(ACTIVE));
		const active = await read(ACTIVE);
		const pending = await read(PENDING);
		const result = { state: "absent", persistent: await persistent() };
		if (active?.locked) {
			const { account, credential_id, wrapped, vk } = active.locked;
			if (active.v !== 1) throw new Error(CORRUPT);
			result.locked = protectedRecord(account, credential_id, wrapped, vk).locked;
			result.state = "locked";
		} else if (active !== undefined) {
			const { identity, label } = await unseal(ACTIVE, active);
			result.identity = identity;
			result.state = label === undefined ? "ready" : "registering";
		}
		if (pending !== undefined) {
			result.pending = await unseal(PENDING, pending);
			result.state = "pending";
		}
		activeRevision = active?.revision;
		pendingRevision = pending?.revision;
		return result;
	});
}

async function register() {
	await unchanged();
	const { identity, label } = await unseal(ACTIVE, await read(ACTIVE));
	const { account, vk } = identity;
	let current = await view(account);
	if (!current && label !== undefined) {
		try {
			current = await submit(identity, { type: "account.register", label });
		} catch (error) {
			// A lost response is not evidence of a failed commit.
			current = await view(account);
			if (!current) throw error;
		}
	}
	if (current?.id !== account || !current.keys.some(k => k.vk === vk && k.status === "active")) {
		throw new Error("This key is not active on the account.");
	}
	if (label !== undefined) await replace(ACTIVE, await seal(ACTIVE, identity));
	return identity;
}

export function create(label = "") {
	return exclusive(async () => {
		await unchanged();
		if (activeRevision || pendingRevision) throw new Error(CONFLICT);
		await persistent(true);
		await replace(ACTIVE, await seal(ACTIVE, generate(), { label }));
		return register();
	});
}

export const retryRegistration = () => exclusive(register);

// The caller verifies server authorization, asks before switching and proves
// it can unwrap the protected alternative before enabling a passkey lock.
export function save(identity, locked) {
	return exclusive(async () => {
		await unchanged();
		await persistent(true);
		const { seed, account, vk } = identity;
		if (identify(seed, account).vk !== vk) throw new Error(CORRUPT);
		if (locked && (!locked.wrapped || locked.account !== account ||
			(locked.vk && locked.vk !== vk))) throw new Error(CORRUPT);
		const next = locked ? protectedRecord(account, locked.credential_id, locked.wrapped, vk)
			: await seal(ACTIVE, identity);
		await replace(ACTIVE, next, (await read(PENDING))?.vk === vk);
	});
}

export function startPending(kind, data = {}) {
	return exclusive(async () => {
		await unchanged();
		if (pendingRevision || !["link", "email"].includes(kind)) throw new Error(CONFLICT);
		await persistent(true);
		await replace(PENDING, await seal(PENDING, generate(), { kind, data }));
		return unseal(PENDING, await read(PENDING));
	});
}

export function updatePending({ identity, kind, data }) {
	return exclusive(async () => {
		await unchanged();
		const current = await unseal(PENDING, await read(PENDING));
		if (current.kind !== kind || current.identity.vk !== identity.vk) throw new Error(CONFLICT);
		await replace(PENDING, await seal(PENDING, identity, { kind, data }));
	});
}

export function clearPending() {
	return exclusive(async () => {
		await unchanged();
		await write(store => store.delete(PENDING));
		pendingRevision = undefined;
	});
}

export function forget() {
	return exclusive(async () => {
		await unchanged();
		// All local signing material, including v1 passkey copies. Never a server write.
		await write(store => store.clear());
		activeRevision = pendingRevision = undefined;
		channel?.postMessage("changed");
	});
}
