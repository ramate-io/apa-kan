// Run from the workspace root. The fixture is local, synthetic and disposable.
// Never enable tracing, HARs, video or locator/value diagnostics for secret input.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { chromium, firefox, webkit } from "playwright";
import jsQR from "jsqr";
import { hostedMove } from "./move.mjs";

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "apa-kan-accounts-"));
const out = process.env.ACCOUNT_SHOTS;
const port = Number(process.env.FIXTURE_PORT || 3299);
const api = "http://127.0.0.1:" + port;
const origin = "http://localhost:3298";
const fixture = path.resolve(process.env.CARGO_TARGET_DIR || "target", "debug/examples/account_fixture");
const root = path.resolve(process.env.ACCOUNT_ROOT || "dist/web");
let now = Math.floor(Date.now()/1000);
function advance(seconds) {
	now += seconds;
	fs.writeFileSync(dir + "/next", String(now));
	fs.renameSync(dir + "/next", dir + "/now");
}
let host;
async function stop() {
	if (host && host.exitCode === null && !host.signalCode) {
		host.kill();
		await once(host,"exit");
	}
}
async function restart() {
	await stop();
	advance(0);
	host = spawn(fixture, [], {cwd:dir, env:{FIXTURE_PORT:String(port)}, stdio:"ignore"});
	for (let i=0; i<100; i++) {
		if (host.exitCode !== null) throw Error("Fixture did not start");
		await wait(100);
		if (await fetch(api+"/health").then(r=>r.ok).catch(()=>false)) break;
	}
	assert.equal((await (await fetch(api+"/v1/ledger")).json()).chain, "browser-test");
}
// Serve the actual built account bundle with the configured fixture API.
// The canvas smoke suite independently tests Bevy and invite routing.
const server = http.createServer((req,res) => {
	const file = new URL(req.url, origin).pathname;
	if (file === "/") {
		res.setHeader("Content-Type","text/html");
		return res.end(fs.readFileSync(root+"/index.html","utf8")
			.replace(/name="apakan:api-url" content="[^"]*"/, 'name="apakan:api-url" content="'+api+'"'));
	}
	if (file === "/apa-kan.js") {
		res.setHeader("Content-Type","text/javascript");
		return res.end('export default function init(){ window.entered = true; }');
	}
	const type = {".css":"text/css",".js":"text/javascript",".wasm":"application/wasm",
		".ttf":"font/ttf",".svg":"image/svg+xml"}[path.extname(file)];
	if (!type || !fs.existsSync(root+file)) return res.writeHead(404).end();
	res.setHeader("Content-Type",type);
	fs.createReadStream(root+file).pipe(res);
});
const engine = {chromium,firefox,webkit}[process.env.ENGINE || "chromium"];
const launchOptions = engine === chromium && process.env.CHROMIUM_PATH
	? {executablePath: process.env.CHROMIUM_PATH} : {};
let browser, persistent;
const screen = (p,n) => p.locator('#accounts[data-screen="'+n+'"]').waitFor();
const act = (p,n) => p.locator('[data-action="'+n+'"]').first().click();
const go = (p,n) => p.locator('[data-target="'+n+'"]').first().click();
const submit = p => p.locator("form button").click();
const settings = async p => {
	await p.evaluate(()=>window.apakanSettings());
	await screen(p,"settings");
};
async function open(context) {
	const page = await context.newPage();
	page.setDefaultTimeout(13000);
	await page.goto(origin);
	return page;
}
async function page() {
	return open(await browser.newContext());
}
async function shot(p,name) {
	if (!out) return;
	fs.mkdirSync(out,{recursive:true});
	for (const [layout,width,height] of [["mobile",390,844],["desktop",1360,900]]) {
		await p.setViewportSize({width,height});
		await p.evaluate(async () => {
			await document.fonts.ready;
			document.querySelector("#accounts").scrollTop=0;
		});
		assert.ok(await p.evaluate(()=> {
			const a=document.querySelector("#accounts");
			return !a.querySelector(".secret") && a.scrollWidth<=a.clientWidth && !a.querySelector('input[name="code"]')?.value &&
				!a.querySelector('input[name="email"]')?.value;
		}),"unsafe or overflowing screenshot");
		// Hide the entire live QR and every copy of the claim URL before capture.
		const fullHeight = await p.locator("#accounts").evaluate(el=>el.scrollHeight);
		if (fullHeight>height) await p.setViewportSize({width,height:fullHeight});
		await p.screenshot({path:path.join(out,name+"-"+layout+".png"),
			mask:[p.locator(".qr, .link code:visible, input[name=email][value]")], maskColor:"#315b53"});
	}
}
const used = new Set();
async function code(event) {
	for (let i=0;i<80;i++) {
		for (const file of fs.readdirSync(dir+"/inbox")) {
			if (used.has(file)) continue;
			const message = JSON.parse(fs.readFileSync(dir+"/inbox/"+file,"utf8"));
			if (message.event === event) {
				used.add(file);
				return message.code;
			}
		}
		await wait(100);
	}
	throw Error("Missing local mailbox event");
}
const address="sample@example.invalid";
async function mail(p, enroll = false) {
	if (!enroll) await act(p,"claim");
	await go(p,enroll?"emailSetup":"emailClaim");
	if (enroll) await shot(p,"email");
	await p.locator("[name=email]").fill(address);
	await submit(p);
	await screen(p,"code");
	if (enroll) await shot(p,"code");
	const secret = await code(enroll?"enroll":"recover");
	if (enroll) {
		await p.locator("[name=code]").fill(secret==="00000000"?"00000001":"00000000");
		await submit(p);
		await p.locator("[role=alert]:not(:empty)").waitFor();
		await p.locator("[name=code]").fill("");
		await shot(p,"error");
	}
	await p.locator("[name=code]").fill(secret);
	await submit(p);
	await screen(p,enroll?"settings":"pending");
}
async function compare(p, old, same) {
	const current = await p.evaluate(hostedMove);
	assert.ok(current.account===old.account && (current.vk===old.vk)===same);
	assert.deepEqual(current.tiles,old.tiles);
	assert.equal(current.elo,old.elo);
	return current;
}
async function claim(p) {
	await act(p,"claim");
	await act(p,"link");
	await screen(p,"link");
	return p.locator(".link code").first().textContent();
}
async function words(p, initial, linked=false) {
	await go(p,"words");
	await act(p,"reveal");
	const phrase=await p.locator(".secret").textContent();
	assert.ok(phrase.trim().split(/\s+/).length===24);
	await act(p,"back");
	const copy=await page();
	await act(copy,"claim");
	await go(copy,"phrase");
	await copy.locator("textarea").fill("invalid");
	await submit(copy);
	await copy.locator("[role=alert]:not(:empty)").waitFor();
	await copy.locator("textarea").fill(phrase);
	await copy.locator("[name=account]").fill("0".repeat(64));
	await submit(copy);
	await copy.locator("[role=alert]:not(:empty)").waitFor();
	await copy.locator("[name=account]").fill(linked ? initial.account : "");
	await submit(copy);
	await act(copy,"accept");
	await screen(copy,"backup");
	await compare(copy,initial,true);
	await copy.context().close();
}
async function decode(p) {
	const pixels=await p.locator(".qr").evaluate(async img=>{
		await img.decode();
		const canvas=document.createElement("canvas");
		canvas.width=canvas.height=512;
		const ctx=canvas.getContext("2d");
		ctx.drawImage(img,0,0,512,512);
		return Array.from(ctx.getImageData(0,0,512,512).data);
	});
	return jsQR(new Uint8ClampedArray(pixels),512,512)?.data;
}
async function main() {
	console.log(engine.name(), browser.version());
	const owner = await page();
	await screen(owner,"entry");
	await shot(owner,"entry");
	await go(owner,"create");
	await shot(owner,"create");
	await owner.locator("[name=label]").fill("River Player");
	await submit(owner);
	await screen(owner,"backup");
	await shot(owner,"backup");
	const initial=await owner.evaluate(hostedMove);
	assert.equal(initial.seq,1);
	assert.equal(initial.tiles.length,15);
	await words(owner,initial);
	console.log("24 words • wrong destination rejected • same key restored");
	await owner.reload();
	await owner.waitForFunction(()=>window.entered);
	await compare(owner,initial,true);
	console.log("created • reloaded • hosted moves");
	await settings(owner);
	await mail(owner,true);
	await shot(owner,"settings");
	console.log("verified email • wrong code rejected");
	const other=await page();
	await screen(other,"entry");
	await act(other,"claim");
	await shot(other,"claim");
	await go(other,"restore");
	await shot(other,"restore");
	await act(other,"back");
	await act(other,"back");
	const url = await claim(other);
	const decoded = await decode(other);
	assert.ok(decoded && url === decoded);
	await shot(other,"link");
	const approval = await owner.context().newPage();
	approval.setDefaultTimeout(15000);
	await approval.goto(decoded);
	await screen(approval,"approval");
	assert.equal(await approval.locator(".fingerprint").textContent(),await other.locator(".fingerprint").textContent());
	await shot(approval,"approval");
	await act(approval,"approve");
	await act(other,"consentLink");
	await screen(approval,"settings");
	await screen(other,"backup");
	const linked=await compare(other,initial,false);
	await compare(approval,initial,true);
	await words(other,linked,true);
	await other.reload();
	await other.waitForFunction(()=>window.entered);
	await compare(other,linked,true);
	console.log("link • two independent signers • reload");
	await settings(other);
	await other.locator("summary").filter({hasText:"Advanced"}).click();
	await go(other,"export");
	await act(other,"reveal");
	const exported=await other.locator(".secret").textContent();
	await act(other,"back");
	const restored=await page();
	await act(restored,"claim");
	await restored.locator("summary").filter({hasText:"Advanced"}).click();
	await go(restored,"import");
	await restored.locator("textarea").fill(exported);
	await submit(restored);
	await act(restored,"accept");
	await screen(restored,"backup");
	await compare(restored,linked,true);
	console.log("linked export and import");
	await approval.locator("summary").filter({hasText:"Browser "}).click();
	await approval.locator('[data-action="revoke"]:visible').click();
	await act(approval,"confirm");
	await screen(approval,"settings");
	await other.reload();
	await screen(other,"revoked");
	await restored.reload();
	await screen(restored,"revoked");
	assert.equal(await approval.locator('[data-action="revoke"]').count(),0);
	await compare(approval,initial,true);
	await act(approval,"claim");
	await approval.locator("summary").filter({hasText:"Advanced"}).click();
	await go(approval,"import");
	await approval.locator("textarea").fill(exported);
	await submit(approval);
	await approval.locator("[role=alert]:not(:empty)").waitFor();
	await compare(approval,initial,true);
	console.log("both copies revoked • revoked import rejected • last key protected");
	const rejected=await page();
	const rejectUrl=await claim(rejected);
	const deny=await owner.context().newPage();
	await deny.goto(rejectUrl);
	await act(deny,"reject");
	await rejected.getByText(/Link closed/).waitFor();
	await act(rejected,"cancel");
	await claim(rejected);
	advance(601);
	await rejected.getByText(/Link closed/).waitFor();
	console.log("rejection • expiry");
	const expired=await page();
	await act(expired,"claim");
	await go(expired,"emailClaim");
	await expired.locator("[name=email]").fill(address);
	await submit(expired);
	await screen(expired,"code");
	await expired.locator("[name=code]").fill(await code("recover"));
	advance(600);
	await submit(expired);
	await expired.locator("[role=alert]:not(:empty)").waitFor();
	await act(expired,"cancel");
	await screen(expired,"entry");
	console.log("expired code rejected");
	const immediate=await page();
	await mail(immediate);
	await owner.bringToFront();
	await owner.locator('[data-action="approveRecovery"]').waitFor({timeout:40000});
	await act(owner,"approveRecovery");
	await act(owner,"confirm");
	await screen(immediate,"backup");
	await compare(immediate,initial,false);
	await compare(owner,initial,true);
	const cancel=await page();
	await mail(cancel);
	await settings(owner);
	await act(owner,"rejectRecovery");
	await act(owner,"confirm");
	await screen(cancel,"ended");
	console.log("immediate approval • rejection");
	advance(86401);
	const profileDir = dir+"/profile";
	persistent = await engine.launchPersistentContext(profileDir, launchOptions);
	let replacement=await open(persistent);
	await mail(replacement);
	await shot(replacement,"pending");
	await act(replacement,"offline");
	await replacement.waitForFunction(()=>window.entered);
	assert.ok(await replacement.evaluate(()=>globalThis.__apakanTakeIdentity()===""));
	await persistent.close();
	await restart();
	persistent = await engine.launchPersistentContext(profileDir, launchOptions);
	replacement=await open(persistent);
	await screen(replacement,"pending");
	advance(72*3600-1);
	await replacement.reload();
	await screen(replacement,"pending");
	assert.equal(await replacement.locator('[data-action="finish"]').count(),0);
	advance(1);
	await act(replacement,"finish");
	await act(replacement,"back");
	await screen(replacement,"pending");
	await act(replacement,"finish");
	await act(replacement,"confirm");
	await screen(replacement,"backup");
	await compare(replacement,initial,false);
	for (const old of [owner, immediate]) {
		await old.reload();
		await screen(old,"revoked");
	}
	console.log("restart • before and at 72h • previous keys revoked • continuity");
}
try {
	server.listen(3298,"127.0.0.1");
	await once(server,"listening");
	await restart();
	browser=await engine.launch(launchOptions);
	await main();
	await persistent.close();
	if (engine===chromium) {
		process.env.SMOKE_URL=origin;
		await import("./identity.mjs");
	}
} catch {
	// Do not print locator arguments, URLs or form values.
	console.error("Account acceptance failed. Last screens:",
		await Promise.all((browser?.contexts()||[]).flatMap(c=>c.pages()).map(p=>
			p.evaluate(()=>document.querySelector("#accounts")?.dataset.screen || "game").catch(()=>"closed"))));
	process.exitCode=1;
} finally {
	await persistent?.close();
	await browser?.close();
	await stop();
	server.close();
	fs.rmSync(dir,{recursive:true,force:true});
}
