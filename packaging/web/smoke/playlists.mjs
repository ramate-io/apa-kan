// Real pointer and touch input on the compiled canvas. Each route starts with a
// compacted hand index or "board", followed by zero-based sites.
import assert from "node:assert/strict";

const first = [
	["petal", "The First Petal", 2, [[0,0,2]]],
	["roads", "Two Roads", 4, [[0,0,3], [0,0,4]]],
	["helping", "A Helping Hand", 4, [[0,0,1], [0,0,2]]],
	["company", "Strange Company", 6, [[0,0], [1,1], ["board",0,3], [0,2], ["board",1,4], ["board",2,5]]],
	["narrows", "Thorn Narrows", 6, [[0,0,2,4], [0,0,1,3]]],
	["morning", "Morning Dew", 5, [[0,0], ["board",0,2], [0,0,1], ["board",1,3]]],
	["moon-pass", "Moon Pass", 5, [[0,0], ["board",0,1], ["board",1,2], [0,0,3]]],
	["trading", "Trading Places", 7, [[0,0], [1,1,2], ["board",2,0,3], [0,1,4]]],
	["threads", "Loose Threads", 4, [[0,1], [0,0], ["board",1,2], [0,1]]],
	["sisters", "Three Sisters", 6, [[0,0], [0,1], [0,2], ["board",1,4], ["board",0,3], ["board",2,5]]],
	["bond", "The Stronger Bond", 7, [[1,0,3], [0,0,1,2], [0,0,6]]],
	["night-garden", "The Night Garden", 6, [[0,2], [2,4], ["board",2,3], [0,2], [0,1], ["board",4,0]]],
];
const warmups = [
	["sprout", "Sprout", 2, [[0,0,1]]],
	["stones", "Stepping Stones", 2, [[0,0,2]]],
	["fork", "The Fork", 3, [[0,0,1,3]]],
	["colors", "Two Colors", 4, [[0,0,1], [0,0,2]]],
	["bloom", "First Bloom", 4, [[0,0,3], [0,0,4]]],
];
const rules = [
	["crossing", "Blue Crossing", 2, [[0,0,2]]],
	["beside", "Side by Side", 4, [[0,0,1], [0,0,2]]],
	["exchange", "Change Places", 5, [[0,0], [0,1,2,0,3]]],
	["thorn", "Thorn Path", 3, [[0,0,2,3]]],
	["dew", "Dewdrop", 4, [[0,0,2], [0,0,1]]],
	["weave", "Woven Bridge", 5, [[0,0,1], [0,0,2], [0,0]]],
];
const has = (s, label) => s.buttons.some(b => b.label === label);
const best = (s, name, moves) => s.buttons.filter(b =>
	b.label.startsWith(name) && b.label.includes(moves + " moves")).length === 1;

export async function playlists(browser, helpers) {
	await run(browser, helpers, false);
	await run(browser, helpers, false, true);
	await run(browser, helpers, true);
	await run(browser, helpers, false, false, true);
	await run(browser, helpers, false, true, true);
}

