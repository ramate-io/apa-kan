#![allow(clippy::expect_used)]

//! HTTP round trip for the ledger: every mutation is a signed transaction on
//! `POST /v1/tx`; reads are views (`GET /v1/ledger`, `/v1/games/{id}`,
//! `/v1/games/{id}/txs`).

use std::sync::Arc;

use apa_kan_account::{AccountId, Seed};
use apa_kan_server::mailer::NoopMailer;
use apa_kan_server::testutil::{base_url, spawn_test_server, spawn_test_server_with_ledger};
use apa_kan_store::SystemClock;
use apa_kan_tx::{
	account_stream, game_stream, seed_commitment, SignedTx, TxPayload, TxSigner, GENESIS_PREV,
};
use apa_kan_view::{GamePhase, HostedGameView};

fn signer(n: u8) -> TxSigner {
	TxSigner::from_seed(&Seed::from_bytes([n; 32]))
}

async fn chain(client: &reqwest::Client, root: &str) -> String {
	let info: serde_json::Value = client
		.get(format!("{root}/v1/ledger"))
		.send()
		.await
		.expect("ledger")
		.json()
		.await
		.expect("json");
	assert_eq!(info["domain"], "apa-kan/tx/v1");
	info["chain"].as_str().expect("chain").to_string()
}

async fn post(client: &reqwest::Client, root: &str, tx: &SignedTx) -> reqwest::Response {
	client.post(format!("{root}/v1/tx")).json(tx).send().await.expect("tx")
}

async fn accept(client: &reqwest::Client, root: &str, tx: &SignedTx) -> HostedGameView {
	let res = post(client, root, tx).await;
	assert_eq!(res.status(), 200, "{:?}", res.text().await);
	let v: serde_json::Value = res.json().await.expect("json");
	serde_json::from_value(v["view"].clone()).expect("view")
}

fn next(who: &TxSigner, v: &HostedGameView, payload: TxPayload) -> SignedTx {
	who.sign(&v.ledger.chain, &v.ledger.stream, v.ledger.seq, &v.ledger.head, payload)
		.expect("sign")
}

fn to_move<'a>(v: &HostedGameView, a: &'a TxSigner, b: &'a TxSigner) -> &'a TxSigner {
	let seat = v.game.as_ref().expect("game").to_move;
	if v.seat_of_account(&a.account().to_hex()) == Some(seat) {
		a
	} else {
		b
	}
}

fn play_first(v: &HostedGameView, a: &TxSigner, b: &TxSigner) -> SignedTx {
	let action = v.game.as_ref().expect("game").legal[0];
	next(to_move(v, a, b), v, TxPayload::GameMove { action })
}

async fn open_game(
	client: &reqwest::Client,
	root: &str,
	id: &str,
	a: &TxSigner,
	b: &TxSigner,
) -> HostedGameView {
	let chain = chain(client, root).await;
	let create = a
		.sign(
			&chain,
			&game_stream(id),
			0,
			GENESIS_PREV,
			TxPayload::GameCreateV3 {
				manual_bench: false,
				seat: 1,
				label: "ana".into(),
				seed_commit: seed_commitment(&game_stream(id), &SALT),
				preview_pk: None,
			},
		)
		.expect("sign");
	let v = accept(client, root, &create).await;
	assert_eq!(v.phase, GamePhase::Open);
	assert!(v.game.is_none());
	let v = accept(
		client,
		root,
		&next(b, &v, TxPayload::GameJoin { label: "bo".into(), preview_pk: None }),
	)
	.await;
	assert_eq!(v.phase, GamePhase::Revealing);
	accept(client, root, &next(a, &v, TxPayload::GameReveal { salt: hex::encode(SALT) })).await
}

const SALT: [u8; 32] = [3; 32];

