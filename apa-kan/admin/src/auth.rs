//! Same-origin bridge. A browser proves control of an active key. Only the
//! API verifies the one-use challenge and resolves current ledger access.
use super::{cloud_run, session_cookie, AppState, UserSession};
use apa_kan_account::{auth::AuthChallengeResponse, AccountId};
use apa_kan_tx::{account_stream, SignedTx, TxPayload};
use axum::{
	extract::State,
	http::{header, StatusCode},
	response::{IntoResponse, Response},
	Json,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
	account_id: AccountId,
	vk_hex: apa_kan_account::crypto::VerifyingKeyBytes,
}

// Bound anonymous work even when requests have no trustworthy client IP.
// This service is for a small team. No address or key is retained.
fn admit() -> Result<(), StatusCode> {
	static WINDOW: Mutex<Option<(Instant, u32)>> = Mutex::new(None);
	let mut slot = WINDOW.lock().expect("login window");
	let (start, count) = slot.get_or_insert_with(|| (Instant::now(), 0));
	if start.elapsed() >= Duration::from_secs(60) {
		*start = Instant::now();
		*count = 0;
	}
	if *count >= 180 {
		return Err(StatusCode::TOO_MANY_REQUESTS);
	}
	*count += 1;
	Ok(())
}

pub async fn challenge(
	State(state): State<AppState>,
	Json(id): Json<Identity>,
) -> Result<Response, StatusCode> {
	admit()?;
	let api = &state.api;
	let response = api
		.http
		.post(format!("{}/v1/auth/challenge", api.root))
		.json(&json!({"account_id":id.account_id,"vk_hex":id.vk_hex}))
		.send()
		.await
		.map_err(|_| StatusCode::BAD_GATEWAY)?;
	// Unknown and inactive signers must never turn a login into registration.
	if response.status().is_server_error() {
		return Err(StatusCode::BAD_GATEWAY);
	}
	if !response.status().is_success() {
		return Err(StatusCode::UNAUTHORIZED);
	}
	Ok(Json(
		response
			.json::<serde_json::Value>()
			.await
			.map_err(|_| StatusCode::BAD_GATEWAY)?,
	)
	.into_response())
}

/// Public chain identifier for the explicit account creation screen only.
pub async fn registration_info(
	State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, StatusCode> {
	admit()?;
	let api = &state.api;
	let info = api
		.http
		.get(format!("{}/v1/ledger", api.root))
		.send()
		.await
		.and_then(|r| r.error_for_status())
		.map_err(|_| StatusCode::BAD_GATEWAY)?
		.json::<serde_json::Value>()
		.await
		.map_err(|_| StatusCode::BAD_GATEWAY)?;
	let chain = info["chain"]
		.as_str()
		.filter(|c| !c.is_empty())
		.ok_or(StatusCode::BAD_GATEWAY)?;
	Ok(Json(json!({"chain":chain})))
}

pub async fn register(
	State(state): State<AppState>,
	Json(tx): Json<SignedTx>,
) -> Result<StatusCode, StatusCode> {
	admit()?;
	let b = &tx.body;
	if !matches!(&b.payload, TxPayload::AccountRegister{label} if label.chars().count() <= 40 && !label.chars().any(char::is_control))
		|| b.seq != 0
		|| b.stream != account_stream(&b.signer)
		|| b.signer != AccountId::from_genesis_vk(&b.signer_vk)
	{
		return Err(StatusCode::BAD_REQUEST);
	}
	let res = state
		.api
		.http
		.post(format!("{}/v1/tx", state.api.root))
		.json(&tx)
		.send()
		.await
		.map_err(|_| StatusCode::BAD_GATEWAY)?;
	if !res.status().is_success() && res.status() != StatusCode::CONFLICT {
		return Err(StatusCode::BAD_REQUEST);
	}
	Ok(StatusCode::NO_CONTENT)
}

pub async fn login(
	State(state): State<AppState>,
	headers: axum::http::HeaderMap,
	Json(proof): Json<AuthChallengeResponse>,
) -> Result<Response, StatusCode> {
	admit()?;
	let result = state
		.api
		.http
		.post(format!("{}/v1/auth/session", state.api.root))
		.json(&proof)
		.send()
		.await
		.map_err(|_| StatusCode::BAD_GATEWAY)?;
	if !result.status().is_success() {
		return Err(StatusCode::UNAUTHORIZED);
	}
	let result = result.json::<serde_json::Value>().await.map_err(|_| StatusCode::BAD_GATEWAY)?;
	let account = proof.payload.account_id.to_hex();
	if result["account_id"] != account {
		return Err(StatusCode::UNAUTHORIZED);
	}
	let elevated = result["access"]["elevated"] == true;
	let key = AccountId::from_genesis_vk(&proof.payload.vk);
	let response = Json(
		json!({"account":account,"key_id":key.to_hex(),"elevated":elevated,"manage":result["access"]["manage"]==true}),
	);
	if !elevated {
		return Ok(response.into_response());
	}
	let token = result["token"].as_str().ok_or(StatusCode::BAD_GATEWAY)?;
	let sid = uuid::Uuid::new_v4().to_string();
	let mut sessions = state.sessions.lock().expect("sessions");
	sessions.retain(|_, sess| sess.expires > Instant::now());
	if let Some(old) = super::cookie_token(&headers) {
		sessions.remove(&old);
	}
	if sessions.len() >= 1024 {
		return Err(StatusCode::TOO_MANY_REQUESTS);
	}
	sessions.insert(sid.clone(), UserSession::new(token.into(), account, key));
	Ok(([(header::SET_COOKIE, session_cookie(&sid, cloud_run()))], response).into_response())
}
