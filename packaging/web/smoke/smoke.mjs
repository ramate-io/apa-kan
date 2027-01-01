// Headless-browser smoke test for the Ododo web bundle.
//
// Normally run by the Kestrel orchestration (`cargo run -p apa-kan-smoke`),
// which builds nothing itself: it serves dist/web (and the API server when
// hosted), waits for readiness, runs this script, then tears everything down.
//
// Env:
//   SMOKE_TUTORIAL  run all or one tutorial profile, optionally with SMOKE_TUTORIAL_ONLY=1
//   SMOKE_DENSITY 1, 2 or 3 runs just the physical canvas and puzzle detail checks
//   SMOKE_PUZZLES "1" solves the six introductory puzzles and checks saved scores
//   SMOKE_HOLD    "1" adds local hand-off and placement guide verification
//   SMOKE_URL     base URL of the served bundle (required)
//   SMOKE_OWNED   "1" with SMOKE_HOSTED on the disposable loopback owned_fixture
//   SMOKE_OUT     directory for screenshots and console.log (default smoke-out)
//   SMOKE_RANKED  "1" exercises two signed accounts with a local API
//   SMOKE_HOSTED  "1" to also run the hosted create/join/move flow (needs the
//                 bundle configured with APAKAN_API_URL and the server up)
//
// The canvas has no DOM, so the game publishes a JSON snapshot on
// #bevy-canvas[data-apakan-smoke] when the URL has ?smoke (see
// apa-kan/game/src/ui/smoke.rs). We read button rects and legal-move click
// points from it and click with real mouse events.
import { controls, keyboardPuzzle } from "./controls.mjs";
import { tutorial } from "./tutorial.mjs";
import { chromium } from "playwright";
import fs from "node:fs";
import path from "node:path";

const BASE = process.env.SMOKE_URL;
const OUT = path.resolve(process.env.SMOKE_OUT || "smoke-out");
const OWNED = process.env.SMOKE_OWNED === "1";
const HOSTED = process.env.SMOKE_HOSTED === "1";
if (!BASE) {
	console.error("SMOKE_URL is required");
	process.exit(2);
}
fs.mkdirSync(OUT, { recursive: true });

const logLines = [];
const failures = [];
const wakeups = [];
const IGNORED = [/favicon\.ico/, /fonts\.(googleapis|gstatic)\.com/];

function log(msg) {
	const line = `[smoke] ${msg}`;
	console.log(line);
	logLines.push(line);
}

function smokeUrl(raw) {
	const u = new URL(raw, BASE);
	u.searchParams.set("smoke", "1");
	return u.toString();
}

// Both seats may sign against the same head. The losing commit or reveal
// must be signed again on the new head. Never read either player's picks.
const draftConflicts = new WeakMap();
function beginDraft(page, ranked = false) {
	draftConflicts.set(page, { ranked, replies: [], messages: 0, busy: 0, busyMessages: 0 });
}

async function checkDraft(page) {
	const draft = draftConflicts.get(page);
	draftConflicts.delete(page);
	if (draft.messages > draft.replies.length - draft.busy || draft.busyMessages > draft.busy ||
		!(await Promise.all(draft.replies)).every(Boolean)) {
		throw Error("unexplained transaction conflict in signed draft");
	}
	if (draft.replies.length) log("signed draft recovered from " + (draft.replies.length - draft.busy) +
		" stale ledger head(s) and " + draft.busy + " busy ranked submission(s)");
}

function watch(page, name) {
	// A WebSocket update can finish the draft before the final HTTP response.
	// Check only the request kind and the error, never the picks or salt.
	page.on("response", response => {
		const draft = draftConflicts.get(page);
		if (!draft || !response.url().endsWith("/v1/tx")) return;
		const busy = draft.ranked && response.status() === 503;
		if (!busy && response.status() !== 409) return;
		const request = response.request();
		const kind = request.postDataJSON()?.body?.payload?.type;
		if (request.method() !== "POST" || !["game.bench_commit", "game.bench_reveal"].includes(kind)) {
			failures.push(name + ": conflict outside the signed draft");
			return;
		}
		if (busy) draft.busy++;
		draft.replies.push(response.json().then(error => {
			// A concurrent ranked command owns the short lease until it commits.
			// Storage outages, proxy errors and all non-bench failures still fail.
			if (busy) return error.error === "host" &&
				error.reason === "Ranked match update in progress. Retry shortly.";
			if (["prev_mismatch", "stale_seq"].includes(error.error)) log("Draft contention: " + error.error);
			if (error.error === "prev_mismatch") return true;
			return error.error === "stale_seq" && error.current > error.got;
		}).catch(() => false));
	});
	page.on("console", (m) => {
		const text = m.text();
		if (text.includes("404") && /\/v1\/accounts\/[a-f0-9]{64}$/.test(m.location().url)) return;
		const draft = draftConflicts.get(page);
		// HTTP/2 has no reason phrase. Validate the matching JSON response in both cases.
		if (draft && m.location().url.endsWith("/v1/tx") && /409 \((?:Conflict)?\)$/.test(text)) {
			draft.messages++;
			return;
		}
		if (draft?.ranked && m.location().url.endsWith("/v1/tx") && /503 \((?:Service Unavailable)?\)$/.test(text)) {
			draft.busyMessages++;
			return;
		}
		if (/invite/i.test(text)) return;
		logLines.push(`[${name}] console.${m.type()}: ${text}`);
		if (IGNORED.some((re) => re.test(text))) return;
		if (/apa-kan: frame loop idle/.test(text)) wakeups.push(`${name}: ${text}`);
		if (m.type() === "error" || /panicked at|RuntimeError|unreachable executed/.test(text)) {
			failures.push(`${name}: console ${m.type()}: ${text}`);
		}
	});
	page.on("pageerror", (e) => {
		logLines.push(`[${name}] pageerror: ${e.message}`);
		failures.push(`${name}: page error: ${e.message}`);
	});
	page.on("requestfailed", (r) => {
		const url = r.url();
		logLines.push(`[${name}] requestfailed: ${url} ${r.failure()?.errorText}`);
		if (!IGNORED.some((re) => re.test(url))) failures.push(`${name}: request failed: ${url}`);
	});
}

async function snap(page) {
	const [raw, tick] = await page.evaluate(() => [
		document.getElementById("bevy-canvas")?.getAttribute("data-apakan-smoke"),
		window.__apakanTick,
	]);
	if (!raw) return null;
	const s = JSON.parse(raw);
	s.tick = tick; // bumped every Bevy update, unlike the snapshot (every 4 frames)
	return s;
}

async function waitSnap(page, pred, what, timeout = 60_000) {
	const end = Date.now() + timeout;
	let last = null;
	let seenFrame = -1;
	let seenAt = Date.now();
	while (Date.now() < end) {
		if (failures.length) throw new Error(`aborting on errors while waiting for ${what}`);
		last = await snap(page);
		if (last && pred(last)) return last;
		if (last && last.tick !== seenFrame) {
			seenFrame = last.tick;
			seenAt = Date.now();
		} else if (Date.now() - seenAt > 15_000) {
			// The game must keep ticking without input (bot turns, clock, hosted polling).
			// A frozen frame counter is a hang a player would see: fail, don't nudge.
			const env = await page.evaluate(() => `visibility=${document.visibilityState} focus=${document.hasFocus()} active=${document.activeElement?.id || document.activeElement?.tagName}`).catch(() => "?");
			const stack = await mainThreadStack(page);
			throw new Error(`frame stall: no Bevy update for 15s at tick ${seenFrame} (${env}) while waiting for ${what}${stack}`);
		}
		await page.waitForTimeout(150);
	}
	const stack = await mainThreadStack(page);
	throw new Error(`timed out waiting for ${what}; last snapshot: ${JSON.stringify(last)?.slice(0, 600)}${stack}`);
}

// When the game stops producing frames, pause the page's main thread over CDP and
// report where it is stuck (wasm function names survive in the bundle).
async function mainThreadStack(page) {
	try {
		const cdp = await page.context().newCDPSession(page);
		await cdp.send("Debugger.enable");
		const paused = new Promise((resolve) => cdp.once("Debugger.paused", resolve));
		await cdp.send("Debugger.pause");
		const ev = await Promise.race([paused, new Promise((r) => setTimeout(() => r(null), 5000))]);
		if (!ev) return "\nmain thread: idle (no pause within 5s)";
		const frames = ev.callFrames.slice(0, 40).map((f) => `    at ${f.functionName || "<anon>"} (${f.url.split("/").pop()}:${f.location.lineNumber})`);
		await cdp.send("Debugger.resume").catch(() => {});
		await cdp.detach().catch(() => {});
		return `\nmain thread stack:\n${frames.join("\n")}`;
	} catch (e) {
		return `\n(could not sample the main thread: ${e.message})`;
	}
}

async function shot(page, name) {
	const file = path.join(OUT, `${name}.png`);
	await page.screenshot({ path: file, timeout: 120_000 });
	log(`screenshot ${file}`);
}

