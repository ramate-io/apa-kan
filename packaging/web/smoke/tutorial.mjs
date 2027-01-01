// Real pointer, touch and keyboard inputs on the compiled Bevy canvas.
// No practice positions, solutions or progress are injected into the client.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const desktop = { width: 1400, height: 830 };
const phone = { width: 390, height: 844 };
const narrow = { width: 320, height: 640 };
const key = "ododo.tutorial.v1";
const match = (s, id) => s.buttons.find(b => b.action === id) ?? s.buttons.find(b => b.label.trim() === id);

async function run(browser, { watch, load, reload, waitSnap, shot, log, puzzleRoute }, name, viewport, url, test, legacy) {
	const touch = viewport !== desktop;
	const ctx = await browser.newContext({ viewport, hasTouch: touch, isMobile: touch, reducedMotion: "reduce" });
	const page = await ctx.newPage();
	watch(page, name);
	// Start with an existing offline seed. Opening a deck may otherwise create it.
	if (test === "both") {
		await page.addInitScript(() => {
			const id = "ododo.offline-deck.v1";
			if (localStorage.getItem(id) === null) localStorage.setItem(id, "285");
		});
	}
	const writes = [];
	page.on("request", r => {
		if (!["GET", "HEAD", "OPTIONS"].includes(r.method())) writes.push(r.method());
	});
	page.on("websocket", () => writes.push("websocket"));
	// Seed each historical format in its own disposable profile before
	// startup. Reloading an account that is still loading aborts its reads.
	if (legacy) {
		await page.addInitScript(([k, saved]) => {
			if (localStorage.getItem(k) === null) localStorage.setItem(k, JSON.stringify({
				welcome: true, puzzle: "skipped", duel: "completed", ...saved,
			}));
		}, [key, legacy]);
	}
	if (name === "narrow") {
		await page.addInitScript(() => localStorage.setItem("apakan.rims.v1", "split"));
	}
	if (name === "blocked") {
		// Deny preference access without blocking the separate account handoff.
        await page.addInitScript(k => {
            for (const method of ["getItem", "setItem"]) {
                const original = Storage.prototype[method];
                Storage.prototype[method] = function(id, ...args) {
                    if (id === k) throw new DOMException("Storage blocked", "SecurityError");
                    return original.call(this, id, ...args);
                };
            }
        }, key);
	}
	const wait = (pred, what) => waitSnap(page, s => {
		if (!["play", "handoff"].includes(name)) assert(!s.match, "practice started a match");
		return pred(s);
	}, name + " " + what);
	const button = id => wait(s => match(s, id), id);
	const practice = (lesson, step) => wait(s => s.tutorial?.lesson === lesson &&
		s.tutorial.step === step && !s.tutorial.solved && match(s, "Skip"), lesson + " " + step);
	const capture = id => shot(page, "tutorial-" + name + "-" + id);
	const progress = () => page.evaluate(k => JSON.parse(localStorage.getItem(k)), key);
	const menu = id => wait(s => !s.tutorial && !s.match &&
		s.buttons.some(b => b.label.startsWith(id)), "menu " + id);
	async function tap(id, twice = false) {
		let s = await button(id);
		let { x, y } = match(s, id);
		const { width, height } = page.viewportSize();
		// Short screens can scroll underneath a fixed header and footer.
		if (s.tutorial && !["Skip", "Back", "Exit"].includes(id) &&
			(y < 56 || y > height - 52)) {
			await page.mouse.move(width / 2, height / 2);
			await page.mouse.wheel(0, y - height / 2);
			s = await wait(n => n.frame > s.frame && match(n, id)?.y !== y, "scroll " + id);
			({ x, y } = match(s, id));
		}
		assert(x > 0 && x < width && y > 0 && y < height, id + " out of bounds at " + [x, y]);
		log(name + " " + id);
		if (touch) {
			await page.touchscreen.tap(x, y);
			if (twice) await page.touchscreen.tap(x, y);
		} else {
			await page.mouse.click(x, y, { clickCount: twice ? 2 : 1 });
		}
	}
	async function select(id) {
		await tap(id);
		await wait(s => s.tutorial?.selected === id, "selected " + id);
	}
	async function keyboard(id) {
		let state = await button(id);
		for (const _ of state.buttons) {
			if (state.tutorial.focus === id) break;
			const before = state.tutorial.focus;
			await page.keyboard.press("Tab");
			state = await wait(s => s.tutorial?.focus && s.tutorial.focus !== before, "keyboard focus");
		}
		assert.equal(state.tutorial.focus, id);
		await page.keyboard.press("Enter");
	}
	async function solve(id) {
		await tap(id);
		return wait(s => s.tutorial?.solved && match(s, "Retry"), "solved after " + id);
	}
	async function wrong(id) {
		const before = await button(id);
		await tap(id);
		const after = await wait(s => s.tutorial?.feedback &&
			s.tutorial.feedback !== before.tutorial.feedback, "feedback for " + id);
		assert(!after.tutorial.solved);
		assert.equal(after.tutorial.actions, before.tutorial.actions);
	}
	async function phase(id) {
		await tap(id);
		await wait(s => s.tutorial?.phase === 1 && match(s, "Next"), "intermediate result");
	}
	async function rotate(size) {
		await page.setViewportSize(size);
		await wait(s => s.viewport[0] === size.width && s.viewport[1] === size.height, "rotation");
	}
	async function firstChapter() {
		await tap("Start(Basics)");
		await practice("Basics", 1);
		await capture("01-first-move");
		await select("Site(0)");
		await solve("Site(1)");
		await capture("01-flower");
		await tap("Retry");
		const reset = await practice("Basics", 1);
		assert(!reset.tutorial.hint && !reset.tutorial.feedback);
		await select("Site(0)");
		await wrong("Site(2)");
		await capture("02-wrong-step");
		await tap("Hint");
		await wait(s => s.tutorial?.hint, "hint");
		await capture("03-hint");
		await tap("Hint");
		await wait(s => !s.tutorial.hint, "hide hint");
		assert.equal((await practice("Basics", 1)).tutorial.selected, "Site(0)");
		await solve("Site(1)");
		await tap("Next", true);
		await practice("Basics", 2);
		await tap("Back");
		await practice("Basics", 1);
		await select("Site(0)");
		await solve("Site(1)");
		await tap("Next");
		await practice("Basics", 2);
		if (name === "phone") {
			await rotate({ width: phone.height, height: phone.width });
			await capture("02-landscape");
			await rotate(phone);
			await practice("Basics", 2);
		}
		await select("Site(0)");
		await solve(name === "desktop" ? "Site(4)" : "Site(2)");
		await capture("02-walk");
		await tap("Next");
		await practice("Basics", 3);
		await wrong("Site(0)");
		await select("Site(1)");
		await wrong("Site(3)");
		assert.equal((await practice("Basics", 3)).tutorial.selected, "Site(1)");
		await solve("Site(2)");
		await button("FirstSteps");
		await capture("03-first-steps");
	}
	async function basics() {
		await firstChapter();
		await tap("Next");
		await practice("Basics", 4);
		await wrong("Answer(1)");
		await solve("Answer(2)");
		await tap("Next");
		for (const [step, label, miss, goal] of [[5,"open",1,2], [6,"crossing",1,2], [7,"blocked",2,4]]) {
			await practice("Basics", step);
			await select("Site(0)");
			await wrong("Site(" + miss + ")");
			await capture("05-" + label);
			assert.equal((await practice("Basics", step)).tutorial.selected, "Site(0)");
			await solve("Site(" + goal + ")");
			await tap("Next");
		}
		await practice("Basics", 8);
		await capture("13-support");
		await wrong("Site(3)");
		await select("Site(1)");
		await solve("Site(2)");
		await capture("14-helper");
		await tap("Next");
		for (const [step, label, choice] of [[9, "tie", 3], [10, "two-helpers", 1], [11, "two-steps", 1]]) {
			await practice("Basics", step);
			await capture("14-" + label);
			await wrong(choice === 1 ? "Site(3)" : "Site(1)");
			await select("Site(" + choice + ")");
			if (step === 11) await wrong("Site(6)");
			await solve("Site(2)");
			await capture("14-" + label + "-solved");
			await tap("Next");
		}
		await practice("Basics", 12);
		await tap("Exit");
		await tap("Help");
		const gallery = await button("Replay(Basics)");
		for (const id of ["Start(Basics)", "Replay(Basics)", "Start(Puzzle)", "Start(Duel)", "Start(Tactics)"]) {
			const b = match(gallery, id);
			assert(b && b.h >= 44 && b.x - b.w / 2 >= 0 && b.x + b.w / 2 <= viewport.width &&
				b.y - b.h / 2 >= 56 && b.y + b.h / 2 <= viewport.height, "gallery control " + id);
		}
		await capture("16-gallery");
		await tap("Start(Basics)");
		await practice("Basics", 12);
		await capture("16-chain");
		await wrong("Site(5)");
		await select("Site(0)");
		await wrong("Site(1)");
		await tap("Site(2)");
		await wait(s => s.tutorial?.actions === 1 && !s.tutorial.solved, "first hop");
		await capture("16-catch-up");
		await wrong("Site(2)");
		await select("Site(5)");
		await tap("Site(6)");
		await wait(s => s.tutorial?.actions === 2 && !s.tutorial.solved, "support restored");
		await capture("16-restored");
		await select("Site(2)");
		assert.equal((await solve("Site(4)")).tutorial.actions, 3);
		await capture("16-finish");
		await tap("Next");
		await practice("Basics", 13);
		await capture("15-swap");
		await select("Site(1)");
		await solve("Site(2)");
		await capture("16-swapped");
		await tap("Next");
		await practice("Basics", 14);
		await capture("04-one-ring");
		await select("Hand(0)");
		await wrong("Site(1)");
		await select("Hand(1)");
		await solve("Site(1)");
		await tap("Next");
		await practice("Basics", 15);
		await capture("05-match");
		await select("Hand(0)");
		await capture("05-mismatch");
		await wrong("Site(1)");
		await select("Hand(1)");
		await capture("06-selected");
		if (name === "desktop") {
			await tap("Inspect");
			await button("Close");
			await capture("06-inspection");
			await tap("Close");
			await wait(s => s.tutorial?.selected === "Hand(1)" && match(s, "Site(1)"), "inspect preserves selection");
		}
		await solve("Site(1)");
		await capture("07-joined");
		await tap("Next");
		for (const [step, label, pick] of [
			[16, "miss", 0], [17, "capture", 2], [18, "resist", 2], [19, "trade", 2],
			[20, "cancel", 2], [21, "bead", 1], [22, "braid", 1]
		]) {
			await practice("Basics", step);
			await select(pick === 0 ? "Hand(1)" : "Hand(0)");
			await wrong("Site(3)");
			await capture(step + "-" + label + "-wrong");
			await select("Hand(" + pick + ")");
			if (["miss", "capture", "resist", "trade"].includes(label)) {
				await phase("Site(3)");
				await capture(step + "-" + label + "-pressure");
				await solve("Next");
			} else {
				await solve("Site(3)");
			}
			await capture(step + "-" + label);
			await tap("Next");
		}
		await button("Later");
		await capture("17-chooser");
	}
	async function puzzle() {
		await practice("Puzzle", 1);
		await capture("18-crown");
		await wrong("Site(2)");
		await select("Hand(0)");
		assert.equal((await solve("Site(0)")).tutorial.actions, 1);
		await capture("19-root");
		await tap("Next");
		await practice("Puzzle", 2);
		await select("Site(0)");
		assert.equal((await solve("Site(2)")).tutorial.actions, 2);
		await capture("20-leaves");
		await tap("Retry");
		await practice("Puzzle", 2);
		await select("Site(0)");
		await solve("Site(2)");
		await tap("Next");
		await menu("First Steps");
	}
	async function duel() {
		await practice("Duel", 1);
		await capture("21-home");
		await select("Hand(0)");
		await solve("Site(18)");
		await capture("22-opening");
		await tap("Next");
		await practice("Duel", 2);
		await capture("23-rival-seed");
		await select("Site(0)");
		await capture("23-selected");
		await wrong("Site(9)");
		await select("Site(0)");
		await phase("Site(1)");
		await capture("24-broken-seed");
		await solve("Next");
		await capture("25-ivory-seed");
		await tap("Next");
		await practice("Duel", 3);
		await capture("26-pending-hold");
		await solve("Reply");
		await capture("27-hold");
		await tap("Next");
		await menu("View deck");
	}
	async function tactics() {
        await tap("Choose");
        await tap("Start(Tactics)");
        const labels = ["draft", "recover", "braid", "bead", "emblem"];
        for (const [i, pick] of [1, 0, 1, 0, 1].entries()) {
            await practice("Tactics", i + 1);
            await capture(labels[i]);
            if (i < 2) {
                await wrong("Site(" + (1 - pick) + ")");
                await solve("Site(" + pick + ")");
            } else {
                await select("Hand(" + (1 - pick) + ")");
                await capture(labels[i] + "-mismatch");
                await wrong("Site(0)");
                await select("Hand(" + pick + ")");
                await capture(labels[i] + "-selected");
                await solve("Site(0)");
            }
            await tap("Next");
        }
        await button("Start(Tactics)");
        assert.equal((await progress()).tactics, "completed");
    }
    async function both() {
		await button("Start(Basics)");
		// Keep account and other saved values in the browser, never in the log.
		const unchanged = await page.evaluateHandle(k => {
			const data = () => JSON.stringify(Object.keys(localStorage).sort()
				.filter(id => id !== k).map(id => [id, localStorage.getItem(id)]));
			const before = data();
			return () => data() === before;
		}, key);
		assert.equal((await button("Start(Basics)")).rim_style, name === "narrow" ? "split" : "nested");
		await capture("00-welcome");
		await basics();
		if (name === "phone") {
			await tap("Start(Duel)");
			await duel();
			await tap("Puzzles");
			await puzzle();
			await tap("Head-to-Head");
			await menu("View deck");
		} else {
			await tap("Start(Puzzle)");
			await puzzle();
			await tap("Head-to-Head");
			await duel();
			await tap("Puzzles");
			await menu("First Steps");
		}
		const p = await progress();
		for (const field of ["basics", "puzzle", "duel"]) assert.equal(p[field], "completed");
		assert(await unchanged.evaluate(check => check()), "practice changed unrelated saved data");
		await tap("Help");
		await button("Start(Basics)");
		await capture("28-replay");
		await tap("Start(Basics)");
		await practice("Basics", 1);
		await tap("Skip");
		await button("Later");
		assert.equal((await progress()).basics, "completed");
	}
	async function skip() {
		await tap("Skip");
		// The featured shortcut on Home is also a first Puzzles visit.
		await tap("Start First Steps");
		await practice("Puzzle", 1);
		await select("Hand(0)");
		await solve("Site(0)");
		await tap("Next");
		await practice("Puzzle", 2);
		await tap("Skip");
		await menu("First Steps");
		assert.equal((await progress()).duel, "never");
		await tap("Head-to-Head");
		await practice("Duel", 1);
		await tap("Skip");
		await menu("View deck");
		await reload(page);
		await menu("View deck");
		await tap("Puzzles");
		await menu("First Steps");
		await tap("Help");
		await tap("Start(Basics)");
		await practice("Basics", 1);
		await keyboard("Site(0)");
		await wait(s => s.tutorial?.selected === "Site(0)", "keyboard selection");
		await keyboard("Site(1)");
		await wait(s => s.tutorial?.solved, "keyboard answer");
		await tap("Next");
		await practice("Basics", 2);
		await select("Site(0)");
		await solve("Site(2)");
		await tap("Next");
		await practice("Basics", 3);
		await select("Site(1)");
		// Simulate closing the app mid-step without using Exit lesson.
		await reload(page);
		await tap("Help");
		await tap("Start(Basics)");
		const resumed = await practice("Basics", 3);
		assert(!resumed.tutorial.selected);
		await tap("Skip");
		await tap("Later");
		await button("Help");
		await tap("Help");
		await capture("resume-or-replay");
		await tap("Replay(Basics)");
		await practice("Basics", 1);
		await tap("Back");
		await tap("Start(Basics)");
		await practice("Basics", 3);
		await tap("Exit");
		await button("Help");
		const p = await progress();
		assert.deepEqual(p.basics, { in_progress: 2 });
		assert.deepEqual(p.puzzle, { in_progress: 1 });
		assert.equal(p.duel, "skipped");
	}
	async function routes() {
		await practice("Duel", 1);
		await tap("Skip");
		await menu("View deck");
		assert.equal(new URL(page.url()).hash, url.slice(1));
		await page.goto(new URL("#/puzzles", page.url()).href);
		await practice("Puzzle", 1);
		await tap("Skip");
		await menu("First Steps");
		await page.goto(new URL("#/settings", page.url()).href);
		await menu("Account settings");
		await page.goto(new URL("#/", page.url()).href);
		await tap("Choose");
		await tap("Later");
		await button("Help");
	}
	async function blocked() {
		await tap("Skip");
		await tap("Head-to-Head");
		await practice("Duel", 1);
		await tap("Skip");
		await menu("View deck");
		await tap("Puzzles");
		await practice("Puzzle", 1);
		await tap("Skip");
		await menu("First Steps");
		await tap("Head-to-Head");
		await menu("View deck");
	}
	async function handoff() {
		await firstChapter();
		await tap("FirstSteps");
		const opened = await wait(s => s.match?.board === "The First Petal" && !s.match.intro, "first scored puzzle");
		assert(!opened.tutorial && !opened.match.moves && !opened.control_tip);
		await capture("04-real-puzzle");
		await page.evaluate(() => history.replaceState(null, "", location.pathname + "?smoke=1"));
		await reload(page);
		await tap("Help");
		await tap("Start(Basics)");
		await practice("Basics", 4);
		await capture("05-resumed");
	}
	async function migration() {
		await tap("Help");
		await tap("Start(Basics)");
		const replay = legacy.basics === "completed";
		await practice("Basics", replay ? 17 : 2);
		await capture(replay ? "replay" : "resumed");
		if (replay) {
			await select("Hand(2)");
			await phase("Site(3)");
			await solve("Next");
		} else {
			await select("Site(0)");
			await solve("Site(2)");
		}
		await tap("Exit");
		await button("Help");
		const data = await progress();
		assert.equal(data.basics_version, 3);
		assert.equal(data.puzzle, "skipped");
		assert.equal(data.duel, "completed");
		if (replay) {
			assert.equal(data.basics, "completed");
			assert.equal(data.replays.Basics, 17);
		} else {
			assert.deepEqual(data.basics, { in_progress: 2 });
		}
	}
	async function play() {
		const start = await wait(s => s.match?.solo && !s.match.intro, "direct puzzle play");
		assert(!start.tutorial && start.match.board === "Crown Ascent" && start.match.moves === 0);
		assert.equal(start.match.deal, 1);
		for (const deal of [2, 3]) {
			await tap("•••");
			await tap("Next deal");
			const opened = await wait(s => s.match?.deal === deal && !s.match.intro && !s.match.moves, "deal " + deal);
			// Let the new hand render before measuring selection-only redraws.
			await wait(s => s.frame > opened.frame + 3 && s.match?.hand.length === 8, "deal ready");
		}
		// Deal three needs both helpers at the fork before the triple climbs.
		for (const [index, ...stops] of [
			[3,10], [3,11,47,33], [0,12], [1,0], ["board",10,47], [2,10],
			["board",47,49], ["board",33,36,37,38], ["board",12,48], [1,11],
			["board",10,47,37,61], ["board",38,39], ["board",49,38,59],
			["board",39,57,67,58], ["board",48,63], ["board",11,34,32,43,54,55],
			[0,6,46,28,56], ["board",0,44,51], [0,6,45,52,53],
		]) await puzzleRoute(page, index, stops);
		const finish = await wait(s => s.match?.over && s.match.crown_filled === 8, "third deal solved");
		assert.equal(finish.match.moves, 39);
		await capture("third-deal");
	}
	try {
		await load(page, url, name);
        // Hosted profiles first register a disposable account in the host page.
        writes.length = 0;
		await ({ both, skip, routes, blocked, play, tactics, handoff, migration })[test]();
		assert.deepEqual(writes, [], "unexpected practice network activity");
		log("tutorial " + name + " passed");
	} catch (error) {
		await capture("failed").catch(() => {});
		throw error;
	} finally {
		await ctx.close();
	}
}

