//! Scoped catalog, purchase snapshots and payment receipts. All implementations
//! apply the same transitions. Network work is never part of a store operation.
use apa_kan_account::id::AccountId;
use async_trait::async_trait;
use rand::{
	distributions::{Distribution, Uniform},
	rngs::{OsRng, StdRng},
	SeedableRng,
};
use serde::{Deserialize, Serialize};

use crate::{StoreError, TileGrant};

#[cfg(any(feature = "postgres", feature = "sqlite"))]
pub(crate) const MIGRATION: &str = include_str!("../migrations/004_shop.sql");
#[cfg(feature = "postgres")]
mod pg {
	use crate::postgres::PostgresStore as Backend;
	const LOCK_PACK: &str = "SELECT body FROM shop_packs WHERE scope=$1 AND sku=$2 FOR UPDATE";
	const LOCK_ORDER: &str = "SELECT body FROM shop_orders WHERE scope=$1 AND id=$2 FOR UPDATE";
	include!("shop/sql.rs");
}
#[cfg(feature = "sqlite")]
mod sqlite {
	use crate::sqlite::SqliteStore as Backend;
	// Acquire SQLite's write lock before reading the snapshot. Deferring it
	// until after a SELECT can deadlock competing readers upgrading to writers.
	const LOCK_PACK: &str =
		"UPDATE shop_packs SET version=version WHERE scope=$1 AND sku=$2 RETURNING body";
	const LOCK_ORDER: &str =
		"UPDATE shop_orders SET pending=pending WHERE scope=$1 AND id=$2 RETURNING body";
	include!("shop/sql.rs");
}

type Result<T> = std::result::Result<T, StoreError>;
pub(crate) fn conflict(msg: &str) -> StoreError {
	StoreError::Conflict(msg.into())
}
fn invalid(msg: &str) -> StoreError {
	StoreError::InvalidInput(msg.into())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
	pub grant: TileGrant,
	pub quantity: u32,
	pub label: String,
	pub attributes: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
	pub sku: String,
	pub revision: u64,
	pub name: String,
	pub description: String,
	pub art: String,
	pub position: i32,
	pub cents: u32,
	pub items: Vec<Line>,
	/// Random offers keep fixed contents empty, so older readers fail closed.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub draw_count: Option<u32>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub pool: Vec<Line>,
	pub demo: bool,
}

impl Offer {
	pub fn validate(&self, live: bool) -> Result<()> {
		if self.sku.len() > 64
			|| !self.sku.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
			|| !self
				.sku
				.bytes()
				.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
		{
			return Err(invalid(
				"Use a lowercase SKU beginning with a letter (1–64 letters, digits or hyphens)",
			));
		}
		if self.name.trim().is_empty()
			|| self.name.chars().count() > 100
			|| self.description.chars().count() > 500
			|| self.name.chars().any(char::is_control)
		{
			return Err(invalid(
				"Provide a pack name of 1–100 characters and at most 500 description characters",
			));
		}
		if !(50..=99_999_999).contains(&self.cents) {
			return Err(invalid("Price must be $0.50 to $999,999.99"));
		}
		if live && self.demo {
			return Err(invalid("Demo packs cannot be published for real money"));
		}
		let lines = match self.draw_count {
			None if self.pool.is_empty() => &self.items,
			None => return Err(invalid("A draw pool requires a draw count")),
			Some(1..=27) if self.items.is_empty() && self.pool.len() >= 2 => &self.pool,
			Some(_) => {
				return Err(invalid(
					"Use 1–27 draws from at least two different designs, with no fixed items",
				))
			}
		};
		let mut seen = std::collections::HashSet::new();
		let mut count = 0;
		for line in lines {
			if self.draw_count.is_some() && line.quantity != 1 {
				return Err(invalid("Each draw pool design must have quantity one"));
			}
			if line.quantity == 0
				|| line.quantity > 500
				|| !seen.insert(&line.grant.core_tile_id)
				|| line.grant.core_tile_id.is_empty()
				|| line.grant.character_id.is_empty()
				|| line.grant.pass_version == 0
			{
				return Err(invalid(
					"Each valid tile definition may appear once with a positive quantity",
				));
			}
			count += line.quantity;
			if count > 500 {
				return Err(invalid("Limit each pack to 500 tiles"));
			}
		}
		Ok(())
	}