#[tokio::test]
async fn e2e_signed_create_join_move_resign() {
	let (addr, handle) = spawn_test_server(Arc::new(SystemClock), Arc::new(NoopMailer))
		.await
		.expect("spawn");
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let (a, b) = (signer(31), signer(32));

	let mut v = open_game(&client, &root, "e2e1", &a, &b).await;
	assert_eq!(v.phase, GamePhase::Playing);
	assert_eq!(v.v, apa_kan_view::GAME_SCHEMA);
	assert!(v.rule_set().expect("rules").is_pattern());
	for action in [
		apa_kan_view::ActionWire::Claim { node: 1 },
		apa_kan_view::ActionWire::Pass,
		apa_kan_view::ActionWire::Convert { node: 1 },
	] {
		let tx = next(&a, &v, TxPayload::GameMove { action });
		assert_eq!(post(&client, &root, &tx).await.status(), 422);
	}
	for _ in 0..4 {
		v = accept(&client, &root, &play_first(&v, &a, &b)).await;
	}
	let got: HostedGameView = client
		.get(format!("{root}/v1/games/e2e1"))
		.send()
		.await
		.expect("get")
		.json()
		.await
		.expect("view");
	assert_eq!(got, v);
	assert_eq!(
		got.game.as_ref().expect("game").replay().expect("replay").turn_count(),
		got.game.as_ref().expect("game").turn
	);

	// Replaying an accepted transaction: 409 stale_seq.
	let stale = {
		let log: Vec<serde_json::Value> = client
			.get(format!("{root}/v1/games/e2e1/txs?from=3"))
			.send()
			.await
			.expect("txs")
			.json()
			.await
			.expect("json");
		assert_eq!(log.len(), 4);
		serde_json::from_value::<SignedTx>(log[0]["tx"].clone()).expect("tx")
	};
	let res = post(&client, &root, &stale).await;
	assert_eq!(res.status(), 409);
	let err: serde_json::Value = res.json().await.expect("json");
	assert_eq!(err["error"], "stale_seq");
	assert_eq!(err["current"], 7);

	// Tampered body: 401 bad_signature.
	let mut forged = play_first(&v, &a, &b);
	forged.body.payload = TxPayload::GameResign;
	let res = post(&client, &root, &forged).await;
	assert_eq!(res.status(), 401);

	// Resign ends it.
	let v = accept(&client, &root, &next(&a, &v, TxPayload::GameResign)).await;
	assert_eq!(v.phase, GamePhase::Finished);

	let missing = client.get(format!("{root}/v1/games/nope")).send().await.expect("missing");
	assert_eq!(missing.status(), 404);
	// Old mutation routes are gone.
	let old = client
		.post(format!("{root}/v1/games"))
		.json(&serde_json::json!({}))
		.send()
		.await
		.expect("old");
	assert!(old.status() == 404 || old.status() == 405);

	let pre = client
		.request(reqwest::Method::OPTIONS, format!("{root}/v1/tx"))
		.header("Origin", "https://play.example")
		.header("Access-Control-Request-Method", "POST")
		.header("Access-Control-Request-Headers", "content-type")
		.send()
		.await
		.expect("preflight");
	assert!(pre.status().is_success());
	assert!(pre.headers().get("access-control-allow-origin").is_some());
	handle.abort();
}

