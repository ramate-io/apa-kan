#![allow(clippy::unwrap_used)]
//! No external provider calls. Live-equivalent fixtures exercise the separate
//! permanently-bound inventory path in disposable stores only.
use apa_kan_account::id::AccountId;
use apa_kan_store::shop::{usd_cents, Event, Line, Mapping, Offer, Pack};
use apa_kan_store::{Store, TileGrant};

fn pack() -> Pack {
	let mut grant = TileGrant::kind_only(15, "purchase");
	grant.core_tile_id = "blue-zag".into();
	grant.character_id = "captain".into();
	grant.pass_version = 1;
	let mut p = Pack::new(Offer {
		sku: "small".into(),
		revision: 1,
		name: "Test".into(),
		cents: 299,
		items: vec![Line {
			quantity: 2,
			label: "Test".into(),
			attributes: "Blue zag".into(),
			grant,
		}],
		..Offer::default()
	});
	p.record("operator".into(), 1, "save");
	p
}

fn publish(p: &mut Pack) {
	p.active = Some(p.draft.clone());
	p.mapping = Some(Mapping {
		product: format!("p{}", p.draft.revision),
		price: format!("pr{}", p.draft.revision),
	});
	p.status = "published".into();
	p.record("operator".into(), 2, "publish");
}

#[test]
fn exact_prices_and_validation() {
	for (s, cents) in [
		("2.99", 299),
		("4.99", 499),
		("9.99", 999),
		("0.5", 50),
		("10", 1000),
		("75.01", 7501),
		("999999.99", 99_999_999),
	] {
		assert_eq!(usd_cents(s).unwrap(), cents);
		assert_eq!(usd_cents(&format!("{}.{:02}", cents / 100, cents % 100)).unwrap(), cents);
	}
	for s in [
		"",
		".99",
		"2.999",
		"2.",
		".",
		"-1",
		"+2.99",
		"0",
		"0.49",
		"1e3",
		"1.1.1",
		"NaN",
		"1000000",
		"9999999999999999999999999999",
	] {
		assert!(usd_cents(s).is_err(), "{s}");
	}
	let mut o = pack().draft;
	o.publishable(true).unwrap();
	o.demo = true;
	assert!(o.publishable(true).is_err());
	o.publishable(false).unwrap();
	o.items.push(o.items[0].clone());
	assert!(o.publishable(false).is_err());
	o.items.pop();
	for q in [0, 501, u32::MAX] {
		o.items[0].quantity = q;
		assert!(o.publishable(false).is_err());
	}
	o.items.clear();
	o.validate(false).unwrap();
	assert!(o.publishable(false).is_err());
}

fn unique() -> String {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.unwrap()
		.as_nanos()
		.to_string()
}

