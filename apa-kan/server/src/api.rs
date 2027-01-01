//! Signed transactions and derived views. The private mail and link routers
//! validate inbox proof or consent before submitting account changes.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use apa_kan_account::id::AccountId;
use apa_kan_account::PasskeyWrappedSeed;
use apa_kan_store::StoreError;
use apa_kan_tx::{SignedTx, TxError};
use apa_kan_view::{AccountKeyView, AccountView, HostedGameView};

use crate::games::{CommittedTx, LedgerInfo};
use crate::state::AppState;

#[derive(Serialize)]
pub struct HealthResponse {
	pub status: &'static str,
	pub version: &'static str,
	pub compatibility: serde_json::Value,
}

#[derive(Serialize, Deserialize)]
pub struct TileView {
	pub instance_id: u64,
	pub tile_kind_id: u32,
	pub origin: String,
	pub trade_bind_until_unix: Option<i64>,
}

/// `GET /v1/accounts/{id}`: the account fold plus its store projection
/// (inventory and rating, granted at registration).
#[derive(Serialize, Deserialize)]
pub struct AccountProfileView {
	pub server_unix: i64,
	#[serde(flatten)]
	pub account: AccountView,
	pub tiles: Vec<TileView>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub elo_milli: Option<i32>,
}

pub(crate) fn store_error(e: StoreError) -> (StatusCode, String) {
	match e {
		StoreError::NotFound => (StatusCode::NOT_FOUND, "not found".into()),
		StoreError::Conflict(msg) => (StatusCode::CONFLICT, msg),
		StoreError::BadNonce => (StatusCode::CONFLICT, "bad nonce".into()),
		StoreError::Expired => (StatusCode::GONE, "expired".into()),
		StoreError::InvalidInput(msg) => (StatusCode::BAD_REQUEST, msg),
		StoreError::Forbidden => (StatusCode::FORBIDDEN, "forbidden".into()),
		StoreError::Account(err) => (StatusCode::UNAUTHORIZED, err.to_string()),
		StoreError::Storage(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
	}
}

pub fn router(state: AppState) -> Router {
	Router::new()
		.route("/health", get(health))
		// One write route for every signed transaction; reads are views.
		.route("/v1/ledger", get(ledger_info))
		.route("/v1/tx", post(submit_tx))
		.route("/v1/matchmaking", post(crate::ranked::queue))
		.route("/v1/matchmaking/{id}", get(crate::ranked::status))
		.route("/v1/games/{game_id}", get(get_game))
		.route("/v1/games/{game_id}/live", get(crate::live::upgrade))
		.route("/v1/games/{game_id}/txs", get(get_game_txs))
		.route("/v1/accounts/{account_id}", get(get_account))
		.route("/v1/accounts/{account_id}/keys", get(get_account_keys))
		.route("/v1/accounts/{account_id}/passkeys/{credential_id}", post(get_passkey_backup))
		.merge(crate::admin::router())
		.merge(crate::payments::router())
		.merge(crate::email::router())
		.merge(crate::link::router())
		.layer(cors_layer())
		.with_state(state)
}

/// The web client is served from its own domain, so the API allows
/// cross-origin GET/POST with JSON bodies. Auth travels in the body (signed
/// transactions), never cookies, so no credentials are allowed.
///
/// `APAKAN_CORS_ORIGINS` (comma-separated) restricts origins; unset allows any.
fn cors_layer() -> tower_http::cors::CorsLayer {
	use axum::http::HeaderValue;
	use tower_http::cors::{AllowOrigin, Any, CorsLayer};
	let origins: Vec<HeaderValue> = std::env::var("APAKAN_CORS_ORIGINS")
		.unwrap_or_default()
		.split(',')
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.filter_map(|s| HeaderValue::from_str(s).ok())
		.collect();
	let allow = if origins.is_empty() { AllowOrigin::any() } else { AllowOrigin::list(origins) };
	CorsLayer::new()
		.allow_origin(allow)
		// Admin routes use other methods and the Authorization header.
		.allow_methods(Any)
		.allow_headers(Any)
}

/// JSON error body plus status for ledger routes.
pub type GameApiError = (StatusCode, Json<TxError>);

pub fn tx_error(e: TxError) -> GameApiError {
	let status = match &e {
		TxError::NotFound => StatusCode::NOT_FOUND,
		TxError::BadEnvelope { .. }
		| TxError::WrongChain { .. }
		| TxError::UnsupportedStream { .. } => StatusCode::BAD_REQUEST,
		TxError::BadSignature | TxError::KeyNotAuthorized => StatusCode::UNAUTHORIZED,
		TxError::Unauthorized => StatusCode::FORBIDDEN,
		TxError::StaleSeq { .. }
		| TxError::PrevMismatch { .. }
		| TxError::AlreadySeated
		| TxError::WrongPhase { .. }
		| TxError::NotYourTurn { .. }
		| TxError::GameOver
		| TxError::Rejected { .. }
		| TxError::TooEarly { .. } => StatusCode::CONFLICT,
		TxError::Illegal { .. } | TxError::BadReveal => StatusCode::UNPROCESSABLE_ENTITY,
		TxError::Host { .. } => StatusCode::SERVICE_UNAVAILABLE,
	};
	(status, Json(e))
}

async fn ledger_info(State(state): State<AppState>) -> Json<LedgerInfo> {
	let mut info = state.games.info();
	info.operator = state.accounts.operator_hex();
	Json(info)
}

fn to_json<T: Serialize>(v: T) -> Result<Json<serde_json::Value>, GameApiError> {
	serde_json::to_value(v)
		.map(Json)
		.map_err(|e| tx_error(TxError::Host { reason: e.to_string() }))
}

/// The only mutation route: one signed transaction, routed by stream kind.
/// The reply is `{ receipt, view }` with that stream's view. Each branch is
/// boxed so the handler future stays small.
async fn submit_tx(
	State(state): State<AppState>,
	Json(tx): Json<SignedTx>,
) -> Result<Json<serde_json::Value>, GameApiError> {
	if crate::link::reserved(&tx) {
		return Err(tx_error(TxError::Unauthorized));
	}
	let stream = tx.body.stream.as_str();
	if stream.starts_with("game/") {
		to_json(Box::pin(crate::ranked::submit(&state, tx)).await.map_err(tx_error)?)
	} else if stream.starts_with("account/") {
		to_json(Box::pin(state.accounts.submit(tx)).await.map_err(tx_error)?)
	} else if stream.starts_with("admin/") {
		to_json(Box::pin(state.accounts.submit_admin(tx)).await.map_err(tx_error)?)
	} else {
		Err(tx_error(TxError::UnsupportedStream { stream: stream.to_string() }))
	}
}

async fn get_game(
	State(state): State<AppState>,
	Path(game_id): Path<String>,
) -> Result<Json<HostedGameView>, GameApiError> {
	state.games.view(&game_id).await.map(Json).map_err(tx_error)
}

#[derive(Deserialize)]
struct FromQuery {
	#[serde(default)]
	from: u64,
}

async fn get_game_txs(
	State(state): State<AppState>,
	Path(game_id): Path<String>,
	axum::extract::Query(q): axum::extract::Query<FromQuery>,
) -> Result<Json<Vec<CommittedTx>>, GameApiError> {
	state.games.log(&game_id, q.from).await.map(Json).map_err(tx_error)
}

fn account_id(s: &str) -> Result<AccountId, GameApiError> {
	AccountId::from_hex(s.trim()).map_err(|_| tx_error(TxError::NotFound))
}

async fn get_account(
	State(state): State<AppState>,
	Path(id): Path<String>,
) -> Result<Json<AccountProfileView>, GameApiError> {
	let id = account_id(&id)?;
	let account = state.accounts.view(&id).await.map_err(tx_error)?;
	// The projection may lag a just-committed registration; show what it has.
	let (tiles, elo_milli) = match state.service().get_profile(&id).await {
		Ok((_, tiles, rating)) => (tiles, Some(rating.elo_milli)),
		Err(_) => (Vec::new(), None),
	};
	Ok(Json(AccountProfileView {
		server_unix: state.clock.now_unix(),
		account,
		tiles: tiles
			.into_iter()
			// Purchase history and collection belong to the authenticated buyer.
			.filter(|t| !matches!(t.origin.as_str(), "purchase" | "sandbox-purchase"))
			.map(|t| TileView {
				instance_id: t.instance_id,
				tile_kind_id: t.tile_kind_id,
				origin: t.origin,
				trade_bind_until_unix: t.trade_bind_until_unix,
			})
			.collect(),
		elo_milli,
	}))
}

async fn get_account_keys(
	State(state): State<AppState>,
	Path(id): Path<String>,
) -> Result<Json<Vec<AccountKeyView>>, GameApiError> {
	let id = account_id(&id)?;
	state.accounts.view(&id).await.map(|v| Json(v.keys)).map_err(tx_error)
}

/// Body of the passkey-backup fetch: the PRF-derived access key (hex).
#[derive(Debug, serde::Deserialize)]
struct PasskeyFetch {
	access_key: String,
}

/// The passkey-wrapped seed for one credential: what a new device fetches
/// after its passkey (synced by the platform) names the account and
/// credential. A read (no ledger change), but POST because the caller proves
/// it holds the passkey with `apa_kan_account::access_key` (it has no account
/// key to sign with yet). 403 on a wrong key, 404 if there is no backup.
async fn get_passkey_backup(
	State(state): State<AppState>,
	Path((id, credential_id)): Path<(String, String)>,
	Json(req): Json<PasskeyFetch>,
) -> Result<Json<PasskeyWrappedSeed>, GameApiError> {
	let id = account_id(&id)?;
	let account = state.accounts.state(&id).await.map_err(tx_error)?.ok_or(TxError::NotFound);
	let account = account.map_err(tx_error)?;
	let wrapped = account
		.passkey_backup(&credential_id.to_lowercase())
		.ok_or_else(|| tx_error(TxError::NotFound))?;
	let key: Option<[u8; 32]> =
		hex::decode(req.access_key.trim()).ok().and_then(|b| b.try_into().ok());
	match key {
		Some(k) if wrapped.grants(&k) => Ok(Json(wrapped.clone())),
		_ => Err(tx_error(TxError::Unauthorized)),
	}
}

async fn health() -> Json<HealthResponse> {
	#[cfg(feature = "postgres")]
	let epoch = crate::migrations::CONTRACT_EPOCH;
	#[cfg(not(feature = "postgres"))]
	let epoch = 0;
	Json(HealthResponse {
		status: "ok",
		version: env!("CARGO_PKG_VERSION"),
		compatibility: serde_json::json!({
			"api": 1, "transaction": apa_kan_tx::TX_DOMAIN,
			"rules": apa_kan_view::J7_GAME_SCHEMA, "projection": apa_kan_view::J7_OWNED_GAME_SCHEMA,
			"epoch": epoch, "bench_draft": 3, "admin_access": 1, "ranked": 1, "random_packs": 1
		}),
	})
}

#[cfg(all(test, feature = "postgres"))]
#[tokio::test]
async fn declared_compatibility_matches_server() -> Result<(), serde_json::Error> {
	let expected: serde_json::Value =
		serde_json::from_str(include_str!("../../../deploy/gcp/compatibility.json"))?;
	assert_eq!(health().await.0.compatibility, expected);
	Ok(())
}
