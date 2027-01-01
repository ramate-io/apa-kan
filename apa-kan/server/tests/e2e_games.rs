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
	signed_draft(false, false, false).await;
}

#[tokio::test]
async fn personal_draft_reaches_play_and_replays_from_each_snapshot() {
	signed_draft(true, false, false).await;
}

#[allow(clippy::unwrap_used)]
#[tokio::test]
async fn ranked_draft_flags_and_settles_once() {
	signed_draft(true, true, false).await;
}
#[tokio::test]
async fn ranked_resign_remains_final_after_both_clocks_expire() {
	signed_draft(true, true, true).await;
}
#[allow(clippy::unwrap_used)]
async fn signed_draft(personal: bool, ranked: bool, resign: bool) {
	use apa_kan_core::deck::{find_legal_subset, with_bench_caps, BENCH_SIZE};
	use apa_kan_tx::{bench_commitment, bench_decks, game::replay, live::CommittedTx, GameState};
	use apa_kan_view::DraftRound;
	let clock = Arc::new(apa_kan_store::FakeClock::new(1700000000));
	let (addr, server) = spawn_test_server(clock.clone(), Arc::new(NoopMailer)).await.unwrap();
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let stream = if ranked {
		"game/rank-v1-2-1700000000000-aaaaaaaaaaaaaaaaaaaaaaaa"
	} else {
		"game/drafting"
	};
	let id = &stream[5..];
	let chain = chain(&client, &root).await;
	let (a, b) = (signer(11), signer(12));
	let create = a
		.sign(
			&chain,
			stream,
			0,
			GENESIS_PREV,
			if ranked {
				TxPayload::GameCreateOwnedV2 {
					owned: vec![],
					seat: 1,
					label: String::new(),
					seed_commit: seed_commitment(stream, &SALT),
					preview_pk: None,
				}
			} else if personal {
				TxPayload::GameCreateStarterV1 {
					seat: 1,
					label: "a".into(),
					seed_commit: seed_commitment(stream, &SALT),
					preview_pk: None,
				}
			} else {
				TxPayload::GameCreateV3 {
					manual_bench: true,
					seat: 1,
					label: "a".into(),
					seed_commit: seed_commitment(stream, &SALT),
					preview_pk: None,
				}
			},
		)
		.unwrap();
	let mut v = if ranked {
		let queue = format!("{root}/v1/matchmaking");
		for k in [&a, &b] {
			let registration = k
				.sign(
					&chain,
					&account_stream(&k.account()),
					0,
					GENESIS_PREV,
					TxPayload::AccountRegister { label: String::new() },
				)
				.unwrap();
			assert_eq!(post(&client, &root, &registration).await.status(), 200);
		}
		let request = |prefix: &str, cancel: bool| {
			let stream = format!("game/rank-v1-{prefix}-1700000000000-bbbbbbbbbbbbbbbbbbbbbbbb");
			b.sign(
				&chain,
				&stream,
				0,
				GENESIS_PREV,
				if cancel {
					TxPayload::GameCancel
				} else {
					TxPayload::GameCreateOwnedV2 {
						owned: vec![],
						seat: 1,
						label: String::new(),
						preview_pk: None,
						seed_commit: seed_commitment(&stream, &SALT),
					}
				},
			)
			.unwrap()
		};
		let send = |tx: &SignedTx| client.post(&queue).json(tx).send();
		let json = |r: reqwest::Response| async move {
			assert_eq!(r.status(), 200, "{:?}", r.text().await);
			r.json::<serde_json::Value>().await.unwrap()
		};
		assert_eq!(json(send(&request("5", false)).await.unwrap()).await["waiting"], true);
		assert_eq!(send(&request("2", false)).await.unwrap().status(), 409);
		assert_eq!(json(send(&request("5", true)).await.unwrap()).await["waiting"], false);
		assert_eq!(json(send(&request("5", false)).await.unwrap()).await["waiting"], false);
		assert_eq!(post(&client, &root, &create).await.status(), 403);
		let offer = request("2", false);
		assert_eq!(json(send(&offer).await.unwrap()).await["waiting"], true);
		assert_eq!(json(send(&create).await.unwrap()).await["game"], id);
		let guest = json(send(&offer).await.unwrap()).await;
		assert_eq!(guest["game"], id);
		assert_eq!(guest["owned"], serde_json::json!([]));
		let view: HostedGameView = client
			.get(format!("{root}/v1/games/{id}"))
			.send()
			.await
			.unwrap()
			.json()
			.await
			.unwrap();
		let intruder = next(
			&signer(123),
			&view,
			TxPayload::GameJoin { label: String::new(), preview_pk: None },
		);
		assert_eq!(post(&client, &root, &intruder).await.status(), 403);
		let bypass =
			next(&b, &view, TxPayload::GameJoin { label: String::new(), preview_pk: None });
		assert_eq!(post(&client, &root, &bypass).await.status(), 403);
		assert_eq!(
			post(&client, &root, &next(&a, &view, TxPayload::GameCancel)).await.status(),
			403
		);
		view
	} else {
		accept(&client, &root, &create).await
	};
	v = accept(
		&client,
		&root,
		&next(
			&b,
			&v,
			if ranked {
				TxPayload::GameJoinOwnedV1 { label: String::new(), preview_pk: None, owned: vec![] }
			} else {
				TxPayload::GameJoin { label: "b".into(), preview_pk: None }
			},
		),
	)
	.await;
	if ranked {
		// A guest cannot claim the creator failed to reveal immediately on joining.
		assert_eq!(post(&client, &root, &next(&b, &v, TxPayload::GameCancel)).await.status(), 403);
	}
	v = accept(&client, &root, &next(&a, &v, TxPayload::GameReveal { salt: hex::encode(SALT) }))
		.await;
	let seed = v.draft.as_ref().unwrap().seed.unwrap();
	let rules = v.rule_set().unwrap();
	assert!(rules.is_pattern());
	let decks = if personal {
		assert_eq!(
			v.v,
			if ranked {
				apa_kan_view::J7_OWNED_GAME_SCHEMA
			} else {
				apa_kan_view::STARTER_GAME_SCHEMA
			}
		);
		let seeds = [&a, &b].map(|key| apa_kan_tx::starter_seed(key.account()));
		apa_kan_tx::starter_decks(&rules, seeds)
	} else {
		bench_decks(&rules, seed)
	};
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
	let first = v.game.as_ref().unwrap().to_move;
	clock.advance_secs(7);
	v = accept(&client, &root, &play_first(&v, &a, &b)).await;
	if ranked {
		let url = format!("{root}/v1/matchmaking/{id}");
		let before: serde_json::Value =
			client.get(&url).send().await.unwrap().json().await.unwrap();
		assert_eq!(before["ms"][usize::from(first - 1)], 114000);
		if resign {
			let tx = next(to_move(&v, &a, &b), &v, TxPayload::GameResign);
			v = accept(&client, &root, &tx).await;
			assert_eq!(post(&client, &root, &tx).await.status(), 409);
		}
		clock.advance_secs(120);
		let (left, right) = tokio::join!(client.get(&url).send(), client.get(&url).send());
		assert_eq!(left.unwrap().status(), 200);
		assert_eq!(right.unwrap().status(), 200);
		for _ in 0..2 {
			let score: serde_json::Value =
				client.get(&url).send().await.unwrap().json().await.unwrap();
			assert_eq!(score["winner"], first);
			assert_eq!(score["outcome"], if resign { "resign" } else { "timeout" });
			assert_eq!(score["active"], serde_json::Value::Null);
		}
		if !resign {
			assert_eq!(post(&client, &root, &play_first(&v, &a, &b)).await.status(), 409);
		}
		for (i, k) in [&a, &b].iter().enumerate() {
			let profile: serde_json::Value = client
				.get(format!("{root}/v1/accounts/{}", k.account().to_hex()))
				.send()
				.await
				.unwrap()
				.json()
				.await
				.unwrap();
			assert_eq!(
				profile["elo_milli"],
				if i + 1 == first as usize { 1516000 } else { 1484000 }
			);
		}
	}
	assert_eq!(v.game.as_ref().unwrap().seq, 1);
	let log: Vec<CommittedTx> = client
		.get(format!("{root}/v1/games/{id}/txs"))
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

/// An illegal transaction must fail for the same reason at admission and
/// during independent replay, without advancing the public or durable head.
#[allow(clippy::unwrap_used)]
async fn assert_illegal(
	client: &reqwest::Client,
	root: &str,
	v: &HostedGameView,
	tx: SignedTx,
	reason: &str,
) {
	use apa_kan_tx::{game::replay, live::CommittedTx, TxError};
	let response = post(client, root, &tx).await;
	assert_eq!(response.status(), 422);
	let expected = TxError::Illegal { reason: reason.into() };
	assert_eq!(response.json::<TxError>().await.unwrap(), expected);
	let url = format!("{root}/v1/games/{}", v.id);
	let current: HostedGameView = client.get(&url).send().await.unwrap().json().await.unwrap();
	assert_eq!(&current, v);
	let log: Vec<CommittedTx> =
		client.get(format!("{url}/txs")).send().await.unwrap().json().await.unwrap();
	assert_eq!(log.len() as u64, v.ledger.seq);
	assert_eq!(log.last().unwrap().hash, v.ledger.head);
	let mut txs: Vec<_> = log.into_iter().map(|e| e.tx).collect();
	assert_eq!(replay(&v.ledger.chain, &txs).unwrap().unwrap().view(), *v);
	txs.push(tx);
	assert_eq!(replay(&v.ledger.chain, &txs).unwrap_err(), expected);
}

#[tokio::test]
#[allow(clippy::unwrap_used)]
async fn signed_extensions_enforce_emblem_costs_and_reject_a_suicidal_add() {
	use apa_kan_core::deck::{bench_cost, ring_sum};
	use apa_kan_tx::{bench_commitment, bench_decks};
	use apa_kan_view::{
		ActionWire,
		DraftRound::{Extend, Opening},
	};

	// Two independent histories of the same generated deal. The last pick
	// is a free Rosette or a Blocker. Both benches meet the physical caps.
	let stream = "game/t1";
	let client = reqwest::Client::new();
	let players = [signer(1), signer(2)];
	let seven = [3, 21, 13, 0, 16, 8, 5];
	let legal = [1, 22, 26, 24];
	let over = [1, 22, 7, 14];
	for last in [legal, over] {
		let (addr, server) = Box::pin(spawn_test_server_with_ledger(
			Arc::new(SystemClock),
			Arc::new(NoopMailer),
			Arc::new(apa_kan_ledger::memory::MemoryLedger::default()),
			"test",
			signer(3),
		))
		.await
		.unwrap();
		let root = base_url(addr);
		let create = players[0]
			.sign(
				"test",
				stream,
				0,
				GENESIS_PREV,
				TxPayload::GameCreateV3 {
					manual_bench: true,
					seat: 1,
					label: "ana".into(),
					seed_commit: seed_commitment(stream, &[5; 32]),
					preview_pk: None,
				},
			)
			.unwrap();
		let mut v = accept(&client, &root, &create).await;
		for (i, payload) in [
			(1, TxPayload::GameJoin { label: "85".into(), preview_pk: None }),
			(0, TxPayload::GameReveal { salt: hex::encode([5; 32]) }),
		] {
			v = accept(&client, &root, &next(&players[i], &v, payload)).await;
		}
		let seed = v.draft.as_ref().unwrap().seed.unwrap();
		assert_eq!(seed, 5613523503267041632);
		let deck = &bench_decks(&v.rule_set().unwrap(), seed)[0];
		let tiles: Vec<_> = seven.iter().chain(&last).map(|&j| deck[j as usize]).collect();
		let counts = (ring_sum(&tiles), bench_cost(&tiles));
		assert_eq!(counts, if last == legal { (18, 17) } else { (17, 18) });
		for (round, ids) in [(Opening, &seven[..]), (Extend, &last[..])] {
			let salt = |i: usize| [i as u8 + ids.len() as u8; 32];
			for (i, who) in players.iter().enumerate() {
				let commitment = bench_commitment(stream, seed, i as u8 + 1, round, ids, &salt(i));
				v = accept(
					&client,
					&root,
					&next(who, &v, TxPayload::GameBenchCommit { commitment }),
				)
				.await;
			}
			for (i, who) in players.iter().enumerate() {
				let tx = next(
					who,
					&v,
					TxPayload::GameBenchReveal {
						indices: ids.to_vec(),
						salt: hex::encode(salt(i)),
					},
				);
				if round == Extend && last == over {
					assert_illegal(&client, &root, &v, tx, "cost 18/17").await;
					break;
				}
				v = accept(&client, &root, &tx).await;
			}
		}
		if last == legal {
			let game = v.game.as_ref().unwrap();
			let stats = game.record.setup.draft.unwrap().p1;
			assert_eq!((stats.ring_sum, stats.cost), counts);
			for node in [17, 5, 18, 6, 19, 7] {
				let action = ActionWire::Add { bench_index: 0, node };
				let tx =
					next(to_move(&v, &players[0], &players[1]), &v, TxPayload::GameMove { action });
				v = accept(&client, &root, &tx).await;
			}
			let game = v.game.as_ref().unwrap();
			let action = ActionWire::Add { bench_index: 2, node: 20 };
			assert!(game.replay().unwrap().add_is_banned_suicide(2, 20));
			assert!(!game.legal.contains(&action));
			let tx = next(&players[0], &v, TxPayload::GameMove { action });
			assert_illegal(
				&client,
				&root,
				&v,
				tx,
				"ADD would lose the added tile without an enemy casualty",
			)
			.await;
		}
		server.abort();
	}
}
