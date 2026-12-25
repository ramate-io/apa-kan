// The service rechecks ownership when the player signs a seat. A saved list
// is only a preference. Reconcile it with private receipts at every login.
// Never persist receipts or grants. Signed seats remain immutable mid-game.
import { personal_deck } from "./bindings.js";

const key = account => "ododo.online-deck.v1." + account;
let active, version = 0;
window.apakanDeck = account => active?.account === account ? JSON.stringify(active.slots) : "[]";
window.apakanDeckVersion = () => version;

export function eligible(order) {
	return order.playable === true && order.offer.demo === false && order.payment === "paid"
		&& order.fulfillment === "delivered"
		&& ((order.mode === "live" && order.environment === "production")
			|| (order.mode === "sandbox" && order.environment === "staging"));
}

// The catalog pool lists possibilities. Only delivered results represent
// awarded copies. Never collapse repeated designs into a single grant.
export function receiptLines(order) {
	const {offer} = order;
	if (offer.draw_count == null) return offer.items;
	if (order.fulfillment !== "delivered" || offer.items?.length !== offer.draw_count
		|| order.instances.length !== offer.draw_count
		|| new Set(order.instances).size !== offer.draw_count
		|| !offer.items.every(item => item.quantity === 1 && offer.pool.some(line =>
			line.grant.core_tile_id === item.grant.core_tile_id
			&& line.grant.generation_id === item.grant.generation_id))) return [];
	return offer.items;
}

// Instance order follows the immutable, expanded purchase lines. A mismatch
// must not expose another line's grant or let a partial delivery be used.
export function copies(order) {
	if (!eligible(order)) return [];
	const result = [];
	for (const item of receiptLines(order)) {
		const { generation_id } = item.grant;
		if (!Number.isSafeInteger(generation_id) || generation_id < 1) return [];
		for (let i = 0; i < item.quantity; i++) {
			const instance_id = order.instances[result.length];
			if (!Number.isSafeInteger(instance_id) || instance_id < 1) return [];
			result.push({instance_id, generation_id});
		}
	}
	return result.length === order.instances.length ? result : [];
}

const preview = (account, slots) => JSON.parse(personal_deck(account, JSON.stringify(slots)));
function read(account) {
	try {
		const value = JSON.parse(localStorage.getItem(key(account)));
		if (Array.isArray(value) && value.length <= 27) return value;
	} catch { /* Browser storage is optional for an unmodified starter. */ }
	return [];
}

function apply(account, slots) {
	active = {account, slots};
	version++;
}

function reconcile(account, known, saved) {
	let slots = saved.filter(entry => entry && known.has(entry.instance_id) && known.get(entry.instance_id) === entry.generation_id
		&& Number.isInteger(entry.slot) && entry.slot >= 0 && entry.slot < 27)
		.map(({instance_id,generation_id,slot}) => ({instance_id,generation_id,slot}));
	try { preview(account, slots); }
	catch { slots = []; }
	apply(account, slots);
	return slots;
}

const inventory = orders => new Map(orders.flatMap(copies).map(o => [o.instance_id,o.generation_id]));

export async function restoreDeck(account, client) {
	const saved = read(account);
	if (!saved.length) return;
	try {
		const {orders} = await client("/v1/shop/orders");
		reconcile(account, inventory(orders), saved);
	} catch {
		// A service outage must not prevent free play or erase preferences.
		apply(account, []);
	}
}

export function editor(account, orders) {
	const known = inventory(orders);
	const slots = reconcile(account, known, read(account));
	if (!known.size) return null;
	function save(next) {
		try {
			if (next.length) localStorage.setItem(key(account), JSON.stringify(next));
			else localStorage.removeItem(key(account));
		} catch { throw Error("Can’t save this deck. Allow storage on this browser and try again."); }
		apply(account, next);
	}
	return {
		reset: () => save([]),
		slots,
		tiles: preview(account, slots),
		save(slot, copy) {
			const next = slots.filter(s => s.slot !== slot);
			if (copy) {
				if (!known.has(copy.instance_id) || known.get(copy.instance_id) !== copy.generation_id) {
					throw Error("Refresh your inventory and try again.");
				}
				next.push({...copy,slot});
			}
			next.sort((a,b) => a.slot - b.slot);
			// Validate slot and instance uniqueness and the final draft budget
			// before changing the saved preference or the running game client.
			try { preview(account, next); }
			catch { throw Error("This swap leaves no legal 11-tile draft. Try a different slot."); }
			save(next);
		},
	};
}
