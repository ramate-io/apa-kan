//! Deterministic loopback-only checkout harness. Only issues demo receipts.
use super::*;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, Redirect};

pub(super) struct MockPaymentProvider {
	api: String,
}

impl MockPaymentProvider {
	pub(super) fn new(c: &Config) -> Self {
		Self { api: c.api_origin.clone() }
	}
}

#[async_trait]
impl PaymentProvider for MockPaymentProvider {
	async fn publish(&self, offer: &Offer) -> Result<Mapping> {
		let suffix = reference("mock", offer);
		Ok(Mapping { product: format!("prod_{suffix}"), price: format!("price_{suffix}") })
	}

	async fn verify(&self, offer: &Offer, mapping: &Mapping) -> Result<()> {
		let valid = self.publish(offer).await?;
		if mapping.product == valid.product && mapping.price == valid.price {
			Ok(())
		} else {
			Err(Failure::Drift)
		}
	}

	async fn create(&self, order: &Order) -> Result<Checkout> {
		Ok(Checkout {
			id: format!("mock_{}", order.id),
			url: format!("{}/v1/shop/mock/{}", self.api, order.id),
		})
	}
	async fn recover(&self, order: &Order) -> Result<Option<Checkout>> {
		self.create(order).await.map(Some)
	}
	async fn status(&self, order: &Order) -> Result<Settlement> {
		Ok(Settlement { payment_id: order.payment_id.clone(), status: "pending" })
	}
}

async fn local(state: &AppState, id: &str) -> std::result::Result<Order, StatusCode> {
	if state.shop.mode() != "mock" || state.shop.provider.is_none() {
		return Err(StatusCode::NOT_FOUND);
	}
	let order = state
		.store
		.get_order(state.shop.scope(), id)
		.await
		.map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
		.ok_or(StatusCode::NOT_FOUND)?;
	if order.session.as_deref() != Some(format!("mock_{}", order.id).as_str()) {
		return Err(StatusCode::NOT_FOUND);
	}
	Ok(order)
}

pub(super) async fn page(
	State(state): State<AppState>,
	Path(id): Path<String>,
) -> std::result::Result<Html<String>, StatusCode> {
	let order = local(&state, &id).await?;
	let cents = order.offer.cents;
	Ok(Html(format!(
		r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="referrer" content="same-origin"><title>Ododo demo checkout</title>
	<style>body{{font:18px system-ui;background:#f3f0e6;color:#1e322a;padding:2rem;max-width:28rem;margin:auto}}button{{font:inherit;padding:.7rem;margin:.4rem 0}}</style>
	<h1>Demo checkout</h1><p>Local simulation only. No real charge or playable inventory.</p>
	<form method="post"><button formaction="{id}/pay">Pay demo USD {}.{:02}</button><br><button formaction="{id}/cancel">Cancel</button><button formaction="{id}/decline">Decline</button><button formaction="{id}/expire">Expire</button></form></html>"#,
		cents / 100,
		cents % 100
	)))
}

pub(super) async fn submit(
	State(state): State<AppState>,
	Path((id, action)): Path<(String, String)>,
	headers: HeaderMap,
) -> std::result::Result<Redirect, StatusCode> {
	let order = local(&state, &id).await?;
	let url = order
		.checkout_url
		.as_deref()
		.and_then(|s| reqwest::Url::parse(s).ok())
		.ok_or(StatusCode::FORBIDDEN)?;
	if headers.get("origin").and_then(|v| v.to_str().ok())
		!= Some(url.origin().ascii_serialization().as_str())
	{
		return Err(StatusCode::FORBIDDEN);
	}
	let status = match action.as_str() {
		"pay" => "paid",
		"decline" => "failed",
		"expire" => "expired",
		"cancel" => return Ok(Redirect::to(&return_url(&state.shop.origin, &order.id, true))),
		_ => return Err(StatusCode::BAD_REQUEST),
	};
	let payment = format!("mock_pi_{}", order.id);
	if order.payment == "pending" {
		state
			.store
			.settle_order(
				state.shop.scope(),
				&id,
				Some(&payment),
				status,
				false,
				state.clock.now_unix(),
			)
			.await
			.map_err(|_| StatusCode::CONFLICT)?;
	}
	Ok(Redirect::to(&return_url(&state.shop.origin, &order.id, false)))
}