	pub fn publishable(&self, live: bool) -> Result<()> {
		self.validate(live)?;
		if self.draw_count.is_none() && self.items.is_empty() {
			return Err(invalid("Choose at least one tile before publishing"));
		}
		Ok(())
	}
}

/// Parse the complete pack price without binary floating point.
pub fn usd_cents(input: &str) -> Result<u32> {
	let bad = || invalid("Enter a USD price with up to two decimal places, e.g. 2.99");
	let input = input.trim();
	let (whole, part) = match input.split_once('.') {
		Some((whole, part)) if (1..=2).contains(&part.len()) => (whole, part),
		Some(_) => return Err(bad()),
		None => (input, ""),
	};
	if whole.is_empty() || !whole.bytes().chain(part.bytes()).all(|b| b.is_ascii_digit()) {
		return Err(bad());
	}
	let fraction = match part.as_bytes() {
		[] => 0,
		[d] => 10 * (d - b'0'),
		[d, e] => 10 * (d - b'0') + (e - b'0'),
		_ => return Err(bad()),
	};
	whole
		.parse::<u32>()
		.ok()
		.and_then(|v| v.checked_mul(100))
		.and_then(|v| v.checked_add(fraction as u32))
		.filter(|v| (50..=99_999_999).contains(v))
		.ok_or_else(|| invalid("Price must be $0.50 to $999,999.99"))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapping {
	pub product: String,
	pub price: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Audit {
	pub actor: String,
	pub at: i64,
	pub action: String,
	pub offer: Offer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
	pub draft: Offer,
	pub active: Option<Offer>,
	pub mapping: Option<Mapping>,
	// Private revision history persists price identities after repricing and retirement.
	#[serde(default)]
	pub published: std::collections::BTreeMap<u64, Mapping>,
	pub version: u64,
	pub status: String,
	pub error: String,
	pub history: Vec<Audit>,
}

impl Pack {
	pub fn new(draft: Offer) -> Self {
		Self {
			draft,
			active: None,
			mapping: None,
			published: Default::default(),
			version: 0,
			status: "draft".into(),
			error: String::new(),
			history: vec![],
		}
	}
	pub fn record(&mut self, actor: String, at: i64, action: &str) {
		if let (Some(active), Some(mapping)) = (&self.active, &self.mapping) {
			self.published.entry(active.revision).or_insert_with(|| mapping.clone());
		}
		self.version += 1;
		self.history
			.push(Audit { actor, at, action: action.into(), offer: self.draft.clone() });
	}
	pub(crate) fn snapshot(&self, scope: &str, revision: u64) -> Result<(Offer, Mapping)> {
		let offer = self
			.active
			.as_ref()
			.filter(|o| o.revision == revision)
			.ok_or_else(|| conflict("Offer changed. Review the current offer."))?;
		offer.publishable(live_scope(scope)?)?;
		let mapping = self.mapping.as_ref().ok_or_else(|| conflict("Offer unavailable"))?;
		Ok((offer.clone(), mapping.clone()))
	}
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
	pub id: String,
	pub kind: String,
	pub object: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
	pub id: String,
	pub buyer: AccountId,
	pub offer: Offer,
	pub mapping: Mapping,
	pub intent: String,
	pub created_at: i64,
	pub session: Option<String>,
	pub checkout_url: Option<String>,
	pub payment_id: Option<String>,
	pub payment: String,
	pub fulfillment: String,
	pub instances: Vec<u64>,
	/// One line per granted copy in the same order as the instance IDs.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub drawn: Vec<Line>,
	/// Older sandbox receipts contain demo numbers, even for unmarked offers.
	/// Never reinterpret them as permanent inventory.
	#[serde(default)]
	pub staging_inventory: bool,
}

// Fail closed at the inventory boundary even if a caller supplies a
// contradictory live flag. Credentials are checked separately by the server.
fn live_scope(scope: &str) -> Result<bool> {
	let mut parts = scope.split(':');
	let (environment, mode, merchant) = (parts.next(), parts.next(), parts.next());
	let account = merchant.is_some_and(|id| {
		id.strip_prefix("acct_")
			.is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric()))
	});
	if parts.next().is_some() {
		return Err(StoreError::Forbidden);
	}
	match (environment, mode, merchant) {
		(Some("production"), Some("live"), _) if account => Ok(true),
		(Some("local" | "staging" | "preview" | "ci"), Some("sandbox"), _) if account => Ok(false),
		(Some("local" | "ci"), Some("mock"), Some("mock")) => Ok(false),
		_ => Err(StoreError::Forbidden),
	}
}

