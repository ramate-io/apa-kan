//! Payment adapters do network I/O only between durable store operations.
//! A return URL never changes an order or issues inventory.
mod checkout;
mod mock;
mod stripe;

use apa_kan_store::shop::{Event, Mapping, Offer, Order};
use async_trait::async_trait;
use axum::routing::{get, post};
use axum::Router;
use sha2::{Digest, Sha256};

use crate::shop_config::Config;
use crate::AppState;
use mock::MockPaymentProvider;
use stripe::StripePaymentProvider;

pub use checkout::reconcile;

pub fn router() -> Router<AppState> {
	Router::new()
		.route("/v1/shop/checkout", post(checkout::buy))
		.route("/v1/shop/orders", get(checkout::history))
		.route("/v1/shop/orders/{id}", get(checkout::receipt))
		.route("/v1/payments/stripe/webhook", post(checkout::webhook))
		.route("/v1/shop/mock/{id}", get(mock::page))
		.route("/v1/shop/mock/{id}/{action}", post(mock::submit))
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Failure {
	Unavailable,
	Drift,
	Invalid,
	Missing,
}
type Result<T> = std::result::Result<T, Failure>;

impl Failure {
	fn message(self) -> String {
		match self {
			Self::Unavailable => "Payment service unavailable. Check configuration and retry this revision.",
			Self::Drift | Self::Missing => "Payment listing is missing, inactive or changed. Save and publish a new revision.",
			Self::Invalid => "Payment service returned inconsistent data. Check account and mode before retrying.",
		}.to_string()
	}
}

struct Checkout {
	id: String,
	url: String,
}

struct Settlement {
	payment_id: Option<String>,
	status: &'static str,
}

#[async_trait]
trait PaymentProvider: Send + Sync {
	fn charges_enabled(&self) -> bool {
		true
	}
	async fn publish(&self, offer: &Offer) -> Result<Mapping>;
	async fn verify(&self, offer: &Offer, mapping: &Mapping) -> Result<()>;
	async fn create(&self, order: &Order) -> Result<Checkout>;
	async fn recover(&self, order: &Order) -> Result<Option<Checkout>>;
	async fn status(&self, order: &Order) -> Result<Settlement>;
	fn event(&self, _sig: &str, _body: &[u8], _now: i64) -> Result<Option<Event>> {
		Err(Failure::Invalid)
	}
	/// Locate a local order when a webhook precedes the response to session creation.
	async fn reference(&self, _event: &Event) -> Result<Option<String>> {
		Err(Failure::Invalid)
	}
}

// Never implement Debug for the payment client or its authentication material.
pub struct Payments {
	environment: String,
	mode: String,
	scope: String,
	enabled: bool,
	origin: String,
	provider: Option<Box<dyn PaymentProvider>>,
}

impl Payments {
	pub fn disabled() -> Self {
		Self {
			environment: "unknown".into(),
			mode: "disabled".into(),
			scope: "unknown:disabled:none".into(),
			enabled: false,
			origin: String::new(),
			provider: None,
		}
	}

	pub async fn from_config(c: Config) -> Self {
		let scope = format!("{}:{}:{}", c.environment, c.mode, c.account);
		let provider: Option<Box<dyn PaymentProvider>> =
			match (c.environment.as_str(), c.mode.as_str()) {
				("local" | "ci", "mock") if loopback(&c.origin) && loopback(&c.api_origin) => {
					Some(Box::new(MockPaymentProvider::new(&c)))
				}
				("production", "live") | ("staging" | "local" | "preview" | "ci", "sandbox") => {
					match StripePaymentProvider::connect(&c, &scope).await {
						Ok(stripe) => Some(Box::new(stripe)),
						Err(_) => {
							tracing::warn!(
								"Stripe unavailable or identity check failed. Purchases disabled"
							);
							None
						}
					}
				}
				_ => None,
			};
		Self {
			environment: c.environment,
			mode: c.mode,
			scope,
			enabled: c.enabled && provider.as_ref().is_some_and(|p| p.charges_enabled()),
			origin: c.origin,
			provider,
		}
	}

	pub fn environment(&self) -> &str {
		&self.environment
	}
	pub fn mode(&self) -> &str {
		&self.mode
	}
	pub fn scope(&self) -> &str {
		&self.scope
	}
	pub fn enabled(&self) -> bool {
		self.enabled
	}
	pub fn live(&self) -> bool {
		self.mode == "live" && self.environment == "production"
	}

	fn provider(&self) -> Result<&dyn PaymentProvider> {
		self.provider.as_deref().ok_or(Failure::Unavailable)
	}

	pub async fn publish(&self, offer: &Offer) -> std::result::Result<Mapping, String> {
		if !self.enabled() {
			return Err("Publishing disabled.".into());
		}
		if self.live() && offer.demo {
			return Err("A demo pack cannot be published for real money.".into());
		}
		let provider = self.provider().map_err(Failure::message)?;
		let mapping = provider.publish(offer).await.map_err(Failure::message)?;
		provider.verify(offer, &mapping).await.map_err(Failure::message)?;
		Ok(mapping)
	}

	pub async fn verify(
		&self,
		offer: &Offer,
		mapping: &Mapping,
	) -> std::result::Result<(), String> {
		self.provider()
			.map_err(Failure::message)?
			.verify(offer, mapping)
			.await
			.map_err(Failure::message)
	}
}

fn loopback(origin: &str) -> bool {
	reqwest::Url::parse(origin).is_ok_and(|url| {
		matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
			&& matches!(url.scheme(), "http" | "https")
	})
}

fn return_url(origin: &str, id: &str, cancel: bool) -> String {
	let action = if cancel { "cancel" } else { "return" };
	format!("{origin}/?shop={action}&order={id}")
}

fn reference(scope: &str, offer: &Offer) -> String {
	let mut hash = Sha256::new();
	hash.update(b"ododo/shop/v1\0");
	hash.update(scope);
	hash.update([0]);
	hash.update(offer.sku.as_bytes());
	hash.update(offer.revision.to_be_bytes());
	hex::encode(hash.finalize())
}

#[cfg(test)]
mod tests;