/// Registered accounts: their genesis key acts; a key never linked to the
/// account does not, even with a valid signature.
#[tokio::test]
async fn e2e_registered_account_key_indirection() {
	let (addr, handle) = spawn_test_server(Arc::new(SystemClock), Arc::new(NoopMailer))
		.await
		.expect("spawn");
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let genesis = signer(41);
	let chain = chain(&client, &root).await;
	let register = genesis
		.sign(
			&chain,
			&account_stream(&genesis.account()),
			0,
			GENESIS_PREV,
			TxPayload::AccountRegister { label: String::new() },
		)
		.expect("sign");
	assert_eq!(post(&client, &root, &register).await.status(), 200);
	let create = |who: &TxSigner, id: &str| {
		who.sign(
			&chain,
			&game_stream(id),
			0,
			GENESIS_PREV,
			TxPayload::GameCreateV3 {
				manual_bench: false,
				seat: 1,
				label: "x".into(),
				seed_commit: seed_commitment(&game_stream(id), &SALT),
				preview_pk: None,
			},
		)
		.expect("sign")
	};
	accept(&client, &root, &create(&genesis, "reg1")).await;
	let account: AccountId = genesis.account();
	let unlinked = TxSigner::for_account(&Seed::from_bytes([42; 32]), account);
	let res = post(&client, &root, &create(&unlinked, "reg2")).await;
	assert_eq!(res.status(), 401);
	let err: serde_json::Value = res.json().await.expect("json");
	assert_eq!(err["error"], "key_not_authorized");
	handle.abort();
}

