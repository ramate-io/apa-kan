//! Exercise the real session, account ledger and order routes together.
#![allow(clippy::unwrap_used)]
use super::*;
use apa_kan_account::Seed;
use apa_kan_store::{
	memory::MemoryStore,
	shop::{Line, Pack},
	FakeClock,
};
use apa_kan_tx::{TxPayload, TxSigner, GENESIS_PREV};
use reqwest::Client;
use serde_json::{json, Value};
use std::sync::Arc;

async fn register(state: &AppState, seed: u8) -> Box<TxSigner> {
	let owner = Box::new(TxSigner::from_seed(&Seed::from_bytes([seed; 32])));
	let stream = format!("account/{}", owner.account());
	let tx = owner
		.sign(
			state.accounts.chain(),
			&stream,
			0,
			GENESIS_PREV,
			TxPayload::AccountRegister { label: "player".into() },
		)
		.unwrap();
	state.accounts.submit(tx).await.unwrap();
	owner
}

#[tokio::test]
async fn buyer_is_account_bound_and_rechecked_after_key_changes() {
	let mut state = AppState::new(
		Arc::new(MemoryStore::new()),
		Arc::new(FakeClock::new(1000)),
		Arc::new(crate::mailer::NoopMailer),
	);
	state.shop = Arc::new(
		Payments::from_config(Config {
			environment: "ci".into(),
			mode: "mock".into(),
			account: "mock".into(),
			api_key: String::new(),
			webhook_secret: String::new(),
			origin: "http://127.0.0.1:8000".into(),
			api_origin: "http://127.0.0.1:8099".into(),
			enabled: true,
		})
		.await,
	);
	let scope = state.shop.scope();
	let offer = Offer {
		sku: "fixed".into(),
		revision: 1,
		cents: 299,
		name: "Fixed".into(),
		demo: true,
		items: vec![Line {
			grant: crate::starter_grants().remove(0),
			quantity: 2,
			label: "Test".into(),
			attributes: "".into(),
		}],
		..Offer::default()
	};
	let mut pack = Pack::new(offer.clone());
	pack.record("fixture".into(), 1000, "published");
	pack.active = Some(offer.clone());
	pack.mapping = Some(state.shop.publish(&offer).await.unwrap());
	state.store.save_pack(scope, &pack).await.unwrap();
	let buyer = register(&state, 10).await;
	let other = register(&state, 11).await;
	let phone = Box::new(TxSigner::for_account(&Seed::from_bytes([12; 32]), buyer.account()));
	let issue = |signer: &TxSigner| {
		state
			.sessions
			.issue(signer.account(), signer.verifying_key().clone(), 1000)
			.token
	};
	let original = issue(&buyer);
	let foreign = issue(&other);
	let (addr, handle) = crate::testutil::serve(state.clone()).await.unwrap();
	let base = format!("http://{addr}/v1/shop");
	let client = Client::builder().no_proxy().build().unwrap();
	let buy = |token: &str, revision: u64| {
		client
			.post(format!("{base}/checkout"))
			.bearer_auth(token)
			.json(&json!({"sku":"fixed","revision":revision,"intent":"repeatable_transaction"}))
			.send()
	};
	assert_eq!(buy("bad_token", 1).await.unwrap().status(), 401);
	assert_eq!(buy(&original, 2).await.unwrap().status(), 409);
	let (a, b) = tokio::join!(buy(&original, 1), buy(&original, 1));
	let order = a.unwrap().json::<Value>().await.unwrap();
	assert_eq!(order, b.unwrap().json::<Value>().await.unwrap());
	let id = order["id"].as_str().unwrap();
	let get = |token: &str| client.get(format!("{base}/orders/{id}")).bearer_auth(token).send();
	assert_eq!(get(&foreign).await.unwrap().status(), 404);
	assert_eq!(get("bad_token").await.unwrap().status(), 401);
	assert_eq!(get(&original).await.unwrap().status(), 200);
	assert_eq!(state.store.orders(scope, buyer.account()).await.unwrap().len(), 1);
	let submit = |action: &str| {
		client
			.post(format!("{base}/mock/{id}/{action}"))
			.header("Origin", "http://127.0.0.1:8099")
	};
	let pending = state.store.get_order(scope, id).await.unwrap().unwrap();
	assert_eq!(pending.payment, "pending");
	let resp = Client::builder()
		.no_proxy()
		.redirect(reqwest::redirect::Policy::none())
		.build()
		.unwrap()
		.execute(submit("pay").build().unwrap())
		.await
		.unwrap();
	assert_eq!(resp.status(), 303);
	for payload in [
		TxPayload::AccountLinkKey {
			vk: phone.verifying_key().clone(),
			label: "phone".into(),
			proof: phone.link_proof(state.accounts.chain(), &buyer.account()),
		},
		TxPayload::AccountRevokeKey { vk: buyer.verifying_key().clone() },
	] {
		let head = state.accounts.view(&buyer.account()).await.unwrap().ledger;
		let tx = buyer
			.sign(
				&head.chain,
				&format!("account/{}", buyer.account()),
				head.seq,
				&head.head,
				payload,
			)
			.unwrap();
		state.accounts.submit(tx).await.unwrap();
	}
	assert_eq!(get(&original).await.unwrap().status(), 401);
	assert_eq!(buy(&original, 1).await.unwrap().status(), 401);
	let linked = get(&issue(&phone)).await.unwrap().json::<Value>().await.unwrap();
	assert_eq!(linked["id"], id);
	assert_eq!(linked["fulfillment"], "delivered");
	assert_eq!(linked["instances"], json!([1, 2]));
	assert!(linked["checkout_url"].is_null());
	handle.abort();
}

