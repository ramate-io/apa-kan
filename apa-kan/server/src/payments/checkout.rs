use std::time::Duration;

use apa_kan_store::StoreError;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use super::*;
use crate::admin::shopper;

// Much shorter than Stripe's minimum 24h idempotency window. A lost create
// response past the cutoff can only be resolved by lookup, never a second POST.
pub(super) const CREATE_WINDOW: i64 = 3600;
type Http<T> = std::result::Result<T, StatusCode>;
const OFFLINE: StatusCode = StatusCode::SERVICE_UNAVAILABLE;

fn error(e: StoreError) -> StatusCode {
	match e {
		StoreError::NotFound | StoreError::Conflict(_) => StatusCode::CONFLICT,
		StoreError::InvalidInput(_) => StatusCode::BAD_REQUEST,
		StoreError::Forbidden => StatusCode::FORBIDDEN,
		_ => OFFLINE,
	}
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Buy {
	sku: String,
	revision: u64,
	draw_count: Option<u32>,
	intent: String,
}

#[derive(Serialize)]
pub(super) struct Receipt {
	id: String,
	intent: String,
	offer: Offer,
	mode: String,
	environment: String,
	playable: bool,
	payment: String,
	fulfillment: String,
	created_at: i64,
	instances: Vec<u64>,
	// The expiring hosted capability is only returned to the buyer creating this intent.
	checkout_url: Option<String>,
}

fn view(shop: &Payments, mut order: Order, redirect: bool) -> Receipt {
	// A catalog update must not revoke an earlier purchase. Check the
	// delivered designs independently from the current sale pool.
	let playable = order.playable(shop.scope())
		&& match order.offer.draw_count {
			None => crate::admin::packs::validate_items(&order.offer).is_ok(),
			Some(n) => {
				order.drawn.len() == n as usize
					&& order.instances.len() == order.drawn.len()
					&& order
						.drawn
						.iter()
						.all(|line| line.quantity == 1 && order.offer.pool.contains(line))
					&& crate::admin::packs::definitions().is_ok_and(|definitions| {
						order.drawn.iter().all(|line| definitions.contains(line))
					})
			}
		};
	// Only the buyer sees actual draws. Keep the stored purchase terms immutable.
	if order.offer.draw_count.is_some() {
		order.offer.items = order.drawn;
	}
	Receipt {
		playable,
		environment: shop.environment().into(),
		id: order.id,
		intent: order.intent,
		offer: order.offer,
		mode: shop.mode().into(),
		checkout_url: if redirect && order.payment == "pending" {
			order.checkout_url
		} else {
			None
		},
		payment: order.payment,
		fulfillment: order.fulfillment,
		created_at: order.created_at,
		instances: order.instances,
	}
}

pub(super) async fn buy(
	State(state): State<AppState>,
	headers: HeaderMap,
	Json(req): Json<Buy>,
) -> Http<Json<Receipt>> {
	let buyer = shopper(&state, &headers).await?;
	let shop = &state.shop;
	if !shop.enabled() {
		return Err(OFFLINE);
	}
	if !(16..=80).contains(&req.intent.len())
		|| req.sku.len() > 64
		|| req.revision == 0
		|| !req
			.intent
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
	{
		return Err(StatusCode::BAD_REQUEST);
	}
	let scope = shop.scope();
	let now = state.clock.now_unix();
	let existing = state.store.orders(scope, buyer).await.map_err(error)?;
	if !existing.iter().any(|o| o.intent == req.intent)
		&& existing.iter().filter(|o| o.created_at >= now - 60).count() >= 12
	{
		return Err(StatusCode::TOO_MANY_REQUESTS);
	}
	// An older client cannot disclose the draw rules. Reject a missing or
	// stale count before writing an order or opening a payment session.
	if let Some(prior) = existing.iter().find(|o| o.intent == req.intent) {
		if prior.offer.draw_count != req.draw_count {
			return Err(StatusCode::CONFLICT);
		}
	} else {
		let active = state
			.store
			.pack(scope, &req.sku)
			.await
			.map_err(error)?
			.and_then(|pack| pack.active)
			.ok_or(StatusCode::CONFLICT)?;
		if active.revision != req.revision
			|| active.draw_count != req.draw_count
			|| (shop.mode() != "mock" && req.draw_count.is_none())
		{
			return Err(StatusCode::CONFLICT);
		}
	}
	let id = hex::encode(rand::random::<[u8; 16]>());
	let order = state
		.store
		.begin_order(scope, buyer, &req.sku, req.revision, &req.intent, &id, now)
		.await
		.map_err(error)?;
	if order.offer.draw_count != req.draw_count {
		return Err(StatusCode::CONFLICT);
	}
	if order.session.is_some() || order.payment != "pending" {
		return Ok(Json(view(shop, order, true)));
	}
	if (shop.mode() != "mock" && order.offer.draw_count.is_none())
		|| (!order.offer.demo && crate::admin::packs::validate_items(&order.offer).is_err())
	{
		return Err(StatusCode::CONFLICT);
	}
	if !(0..CREATE_WINDOW).contains(&(now - order.created_at)) {
		// Don't allow a stale intent to create another hosted session.
		let updated = refresh(&state, &order, None).await?;
		return Ok(Json(view(shop, updated, true)));
	}
	let provider = shop.provider().map_err(|_| OFFLINE)?;
	match provider.verify(&order.offer, &order.mapping).await {
		Ok(()) => {}
		Err(Failure::Drift | Failure::Missing) => {
			state.store.mark_drift(scope, &req.sku, req.revision).await.map_err(error)?;
			return Err(StatusCode::CONFLICT);
		}
		Err(_) => return Err(OFFLINE),
	}
	// The first begin_order may have been an interrupted attempt on a
	// subsequently retired offer. Do not start new checkouts in that case.
	let pack = state
		.store
		.pack(scope, &req.sku)
		.await
		.map_err(error)?
		.ok_or(StatusCode::CONFLICT)?;
	if pack.active.as_ref() != Some(&order.offer) || pack.mapping.as_ref() != Some(&order.mapping) {
		return Err(StatusCode::CONFLICT);
	}
	if shopper(&state, &headers).await? != buyer {
		return Err(StatusCode::FORBIDDEN);
	}
	let session = provider.create(&order).await.map_err(|_| OFFLINE)?;
	let bound = state
		.store
		.bind_session(scope, &order.id, &session.id, &session.url)
		.await
		.map_err(error)?;
	Ok(Json(view(shop, bound, true)))
}

#[derive(Serialize)]
pub(super) struct History {
	orders: Vec<Receipt>,
}

pub(super) async fn history(
	State(state): State<AppState>,
	headers: HeaderMap,
) -> Http<Json<History>> {
	let buyer = shopper(&state, &headers).await?;
	let orders = state.store.orders(state.shop.scope(), buyer).await.map_err(error)?;
	Ok(Json(History {
		orders: orders.into_iter().map(|order| view(&state.shop, order, false)).collect(),
	}))
}

pub(super) async fn receipt(
	State(state): State<AppState>,
	Path(id): Path<String>,
	headers: HeaderMap,
) -> Http<Json<Receipt>> {
	let buyer = shopper(&state, &headers).await?;
	let order = state
		.store
		.get_order(state.shop.scope(), &id)
		.await
		.map_err(error)?
		.filter(|o| o.buyer == buyer)
		.ok_or(StatusCode::NOT_FOUND)?;
	// An authenticated read can reconcile missed callbacks, but the redirect
	// and the user's query parameters contribute no settlement data.
	let order = if order.payment == "pending"
		|| (order.payment == "paid" && order.fulfillment == "pending")
	{
		timeout(Duration::from_secs(6), refresh(&state, &order, None))
			.await
			.ok()
			.and_then(|r| r.ok())
			.unwrap_or(order)
	} else {
		order
	};
	Ok(Json(view(&state.shop, order, false)))
}

pub(super) async fn webhook(
	State(state): State<AppState>,
	headers: HeaderMap,
	raw: Bytes,
) -> Http<StatusCode> {
	let provider = state.shop.provider().map_err(|_| OFFLINE)?;
	let sig = headers
		.get("Stripe-Signature")
		.and_then(|s| s.to_str().ok())
		.ok_or(StatusCode::BAD_REQUEST)?;
	let Some(event) = provider
		.event(sig, &raw, state.clock.now_unix())
		.map_err(|_| StatusCode::BAD_REQUEST)?
	else {
		return Ok(StatusCode::NO_CONTENT);
	};
	// Only identifiers are durable. In particular never store or log the
	// incoming billing details, payment method or hosted session payload.
	if state.store.record_event(state.shop.scope(), &event).await.map_err(error)? {
		timeout(Duration::from_secs(7), handle(&state, &event))
			.await
			.map_err(|_| OFFLINE)??;
	}
	Ok(StatusCode::NO_CONTENT)
}

async fn handle(state: &AppState, event: &Event) -> Http<()> {
	let scope = state.shop.scope();
	let mut order = state.store.find_order(scope, &event.object).await.map_err(error)?;
	if order.is_none() {
		let provider = state.shop.provider().map_err(|_| OFFLINE)?;
		if let Some(id) = provider.reference(event).await.map_err(|_| OFFLINE)? {
			order = state.store.get_order(scope, &id).await.map_err(error)?;
		}
	}
	if let Some(order) = order {
		refresh(state, &order, Some(event)).await?;
	}
	state.store.event_done(scope, &event.id).await.map_err(error)
}

async fn refresh(state: &AppState, order: &Order, event: Option<&Event>) -> Http<Order> {
	let shop = &state.shop;
	let scope = shop.scope();
	let provider = shop.provider().map_err(|_| OFFLINE)?;
	let recovered;
	let order = if order.session.is_none() {
		let now = state.clock.now_unix();
		let Some(session) = provider.recover(order).await.map_err(|_| OFFLINE)? else {
			if event.is_some() {
				return Err(OFFLINE);
			}
			if now - order.created_at > CREATE_WINDOW + 300 {
				return state
					.store
					.settle_order(scope, &order.id, None, "expired", shop.live(), now)
					.await
					.map_err(error);
			}
			return Ok(order.clone());
		};
		recovered = state
			.store
			.bind_session(scope, &order.id, &session.id, &session.url)
			.await
			.map_err(error)?;
		&recovered
	} else {
		order
	};
	let mut payment = provider.status(order).await.map_err(|_| OFFLINE)?;
	if let Some(event) = event {
		if event.kind.starts_with("checkout.session.") {
			if order.session.as_ref() != Some(&event.object) {
				return Err(OFFLINE);
			}
			if event.kind == "checkout.session.async_payment_failed" && payment.status == "pending"
			{
				payment.status = "failed";
			}
		} else {
			if payment.payment_id.as_ref() != Some(&event.object) {
				return Err(OFFLINE);
			}
			// A verified adverse event always opens review, even if a dispute
			// closed or a partial refund is still pending settlement.
			payment.status =
				if event.kind.starts_with("charge.dispute.") { "disputed" } else { "refunded" };
		}
	}
	if payment.status == "pending" && order.payment_id == payment.payment_id {
		return Ok(order.clone());
	}
	state
		.store
		.settle_order(
			scope,
			&order.id,
			payment.payment_id.as_deref(),
			payment.status,
			shop.live(),
			state.clock.now_unix(),
		)
		.await
		.map_err(error)
}

/// Every replica may run this loop. Store uniqueness, not worker ownership,
/// protects the receipt. Never issue a POST to Stripe from recovery.
pub async fn reconcile(state: &AppState) {
	if state.shop.provider.is_none() {
		return;
	}
	let scope = state.shop.scope();
	if let Ok(events) = state.store.pending_events(scope).await {
		for event in events {
			if handle(state, &event).await.is_err() {
				tracing::warn!("payment event pending reconciliation");
			}
		}
	}
	if let Ok(orders) = state.store.pending_orders(scope).await {
		for order in orders {
			if state.clock.now_unix() - order.created_at > 60
				&& refresh(state, &order, None).await.is_err()
			{
				tracing::warn!("payment order pending reconciliation");
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn buyer_cannot_supply_checkout_terms() {
		for key in [
			"price",
			"account",
			"amount",
			"grant",
			"return_url",
			"payment",
			"buyer",
			"product",
			"price_id",
		] {
			let mut body =
				serde_json::json!({"sku":"sku","revision":3,"intent":"abcdefghijklmnop"});
			body[key] = true.into();
			assert!(serde_json::from_value::<Buy>(body).is_err());
		}
	}
}
