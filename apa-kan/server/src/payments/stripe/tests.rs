#![allow(clippy::unwrap_used)]
use std::sync::{Arc, Mutex};

use apa_kan_account::id::AccountId;
use apa_kan_store::{
	memory::MemoryStore,
	shop::{Line, Pack},
	FakeClock,
};
use axum::{extract::State, http::HeaderMap, Form, Json};
use serde_json::json;

use super::*;

const SCOPE: &str = "staging:sandbox:acct_fixture";
const ORDER: &str = "cafecafecafecafecafecafecafecafe";

fn stripe() -> StripePaymentProvider {
	StripePaymentProvider {
		client: Client::builder().no_proxy().build().unwrap(),
		origin: "https://staging.ododo.org".into(),
		key: "fixture".into(),
		whsec: "fixture".into(),
		account: "acct_fixture".into(),
		live: false,
		charges_enabled: true,
		scope: SCOPE.into(),
		endpoint: Some("http://127.0.0.1:0".into()),
	}
}

fn order() -> Order {
	let offer = Offer {
		sku: "garden".into(),
		revision: 1,
		cents: 299,
		name: "Garden".into(),
		demo: true,
		items: vec![Line {
			grant: crate::starter_grants().remove(0),
			quantity: 2,
			label: "Test".into(),
			attributes: "".into(),
		}],
		..Offer::default()
	};
	let product = format!("prod_ododo_{}", reference(SCOPE, &offer));
	Order {
		staging_inventory: false,
		drawn: vec![],
		id: ORDER.into(),
		buyer: AccountId::from_bytes([1; 32]),
		offer,
		intent: "fixture_purchase".into(),
		created_at: 1000,
		session: Some("cs_test_a".into()),
		mapping: Mapping { product, price: "price_a".into() },
		checkout_url: None,
		payment_id: None,
		payment: "pending".into(),
		fulfillment: "pending".into(),
		instances: vec![],
	}
}

fn session(order: &Order) -> Value {
	let metadata = json!({"ododo_order":order.id,"ododo_revision":reference(SCOPE,&order.offer)});
	json!({
		"object":"checkout.session","id":"cs_test_a","mode":"payment","status":"complete",
		"client_reference_id":order.id,"metadata":metadata,"payment_status":"paid",
		"livemode":false,"amount_total":299,"amount_subtotal":299,"currency":"usd",
		"line_items":{"data":[{"price":{"id":"price_a","product":order.mapping.product,
		"currency":"usd","unit_amount":299,"type":"one_time","livemode":false,"active":false},
		"quantity":1,"currency":"usd","amount_subtotal":299,"amount_total":299}],"has_more":false},
		"payment_intent":{"id":"pi_a","object":"payment_intent","status":"succeeded",
			"amount_received":299,"amount":299,"currency":"usd","metadata":metadata,"livemode":false,
			"latest_charge":{"object":"charge","payment_intent":"pi_a","livemode":false,
				"paid":true,"amount_captured":299,"currency":"usd","disputed":false,"amount_refunded":0}}
	})
}

fn event(id: &str) -> Value {
	json!({"object":"event","id":id,"livemode":false,"type":"checkout.session.completed","data":{"object":session(&order())}})
}

fn sign(raw: &[u8]) -> String {
	let mut mac = Hmac::<Sha256>::new_from_slice(b"fixture").unwrap();
	mac.update(b"1200.");
	mac.update(raw);
	format!(
		"v1=old,t=1200,v0=ignored,v1={},other=ignored",
		hex::encode(mac.finalize().into_bytes())
	)
}

#[test]
fn rotation_raw_bytes_and_merchant_isolation() {
	let provider = stripe();
	let event = event("evt_test");
	let raw = serde_json::to_vec_pretty(&event).unwrap();
	let sig = sign(&raw);
	assert_eq!(provider.event(&sig, &raw, 1200).unwrap().unwrap().object, "cs_test_a");
	assert!(provider.event(&sig, &serde_json::to_vec(&event).unwrap(), 1200).is_err());
	for wrong in [899, 1501] {
		assert!(provider.event(&sig, &raw, wrong).is_err());
	}
	for bad in [sig.replace("v1=", "v0="), format!("{sig},t=1200"), String::new()] {
		assert!(provider.event(&bad, &raw, 1200).is_err());
	}
	for (key, value) in [("account", json!("acct_other")), ("livemode", json!(true))] {
		let mut e = event.clone();
		e[key] = value;
		let body = serde_json::to_vec(&e).unwrap();
		assert!(provider.event(&sign(&body), &body, 1200).is_err());
	}
}

