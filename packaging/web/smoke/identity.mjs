// Chromium account acceptance. Use a disposable loopback server only.
// The real account entry, storage, signing and API run unchanged. At the Bevy
// boundary, consume the one-shot handoff for a signed game.move in the page.
// This is distinct from the canvas interaction test in smoke.mjs.
import { randomBytes } from "node:crypto";
import { strict as assert } from "node:assert";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import { hostedMove } from "./move.mjs";

const origin = new URL(process.env.SMOKE_URL || "http://localhost:3198").origin;
const local = url => ["localhost", "127.0.0.1", "[::1]"].includes(new URL(url).hostname);
if (new URL(origin).hostname !== "localhost") throw Error("WebAuthn tests need http://localhost:<port>.");
const launchOptions = {executablePath: process.env.CHROMIUM_PATH || undefined};
const browser = await chromium.launch(launchOptions);
let leak = false;
const screen = (page, name) => page.waitForSelector('#accounts[data-screen="' + name + '"]');
const press = (page, action) => page.locator('[data-action="' + action + '"]').click();
const go = (page, target) => page.locator('[data-target="' + target + '"]').click();
const error = page => page.waitForSelector("#accounts [role=alert]:not(:empty)");
const state = page => page.evaluate(async () => (await (await import("/account/store.js")).load()).state);
async function settings(page) {
	await page.evaluate(() => window.apakanSettings());
	await screen(page, "settings");
}

async function fixture(context = null) {
	context ??= await browser.newContext();
	context.setDefaultTimeout(20000);
	let registrations = 0;
	// No tracing, HARs, screenshots, console forwarding or credential logs.
	await context.route("**/*", route => {
		const request = route.request();
		if (!local(request.url())) return route.abort();
		if (request.url().endsWith("/v1/tx") && request.method() === "POST" &&
			request.postDataJSON().body.payload.type === "account.register") registrations++;
		if (request.url() === origin + "/apa-kan.js") {
			return route.fulfill({
				contentType: "text/javascript",
				body: hostedMove.toString() + `
					export default async function init() {
						const key = JSON.parse(globalThis.__apakanTakeIdentity());
						globalThis.testMove = await hostedMove(key);
					}`,
			});
		}
		return route.continue();
	});
	// Fail closed if a seed, words or PRF output reach a request, URL,
	// browser log or unencrypted Web Storage. Keep comparisons in-page.
	await context.exposeBinding("reportLeak", () => { leak = true; });
	await context.addInitScript(() => {
		const forbidden = [];
		const check = text => {
			if (forbidden.some(value => String(text).includes(value))) {
				window.reportLeak();
				throw Error("Private account material escaped the browser boundary.");
			}
		};
		for (const method of ["encrypt", "decrypt"]) {
			const operation = crypto.subtle[method].bind(crypto.subtle);
			crypto.subtle[method] = async (params, key, data) => {
				const result = await operation(params, key, data);
				if (params.name === "AES-GCM") {
					const plaintext = method === "encrypt" ? data : result;
					const {seed} = JSON.parse(new TextDecoder().decode(plaintext));
					if (seed) forbidden.push(seed, (await import("/account/api.js")).phrase(seed));
				}
				return result;
			};
		}
		const extensions = PublicKeyCredential.prototype.getClientExtensionResults;
		PublicKeyCredential.prototype.getClientExtensionResults = function () {
			const output = extensions.call(this);
			const prf = output.prf?.results?.first;
			if (prf) forbidden.push(Array.from(new Uint8Array(prf), b => b.toString(16).padStart(2, "0")).join(""));
			return output;
		};
		const fetch = window.fetch.bind(window);
		window.fetch = (url, options) => {
			check(url);
			check(options?.body);
			return fetch(url, options);
		};
		const set = Storage.prototype.setItem;
		Storage.prototype.setItem = function (key, value) {
			check(value);
			return set.call(this, key, value);
		};
		for (const level of ["log", "info", "warn", "error"]) {
			const original = console[level];
			console[level] = (...items) => {
				for (const item of items) check(item);
				return original(...items);
			};
		}
	});
	const page = await context.newPage();
	return { context, page, registrations: () => registrations };
}

async function create(page) {
	await screen(page, "entry");
	await go(page, "create");
	await page.locator("input[name=label]").fill("Synthetic player");
	await page.locator("form button").click();
	await screen(page, "backup");
}

