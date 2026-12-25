// The host owns navigation and the private session. A receipt always comes
// from an authenticated read, even on the return path from hosted Checkout.
import { base, request } from "./api.js";
import { copies, editor, receiptLines } from "./deck.js";

function node(tag, style, ...children) {
	const el = document.createElement(tag);
	el.className = style;
	el.append(...children.flat().filter(item => item != null && item !== false));
	return el;
}

function button(text, click, style = "") {
	const b = node("button", style, text);
	b.type = "button";
	b.onclick = click;
	return b;
}

const p = text => node("p", "", text);
const note = text => node("p", "shop-note", text);
const price = offer => "$" + String(offer.cents).padStart(3, "0").replace(/(\d{2})$/, ".$1");
function total(offer) {
	const n = offer.draw_count ?? offer.items.reduce((sum, item) => sum + item.quantity, 0);
	return n + (offer.draw_count ? " random" : "") + (n === 1 ? " tile" : " tiles");
}
const title = order => ({
	pending: "Payment pending",
	paid: order.fulfillment === "delivered" ? "Delivered" : "Paid · delivery pending",
	failed: "Payment failed",
	expired: "Checkout expired",
	refunded: "Refund under review",
	disputed: "Dispute under review",
})[order.payment] || "Order under review";
const date = order => new Date(order.created_at * 1000).toLocaleDateString(undefined, {dateStyle:"medium"});
const use = "Use owned copies in your 27-tile deck for new online matches. Each copy fits one slot. Your starter stays intact.";
const staging = "Sandbox purchases stay on staging. Playable copies can only enter staging games. Demo copies are for preview only.";
const demo = "Demo tiles are for preview only. They stay in the sandbox and cannot enter a match.";

function art(id, bundled = false) {
	const img = node("img", "shop-art");
	img.alt = "";
	img.referrerPolicy = "no-referrer";
	const mark = "/assets/ododo.svg";
	img.onerror = () => {
		img.onerror = () => { img.onerror = null; img.src = mark; };
		img.src = "/assets/characters/" + encodeURIComponent(id) + ".png";
	};
	img.src = !id || id === "faceless" ? mark : bundled
		? "/assets/characters/" + encodeURIComponent(id) + ".png"
		: base + "/v1/shop/art/" + encodeURIComponent(id);
	return img;
}

function contents(offer, order, actions) {
	let offset = 0;
	const items = order ? receiptLines(order) : offer.items;
	if (offer.draw_count && !items.length) return order?.fulfillment === "delivered"
		? p("Draw details are unavailable. Check this receipt again before using these tiles.") : null;
	return node("ul", "shop-lines", items.map((item, index) => {
		const issued = order?.instances.slice(offset, offset + item.quantity) ?? [];
		offset += item.quantity;
		return node("li", "", art(item.grant.character_id),
			node("div", "",
				offer.draw_count && note("Draw " + (index + 1) + " · Copy #" + issued[0]),
				node("strong", "", item.label), note(item.attributes),
				!offer.draw_count && issued.length > 0 && node("details", "", node("summary", "", "Issued copies"),
					note(issued.map(id => "#" + id).join(" · "))),
				actions && issued.map(id => actions(item, id))),
			node("strong", "shop-qty", "×" + item.quantity));
	}));
}

function odds(offer, review) {
	const n = offer.pool.length;
	const designs = node("details", "shop-pool",
		node("summary", "", "All " + n + " possible designs"),
		node("ul", "", offer.pool.map(line => node("li", "", art(line.grant.character_id),
			node("div", "", node("strong", "", line.label), note(line.attributes))))));
	designs.open = review;
	return node("section", "shop-odds",
		node("strong", "", "1 in " + n + " chance per design on every draw"),
		note("Draws are independent. Designs can repeat within a pack. No specific design is guaranteed."),
		note("Tiles are bound to your Ododo account. No trading or cash value."),
		designs);
}

