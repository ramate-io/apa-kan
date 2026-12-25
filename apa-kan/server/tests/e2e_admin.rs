#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use apa_kan_account::auth::{AuthChallengePayload, AuthChallengeResponse};
use apa_kan_account::crypto::{generate_keypair, sign_bytes, Seed};
use apa_kan_server::mailer::NoopMailer;
use apa_kan_server::testutil::{base_url, spawn_test_server};
use apa_kan_server::{admin, testutil, AppState};
use apa_kan_store::{pass::ROLE_ADMIN, sqlite::SqliteStore, FakeClock};
use apa_kan_tx::admin::Privilege;
use apa_kan_tx::{
	account_stream, game_stream, seed_commitment, SignedTx, TxPayload, TxSigner, GENESIS_PREV,
	ROLES_STREAM,
};
use serde_json::{json, Value};

const NOW: i64 = 1_700_000_000;

// Keep large ML-DSA signing keys out of the multi-account test futures.
fn signer(seed: [u8; 32]) -> Box<TxSigner> {
	Box::new(TxSigner::from_seed(&Seed::from_bytes(seed)))
}

async fn register(client: &reqwest::Client, root: &str, seed: [u8; 32]) -> Box<TxSigner> {
	let signer = signer(seed);
	let account_id = signer.account().to_hex();
	let info = ok(client.get(format!("{root}/v1/ledger"))).await;
	let tx = signer
		.sign(
			info["chain"].as_str().unwrap(),
			&format!("account/{account_id}"),
			0,
			GENESIS_PREV,
			TxPayload::AccountRegister { label: "admin".into() },
		)
		.unwrap();
	let res = client.post(format!("{root}/v1/tx")).json(&tx).send().await.unwrap();
	assert!(res.status().is_success(), "register: {}", res.status());
	signer
}

async fn session(
	client: &reqwest::Client,
	root: &str,
	account: &TxSigner,
	seed: [u8; 32],
) -> Value {
	let account_id = account.account().to_hex();
	let (sk, vk) = generate_keypair(&Seed::from_bytes(seed));
	let challenge = ok(client.post(format!("{root}/v1/auth/challenge")).json(&json!({
		"account_id": account_id,
		"vk_hex": hex::encode(&vk.0),
	})))
	.await;
	let payload: AuthChallengePayload =
		serde_json::from_value(challenge["payload"].clone()).unwrap();
	let id = payload.message_id().unwrap();
	let response = AuthChallengeResponse { payload, signature: sign_bytes(&sk, &id) };
	let session = ok(client.post(format!("{root}/v1/auth/session")).json(&response)).await;
	assert_eq!(session["is_admin"], session["access"]["admin"]);
	assert_eq!(session["account_id"], account_id);
	session
}