// The downloadable HTML index links to every original frame. Its print view
// pairs a few representative sizes for a short PNG contact sheet.
async function evidence(browser) {
	const out = path.resolve(process.env.SMOKE_OUT || "smoke-out");
	const files = fs.readdirSync(out).filter(f =>
		/^(tutorial|controls|keyboard|playlist|learn|developed)-[a-zA-Z0-9-]+\.png$/.test(f)).sort();
	if (!files.length) return;
	const ids = ["01-first-move", "03-first-steps", "17-capture-pressure", "20-leaves", "23-rival-seed", "27-hold"];
	const cards = summaryOnly => files.map(file => {
		const [, size, id, ...words] = file.slice(0, -4).split("-");
		const title = file.slice(0, -4).replaceAll("-", " ");
		if (summaryOnly && (!["phone", "desktop"].includes(size) || !ids.includes([id, ...words].join("-")))) return "";
		const src = summaryOnly ? "data:image/png;base64," + fs.readFileSync(path.join(out, file), "base64") : file;
		return `<a href="${file}"><img alt="${title}" src="${src}">${title}</a>`;
	}).join("\n");
	const galleryHtml = summaryOnly => `<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Ododo tutorial playthrough</title>
<style>
body {font: 16px system-ui; color: #142e2b; background: #faf8ef; margin: 24px}
main {display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,300px),1fr)); gap:22px}
a {text-align:center; color:#076f62; text-transform:capitalize}
img {display:block; width:100%; height:250px; object-fit:contain; margin-bottom:6px}
@media print { main {grid-template-columns:repeat(3,1fr)} }
</style><h1>Ododo · Learn by playing</h1><p>Chromium WebGL captures. Phone and narrow views use touch emulation. Open any image for the full resolution.</p><main>${cards(summaryOnly)}</main></html>`;
	fs.writeFileSync(path.join(out, "tutorial.html"), galleryHtml(false));
	if (files.every(f => f.startsWith("tutorial-narrow-"))) return;
	const gallery = await browser.newPage({ viewport: { width: 1440, height: 720 } });
	try {
		await gallery.emulateMedia({ media: "print" });
		await gallery.setContent(galleryHtml(true));
		await gallery.screenshot({ path: path.join(out, "tutorial-contact.png"), fullPage: true });
	} finally {
		await gallery.close();
	}
}

export async function tutorial(browser, helpers) {
	const group = process.env.SMOKE_TUTORIAL || "all";
	const cases = [
		["tactics", narrow, "/", "tactics"],
		["desktop", desktop, "/", "both"],
		["phone", phone, "/", "both"],
		["narrow", narrow, "/", "both"],
		["handoff", phone, "/", "handoff"],
		["migration-six", desktop, "/", "migration", { basics: { in_progress: 3 } }],
		["migration-twelve", desktop, "/", "migration", {
			basics_len: 12, basics: "completed", replays: { Basics: 4 },
		}],
		["skip", desktop, "/", "skip"],
		["routes", desktop, "/#/h2h?opponent=bot&bot=minimax&time=2%2B1", "routes"],
		["blocked", desktop, "/", "blocked"],
		["play", desktop, "/#/puzzles?play=crown", "play"],
	].filter(([name]) => group === "all" || group === name || (group === "migration" && name.startsWith("migration-")));
	assert(cases.length, "unknown SMOKE_TUTORIAL profile " + group);
	for (const args of cases) await run(browser, helpers, ...args);
	await evidence(browser);
}