async fn conformance(store: &dyn Store, namespace: &str) {
	let scope = &format!("production:live:acct_{namespace}");
	let demo = &format!("staging:sandbox:acct_{namespace}");
	let buyer = AccountId::from_bytes([17; 32]);
	let other = AccountId::from_bytes([18; 32]);
	let prior = store.list_tiles(&buyer).await.unwrap().len();
	let mut a = pack();
	let mut marked = pack();
	marked.draft.demo = true;
	store.save_pack(scope, &a).await.unwrap();
	store.save_pack(demo, &marked).await.unwrap();
	assert!(store.save_pack(scope, &a).await.is_err());
	assert!(store.begin_order(scope, buyer, "small", 1, "a", "1", 2).await.is_err());
	publish(&mut a);
	publish(&mut marked);
	store.save_pack(scope, &a).await.unwrap();
	store.save_pack(demo, &marked).await.unwrap();
	assert_eq!(store.offers(scope).await.unwrap(), vec![a.draft.clone()]);
	for wrong in [
		"production:sandbox:acct_test",
		"staging:live:acct_test",
		"unknown:live:acct_test",
		"production:live:",
	] {
		let wrong = &format!("{wrong}{namespace}");
		let mut fixture = pack();
		store.save_pack(wrong, &fixture).await.unwrap();
		publish(&mut fixture);
		store.save_pack(wrong, &fixture).await.unwrap();
		assert!(store.begin_order(wrong, buyer, "small", 1, "intent", "id", 1).await.is_err());
	}
	let (left, right) = tokio::join!(
		store.begin_order(scope, buyer, "small", 1, "intent", "first", 3),
		store.begin_order(scope, buyer, "small", 1, "intent", "retry", 3)
	);
	let first = left.unwrap();
	assert_eq!(first, right.unwrap());
	let id = &first.id;
	store.bind_session(scope, id, "cs_1", "hosted").await.unwrap();
	assert!(store.bind_session(scope, id, "wrong", "hosted").await.is_err());
	assert_eq!(store.orders(scope, buyer).await.unwrap().len(), 1);
	assert!(store.orders(scope, other).await.unwrap().is_empty());
	assert!(store.get_order(demo, id).await.unwrap().is_none());
	let mut b = a.clone();
	b.draft.revision = 2;
	b.draft.cents = 499;
	b.draft.items[0].quantity = 3;
	b.record("operator".into(), 4, "save");
	store.save_pack(scope, &b).await.unwrap();
	assert_eq!(store.pack(scope, "small").await.unwrap().unwrap().active, a.active);
	publish(&mut b);
	store.save_pack(scope, &b).await.unwrap();
	assert!(store.begin_order(scope, buyer, "small", 1, "fresh", "stale", 5).await.is_err());
	assert!(store.begin_order(scope, buyer, "small", 2, "intent", "stale", 5).await.is_err());
	let second = store.begin_order(scope, buyer, "small", 2, "next", "second", 5).await.unwrap();
	assert_eq!(second.offer.cents, 499);
	assert!(store.bind_session(scope, "second", "cs_1", "").await.is_err());
	store.bind_session(scope, "second", "cs_2", "").await.unwrap();
	let mut racing = b.clone();
	racing.record("operator".into(), 6, "delayed publisher");
	b.active = None;
	b.mapping = None;
	b.status = "retired".into();
	b.record("operator".into(), 6, "retire");
	store.save_pack(scope, &b).await.unwrap();
	assert!(store.save_pack(scope, &racing).await.is_err());
	assert!(store.offers(scope).await.unwrap().is_empty());
	let saved = store.pack(scope, "small").await.unwrap().unwrap();
	assert_eq!(saved.published.get(&1).unwrap().price, "pr1");
	assert_eq!(saved.published.get(&2).unwrap().price, "pr2");
	assert!(store.begin_order(scope, buyer, "small", 2, "later", "third", 6).await.is_err());
	assert_eq!(store.pending_orders(scope).await.unwrap().len(), 2);
	let event = Event { id: "e1".into(), kind: "completed".into(), object: "cs_1".into() };
	assert!(store.record_event(scope, &event).await.unwrap());
	assert!(store.record_event(scope, &event).await.unwrap());
	assert_eq!(store.pending_events(scope).await.unwrap().len(), 1);
	let pay = || store.settle_order(scope, id, Some("pi_1"), "paid", true, 7);
	let (left, right) = tokio::join!(pay(), pay());
	let receipt = left.unwrap();
	assert_eq!(receipt, right.unwrap());
	assert_eq!(receipt.offer.cents, 299);
	assert!(receipt.drawn.is_empty());
	assert!(serde_json::to_value(&receipt).unwrap().get("drawn").is_none());
	assert_eq!(receipt.instances.len(), 2);
	assert_ne!(receipt.instances[0], receipt.instances[1]);
	let instance = receipt.instances[0];
	assert_eq!(
		store.paid_grant(scope, buyer, instance).await.unwrap(),
		Some(receipt.offer.items[0].grant.clone())
	);
	assert!(store.paid_grant(scope, other, instance).await.unwrap().is_none());
	assert!(store.paid_grant(demo, buyer, instance).await.unwrap().is_none());
	assert_eq!(receipt, store.settle_order(scope, id, None, "expired", true, 8).await.unwrap());
	assert_eq!(receipt, store.find_order(scope, "pi_1").await.unwrap().unwrap());
	assert_eq!(receipt, store.find_order(scope, "cs_1").await.unwrap().unwrap());
	store.event_done(scope, "e1").await.unwrap();
	assert!(!store.record_event(scope, &event).await.unwrap());
	assert!(store.pending_events(scope).await.unwrap().is_empty());
	// A payment collision aborts the entire transaction, including inserts
	// executed before the unique index rejects the second payment ID.
	assert!(store
		.settle_order(scope, "second", Some("pi_1"), "paid", true, 9)
		.await
		.is_err());
	assert_eq!(store.list_tiles(&buyer).await.unwrap().len(), prior + 2);
	let second = store
		.settle_order(scope, "second", Some("pi_2"), "paid", true, 9)
		.await
		.unwrap();
	assert_eq!(second.instances.len(), 3);
	let reviewed = store.settle_order(scope, id, Some("pi_1"), "refunded", true, 10).await.unwrap();
	assert_eq!(reviewed.fulfillment, "review");
	assert!(store.paid_grant(scope, buyer, instance).await.unwrap().is_none());
	assert_eq!(reviewed.instances, receipt.instances);
	assert_eq!(pay().await.unwrap(), reviewed);
	assert!(store.pending_orders(scope).await.unwrap().is_empty());
	let tiles = store.list_tiles(&buyer).await.unwrap();
	assert_eq!(tiles.len(), prior + 5);
	assert!(tiles
		.iter()
		.filter(|t| receipt.instances.contains(&t.instance_id))
		.all(|t| t.frozen && t.trade_bind_until_unix.is_none() && t.origin == "purchase"));
	store.begin_order(demo, buyer, "small", 1, "intent", "demo", 11).await.unwrap();
	store.bind_session(demo, "demo", "cs_1", "").await.unwrap();
	assert!(store.settle_order(demo, "demo", Some("pi_1"), "paid", true, 11).await.is_err());
	assert_eq!(
		store
			.settle_order(demo, "demo", Some("pi_1"), "paid", false, 11)
			.await
			.unwrap()
			.instances
			.len(),
		2
	);
	assert_eq!(store.list_tiles(&buyer).await.unwrap(), tiles);
	store.begin_order(demo, buyer, "small", 1, "again", "demo2", 12).await.unwrap();
	store.bind_session(demo, "demo2", "cs_2", "").await.unwrap();
	assert_eq!(
		store
			.settle_order(demo, "demo2", Some("pi_2"), "paid", false, 12)
			.await
			.unwrap()
			.instances,
		vec![3, 4]
	);
	assert_eq!(store.list_tiles(&buyer).await.unwrap(), tiles);
	let staging = &format!("staging:sandbox:acct_staging{namespace}");
	let mut training = pack();
	store.save_pack(staging, &training).await.unwrap();
	publish(&mut training);
	store.save_pack(staging, &training).await.unwrap();
	store
		.begin_order(staging, buyer, "small", 1, "practice", "practice", 13)
		.await
		.unwrap();
	store.bind_session(staging, "practice", "staging_session", "").await.unwrap();
	let paid = store
		.settle_order(staging, "practice", Some("staging_payment"), "paid", false, 13)
		.await
		.unwrap();
	let copy = paid.instances[0];
	assert!(paid.playable(staging));
	let mut legacy = serde_json::to_value(&paid).unwrap();
	legacy.as_object_mut().unwrap().remove("staging_inventory");
	let legacy: apa_kan_store::shop::Order = serde_json::from_value(legacy).unwrap();
	assert!(!legacy.playable(staging));
	assert!(store.paid_grant(staging, buyer, copy).await.unwrap().is_some());
	assert!(store.paid_grant(scope, buyer, copy).await.unwrap().is_none());
	assert!(store.paid_grant(demo, buyer, copy).await.unwrap().is_none());
	random_orders(store, namespace).await;
	store.mark_drift(demo, "small", 1).await.unwrap();
	assert!(store.begin_order(demo, buyer, "small", 1, "later", "other", 12).await.is_err());
}