// Uses only a private in-memory store and throwaway ledger. No provider or
// externally addressable listener, and no dependency on environment secrets.
async fn owned_state(staging: bool) -> AppState {
	let (environment, mode, chain) = if staging {
		("staging", "sandbox", "ododo-staging-v1")
	} else {
		("production", "live", "ododo-production-v1")
	};
	let scope = format!("{environment}:{mode}:acct_fixture");
	let mut state = AppState::with_ledger(
		Arc::new(MemoryStore::new()),
		Arc::new(apa_kan_store::SystemClock),
		Arc::new(crate::mailer::NoopMailer),
		Arc::new(apa_kan_ledger::memory::MemoryLedger::default()),
		chain,
		Some(TxSigner::from_seed(&Seed::random())),
		20,
	);
	state.bootstrap_admin = None;
	state.allow_first_admin = false;
	state.shop = Arc::new(Payments {
		environment: environment.into(),
		mode: mode.into(),
		scope: scope.clone(),
		enabled: false,
		origin: String::new(),
		provider: None,
	});
	Arc::get_mut(&mut state.games)
		.unwrap()
		.set_shop_scope(scope.clone(), state.store.clone());
	crate::admin::seed_if_needed(&state).await.unwrap();
	let tiles = crate::admin::packs::definitions().unwrap();
	let mut first = tiles[1].clone();
	first.quantity = 2;
	let offer = Offer {
		sku: "exercise".into(),
		revision: 1,
		name: "Practice collection".into(),
		art: "merenmarch".into(),
		cents: 299,
		items: vec![first, tiles[0].clone()],
		..Offer::default()
	};
	let mut pack = Pack::new(offer.clone());
	pack.active = Some(offer);
	pack.mapping = Some(Mapping { product: "fixture".into(), price: "fixture".into() });
	pack.record("fixture".into(), 1, "publish");
	state.store.save_pack(&scope, &pack).await.unwrap();
	state
}

async fn deliver(state: &AppState, buyer: apa_kan_account::AccountId) -> Order {
	let scope = state.shop.scope();
	let now = state.clock.now_unix();
	let id = hex::encode(rand::random::<[u8; 16]>());
	state
		.store
		.begin_order(scope, buyer, "exercise", 1, "fixture", &id, now)
		.await
		.unwrap();
	state
		.store
		.bind_session(scope, &id, &format!("fixture_session_{id}"), "")
		.await
		.unwrap();
	state
		.store
		.settle_order(
			scope,
			&id,
			Some(&format!("fixture_payment_{id}")),
			"paid",
			state.shop.live(),
			now,
		)
		.await
		.unwrap()
}

