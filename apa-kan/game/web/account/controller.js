// One browser session, one immutable game signer. Pending keys and unverified
// imports stay outside the game. Only public state is passed to the renderer.
import * as api from "./api.js";
import * as store from "./store.js";
import * as keys from "./passkey.js";
import * as email from "./email.js";
import { render, showError } from "./ui.js";

let identity, locked, pending, candidate, profile, challenge, confirmAction;
let persistent, running, launch, busy, polling, screen, fields = {}, historyStack = [];
let token = location.hash.match(/^#link=([a-zA-Z0-9_-]{20,128})$/)?.[1];
const linkService = () => import("./link.js");
const publicKey = key => key && ({account: key.account, vk: key.vk});

function show(next, data = {}, push = false) {
	if (push) historyStack.push(screen);
	else if (next !== screen) historyStack = [];
	screen = next;
	fields = data;
	const retryCredential = identity && keys.retryCredential(identity);
	render({
		screen, identity: publicKey(identity), persistent, locked: !!locked,
		profile, back: historyStack.length > 0, retryCredential,
		hasBackup: !!profile?.passkeys.some(b => b.signer_vk === identity?.vk && b.credential_id !== retryCredential),
		...data,
	}, act);
}

function back() {
	candidate = confirmAction = undefined;
	const dest = historyStack.pop();
	if (dest === "settings") return settings();
	screen = dest;
	show(dest);
}

function confirm(title, message, operation) {
	confirmAction = operation;
	show("confirm", {title, message}, true);
}

function play(online = true) {
	if (token && online) return approval();
	const signer = online ? identity : undefined;
	if (running) {
		if (running !== (signer?.vk || "offline")) return location.reload();
	} else {
		running = signer?.vk || "offline";
		globalThis.__apakanTakeIdentity = () => {
			delete globalThis.__apakanTakeIdentity;
			return signer ? JSON.stringify({...signer, credential_id: locked?.credential_id}) : "";
		};
		launch();
	}
	show("game");
}

async function settings(message) {
	if (!identity || pending) return initialize();
	const current = await api.view(identity.account);
	if (!api.active(current, identity)) return show("revoked");
	profile = current;
	const status = await email.commit(identity, "status").catch(() => ({enabled:false}));
	show("settings", {message, mailEnabled:status.enabled, masked:status.masked});
}

async function initialize() {
	const local = await store.load();
	({identity, locked, pending, persistent} = local);
	profile = undefined;
	switch (local.state) {
	case "pending": return resume();
	case "absent": return show("entry");
	case "locked": return show("locked");
	case "registering": return register();
	case "ready": return returning();
	default: throw Error("Unknown storage state. Keep site data and retry.");
	}
}

async function returning() {
	try {
		profile = await api.view(identity.account);
	} catch {
		return show("error", {message:"Your key is saved. Reconnect to check access, or play offline."});
	}
	if (!api.active(profile, identity)) return show("revoked");
	return play();
}

async function register(label) {
	try {
		identity = await (label === undefined ? store.retryRegistration() : store.create(label));
	} catch (error) {
		const local = await store.load();
		if (local.state === "registering") return show("registering", {message:error.message});
		if (local.state === "ready") return location.reload();
		throw error;
	}
	profile = await api.authorized(identity);
	show("backup");
}

async function review(key) {
	const destination = await api.authorized(key);
	candidate = key;
	show("review", {candidate:{...publicKey(key), label:destination.label}}, true);
}

async function activate(key) {
	const destination = await api.authorized(key);
	if ((identity || locked) && key !== candidate) return review(key);
	// Do not turn a locked local copy into automatic access via same-key restore.
	const retainLock = locked?.account === key.account && (!locked.vk || locked.vk === key.vk);
	if (!retainLock) {
		await store.save(key);
		locked = undefined;
	}
	profile = destination;
	identity = key;
	candidate = pending = challenge = undefined;
	show("backup");
}

async function persistClaim(data) {
	const updated = {...pending, data};
	await store.updatePending(updated);
	pending = updated;
}

async function sendCode(address, enroll) {
	if (!enroll && !pending) pending = await store.startPending("email", {email:address});
	challenge = await email.start(enroll ? identity : pending.identity, address, enroll);
	if (!enroll) await persistClaim(challenge);
	show("code", {resendAt:challenge.resendAt});
}

async function verifyCode(code) {
	const accounts = await email.verify(pending?.identity ?? identity, challenge.id, code);
	if (!pending) {
		await email.commit(identity, "enroll", challenge.id);
		challenge = undefined;
		return settings("Recovery email verified.");
	}
	await persistClaim({...pending.data, accounts});
	if (accounts.length > 1) return show("select", {accounts});
	return select(accounts[0]);
}

async function select(account) {
	if (!pending.data.accounts.includes(account)) throw Error("Choose a verified account.");
	// Persist the destination before committing, so a lost response can be reconciled.
	await persistClaim({...pending.data, account});
	await email.commit({...pending.identity, account}, "recover", pending.data.id);
	await persistClaim({account});
	return refreshRecovery();
}

async function refreshRecovery() {
	const key = {...pending.identity, account:pending.data.account};
	const current = await api.view(key.account);
	if (api.active(current, key)) return activate(key);
	const recovery = current?.recovery;
	if (!recovery || recovery.pending_vk !== key.vk || current.server_unix >= recovery.expires_at_unix) {
		return show("ended", {message:"The request expired, was rejected, or didn’t finish. Start a new request with this browser."});
	}
	const eligible = current.server_unix >= recovery.usable_at_unix;
	if (screen !== "pending" || fields.eligible !== eligible) show("pending", {recovery, eligible});
}

async function resume() {
	if (pending.kind === "link") return refreshLink();
	challenge = pending.data;
	if (challenge.account) return refreshRecovery();
	if (challenge.accounts) return show("select", {accounts:challenge.accounts});
	if (!challenge.id) return show("emailClaim");
	show("code", {resendAt:challenge.resendAt});
}

async function cancel() {
	if (pending?.kind === "link") await (await linkService()).cancel(pending);
	if (pending?.kind === "email" && pending.data.account && screen !== "ended") {
		const key = {...pending.identity, account:pending.data.account};
		if (api.active(await api.view(key.account), key)) return activate(key);
		await api.submit(key, {type:"account.recovery_cancel_v2", pending_vk:key.vk});
	}
	if (pending) await store.clearPending();
	pending = challenge = undefined;
	if (identity) return settings();
	show(locked ? "locked" : "entry");
}

async function refreshLink() {
	const service = await linkService();
	const link = await service.poll(pending);
	if (link.account) return activate({...pending.identity, account:link.account});
	if (screen !== "link" || link.status !== fields.link.status || link.proposed !== fields.link.proposed ||
		link.accepted !== fields.link.accepted || link.closed !== fields.link.closed) show("link", {link});
}

function clearLink() {
	token = undefined;
	history.replaceState(null, "", location.pathname + location.search);
}

async function approval() {
	const link = await (await linkService()).inspect(token, identity);
	show("approval", {link});
}

async function decide(approve) {
	const service = await linkService();
	const link = fields.link;
	if (approve) {
		show("approval", {link:{...link,ready:false}, message:"Confirm the account on the requesting device."});
		try { await service.approve(token, identity, link); }
		catch (error) { show("approval", {link}); throw error; }
	} else await service.reject(token, identity, link);
	clearLink();
	return settings(approve ? "Device approved." : "Request rejected.");
}

async function mutate(payload, message) {
	await api.submit(identity, payload);
	return settings(message);
}

async function dispatch(name, value) {
	switch (name) {
	case "go": return show(value, {}, true);
	case "back": return back();
	case "retry": return location.reload();
	case "claim": return show("claim", {}, true);
	case "play": return play();
	case "offline": return play(false);
	case "settings": return settings();
	case "create": return register(value);
	case "register": return register();
	case "confirm": return confirmAction();
	case "unlock":
		identity = await keys.unlock(locked);
		return returning();
	case "backup":
	case "retryBackup": {
		const retry = name === "retryBackup" ? keys.retryCredential(identity) : undefined;
		try { await keys.backup(identity, retry, profile?.passkeys); }
		catch (error) {
			if (error.credential_id) show(screen, {...fields,message:error.message});
			else throw error;
			return;
		}
		profile = await api.authorized(identity);
		return screen === "settings" ? settings("Encrypted backup verified.") : show("backup");
	}
	case "lock": {
		const protection = await keys.protect(identity, value);
		await store.save(identity, protection);
		locked = protection;
		return settings("This browser will ask for a passkey next time.");
	}
	case "auto": return confirm("Allow automatic access?", "Anyone using this browser profile can play as you.", async () => {
		await store.save(identity);
		locked = undefined;
		return settings();
	});
	case "restore": return review(await keys.restore());
	case "import": return review(keys.importKey(value));
	case "phrase": return review(keys.restoreWords(value));
	case "accept": return activate(candidate);
	case "reveal": return show(screen, {secret:screen === "words" ? api.phrase(identity.seed) : keys.exportKey(identity)});
	case "email": return sendCode(value, screen === "emailSetup");
	case "resend": return sendCode(challenge.email, !pending);
	case "verify": return verifyCode(value);
	case "select": return select(value);
	case "cancel": return cancel();
	case "finish": return confirm("Replace all previous keys?", "Every old signing key and backup will stop working.", async () => {
		const key = {...pending.identity, account:pending.data.account};
		await api.submit(key, {type:"account.recovery_finish_v2",pending_vk:key.vk});
		return activate(key);
	});
	case "approveRecovery": return confirm("Approve this device?", "Only approve the exact key you checked. This ends recovery and keeps all current keys.",
		() => mutate({type:"account.recovery_approve_v2",pending_vk:value}, "Device approved."));
	case "rejectRecovery": return confirm("Reject recovery?", "The requesting device will not be authorized.",
		() => mutate(profile.recovery.expires_at_unix ? {type:"account.recovery_cancel_v2",pending_vk:value}
			: {type:"account.recovery_cancel",at_unix:profile.server_unix}, "Recovery cancelled."));
	case "link":
		pending = await store.startPending("link");
		return show("link", {link:await (await linkService()).start(pending)});
	case "consentLink":
		await (await linkService()).consent(pending, fields.link.proposed);
		return refreshLink();
	case "approve": return decide(true);
	case "reject": return decide(false);
	case "forget": return confirm("Forget this browser?", "This removes local access. Make sure another device or backup can restore your account.", async () => {
		await store.forget();
		location.reload();
	});
	case "removeEmail": return confirm("Remove recovery email?", "You won’t be able to recover by email.", async () => {
		await email.commit(identity, "remove");
		return settings();
	});
	case "removeBackup": return confirm("Remove encrypted backup?", "This passkey will no longer restore the key from the server. Keep another recovery method.",
		() => mutate({type:"account.remove_passkey_backup",credential_id:value}, "Backup removed."));
	case "revoke": return confirm("Revoke this signing key?", "Every copy will lose access permanently, including any restored copies.",
		() => mutate({type:"account.revoke_key",vk:value}, "Signing key revoked."));
	}
}

async function act(name, value) {
	if (busy) return;
	busy = true;
	try { await dispatch(name, value); }
	catch (error) { showError(error.message); }
	finally { busy = false; }
}

export async function enter() {
	const started = new Promise(resolve => { launch = resolve; });
	store.channel?.addEventListener("message", () => location.reload());
	window.apakanSettings = () => act("settings");
	await api.ready();
	try { await initialize(); }
	catch (error) { show("error", {message:error.message}); }
	setInterval(async () => {
		if (busy || polling || document.hidden) return;
		polling = true;
		try {
			if (screen === "pending") await refreshRecovery();
			if (screen === "link" && !fields.link.closed) await refreshLink();
		} catch (error) { showError(error.message); }
		finally { polling = false; }
	}, 2000);
	return started;
}