#[cfg(feature = "memory")]
#[tokio::test]
async fn memory() {
	conformance(&apa_kan_store::memory::MemoryStore::default(), &unique()).await;
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn sqlite() {
	use apa_kan_store::sqlite::SqliteStore;
	let namespace = unique();
	let path = std::env::temp_dir().join(format!("ododo-shop-{namespace}.sqlite"));
	let store = SqliteStore::connect_file(path.to_str().unwrap()).await.unwrap();
	conformance(&store, &namespace).await;
	drop(store);
	let reopened = SqliteStore::connect_file(path.to_str().unwrap()).await.unwrap();
	restart(&reopened, &namespace).await;
	drop(reopened);
	std::fs::remove_file(path).unwrap();
}

#[cfg(any(feature = "sqlite", feature = "postgres"))]
async fn restart(store: &dyn Store, namespace: &str) {
	let paid_scope = format!("production:live:acct_draw{namespace}");
	for (id, pid, count) in [("draw", "pi_draw", 27), ("next", "pi_next", 1)] {
		let saved = store
			.get_order(&paid_scope, &format!("{id}-{namespace}"))
			.await
			.unwrap()
			.unwrap();
		assert_eq!(saved.drawn.len(), count);
		let duplicate = store
			.settle_order(
				&paid_scope,
				&saved.id,
				Some(&format!("{pid}_{namespace}")),
				"paid",
				true,
				11,
			)
			.await
			.unwrap();
		assert_eq!(duplicate, saved);
	}
	let scope = &format!("production:live:acct_{namespace}");
	let order = store.find_order(scope, "pi_2").await.unwrap().unwrap();
	assert_eq!(
		store
			.settle_order(scope, "second", Some("pi_2"), "paid", true, 99)
			.await
			.unwrap(),
		order
	);
	assert_eq!(store.pack(scope, "small").await.unwrap().unwrap().status, "retired");
}

#[cfg(feature = "postgres")]
#[tokio::test]
async fn postgres() {
	use apa_kan_store::postgres::PostgresStore;
	let Ok(url) = std::env::var("ODODO_SHOP_TEST_URL") else {
		eprintln!("Set ODODO_SHOP_TEST_URL for isolated PostgreSQL conformance");
		return;
	};
	let namespace = unique();
	let store = PostgresStore::connect(&url).await.unwrap();
	conformance(&store, &namespace).await;
	drop(store);
	restart(&PostgresStore::connect(&url).await.unwrap(), &namespace).await;
}

fn random_pack() -> Pack {
	let mut offer = pack().draft;
	let mut blue = offer.items.remove(0);
	blue.quantity = 1;
	let mut green = blue.clone();
	green.grant.core_tile_id = "green-zag".into();
	green.grant.tile_kind_id = 16;
	green.grant.character_id = "gardener".into();
	green.label = "Gardener".into();
	green.attributes = "Green zag".into();
	offer.pool = vec![blue, green];
	offer.draw_count = Some(27);
	let mut p = Pack::new(offer);
	p.record("operator".into(), 1, "save");
	p
}

#[test]
fn random_contents_are_exclusive_distinct_and_unweighted() {
	let fixed = pack().draft;
	let legacy = serde_json::to_value(&fixed).unwrap();
	assert!(legacy.get("draw_count").is_none());
	assert!(legacy.get("pool").is_none());
	assert_eq!(serde_json::from_value::<Offer>(legacy).unwrap(), fixed);
	let random = random_pack().draft;
	assert!(random.items.is_empty());
	for count in [0, 1, 2, 27, 28, u32::MAX] {
		let mut o = random.clone();
		o.draw_count = Some(count);
		assert_eq!(o.publishable(true).is_ok(), (1..=27).contains(&count));
	}
	let mut o = random.clone();
	o.draw_count = None;
	assert!(o.validate(false).is_err());
	let mut o = random.clone();
	o.items = fixed.items;
	assert!(o.validate(true).is_err());
	let mut o = random.clone();
	o.pool[1].grant.core_tile_id = o.pool[0].grant.core_tile_id.clone();
	assert!(o.validate(false).is_err());
	for qty in [0, 2, u32::MAX] {
		let mut o = random.clone();
		o.pool[1].quantity = qty;
		assert!(o.validate(false).is_err());
	}
	for size in 0..2 {
		let mut o = random.clone();
		o.pool.truncate(size);
		assert!(o.validate(false).is_err());
	}
}

async fn random_orders(store: &dyn Store, namespace: &str) {
	let scenarios = [
		(format!("production:live:acct_draw{namespace}"), true, false, "refunded"),
		(format!("staging:sandbox:acct_draw{namespace}"), false, false, "disputed"),
		(format!("staging:sandbox:acct_demo{namespace}"), false, true, "refunded"),
		("ci:mock:mock".into(), false, false, "disputed"),
	];
	for (n, (scope, live, demo, review)) in scenarios.iter().enumerate() {
		let buyer = AccountId::from_bytes([80 + n as u8; 32]);
		let initial = store.list_tiles(&buyer).await.unwrap().len();
		let mut p = random_pack();
		p.draft.sku = format!("pool-{namespace}");
		p.draft.demo = *demo;
		store.save_pack(scope, &p).await.unwrap();
		publish(&mut p);
		store.save_pack(scope, &p).await.unwrap();
		let sku = p.draft.sku.clone();
		let order_id = format!("draw-{namespace}");
		let session = format!("cs_draw_{namespace}");
		let payment = format!("pi_draw_{namespace}");
		let unpaid =
			store.begin_order(scope, buyer, &sku, 1, &order_id, &order_id, 3).await.unwrap();
		assert!(unpaid.drawn.is_empty() && unpaid.instances.is_empty());
		assert!(store
			.settle_order(scope, &order_id, Some(&payment), "paid", *live, 4)
			.await
			.is_err());
		let bound = store.bind_session(scope, &order_id, &session, "").await.unwrap();
		assert!(bound.drawn.is_empty() && bound.instances.is_empty());

		// Editing the pool and draw count after checkout cannot change its terms.
		p.draft.revision = 2;
		p.draft.draw_count = Some(1);
		p.draft.pool[1].grant.core_tile_id = "new-design".into();
		p.record("operator".into(), 5, "save");
		store.save_pack(scope, &p).await.unwrap();
		publish(&mut p);
		store.save_pack(scope, &p).await.unwrap();
		let pay = || store.settle_order(scope, &order_id, Some(&payment), "paid", *live, 6);
		let (a, b) = tokio::join!(pay(), pay());
		let first = a.unwrap();
		assert_eq!(first, b.unwrap());
		assert_eq!(first.offer, unpaid.offer);
		assert_eq!(first.drawn.len(), 27);
		assert_eq!(first.instances.iter().collect::<std::collections::HashSet<_>>().len(), 27);
		assert_eq!(first.instances.len(), 27);
		let playable = !*demo && (*live || scope.starts_with("staging:"));
		assert_eq!(first.playable(scope), playable);
		let copies = store.list_tiles(&buyer).await.unwrap().len();
		assert_eq!(copies, initial + if playable { 27 } else { 0 });
		for (line, &instance) in first.drawn.iter().zip(&first.instances) {
			assert!(unpaid.offer.pool.contains(line));
			assert_eq!(line.quantity, 1);
			assert_eq!(
				store.paid_grant(scope, buyer, instance).await.unwrap(),
				playable.then(|| line.grant.clone())
			);
		}
		// An already consumed payment cannot bind another delivery. In SQL
		// this forces rollback after generating the draw and attempting inserts.
		let next = format!("next-{namespace}");
		store.begin_order(scope, buyer, &sku, 2, &next, &next, 7).await.unwrap();
		store
			.bind_session(scope, &next, &format!("cs_next_{namespace}"), "")
			.await
			.unwrap();
		assert!(store
			.settle_order(scope, &next, Some(&payment), "paid", *live, 8)
			.await
			.is_err());
		let retry = store.get_order(scope, &next).await.unwrap().unwrap();
		assert!(retry.drawn.is_empty() && retry.instances.is_empty());
		assert_eq!(store.list_tiles(&buyer).await.unwrap().len(), copies);
		let second = store
			.settle_order(scope, &next, Some(&format!("pi_next_{namespace}")), "paid", *live, 9)
			.await
			.unwrap();
		assert_eq!(second.drawn.len(), 1);
		assert!(p.draft.pool.contains(&second.drawn[0]));
		let reviewed = store
			.settle_order(scope, &order_id, Some(&payment), review, *live, 10)
			.await
			.unwrap();
		assert_eq!(reviewed.drawn, first.drawn);
		assert_eq!(reviewed.instances, first.instances);
		assert_eq!(pay().await.unwrap(), reviewed);
		assert!(store.paid_grant(scope, buyer, first.instances[0]).await.unwrap().is_none());
	}
}