#[test]
fn paid_requires_exact_historical_terms_one_line_and_captured_payment() {
	let provider = stripe();
	let order = order();
	let session = session(&order);
	assert_eq!(provider.settlement(&order, &session).unwrap().status, "paid");
	for (path, value) in [
		("/id", json!("cs_test_b")),
		("/livemode", json!(true)),
		("/mode", json!("subscription")),
		("/client_reference_id", json!("another order")),
		("/metadata/ododo_revision", json!("other")),
		("/currency", json!("eur")),
		("/amount_total", json!(1)),
		("/amount_subtotal", json!(298)),
		("/line_items/has_more", json!(true)),
		("/line_items/data/0/quantity", json!(2)),
		("/line_items/data/0/price/id", json!("price_b")),
		("/line_items/data/0/price/product", json!("prod_b")),
		("/line_items/data/0/price/unit_amount", json!(298)),
		("/line_items/data/0/price/livemode", json!(true)),
		("/payment_intent/status", json!("processing")),
		("/payment_intent/amount_received", json!(109)),
		("/payment_intent/latest_charge/amount_captured", json!(0)),
		("/payment_intent/latest_charge/livemode", json!(true)),
		("/payment_intent/metadata/ododo_order", json!("another order")),
	] {
		let mut bad = session.clone();
		*bad.pointer_mut(path).unwrap() = value;
		assert!(provider.settlement(&order, &bad).is_err(), "{path}");
	}
	for (path, value, expected) in [
		("/payment_status", json!("unpaid"), "pending"),
		("/status", json!("expired"), "expired"),
		("/payment_intent/latest_charge/disputed", json!(true), "disputed"),
		("/payment_intent/latest_charge/amount_refunded", json!(1), "refunded"),
	] {
		let mut updated = session.clone();
		*updated.pointer_mut(path).unwrap() = value;
		assert_eq!(provider.settlement(&order, &updated).unwrap().status, expected);
	}
}

async fn serve(app: Router) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	let endpoint = format!("http://{}", listener.local_addr().unwrap());
	tokio::spawn(async move {
		axum::serve(listener, app).await.unwrap();
	});
	endpoint
}

// Simulate both writes succeeding remotely but losing the responses. A new
// process must recover the mapping by GET with no second POST at either step.
#[tokio::test]
async fn publication_recovers_ambiguous_product_and_price_and_detects_drift() {
	type Fixture = Arc<Mutex<(Option<Value>, Option<Value>, u32)>>;
	type Fields = std::collections::HashMap<String, String>;
	let db: Fixture = Default::default();
	let app=Router::new()
		.route("/products/{id}",get(|State(db):State<Fixture>| async move {
			db.lock().unwrap().0.clone().map(Json).ok_or(StatusCode::NOT_FOUND)
		}))
		.route("/products",post(|State(db):State<Fixture>,headers:HeaderMap,Form(form):Form<Fields>| async move {
			assert!(headers.contains_key("idempotency-key"));
			let mut db=db.lock().unwrap();
			db.0=Some(json!({"object":"product","id":form["id"],"name":form["name"],"active":true,
				"livemode":false,"metadata":{"ododo_revision":form["metadata[ododo_revision]"]}}));
			db.2+=1;
			StatusCode::BAD_GATEWAY
		}))
		.route("/prices",get(|State(db):State<Fixture>|async move {
			let data=db.lock().unwrap().1.clone().into_iter().collect::<Vec<_>>();
			Json(json!({"data":data,"has_more":false}))
		}).post(|State(db):State<Fixture>,headers:HeaderMap,Form(form):Form<Fields>|async move {
			assert!(headers.contains_key("idempotency-key"));
			let mut db=db.lock().unwrap();
			db.1=Some(json!({"object":"price","id":"price_a","product":form["product"],
				"active":true,"livemode":false,"currency":form["currency"],
				"unit_amount":form["unit_amount"].parse::<u32>().unwrap(),"type":"one_time","billing_scheme":"per_unit",
				"lookup_key":form["lookup_key"],"metadata":{"ododo_revision":form["metadata[ododo_revision]"]}}));
			db.2+=1;
			StatusCode::BAD_GATEWAY
		}))
		.route("/prices/{id}",get(|State(db):State<Fixture>|async move{Json(db.lock().unwrap().1.clone().unwrap())}))
		.with_state(db.clone());
	let endpoint = serve(app).await;
	let order = order();
	for _ in 0..2 {
		let mut provider = stripe();
		provider.endpoint = Some(endpoint.clone());
		let mapping = provider.publish(&order.offer).await.unwrap();
		assert_eq!(mapping, order.mapping);
		provider.verify(&order.offer, &mapping).await.unwrap();
		assert_eq!(db.lock().unwrap().2, 2);
	}
	let mut provider = stripe();
	provider.endpoint = Some(endpoint);
	db.lock().unwrap().1.as_mut().unwrap()["active"] = false.into();
	assert_eq!(provider.verify(&order.offer, &order.mapping).await, Err(Failure::Drift));
	assert_eq!(provider.publish(&order.offer).await, Err(Failure::Drift));
	assert_eq!(db.lock().unwrap().2, 2);
}