function same(first, second) {
	assert.ok(first.account === second.account && first.vk === second.vk, "identity changed");
	assert.equal(first.elo, second.elo);
	assert.deepEqual(first.tiles, second.tiles);
}

async function returned(page) {
	await page.waitForFunction(() => !!window.testMove);
	return page.evaluate(() => window.testMove);
}

async function encrypted(page) {
	const safe = await page.evaluate(async () => {
		const db = await new Promise(resolve => {
			const req = indexedDB.open("apakan");
			req.onsuccess = () => resolve(req.result);
		});
		const req = db.transaction("keys").objectStore("keys").get("identity:active");
		const record = await new Promise(resolve => { req.onsuccess = () => resolve(req.result); });
		db.close();
		return record.key instanceof CryptoKey && !record.key.extractable &&
			record.key.algorithm.name === "AES-GCM" && record.ciphertext instanceof ArrayBuffer &&
			!("seed" in record) && !localStorage.getItem("apakan.key.v1");
	});
	assert.ok(safe, "expected encrypted identity with a non-extractable wrapping key");
}

async function storage() {
	const { context, page, registrations } = await fixture();
	await page.addInitScript(() => {
		navigator.storage.persist = navigator.storage.persisted = async () => false;
	});
	await page.goto(origin + "/#/game/first-visit");
	await screen(page, "entry");
	assert.equal(await state(page), "absent");
	assert.equal(registrations(), 0);
	// Drop a committed response. Reconciliation must discover the same key.
	let dropped = false;
	await page.route("**/v1/tx", async route => {
		if (!dropped && route.request().method() === "POST") {
			dropped = true;
			await route.fetch({maxRedirects: 0});
			return route.abort();
		}
		await route.fallback();
	});
	await create(page);
	assert.ok(dropped);
	await encrypted(page);
	assert.equal(await page.evaluate(async () => (await (await import("/account/store.js")).load()).persistent), false);
	const original = await page.evaluate(hostedMove);
	assert.equal(original.seq, 1);
	assert.equal(original.tiles.length, 15);
	await page.reload();
	same(original, await returned(page));
	assert.equal(new URL(page.url()).hash, "#/game/first-visit");
	await context.close();

	const denied = await fixture();
	await denied.page.addInitScript(() => {
		indexedDB.open = () => { throw new DOMException("Storage denied", "SecurityError"); };
	});
	await denied.page.goto(origin);
	await screen(denied.page, "error");
	assert.equal(denied.registrations(), 0);
	await denied.context.close();
}

async function browserRestart() {
	const directory = await mkdtemp(join(tmpdir(), "registration-"));
	let context;
	try {
		context = await chromium.launchPersistentContext(directory, launchOptions);
		const first = await fixture(context);
		await first.page.goto(origin);
		await create(first.page);
		const saved = await first.page.evaluate(hostedMove);
		await context.close();
		context = await chromium.launchPersistentContext(directory, launchOptions);
		const next = await fixture(context);
		await next.page.goto(origin);
		same(saved, await returned(next.page));
		assert.equal(next.registrations(), 0);
	} finally {
		await context?.close();
		await rm(directory, {recursive: true, force: true});
	}
}

async function concurrentCreation() {
	const { context, page, registrations } = await fixture();
	const pages = [page, await context.newPage()];
	await Promise.all(pages.map(async tab => {
		await tab.goto(origin);
		await screen(tab, "entry");
		await go(tab, "create");
	}));
	await Promise.all(pages.map(tab => tab.locator("form button").click()));
	await Promise.any(pages.map(tab => screen(tab, "backup")));
	await Promise.all(pages.map(tab => tab.reload()));
	const [a,b] = await Promise.all(pages.map(returned));
	same(a, b);
	assert.equal(a.seq, 1);
	assert.equal(registrations(), 1);
	await context.close();
}