#[tokio::test]
#[ignore = "Disposable local browser exercise only. No external payment provider."]
async fn owned_fixture() {
	let state = owned_state(false).await;
	let (addr, handle) = crate::testutil::serve(state.clone()).await.unwrap();
	eprintln!("ODODO_FIXTURE=http://{addr}");
	let mut issued = std::collections::HashSet::new();
	let started = std::time::Instant::now();
	while started.elapsed().as_secs() < 1200 {
		for tile in state.store.list_issued(apa_kan_store::TileFilter::default()).await.unwrap() {
			if issued.insert(tile.account_id) {
				deliver(&state, tile.account_id).await;
			}
		}
		tokio::time::sleep(std::time::Duration::from_millis(250)).await;
	}
	handle.abort();
}

#[tokio::test]
async fn signed_purchase_draft_admits_only_verified_copies_and_replays_after_refund() {
	for staging in [true, false] {
		Box::pin(signed_owned_match(staging)).await;
	}
}

async fn signed_owned_match(staging: bool) {
	use apa_kan_core::deck::{validate_draft, BENCH_SIZE};
	use apa_kan_tx::{
		bench_commitment, game::replay, seed_commitment, GameState, OwnedSlot, TxError,
	};
	use apa_kan_view::{ActionWire, DraftRound, GamePhase, HostedGameView};
	let mut state = owned_state(staging).await;
	let a = register(&state, 11).await;
	let b = register(&state, 12).await;
	let order = deliver(&state, a.account()).await;
	let other = deliver(&state, b.account()).await;
	let slot = OwnedSlot { slot: 0, instance_id: order.instances[0], generation_id: 4 };
	let peer = OwnedSlot { instance_id: other.instances[0], ..slot };
	let chain = state.games.chain().to_string();
	let stream = "game/owned";
	let salt = [7; 32];
	let create = |id: &str, owned| {
		a.sign(
			&chain,
			id,
			0,
			GENESIS_PREV,
			TxPayload::GameCreateOwnedV1 {
				seat: 1,
				label: "a".into(),
				preview_pk: None,
				seed_commit: seed_commitment(id, &salt),
				owned,
			},
		)
		.unwrap()
	};
	let wrong_scope =
		if staging { "production:live:acct_fixture" } else { "staging:sandbox:acct_fixture" };
	Arc::get_mut(&mut state.games)
		.unwrap()
		.set_shop_scope(wrong_scope.into(), state.store.clone());
	assert_eq!(
		state.games.submit(create(stream, vec![slot])).await.unwrap_err(),
		TxError::Unauthorized
	);
	Arc::get_mut(&mut state.games)
		.unwrap()
		.set_shop_scope(state.shop.scope().into(), state.store.clone());
	for forged in [
		vec![peer],
		vec![OwnedSlot { generation_id: 2, ..slot }],
		vec![OwnedSlot { instance_id: u64::MAX, ..slot }],
		vec![OwnedSlot { slot: 27, ..slot }],
		vec![slot, OwnedSlot { slot: 1, ..slot }],
	] {
		assert_eq!(
			state.games.submit(create(stream, forged)).await.unwrap_err(),
			TxError::Unauthorized
		);
	}
	assert!(state.games.view("owned").await.is_err());
	let mut v = state.games.submit(create(stream, vec![slot])).await.unwrap().view;
	let next = |who: &TxSigner, v: &HostedGameView, payload| {
		who.sign(&chain, stream, v.ledger.seq, &v.ledger.head, payload).unwrap()
	};
	let join = |slot| {
		next(
			&b,
			&v,
			TxPayload::GameJoinOwnedV1 { label: "b".into(), preview_pk: None, owned: vec![slot] },
		)
	};
	assert_eq!(state.games.submit(join(slot)).await.unwrap_err(), TxError::Unauthorized);
	v = state.games.submit(join(peer)).await.unwrap().view;
	v = state
		.games
		.submit(next(&a, &v, TxPayload::GameReveal { salt: hex::encode(salt) }))
		.await
		.unwrap()
		.view;
	assert_eq!(v.v, apa_kan_view::OWNED_GAME_SCHEMA);
	assert_eq!(v.owned, [vec![slot], vec![peer]]);
	let rules = v.rule_set().unwrap();
	let seed = v.draft.as_ref().unwrap().seed.unwrap();
	let seeds = [&a, &b].map(|s| apa_kan_tx::starter_seed(s.account()));
	let decks = apa_kan_tx::owned_decks(&rules, seeds, &v.owned).unwrap();
	// Pick the purchased tile first on each side, then a valid extension.
	let picks = decks.each_ref().map(|deck| {
		let mut picks = vec![0u8];
		let mut chosen = vec![deck[0]];
		for (i, t) in deck.iter().enumerate().skip(1) {
			if picks.len() == BENCH_SIZE {
				break;
			}
			chosen.push(*t);
			let rest = deck.iter().filter(|x| !chosen.contains(x)).copied().collect::<Vec<_>>();
			if validate_draft(&rules, &chosen, &rest).is_ok() {
				picks.push(i as u8);
			} else {
				chosen.pop();
			}
		}
		assert_eq!(picks.len(), BENCH_SIZE);
		picks
	});
	for (round, range) in [(DraftRound::Opening, 0..7), (DraftRound::Extend, 7..11)] {
		for commit in [true, false] {
			for (i, who) in [&a, &b].into_iter().enumerate() {
				let indices = picks[i][range.clone()].to_vec();
				let salt = [range.start as u8 + i as u8 + 1; 32];
				let action = if commit {
					TxPayload::GameBenchCommit {
						commitment: bench_commitment(
							stream,
							seed,
							i as u8 + 1,
							round,
							&indices,
							&salt,
						),
					}
				} else {
					TxPayload::GameBenchReveal { indices, salt: hex::encode(salt) }
				};
				v = state.games.submit(next(who, &v, action)).await.unwrap().view;
			}
		}
	}
	assert_eq!(v.phase, GamePhase::Playing);
	let game = v.game.as_ref().unwrap();
	let replayed = game.replay().unwrap();
	for (i, deck) in decks.iter().enumerate() {
		assert_eq!(replayed.setup_record().unwrap().pick7[i][0], deck[0]);
	}
	let mut tampered = game.record.clone();
	tampered.owned[0][0].generation_id = 2;
	assert!(tampered.replay().is_err());
	let action = *game
		.legal
		.iter()
		.find(|act| matches!(act, ActionWire::Add { bench_index: 0, .. }))
		.unwrap();
	let who = [&a, &b][usize::from(game.to_move) - 1];
	v = state
		.games
		.submit(next(who, &v, TxPayload::GameMove { action }))
		.await
		.unwrap()
		.view;
	assert_eq!(v.game.as_ref().unwrap().seq, 1);
	state
		.store
		.settle_order(
			state.shop.scope(),
			&order.id,
			order.payment_id.as_deref(),
			"refunded",
			state.shop.live(),
			state.clock.now_unix(),
		)
		.await
		.unwrap();
	assert_eq!(
		state.games.submit(create("game/refunded", vec![slot])).await.unwrap_err(),
		TxError::Unauthorized
	);
	state.games.clear_cache().await;
	assert_eq!(state.games.view("owned").await.unwrap(), v);
	let txs = state
		.games
		.log("owned", 0)
		.await
		.unwrap()
		.into_iter()
		.map(|e| e.tx)
		.collect::<Vec<_>>();
	let mut snapshot = replay(&chain, &txs[..1]).unwrap().unwrap();
	for tx in &txs[1..] {
		snapshot = GameState::apply_after_view(
			&snapshot.view(),
			snapshot.game.as_ref(),
			tx,
			&tx.id().unwrap(),
		)
		.unwrap();
	}
	assert_eq!(snapshot.view(), v);
	assert_eq!(replay(&chain, &txs).unwrap().unwrap().view(), v);
}