function card(offer, actions, order) {
	if (offer.draw_count != null && (!Number.isInteger(offer.draw_count) || offer.draw_count < 1
		|| !offer.pool?.length || offer.pool.some(line => line.quantity !== 1)
		|| new Set(offer.pool.map(line => line.grant.core_tile_id)).size !== offer.pool.length)) {
		throw Error("Invalid pack odds.");
	}
	const delivered = order?.fulfillment === "delivered";
	const card = node("article", "shop-card", art(offer.art),
		node("h2", "", offer.name), offer.description && p(offer.description),
		node("div", "shop-price", node("span", "", total(offer)), node("strong", "", price(offer) + " USD")),
		node("div", "shop-contents",
			delivered && offer.draw_count && node("h3", "", "Your draws"),
			contents(offer, order),
			offer.draw_count && odds(offer, !actions && !order)),
		actions && node("div", "shop-actions", actions));
	card.dataset.sku = offer.sku;
	return card;
}

function destination(order) {
	const url = new URL(order.checkout_url);
	if (url.username || url.password) throw Error("Unsafe checkout destination.");
	if (order.mode === "mock") {
		if (["127.0.0.1","localhost","[::1]"].includes(url.hostname) && url.origin === new URL(base).origin
				&& url.pathname === "/v1/shop/mock/" + order.id) return url;
	} else if (url.origin === "https://checkout.stripe.com") return url;
	throw Error("Checkout is unavailable on this host.");
}

// A lost response or a second tab must reuse the buyer's existing attempt.
// This stores only an opaque retry identifier. It grants no access to an order.
function intentKey(account, mode, offer) {
	return ["ododo.purchase",account,mode,offer.sku,offer.revision].join(".");
}

async function purchaseIntent(account, mode, offer) {
	const key = intentKey(account, mode, offer);
	return navigator.locks.request(key, () => {
		let intent = localStorage.getItem(key);
		if (!intent) {
			intent = crypto.randomUUID();
			localStorage.setItem(key, intent);
		}
		return intent;
	});
}

