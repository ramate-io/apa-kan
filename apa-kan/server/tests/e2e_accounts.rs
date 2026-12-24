#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Accounts over HTTP: every change is a signed `account.*` transaction on
//! `POST /v1/tx`; reads are views (`GET /v1/accounts/{id}`, `/keys`).

use std::sync::Arc;

use apa_kan_account::{RecoveryKind, Seed};
use apa_kan_server::mailer::FakeMailer;
use apa_kan_server::testutil::{base_url, spawn_test_server};
use apa_kan_store::FakeClock;
use apa_kan_tx::{game_stream, seed_commitment, SignedTx, TxPayload, TxSigner, GENESIS_PREV};
use apa_kan_view::{AccountView, KeyState};

const NOW: i64 = 1_700_000_000;

struct Api {
	client: reqwest::Client,
	root: String,
	chain: String,
}

impl Api {
	async fn new(root: String) -> Self {
		let client = reqwest::Client::new();
		let info: serde_json::Value = client
			.get(format!("{root}/v1/ledger"))
			.send()
			.await
			.unwrap()
			.json()
			.await
			.unwrap();
		assert!(info["operator"].as_str().is_some_and(|o| o.len() == 64));
		Self { client, root, chain: info["chain"].as_str().unwrap().to_string() }
	}

	async fn post(&self, tx: &SignedTx) -> (u16, serde_json::Value) {
		let res = self.client.post(format!("{}/v1/tx", self.root)).json(tx).send().await.unwrap();
		let status = res.status().as_u16();
		(status, res.json().await.unwrap())
	}

	async fn view(&self, account: &str) -> AccountView {
		let v: serde_json::Value = self
			.client
			.get(format!("{}/v1/accounts/{account}", self.root))
			.send()
			.await
			.unwrap()
			.json()
			.await
			.unwrap();
		serde_json::from_value(v).unwrap()
	}

	/// Sign `payload` on the account stream at its current head.
	async fn sign(&self, who: &TxSigner, account: &str, payload: TxPayload) -> SignedTx {
		let res = self.client.get(format!("{}/v1/accounts/{account}", self.root)).send().await;
		let (seq, head) = match res.unwrap().json::<AccountView>().await {
			Ok(v) => (v.ledger.seq, v.ledger.head),
			Err(_) => (0, GENESIS_PREV.to_string()),
		};
		who.sign(&self.chain, &format!("account/{account}"), seq, &head, payload)
			.unwrap()
	}

	async fn ok(&self, who: &TxSigner, account: &str, payload: TxPayload) -> AccountView {
		let tx = self.sign(who, account, payload).await;
		let (status, body) = self.post(&tx).await;
		assert_eq!(status, 200, "{body}");
		serde_json::from_value(body["view"].clone()).unwrap()
	}
}

fn key(n: u8) -> Seed {
	Seed::from_bytes([n; 32])
}