async function run(browser, {watch, load, reload, waitSnap, shot, log, snap, tapPhoneButton, clickButton, puzzleRoute}, blocked, original = false, desktop = false) {
	const viewport = desktop ? {width:1280, height:900} : blocked ? {width:320, height:640} : {width:390, height:844};
	const page = await browser.newPage({viewport, hasTouch:!desktop, isMobile:!desktop});
	const profile = desktop ? (original ? "desktop-warmups" : "desktop") : blocked ? "narrow" : original ? "warmups" : "phone";
	const course = original ? warmups : first;
	const courseName = original ? "Warm-ups" : "First Steps";
	watch(page, "playlist-" + profile);
	const wait = (test, msg) => waitSnap(page, test, "playlist " + msg);
	const tap = label => (desktop ? clickButton : tapPhoneButton)(page, label);
	const press = (x, y) => desktop ? page.mouse.click(x, y) : page.touchscreen.tap(x, y);
	const inspect = desktop ? "Double-click to inspect ×" : "Hold to inspect ×";
	// The third card can sit behind the fixed footer, especially after
	// completing a track inserts a shuffle action in the preceding card.
	async function tapCourse(action) {
		const label = action + " " + courseName;
		const find = s => s.buttons.find(b => b.label === label);
		const card = find(await wait(find, label));
		const {width, height} = viewport;
		if (card.y + card.h / 2 > height - 64) {
			await page.mouse.move(width / 2, height / 2);
			await page.mouse.wheel(0, card.y - height / 2);
			await wait(s => find(s)?.y < height - 90, label + " above footer");
		}
		await tap(label);
	}
	const capture = label => shot(page, "playlist-" + profile + "-" + label);
	const route = (index, ...stops) => puzzleRoute(page, index, stops, !desktop);

	// Account IDs depend on the host. Seed a historical score when Bevy
	// first reads its own profile. Leave account storage untouched.
	await page.addInitScript(deny => {
		for (const method of ["getItem", "setItem"]) {
			const original = Storage.prototype[method];
			Storage.prototype[method] = function(key, ...args) {
				if (deny && /^ododo\.(puzzles|playlist)\.v1\./.test(key)) {
					throw new DOMException("Storage blocked", "SecurityError");
				}
				if (!deny && method === "getItem" && key.startsWith("ododo.puzzles.v1.") &&
					!sessionStorage.getItem("seeded")) {
					this.setItem(key, '{"crown":36}');
					sessionStorage.setItem("seeded", "1");
				}
				return original.call(this, key, ...args);
			};
		}
	}, blocked);

	async function opening(key, name) {
		const start = await wait(s => s.match?.board === name && !s.match.intro && !s.match.moves, name);
		if (key === "helping") {
			await wait(s => s.control_tip === "Inspect", "first double");
			await tap(inspect);
			await wait(s => !s.control_tip, "dismiss double tip");
		}
		if (key === "crossing") {
			await wait(s => s.control_tip === "Inspect" && has(s, inspect), "first guardian");
			await capture("inspect-tip");
			const before = await snap(page);
			const bubble = before.buttons.find(b => b.label === inspect);
			const [x, y] = before.match.nodes[1];
			assert(Math.abs(bubble.y - y) < 4 && bubble.x + bubble.w / 2 < x);
			// Play through the tip. It must stay on the guardian and leave the
			// instruction above the selected hand tile unobstructed.
			await press(...before.match.hand[0]);
			const picked = await wait(s => s.match.selection === "Bench(0)", "select with tip visible");
			await wait(s => s.frame > picked.frame + 4, "settled guardian pointer");
			const active = await snap(page);
			assert.deepEqual(active.buttons.find(b => b.label === bubble.label), bubble);
			await capture("inspect-selected");
			await press(...active.match.nodes[0]);
			await wait(s => s.match.moves === 1 && s.control_tip === "Inspect", "place with tip visible");
			await tap(inspect);
			await wait(s => !s.control_tip && s.match.moves === 1, "close without changing play");
			await tap("Undo");
			const closed = await wait(s => !s.control_tip && !s.match.moves, "undo placement");
			assert(!closed.details && !closed.match.moves && closed.match.selection === "None");
		}
		const ready = await wait(s => s.frame > start.frame + 8 && has(s, "Playlist"), name + " ready");
		assert(!ready.control_tip && !has(ready, "Shuffle") && !has(ready, "Next") && !ready.match.moves);
		await capture(key + "-opening");
	}

	async function won(moves, next) {
		const s = await wait(s => s.match?.over && has(s, next) && has(s, "View board"), "result");
		assert.match(s.match.status, /^Won .*winner: One, reason: (Crown|Pattern)/);
		assert.equal(s.match.moves, moves);
	}

	async function solve([key, name, par, routes], next) {
		await opening(key, name);
		const checkNote = async (label, prefix) => {
			const state = await wait(s => s.match.notice?.startsWith(prefix), label);
			await capture(key + "-" + label);
			return state.match;
		};
		const undoTo = async count => {
			await tap("Undo");
			await wait(s => s.match.moves === count, "undo to move " + count);
		};
		if (key === "roads") {
			await route(0,0);
			await press(...(await snap(page)).match.nodes[0]);
			const pick = await wait(s => s.match.selection === "Piece(0)", "select blue");
			await press(...pick.match.nodes[4]);
			const miss = await wait(s => s.match.warning.includes("shares no color"), "wrong guardian");
			assert.equal(miss.match.moves, 1);
			await capture("roads-blocked");
			await press(...miss.match.nodes[3]);
			await checkNote("crossed", "Shared color");
			await route(...routes[1]);
		} else if (key === "company") {
			// A guardian alone cannot support a move.
			await route(2,1);
			await press(...(await snap(page)).match.nodes[1]);
			const pick = await wait(s => s.match.selection === "Piece(1)", "select plain double");
			await press(...pick.match.nodes[4]);
			const blocked = await wait(s => s.match.warning.includes("friendly neighbor"), "guardian isn't a helper");
			assert.equal(blocked.match.moves, 1);
			await capture("company-guardian");
			await undoTo(0);
			await route(...routes[0]);
			await route(0,1);
			const stuck = await checkNote("conflict", "Support 0/1");
			assert.equal(stuck.hand.length, 1);
			assert.deepEqual(stuck.puzzle_progress, [0,3]);
			await press(...stuck.nodes[0]);
			await wait(s => s.match.selection === "Piece(0)", "select unsupported double");
			await press(...stuck.nodes[3]);
			const denied = await wait(s => s.match.warning.includes("no support"), "unsupported move");
			assert.equal(denied.match.moves, 2);
			await capture("company-no-support");
			await undoTo(1);
			await route(...routes[1]);
			const safe = await checkNote("helper", "Support 1/1");
			assert.equal(safe.hand.length, 1);
			for (const r of routes.slice(2)) await route(...r);
		} else if (key === "narrows") {
			await route(0,0,1);
			await checkNote("wrong-bank", "Zigzag hit");
			await undoTo(1);
			await route("board",0,2);
			await checkNote("safe", "The zags miss");
			await route(0,0);
			await checkNote("crowded", "Extra neighbor");
			await undoTo(2);
			await route("board",2,4);
			await route(...routes[1]);
		} else if (key === "morning") {
			await route(...routes[0]);
			await route("board",0,1);
			const lost = await checkNote("bead", "Unmatched bead");
			assert.equal(lost.hand.length, 2);
			await undoTo(1);
			await route(...routes[1]);
			await checkNote("match", "Blue satisfies");
			await route(...routes[2]);
			await checkNote("plain", "One unmatched bead");
			await route(...routes[3]);
		} else if (key === "trading") {
			await route(...routes[0]);
			await route(0,1,2);
			await checkNote("bead", "A bead can receive");
			await undoTo(2);
			await undoTo(1);
			await route(...routes[1]);
			await checkNote("plain", "The plain single can swap");
			for (const r of routes.slice(2)) await route(...r);
		} else if (key === "threads") {
			// The left lantern is also a start, the right one needs a move.
			const board = (await snap(page)).match;
			await press(...board.hand[0]);
			await wait(s => s.match.selection === "Bench(0)", "select double");
			await press(...board.nodes[2]);
			const goal = await wait(s => s.match.warning.includes("into this lantern"), "lantern role");
			assert.equal(goal.match.moves, 0);
			assert.equal(goal.match.selection, "Bench(0)");
			await capture("threads-lantern");
			await press(...goal.match.nodes[1]);
			await wait(s => s.match.moves === 1, "place at the middle lantern");
			await route(1,0);
			const full = await checkNote("full", "Both colors match");
			assert.deepEqual(full.puzzle_progress, [2,3]);
			// Swap which triple is left in hand. The partial braid adds to
			// the guardian's pressure and returns to hand on placement.
			for (const r of routes.slice(2)) await route(...r);
			const lost = await checkNote("returned", "Partial braid");
			assert.equal(lost.moves, 4);
			assert.equal(lost.hand.length, 1);
			assert.deepEqual(lost.puzzle_progress, [2,3]);
			assert(!lost.over);
			await undoTo(3);
			await undoTo(2);
			await undoTo(1);
			await route(...routes[1]);
			const partial = await checkNote("partial", "One shared color");
			assert.deepEqual(partial.puzzle_progress, [2,3]);
			for (const r of routes.slice(2)) await route(...r);
		} else if (key === "weave") {
			await route(...routes[0]);
			// A triple with only one helper cannot clear the start.
			await route(1,0);
			await wait(s => s.match.over && s.match.moves === 3, "triple stranded");
			await capture("weave-stranded");
			await undoTo(2);
			await route(0,0);
			const gap = await checkNote("weave-gap", "No link yet");
			assert.deepEqual(gap.puzzle_progress, [0,2]);
			await route("board",0,2);
			await route(...routes[2]);
			assert.deepEqual((await snap(page)).match.puzzle_progress, [2,2]);
		} else if (key === "bond") {
			await route(2,0,3);
			await route(0,0,1);
			await checkNote("wrong-helper", "Exposed braid");
			for (const n of [3,2,1,0]) await undoTo(n);
			await route(...routes[0]);
			await route(0,0,1);
			await checkNote("survives", "Two rings plus");
			await route("board",1,2);
			await route(...routes[2]);
		} else if (key === "night-garden") {
			// Compare both braids at the same guarded lantern. Only the triple
			// also attracts the orange sentry. Undo and win with the double.
			for (const r of routes.slice(0, -1)) await route(...r);
			const ready = (await snap(page)).match;
			assert.deepEqual(ready.puzzle_progress, [3,4]);
			await capture("night-garden-choice");
			await route("board",1,0);
			const lost = await checkNote("triple", "Six zag hits");
			assert.equal(lost.hand.length, 1);
			assert.deepEqual(lost.puzzle_progress, [2,4]);
			await undoTo(5);
			await route(...routes.at(-1));
			const finish = (await snap(page)).match;
			assert.deepEqual(finish.puzzle_progress, [4,4]);
			assert.match(finish.status, /winner: One, reason: Crown/);
		} else if (key === "moon-pass") {
			// Compare both guardians from the exact same starting position.
			await route(...routes[0]);
			const placed = (await snap(page)).match;
			await route("board",0,5);
			const lost = await wait(s => s.match.notice?.startsWith("Three zags"), "triple zag capture");
			assert.equal(lost.match.hand.length, placed.hand.length + 1);
			await capture("moon-pass-three");
			await tap("Undo");
			const restored = await wait(s => s.match.moves === 1, "undo triple zag");
			assert.deepEqual(restored.match.hand, placed.hand);
			await route(...routes[1]);
			const saved = await wait(s => s.match.notice?.startsWith("Two zags"), "crescent save");
			assert.deepEqual(saved.match.hand, placed.hand);
			await capture("moon-pass-two");
			await route(0,0);
			await checkNote("crowded", "Crescent needs");
			await undoTo(2);
			for (const rest of routes.slice(2)) await route(...rest);
		} else if (key === "stones" || key === "crossing") {
			// A rejected tap must keep the selected tile ready to move.
			await route(0,0);
			await press(...(await snap(page)).match.nodes[0]);
			const selected = await wait(s => s.match.selection === "Piece(0)", name + " select");
			await press(...selected.match.nodes[1]);
			const reason = key === "stones" ? "exactly two steps" : "guardian counts as one step";
			const wrong = await wait(s => s.match.warning.includes(reason), name + " missed landing");
			assert.equal(wrong.match.moves, 1);
			assert.equal(wrong.match.selection, "Piece(0)");
			await capture(key + "-miss");
			await press(...wrong.match.nodes[2]);
		} else if (key === "thorn" || key === "dew") {
			await route(0,0);
			const placed = (await snap(page)).match;
			await route("board",0,1);
			const cause = key === "thorn" ? "Zigzag hit" : "Unmatched bead";
			const lost = await wait(s => s.match.notice?.startsWith(cause), name + " capture");
			assert.match(lost.match.notice, /2 pressure vs 1 defense.*Back in hand/);
			assert.equal(lost.match.hand.length, placed.hand.length + 1);
			await capture(key + "-capture");
			await tap("Undo");
			const undone = await wait(s => s.match.moves === 1, name + " undo");
			assert.deepEqual(undone.match.hand, placed.hand);
			assert.equal(undone.match.turn, placed.turn);
			await route("board", ...routes[0].slice(1));
			for (const rest of routes.slice(1)) await route(...rest);
		} else {
			if (key === "fork") {
				await route(0,0,2);
				await capture("fork-detour");
				await route("board",2,4,3);
				await won(4, next);
				await capture("fork-over-par");
				await tap("View board");
				await tap("Retry");
				await wait(s => !s.match.over && !s.match.moves, "retry The Fork");
			}
			if (key === "beside") {
				await tap("•••");
				await wait(s => desktop ? has(s, "Give up") : has(s, "Retry") && has(s, "Help"), "secondary toolbar");
				await capture("more");
				await tap("Close");
				await tap("Hint");
				const hint = await wait(s => s.match.notice?.startsWith("Hint · "), "optional clue");
				assert(!hint.match.moves && !hint.control_tip);
				await capture("beside-hint");
			}
			for (const r of routes) await route(...r);
		}
		await won(par, next);
		await capture(key + "-solved");
	}

	try {
		await load(page, "/", "playlist-" + profile);
		await tap("Skip tutorial");
		await tap("Puzzles");
		await tap("Skip");
		await wait(s => has(s, "First Steps") && has(s, "Featured"), "new player selection");
		await tap("Playlists");
		await wait(s => has(s, "Start First Steps") && has(s, "Start One New Rule"), "both cards");
		assert(!has(await snap(page), "Shuffle First Steps"));
		await capture("cards");
		await tapCourse("Start");
		await solve(course[0], course[1][1]);
		if (blocked) {
			await tap("View board");
			await tap("Playlist");
			await wait(s => has(s, "Continue First Steps") && best(s, first[0][1], 2), "session score");
			await capture("denied-storage");
			await tap("Continue First Steps");
			await opening(...first[1]);
			return;
		}
		for (const track of (original ? [warmups, rules] : [first])) {
			for (const [i, board] of track.entries()) {
				if (board === course[0]) continue;
				await tap(i ? board[1] : "Start One New Rule");
				await solve(board, track[i + 1]?.[1] ?? "Shuffle");
			}
			await tap("Shuffle");
			const shuffled = await wait(s => s.match && !s.match.over && has(s, "Playlist"), "shuffled playlist");
			assert(track.slice(0, -1).some(([, name]) => name === shuffled.match.board));
			await tap("Playlist");
			const title = track === course ? courseName : "One New Rule";
			await wait(s => has(s, "Replay " + title) && has(s, "Shuffle " + title)
				&& has(s, "All playlists"), title + " completed");
			await capture(track === course ? "first-steps" : "one-new-rule");
			await tap("All playlists");
		}
		await wait(s => has(s, "Replay " + courseName), "playlist replay");
		if (original) await wait(s => has(s, "Replay One New Rule") &&
			has(s, "Continue Beginner"), "shared First Bloom result");
		await tapCourse("Replay");
		await wait(s => s.match?.board === course[0][1] && !s.match.moves, "replay from first board");
		await tap("Playlist");
		await wait(s => has(s, "All playlists"), "playlist after replay");
		await page.evaluate(() => history.replaceState(null, "", "/?smoke=1#/puzzles"));
		await reload(page);
		await tap("Completed");
		const completed = original ? [...warmups, ...rules] : first;
		await wait(s => completed.every(([, name, par]) => best(s, name, par)) &&
			best(s, "Crown Ascent", 36), "all personal bests and old Crown score");
		await capture("completed");
		log(courseName + " passed, including replay and saved scores");
	} catch (error) {
		await capture("failed").catch(() => {});
		throw error;
	} finally {
		await page.close();
	}
}
