// Keep all browser-to-host requests explicit. In particular, never serialize
// an identity, form or arbitrary model as a request.
import init, * as rust from "./bindings.js";

export const ready = init;
export const phrase = rust.phrase;
export const fromPhrase = rust.from_phrase;
export const prfInput = rust.prf_input;
export const access = rust.access;
export const wrap = (...args) => JSON.parse(rust.wrap(...args));
export const unwrap = (wrapped, account, prf) => rust.unwrap(JSON.stringify(wrapped), account, prf);
export const qr = url => "data:image/svg+xml," + encodeURIComponent(rust.qr(url));

export function identify(seed, account) {
	const pub = JSON.parse(rust.public_key(seed));
	if (account !== undefined && !/^[a-f0-9]{64}$/.test(account)) throw Error("Check the account ID.");
	return { seed, vk: pub.vk, account: account ?? pub.account };
}

export function generate() {
	const bytes = crypto.getRandomValues(new Uint8Array(32));
	return identify(Array.from(bytes, n => n.toString(16).padStart(2, "0")).join(""));
}

export const base = document.querySelector('meta[name="apakan:api-url"]').content.replace(/\/+$/, "");
export async function request(path, body, bearer) {
	if (!base || base.startsWith("%")) throw Error("Online accounts are unavailable on this host.");
	const controller = new AbortController();
	const timer = setTimeout(() => controller.abort(), 15000);
	let response;
	try {
		response = await fetch(base + path, {
			method: body === undefined ? "GET" : "POST",
			body: JSON.stringify(body),
			headers: {
				...(body === undefined ? {} : { "Content-Type": "application/json" }),
				...(bearer ? { Authorization: "Bearer " + bearer } : {}),
			},
			cache: "no-store", credentials: "omit", redirect: "error",
			referrerPolicy: "no-referrer", signal: controller.signal,
		});
		if (response.ok) return await response.json();
	} catch {
		throw Error("Couldn’t reach the account service. Check your connection and retry.");
	} finally {
		clearTimeout(timer);
	}
	const message = {
		401: "This signing key is no longer authorized.",
		403: "Access denied. Check your details and try again.",
		404: "That account or backup wasn’t found.",
		409: "The request conflicts with the latest account state. Refresh and try again.",
		410: "This request has expired. Start again.",
		429: "Too many attempts. Wait before retrying.",
		503: "The service is unavailable. Try again later.",
	}[response.status] || "The host declined this request. Check your details and retry.";
	throw Object.assign(Error(message), { status: response.status });
}

// Issue a fresh session in memory. No token or signing material is stored
// by the Shop, included in URLs, or shared with the checkout provider.
export function shopClient(identity) {
	let token;
	return async (path, body) => {
		if (!/^\/v1\/shop\/(checkout|orders(\/[a-zA-Z0-9_-]+)?)$/.test(path)) throw Error("Invalid Shop request.");
		if (!token) {
			const { account, vk } = identity;
			const { payload } = await request("/v1/auth/challenge", {account_id: account, vk_hex: vk});
			const proof = rust.challenge(identity.seed, account, JSON.stringify(payload));
			const session = await request("/v1/auth/session", JSON.parse(proof));
			if (session.account_id !== account || !session.token) throw Error("Sign in again to open Shop.");
			token = session.token;
		}
		try {
			return await request(path, body, token);
		} catch (error) {
			if (error.status === 401) token = undefined;
			throw error;
		}
	};
}

export async function view(account) {
	if (!/^[a-f0-9]{64}$/.test(account)) throw Error("Check the account ID.");
	try {
		return await request("/v1/accounts/" + account);
	} catch (error) {
		if (error.status === 404) return null;
		throw error;
	}
}

export function active(profile, identity) {
	return profile?.id === identity.account && profile.keys.some(k => k.vk === identity.vk && k.status === "active");
}

export async function authorized(identity) {
	const profile = await view(identity.account);
	if (!active(profile, identity)) throw Error("This key is inactive or belongs to another account. Check the account ID.");
	return profile;
}

export async function proof(identity, account) {
	return rust.proof(identity.seed, account, (await request("/v1/ledger")).chain);
}

export async function sign(identity, payload) {
	const [{chain}, profile] = await Promise.all([request("/v1/ledger"), view(identity.account)]);
	if (!profile && payload.type !== "account.register") throw Error("Account not found.");
	const {seq, head} = profile?.ledger ?? {seq: 0, head: "0".repeat(64)};
	return JSON.parse(rust.sign(identity.seed, identity.account, chain, BigInt(seq), head, JSON.stringify(payload)));
}

export async function submit(identity, payload) {
	return (await request("/v1/tx", await sign(identity, payload))).view;
}