async function load(page, url, name) {
	await page.goto(smokeUrl(url), { waitUntil: "load" });
	// Recovery operations can serve the v0.2.0 shell before the account cutover.
	if (name !== "reconnect" && await page.locator('link[href="/account/ui.css"]').count()) {
		await page.locator("#accounts.entry").waitFor();
		if (!await page.locator('[data-action="offline"]').count()) {
			await page.locator('[data-target="create"]').click();
			await page.locator("#accounts form button").click();
			await page.locator('[data-action="play"]').click();
		} else {
			await page.locator('[data-action="offline"]').click();
		}
	}
	// A 40+ MB wasm compiles on the page's main thread; next to a running game on a
	// small CI runner that can take well over 30s, so wait on the loader, then the canvas.
	await page.waitForSelector("#status.hidden", { state: "attached", timeout: 240_000 });
	await page.waitForSelector("#bevy-canvas", { state: "visible", timeout: 30_000 });
	if (await page.title() !== "Ododo") throw new Error(`${name}: expected Ododo page title`);
	const box = await page.locator("#bevy-canvas").boundingBox();
	if (!box || box.width < 100 || box.height < 100) throw new Error(`${name}: canvas missing or tiny: ${JSON.stringify(box)}`);
	const gl = await page.evaluate(() => {
		const c = document.createElement("canvas");
		return !!c.getContext("webgl2");
	});
	if (!gl) throw new Error(`${name}: WebGL2 unavailable in this browser`);
	return waitSnap(page, () => true, `${name}: first smoke snapshot`);
}

async function clickButton(page, label) {
	const s = await waitSnap(
		page,
		(s) => s.buttons.some((b) => b.label.trim() === label || b.label.startsWith(label)),
		`button "${label}"`,
		20_000,
	);
	const b = s.buttons.find((b) => b.label.trim() === label) || s.buttons.find((b) => b.label.startsWith(label));
	await page.mouse.click(b.x, b.y);
	log(`clicked "${b.label}" at ${Math.round(b.x)},${Math.round(b.y)}`);
	// SwiftShader can take longer than a fixed delay. Let Bevy process the press
	// before another action targets a control that survived the transition.
	await waitSnap(page, n => n.tick > s.tick + 1, "button press " + label);
}

// Watch the game's release update itself. Wall-clock time includes browser
// scheduling and varies considerably with software rendering on CI.
async function immediateTile(page, press, kind) {
	if (allowLegacyWeb()) return press();
	await page.evaluate(edge => {
		const canvas = document.querySelector("#bevy-canvas");
		window.tileResponse = null;
		let start;
		canvas.addEventListener(edge === "pressed" ? "pointerdown" : "pointerup",
			() => { start = performance.now(); }, {once: true, capture: true});
		const observer = new MutationObserver(() => {
			const {input, match} = JSON.parse(canvas.dataset.apakanSmoke);
			if (start === undefined || !input?.[edge]) return;
			observer.disconnect();
			window.tileResponse = {ms: performance.now() - start, selection: match.selection, log: match.log, ...input};
		});
		observer.observe(canvas, {attributes: true, attributeFilter: ["data-apakan-smoke"]});
	}, kind === "Hold" ? "pressed" : "released");
	await press();
	await page.waitForFunction(() => window.tileResponse, null, {timeout: 15000});
	const result = await page.evaluate(() => window.tileResponse);
	log(kind + " pointer event to game update " + Math.round(result.ms) + " ms");
	if (kind === "Hold") {
		if (!result.halo || result.selection !== "None") throw Error("Missing press feedback or premature selection");
	} else if (kind !== "Draft" && !result.selection.startsWith(kind)) {
		throw Error(kind + " did not respond on release");
	}
	// A draft pick adds one tray copy. Board selections only change overlays.
	if (result.new_faces > (kind === "Draft" ? 1 : 0)) throw Error(kind + " rebuilt unchanged tile faces");
	return result;
}

// Click one legal human action (setup pick, confirm, or a board move).
async function humanAction(page, name, timeout = 90_000) {
	const end = Date.now() + timeout;
	let s = null;
	let escFrame = -1;
	for (;;) {
		s = await waitSnap(page, (n) => n.screen === "match", `${name}: match`, 30_000);
		if (s.match.over || s.match.clicks.length > 0) break;
		// A half-made selection hides the next move; Esc clears it (once per fresh snapshot,
		// because Esc with nothing selected leaves the match).
		if (s.match.selection && s.match.selection !== "None" && s.frame > escFrame + 20) {
			log(`${name}: clearing selection ${s.match.selection}`);
			await page.keyboard.press("Escape");
			escFrame = s.frame;
		}
		if (Date.now() > end) throw new Error(`timed out waiting for ${name}: human turn; last snapshot: ${JSON.stringify(s).slice(0, 600)}`);
		await page.waitForTimeout(150);
	}
	if (s.match.over) return false;
	const key = (n) => JSON.stringify([n.match?.turn, n.match?.log, n.match?.setup, n.match?.clicks]);
	const before = key(s);
	log(`${name}: clicking ${s.match.clicks.map(([x, y]) => `${Math.round(x)},${Math.round(y)}`).join(" -> ")}`);
	let frame = s.frame;
	for (const [x, y] of s.match.clicks) {
		await page.mouse.click(x, y);
		// One click per rendered frame at least: SwiftShader can run at a few fps, and
		// two clicks inside one frame collapse into a single press at the last position.
		frame = (await waitSnap(page, (n) => n.frame > frame, `${name}: next frame`, 60_000)).frame;
	}
	// Snapshots are written every 4 frames; never act on one taken before the click landed.
	const fresh = await waitSnap(page, (n) => n.frame > frame, `${name}: fresh snapshot`, 60_000);
	const after = key(fresh) !== before ? fresh : await waitSnap(page, (n) => n.screen !== "match" || key(n) !== before, `${name}: response to click`, 45_000);
	if (after.match?.warning) log(`${name}: warning after click: ${after.match.warning}`);
	return true;
}

// Use dismissal controls on new profiles. This keeps the real gameplay tests
// independent of the tutorial cases and proves the return to each mode.
async function dismiss(page, course) {
	await waitSnap(page, s => course ? s.tutorial?.lesson === course : s.buttons.some(b=>b.action==="Start(Basics)"), "offer " + (course || "welcome"));
	await clickButton(page,course ? "Skip" : "Skip tutorial");
	await waitSnap(page,s=>!s.tutorial && s.buttons.some(b=>b.action==="Help"),"return to menu");
}

// Queue the events together. Waiting for a slow software renderer to
// acknowledge each point separately can turn a flick into a long press.
async function swipeRow(session, y, from, to) {
	const send = (type, x) => session.send("Input.dispatchTouchEvent", {
		type, touchPoints: x == null ? [] : [{x, y, id: 1}],
	});
	await Promise.all([
		send("touchStart", from),
		send("touchMove", (from + to) / 2),
		send("touchMove", to),
		send("touchEnd"),
	]);
}

// Start on Featured and return to the top of Head-to-Head for local play.
async function verifyMenuSwipes(page) {
	const session = await page.context().newCDPSession(page);
	const { width, height } = page.viewportSize();
	const find = (s, label) => s.buttons.find(b => b.label === label);
	const drag = async (y, from, to, endY = y) => {
		const send = (type, t) => session.send("Input.dispatchTouchEvent", {
			type, touchPoints: t == null ? [] : [{x: from + (to - from) * t, y: y + (endY - y) * t, id: 1}],
		});
		await send("touchStart", 0);
		for (let i = 1; i <= 6; i++) await send("touchMove", i / 6);
		await send("touchEnd");
		const end = await snap(page);
		return waitSnap(page, s => s.frame > end.frame + 5, "menu drag");
	};
	try {
		const left = 55, right = width - left;
		const initial = await waitSnap(page, s => find(s, "Featured") && find(s, "First Steps"), "puzzle menu");
		await page.keyboard.press("Slash");
		await waitSnap(page, s => find(s, "Swipe or tap the arrows ×"), "carousel controls");
		await shot(page, "controls-phone-carousel");
		const browsed = await drag(265, right, left, 277);
		if (!find(browsed, "One New Rule") || find(browsed, "Swipe or tap the arrows ×")) {
			throw Error("Swipe did not page and dismiss the inline tip");
		}
		await tapPhoneButton(page, "‹");
		await waitSnap(page, s => find(s, "First Steps"), "previous arrow");
		await tapPhoneButton(page, "›");
		await waitSnap(page, s => find(s, "One New Rule"), "next arrow");
		await tapPhoneButton(page, "‹");
		await waitSnap(page, s => find(s, "First Steps"), "back to first playlist");
		const next = await drag(265, right, left, 277);
		if (!find(next, "One New Rule") || find(next, "Featured")?.y !== find(initial, "Featured").y) {
			throw Error("Spotlight swipe failed or scrolled the page");
		}
		const play = find(next, "Start One New Rule");
		const back = await drag(play.y, play.x, right);
		if (!find(back, "First Steps")) throw Error("Swiping over Play started a game or missed the previous playlist");

		await tapPhoneButton(page, "Head-to-Head");
		await dismiss(page, "Duel");
		const scrolled = await drag(height - 100, width / 2, width / 2 + 6, 90);
		const arrow = find(scrolled, "›");
		if (!arrow || arrow.x + arrow.w / 2 > width || arrow.y >= height - 60) throw Error("Pattern arrow offscreen");
		// Capture the visible counter, since different patterns can have the same placement count.
		const counter = y => page.screenshot({clip: {x: width / 2 - 75, y: Math.round(y) - 30, width: 150, height: 60}});
		const compare = async (y, label) => {
			const first = await counter(y);
			await drag(arrow.y - 135, right, left);
			if (first.equals(await counter(y))) throw Error(label + " did not advance on a diagram swipe");
			await drag(y, left, right);
			if (!first.equals(await counter(y))) throw Error(label + " did not return on a counter swipe");
		};
		await compare(arrow.y, "pattern");
		await tapPhoneButton(page, scrolled.buttons.find(b => b.label.startsWith("Explore all")).label);
		const open = await waitSnap(page, s => find(s, "Next"), "expanded guide");
		await compare(find(open, "Next").y, "placement");

		await tapPhoneButton(page, "Tiles");
		const tiles = await waitSnap(page, s => find(s, "Skip") || find(s, "Collection"), "tiles menu");
		if (find(tiles, "Skip")) await tapPhoneButton(page, "Skip");
		for (const tab of ["Collection", "Decks"]) {
			if (tab === "Decks") await tapPhoneButton(page, tab);
			const marker = tab === "Decks" ? "Use in Head-to-Head" : "All";
			const gallery = await waitSnap(page, s => find(s, marker) && find(s, "Next ›"), tab);
			const y = find(gallery, "Next ›").y;
			const second = await drag(y, right, left, y - 15);
			if (find(second, "‹ Previous")?.y !== y) throw Error(tab + " swipe failed or scrolled the page at y=" + y + " to y=" + find(second, "‹ Previous")?.y);
			// Start between the 44px pagination row and the first row of cards.
			const first = await drag(y + 26, left, right);
			if (find(first, "‹ Previous") || !find(first, "Next ›")) throw Error(tab + " gap swipe failed");
		}
		await tapPhoneButton(page, "Head-to-Head");
		log("Touch paging verified for puzzles, patterns, placements, collection and decks");
	} finally {
		await session.detach();
	}
}