impl Order {
	/// A staging exercise is only useful on the staging chain. Local, preview,
	/// mock and marked demo purchases remain isolated receipt entries.
	pub fn playable(&self, scope: &str) -> bool {
		!self.offer.demo
			&& self.fulfillment == "delivered"
			&& self.payment == "paid"
			&& self.payment_id.is_some()
			&& self.session.is_some()
			&& live_scope(scope).is_ok()
			&& (scope.starts_with("production:live:")
				|| (self.staging_inventory && scope.starts_with("staging:sandbox:")))
	}

	pub(crate) fn grant_at(
		&self,
		scope: &str,
		buyer: AccountId,
		instance: u64,
		index: usize,
	) -> Option<TileGrant> {
		if !self.playable(scope)
			|| self.buyer != buyer
			|| self.instances.get(index) != Some(&instance)
		{
			return None;
		}
		if let Some(count) = self.offer.draw_count {
			// A pool entry alone has no entitlement. Match the stored result
			// at the exact binding ordinal and its original frozen pool.
			let item = self.drawn.get(index)?;
			return (self.drawn.len() == count as usize
				&& self.instances.len() == self.drawn.len()
				&& item.quantity == 1
				&& self.offer.pool.contains(item))
			.then(|| item.grant.clone());
		}
		let mut ordinal = index;
		for item in &self.offer.items {
			if ordinal < item.quantity as usize {
				return Some(item.grant.clone());
			}
			ordinal -= item.quantity as usize;
		}
		None
	}

	pub(crate) fn new(
		scope: &str,
		buyer: AccountId,
		pack: &Pack,
		revision: u64,
		intent: &str,
		id: &str,
		now: i64,
	) -> Result<Self> {
		let (offer, mapping) = pack.snapshot(scope, revision)?;
		Ok(Self {
			id: id.into(),
			buyer,
			offer,
			mapping,
			intent: intent.into(),
			created_at: now,
			session: None,
			checkout_url: None,
			payment_id: None,
			payment: "pending".into(),
			fulfillment: "pending".into(),
			instances: vec![],
			drawn: vec![],
			staging_inventory: false,
		})
	}
	pub(crate) fn same(self, sku: &str, revision: u64) -> Result<Self> {
		if self.offer.sku == sku && self.offer.revision == revision {
			Ok(self)
		} else {
			Err(conflict("Purchase intent belongs to a different offer"))
		}
	}
	pub(crate) fn pending(&self) -> bool {
		self.payment == "pending" || self.payment == "paid" && self.fulfillment == "pending"
	}
	pub(crate) fn bind(&mut self, session: &str, url: &str) -> Result<()> {
		if session.is_empty() || self.session.as_deref().is_some_and(|prior| prior != session) {
			return Err(conflict("Order already bound to a different session"));
		}
		self.session = Some(session.into());
		if !url.is_empty() && self.payment == "pending" {
			self.checkout_url = Some(url.into());
		}
		Ok(())
	}
	// Called under the order lock. Only a verified paid observation can
	// supply grants, and only while no receipt or adverse review exists.
	pub(crate) fn settle(
		&mut self,
		scope: &str,
		payment_id: Option<&str>,
		payment: &str,
		live: bool,
	) -> Result<Vec<TileGrant>> {
		if live_scope(scope)? != live || live && self.offer.demo {
			return Err(StoreError::Forbidden);
		}
		if let Some(pid) = payment_id {
			if pid.is_empty() || self.payment_id.as_deref().is_some_and(|prev| prev != pid) {
				return Err(conflict("Order already bound to a different payment"));
			}
			self.payment_id = Some(pid.to_owned());
		}
		if matches!(payment, "refunded" | "disputed") {
			self.payment = payment.into();
			self.fulfillment = "review".into();
			self.checkout_url = None;
			return Ok(vec![]);
		}
		if self.fulfillment != "pending" {
			return Ok(vec![]);
		}
		match payment {
			"paid" => {
				if self.session.is_none() || payment_id.is_none() {
					return Err(invalid("Missing paid session or payment"));
				}
				self.offer.publishable(live)?;
				if !self.drawn.is_empty() || !self.instances.is_empty() {
					return Err(conflict("Pending order already contains a delivery"));
				}
				if let Some(count) = self.offer.draw_count {
					// Seed a fresh CSPRNG from the OS under the order lock. Uniform
					// integer sampling avoids modulo bias. Never shrink the pool.
					let mut rng = StdRng::from_rng(OsRng)
						.map_err(|_| StoreError::Storage("Draw randomness unavailable".into()))?;
					let index = Uniform::from(0..self.offer.pool.len());
					self.drawn = (0..count)
						.map(|_| self.offer.pool[index.sample(&mut rng)].clone())
						.collect();
				}
				self.payment = "paid".into();
				self.checkout_url = None;
				self.fulfillment = "delivered".into();
				self.staging_inventory = !self.offer.demo && scope.starts_with("staging:sandbox:");
				let mut grants = Vec::new();
				for line in self.offer.items.iter().chain(&self.drawn) {
					let mut grant = line.grant.clone();
					grant.origin = if live { "purchase" } else { "sandbox-purchase" }.into();
					grants.extend(std::iter::repeat_n(grant, line.quantity as usize));
				}
				return Ok(grants);
			}
			"expired" | "failed" if self.payment == "pending" => {
				self.payment = payment.into();
				self.checkout_url = None;
			}
			"pending" | "expired" | "failed" => {}
			_ => return Err(invalid("Unknown payment status")),
		}
		Ok(vec![])
	}