#[tokio::test]
async fn e2e_register_link_revoke_and_old_routes_gone() {
	let clock = Arc::new(FakeClock::new(NOW));
	let (addr, handle) =
		spawn_test_server(clock, Arc::new(FakeMailer::default())).await.expect("spawn");
	let api = Api::new(base_url(addr)).await;
	let genesis = TxSigner::from_seed(&key(20));
	let acct = genesis.account().to_hex();

	let v = api
		.ok(&genesis, &acct, TxPayload::AccountRegister { label: "Ana".into() })
		.await;
	assert_eq!(v.keys.len(), 1);
	// Registration projected the starter kit and rating.
	let profile: serde_json::Value = api
		.client
		.get(format!("{}/v1/accounts/{acct}", api.root))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert_eq!(profile["tiles"].as_array().map(Vec::len), Some(15));
	assert_eq!(profile["elo_milli"], 1_500_000);
	assert_eq!(profile["label"], "Ana");

	// Link a phone: the phone co-signs the proof.
	let phone = TxSigner::for_account(&key(21), genesis.account());
	let link = |proof| TxPayload::AccountLinkKey {
		vk: phone.verifying_key().clone(),
		label: "phone".into(),
		proof,
	};
	let forged = TxSigner::from_seed(&key(22)).link_proof(&api.chain, &genesis.account());
	let tx = api.sign(&genesis, &acct, link(forged)).await;
	let (status, err) = api.post(&tx).await;
	assert_eq!(status, 401);
	assert_eq!(err["error"], "bad_signature");
	api.ok(&genesis, &acct, link(phone.link_proof(&api.chain, &genesis.account())))
		.await;

	let keys: Vec<serde_json::Value> = api
		.client
		.get(format!("{}/v1/accounts/{acct}/keys", api.root))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert_eq!(keys.len(), 2);
	assert_eq!(keys[1]["vk"], hex::encode(&phone.verifying_key().0));
	assert_eq!(keys[1]["status"], "active");

	// A tampered body fails the signature check.
	let mut tampered = api
		.sign(&genesis, &acct, TxPayload::AccountRecoveryCancel { at_unix: NOW })
		.await;
	tampered.body.payload = TxPayload::AccountRevokeKey { vk: phone.verifying_key().clone() };
	assert_eq!(api.post(&tampered).await.0, 401);

	// The phone plays games for the account (key indirection via the fold)…
	let create = |who: &TxSigner, id: &str| {
		who.sign(
			&api.chain,
			&game_stream(id),
			0,
			GENESIS_PREV,
			TxPayload::GameCreateV3 {
				manual_bench: false,
				seat: 1,
				label: "p".into(),
				seed_commit: seed_commitment(&game_stream(id), &[1; 32]),
				preview_pk: None,
			},
		)
		.unwrap()
	};
	assert_eq!(api.post(&create(&phone, "linked1")).await.0, 200);
	// …and once revoked, it can't.
	let v = api
		.ok(&genesis, &acct, TxPayload::AccountRevokeKey { vk: phone.verifying_key().clone() })
		.await;
	assert_eq!(v.keys[1].status, KeyState::Revoked);
	let (status, err) = api.post(&create(&phone, "linked2")).await;
	assert_eq!(status, 401);
	assert_eq!(err["error"], "key_not_authorized");
	// Can't revoke the last active key.
	let tx = api
		.sign(&genesis, &acct, TxPayload::AccountRevokeKey { vk: genesis.verifying_key().clone() })
		.await;
	let (status, err) = api.post(&tx).await;
	assert_eq!(status, 409);
	assert_eq!(err["error"], "rejected");

	// The old mutating account routes are gone.
	for path in ["/v1/accounts", &format!("/v1/accounts/{acct}/email")] {
		let res = api
			.client
			.post(format!("{}{path}", api.root))
			.json(&serde_json::json!({}))
			.send()
			.await
			.unwrap();
		assert!(res.status() == 404 || res.status() == 405, "{path}: {}", res.status());
	}
	let missing = api.client.get(format!("{}/v1/accounts/{}", api.root, "ab".repeat(32))).send();
	assert_eq!(missing.await.unwrap().status(), 404);
	handle.abort();
}

#[tokio::test]
async fn e2e_legacy_recovery_and_unverified_enrollment_closed() {
	let clock = Arc::new(FakeClock::new(NOW));
	let (addr, handle) = spawn_test_server(clock, Arc::new(FakeMailer::default())).await.unwrap();
	let api = Api::new(base_url(addr)).await;
	let owner = TxSigner::from_seed(&key(30));
	let acct = owner.account().to_hex();
	let initial = api.ok(&owner, &acct, TxPayload::AccountRegister { label: String::new() }).await;
	for payload in [
		TxPayload::AccountSetEmail {
			email: Some("ana@example.invalid".into()),
			recovery_opt_in: true,
			approve_via_email: true,
		},
		TxPayload::AccountRecoveryRequest {
			kind: RecoveryKind::EmailLinkApproval,
			email_proof: "ab".repeat(32),
			requested_at_unix: NOW,
		},
		TxPayload::AccountRecoveryRequest {
			kind: RecoveryKind::FullRecovery,
			email_proof: "ab".repeat(32),
			requested_at_unix: NOW,
		},
		TxPayload::AccountRecoveryChallenge { token_hash: "00".repeat(32), usable_at_unix: NOW },
		TxPayload::AccountRecoveryConfirm { token: "test".into() },
		TxPayload::AccountRecoveryFinish,
	] {
		let tx = api.sign(&owner, &acct, payload).await;
		let (status, reply) = api.post(&tx).await;
		assert_eq!(status, 409);
		assert_eq!(reply["reason"], "legacy email recovery is disabled");
	}
	let intent =
		TxPayload::AccountEmailIntent { operation: "enroll".into(), challenge: "00".repeat(32) };
	assert_eq!(api.post(&api.sign(&owner, &acct, intent).await).await.0, 403);
	assert_eq!(initial, api.view(&acct).await);
	handle.abort();
}