async function tapPhoneButton(page, label) {
	const s = await waitSnap(page, s => s.buttons.some(b => b.label === label), "phone control " + label);
	const {x, y} = s.buttons.find(b => b.label === label);
	await page.touchscreen.tap(x, y);
	log(`tapped "${label}" at ${Math.round(x)},${Math.round(y)}`);
	await waitSnap(page, n => n.tick > s.tick + 1, "tap " + label);
}

// Exercise the same touch and camera commands available on a phone. The
// local match has no background bot turns while we inspect the position.
async function phoneCamera(page) {
	const initial = await waitSnap(page, s => s.match?.hand?.[0] && s.buttons.some(b=>b.label==="Fit"), "phone hand");
	const cdp = await page.context().newCDPSession(page);
	const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", {
		type, touchPoints: points.map(([x,y],id)=>({x,y,id})),
	});
	const [x,y] = initial.match.hand[0];
	try {
		await swipeRow(cdp, y, 330, 50);
		const next = await waitSnap(page, s=> !s.match.hand[0] && s.match.hand[4], "next hand page");
		if (next.match.turn !== initial.match.turn || next.match.selection !== "None" || next.details || next.match.zoom !== 1) {
			throw Error("Paging the hand affected the board");
		}
		// Return from the name strip above the tiles.
		await swipeRow(cdp, y - 50, x, 310);
		const back = await waitSnap(page, s=>s.match.hand[0], "first hand page");
		await touch("touchStart", [[154,364],[236,364]]);
		await waitSnap(page,s=>s.frame>back.frame+4,"pinch start");
		for (let dx=10;dx<=60;dx+=10) {
			await touch("touchMove", [[154-dx,364],[236+dx,364]]);
			await page.waitForTimeout(100);
		}
		await touch("touchEnd", []);
		// A zoomed snapshot may have been published while both fingers
		// were still down. Let Bevy process their release before the tap.
		const released = await snap(page);
		await waitSnap(page, s=>s.frame > released.frame+4 && s.match.zoom>1.05,"match pinch");
		await tapPhoneButton(page,"Fit");
		await waitSnap(page, s=>s.match.zoom===1,"fit match");
		await shot(page, "controls-phone-fit-match");
		await tapPhoneButton(page,"Last move");
		await waitSnap(page, s=>s.match.zoom>1,"last move");
		await shot(page,"developed-last-move");
		await tapPhoneButton(page,"Fit");
		await waitSnap(page, s=>s.match.zoom===1,"fit after last move");
		await page.touchscreen.tap(x,y);
		await waitSnap(page,s=>s.match.selection==="Bench(0)","select before focusing");
		await tapPhoneButton(page,"Focus tile");
		const focused = await waitSnap(page,s=>s.match.zoom>1,"focus open home sites");
		if(focused.match.turn!==initial.match.turn || focused.match.selection!=="Bench(0)")throw Error("Focus played a tile");
		await shot(page,"developed-focus");
		await tapPhoneButton(page,"•••");
		await waitSnap(page, s=>s.buttons.some(b=>b.label==="Leave game"), "open phone help");
		await shot(page,"developed-help");
		await tapPhoneButton(page,"Controls");
		await waitSnap(page, s => s.control_tip === "Zoom", "match controls");
		await page.keyboard.press("ArrowLeft");
		await waitSnap(page, s => s.control_tip === "Focus", "match focus controls");
		await shot(page, "controls-phone-focus-tip");
		await tapPhoneButton(page, "Fit, last move or focus tile ×");
		await waitSnap(page, s => !s.control_tip, "dismiss match controls");
		const closed = await waitSnap(page, s=>s.buttons.some(b=>b.label==="Fit"), "return from phone help");
		if (closed.match.turn !== initial.match.turn || closed.match.selection !== "Bench(0)") {
			throw Error("Help changed the position or selection");
		}
	} finally {
		await cdp.detach();
	}
}

async function localHold(browser) {
	const desktop = { width: 1280, height: 800 };
	const phone = { width: 390, height: 844 };
	const ctx = await browser.newContext({ viewport: phone, isMobile: true, hasTouch: true });
	const page = await ctx.newPage();
	watch(page, "hold");
	const resize = async (size) => {
		const before = (await snap(page)).frame;
		await page.setViewportSize(size);
		await waitSnap(page, s => s.viewport?.[0] === size.width && s.frame > before + 4, "board resize");
	};
	const pair = async (name) => {
		await resize(desktop);
		await shot(page, name + "-desktop");
		await resize(phone);
		await shot(page, name + "-phone");
		await resize(desktop);
	};
	await load(page, "/", "hold");
	await tapPhoneButton(page, "Skip tutorial");
	await verifyMenuSwipes(page);
	await resize(desktop);
	await clickButton(page, "Local");
	await clickButton(page, "Untimed");
	await clickButton(page, "View deck");
	await clickButton(page, "Lock in deck");
	await waitSnap(page, s => s.match?.hand.length === 11 && !s.match.setup, "local eleven");
	await clickButton(page, "Patterns");
	await waitSnap(page, s => ["Crown", "Seed", "Bulb", "Close"].every(label => s.buttons.some(b => b.label === label)), "guide open");
	await pair("developed-guide");
	await clickButton(page, "Crown");
	await clickButton(page, "Next");
	await clickButton(page, "P2");
	await clickButton(page, "Previous");
	await pair("developed-placement");
	await clickButton(page, "Close");
	await waitSnap(page, s => !s.buttons.some(b => b.label === "Close"), "guide closed");
	for (let i=0;i<2;i++) await humanAction(page, "local opening");
	await waitSnap(page,s=>s.match.turn===2,"both human turns");
	await pair("developed-play");
	await resize(phone);
	await phoneCamera(page);
	await ctx.close();
}

async function reload(page) {
    await page.reload();
    if (await page.locator('link[href="/account/ui.css"]').count() &&
        await page.locator('meta[name="apakan:api-url"]').evaluate(m => m.content.startsWith("%"))) {
        await page.locator('[data-action="offline"]').click();
    }
    await page.waitForSelector("#status.hidden", { state: "attached", timeout: 240_000 });
}