#[tokio::test]
async fn paid_event_survives_failed_verification_and_concurrent_retries_with_sales_off() {
	let order = order();
	let mut unpaid = session(&order);
	unpaid["payment_status"] = "unpaid".into();
	let remote = Arc::new(Mutex::new(unpaid));
	let mut provider = stripe();
	let api = Router::new().route(
		"/checkout/sessions/cs_test_a",
		get({
			let remote = remote.clone();
			move || async move { Json(remote.lock().unwrap().clone()) }
		}),
	);
	provider.endpoint = Some(serve(api).await);
	let store = Arc::new(MemoryStore::new());
	let mut state =
		AppState::new(store, Arc::new(FakeClock::new(1200)), Arc::new(crate::mailer::NoopMailer));
	state.shop = Arc::new(Payments {
		provider: Some(Box::new(provider)),
		environment: "staging".into(),
		mode: "sandbox".into(),
		scope: SCOPE.into(),
		enabled: false,
		origin: "https://staging.ododo.org".into(),
	});
	let mut pack = Pack::new(order.offer.clone());
	pack.record("fixture".into(), 1000, "published");
	pack.active = Some(order.offer.clone());
	pack.mapping = Some(order.mapping.clone());
	state.store.save_pack(SCOPE, &pack).await.unwrap();
	state
		.store
		.begin_order(SCOPE, order.buyer, &order.offer.sku, 1, &order.intent, ORDER, 1000)
		.await
		.unwrap();
	state.store.bind_session(SCOPE, ORDER, "cs_test_a", "").await.unwrap();
	let addr = serve(router().with_state(state.clone())).await;
	let send = |body: Value| {
		let raw = serde_json::to_vec(&body).unwrap();
		Client::builder()
			.no_proxy()
			.build()
			.unwrap()
			.post(format!("{addr}/v1/payments/stripe/webhook"))
			.header("Stripe-Signature", sign(&raw))
			.body(raw)
			.send()
	};
	assert_eq!(send(event("evt_unpaid")).await.unwrap().status(), 204);
	let stored = || state.store.get_order(SCOPE, ORDER);
	assert_eq!(stored().await.unwrap().unwrap().payment, "pending");
	remote.lock().unwrap()["currency"] = "eur".into();
	let mut paid = event("evt_paid");
	paid["type"] = "checkout.session.async_payment_succeeded".into();
	assert_eq!(send(paid.clone()).await.unwrap().status(), 503);
	assert_eq!(state.store.pending_events(SCOPE).await.unwrap().len(), 1);
	*remote.lock().unwrap() = session(&order);
	let (a, b, _, c) = tokio::join!(
		send(paid.clone()),
		send(paid),
		reconcile(&state),
		send(event("evt_paid_again"))
	);
	for result in [a, b, c] {
		assert_eq!(result.unwrap().status(), 204);
	}
	assert!(state.store.pending_events(SCOPE).await.unwrap().is_empty());
	let delivered = stored().await.unwrap().unwrap();
	assert_eq!(delivered.fulfillment, "delivered");
	assert_eq!(delivered.instances, vec![1, 2]);
	assert!(state.store.list_tiles(&order.buyer).await.unwrap().is_empty());
	let dispute = json!({"object":"event","livemode":false,"id":"evt_dispute","type":"charge.dispute.created",
		"data":{"object":{"payment_intent":"pi_a","livemode":false}}});
	assert_eq!(send(dispute).await.unwrap().status(), 204);
	assert_eq!(send(event("evt_late")).await.unwrap().status(), 204);
	let review = stored().await.unwrap().unwrap();
	assert_eq!(review.fulfillment, "review");
	assert_eq!(review.instances, delivered.instances);
}

