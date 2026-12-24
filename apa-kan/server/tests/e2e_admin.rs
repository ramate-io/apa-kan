use std::sync::Arc;

use apa_kan_account::auth::{AuthChallengePayload, AuthChallengeResponse};
use apa_kan_account::crypto::{generate_keypair, sign_bytes, Seed};
use apa_kan_server::mailer::NoopMailer;
use apa_kan_server::testutil::{base_url, spawn_test_server};
use apa_kan_store::FakeClock;
use apa_kan_tx::{TxPayload, TxSigner, GENESIS_PREV};

const NOW: i64 = 1_700_000_000;

async fn sign_in(client: &reqwest::Client, root: &str, seed: [u8; 32]) -> (String, String) {
	let (sk, vk) = generate_keypair(&Seed::from_bytes(seed));
	let signer = TxSigner::from_seed(&Seed::from_bytes(seed));
	let account_id = signer.account().to_hex();
	let info: serde_json::Value = client
		.get(format!("{root}/v1/ledger"))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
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
	let challenge: serde_json::Value = client
		.post(format!("{root}/v1/auth/challenge"))
		.json(&serde_json::json!({
			"account_id": account_id,
			"vk_hex": hex::encode(&vk.0),
		}))
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	let payload: AuthChallengePayload =
		serde_json::from_value(challenge["payload"].clone()).unwrap();
	let id = payload.message_id().unwrap();
	let response = AuthChallengeResponse { payload, signature: sign_bytes(&sk, &id) };
	let session: serde_json::Value = client
		.post(format!("{root}/v1/auth/session"))
		.json(&response)
		.send()
		.await
		.unwrap()
		.json()
		.await
		.unwrap();
	assert_eq!(session["is_admin"], true);
	(account_id, session["token"].as_str().unwrap().to_string())
}

#[tokio::test]
async fn e2e_admin_catalog_publish_and_tile_filters() {
	let clock = Arc::new(FakeClock::new(NOW));
	let (addr, handle) = spawn_test_server(clock, Arc::new(NoopMailer)).await.expect("spawn");
	let client = reqwest::Client::new();
	let root = base_url(addr);
	let (_account, token) = sign_in(&client, &root, [42u8; 32]).await;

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
	let (account, token) = sign_in(&client, &root, [42; 32]).await;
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
