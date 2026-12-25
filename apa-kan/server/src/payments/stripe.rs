//! Ordinary standalone Stripe Payments. Requests are pinned to Stripe's
//! origin, API version and the one verified account. Never log raw responses.
use std::time::Duration;

use super::*;
use hmac::{Hmac, Mac};
use reqwest::{Client, RequestBuilder, StatusCode, Url};
use serde_json::Value;

pub(super) struct StripePaymentProvider {
	client: Client,
	key: String,
	whsec: String,
	scope: String,
	account: String,
	live: bool,
	charges_enabled: bool,
	origin: String,
	#[cfg(test)]
	endpoint: Option<String>,
}

fn product_description(offer: &Offer) -> String {
	let Some(count) = offer.draw_count else { return offer.description.clone() };
	let unit = if count == 1 { "tile" } else { "tiles" };
	let terms = format!(
		"{count} random {unit}. Each design has a 1 in {} chance per draw. \
         Repeats possible. Bound to your account. No trading or cash value.",
		offer.pool.len()
	);
	format!("{terms} {}", offer.description).trim_end().to_owned()
}

fn require(ok: bool) -> Result<()> {
	if ok {
		Ok(())
	} else {
		Err(Failure::Invalid)
	}
}

fn id(v: &Value, prefix: &str) -> Result<String> {
	let text = v.as_str().ok_or(Failure::Invalid)?;
	require(
		text.len() > prefix.len()
			&& text.len() <= 255
			&& text.starts_with(prefix)
			&& text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
	)?;
	Ok(text.to_owned())
}