#[tokio::test]
async fn e2e_passkey_backup_restores_the_seed() {
	let clock = Arc::new(FakeClock::new(NOW));
	let (addr, handle) =
		spawn_test_server(clock, Arc::new(FakeMailer::default())).await.expect("spawn");
	let api = Api::new(base_url(addr)).await;
	let seed = key(50);
	let genesis = TxSigner::from_seed(&seed);
	let account = genesis.account();
	let acct = account.to_hex();
	api.ok(&genesis, &acct, TxPayload::AccountRegister { label: String::new() })
		.await;
	let prf = [7u8; 32];
	let wrapped = apa_kan_account::wrap_seed(&seed, &prf, &account, b"cred", [1; 32], [2; 12]);
	let v = api.ok(&genesis, &acct, TxPayload::AccountSetPasskeyBackup { wrapped }).await;
	assert_eq!(v.passkeys.len(), 1);
	// A new device: the passkey names the account and credential; fetch and unwrap.
	let url = format!("{}/v1/accounts/{acct}/passkeys/{}", api.root, hex::encode(b"cred"));
	let fetch = |url: String, key: [u8; 32]| {
		let req = api
			.client
			.post(url)
			.json(&serde_json::json!({ "access_key": hex::encode(key) }));
		async move { req.send().await.unwrap() }
	};
	let access = apa_kan_account::access_key(&prf, &account, b"cred");
	// Only a caller holding the passkey (its PRF-derived access key) gets it.
	assert_eq!(api.client.get(&url).send().await.unwrap().status(), 405);
	assert_eq!(fetch(url.clone(), [0; 32]).await.status(), 403);
	let got: apa_kan_account::PasskeyWrappedSeed =
		fetch(url.clone(), access).await.json().await.unwrap();
	assert_eq!(got.unwrap_seed(&prf, &account).unwrap().0, seed.0);
	let missing = fetch(format!("{url}00"), access).await;
	assert_eq!(missing.status(), 404);
	// The account view lists the credential but not the record.
	assert!(!serde_json::to_string(&v).unwrap().contains(&got.ciphertext));
	handle.abort();
}

#[tokio::test]
async fn e2e_admin_roles_by_operator_only() {
	let clock = Arc::new(FakeClock::new(NOW));
	let (addr, handle) =
		spawn_test_server(clock, Arc::new(FakeMailer::default())).await.expect("spawn");
	let api = Api::new(base_url(addr)).await;
	let alice = TxSigner::from_seed(&key(40));
	let grant = alice
		.sign(
			&api.chain,
			"admin/roles",
			0,
			GENESIS_PREV,
			TxPayload::AdminGrantRole { account: alice.account(), role: "admin".into() },
		)
		.unwrap();
	let (status, err) = api.post(&grant).await;
	assert_eq!(status, 403, "{err}");
	// Admin txs go to POST /v1/tx and are routed by topic: a roles payload
	// on another topic's stream, or an unknown topic, is refused.
	for stream in ["admin/catalog", "admin/Bad"] {
		let tx = alice
			.sign(
				&api.chain,
				stream,
				0,
				GENESIS_PREV,
				TxPayload::AdminGrantRole { account: alice.account(), role: "admin".into() },
			)
			.unwrap();
		assert_eq!(api.post(&tx).await.0, 400, "{stream}");
	}
	let roles: serde_json::Value = api
		.client
		.get(format!("{}/v1/admin/roles", api.root))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert_eq!(roles["roles"], serde_json::json!({}));
	handle.abort();
}