async function offlineBotGame(browser) {
	const ctx = await browser.newContext({ hasTouch: true, viewport: { width: 1280, height: 800 } });
	const page = await ctx.newPage();
	watch(page, "offline");
	await load(page, "/", "offline");
	if (await legacyWeb(page)) {
        await shot(page, "01-home");
        await clickButton(page, "Head-to-Head");
        await clickButton(page, "Bot");
        await shot(page, "02-head-to-head");
        await clickButton(page, "Play");
    } else {
	await dismiss(page);
		await shot(page, "01-home");
		await clickButton(page, "Playlists");
		await shot(page, "01-playlists");
		await clickButton(page, "Completed");
		await shot(page, "01-completed");
		await clickButton(page, "Tiles");
		const pool = await waitSnap(page, s => s.buttons.some(b => b.label === "All"), "starter collection");
		// Only portrait cards are this tall at 1280×800. Compare in display
		// order, since the ECS query can return entities in a different order.
		const faces = s => s.buttons.filter(b => b.label && b.h > 100)
			.sort((a, b) => a.y - b.y || a.x - b.x).map(b => b.label);
		const initial = faces(pool);
		const chosen = s => s.buttons.filter(b => b.label.startsWith("Swap slot ")).sort((a,b) => a.y-b.y);
		const lineup = s => chosen(s).map(b=>b.label).join("|");
		let savedLineup;
		if (!allowLegacyWeb()) {
			if (initial.length !== 6) throw new Error("Expected a 3 × 2 collection page");
			let count = initial.length;
			while (count < 27 && (await snap(page)).buttons.some(b => b.label === "Next ›")) {
				await clickButton(page, "Next ›");
				count += faces(await snap(page)).length;
			}
			if (count !== 27) throw Error("Incomplete collection: " + count);
			await clickButton(page, "All");
		}
		await shot(page, "01-collection");
		await clickButton(page, initial[1]);
		await clickButton(page, "Decks");
		await waitSnap(page, s => s.buttons.some(b => b.label === "Use in Head-to-Head"), "saved deck");
		await shot(page, "01-decks");
		if (!allowLegacyWeb()) {
			await clickButton(page, "Edit active");
			await waitSnap(page, s => s.buttons.some(b => b.label === "Save and use"), "editing eleven");
			await shot(page, "01-edit-eleven");
			const cards = s => s.buttons.filter(b => b.label.startsWith("Inspect ")).sort((a,b) => a.y-b.y || a.x-b.x);
			const gallery = await snap(page);
			if (chosen(gallery).length !== 11 || cards(gallery).length !== 6) throw Error("Incorrect editor counts");
			await clickButton(page, "In deck");
			const first = cards(await snap(page))[0].label;
			await clickButton(page, first);
			await waitSnap(page, s => s.buttons.some(b => b.label === "Remove from deck"), "selected detail");
			await shot(page, "01-detail");
			await clickButton(page, "Remove from deck");
			await clickButton(page, "All tiles");
			// The removed slot is the first selected tile in collection order.
			for (let n=0; n<4 && !cards(await snap(page)).some(b=>b.label===first); n++) await clickButton(page, "Next ›");
			await clickButton(page, first);
			await clickButton(page, "Add to deck");
			const full = await waitSnap(page, s => chosen(s).length === 11, "restored eleven");
			const out = chosen(full).at(-1);
			await page.mouse.click(out.x,out.y);
			const options = s => s.buttons.filter(b => / pts? +· +[0-9] steps?$/.test(b.label));
			await waitSnap(page, s => options(s).length > 0, "swap options");
			const ready = s => s.buttons.some(b => b.label === "Confirm swap");
			for (let n=0; n<3 && !ready(await snap(page)); n++) {
				if (n) await clickButton(page, "Next ›");
				for (const item of options(await snap(page))) {
					await clickButton(page, item.label);
					if (ready(await snap(page))) break;
				}
			}
			await shot(page, "01-swap");
			await clickButton(page, "Confirm swap");
			const replaced = await waitSnap(page, s => chosen(s).length === 11, "confirmed swap");
			if (chosen(replaced).at(-1).label === out.label) throw Error("Slot unchanged after swap");
			savedLineup = lineup(replaced);
			await page.setViewportSize({width:390,height:844});
			const phone = await waitSnap(page, s => s.viewport?.[0] === 390 && cards(s).length===4, "two-column editor");
			await shot(page, "01-phone-editor");
			await tapPhoneButton(page, cards(phone)[0].label);
			await shot(page, "01-phone-detail");
			await tapPhoneButton(page, "‹ Back");
			await tapPhoneButton(page, "Review ›");
			const review = await waitSnap(page, s => chosen(s).length === 11, "phone review");
			await shot(page, "01-phone-review");
			await tapPhoneButton(page, chosen(review)[0].label);
			await waitSnap(page,s=>options(s).length>0,"phone comparison");
			await shot(page, "01-phone-swap");
			await tapPhoneButton(page, "‹ Back");
			await page.setViewportSize({width:1280,height:800});
			await waitSnap(page, s=>s.viewport?.[0]===1280 && chosen(s).length===11,"desktop restored");
			page.once("dialog", dialog => dialog.accept("Orchard"));
			await clickButton(page, "Save and use");
			await waitSnap(page, s => s.buttons.some(b => b.label.includes("Orchard")), "named eleven");
		}
		await reload(page);
		await clickButton(page, "Tiles");
		const restored = await waitSnap(page, s => s.buttons.some(b => b.label === "All"), "collection after reload");
		if (JSON.stringify(initial) !== JSON.stringify(faces(restored))) throw new Error("starter changed on reload");
		if (!allowLegacyWeb()) {
			await clickButton(page, "Decks");
			await waitSnap(page, s => s.buttons.some(b => b.label.includes("Orchard")), "saved deck after reload");
			await shot(page, "01-named-eleven");
			await clickButton(page, "Edit active");
			const reopened = await waitSnap(page, s => chosen(s).length === 11, "reload saved deck");
			if (lineup(reopened) !== savedLineup) throw Error("Reload did not preserve exact slot order");
			await clickButton(page, "Cancel");
		}
		await clickButton(page, "Head-to-Head");
		await dismiss(page, "Duel");
		await waitSnap(page, (s) => s.buttons.some((b) => b.label === "View deck"), "Head-to-Head page");
		await clickButton(page, "Bot");
		await shot(page, "02-head-to-head");
		await clickButton(page, "Explore all");
		await clickButton(page, "Next");
		await clickButton(page, "Player 2");
		await clickButton(page, "Previous");
		await shot(page, "02-placements");
		await clickButton(page, "View deck");
		await waitSnap(page, s => s.buttons.some(b => b.label === "Lock in deck"), "preselected deck");
		if ((await snap(page)).buttons.some(b => /Classic deal|Auto-deal/.test(b.label))) throw new Error("a random deal is selectable");
		await shot(page, "02-lock-in");
		await clickButton(page, "Lock in deck");
	}
	await waitSnap(page, (s) => s.screen === "match", "match screen");
	if (allowLegacyWeb()) {
		for (let step = 0; step < 40 && (await snap(page))?.match?.setup; step++) {
			await humanAction(page, "legacy setup");
		}
	}
	const inPlay = await waitSnap(page, s => s.screen === "match" && !s.match.setup, "fixed eleven");
	if (!allowLegacyWeb() && (inPlay.match.turn !== 0 || inPlay.match.hand.length !== 11)) {
		throw Error("Match did not start on the saved eleven");
	}
	await shot(page, "03-setup-done");
	// A long press must never spend a pick, placement or swap.
	const ready = await waitSnap(page, (s) => s.match?.clicks?.length > 0, "first human action");
	if (ready.control_tip || !(ready.match.remaining > 0)) throw Error("Expected uninterrupted timed turn");
	await page.keyboard.press("Slash");
	const manual = await waitSnap(page, s => s.control_tip === "Zoom", "timed Help");
	const ticking = await waitSnap(page, s => s.match.remaining < manual.match.remaining - 500, "clock during Help");
	if (!ticking.control_tip || ticking.match.turn !== ready.match.turn) throw Error("Help changed turn");
	await shot(page, "controls-desktop-timed");
	await page.keyboard.press("Escape");
	await waitSnap(page, s => s.control_tip === null, "dismiss timed Help");
	const [x, y] = ready.match.clicks[0];
	await page.mouse.move(x, y);
	await immediateTile(page, () => page.mouse.down(), "Hold");
	await waitSnap(page, (s) => s.details, "tile details after holding");
	await page.mouse.up();
	await shot(page, "03b-inspect");
	await clickButton(page, "Close");
	const closed = await waitSnap(page, (s) => !s.details, "closing tile details");
	if (closed.match.turn !== ready.match.turn || closed.match.selection !== "None") {
		throw new Error("inspecting a tile altered the match");
	}
	if (inPlay.match.rival !== undefined && inPlay.match.rival !== "Squib") throw Error("Wrong practice opponent");
	const startTurn = inPlay.match.turn;
	let moves = 0;
	for (; moves < 3; moves++) {
		if (!(await humanAction(page, `move ${moves + 1}`))) break;
	}
	const s = await waitSnap(page, (s) => s.match.turn > startTurn + 1 || s.match.over, "bot reply", 60_000);
	log(`made ${moves} moves; turn ${s.match.turn}; log: ${s.match.log}`);
	if (moves < 1) throw new Error("could not make a single move against the bot");
	await shot(page, "04-offline-moves");
	await clickButton(page, "Characters");
	await waitSnap(page, (s) => !s.characters, "minimal tiles");
	await shot(page, "04b-minimal");
	await page.setViewportSize({ width: 390, height: 844 });
	await waitSnap(page, (s) => s.viewport?.[0] === 390, "portrait layout");
	await shot(page, "04c-phone");
	await clickButton(page, "•••");
	await clickButton(page, "Switch artwork");
	await waitSnap(page, (s) => s.characters, "character tiles");
	await shot(page, "04d-phone-characters");
	await page.setViewportSize({ width: 1280, height: 800 });
	let desktop = await waitSnap(page, (s) => s.viewport?.[0] === 1280, "desktop layout");
	// Escape can clear a selection before it leaves a match. Sending a second
	// press on a timer can instead navigate the newly opened shell. Wait for
	// the game to publish a fresh match snapshot or finish leaving first.
	for (let i = 0; i < 2 && desktop.screen === "match"; i++) {
		await page.keyboard.press("Escape");
		desktop = await waitSnap(page,
			s => s.screen === "shell" || s.frame > desktop.frame + 4,
			"match response to Escape", 20_000);
	}
	const shell = await waitSnap(page, s => s.screen === "shell", "back to shell", 20_000);
	// Let the new menu process its first layout before targeting navigation.
	const home = await waitSnap(page, s => s.screen === "shell" && s.frame > shell.frame &&
		s.buttons.some(b => b.label === "Settings" || b.label.startsWith("Home") || b.label.startsWith("Back")), "shell nav");
	if (!home.buttons.some((b) => b.label === "Settings")) {
		await clickButton(page, home.buttons.find((b) => b.label.startsWith("Home") || b.label.startsWith("Back")).label);
	}
	await clickButton(page, "Settings");
	const settings = await waitSnap(page, (s) => s.buttons.some((b) => b.label.startsWith("Open license")), "Settings page");
	await shot(page, "05-settings");
	const checkPalette = !allowLegacyWeb() || "ring_palette" in settings;
	if (checkPalette && settings.ring_palette !== "Mosaic") throw Error("Expected Mosaic on a fresh profile");
	const checkRims = !allowLegacyWeb() || "rim_style" in settings;
	if (checkRims) {
		if (settings.rim_style !== "nested") throw new Error("Fresh profiles should use nested bands");
		await page.setViewportSize({ width: 320, height: 568 });
		await waitSnap(page, s => s.viewport?.[0] === 320 && ["Nested bands", "Split rims"].every(
			name => s.buttons.some(b => b.label === name && b.x - b.w / 2 >= 0 && b.x + b.w / 2 <= 320 &&
				b.y - b.h / 2 >= 0 && b.y + b.h / 2 <= 568 && b.h >= 44)), "mobile rim choices");
		await clickButton(page, "Split rims");
		await waitSnap(page, s => s.rim_style === "split" && s.characters, "split rims with characters");
		await shot(page, "05b-settings-split");
		if (checkPalette) {
			await page.setViewportSize({ width: 390, height: 844 });
			await waitSnap(page, s => s.viewport?.[0] === 390, "phone settings");
			for (const palette of ["Bright", "Fresco", "Mosaic", "Orchid"]) {
				await clickButton(page, palette);
				await waitSnap(page, s => s.ring_palette === palette && s.rim_style === "split" && s.characters, palette + " palette");
			}
			await shot(page, "05c-settings-palette");
		}
	}
	await clickButton(page, "Minimal");
	await waitSnap(page, s => !s.characters && (!checkRims || s.rim_style === "split"), "independent display preferences");
	// The shell normalizes the URL when leaving a match. Restore the test
	// flag before reload so the next page publishes frame snapshots.
	await page.evaluate(url => history.replaceState(null, "", url), smokeUrl(page.url()));
	await reload(page);
	await waitSnap(page, s => !s.characters && (!checkRims || s.rim_style === "split") &&
		(!checkPalette || s.ring_palette === "Orchid"), "saved display preferences after reload");
	await ctx.close();
}