async fn login(
	client: &reqwest::Client,
	root: &str,
	account: &TxSigner,
	seed: [u8; 32],
	admin: bool,
) -> String {
	let session = session(client, root, account, seed).await;
	assert_eq!(session["is_admin"], admin);
	session["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn e2e_admin_catalog_publish_and_tile_filters() {
	let clock = Arc::new(FakeClock::new(NOW));
	let (addr, handle) = spawn_test_server(clock, Arc::new(NoopMailer)).await.expect("spawn");
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let account = register(&client, &root, [42; 32]).await;
	let token = login(&client, &root, &account, [42; 32], true).await;

	let auth =
		|req: reqwest::RequestBuilder| req.header("Authorization", format!("Bearer {token}"));

	let vocab: serde_json::Value = auth(client.get(format!("{root}/v1/admin/vocabulary")))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert!(vocab.as_array().unwrap().iter().any(|v| v["key"] == "color.teal"));

	let chars: serde_json::Value = auth(client.get(format!("{root}/v1/admin/characters")))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert!(chars.as_array().unwrap().len() >= 26);

	let created = auth(client.post(format!("{root}/v1/admin/characters")))
		.json(&serde_json::json!({ "character_id": "newface", "display_name": "New Face" }))
		.send()
		.await
		.unwrap();
	assert_eq!(created.status(), 200);

	let embed = auth(client.put(format!("{root}/v1/admin/characters/newface/embedding")))
		.json(&serde_json::json!({
			"row": { "id": "newface", "color": { "maroon": -1.5 }, "type": { "zag": 1.2 } }
		}))
		.send()
		.await
		.unwrap();
	assert_eq!(embed.status(), 200);

	let zero = auth(client.put(format!("{root}/v1/admin/characters/newface/embedding")))
		.json(&serde_json::json!({ "row": { "id": "newface" } }))
		.send()
		.await
		.unwrap();
	assert_eq!(zero.status(), 400);

	let pass_before: serde_json::Value = auth(client.get(format!("{root}/v1/admin/pass")))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert_eq!(pass_before["published_version"], 1);
	assert_eq!(pass_before["draft_version"], 2);

	let published =
		auth(client.post(format!("{root}/v1/admin/pass/publish"))).send().await.unwrap();
	assert_eq!(published.status(), 200);
	let pass_after: serde_json::Value = published.json().await.unwrap();
	assert_eq!(pass_after["published_version"], 2);

	let preview: serde_json::Value = auth(client.post(format!("{root}/v1/admin/preview")))
		.json(&serde_json::json!({
			"row": { "id": "preview", "color": { "teal": 2.0 } },
			"k": 5
		}))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert!(!preview.as_array().unwrap().is_empty());

	let tiles: serde_json::Value = auth(client.get(format!("{root}/v1/admin/tiles")))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	let tiles = tiles.as_array().unwrap();
	assert!(!tiles.is_empty());
	assert!(tiles[0].get("core").is_none());
	let page: Vec<serde_json::Value> = auth(
		client
			.get(format!("{root}/v1/admin/tiles?preview=true&limit=2&offset=1&newest_first=true")),
	)
	.send()
	.await
	.unwrap()
	.json()
	.await
	.unwrap();
	assert_eq!(page.len(), 2);
	assert_eq!(page[0]["instance_id"], tiles[tiles.len() - 2]["instance_id"]);
	assert_eq!(page[1]["instance_id"], tiles[tiles.len() - 3]["instance_id"]);
	assert_eq!(page[0]["core"]["core_tile_id"], page[0]["core_tile_id"]);
	assert!(!page[0]["core"]["rings"].as_array().unwrap().is_empty());

	let character = tiles[0]["character_id"].as_str().unwrap();
	let filtered: serde_json::Value =
		auth(client.get(format!("{root}/v1/admin/tiles?character={character}")))
			.send()
			.await
			.unwrap()
			.json()
			.await
			.unwrap();
	assert!(filtered.as_array().unwrap().iter().all(|t| t["character_id"] == character));

	handle.abort();
}

#[tokio::test]
async fn existing_session_stops_when_its_key_is_revoked() {
	let (addr, handle) = spawn_test_server(Arc::new(FakeClock::new(NOW)), Arc::new(NoopMailer))
		.await
		.unwrap();
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let signer = register(&client, &root, [42; 32]).await;
	let token = login(&client, &root, &signer, [42; 32], true).await;
	let account = signer.account().to_hex();
	let admin = || client.get(format!("{root}/v1/admin/vocabulary")).bearer_auth(&token);
	let original = TxSigner::from_seed(&Seed::from_bytes([42; 32]));
	let second = TxSigner::for_account(&Seed::from_bytes([43; 32]), original.account());
	for revoke in [false, true] {
		let view: apa_kan_view::AccountView = client
			.get(format!("{root}/v1/accounts/{account}"))
			.send()
			.await
			.unwrap()
			.json()
			.await
			.unwrap();
		let head = view.ledger;
		let payload = if revoke {
			TxPayload::AccountRevokeKey { vk: original.verifying_key().clone() }
		} else {
			TxPayload::AccountLinkKey {
				vk: second.verifying_key().clone(),
				label: "phone".into(),
				proof: second.link_proof(&head.chain, &original.account()),
			}
		};
		let tx = original
			.sign(&head.chain, &format!("account/{account}"), head.seq, &head.head, payload)
			.unwrap();
		let res = client.post(format!("{root}/v1/tx")).json(&tx).send().await.unwrap();
		assert!(res.status().is_success());
		assert_eq!(admin().send().await.unwrap().status().as_u16(), if revoke { 401 } else { 200 });
	}
	handle.abort();
}

fn change(signer: &TxSigner, head: &Value, payload: TxPayload) -> SignedTx {
	signer
		.sign(
			head["chain"].as_str().unwrap(),
			ROLES_STREAM,
			head["seq"].as_u64().unwrap(),
			head["head"].as_str().unwrap(),
			payload,
		)
		.unwrap()
}

fn grant(
	to: &TxSigner,
	privilege: Privilege,
	parent: &str,
	character: Option<&str>,
	delegable: bool,
	expires_at: Option<i64>,
) -> TxPayload {
	TxPayload::GrantPrivilege {
		account: to.account(),
		privilege,
		parent: Some(parent.to_owned()),
		character: character.map(str::to_owned),
		delegable,
		expires_at,
		at_unix: NOW,
	}
}

async fn ok(req: reqwest::RequestBuilder) -> Value {
	let res = req.send().await.unwrap();
	assert_eq!(res.status(), 200, "{}", res.text().await.unwrap());
	res.json().await.unwrap()
}

async fn status(req: reqwest::RequestBuilder, expected: u16) {
	let res = req.send().await.unwrap();
	assert_eq!(res.status(), expected, "{}", res.text().await.unwrap());
}

#[tokio::test]
async fn delegated_character_edits_expiry_revocation_and_play() {
	let clock = Arc::new(FakeClock::new(NOW));
	let (addr, handle) = spawn_test_server(clock.clone(), Arc::new(NoopMailer)).await.unwrap();
	let root = base_url(addr);
	let client = reqwest::Client::new();
	let admin = register(&client, &root, [1; 32]).await;
	let curator = register(&client, &root, [2; 32]).await;
	let editor = register(&client, &root, [3; 32]).await;
	let a = login(&client, &root, &admin, [1; 32], true).await;
	let c = login(&client, &root, &curator, [2; 32], false).await;
	let e = login(&client, &root, &editor, [3; 32], false).await;
	let get =
		|path: &str, token: &str| client.get(format!("{root}/v1/admin/{path}")).bearer_auth(token);
	let post = |tx: &SignedTx| client.post(format!("{root}/v1/tx")).json(tx);
	let me = || client.get(format!("{root}/v1/auth/me")).bearer_auth(&e);
	let create = |token: &str| {
		client
			.post(format!("{root}/v1/admin/characters"))
			.bearer_auth(token)
			.json(&json!({"character_id":"delta","display_name":"Delta"}))
	};
	let edit = |id: &str| {
		client
			.put(format!("{root}/v1/admin/characters/{id}"))
			.bearer_auth(&e)
			.json(&json!({"character_id":id,"display_name":"Edited"}))
	};
	let publish = || client.post(format!("{root}/v1/admin/pass/publish")).bearer_auth(&e);
	status(get("characters", &e), 403).await;
	status(get("access", &e), 403).await;
	status(get("access?account=xyz", &a), 400).await;
	status(get(&format!("access?account={}", "00".repeat(32)), &a), 404).await;
	let head = ok(get(&format!("access?account={}", editor.account()), &a)).await;
	assert_eq!(head["lookup"], editor.account().to_hex());
	assert_eq!(head["seq"], 1);
	assert_eq!(head["now"], NOW);
	assert_eq!(head["grants"][0]["id"], head["head"]);
	assert!(!head.to_string().contains("signer_vk"));
	let parent = head["head"].as_str().unwrap();
	let missing = signer([99; 32]);
	for invalid in [
		grant(&missing, Privilege::Auditor, parent, None, false, None),
		grant(&editor, Privilege::CharacterEditor, parent, Some("absent"), false, None),
	] {
		status(post(&change(&admin, &head, invalid)), 404).await;
	}
	let curator_grant = change(
		&admin,
		&head,
		grant(&curator, Privilege::CharacterCurator, parent, None, true, None),
	);
	ok(post(&curator_grant)).await;
	status(post(&curator_grant), 409).await;
	ok(create(&c)).await;
	status(get("roles", &c), 403).await;
	status(get("packs", &c), 403).await;
	let head2 = ok(get("access", &c)).await;
	assert_eq!(head2["grants"].as_array().unwrap().len(), 1);
	let curator_id = curator_grant.id_hex().unwrap();
	assert_eq!(head2["access"]["parents"], json!([curator_id]));
	let escalated = change(
		&curator,
		&head2,
		grant(&editor, Privilege::Publisher, &curator_id, None, false, None),
	);
	status(post(&escalated), 403).await;
	let legacy = change(
		&curator,
		&head2,
		TxPayload::AdminGrantRole { account: editor.account(), role: ROLE_ADMIN.to_owned() },
	);
	status(post(&legacy), 403).await;
	let restricted = change(
		&curator,
		&head2,
		grant(&editor, Privilege::CharacterEditor, &curator_id, Some("delta"), false, None),
	);
	ok(post(&restricted)).await;
	assert_eq!(ok(get("access", &c)).await["grants"].as_array().unwrap().len(), 2);
	assert_eq!(ok(me()).await["access"]["edit"], json!(["delta"]));
	ok(edit("delta")).await;
	ok(client
		.put(format!("{root}/v1/admin/characters/delta/embedding"))
		.bearer_auth(&e)
		.json(&json!({"row":{"id":"delta","color":{"teal":2}}})))
	.await;
	let chars = ok(get("characters", &e)).await;
	let other = chars
		.as_array()
		.unwrap()
		.iter()
		.find(|row| row["character_id"] != "delta")
		.unwrap()["character_id"]
		.as_str()
		.unwrap();
	status(edit(other), 403).await;
	status(create(&e), 403).await;
	status(
		client
			.put(format!("{root}/v1/admin/characters/{other}/embedding"))
			.bearer_auth(&e)
			.json(&json!({"row":{"id":"delta","color":{"teal":2}}})),
		403,
	)
	.await;
	status(get("tiles", &e), 403).await;
	status(publish(), 403).await;
	status(get("access", &e), 403).await;
	let head3 = ok(get("access", &a)).await;
	let another = change(
		&editor,
		&head3,
		grant(
			&admin,
			Privilege::CharacterEditor,
			&restricted.id_hex().unwrap(),
			Some("delta"),
			false,
			None,
		),
	);
	status(post(&another), 403).await;

	// Independent grants survive revoking an ancestor. All checks below use
	// tokens issued before the first grant.
	for privilege in [Privilege::Auditor, Privilege::Publisher] {
		let current = ok(get("access", &a)).await;
		let tx = change(
			&admin,
			&current,
			grant(&editor, privilege, parent, None, false, Some(NOW + 60)),
		);
		ok(post(&tx)).await;
		if privilege == Privilege::Auditor {
			ok(get("tiles", &e)).await;
			status(publish(), 403).await;
		}
	}
	let current = ok(get("access", &a)).await;
	let revoke =
		change(&admin, &current, TxPayload::RevokePrivilege { grant_id: curator_id, at_unix: NOW });
	ok(post(&revoke)).await;
	status(edit("delta"), 403).await;
	status(get("access", &c), 403).await;
	ok(get("tiles", &e)).await;
	ok(publish()).await;
	status(get("packs", &e), 403).await;
	status(
		client
			.post(format!("{root}/v1/admin/packs/small/publish"))
			.bearer_auth(&e)
			.json(&json!({"expected":1,"revision":1})),
		403,
	)
	.await;
	clock.advance_secs(60);
	status(get("characters", &e), 403).await;
	status(publish(), 403).await;
	assert_eq!(ok(me()).await["access"]["elevated"], false);
	let stream = game_stream("ordinary");
	let play = editor
		.sign(
			head["chain"].as_str().unwrap(),
			&stream,
			0,
			GENESIS_PREV,
			TxPayload::GameCreateV3 {
				manual_bench: false,
				seat: 1,
				label: "player".into(),
				seed_commit: seed_commitment(&stream, &[1; 32]),
				preview_pk: None,
			},
		)
		.unwrap();
	ok(post(&play)).await;
	handle.abort();
}

#[tokio::test]
async fn legacy_and_pinned_admins_migrate_once_and_revoked_keys_lose_sessions() {
	let store = Arc::new(SqliteStore::connect_in_memory().await.unwrap());
	let mut state = AppState::new(store, Arc::new(FakeClock::new(NOW)), Arc::new(NoopMailer));
	let pinned = signer([4; 32]);
	state.bootstrap_admin = Some(pinned.account().to_hex());
	state.allow_first_admin = true;
	admin::seed_if_needed(&state).await.unwrap();
	let (addr, handle) = testutil::serve(state.clone()).await.unwrap();
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let player = register(&client, &root, [5; 32]).await;
	login(&client, &root, &player, [5; 32], false).await;
	assert!(state.accounts.roles().await.unwrap().is_none());
	let former = register(&client, &root, [6; 32]).await;
	state.store.grant_role(&former.account(), ROLE_ADMIN, NOW - 100).await.unwrap();
	let old = login(&client, &root, &former, [6; 32], true).await;
	register(&client, &root, [4; 32]).await;
	let pinned_token = login(&client, &root, &pinned, [4; 32], true).await;
	let access = |token: &str| client.get(format!("{root}/v1/admin/access")).bearer_auth(token);
	let post = |tx: &SignedTx| client.post(format!("{root}/v1/tx")).json(tx);
	let head = ok(access(&pinned_token)).await;
	assert_eq!(head["seq"], 2);
	let grants = head["grants"].as_array().unwrap();
	assert!(grants
		.iter()
		.all(|g| g["grantor"] == state.accounts.operator_hex().unwrap() && g["delegable"] == true));
	let former_grant = grants.iter().find(|g| g["account"] == former.account().to_hex()).unwrap();
	let revoke = change(
		&pinned,
		&head,
		TxPayload::RevokePrivilege {
			grant_id: former_grant["id"].as_str().unwrap().to_owned(),
			at_unix: NOW,
		},
	);
	ok(post(&revoke)).await;
	status(access(&old), 403).await;
	status(client.get(format!("{root}/v1/admin/packs")).bearer_auth(&old), 403).await;
	state.accounts.clear_cache().await;
	login(&client, &root, &former, [6; 32], false).await;
	assert_eq!(ok(access(&pinned_token)).await["seq"], 3);

	let chain = state.accounts.chain();
	let account = pinned.account();
	let phone = Box::new(TxSigner::for_account(&Seed::from_bytes([7; 32]), account));
	let stream = account_stream(&account);
	let next = |payload, prev: &Value| {
		pinned
			.sign(
				chain,
				&stream,
				prev["seq"].as_u64().unwrap(),
				prev["head"].as_str().unwrap(),
				payload,
			)
			.unwrap()
	};
	let profile = ok(client.get(format!("{root}/v1/accounts/{account}"))).await;
	let link = next(
		TxPayload::AccountLinkKey {
			vk: phone.verifying_key().clone(),
			label: "phone".into(),
			proof: phone.link_proof(chain, &account),
		},
		&profile["ledger"],
	);
	let linked = ok(post(&link)).await;
	let token = login(&client, &root, &phone, [7; 32], true).await;
	ok(access(&token)).await;
	let revoke = next(
		TxPayload::AccountRevokeKey { vk: phone.verifying_key().clone() },
		&linked["view"]["ledger"],
	);
	ok(post(&revoke)).await;
	status(access(&token), 401).await;
	status(client.get(format!("{root}/v1/admin/packs")).bearer_auth(&token), 401).await;
	status(client.get(format!("{root}/v1/auth/me")).bearer_auth(&token), 401).await;
	status(client.post(format!("{root}/v1/admin/pass/publish")).bearer_auth(&token), 401).await;
	let current = ok(access(&pinned_token)).await;
	let stale = change(
		&phone,
		&current,
		grant(&player, Privilege::Auditor, head["head"].as_str().unwrap(), None, false, None),
	);
	status(post(&stale), 401).await;
	handle.abort();
}

#[tokio::test]
async fn first_login_race_and_operator_recovery() {
	let (addr, handle) = Box::pin(testutil::spawn_test_server_with_ledger(
		Arc::new(FakeClock::new(NOW)),
		Arc::new(NoopMailer),
		Arc::new(apa_kan_ledger::memory::MemoryLedger::default()),
		"test-access",
		*signer([8; 32]),
	))
	.await
	.unwrap();
	let root = base_url(addr);
	let client = reqwest::Client::new();
	let alice = register(&client, &root, [9; 32]).await;
	let bob = register(&client, &root, [10; 32]).await;
	let (a, b) = tokio::join!(
		session(&client, &root, &alice, [9; 32]),
		session(&client, &root, &bob, [10; 32])
	);
	assert_ne!(a["is_admin"], b["is_admin"]);
	let (winner, session) = if a["is_admin"] == true { (&alice, a) } else { (&bob, b) };
	let access = |token: &str| client.get(format!("{root}/v1/admin/access")).bearer_auth(token);
	let post = |tx: &SignedTx| client.post(format!("{root}/v1/tx")).json(tx);
	let token = session["token"].as_str().unwrap();
	let head = ok(access(token)).await;
	assert_eq!(head["seq"], 1);
	let revoke = change(
		winner,
		&head,
		TxPayload::RevokePrivilege {
			grant_id: head["head"].as_str().unwrap().to_owned(),
			at_unix: NOW,
		},
	);
	ok(post(&revoke)).await;
	status(access(token), 403).await;
	login(&client, &root, &alice, [9; 32], false).await;
	login(&client, &root, &bob, [10; 32], false).await;

	// Even with no active administrator, the operator can read the head
	// and issue a new, independent grant signed with its own key.
	let operator = register(&client, &root, [8; 32]).await;
	let op = login(&client, &root, &operator, [8; 32], true).await;
	let head = ok(access(&op)).await;
	assert_eq!(head["access"]["operator"], true);
	assert_eq!(head["seq"], 2);
	let recover = change(
		&operator,
		&head,
		TxPayload::GrantPrivilege {
			account: winner.account(),
			privilege: Privilege::Administrator,
			character: None,
			delegable: true,
			expires_at: None,
			parent: None,
			at_unix: NOW,
		},
	);
	ok(post(&recover)).await;
	assert_eq!(ok(access(token)).await["seq"], 3);
	handle.abort();
}

#[tokio::test]
async fn administrator_packs_are_reviewed_immutable_and_isolated() {
	use apa_kan_server::{payments::Payments, shop_config::Config};
	let store = Arc::new(SqliteStore::connect_in_memory().await.unwrap());
	let mut state = AppState::new(store, Arc::new(FakeClock::new(NOW)), Arc::new(NoopMailer));
	state.bootstrap_admin = None;
	state.allow_first_admin = true;
	state.shop = Arc::new(
		Payments::from_config(Config {
			environment: "ci".into(),
			mode: "mock".into(),
			account: "mock".into(),
			api_key: String::new(),
			webhook_secret: String::new(),
			origin: "http://127.0.0.1:8000".into(),
			api_origin: "http://127.0.0.1:9000".into(),
			enabled: true,
		})
		.await,
	);
	admin::seed_if_needed(&state).await.unwrap();
	let (addr, handle) = testutil::serve(state.clone()).await.unwrap();
	let root = base_url(addr);
	let client = reqwest::Client::new();
	let admin = register(&client, &root, [31; 32]).await;
	let user = register(&client, &root, [32; 32]).await;
	let token = login(&client, &root, &admin, [31; 32], true).await;
	let other = login(&client, &root, &user, [32; 32], false).await;
	let inventory = state.store.list_tiles(&admin.account()).await.unwrap();
	let path = format!("{root}/v1/admin/packs");
	let offers = || client.get(format!("{root}/v1/shop/offers"));
	let get = || client.get(&path).bearer_auth(&token);
	let save = |body: &Value| client.post(&path).bearer_auth(&token).json(body);
	let decide = |action: &str, v: u64, r: u64| {
		client
			.post(format!("{path}/spring/{action}"))
			.bearer_auth(&token)
			.json(&json!({"expected":v,"revision":r}))
	};
	status(client.get(&path), 401).await;
	status(client.get(&path).bearer_auth(&other), 403).await;
	let catalog = ok(get()).await;
	assert_eq!(ok(get()).await, catalog);
	assert_eq!(catalog["mode"], "mock");
	let packs = catalog["packs"].as_array().unwrap();
	assert_eq!(
		packs.iter().map(|p| p["draft"]["cents"].as_u64().unwrap()).collect::<Vec<_>>(),
		[299, 499, 999]
	);
	let tiles = catalog["tiles"].as_array().unwrap();
	let art = tiles.iter().find(|t| t["grant"]["character_id"] != "faceless").unwrap()["grant"]
		["character_id"]
		.as_str()
		.unwrap();
	status(client.get(format!("{root}/v1/shop/art/{art}")), 200).await;
	let item = json!({"core_tile_id":tiles[0]["grant"]["core_tile_id"],"quantity":2});
	let mut draft = json!({"sku":"spring","name":"Spring","description":"Display pack","expected":0,"demo":true,
        "price":"2.999","art":art,"position":0,"items":[item]});
	status(client.post(&path).bearer_auth(&other).json(&draft), 403).await;
	status(save(&draft), 400).await;
	draft["price"] = json!("7.01");
	for bad in [json!([item, item]), json!([{"core_tile_id":"unknown","quantity":1}])] {
		let mut invalid = draft.clone();
		invalid["items"] = bad;
		status(save(&invalid), 400).await;
	}
	let first = ok(save(&draft)).await;
	assert_eq!(ok(save(&draft)).await, first);
	assert_eq!(first["draft"]["cents"], 701);
	assert_eq!(ok(offers()).await["offers"], json!([]));
	assert_eq!(ok(decide("publish", 1, 1)).await["version"], 3);
	status(decide("publish", 1, 1), 409).await;
	let visible = ok(offers()).await;
	assert_eq!(visible["offers"][0], first["draft"]);
	assert!(!visible.to_string().contains("price_"));
	draft["price"] = json!("9.99");
	draft["items"][0]["quantity"] = json!(3);
	status(save(&draft), 409).await;
	draft["expected"] = json!(3);
	let second = ok(save(&draft)).await;
	assert_eq!(second["draft"]["revision"], 2);
	assert_eq!(visible, ok(offers()).await);
	status(decide("publish", 4, 1), 409).await;
	let published = ok(decide("publish", 4, 2)).await;
	assert_eq!(published["active"], second["draft"]);
	assert_eq!(ok(offers()).await["offers"][0]["cents"], 999);
	let retired = ok(decide("retire", 6, 2)).await;
	assert_eq!(retired["history"][0]["offer"], first["draft"]);
	assert_eq!(retired["history"][6]["actor"], admin.account().to_hex());
	assert_eq!(ok(offers()).await["offers"], json!([]));
	status(decide("publish", 7, 2), 409).await;
	// Only the server supplies the eligible pool. A stale or fixed-only
	// buyer must not get a Checkout Session for this revision.
	draft["expected"] = json!(7);
	draft["draw_count"] = json!(3);
	status(save(&draft), 400).await;
	draft["items"] = json!([]);
	for bad in [json!(0), json!(28)] {
		draft["draw_count"] = bad;
		status(save(&draft), 400).await;
	}
	draft["draw_count"] = json!(16);
	let mut forged = draft.clone();
	forged["pool"] = json!([tiles[0]]);
	status(save(&forged), 422).await;
	let random = ok(save(&draft)).await;
	assert_eq!(random["draft"]["pool"], catalog["tiles"]);
	assert_eq!(random["draft"]["items"], json!([]));
	assert_eq!(ok(decide("publish", 8, 3)).await["active"], random["draft"]);
	let mut purchase = json!({"sku":"spring","revision":3,"intent":"randomized_purchase_1"});
	let buy = |body: &Value| {
		client.post(format!("{root}/v1/shop/checkout")).bearer_auth(&other).json(body)
	};
	status(buy(&purchase), 409).await;
	purchase["draw_count"] = json!(15);
	status(buy(&purchase), 409).await;
	purchase["draw_count"] = json!(16);
	let pending = ok(buy(&purchase)).await;
	assert_eq!(pending["offer"], random["draft"]);
	assert_eq!(pending["instances"], json!([]));
	assert!(pending.get("drawn").is_none());
	assert_eq!(ok(decide("retire", 10, 3)).await["status"], "retired");
	let id = pending["id"].as_str().unwrap();
	let pay = reqwest::Client::builder()
		.redirect(reqwest::redirect::Policy::none())
		.build()
		.unwrap();
	// The first submission consumes the mock capability.
	for code in [303, 403] {
		status(
			pay.post(format!("{root}/v1/shop/mock/{id}/pay"))
				.header("Origin", "http://127.0.0.1:9000"),
			code,
		)
		.await;
	}
	let receipt = || client.get(format!("{root}/v1/shop/orders/{id}")).bearer_auth(&other);
	let paid = ok(receipt()).await;
	assert_eq!(paid["fulfillment"], "delivered");
	assert_eq!(paid["instances"].as_array().unwrap().len(), 16);
	let draws = paid["offer"]["items"].as_array().unwrap();
	assert_eq!(draws.len(), 16);
	assert!(draws.iter().all(|line| tiles.contains(line)));
	assert_eq!(paid, ok(receipt()).await);
	assert_eq!(paid, ok(buy(&purchase)).await);
	assert_eq!(ok(offers()).await["offers"], json!([]));
	status(client.get(format!("{root}/v1/shop/orders/{id}")).bearer_auth(&token), 404).await;
	assert_eq!(state.store.list_tiles(&admin.account()).await.unwrap(), inventory);
	handle.abort();
}