fn valid_order(v: &Value) -> Option<&str> {
	v.as_str().filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl StripePaymentProvider {
	pub(super) async fn connect(c: &Config, scope: &str) -> Result<Self> {
		let live = c.mode == "live";
		require(if live {
			c.environment == "production" && c.api_key.starts_with("rk_live_")
		} else {
			c.api_key.starts_with("rk_test_")
				|| (matches!(c.environment.as_str(), "local" | "ci")
					&& c.api_key.starts_with("sk_test_"))
		})?;
		let mut provider = Self {
			charges_enabled: false,
			client: Client::builder()
				.https_only(true)
				.redirect(reqwest::redirect::Policy::none())
				.timeout(Duration::from_secs(5))
				.build()
				.map_err(|_| Failure::Unavailable)?,
			key: c.api_key.clone(),
			whsec: c.webhook_secret.clone(),
			scope: scope.into(),
			account: c.account.clone(),
			live,
			origin: c.origin.clone(),
			#[cfg(test)]
			endpoint: None,
		};
		let (account, balance) =
			tokio::try_join!(provider.get("account", &[]), provider.get("balance", &[]))?;
		require(
			account["object"] == "account"
				&& account["id"] == provider.account
				&& balance["object"] == "balance"
				&& balance["livemode"] == live,
		)?;
		// A disabled merchant still needs to process existing paid orders.
		provider.charges_enabled = !live || account["charges_enabled"] == true;
		Ok(provider)
	}

	fn endpoint(&self, path: &str) -> String {
		#[cfg(test)]
		if let Some(url) = &self.endpoint {
			return format!("{url}/{path}");
		}
		format!("https://api.stripe.com/v1/{path}")
	}

	async fn send(&self, request: RequestBuilder) -> Result<Value> {
		let response = request
			.bearer_auth(&self.key)
			.header("Stripe-Version", "2025-03-31.basil")
			.send()
			.await
			.map_err(|_| Failure::Unavailable)?;
		if response.status() == StatusCode::NOT_FOUND {
			return Err(Failure::Missing);
		}
		if !response.status().is_success() {
			tracing::warn!(status = response.status().as_u16(), "Stripe request unsuccessful");
			return Err(Failure::Unavailable);
		}
		response.json().await.map_err(|_| Failure::Invalid)
	}

	async fn get(&self, path: &str, args: &[(&str, &str)]) -> Result<Value> {
		self.send(self.client.get(self.endpoint(path)).query(args)).await
	}

	async fn create_object(
		&self,
		path: &str,
		operation: &str,
		params: &[(&str, &str)],
	) -> Result<Value> {
		self.send(
			self.client
				.post(self.endpoint(path))
				.header("Idempotency-Key", format!("ododo-v1-{path}-{operation}"))
				.form(params),
		)
		.await
	}

	fn validate_product(&self, offer: &Offer, product: &Value) -> Result<()> {
		let op = reference(&self.scope, offer);
		if product["object"] != "product"
			|| product["id"] != format!("prod_ododo_{op}")
			|| product["name"] != offer.name
			|| product["description"].as_str().unwrap_or_default() != product_description(offer)
			|| product["active"] != true
			|| product["livemode"] != self.live
			|| product["metadata"]["ododo_revision"] != op
		{
			return Err(Failure::Drift);
		}
		Ok(())
	}

	fn validate_price(&self, offer: &Offer, mapping: &Mapping, price: &Value) -> Result<()> {
		let op = reference(&self.scope, offer);
		if price["object"] != "price"
			|| price["id"] != mapping.price
			|| price["active"] != true
			|| price["livemode"] != self.live
			|| price["product"] != mapping.product
			|| price["currency"] != "usd"
			|| price["unit_amount"] != offer.cents
			|| price["type"] != "one_time"
			|| !price["recurring"].is_null()
			|| price["billing_scheme"] != "per_unit"
			|| !price["transform_quantity"].is_null()
			|| price["lookup_key"] != format!("ododo_{op}")
			|| price["metadata"]["ododo_revision"] != op
		{
			return Err(Failure::Drift);
		}
		Ok(())
	}

	// A revision has its own deterministic Product ID and one unique Price
	// lookup key. Reconcile both before writing, even after idempotency eviction.
	async fn product(&self, offer: &Offer, op: &str, product_id: &str) -> Result<()> {
		let path = format!("products/{product_id}");
		let product = match self.get(&path, &[]).await {
			Ok(existing) => existing,
			Err(Failure::Missing) => {
				let mut form = vec![
					("id", product_id),
					("name", &offer.name),
					("metadata[ododo_revision]", op),
				];
				let description = product_description(offer);
				if !description.is_empty() {
					form.push(("description", &description));
				}
				match self.create_object("products", op, &form).await {
					Ok(created) => created,
					Err(_) => self.get(&path, &[]).await.map_err(|_| Failure::Unavailable)?,
				}
			}
			Err(e) => return Err(e),
		};
		self.validate_product(offer, &product)
	}

	async fn lookup_price(&self, product: &str) -> Result<Option<Value>> {
		for active in ["true", "false"] {
			let list = self
				.get("prices", &[("product", product), ("active", active), ("limit", "2")])
				.await?;
			let items = list["data"].as_array().ok_or(Failure::Invalid)?;
			if items.len() > 1 || list["has_more"] != false {
				return Err(Failure::Drift);
			}
			if let Some(price) = items.first() {
				return Ok(Some(price.clone()));
			}
		}
		Ok(None)
	}

	fn checkout(&self, order: &Order, session: &Value) -> Result<Checkout> {
		let sid = id(&session["id"], "cs_")?;
		require(
			session["object"] == "checkout.session"
				&& session["mode"] == "payment"
				&& session["livemode"] == self.live
				&& session["client_reference_id"] == order.id
				&& session["metadata"]["ododo_order"] == order.id
				&& session["metadata"]["ododo_revision"] == reference(&self.scope, &order.offer)
				&& session["currency"] == "usd"
				&& session["amount_total"] == order.offer.cents
				&& session["amount_subtotal"] == order.offer.cents,
		)?;
		let url = session["url"].as_str().unwrap_or_default();
		if !url.is_empty() {
			let target = Url::parse(url).map_err(|_| Failure::Invalid)?;
			require(
				target.scheme() == "https"
					&& target.host_str() == Some("checkout.stripe.com")
					&& target.port().is_none()
					&& target.username().is_empty()
					&& target.password().is_none()
					// Stripe also returns /g/pay/ for hosted sessions. The last
					// component must still identify this exact session.
					&& (target.path() == format!("/c/pay/{sid}")
						|| target.path() == format!("/g/pay/{sid}")),
			)?;
		}
		Ok(Checkout { id: sid, url: url.into() })
	}

	fn settlement(&self, order: &Order, session: &Value) -> Result<Settlement> {
		let checkout = self.checkout(order, session)?;
		require(order.session.as_ref() == Some(&checkout.id))?;
		let lines = &session["line_items"];
		let items = lines["data"].as_array().ok_or(Failure::Invalid)?;
		require(lines["has_more"] == false && items.len() == 1)?;
		let item = &items[0];
		let price = &item["price"];
		// The frozen Price may now be inactive. An existing paid session still
		// delivers exactly the historical order, never today's active pack.
		let amount = order.offer.cents;
		require(
			item["quantity"] == 1
				&& item["currency"] == "usd"
				&& item["amount_subtotal"] == amount
				&& item["amount_total"] == amount
				&& price["id"] == order.mapping.price
				&& price["product"] == order.mapping.product
				&& price["unit_amount"] == amount
				&& price["currency"] == "usd"
				&& price["livemode"] == self.live
				&& price["type"] == "one_time",
		)?;
		let intent = &session["payment_intent"];
		let paid = session["status"] == "complete" && session["payment_status"] == "paid";
		if !paid {
			let status = if session["status"] == "expired" { "expired" } else { "pending" };
			// Never pin a failed/declined attempt's PaymentIntent to the order.
			return Ok(Settlement { payment_id: None, status });
		}
		let payment = id(&intent["id"], "pi_")?;
		require(
			intent["object"] == "payment_intent"
				&& intent["status"] == "succeeded"
				&& intent["amount_received"] == amount
				&& intent["amount"] == amount
				&& intent["currency"] == "usd"
				&& intent["livemode"] == self.live
				&& intent["metadata"]["ododo_order"] == order.id
				&& intent["metadata"]["ododo_revision"] == reference(&self.scope, &order.offer),
		)?;
		let charge = &intent["latest_charge"];
		require(
			charge["object"] == "charge"
				&& charge["payment_intent"] == payment
				&& charge["livemode"] == self.live
				&& charge["paid"] == true
				&& charge["amount_captured"] == amount
				&& charge["currency"] == "usd",
		)?;
		let status = if charge["disputed"] == true {
			"disputed"
		} else if charge["amount_refunded"].as_u64().is_some_and(|n| n > 0) {
			"refunded"
		} else {
			require(charge["disputed"] == false && charge["amount_refunded"] == 0)?;
			"paid"
		};
		Ok(Settlement { payment_id: Some(payment), status })
	}
}

#[async_trait]
impl PaymentProvider for StripePaymentProvider {
	fn charges_enabled(&self) -> bool {
		self.charges_enabled
	}
	async fn publish(&self, offer: &Offer) -> Result<Mapping> {
		offer.publishable(self.live).map_err(|_| Failure::Invalid)?;
		let op = reference(&self.scope, offer);
		let product = format!("prod_ododo_{op}");
		self.product(offer, &op, &product).await?;
		let price = if let Some(price) = self.lookup_price(&product).await? {
			price
		} else {
			let lookup = format!("ododo_{op}");
			let cents = offer.cents.to_string();
			match self
				.create_object(
					"prices",
					&op,
					&[
						("product", &product),
						("lookup_key", &lookup),
						("currency", "usd"),
						("unit_amount", &cents),
						("metadata[ododo_revision]", &op),
					],
				)
				.await
			{
				Ok(v) => v,
				Err(_) => self.lookup_price(&product).await?.ok_or(Failure::Unavailable)?,
			}
		};
		let mapping = Mapping { product, price: id(&price["id"], "price_")? };
		self.validate_price(offer, &mapping, &price)?;
		Ok(mapping)
	}

	async fn verify(&self, offer: &Offer, mapping: &Mapping) -> Result<()> {
		offer.publishable(self.live).map_err(|_| Failure::Invalid)?;
		let op = reference(&self.scope, offer);
		require(mapping.product == format!("prod_ododo_{op}"))?;
		let product_path = format!("products/{}", mapping.product);
		let price_path = format!("prices/{}", id(&Value::String(mapping.price.clone()), "price_")?);
		let (product, price) =
			tokio::try_join!(self.get(&product_path, &[]), self.get(&price_path, &[]))?;
		self.validate_product(offer, &product)?;
		self.validate_price(offer, mapping, &price)
	}

	async fn create(&self, order: &Order) -> Result<Checkout> {
		let op = reference(&self.scope, &order.offer);
		let session = self
			.create_object(
				"checkout/sessions",
				&order.id,
				&[
					("mode", "payment"),
					("adaptive_pricing[enabled]", "false"),
					("client_reference_id", &order.id),
					("line_items[0][price]", &order.mapping.price),
					("line_items[0][quantity]", "1"),
					("metadata[ododo_order]", &order.id),
					("metadata[ododo_revision]", &op),
					("payment_intent_data[metadata][ododo_order]", &order.id),
					("payment_intent_data[metadata][ododo_revision]", &op),
					("success_url", &return_url(&self.origin, &order.id, false)),
					("cancel_url", &return_url(&self.origin, &order.id, true)),
				],
			)
			.await?;
		let checkout = self.checkout(order, &session)?;
		require(!checkout.url.is_empty())?;
		Ok(checkout)
	}

	async fn recover(&self, order: &Order) -> Result<Option<Checkout>> {
		// A crash may have lost the response before persisting its Session ID.
		// Scan only the original creation interval, never recreate in this path.
		let start = (order.created_at - 300).to_string();
		let end = (order.created_at + checkout::CREATE_WINDOW + 300).to_string();
		let mut cursor = None::<String>;
		loop {
			let mut query = vec![
				("created[gte]", start.as_str()),
				("created[lte]", end.as_str()),
				("limit", "100"),
			];
			if let Some(after) = &cursor {
				query.push(("starting_after", after));
			}
			let sessions = self.get("checkout/sessions", &query).await?;
			let data = sessions["data"].as_array().ok_or(Failure::Invalid)?;
			for session in data {
				if session["metadata"]["ododo_order"] == order.id {
					return self.checkout(order, session).map(Some);
				}
			}
			if sessions["has_more"] == false {
				return Ok(None);
			}
			cursor = Some(id(&data.last().ok_or(Failure::Invalid)?["id"], "cs_")?);
		}
	}

	async fn status(&self, order: &Order) -> Result<Settlement> {
		let session = id(&Value::String(order.session.clone().ok_or(Failure::Invalid)?), "cs_")?;
		let data = self
			.get(
				&format!("checkout/sessions/{session}"),
				&[("expand[]", "line_items"), ("expand[]", "payment_intent.latest_charge")],
			)
			.await?;
		self.settlement(order, &data)
	}

	async fn reference(&self, event: &Event) -> Result<Option<String>> {
		let path =
			if event.object.starts_with("pi_") { "payment_intents" } else { "checkout/sessions" };
		let obj = self.get(&format!("{path}/{}", event.object), &[]).await?;
		require(obj["livemode"] == self.live && obj["id"] == event.object)?;
		Ok(valid_order(&obj["metadata"]["ododo_order"]).map(String::from))
	}

	fn event(&self, sig: &str, body: &[u8], now: i64) -> Result<Option<Event>> {
		verify_signature(&self.whsec, sig, body, now)?;
		let e: Value = serde_json::from_slice(body).map_err(|_| Failure::Invalid)?;
		require(
			e["object"] == "event"
				&& e["livemode"] == self.live
				&& (e["account"].is_null() || e["account"] == self.account),
		)?;
		let obj = &e["data"]["object"];
		let kind = e["type"].as_str().ok_or(Failure::Invalid)?;
		let object = match kind {
			"checkout.session.completed"
			| "checkout.session.async_payment_succeeded"
			| "checkout.session.async_payment_failed"
			| "checkout.session.expired" => {
				require(obj["object"] == "checkout.session" && obj["livemode"] == self.live)?;
				// The business account can have other unrelated Checkout activity.
				if valid_order(&obj["metadata"]["ododo_order"]).is_none() {
					return Ok(None);
				}
				id(&obj["id"], "cs_")?
			}
			"charge.refunded"
			| "refund.created"
			| "refund.updated"
			| "refund.failed"
			| "charge.dispute.created"
			| "charge.dispute.updated"
			| "charge.dispute.closed" => {
				// Refund objects may omit livemode. For those, require the
				// envelope mode plus authoritative payment/session mode checks.
				require(obj["livemode"].is_null() || obj["livemode"] == self.live)?;
				if obj["payment_intent"].is_null() {
					return Ok(None);
				}
				id(&obj["payment_intent"], "pi_")?
			}
			_ => return Ok(None),
		};
		Ok(Some(Event { id: id(&e["id"], "evt_")?, kind: kind.into(), object }))
	}
}

// Stripe's v1 scheme signs the exact timestamp + '.' + unparsed body.
// Multiple v1 values are expected during endpoint secret rotation.
fn verify_signature(secret: &str, signature: &str, body: &[u8], now: i64) -> Result<()> {
	let parts = signature.split(',').filter_map(|part| part.trim().split_once('='));
	let mut times = parts.clone().filter_map(|(key, v)| (key == "t").then_some(v));
	let t = times.next().ok_or(Failure::Invalid)?;
	let ts = t.parse::<i64>().map_err(|_| Failure::Invalid)?;
	require(times.next().is_none() && ts.abs_diff(now) <= 300)?;
	let mut mac =
		Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| Failure::Invalid)?;
	mac.update(t.as_bytes());
	mac.update(b".");
	mac.update(body);
	for (key, value) in parts {
		if key == "v1"
			&& value.len() == 64
			&& hex::decode(value).is_ok_and(|sig| mac.clone().verify_slice(&sig).is_ok())
		{
			return Ok(());
		}
	}
	Err(Failure::Invalid)
}

#[cfg(test)]
mod tests;