async function migration() {
	const { context, page, registrations } = await fixture();
	await page.addInitScript(() => {
		const put = IDBObjectStore.prototype.put;
		IDBObjectStore.prototype.put = function (value, key) {
			const req = put.call(this, value, key);
			if (key === "identity:active" && sessionStorage.getItem("interrupt")) {
				this.transaction.abort();
			}
			return req;
		};
	});
	await page.goto(origin);
	await screen(page, "entry");
	const expected = await page.evaluate(async () => {
		const {seed, account} = (await import("/account/api.js")).generate();
		localStorage.setItem("apakan.key.v1", seed);
		sessionStorage.setItem("interrupt", "1");
		return account;
	});
	await page.reload();
	await screen(page, "error");
	assert.equal(registrations(), 0);
	assert.ok(await page.evaluate(() => {
		sessionStorage.removeItem("interrupt");
		return !!localStorage.getItem("apakan.key.v1");
	}));
	await page.reload();
	await page.waitForFunction(() => !!window.testMove || document.querySelector('[data-screen="backup"]'));
	if (await page.locator('[data-screen="backup"]').count()) await press(page, "play");
	assert.equal((await returned(page)).account, expected);
	await encrypted(page);
	assert.equal(registrations(), 1);
	await context.close();
}

async function authenticator(page, hasPrf) {
	const cdp = await page.context().newCDPSession(page);
	await cdp.send("WebAuthn.enable");
	const { authenticatorId } = await cdp.send("WebAuthn.addVirtualAuthenticator", {options: {
		protocol: "ctap2", ctap2Version: "ctap2_1", transport: "internal",
		hasResidentKey: true, hasUserVerification: true, hasPrf,
		isUserVerified: true, automaticPresenceSimulation: true,
	}});
	let created = 0;
	cdp.on("WebAuthn.credentialAdded", () => { created++; });
	return { cdp, authenticatorId, count: () => created };
}

async function unsupported() {
	const { context, page } = await fixture();
	await authenticator(page, false);
	await page.goto(origin);
	await create(page);
	await press(page, "backup");
	await page.waitForFunction(() => document.querySelector("#accounts").textContent.includes("PRF"));
	await encrypted(page);
	assert.equal(await page.locator(".secret").count(), 0);
	assert.equal((await page.evaluate(hostedMove)).seq, 1);
	await context.close();
}

// Remove only the v2 record and put its ciphertext in the original #109
// format. No private data crosses the Playwright protocol.
async function legacyLock(marker) {
	const db = await new Promise(resolve => {
		const req = indexedDB.open("apakan");
		req.onsuccess = () => resolve(req.result);
	});
	const tx = db.transaction("keys", "readwrite");
	const keys = tx.objectStore("keys");
	const req = keys.get("identity:active");
	await new Promise((resolve, reject) => {
		req.onsuccess = () => {
			const {account, credential_id, wrapped} = req.result.locked;
			keys.clear();
			keys.put(JSON.stringify(wrapped), account);
			if (marker) localStorage.setItem("apakan.passkey.v1", JSON.stringify({account, credential_id}));
		};
		tx.oncomplete = resolve;
		tx.onabort = reject;
	});
	db.close();
}

// CDP credential import does not carry the authenticator's PRF secret.
// Model synchronization separately, with a synthetic provider in two clean
// profiles. No real provider output is extracted, copied or recorded.
async function simulatedSync() {
	const original = await fixture(), fresh = await fixture();
	const provider = {id: [...randomBytes(24)], output: [...randomBytes(32)]};
	const install = ({id, output, account}) => {
		const response = () => ({
			rawId: Uint8Array.from(id).buffer,
			response: {userHandle: account && Uint8Array.from(account).buffer},
			getClientExtensionResults: () => ({prf:{results:{first:Uint8Array.from(output).buffer}}}),
		});
		navigator.credentials.create = navigator.credentials.get = async () => response();
	};
	await original.page.goto(origin);
	await create(original.page);
	const before = await original.page.evaluate(hostedMove);
	await original.page.evaluate(install, provider);
	await press(original.page,"backup");
	await original.page.getByText("Encrypted backup confirmed", {exact:false}).waitFor();
	await original.context.close();
	await fresh.page.goto(origin + "/#/game/claim-invite");
	await screen(fresh.page,"entry");
	assert.equal(await state(fresh.page), "absent");
	await fresh.page.evaluate(install, {...provider, account:[...Buffer.from(before.account,"hex")]});
	await press(fresh.page,"claim");
	await go(fresh.page,"restore");
	await press(fresh.page,"restore");
	await press(fresh.page,"accept");
	await screen(fresh.page,"backup");
	await press(fresh.page,"play");
	same(before, await returned(fresh.page));
	assert.equal(new URL(fresh.page.url()).hash, "#/game/claim-invite");
	assert.equal(fresh.registrations(),0);
	await fresh.context.close();
}