// The hosted smoke hook never exposes picks or suggested moves while drafting.
// Visit each visible grid cell once until the client enables the lock button.
// At these desktop dimensions the grid is width-limited with seven columns.
const hostedViewport = { width: 960, height: 640 };
async function signRound(page, n) {
	const ready = s => s.buttons.some(b => b.label === "Lock in picks");
	const { width, height } = page.viewportSize();
	const phone = width < 790 && height > width * .95;
	// Mirror Gallery::new using public viewport dimensions only. Never read a
	// seat's secret picks or ask the hosted client to choose a card for us.
	const columns = phone ? 3 : 7;
	const top = phone ? 46 + 140 : height * (0.105 + 0.15) + 12;
	const tray = Math.min((width - 24) / 4, height * 0.128, 98);
	const bottom = height - (phone ? 64 + tray + 38 : 20);
	const split = phone ? width : width * .62;
	const span = phone ? Math.min((width - 24) / columns, 156) : Math.min((split - 32) / columns, 104);
	const rows = phone ? Math.min(5, Math.max(1, Math.floor((bottom - top) / (span * .89)))) : Math.ceil(n / columns);
	const step = Math.min(span, (bottom - top) / rows);
	const capacity = rows * columns;
	let state = await waitSnap(page, s => s.match?.setup && !ready(s), "signed draft grid");
	for (let i = 0; i < n && !ready(state); i++) {
		if (i > 0 && i % capacity === 0) {
			const next = state.buttons.find(b => b.label === "›" && b.y < top);
			if (!next) throw Error("Missing draft gallery navigation");
			await page.mouse.click(next.x, next.y);
			const tick = (await snap(page)).tick;
			state = await waitSnap(page, s => s.frame > tick, "next draft page", 120_000);
		}
		const row = Math.floor(i % capacity / columns);
		const cols = phone ? columns : Math.min(columns, n - columns * row);
		const x = split / 2 + (i % columns - (cols - 1) / 2) * step;
		const y = (top + bottom) / 2 + (row - (rows - 1) / 2) * step;
		await page.mouse.click(x, y);
		// Wait for a snapshot after the press has reached the game. On slow
		// renderers the next snapshot can arrive well after the next tick.
		const tick = (await snap(page)).tick;
		state = await waitSnap(page, s => s.frame > tick, "pick resolved", 120_000);
	}
	await clickButton(page, "Lock in picks");
	await waitSnap(page, s => !s.buttons.some(b => b.label === "Lock in picks"), "picks submitted");
}

// During a reader upgrade the manifest describes the new server, while the
// old web image still serves traffic. Only deployment checks may use that UI.
const release = process.env.ODODO_MANIFEST
	? JSON.parse(fs.readFileSync(process.env.ODODO_MANIFEST, "utf8")) : null;

function allowLegacyWeb() {
	if (!release) return false;
	const { web, server } = release.sources || {};
	return (release.compatibility?.bench_draft ?? 0) < 2 ||
		Boolean(web?.sha && server?.sha && web.sha !== server.sha);
}

async function legacyWeb(page) {
	if (!allowLegacyWeb()) return false;
	const shell = await waitSnap(page, s => s.screen === "shell" && s.buttons.length > 0, "web client version");
	return shell.buttons.every(b => !("action" in b));
}

// This test exercises existing paid grants without initiating any checkout.
async function equipOwned(page, seat) {
	const api = await page.locator('meta[name="apakan:api-url"]').getAttribute("content");
	if (![api,BASE].every(url => new URL(url).hostname === "127.0.0.1")) throw Error("Disposable fixture only");
	await clickButton(page, "Tiles");
	await clickButton(page, "Decks");
	await clickButton(page, "Manage owned tiles");
	const shop = page.locator("#shop");
	const press = name => shop.getByRole("button", {name, exact:true}).first().click();
	const copies = shop.locator(".shop-copy");
	await copies.nth(2).waitFor();
	const first = await copies.first().locator("span").innerText();
	await press("Use in deck");
	const slots = shop.locator(".shop-slot");
	await slots.nth(26).waitFor();
	const starter = await slots.allInnerTexts();
	if (starter.length !== 27) throw Error("Incomplete personal deck");
	if (seat === 1) {
		await shot(page, "owned-choose");
		await page.setViewportSize({width:390,height:844});
		await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
		if (!await shop.evaluate(s=>s.scrollWidth <= s.clientWidth + 1)) throw Error("Mobile deck overflow");
		await shot(page, "owned-mobile");
		await page.setViewportSize(hostedViewport);
	}
	await press("Replace slot 1");
	await shop.getByText(/added to slot 1/).waitFor();
	if (await shop.getByRole("button", {name:"Use in deck"}).count() !== 2) throw Error("Duplicate copy available");
	if (seat === 1) {
		await press("Restore starter in slot 1");
		await shop.getByText(/Starter tile restored/).waitFor();
		await press("Use in deck");
		await slots.nth(26).waitFor();
		if (JSON.stringify(starter) !== JSON.stringify(await slots.allInnerTexts())) throw Error("Changed starter");
		await press("Replace slot 1");
		await shop.getByText(/added to slot 1/).waitFor();
		await shot(page,"owned-saved");
	}
	await press("View online deck");
	await slots.first().getByText("1. Merenmarch").waitFor();
	if (!(await slots.first().innerText()).includes(first)) throw Error("Wrong purchased copy");
	await press("Close shop");
	await shop.waitFor({state:"detached"});
	return Number(first.slice(1));
}