	// Demo copies are private receipt entries. They are never instances in
	// the real inventory. Their identity is a scoped, transactional sequence.
	pub(crate) fn demo(&mut self, count: usize, last_id: u64) {
		self.instances = (last_id - count as u64 + 1..=last_id).collect();
	}
}

#[async_trait]
pub trait ShopRepo: Send + Sync {
	/// Resolve a permanent, paid binding for admission, including its exact
	/// frozen terms. A tile ID or a receipt alone confers no permission.
	async fn paid_grant(
		&self,
		scope: &str,
		buyer: AccountId,
		instance: u64,
	) -> Result<Option<TileGrant>>;
	async fn packs(&self, scope: &str) -> Result<Vec<Pack>>;
	/// Public catalog reads should not scan the entire private audit log.
	async fn offers(&self, scope: &str) -> Result<Vec<Offer>> {
		Ok(self
			.packs(scope)
			.await?
			.into_iter()
			.filter(|p| p.mapping.is_some())
			.filter_map(|p| p.active)
			.collect())
	}
	async fn pack(&self, scope: &str, sku: &str) -> Result<Option<Pack>>;
	/// A new immutable revision must compare-and-swap its predecessor.
	async fn save_pack(&self, scope: &str, pack: &Pack) -> Result<()>;
	async fn mark_drift(&self, scope: &str, sku: &str, revision: u64) -> Result<()> {
		loop {
			let mut pack = self.pack(scope, sku).await?.ok_or(StoreError::NotFound)?;
			if pack.active.as_ref().map(|a| a.revision) != Some(revision) {
				return Ok(());
			}
			pack.active = None;
			pack.mapping = None;
			pack.status = "failed".into();
			pack.error = "Provider terms changed. Save and publish a new revision.".into();
			pack.record(
				"provider".into(),
				crate::Clock::now_unix(&crate::SystemClock),
				"suspended",
			);
			match self.save_pack(scope, &pack).await {
				Err(StoreError::Conflict(_)) => continue,
				result => return result,
			}
		}
	}
	#[allow(clippy::too_many_arguments)]
	async fn begin_order(
		&self,
		scope: &str,
		buyer: AccountId,
		sku: &str,
		revision: u64,
		intent: &str,
		id: &str,
		now: i64,
	) -> Result<Order>;
	async fn bind_session(&self, scope: &str, id: &str, session: &str, url: &str) -> Result<Order>;
	async fn get_order(&self, scope: &str, id: &str) -> Result<Option<Order>>;
	async fn orders(&self, scope: &str, buyer: AccountId) -> Result<Vec<Order>>;
	async fn pending_orders(&self, scope: &str) -> Result<Vec<Order>>;
	async fn record_event(&self, scope: &str, event: &Event) -> Result<bool>;
	async fn pending_events(&self, scope: &str) -> Result<Vec<Event>>;
	async fn event_done(&self, scope: &str, id: &str) -> Result<()>;
	async fn find_order(&self, scope: &str, provider_id: &str) -> Result<Option<Order>>;
	async fn settle_order(
		&self,
		scope: &str,
		id: &str,
		payment_id: Option<&str>,
		payment: &str,
		live: bool,
		now: i64,
	) -> Result<Order>;
}
