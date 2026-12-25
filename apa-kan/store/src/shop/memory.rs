//! A single memory lock also covers paid grant issuance.
use super::{issue, MemoryStore};
use crate::shop::{conflict, Event, Order, Pack, ShopRepo};
use crate::StoreError;
use apa_kan_account::id::AccountId;
use async_trait::async_trait;
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, StoreError>;

#[derive(Default)]
pub(super) struct Database {
	demo_last: BTreeMap<String, u64>,
	packs: BTreeMap<(String, String), Pack>,
	orders: BTreeMap<(String, String), Order>,
	events: BTreeMap<(String, String), (Event, bool)>,
}

fn key(scope: &str, id: &str) -> (String, String) {
	(scope.into(), id.into())
}

impl Database {
	fn orders<'a>(&'a self, scope: &'a str) -> impl Iterator<Item = &'a Order> {
		self.orders.iter().filter(move |((s, _), _)| s == scope).map(|(_, o)| o)
	}
	fn order(&self, scope: &str, id: &str) -> Result<Order> {
		self.orders.get(&key(scope, id)).cloned().ok_or(StoreError::NotFound)
	}
}

impl MemoryStore {
	fn shop_guard(&self) -> Result<std::sync::MutexGuard<'_, super::MemoryState>> {
		self.inner
			.lock()
			.map_err(|_| StoreError::Storage("Shop store unavailable".into()))
	}
}