#[tokio::test]
async fn checkout_uses_frozen_terms_pinned_origins_and_read_only_recovery() {
	type Fields = std::collections::HashMap<String, String>;
	type Capture = Arc<Mutex<Vec<(String, Fields)>>>;
	let calls: Capture = Default::default();
	let order = order();
	let mut open = session(&order);
	open["status"] = "open".into();
	open["payment_status"] = "unpaid".into();
	open["url"] = "https://checkout.stripe.com/c/pay/cs_test_a#fixture".into();
	let response = open.clone();
	let api = Router::new()
		.route(
			"/checkout/sessions",
			post(
				move |State(calls): State<Capture>,
				      headers: HeaderMap,
				      Form(form): Form<Fields>| {
					let session = response.clone();
					async move {
						calls
							.lock()
							.unwrap()
							.push((headers["idempotency-key"].to_str().unwrap().to_string(), form));
						Json(session)
					}
				},
			)
			.get({
				let response = open.clone();
				move || {
					let session = response.clone();
					async move { Json(json!({"data":[session],"has_more":false})) }
				}
			}),
		)
		.with_state(calls.clone());
	let mut provider = stripe();
	provider.endpoint = Some(serve(api).await);
	let one = provider.create(&order).await.unwrap();
	let again = provider.create(&order).await.unwrap();
	assert_eq!(one.id, again.id);
	let recovered = provider.recover(&order).await.unwrap().unwrap();
	assert_eq!(recovered.id, one.id);
	assert_eq!(recovered.url, one.url);
	open["url"] = "https://checkout.stripe.com/g/pay/cs_test_a#fixture".into();
	let alternate = provider.checkout(&order, &open).unwrap();
	assert_eq!(alternate.id, one.id);
	assert_eq!(alternate.url, open["url"]);
	for bad in [
		"https://checkout.stripe.com/g/pay/cs_other",
		"https://checkout.stripe.com/g/pay/cs_test_a/extra",
		"https://checkout.stripe.com/unknown/pay/cs_test_a",
		"https://checkout.stripe.com@evil.invalid/g/pay/cs_test_a",
		"https://checkout.stripe.com:8080/g/pay/cs_test_a",
		"https://checkout.stripe.com.evil.invalid/c/pay/cs_test_a",
		"https://checkout.stripe.com/c/pay/cs_other",
		"http://checkout.stripe.com/c/pay/cs_test_a",
	] {
		open["url"] = bad.into();
		assert!(provider.checkout(&order, &open).is_err());
	}
	let calls = calls.lock().unwrap();
	assert_eq!(calls.len(), 2);
	assert_eq!(calls[0], calls[1]);
	let (key, form) = &calls[0];
	assert!(key.contains(ORDER));
	assert_eq!(form["mode"], "payment");
	assert_eq!(form["line_items[0][price]"], "price_a");
	assert_eq!(form["line_items[0][quantity]"], "1");
	assert_eq!(form["adaptive_pricing[enabled]"], "false");
	assert_eq!(
		form["success_url"],
		format!("https://staging.ododo.org/?shop=return&order={ORDER}")
	);
	assert_eq!(form["cancel_url"], format!("https://staging.ododo.org/?shop=cancel&order={ORDER}"));
	assert_eq!(form["metadata[ododo_order]"], ORDER);
	assert_eq!(
		form["payment_intent_data[metadata][ododo_revision]"],
		reference(SCOPE, &order.offer)
	);
}

#[test]
fn stripe_discloses_the_frozen_draw_terms() {
	let mut offer = order().offer;
	offer.description = "Illustrated sleeve".into();
	assert_eq!(product_description(&offer), offer.description);
	offer.items.clear();
	offer.pool = crate::admin::packs::definitions().unwrap().to_vec();
	offer.draw_count = Some(6);
	let terms = product_description(&offer);
	for phrase in [
		"6 random tiles",
		"1 in 15 chance per draw",
		"Repeats possible",
		"No trading or cash value",
		"Illustrated sleeve",
	] {
		assert!(terms.contains(phrase));
	}
}