/// Acknowledged transactions are on disk: a fresh server over the same SQLite
/// ledger rebuilds the game by replay and keeps going.
#[tokio::test]
async fn e2e_game_survives_server_restart() {
	let dir = std::env::temp_dir().join(format!("apakan-e2e-restart-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).expect("dir");
	let url = format!("sqlite:{}", dir.join("ledger.db").display());
	let client = reqwest::Client::new();
	let (a, b) = (signer(51), signer(52));
	let operator = || signer(50);

	let first = Box::pin(apa_kan_ledger::connect(&url)).await.expect("ledger");
	let (addr, handle) = Box::pin(spawn_test_server_with_ledger(
		Arc::new(SystemClock),
		Arc::new(NoopMailer),
		first,
		"restart",
		operator(),
	))
	.await
	.expect("spawn");
	let root = base_url(addr);
	// Debug builds keep big futures on the stack; box them (ML-DSA keygen
	// needs most of a test thread's stack too).
	let mut v = Box::pin(open_game(&client, &root, "durable", &a, &b)).await;
	for _ in 0..3 {
		v = accept(&client, &root, &play_first(&v, &a, &b)).await;
	}
	handle.abort();
	let _ = handle.await;

	let second = Box::pin(apa_kan_ledger::connect(&url)).await.expect("reopen");
	let (addr, handle) = Box::pin(spawn_test_server_with_ledger(
		Arc::new(SystemClock),
		Arc::new(NoopMailer),
		second,
		"restart",
		operator(),
	))
	.await
	.expect("respawn");
	let root = base_url(addr);
	let after: HostedGameView = client
		.get(format!("{root}/v1/games/durable"))
		.send()
		.await
		.expect("get")
		.json()
		.await
		.expect("view");
	assert_eq!(after, v);
	accept(&client, &root, &play_first(&after, &a, &b)).await;
	handle.abort();
	let _ = std::fs::remove_dir_all(dir);
}

/// Race each round at one ledger cursor, rebase the losing commitment, and
/// verify the committed game uses the exact disclosed indices and order.
#[tokio::test]
#[allow(clippy::unwrap_used)]
async fn signed_draft_reaches_play_and_replays_from_each_snapshot() {
	use apa_kan_core::deck::{find_legal_subset, with_bench_caps, BENCH_SIZE};
	use apa_kan_tx::{bench_commitment, bench_decks, game::replay, live::CommittedTx, GameState};
	use apa_kan_view::DraftRound;
	let (addr, server) =
		spawn_test_server(Arc::new(SystemClock), Arc::new(NoopMailer)).await.unwrap();
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let stream = "game/drafting";
	let chain = chain(&client, &root).await;
	let (a, b) = (signer(11), signer(12));
	let create = a
		.sign(
			&chain,
			stream,
			0,
			GENESIS_PREV,
			TxPayload::GameCreateV3 {
				manual_bench: true,
				seat: 1,
				label: "a".into(),
				seed_commit: seed_commitment(stream, &SALT),
				preview_pk: None,
			},
		)
		.unwrap();
	let mut v = accept(&client, &root, &create).await;
	v = accept(
		&client,
		&root,
		&next(&b, &v, TxPayload::GameJoin { label: "b".into(), preview_pk: None }),
	)
	.await;
	v = accept(&client, &root, &next(&a, &v, TxPayload::GameReveal { salt: hex::encode(SALT) }))
		.await;
	let seed = v.draft.as_ref().unwrap().seed.unwrap();
	let rules = v.rule_set().unwrap();
	assert!(rules.is_pattern());
	let decks = bench_decks(&rules, seed);
	let picks = decks.each_ref().map(|deck| {
		with_bench_caps(&rules, || find_legal_subset(deck, BENCH_SIZE))
			.unwrap()
			.into_iter()
			.rev()
			.map(|j| j as u8)
			.collect::<Vec<_>>()
	});
	for (round, range) in [(DraftRound::Opening, 0..7), (DraftRound::Extend, 7..11)] {
		assert_eq!(v.phase, GamePhase::Drafting);
		assert_eq!(v.draft.as_ref().unwrap().round, round);
		let salt = |i: usize| [range.start as u8 + i as u8 + 1; 32];
		let commitment = |i: usize| TxPayload::GameBenchCommit {
			commitment: bench_commitment(
				stream,
				seed,
				i as u8 + 1,
				round,
				&picks[i][range.clone()],
				&salt(i),
			),
		};
		let reveal = |i: usize| TxPayload::GameBenchReveal {
			indices: picks[i][range.clone()].to_vec(),
			salt: hex::encode(salt(i)),
		};
		let stale = next(&b, &v, commitment(1));
		v = accept(&client, &root, &next(&a, &v, commitment(0))).await;
		assert_eq!(post(&client, &root, &stale).await.status(), 409);
		assert_eq!(post(&client, &root, &next(&a, &v, reveal(0))).await.status(), 422);
		v = accept(&client, &root, &next(&b, &v, commitment(1))).await;
		assert_eq!(v.draft.as_ref().unwrap().picks, [None, None]);
		let mut forged = reveal(1);
		if let TxPayload::GameBenchReveal { indices, .. } = &mut forged {
			indices.swap(0, 1);
		}
		assert_eq!(post(&client, &root, &next(&b, &v, forged)).await.status(), 422);
		v = accept(&client, &root, &next(&b, &v, reveal(1))).await;
		assert_eq!(v.draft.as_ref().unwrap().picks[0], None);
		assert_eq!(post(&client, &root, &next(&b, &v, reveal(1))).await.status(), 422);
		v = accept(&client, &root, &next(&a, &v, reveal(0))).await;
	}
	assert_eq!(v.phase, GamePhase::Playing);
	assert!(v.draft.is_none());
	assert_eq!(v.ledger.seq, 11);
	let game = v.game.as_ref().unwrap().replay().unwrap();
	let setup = game.setup_record().unwrap();
	for i in 0..2 {
		let ids: Vec<_> = setup.pick7[i].iter().chain(&setup.extend[i]).map(|t| t.id).collect();
		assert_eq!(ids, picks[i].iter().map(|&j| decks[i][j as usize].id).collect::<Vec<_>>());
	}
	v = accept(&client, &root, &play_first(&v, &a, &b)).await;
	assert_eq!(v.game.as_ref().unwrap().seq, 1);
	let log: Vec<CommittedTx> = client
		.get(format!("{root}/v1/games/drafting/txs"))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	let txs = log.into_iter().map(|e| e.tx).collect::<Vec<_>>();
	let mut state = replay(&chain, &txs[..1]).unwrap().unwrap();
	for tx in &txs[1..] {
		state =
			GameState::apply_after_view(&state.view(), state.game.as_ref(), tx, &tx.id().unwrap())
				.unwrap();
	}
	assert_eq!(state.view(), v);
	assert_eq!(replay(&chain, &txs).unwrap().unwrap().view(), v);
	server.abort();
}
