// Run inside page.evaluate. No test key, proof or transaction is returned
// to the test runner. Requires the acceptance feature of web-account.
export async function hostedMove(unlocked) {
	const api = await import("/account/api.js");
	const {load} = await import("/account/store.js");
	const {game_tx} = await import("/account/bindings.js");
	await api.ready();
	const {identity, state} = unlocked ? {identity: unlocked, state: "ready"} : await load();
	if (state !== "ready") throw Error("Expected an unlocked saved identity.");
	const profile = await api.authorized(identity);
	const opponent = api.generate();
	const stream = "game/" + crypto.randomUUID();
	const {chain} = await api.request("/v1/ledger");
	let view;
	async function send(who, action) {
		const head = view?.ledger ?? {seq:0,head:"0".repeat(64)};
		const tx = JSON.parse(game_tx(who.seed, who.account, chain, stream,
			BigInt(head.seq), head.head, action));
		if (tx.body.signer_vk !== who.vk || tx.body.signer !== who.account) throw Error("Unexpected signer.");
		view = (await api.request("/v1/tx",tx)).view;
	}
	await send(identity, "create");
	await send(opponent, "join");
	await send(identity, "reveal");
	await send(identity, JSON.stringify(view.game.legal[0]));
	if (view.ledger.seq !== 4) throw Error("Move did not commit.");
	return {
		account: profile.id, vk: identity.vk, elo: profile.elo_milli,
		tiles: profile.tiles.map(t => t.instance_id).sort(), seq: profile.ledger.seq,
	};
}
