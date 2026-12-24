// The URL fragment is a rendezvous reference, never a signing credential.
// The claimant receipt stays inside the encrypted pending browser record.
import { active, proof, qr, request, sign, view } from "./api.js";
import { updatePending } from "./store.js";

const send = (op, token, data = {}) => request("/v1/link", { op, token, ...data });

async function fingerprint(vk) {
	const bytes = Uint8Array.from(vk.match(/../g), byte => parseInt(byte, 16));
	const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
	return Array.from(hash.slice(0, 12), n => n.toString(16).padStart(2, "0"))
		.join("").toUpperCase().match(/..../g).join(" ");
}

export async function start(pending) {
	if (!pending.data.token) {
		pending.data = await send("create", undefined, {vk: pending.identity.vk});
		await updatePending(pending);
	}
	return poll(pending);
}

export async function poll(pending) {
	const {vk} = pending.identity;
	const {token, claimant, label, expires_at_unix, selected} = pending.data;
	if (!token) return start(pending);
	const link = {vk, expires_at_unix, fingerprint: await fingerprint(vk)};
	try {
		const {proposed, accepted} = await send("poll", token, {claimant});
		const url = new URL("/", location.origin);
		url.hash = "link=" + token;
		const status = accepted ? "Waiting for the signed approval…"
			: proposed ? "Check this account ID against your other device before linking."
				: "Waiting for an authorized device…";
		return {...link, proposed, accepted, status, url: url.href, qr: qr(url.href)};
	} catch (err) {
		if (err.status !== 410) throw err;
		// A consumed token may mean success, including after a lost response
		// or restart. Require this account, exact key and invitation label.
		if (selected) {
			const profile = await view(selected);
			if (active(profile, {account: selected, vk}) &&
				profile.keys.some(key => key.vk === vk && key.label === label)) {
				return {...link, account: selected, profile, status: "Approved"};
			}
		}
		return {...link, closed: true, status: "Link closed, rejected or expired. Cancel and start a new link."};
	}
}

export async function consent(pending, account) {
	const {token, claimant} = pending.data;
	const signature = await proof(pending.identity, account);
	pending.data.selected = account;
	await updatePending(pending);
	await send("consent", token, {claimant, account, proof: signature});
}

export async function cancel(pending) {
	const {token, claimant} = pending.data;
	if (!token) return;
	try {
		await send("cancel", token, {claimant});
	} catch (err) {
		if (err.status !== 410) throw err;
		if ((await poll(pending)).account) throw Error("Already approved. Reload to use this key.");
	}
}

export async function inspect(token, identity) {
	const link = await send("inspect", token);
	return {...link, owner: identity.account, signer: identity.vk,
		fingerprint: await fingerprint(link.vk),
		status: "After approval, confirm this account ID on the requesting device."};
}

function check(identity, link) {
	if (identity.account !== link.owner || identity.vk !== link.signer) {
		throw Error("Your active key changed. Reopen the invitation.");
	}
}

export async function approve(token, identity, link) {
	check(identity, link);
	const {account, vk: signer} = identity;
	// Keep the private response handle in this tab only. Retrying a
	// temporary connection failure doesn't let another approver take over.
	if (!link.receipt) {
		const {receipt} = await send("propose", token, {account, signer});
		link.receipt = receipt;
	}
	const {receipt, label, vk} = link;
	for (let i = 0; i < 90; i++) {
		const {proof} = await send("wait", token, {receipt});
		if (proof) {
			check(identity, link);
			const tx = await sign(identity, {type: "account.link_key", vk, label, proof});
			await send("commit", token, {receipt, tx});
			return;
		}
		await new Promise(resolve => setTimeout(resolve, 1000));
	}
	throw Error("Still waiting. Confirm on the requesting device, then retry approval.");
}

export async function reject(token, identity, link) {
	check(identity, link);
	await send("reject", token);
}