async function portable() {
	const { context, page } = await fixture();
	const auth = await authenticator(page, true);
	await page.goto(origin);
	await create(page);
	const original = await page.evaluate(hostedMove);
	// Simulate a provider offering PRF only on assertion and one interrupted
	// upload. A retry must use the original passkey.
	await page.evaluate(() => {
		const extensions = PublicKeyCredential.prototype.getClientExtensionResults;
		PublicKeyCredential.prototype.getClientExtensionResults = function () {
			if (this.response instanceof AuthenticatorAttestationResponse) return { prf: { enabled: true } };
			return extensions.call(this);
		};
	});
	let interrupted = false;
	await page.route("**/v1/tx", route => {
		const request = route.request();
		if (!interrupted && request.method() === "POST" &&
			request.postDataJSON().body.payload.type === "account.set_passkey_backup") {
			interrupted = true;
			return route.abort();
		}
		return route.fallback();
	});
	await press(page, "backup");
	await page.locator('[data-action="retryBackup"]').waitFor();
	assert.ok(interrupted);
	assert.equal((await page.evaluate(hostedMove)).seq, 1);
	assert.equal(await page.locator(".secret").count(), 0);
	await press(page, "retryBackup");
	await page.getByText("Encrypted backup confirmed", {exact: false}).waitFor();
	assert.equal(auth.count(), 1);
	await page.reload();
	const after = await returned(page);
	assert.equal(after.seq, 2);
	same(original, after);

	await settings(page);
	await page.locator("details").filter({has: page.locator('[data-action="lock"]')}).locator("summary").first().click();
	await press(page, "lock");
	await page.locator('[data-action="auto"]').waitFor();
	for (const marker of [null, true, false]) {
		if (marker !== null) await page.evaluate(legacyLock, marker);
		await page.reload();
		await screen(page, "locked");
		assert.equal(await state(page), "locked");
		await press(page, "unlock");
		same(original, await returned(page));
	}

	// Retain the same virtual authenticator while removing every browser
	// storage layer. This does not simulate cloud provider synchronization.
	await auth.cdp.send("Storage.clearDataForOrigin", {origin, storageTypes: "all"});
	await page.reload();
	await screen(page, "entry");
	assert.equal(await state(page), "absent");
	await press(page, "claim");
	await go(page, "restore");
	await page.evaluate(() => {
		const get = navigator.credentials.get.bind(navigator.credentials);
		navigator.credentials.get = () => {
			navigator.credentials.get = get;
			throw new DOMException("Cancelled", "NotAllowedError");
		};
	});
	await press(page, "restore");
	await error(page);
	assert.equal(await state(page), "absent");
	await press(page, "restore");
	await screen(page, "review");
	await press(page, "accept");
	await screen(page, "backup");
	same(original, await page.evaluate(hostedMove));
	await encrypted(page);

	// Add a second virtual authenticator and retire both server copies.
	// The locally saved signer must continue to work until site data is lost.
	await press(page, "play");
	same(original, await returned(page));
	await settings(page);
	await auth.cdp.send("WebAuthn.removeVirtualAuthenticator", {authenticatorId: auth.authenticatorId});
	await auth.cdp.detach();
	const second = await authenticator(page, true);
	await press(page, "backup");
	const remove = page.locator('[data-action="removeBackup"]');
	await remove.nth(1).waitFor({state: "attached"});
	assert.equal(second.count(), 1);
	for (let count = 2; count > 0; count--) {
		await page.locator("details").filter({has: remove}).locator("summary").first().click();
		await remove.first().click();
		await press(page, "confirm");
		await screen(page, "settings");
		assert.equal(await remove.count(), count - 1);
	}
	same(original, await page.evaluate(hostedMove));
	await second.cdp.send("Storage.clearDataForOrigin", {origin, storageTypes: "all"});
	await page.reload();
	await screen(page, "entry");
	await press(page, "claim");
	await go(page, "restore");
	await press(page, "restore");
	await error(page);
	assert.equal(await state(page), "absent");
	await context.close();
}

try {
	console.log("Chromium", browser.version(), "with virtual CTAP2.1");
	for (const test of [storage, browserRestart, concurrentCreation, migration, unsupported, portable, simulatedSync]) {
		console.log("Testing", test.name);
		await test();
		assert.ok(!leak, "Sensitive material reached an unprotected channel");
	}
	console.log("Identity acceptance passed");
} finally {
	await browser.close();
}