export function openShop({account, client, close, myTiles}) {
	const dialog = node("dialog", "");
	dialog.id = "shop";
	dialog.setAttribute("aria-labelledby", "shop-heading");
	const heading = node("h1", "", "Shop");
	heading.id = "shop-heading";
	heading.tabIndex = -1;
	const banner = node("div", "shop-banner");
	const message = node("p", "shop-status");
	message.setAttribute("role", "status");
	const tabs = node("nav", "shop-tabs");
	tabs.setAttribute("aria-label", "Shop");
	const body = node("div", "shop-body");
	const stage = document.getElementById("stage");
	const wasInert = stage.inert;
	stage.inert = true;
	const exit = button(account ? "Close shop" : "Back", () => dialog.close(), "shop-close");
	dialog.append(node("div", "shop-shell",
		node("header", "", node("div", "shop-logo", "Ododo"), exit),
		node("div", "shop-head", heading, banner), tabs, message, body));
	document.body.append(dialog);
	dialog.showModal();
	let pending, generation = 0, mode, enabled = false;
	function active(id) { return generation === id && dialog.open; }
	dialog.onclose = () => {
		clearTimeout(pending);
		dialog.remove();
		stage.inert = wasInert;
		close(dialog.returnValue === "sign-in");
	};
	function label(value, environment) {
		mode = value;
		banner.classList.toggle("shop-live", value === "live");
		banner.textContent = value === "live" ? "Live · Real charges"
			: value === "mock" ? "Sandbox · Local demo"
				: value === "sandbox" ? "Sandbox · Test payments" : "Payments unavailable";
		if (environment && value !== "mock") banner.textContent += " · " + environment;
	}

	function show(name, current, content, status = "") {
		clearTimeout(pending);
		generation++;
		heading.textContent = name;
		message.textContent = status;
		body.replaceChildren(content);
		const actions = [["Packs", packs], ["Receipts", () => history(false)], ["My tiles", () => history(true)]];
		tabs.replaceChildren(...actions.slice(0, account ? 3 : 1).map(([name, handler]) => {
			const tab = button(name, () => handler());
			if (name === current) tab.setAttribute("aria-current", "page");
			return tab;
		}));
		dialog.scrollTop = 0;
		heading.focus({preventScroll:true});
		return generation;
	}

	function trouble(error, retry) {
		const reason = {
			401: "Your session ended. Try again with an active account key.",
			403: "This account cannot access the order.",
			404: "This receipt is unavailable. Check that you signed in to the account that made the purchase.",
			429: "Too many requests. Please wait before retrying.",
			503: "Purchases are temporarily paused. Existing orders are still recorded.",
		}[error.status] || "Shop could not connect. Check your receipts before trying again. You can still play.";
		show("Shop unavailable", "", node("section", "shop-notice", p(reason), button("Try again", retry)));
	}

	async function packs(status = "") {
		const id = show("Shop", "Packs", p("Loading packs…"));
		try {
			const data = await request("/v1/shop/offers");
			if (!active(id)) return;
			label(data.mode, data.environment);
			enabled = data.enabled && ["mock","sandbox","live"].includes(mode);
			const items = data.offers.map(offer => card(offer, [
				mode === "sandbox" && note(offer.demo ? "Preview only" : "Playable on staging"),
				button("Review pack", () => review(offer), "shop-primary")]));
			show("Shop", "Packs", node("div", "shop-shelf",
				note(mode === "live" ? use : mode === "sandbox" ? staging : demo),
				!enabled && p("New purchases are paused."),
				items.length ? node("div", "shop-grid", items) : p("No packs are available right now."),
				button("Refresh packs", () => packs(), "shop-link")), status);
		} catch (error) { if (active(id)) trouble(error, () => packs()); }
	}

	async function review(offer) {
		const id = show("Review pack", "Packs", p("Checking your orders…"));
		try {
			const orders = client ? (await client("/v1/shop/orders")).orders : [];
			if (!active(id)) return;
			const previous = orders.find(o => o.offer.sku === offer.sku && o.offer.revision === offer.revision
				&& (o.payment === "pending" || o.payment === "paid" && o.fulfillment === "pending"));
			const owned = orders.some(o => o.offer.sku === offer.sku && o.fulfillment === "delivered");
			const action = !client ? button("Sign in to buy", () => dialog.close("sign-in"))
				: previous ? button("View pending order", () => receipt(previous.id))
					: !enabled ? p("New purchases are paused.")
						: button("Buy for " + price(offer), () => checkout(offer), "shop-primary");
			show("Review pack", "Packs", node("div", "shop-detail", card(offer),
				node("section", "shop-aside", node("h2", "", "One-time purchase"),
					note("Revision " + offer.revision + " · " + price(offer) + " USD for the whole pack"),
					p(mode === "live" ? use : mode === "sandbox" && !offer.demo ? staging + " " + use : demo),
					previous ? p("You have an unfinished order for this revision.")
						: owned && p(offer.draw_count ? "You’ve bought this pack before. New draws may repeat designs you own."
							: "You already own this pack. This purchase adds another copy."),
					client && !previous && enabled && note(mode === "live" ? "You’ll pay on Stripe Checkout."
						: mode === "sandbox" && !offer.demo ? "Stripe test checkout. No real charge will be made."
						: "This is a demo. No real charge will be made."),
					action, button("Back to packs", () => packs(), "shop-link"))));
		} catch (error) { if (active(id)) trouble(error, () => review(offer)); }
	}

	async function checkout(offer, existing) {
		const id = show("Opening checkout", "Packs", p("Preparing your order…"));
		try {
			const intent = existing || await purchaseIntent(account, mode, offer);
			if (!active(id)) return;
			const request = {sku:offer.sku, revision:offer.revision, intent};
			if (offer.draw_count) request.draw_count = offer.draw_count;
			const order = await client("/v1/shop/checkout", request);
			if (!active(id)) return;
			if (order.mode !== mode || order.offer.sku !== offer.sku || order.offer.revision !== offer.revision ||
				order.offer.cents !== offer.cents || order.offer.draw_count !== offer.draw_count ||
				offer.draw_count && (order.offer.pool?.length !== offer.pool.length || offer.pool.some((line, i) =>
					line.grant.core_tile_id !== order.offer.pool[i].grant.core_tile_id))) throw Error("Order changed.");
			if (order.payment !== "pending" || !order.checkout_url) return receipt(order.id);
			location.assign(destination(order));
		} catch (error) {
			if (!active(id)) return;
			if (error.status === 409) return packs("This pack changed or was retired. Review the current offer before buying.");
			trouble(error, () => review(offer));
		}
	}

	async function receipt(orderId, cancelled = false, attempts = 0) {
		const id = attempts ? generation : show("Order", "Receipts", p("Checking payment and delivery…"));
		try {
			const order = await client("/v1/shop/orders/" + orderId);
			if (!active(id)) return;
			label(order.mode, order.environment);
			const {offer,payment,fulfillment} = order;
			if (payment !== "pending") {
				const key = intentKey(account, order.mode, offer);
				if (localStorage.getItem(key) === order.intent) localStorage.removeItem(key);
			}
			const waiting = payment === "pending" || payment === "paid" && fulfillment === "pending";
			const delivered = fulfillment === "delivered";
			const explanation = {
				pending: "We’re waiting for payment confirmation. Check this order again before starting another purchase.",
				paid: delivered ? total(offer) + " added to your " + (mode === "live" ? "collection." : order.playable ? "staging collection." : "demo collection.")
					: "Payment confirmed. Your tiles will appear here when delivery completes. No further payment is needed.",
				expired: "This session expired. Review the current price and contents to try again.",
				failed: "Payment was unsuccessful. You can review this pack and try again.",
				refunded: "A refund was recorded. The original receipt is retained for review.",
				disputed: "This payment is under review. Keep this order number for support.",
			}[payment];
			const name = cancelled && payment === "pending" ? "Checkout cancelled" : title(order);
			// Avoid replacing controls under keyboard focus on each poll.
			if (!attempts || !waiting || heading.textContent !== name) {
				show(name, "Receipts", node("div", "shop-detail", card(offer, null, order),
					node("section", "shop-aside", node("h2", "", "Order summary"),
						note(date(order) + " · Revision " + offer.revision), node("p", "shop-note order-id", "Order " + order.id),
						p(explanation || "Check Receipts for updates."),
						delivered && button("View my tiles", () => history(true), "shop-primary"),
						payment === "pending" && order.intent && button("Resume checkout", () => checkout(offer, order.intent)),
						waiting && button("Check status", () => receipt(order.id)),
						button("Back to packs", () => packs(), "shop-link"))));
			}
			if (waiting && attempts < 6) {
				pending = setTimeout(() => receipt(order.id, cancelled, attempts + 1), Math.min(3000 * (attempts+1), 15000));
			}
		} catch (error) { if (active(id)) trouble(error, () => receipt(orderId)); }
	}

	async function history(owned, status = "") {
		const page = owned ? "My tiles" : "Receipts";
		const id = show(page, page, p("Loading orders…"));
		try {
			const {orders} = await client("/v1/shop/orders");
			if (!active(id)) return;
			if (orders.length) label(orders[0].mode, orders[0].environment);
			const deck = owned ? editor(account, orders) : null;
			const playable = deck && new Map(orders.flatMap(copies).map(t => [t.instance_id,t]));
			const action = (item, instance) => {
				const copy = playable.get(instance);
				if (!copy) return null;
				const current = deck.slots.find(t => t.instance_id === instance);
				const name = current ? "Restore starter in slot " + (current.slot + 1) : "Use in deck";
				const choose = () => {
					if (!current) return chooseSlot(deck, item, copy);
					try { deck.save(current.slot, null); }
					catch (error) { message.textContent = error.message; return; }
					history(true, "Starter tile restored. You still own this copy.");
				};
				return node("div", "shop-copy", node("span", "", "#" + instance), button(name, choose));
			};
			const rows = orders.filter(order => !owned || order.fulfillment === "delivered")
				.sort((a,b) => b.created_at - a.created_at)
				.map(order => node("article", "shop-record",
					node("div", "shop-summary", art(order.offer.art),
						node("div", "", node("h2", "", order.offer.name),
							note(date(order) + " · v" + order.offer.revision + " · " + price(order.offer) + " USD"),
							p(title(order))),
						button("View receipt", () => receipt(order.id))),
					owned && contents(order.offer, order, deck ? action : null)));
			show(page, page, node("section", "shop-history",
				owned && rows.length > 0 && note(mode === "live" ? use : mode === "sandbox" ? staging : demo),
				deck && node("section", "shop-notice",
					node("h2", "", "Online deck"),
					p("Owned tiles in use on this browser · " + deck.slots.length + " of 27. Changes apply to new online matches."),
					button("View online deck", () => chooseSlot(deck))),
				rows.length ? rows : p(owned ? "You have no delivered packs yet." : "No orders yet."),
				button("Refresh", () => history(owned), "shop-link")), status);
		} catch (error) { if (active(id)) trouble(error, () => history(owned)); }
	}

	function chooseSlot(deck, item, copy) {
		const slots = deck.tiles.map((tile, slot) => {
			const previous = deck.slots.find(t => t.slot === slot);
			const name = tile.character.replaceAll("-", " ").replace(/(^| )\w/g, c => c.toUpperCase());
			const number = slot + 1;
			const swap = () => {
				try { deck.save(slot, copy); }
				catch (error) { message.textContent = error.message; message.scrollIntoView(); return; }
				history(true, copy ? item.label + " added to slot " + number + " for new online games."
					: "Starter tile restored. You still own this copy.");
			};
			const row = node("article", "shop-slot",
				node("div", "shop-slot-head", art(tile.character, true),
					node("div", "", node("strong", "", number + ". " + name),
						note((previous ? "Owned #" + previous.instance_id : "Starter") + " · Cost " + tile.cost))),
				note(tile.rings + "\n" + tile.mark),
				copy ? button("Replace slot " + number, swap) : previous && button("Restore slot " + number, swap));
			row.dataset.slot = number;
			return row;
		});
		show(copy ? "Choose a slot" : "Online deck", "My tiles",
			node("div", "shop-shelf",
				button("Back to my tiles", () => history(true), "shop-link"),
				!copy && deck.slots.length > 0 && button("Restore all starter tiles", () => {
					try { deck.reset(); }
					catch (error) { message.textContent = error.message; return; }
					history(true, "All starter tiles restored. Your owned copies are still available.");
				}),
				copy && node("div", "shop-slot-head", art(item.grant.character_id),
					node("div", "", node("strong", "", item.label + " #" + copy.instance_id), note(item.attributes))),
				p("Changes save to this browser for new online games. Your original starter and any replaced copies stay yours."),
				note("Each copy can appear once. Online matches include selected copy IDs and slots in the public signed record. Receipts stay private."),
				node("div", "shop-slots", slots)));
	}

	const query = new URLSearchParams(location.search);
	const orderId = query.get("order");
	if (client && /^(return|cancel)$/.test(query.get("shop")) && /^[a-f0-9]{32}$/.test(orderId)) {
		receipt(orderId, query.get("shop") === "cancel");
	} else if (client && myTiles) history(true);
	else packs();
}

// Re-read authoritative status when the player uses Back from Stripe.
window.addEventListener("pageshow", e => {
	if (e.persisted && document.getElementById("shop")) location.reload();
});
