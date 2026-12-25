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