async function hostedJoin(browser) {
	const a = await browser.newContext({ viewport: hostedViewport, permissions: ["clipboard-read", "clipboard-write"] });
	const b = await browser.newContext({ viewport: hostedViewport });
	const pa = await a.newPage();
	const pb = await b.newPage();
	watch(pa, "host");
	watch(pb, "guest");
	let invite = null;
	pa.on("console", (m) => {
		// e.g. "Ododo invite (seat 2): http://host/#/game/<id>?seat=2&token=…"
		const hit = /invite/i.test(m.text()) && m.text().match(/https?:\/\/\S*\/game\/\S+/);
		if (hit && !invite) invite = hit[0];
	});
	await load(pa, "/", "host");
	const legacy = await legacyWeb(pa);
	if (legacy) {
		const viewport = { width: 1100, height: 760 };
		const before = (await snap(pa)).frame;
		await Promise.all([pa, pb].map(p => p.setViewportSize(viewport)));
		// Legacy clients only publish viewport changes during a match.
		await waitSnap(pa, s => s.frame > before + 4, "legacy lobby resize");
	} else {
		await dismiss(pa);
	}
	const owned = [];
	if (OWNED) {
		owned.push(await equipOwned(pa, 1));
		await load(pb, "/", "guest");
		await dismiss(pb);
		owned.push(await equipOwned(pb, 2));
		await pa.bringToFront();
	}
	await clickButton(pa, "Head-to-Head");
	if (!legacy) await dismiss(pa, "Duel");
	await clickButton(pa, legacy ? "Online" : "Challenge");
	await shot(pa, "10-host-online");
	await clickButton(pa, legacy ? "Play" : "Create challenge");
	const end = Date.now() + 30_000;
	while (!invite && Date.now() < end) {
		await pa.waitForTimeout(200);
	}
	if (!invite) throw new Error("host never produced a /game/<id> invite link");
	log("received game invite");
	await waitSnap(pa, (s) => s.screen === "match", "host match screen");
	await shot(pa, "11-host-waiting");
	if (!legacy) for (const p of [pa, pb]) beginDraft(p);
	await load(pb, invite, OWNED ? "reconnect" : "guest");
	await waitSnap(pb, (s) => s.screen === "match", "guest match screen");
	await shot(pb, "12-guest-joined");
	if (!legacy) {
		if (allowLegacyWeb()) for (const n of [27, 20]) await Promise.all([signRound(pa, n), signRound(pb, n)]);
		await Promise.all([pa, pb].map(p => waitSnap(p, s => s.match && !s.match.setup, "signed draft finished")));
	}
	// Whoever has clicks moves; the other side must see the turn advance.
	const movers = new Set();
	let moved = 0;
	const deadline = Date.now() + 240_000;
	while ((moved < 4 || movers.size < 2) && Date.now() < deadline) {
		const [sa, sb] = [await snap(pa), await snap(pb)];
		const mover = sa?.match?.clicks?.length ? pa : sb?.match?.clicks?.length ? pb : null;
		if (!mover) {
			await pa.waitForTimeout(250);
			continue;
		}
		const other = mover === pa ? pb : pa;
		const was = (await snap(other)).match;
		await humanAction(mover, mover === pa ? "host move" : "guest move");
		await waitSnap(other, (s) => JSON.stringify([s.match.turn, s.match.log, s.match.setup]) !== JSON.stringify([was.turn, was.log, was.setup]), "move to reach the other context", 30_000);
		movers.add(mover);
		moved++;
		log(`hosted: ${mover === pa ? "host" : "guest"} moved and the other side saw it`);
	}
	if (moved < 4 || movers.size < 2) throw new Error(`hosted: ${moved} moves from ${movers.size} seats`);
	if (!legacy) await Promise.all([pa, pb].map(checkDraft));
	// The reader checkpoint may still serve a pre-WebSocket client.
	if (!legacy || (await snap(pa)).match.network != null) {
		for (const player of [pa, pb]) {
			await waitSnap(player, (s) => s.match?.network === "Server only" && !s.match.provisional,
				"confirmed WebSocket delivery", 30_000);
		}
		log("both players confirmed server push");
	}
	await shot(pa, "13-host-after-moves");
	await shot(pb, "14-guest-after-moves");
	// Reopen the invite in the same guest context to recover the hosted position.
	const before = (await snap(pb)).match;
	const gameId = new URL(invite).hash.match(/game\/([a-zA-Z0-9_-]+)/)?.[1];
	if (!gameId) throw new Error("missing hosted game ID");
	const api = await pb.locator('meta[name="apakan:api-url"]').getAttribute("content");
	const view = async () => {
		const response = await b.request.get(api + "/v1/games/" + gameId);
		if (!response.ok()) throw new Error("hosted view unavailable");
		return response.json();
	};
	const saved = await view();
	// A reader-only checkpoint can still serve a schema-4 web image.
	const previousClient = allowLegacyWeb() && !await pa.evaluate(() => typeof window.apakanDeck === "function");
	const version = legacy ? (release.compatibility?.rules === 3 ? 3 : 1)
		: previousClient || release?.compatibility?.projection === 4 ? 4
		: allowLegacyWeb() ? 5 : release?.compatibility?.projection ?? 7;
	if (!allowLegacyWeb()) {
		const setup = saved.game.record.setup;
		for (const seat of ["p1", "p2"]) {
			const tiles = [...setup[seat + "_pick7"], ...setup[seat + "_extend"]];
			const ids = tiles.map(t => t.id);
			if (version === 7) {
				const cost = tiles.reduce((n, t) => n + t.n_rings + (t.emblem === "rosette" ? -1 : t.emblem && t.emblem !== "none" ? 1 : 0), 0);
				const movement = tiles.reduce((n, t) => n + t.dots, 0);
				if (saved.game.record.rules.game !== "j7" || !(cost <= 22 && movement <= 22)) {
					throw Error("Invalid signed J7 deck for " + seat);
				}
				log(seat + " signed J7 deck " + cost + " points, " + movement + " movement");
			}
			if (ids.length !== 11 || new Set(ids).size !== 11) throw Error("Expected eleven signed tiles per seat");
		}
		log("verified both signed elevens");
	}
	if (OWNED) {
		const {record} = saved.game;
		if (![5, 7].includes(version) || new Set(owned).size !== 2 || JSON.stringify(saved.owned) !== JSON.stringify(record.owned)) {
			throw Error("Signed replacements missing or mixed between accounts");
		}
		for (const [i,instance] of owned.entries()) {
			const [swap] = record.owned[i];
			const deck = record.setup["p"+(i+1)+"_deck"];
			const picks = record.setup["p"+(i+1)+"_pick7"];
			if (record.owned[i].length !== 1 || swap.instance_id !== instance || swap.slot !== 0 ||
				swap.generation_id !== 4 || deck.length !== 27 || deck[0].character !== "merenmarch" ||
				!picks.some(t => t.id === deck[0].id && t.character === "merenmarch")) {
				throw Error("Signed purchased tile was not drafted for seat "+(i+1));
			}
		}
		log("both seats drafted their own issued Merenmarch in the opening seven");
	}
	if (saved.v !== version) throw new Error(`expected hosted game version ${version}, got ${saved.v}`);
	if (!saved.game || !saved.seats.every(Boolean)) throw new Error("incomplete hosted game");
	await pb.close();
	const rejoined = await b.newPage();
	watch(rejoined, "reconnect");
	await load(rejoined, invite, "reconnect");
	await waitSnap(rejoined, (s) => s.screen === "match" && s.match.turn === before.turn &&
		s.match.player === before.player && s.match.log === before.log, "reconnected position");
	const restored = await view();
	if (JSON.stringify(saved.ledger) !== JSON.stringify(restored.ledger)) throw new Error("unexpected ledger change");
	fs.writeFileSync(path.join(OUT, "hosted.json"), JSON.stringify({ gameId, ledger: restored.ledger }));
	log("guest reconnected and ledger head matched");
	await a.close();
	await b.close();
}

// Follow an actual route. The hand compacts after a placement and the
// camera may have moved between actions, so refresh both coordinates.
async function puzzleRoute(page, index, stops, touch = false) {
	const press = ([x, y]) => touch ? page.touchscreen.tap(x, y) : page.mouse.click(x, y);
	const start = index === "board" ? 1 : 0;
	for (let i = start; i < stops.length; i++) {
		const to = stops[i];
		const { match: m } = await snap(page);
		const from = i === 0 ? m.hand[index] : m.nodes[stops[i - 1]];
		await immediateTile(page, () => press(from), i === 0 ? "Bench" : "Piece");
		const selected = await waitSnap(page, (s) => s.match?.selection?.startsWith(i === 0 ? "Bench" : "Piece"), "select puzzle tile");
		await press(selected.match.nodes[to]);
		const after = await waitSnap(page, (s) => s.match?.moves === m.moves + 1, "apply puzzle action");
		const [filled, total] = after.match.puzzle_progress;
		log(`${m.board} move ${after.match.moves} to ${to}, ${m.crown_total ? "goals" : "links"} ${filled}/${total}`);
	}
}

// The expanded catalog can put a particular board below the fold.
async function openPuzzle(page, name) {
	const search = page.getByRole("searchbox", {name: "Search puzzles"});
	if (!allowLegacyWeb() || await search.count()) await search.fill(name);
	const find = s => s.buttons.find(b => b.label.startsWith(name));
	const before = await waitSnap(page, find, name + " menu entry");
	const {x, y} = find(before);
	const {height} = page.viewportSize();
	if (y > height - 64 || y < 84) {
		await page.mouse.move(x, height / 2);
		await page.mouse.wheel(0, y - height / 2);
		await waitSnap(page, s => find(s)?.y > 84 && find(s).y < height - 64, name + " in view");
	}
	await clickButton(page, name);
}

