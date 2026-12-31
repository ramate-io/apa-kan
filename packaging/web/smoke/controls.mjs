// Exercise Bevy's real input pipeline. Only a saved display preference and
// denied storage are simulated. The camera and match change through input.
import assert from "node:assert/strict";

const key = "ododo.controls.v1";
const game = s => {
	const { board, turn, moves, status, selection, log, player, puzzle_progress, hand } = s.match;
	return { board, turn, moves, status, selection, log, player, puzzle_progress, hand };
};
const camera = s => [s.match.zoom, ...s.match.pan];

function checkToolbar(s) {
	const [width] = s.viewport;
	for (const label of ["Puzzles", "Undo", width < 765 ? "Fit" : "Recenter", "Help", "•••"]) {
		const b = s.buttons.find(b => b.label === label);
		assert(b && b.w >= 44 && b.x - b.w / 2 >= 7 && b.x + b.w / 2 <= width - 7,
			label + " outside puzzle header at " + width);
	}
}

export async function controls(browser, helpers) {
	const { watch, load, reload, waitSnap, snap, shot, tapPhoneButton, clickButton, log } = helpers;
	for (const touch of [true, false]) {
		const name = touch ? "phone" : "desktop";
		const viewport = touch ? {width: 390, height: 844} : {width: 1280, height: 800};
		const page = await browser.newPage({ viewport, hasTouch: touch, isMobile: touch, reducedMotion: "reduce" });
		watch(page, "controls-" + name);
		const wait = (pred, description) => waitSnap(page, pred, name + " " + description);
		const settle = async () => {
			const before = await snap(page);
			return wait(s => s.frame > before.frame + 8, "settled input");
		};
		const tip = topic => wait(s => s.control_tip === topic, "control tip " + topic);
		const capture = label => shot(page, "controls-" + name + "-" + label);
		const press = label => (touch ? tapPhoneButton : clickButton)(page, label);
		const saved = () => page.evaluate(k => JSON.parse(localStorage.getItem(k)), key);
		const button = (s, label) => s.buttons.find(b => b.label === label);
		const openOptions = async () => {
			const closed = await wait(s => button(s, "Tip options") && !button(s, "Next tip"), "collapsed tip");
			const preference = (await saved())?.hidden ? "Show automatic tips" : "Hide automatic tips";
			assert(!button(closed, preference) && !button(closed, "Reset tips"));
			await press("Tip options");
			const open = await wait(s => button(s, "Reset tips"), "tip dropdown");
			assert.equal(open.control_tip, closed.control_tip);
			assert.deepEqual(game(open), game(closed));
			for (const label of ["Next tip", preference, "Reset tips"]) {
				const b = button(open, label);
				assert(b, "missing menu item " + label);
				assert(b.h >= 44 && b.x - b.w / 2 >= 0 && b.x + b.w / 2 <= open.viewport[0]);
				assert(b.y - b.h / 2 >= 0 && b.y + b.h / 2 <= open.viewport[1]);
			}
		};
		const choose = async label => {
			await openOptions();
			await press(label);
		};
		const cdp = await page.context().newCDPSession(page);
		const finger = (type, points) => cdp.send("Input.dispatchTouchEvent", {
			type, touchPoints: points.map(([x,y], id) => ({ x,y,id })),
		});
		try {
			// Use the ordinary menu so the device is identified by real input.
			await load(page, "/", name);
			await press("Skip tutorial");
			await press("Puzzles");
			await press("Skip");
			await page.goto(new URL("#/puzzles?play=crown", page.url()).href);
			const initial = await tip("Zoom");
			assert(!initial.match.intro && !initial.match.moves);
			assert.equal(initial.control_touch, touch);
			checkToolbar(initial);
			await capture("zoom-tip");
			// Start the actual gesture with the tip still on screen. It must
			// zoom, teach that control and close without touching the hand.
			const [x, y] = initial.match.hand[0];
			await page.mouse.move(viewport.width / 2, viewport.height / 2);
			if (touch) {
				await finger("touchStart", [[155,410],[235,410]]);
				await settle();
				for (const d of [10,30,55,80]) {
					await finger("touchMove", [[155-d,410],[235+d,410]]);
					await page.waitForTimeout(150);
				}
				await wait(s => s.match.zoom > initial.match.zoom * 1.03, "two fingers spreading");
				// Lift just one finger and move the survivor before releasing.
				await finger("touchMove", [[75,410]]);
				await finger("touchMove", [[100,420]]);
				await finger("touchEnd", []);
			} else {
				await page.mouse.wheel(0, -500);
			}
			const zoomed = await wait(s => s.match.zoom > initial.match.zoom * 1.03, "zoom in");
			assert.deepEqual(game(zoomed), game(initial));
			await tip(null);
			assert((await saved()).seen.includes("zoom"));
			await capture("zoomed");
			if (touch) {
				await finger("touchStart", [[180,400]]);
				await settle();
				await finger("touchMove", [[212,416]]);
				await settle();
				await finger("touchMove", [[246,450]]);
				await settle();
				await finger("touchEnd", []);
			} else {
				await page.mouse.down({button:"right"});
				await settle();
				await page.mouse.move(735,465,{steps:8});
				await settle();
				await page.mouse.up({button:"right"});
			}
			const panned = await wait(s => s.match.pan.some((n,i) => Math.abs(n - zoomed.match.pan[i]) > 2), "pan after zoom");
			assert.deepEqual(game(panned), game(initial));
			assert(!panned.control_tip);
			await capture("panned");
			// Explicit Help stays live too. Follow its pointer to the real
			// toolbar control while the board is off-center.
			await press("Help");
			await tip("Zoom");
			await choose("Next tip");
			await tip("Pan");
			await choose("Next tip");
			await tip("Fit");
			await capture("fit-tip");
			await openOptions();
			await capture("options");
			// An outside press still reaches the toolbar in the same gesture.
			await press(touch ? "Fit" : "Recenter");
			await tip(null);
			const fit = await wait(s => camera(s).every((n,i) => Math.abs(n - camera(initial)[i]) < 0.03), "restored view");
			assert.deepEqual(game(fit), game(initial));
			await capture("restored");
			if (touch) {
				// Queue cancellation with the press. A software renderer can take
				// longer than the inspection threshold to acknowledge touchStart.
				await Promise.all([finger("touchStart", [[x,y]]), finger("touchCancel", [])]);
				const cancelled = await settle();
				assert(!cancelled.details);
				assert.deepEqual(game(cancelled), game(initial));
				await page.touchscreen.tap(x,y);
			} else {
				await page.mouse.click(x,y);
			}
			const selected = await wait(s => s.match.selection === "Bench(0)", "select before Help");
			await press("Help");
			await tip("Zoom");
			await choose("Next tip");
			await tip("Pan");
			await capture("pan-tip");
			await openOptions();
			await capture("pan-options");
			await press("Tip options");
			await wait(s => s.control_tip === "Pan" && !button(s, "Next tip"), "collapse without dismissal");
			if (touch) {
				await page.setViewportSize({width:844,height:390});
				await wait(s => s.viewport[0] === 844 && s.control_tip === "Pan", "rotate tip");
				const rotated = await settle();
				checkToolbar(rotated);
				const panTip = rotated.buttons.find(b => b.label === "Drag to pan ×");
				assert(panTip && panTip.x - panTip.w / 2 > 844 / 2 + 100, "tip over landscape board");
				await capture("landscape");
				await page.setViewportSize(viewport);
				await wait(s => s.viewport[0] === 390 && s.control_tip === "Pan", "restore portrait");
			}
			await choose("Next tip");
			await tip("Fit");
			await choose("Next tip");
			await tip("Inspect");
			await capture("inspect-tip");
			await choose("Hide automatic tips");
			await tip(null);
			assert.deepEqual(game(await settle()), game(selected));
			assert((await saved()).hidden);
			await reload(page);
			await wait(s => s.match?.board === "Crown Ascent" && !s.match.intro, "direct link after reload");
			await page.waitForTimeout(750);
			assert(!(await settle()).control_tip);
			await page.keyboard.press("Slash");
			await tip("Zoom");
			await choose("Reset tips");
			await tip(null);
			assert(!(await saved())?.hidden);
			log("control tips " + name + " passed");
		} catch (error) {
			await capture("failed").catch(() => {});
			throw error;
		} finally {
			await page.close();
		}
	}
}