#[async_trait]
impl ShopRepo for MemoryStore {
	async fn paid_grant(
		&self,
		scope: &str,
		buyer: AccountId,
		instance: u64,
	) -> Result<Option<crate::TileGrant>> {
		let st = self.shop_guard()?;
		let Some(tile) = st.tiles.iter().find(|t| {
			t.instance_id == instance
				&& t.account_id == buyer
				&& t.frozen && t.trade_bind_until_unix.is_none()
		}) else {
			return Ok(None);
		};
		let grant = st.shop.orders(scope).find_map(|order| {
			let ordinal = order.instances.iter().position(|&id| id == instance)?;
			order.grant_at(scope, buyer, instance, ordinal)
		});
		Ok(grant.filter(|g| {
			g.generation_id == tile.generation_id
				&& g.core_tile_id == tile.core_tile_id
				&& g.tile_kind_id == tile.tile_kind_id
				&& g.tile_type_id == tile.tile_type_id
				&& g.character_id == tile.character_id
				&& g.pass_version == tile.pass_version
				&& tile.origin
					== if scope.starts_with("production:live:") {
						"purchase"
					} else {
						"sandbox-purchase"
					}
		}))
	}
	async fn packs(&self, scope: &str) -> Result<Vec<Pack>> {
		Ok(self
			.shop_guard()?
			.shop
			.packs
			.iter()
			.filter(|((s, _), _)| s == scope)
			.map(|(_, p)| p.clone())
			.collect())
	}
	async fn pack(&self, scope: &str, sku: &str) -> Result<Option<Pack>> {
		Ok(self.shop_guard()?.shop.packs.get(&key(scope, sku)).cloned())
	}
	async fn save_pack(&self, scope: &str, pack: &Pack) -> Result<()> {
		let mut st = self.shop_guard()?;
		let k = key(scope, &pack.draft.sku);
		if st.shop.packs.get(&k).map_or(0, |p| p.version) + 1 != pack.version {
			return Err(conflict("Pack changed. Reload and review."));
		}
		st.shop.packs.insert(k, pack.clone());
		Ok(())
	}
	async fn begin_order(
		&self,
		scope: &str,
		buyer: AccountId,
		sku: &str,
		revision: u64,
		intent: &str,
		id: &str,
		now: i64,
	) -> Result<Order> {
		let mut st = self.shop_guard()?;
		if let Some(prior) = st.shop.orders(scope).find(|o| o.buyer == buyer && o.intent == intent)
		{
			return prior.clone().same(sku, revision);
		}
		let pack = st.shop.packs.get(&key(scope, sku)).ok_or(StoreError::NotFound)?;
		let order = Order::new(scope, buyer, pack, revision, intent, id, now)?;
		if st.shop.orders.contains_key(&key(scope, id)) {
			return Err(conflict("Order ID already used"));
		}
		st.shop.orders.insert(key(scope, id), order.clone());
		Ok(order)
	}
	async fn bind_session(&self, scope: &str, id: &str, session: &str, url: &str) -> Result<Order> {
		let mut st = self.shop_guard()?;
		let mut order = st.shop.order(scope, id)?;
		order.bind(session, url)?;
		if st.shop.orders(scope).any(|o| o.id != id && o.session == order.session) {
			return Err(conflict("Checkout already assigned"));
		}
		st.shop.orders.insert(key(scope, id), order.clone());
		Ok(order)
	}
	async fn get_order(&self, scope: &str, id: &str) -> Result<Option<Order>> {
		Ok(self.shop_guard()?.shop.orders.get(&key(scope, id)).cloned())
	}
	async fn orders(&self, scope: &str, buyer: AccountId) -> Result<Vec<Order>> {
		Ok(self
			.shop_guard()?
			.shop
			.orders(scope)
			.filter(|o| o.buyer == buyer)
			.cloned()
			.collect())
	}
	async fn pending_orders(&self, scope: &str) -> Result<Vec<Order>> {
		Ok(self.shop_guard()?.shop.orders(scope).filter(|o| o.pending()).cloned().collect())
	}
	async fn record_event(&self, scope: &str, event: &Event) -> Result<bool> {
		let mut st = self.shop_guard()?;
		let entry = st.shop.events.entry(key(scope, &event.id)).or_insert((event.clone(), false));
		if &entry.0 != event {
			return Err(conflict("Event ID already used"));
		}
		Ok(!entry.1)
	}
	async fn pending_events(&self, scope: &str) -> Result<Vec<Event>> {
		Ok(self
			.shop_guard()?
			.shop
			.events
			.iter()
			.filter(|((s, _), (_, done))| s == scope && !done)
			.map(|(_, (e, _))| e.clone())
			.collect())
	}
	async fn event_done(&self, scope: &str, id: &str) -> Result<()> {
		let mut st = self.shop_guard()?;
		st.shop.events.get_mut(&key(scope, id)).ok_or(StoreError::NotFound)?.1 = true;
		Ok(())
	}
	async fn find_order(&self, scope: &str, provider_id: &str) -> Result<Option<Order>> {
		Ok(self
			.shop_guard()?
			.shop
			.orders(scope)
			.find(|o| {
				o.session.as_deref() == Some(provider_id)
					|| o.payment_id.as_deref() == Some(provider_id)
			})
			.cloned())
	}
	async fn settle_order(
		&self,
		scope: &str,
		id: &str,
		payment_id: Option<&str>,
		payment: &str,
		live: bool,
		now: i64,
	) -> Result<Order> {
		let mut st = self.shop_guard()?;
		let mut order = st.shop.order(scope, id)?;
		let grants = order.settle(scope, payment_id, payment, live)?;
		if order.payment_id.is_some()
			&& st.shop.orders(scope).any(|o| o.id != id && o.payment_id == order.payment_id)
		{
			return Err(conflict("Payment already assigned"));
		}
		if !grants.is_empty() {
			if order.playable(scope) {
				order.instances = issue(&mut st, &order.buyer, &grants, now, true)
					.iter()
					.map(|t| t.instance_id)
					.collect();
			} else {
				let last = st.shop.demo_last.entry(scope.into()).or_default();
				*last += grants.len() as u64;
				order.demo(grants.len(), *last);
			}
		}
		st.shop.orders.insert(key(scope, id), order.clone());
		Ok(order)
	}
}