async function puzzlePath(browser) {
	const page = await browser.newPage({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
	watch(page, "puzzle-path");
	await hideTips(page);
	await load(page, "/", "puzzle-path");
	await tapPhoneButton(page, "Skip tutorial");
	await tapPhoneButton(page, "Puzzles");
	await tapPhoneButton(page, "Skip");
	const search = page.getByRole("searchbox", {name:"Search puzzles"});
	await waitSnap(page, s => s.buttons.some(b => b.label === "Start First Steps"), "featured playlist");
	await shot(page, "featured-playlists");
	await search.fill("no such puzzle");
	await waitSnap(page, s => s.buttons.some(b => b.label === "Clear") &&
		!s.buttons.some(b => b.label === "Featured"), "no search results");
	await search.fill("bLoOm  fir");
	// Each route uses the current hand index or a site on the board.
	const boards = [
		["First Bloom", [[0,0,3], [0,0,4]]],
		["Twin Buds", [[1,0], [0,1], ["board",0,4], ["board",1,3,5]]],
		["Lantern Brook", [[0,4], [1,3], ["board",4,1], ["board",3,0], [0,5,2]]],
		["Heron Ford", [[2,1,7], [0,0,6], [0,2,5,8]]],
		["Sun Fan", [[2,1], [0,0], [0,2], ["board",1,4], ["board",0,3,6], ["board",2,8], ["board",4,10]]],
		["Star Halo", [[1,4], [1,5], ["board",4,7], ["board",5,1], ["board",7,2], [1,6], [0,4,0], ["board",6,3]]],
	];
	for (const [i, [name, routes]] of boards.entries()) {
		if (i === 0) {
			const menu = await waitSnap(page, s => s.buttons.some(b => b.label.startsWith(name)), name + " search");
			await shot(page, "learn-" + i + "-menu");
			await tapPhoneButton(page, menu.buttons.find(b => b.label.startsWith(name)).label);
		} else {
			await tapPhoneButton(page, i === 1 ? "Continue" : name);
		}
		const opened = await waitSnap(page, s => s.match?.board === name, name);
		await waitSnap(page, s => s.frame > opened.frame + 8 && !s.match.intro, name + " camera ready");
		await shot(page, "learn-" + i + "-opening");
		for (const [index, ...stops] of routes) await puzzleRoute(page, index, stops, true);
		const m = (await snap(page)).match;
		if (!m.over || !m.status.startsWith("Won") || m.moves !== i + 4) throw Error(name + " failed at par");
		await waitSnap(page, s => s.buttons.some(b => b.label === "View board"), "win dialog");
		await shot(page, "learn-" + i + "-solved");
		if (i === 0) {
			await tapPhoneButton(page, "View board");
			const review = await waitSnap(page, s => s.buttons.some(b => b.label === "Continue"), "review board");
			if (!review.match.over || review.match.moves !== m.moves) throw Error("Review changed solution");
		}
	}
	await tapPhoneButton(page, "View board");
	await tapPhoneButton(page, "Puzzles");
	await tapPhoneButton(page, "Clear");
	await tapPhoneButton(page, "Shuffle");
	await tapPhoneButton(page, "Clear all");
	const empty = await waitSnap(page, s => s.buttons.some(b => b.label === "Select all"), "empty pool");
	if (empty.buttons.some(b => b.label === "Start shuffle")) throw Error("Empty shuffle can start");
	await tapPhoneButton(page, "Beginner");
	await shot(page, "shuffle-beginner");
	await tapPhoneButton(page, "Start shuffle");
	const played = new Set();
	for (let i = 0; i < 3; i++) {
		const {match} = await waitSnap(page, s => s.match && !s.match.over && !s.match.intro, "shuffle draw");
		const entry = boards.slice(0, 3).find(([name]) => name === match.board);
		if (!entry || played.has(match.board)) throw Error("Unexpected shuffle draw " + match.board);
		played.add(match.board);
		for (const [index, ...stops] of entry[1]) await puzzleRoute(page, index, stops, true);
		if (i === 2) await tapPhoneButton(page, "View board");
		await tapPhoneButton(page, i === 2 ? "Puzzles" : "Next");
	}
	await waitSnap(page, s => s.screen === "shell" && s.buttons.some(b => b.label === "Start shuffle"), "shuffle return");
	await page.evaluate(url => history.replaceState(null, "", url), smokeUrl(page.url()));
	await reload(page);
	await tapPhoneButton(page, "Completed");
	await waitSnap(page, s => boards.every(([name], i) => s.buttons.some(b =>
		b.label.startsWith(name) && b.label.includes((i + 4) + " moves"))), "six saved scores");
	await shot(page, "learn-completed");
	await tapPhoneButton(page, "Shuffle");
	await tapPhoneButton(page, "Beginner");
	await waitSnap(page, s => s.buttons.some(b => b.label === "Select all"), "restored Beginner-only selection");
	await page.close();
}

// Regression profiles use the persisted opt-out. The controls and
// playlist profiles exercise the first-visit behavior separately.
async function hideTips(page) {
	await page.addInitScript(() => localStorage.setItem("ododo.controls.v1",
		JSON.stringify({hidden: true, seen: []})));
}

async function puzzleGrove(browser) {
	const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
	const page = await ctx.newPage();
	watch(page, "puzzle");
	await hideTips(page);
	await load(page, "/", "puzzle-home");
    const legacy = await legacyWeb(page);
    if (!legacy) await dismiss(page);
	await clickButton(page, "Puzzles");
    if (!legacy) await dismiss(page, "Puzzle");
	if (!legacy) await page.getByRole("searchbox", {name:"Search puzzles"}).waitFor();
	await shot(page, "20-puzzles-menu");
	await openPuzzle(page, "Crown Ascent");
	const opened = await waitSnap(
		page,
		(s) => s.screen === "match" && s.match && s.match.solo,
		"puzzle match",
		90_000,
	);
	log(`puzzle open zoom=${opened.match.zoom} status=${opened.match.status} intro=${opened.match.intro}`);
	await waitSnap(
		page,
		(s) => s.match && s.match.intro === false,
		"puzzle intro settled",
		90_000,
	);
	await shot(page, "21-puzzle-start");
	const z0 = (await snap(page)).match.zoom;
	await page.mouse.move(640, 400);
	await page.mouse.wheel(0, z0 >= 2.5 ? 480 : -480);
	await page.waitForTimeout(300);
	await page.keyboard.down("KeyD");
	await page.waitForTimeout(250);
	await page.keyboard.up("KeyD");
	await waitSnap(
		page,
		(s) => s.match && Math.abs((s.match.zoom ?? z0) - z0) > 0.02,
		"puzzle zoomed",
		60_000,
	);
	await shot(page, "22-puzzle-zoom");
	await clickButton(page, "Recenter");
	await page.waitForTimeout(300);
	await shot(page, "23-puzzle-recenter");
	await waitSnap(page, (s) => Math.abs(s.match.zoom - z0) < 0.02, "fit puzzle");
	await puzzleRoute(page, 0, [0, 3, 39, 59]);
	await waitSnap(page, (s) => s.match?.crown_filled === 1, "first matching leaf");
	await shot(page, "24-puzzle-play");
	await clickButton(page, "Undo");
	await waitSnap(page, (s) => s.match?.moves === 3 && !s.match.crown_filled, "undo last step");
	await clickButton(page, "•••");
	await clickButton(page, "Next deal");
	await waitSnap(page, (s) => s.match?.deal === 2 && s.match.moves === 0, "second deal");
	await clickButton(page, "•••");
	await clickButton(page, "Give up");
	await waitSnap(page, (s) => s.match?.over, "puzzle fail");
	await shot(page, "25-puzzle-fail");
	await clickButton(page, "Retry");
	await waitSnap(page, (s) => s.match?.deal === 2 && !s.match.over, "retry same deal");
	await shot(page, "26-puzzle-retry");

	for (const [board, id, guard, index, stops] of [
		// Teal crosses the two-ring guardian at 9 on the way from 5 to 14.
		["Lily Delta", "27-delta", 9, 1, [0, 5, 14, 22]],
		["Peacock Court", "28-plume", 9, 0, [4, 6, 23]],
	]) {
		await clickButton(page, "Puzzles");
		const shell = await waitSnap(page, (s) => s.screen === "shell" && s.buttons.length, "back to shell");
		if (!shell.buttons.some((b) => b.label.startsWith(board))) await clickButton(page, "Puzzles");
		await openPuzzle(page, board);
		const start = await waitSnap(page, (s) => s.match?.board === board && !s.match.intro, board);
		await shot(page, id);
		await page.mouse.click(...start.match.nodes[guard]);
		await waitSnap(page, (s) => s.details && s.match.moves === 0, "inspect opponent");
		await shot(page, id + "-detail");
		await page.keyboard.press("Escape");
		await waitSnap(page, (s) => !s.details, "close opponent detail");
		await puzzleRoute(page, index, stops);
		const { match } = await snap(page);
		if (match.crown_filled !== 1 || match.patrol.length !== (board === "Lily Delta" ? 0 : 1)) {
			throw new Error(board + " did not resolve its opening route");
		}
		await shot(page, id + "-play");
	}
	// Inspect the rival at its new position on a narrow screen.
	await page.setViewportSize({ width: 390, height: 844 });
	const mobile = await waitSnap(page, (s) => s.viewport[0] === 390 && s.match?.patrol.length, "portrait patrol");
	await shot(page, "29-plume-phone");
	const [, rival] = mobile.match.patrol[0];
	await page.mouse.click(...mobile.match.nodes[rival]);
	await waitSnap(page, (s) => s.details && s.match.moves === mobile.match.moves, "inspect moved rival");
	await shot(page, "29-plume-phone-detail");
	await ctx.close();
}

// Chromium reports devicePixelContentBoxSize to winit using its actual
// display scale. Setting only Playwright's page scale gives a false failure.
const density = process.env.SMOKE_DENSITY;
if (density && !["1", "2", "3"].includes(density)) throw Error("SMOKE_DENSITY must be 1, 2 or 3");
const browser = await chromium.launch({
	headless: true,
	executablePath: process.env.CHROMIUM_PATH || undefined,
	args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist",
		...(density ? ["--force-device-scale-factor=" + density] : [])],
});

async function puzzleDensity(browser) {
	const viewport = {width: 390, height: 844};
	const page = await browser.newPage({viewport, deviceScaleFactor: Number(density), isMobile: true, hasTouch: true});
	watch(page, "density");
	await load(page, "/#/puzzles?play=night-garden", "density");
	const initial = await waitSnap(page, s => s.illustration && s.match?.hand[0] && !s.match.intro, "puzzle artwork");
	async function verifySize(width, height) {
		await page.waitForFunction(({width, height, ratio}) => {
			const canvas = document.querySelector("#bevy-canvas");
			const box = canvas.getBoundingClientRect();
			const gl = canvas.getContext("webgl2");
			return devicePixelRatio === ratio && box.width === width && box.height === height &&
				canvas.width === width * ratio && canvas.height === height * ratio &&
				gl?.drawingBufferWidth === canvas.width && gl.drawingBufferHeight === canvas.height;
		}, {width, height, ratio: Number(density)}, {timeout: 60000});
		log(`checked ${width}×${height} at ${density}×`);
	}
	await verifySize(viewport.width, viewport.height);
	if (initial.control_tip) await tapPhoneButton(page, "Hold to inspect ×");
	await page.touchscreen.tap(...initial.match.hand[0]);
	const picked = await waitSnap(page, s => s.match?.selection === "Bench(0)", "select tile");
	await page.touchscreen.tap(...picked.match.nodes[2]);
	const placed = await waitSnap(page, s => s.match?.moves === 1, "place tile");
	if ([picked, placed].some(s => s.illustration !== initial.illustration)) {
		throw Error("selection or placement rebuilt the puzzle illustration");
	}
	await page.setViewportSize({width: 360, height: 740});
	await verifySize(360, 740);
	await waitSnap(page, s => s.illustration && s.illustration !== placed.illustration && s.match?.moves === 1, "refit illustration");
	await page.close();
}

// Two isolated browser accounts must reach the same board without an invite.
async function rankedMatch(browser) {
	const desktop = {width: 1280, height: 900};
	const pages = await Promise.all(["north", "south"].map(async name => {
		const page = await browser.newPage({viewport: desktop});
		watch(page, name);
		page.on("console", message => {
			if (/Ododo invite/i.test(message.text())) failures.push("Ranked game advertised an invite");
		});
		await load(page, "/", name);
		await dismiss(page);
		await clickButton(page, "Head-to-Head");
		await dismiss(page, "Duel");
		return page;
	}));
	const [a, b] = pages;
	await clickButton(a, "Bot");
	await clickButton(a, "Squib");
	await clickButton(a, "Captain");
	await shot(a, "practice");
	await a.setViewportSize({width: 390, height: 844});
	await waitSnap(a, s => s.viewport[0] === 390, "portrait selector");
	await clickButton(a, "Waking Rose");
	await shot(a, "practice-phone");
	await a.setViewportSize(desktop);
	await waitSnap(a, s => s.viewport[0] === desktop.width, "wide lobby");
	await Promise.all(pages.map(async p => {
		await clickButton(p, "Online");
		// Both practice and ranked have a blitz button at different positions.
		await waitSnap(p, s => s.buttons.some(b => b.label === "Review deck"), "online controls");
		await clickButton(p, "2 + 1");
		if (p === a) await shot(p, "online");
		await clickButton(p, "Review deck");
		await waitSnap(p, s => s.buttons.some(b => b.label === "Find match"), "rated deck review");
	}));
	await clickButton(a, "Find match");
	await waitSnap(a, s => s.buttons.some(b => b.label === "Cancel search"), "search");
	await shot(a, "search");
	// Refresh a waiting tab. It must resume its signed ticket rather than
	// losing the reservation or competing against its old seat.
	// Reduce software rasterization during the 45-second ticket lifetime.
	await b.setViewportSize({width: 320, height: 568});
	await a.setViewportSize(hostedViewport);
	const started = Date.now();
	const [nextPoll] = await Promise.all([
		a.waitForResponse(r => r.url().endsWith("/v1/matchmaking") && r.request().method() === "POST" && r.ok(), {timeout: 90_000}),
		reload(a).then(() => log("Ranked reload completed in " + (Date.now() - started) + " ms")),
	]);
	await waitSnap(a, s => s.buttons.some(b => b.label === "Cancel search"), "queue after refresh");
	if (!(await nextPoll.json()).waiting) throw Error("Expected a single waiting ticket");
	await b.setViewportSize(hostedViewport);
	await waitSnap(b, s => s.viewport[0] === hostedViewport.width, "second lobby resized");
	await clickButton(a, "Cancel search");
	await waitSnap(a, s => s.buttons.some(b => b.label === "Find match"), "cancel");
	await Promise.all(pages.map(async p => {
		beginDraft(p, true);
		await clickButton(p, "Find match");
		await waitSnap(p, s => s.match && !s.match.setup, "fixed rated match", 90000);
		await p.setViewportSize(hostedViewport);
		await waitSnap(p, s => s.viewport[0] === hostedViewport.width, "match layout");
	}));
	// A placeholder view also has no picker. Wait for a real legal opening.
	await Promise.any(pages.map(p => waitSnap(p,
		s => s.match?.clicks.length > 0 && !s.match.setup, "rated opening", 90000)));
	await shot(a, "ranked-eleven");
	const id = new URL(a.url()).hash.split("/game/")[1];
	if (!id?.startsWith("rank-v1-2-") || !b.url().endsWith(id)) throw Error("Wrong queue or game");
	const api = await a.locator('meta[name="apakan:api-url"]').getAttribute("content");
	const read = async path => {
		const response = await a.request.get(api + path);
		if (!response.ok()) throw Error("Unable to read ranked projection");
		return response.json();
	};
	const score = () => read("/v1/matchmaking/" + id);
	const before = await score();
	if (before.ms.some(t => t > 120000 || t <= 0) || !before.ms.includes(120000)) throw Error("Wrong starting clocks");
	for (const [width, height] of [[320, 568], [390, 844]]) {
		await a.setViewportSize({width,height});
		await waitSnap(a, s => s.viewport[0] === width && s.match && !s.match.setup, "portrait rated match");
		await shot(a, "ranked-eleven-" + width);
	}
	await a.setViewportSize(hostedViewport);
	await waitSnap(a, s => s.viewport[0] === hostedViewport.width, "ranked match resize");
	await Promise.all(pages.map(p => waitSnap(p, s => s.match && !s.match.setup, "rated match")));
	const movers = new Set();
	const deadline = Date.now() + 120_000;
	while (movers.size < 2 && Date.now() < deadline) {
		const [left, right] = await Promise.all(pages.map(snap));
		const mover = left.match.clicks.length ? a : right.match.clicks.length ? b : null;
		if (!mover) {
			await a.waitForTimeout(200);
			continue;
		}
		const other = mover === a ? b : a;
		const before = (other === a ? left : right).match.turn;
		// The first action for either seat is an ADD. With software rendering
		// a bench tap can be missed during the board transition. Confirm
		// selection before tapping a site so a half-action cannot pass.
		const points = (mover === a ? left : right).match.clicks;
		if (points.length !== 2) throw new Error("Expected a two-tap ranked opening");
		const [tile, site] = points;
		let picked = false;
		for (let i = 0; i < 3 && !picked; i++) {
			await mover.mouse.click(...tile, { delay: 100 });
			const tick = (await snap(mover)).tick;
			const state = await waitSnap(mover, s => s.frame > tick, "rated tile selection");
			picked = state.match.selection.startsWith("Bench");
		}
		if (!picked) throw new Error("Could not select a rated bench tile");
		await mover.mouse.click(...site, { delay: 100 });
		await waitSnap(other, s => s.match.turn !== before, "opponent received rated move");
		movers.add(mover);
	}
	if (movers.size !== 2) throw new Error("Both rated seats must make a move");
	await Promise.all(pages.map(checkDraft));
	await shot(a, "ranked-play");
	const current = await score();
	if (!current.active || current.ms.some(t => t <= 0 || t > 121000)) throw Error("Invalid authoritative clock");
	const view = await read("/v1/games/" + id);
	const ratings = () => Promise.all(view.seats.map(async seat => (await read("/v1/accounts/" + seat.account)).elo_milli));
	const old = await ratings();
	const timeout = process.env.SMOKE_RANKED_TIMEOUT === "1";
	if (!timeout) {
		await a.keyboard.press("Escape");
		await clickButton(a, "Leave game");
	}
	const settled = await Promise.all(pages.map(p => waitSnap(p, s => s.match?.over && s.match?.ranked?.outcome &&
		s.buttons.some(b => b.label === "Back to lobby"), "confirmed rated result", timeout ? 155000 : 30000)));
	const final = await score();
	if (final.outcome !== (timeout ? "timeout" : "resign") || !final.winner || final.active || !final.delta ||
		settled.some(s => s.match.rival || s.match.clicks.length || s.match.ranked.winner !== final.winner)) {
		throw Error("Players did not agree on the final rated result");
	}
	await shot(a, "ranked-result");
	await reload(b);
	await waitSnap(b, s => s.match?.over && s.match.ranked?.winner === final.winner, "archived result");
	const updated = await ratings();
	if (updated[0] !== old[0] + final.delta || updated[1] !== old[1] - final.delta) throw Error("Ratings changed incorrectly");
	await Promise.all(pages.map(async p=>{
		await clickButton(p, "Back to lobby");
		await waitSnap(p, s=>s.screen==="shell" && s.buttons.some(b=>b.label==="Find match"), "return to rated lobby");
	}));
	log("ranked refresh, cancellation, portrait play, clocks, result and Elo verified");
	await Promise.all(pages.map(p => p.close()));
}

const profileFailures = [];
let code = 0;
try {
	const helpers = {watch, load, reload, waitSnap, shot, log, snap, tapPhoneButton, clickButton, puzzleRoute};
	// These profiles each create a fresh context. A failed assertion in
	// one should still leave review frames from the independent profiles.
	const all = process.env.SMOKE_TUTORIAL === "all";
	const check = async test => {
		try {
			await test(browser, helpers);
		} catch (error) {
			if (!all || failures.length) throw error;
			log(test.name + " failed: " + error.message);
			profileFailures.push(String(error.stack || error));
		}
	};
	if (all || process.env.SMOKE_CONTROLS === "1") {
		await check(keyboardPuzzle);
		await check(controls);
	}
	if (all || process.env.SMOKE_PLAYLISTS === "1") {
		const { playlists } = await import("./playlists.mjs");
		await check(playlists);
	}
	if (all || process.env.SMOKE_HOLD === "1") await check(localHold);
	if (all || process.env.SMOKE_PUZZLES === "1") await check(puzzlePath);
	if (process.env.SMOKE_TUTORIAL) await check(tutorial);
	if (density) await puzzleDensity(browser);
	else if (process.env.SMOKE_ONLY_HOSTED !== "1" && process.env.SMOKE_TUTORIAL_ONLY !== "1") {
		await offlineBotGame(browser);
		await puzzleGrove(browser);
	}
	if (HOSTED) await hostedJoin(browser);
	if (process.env.SMOKE_RANKED === "1") await rankedMatch(browser);
} catch (e) {
	failures.push(String(e?.stack || e));
} finally {
	await browser.close();
	failures.push(...profileFailures);
	fs.writeFileSync(path.join(OUT, "console.log"), logLines.join("\n") + "\n");
	if (failures.length) {
		console.error("SMOKE FAILED:\n" + failures.map((f) => `  - ${f}`).join("\n"));
		code = 1;
	} else {
		if (wakeups.length) log(`note: the host page's frame-loop watchdog woke Bevy ${wakeups.length}x:\n  ${wakeups.join("\n  ")}`);
		log(`SMOKE PASSED (${process.env.SMOKE_ONLY_HOSTED === "1" ? "hosted" : HOSTED ? "offline + hosted" : "offline"}); artifacts in ${OUT}`);
	}
}
process.exit(code);