export async function keyboardPuzzle(browser, {watch, load, waitSnap, snap, shot}) {
	const page = await browser.newPage({ viewport: {width:320,height:640} });
	watch(page, "keyboard");
	await page.addInitScript(k => {
		for (const method of ["getItem", "setItem"]) {
			const original = Storage.prototype[method];
			Storage.prototype[method] = function(item, ...args) {
				if (item === k) throw new DOMException("Blocked", "SecurityError");
				return original.call(this, item, ...args);
			};
		}
	}, key);
	try {
		await load(page, "/#/puzzles?play=sprout", "keyboard");
		const opened = await waitSnap(page, s => s.match?.board === "Sprout" && !s.match.intro, "keyboard opening");
		await page.keyboard.press("Slash");
		await waitSnap(page, s => s.control_tip === "Zoom", "keyboard Help");
		await page.keyboard.press("ArrowLeft");
		await waitSnap(page, s => s.control_tip === "Undo", "keyboard Undo help");
		await shot(page, "controls-narrow-undo");
		const has = (s, label) => s.buttons.some(b => b.label === label);
		const collapsed = await snap(page);
		await page.keyboard.press("Tab");
		await waitSnap(page, s => s.frame > collapsed.frame + 4 && has(s, "Tip options") && !has(s, "Next tip"), "collapsed options");
		await page.keyboard.press("Enter");
		await waitSnap(page, s => has(s, "Hide automatic tips"), "open with Enter");
		await shot(page, "controls-narrow-options");
		const menu = await snap(page);
		await page.keyboard.press("ArrowDown");
		await waitSnap(page, s => s.frame > menu.frame + 4, "focus Hide");
		await page.keyboard.press("Enter");
		await waitSnap(page, s => s.control_tip === null, "hide tips without storage");
		await page.keyboard.press("Slash");
		await waitSnap(page, s => s.control_tip === "Zoom" && !has(s, "Show automatic tips"), "collapsed after reopening");
		await page.keyboard.press("ArrowDown");
		await waitSnap(page, s => has(s, "Show automatic tips"), "session preference");
		await page.keyboard.press("Escape");
		await waitSnap(page, s => s.control_tip === "Zoom" && !has(s, "Next tip"), "Escape folds dropdown");
		await page.keyboard.press("Escape");
		await waitSnap(page, s => s.control_tip === null, "keyboard dismiss");
		async function key(code) {
			const before = await snap(page);
			await page.keyboard.press(code);
			const after = await waitSnap(page, s => s.frame > before.frame + 4, "keyboard " + code);
			assert(!after.control_tip);
			assert.deepEqual(camera(after), camera(opened));
			return after;
		}
		for (const [i, expected] of ["Bench(0)", "None", "Piece(0)", "None"].entries()) {
			await key("Tab");
			if (i % 2) await key("Tab");
			if (i === 1) await shot(page, "keyboard-narrow-focus");
			const after = await key("Enter");
			assert.equal(after.match.selection, expected);
			assert.equal(after.match.moves, Math.floor((i+1)/2));
		}
		assert((await snap(page)).match.status.startsWith("Won"));
		await waitSnap(page, s => has(s, "Stepping Stones") && has(s, "View board"), "keyboard win dialog");
		await shot(page, "keyboard-narrow-solved");
		await page.keyboard.press("Escape");
		await waitSnap(page, s => s.match?.over && has(s, "Continue"), "review solution");
		await page.keyboard.press("KeyN");
		await waitSnap(page, s => s.match?.board === "Stepping Stones" && !s.match.moves, "keyboard next puzzle");
	} catch (error) {
		await shot(page, "keyboard-failed").catch(() => {});
		throw error;
	} finally {
		await page.close();
	}
}
