//! Admin HTTP API: catalog, sparse attributes, draft/publish, issued tiles.

pub(crate) mod packs;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use apa_kan_account::auth::{verify_auth_challenge, AuthChallengePayload, AuthChallengeResponse};
use apa_kan_account::crypto::VerifyingKeyBytes;
use apa_kan_account::id::AccountId;
use apa_kan_core::character_pass::{
	encode_character, encode_tile, neighborhood, CharacterTables, SparseCharacterRow, EMBED_DIM,
};
use apa_kan_core::characters::PNG_MAGIC;
use apa_kan_core::core_pass::CoreTile;
use apa_kan_core::game::{CaptureMark, Emblem, RingType, TileColor};
use apa_kan_core::vocabulary::VOCABULARY;
use apa_kan_store::pass::ROLE_ADMIN;
use apa_kan_store::{seed_bundled_v1, CharacterRecord, StoreError, TileFilter, TileInstanceRow};
use apa_kan_tx::admin::{Access, Grant, Privilege};
use apa_kan_tx::{KeyStatus, RolesState, TxError, GENESIS_PREV};
use apa_kan_view::RolesView;

use crate::api::store_error;
use crate::state::AppState;

const MAX_PNG_BYTES: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
pub struct ChallengeRequest {
	pub account_id: String,
	pub vk_hex: String,
}

#[derive(Serialize)]
pub struct ChallengeResponse {
	pub payload: AuthChallengePayload,
}

#[derive(Serialize)]
pub struct SessionView {
	pub token: String,
	pub account_id: String,
	pub is_admin: bool,
	pub access: Access,
	pub expires_at_unix: i64,
}

#[derive(Serialize)]
pub struct MeView {
	pub account_id: String,
	pub is_admin: bool,
	pub access: Access,
}

#[derive(Deserialize)]
pub struct NewCharacterBody {
	pub character_id: String,
	pub display_name: String,
}

#[derive(Serialize)]
pub struct CharacterView {
	pub character_id: String,
	pub display_name: String,
	pub has_image: bool,
	pub created_at_unix: i64,
	pub embedding: Option<serde_json::Value>,
}

#[derive(Deserialize)]
pub struct EmbeddingBody {
	pub row: serde_json::Value,
}

#[derive(Serialize)]
pub struct PassView {
	pub draft_version: u16,
	pub published_version: Option<u16>,
	pub tau: f32,
	pub k: Option<usize>,
	pub fallback: Vec<String>,
}

#[derive(Deserialize)]
pub struct ConfigBody {
	pub tau: f32,
	pub k: Option<usize>,
}

#[derive(Deserialize)]
pub struct FallbackBody {
	pub ids: Vec<String>,
}

#[derive(Deserialize)]
pub struct SpecificBody {
	pub maps: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
pub struct TileQuery {
	pub character: Option<String>,
	pub core_tile: Option<String>,
	pub tile_type: Option<String>,
	pub limit: Option<u32>,
	pub offset: Option<u32>,
	#[serde(default)]
	pub newest_first: bool,
	#[serde(default)]
	pub preview: bool,
}

#[derive(Serialize)]
pub struct TileView {
	pub instance_id: u64,
	pub account_id: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub core: Option<apa_kan_store::CoreTileRecord>,
	pub tile_kind_id: u32,
	pub origin: String,
	pub generation_id: u32,
	pub core_tile_id: String,
	pub tile_type_id: String,
	pub character_id: String,
	pub pass_version: u16,
}

#[derive(Deserialize)]
pub struct PreviewBody {
	pub row: Option<serde_json::Value>,
	pub core_tile: Option<CoreTilePreview>,
	pub tau: Option<f32>,
	pub k: Option<usize>,
	pub version: Option<u16>,
}

#[derive(Deserialize)]
pub struct CoreTilePreview {
	pub rings: Vec<(String, String)>,
	pub dots: u8,
	pub capture: String,
	pub emblem: String,
}

#[derive(Serialize)]
pub struct NeighborView {
	pub character_id: String,
	pub cosine: f32,
}

#[derive(Serialize)]
pub struct VocabView {
	pub key: &'static str,
	pub label: &'static str,
	pub group: &'static str,
}

pub fn router() -> Router<AppState> {
	Router::new()
		.merge(packs::router())
		.route("/v1/auth/challenge", post(challenge))
		.route("/v1/auth/session", post(session))
		.route("/v1/auth/me", get(me))
		.route("/v1/admin/roles", get(get_roles))
		.route("/v1/admin/access", get(get_access))
		.route("/v1/admin/vocabulary", get(vocabulary))
		.route("/v1/admin/pass", get(get_pass))
		.route("/v1/admin/pass/publish", post(publish))
		.route("/v1/admin/pass/config", put(set_config))
		.route("/v1/admin/pass/fallback", put(set_fallback))
		.route("/v1/admin/pass/specific", put(set_specific))
		.route("/v1/admin/preview", post(preview))
		.route("/v1/admin/characters", get(list_characters).post(create_character))
		.route("/v1/admin/characters/{id}", get(get_character).put(update_character))
		.route("/v1/admin/characters/{id}/embedding", put(set_embedding))
		.route("/v1/admin/characters/{id}/image", get(get_image).put(put_image))
		.route("/v1/admin/tiles", get(list_tiles))
}

fn vk_from_hex(s: &str) -> Result<VerifyingKeyBytes, (StatusCode, String)> {
	let bytes =
		hex::decode(s.trim()).map_err(|e| (StatusCode::BAD_REQUEST, format!("bad hex: {e}")))?;
	Ok(VerifyingKeyBytes(bytes))
}

type ApiError = (StatusCode, String);

fn ledger_error(err: TxError) -> ApiError {
	let (status, _) = crate::api::tx_error(err);
	(status, "could not verify ledger access".into())
}

async fn require_active_key(
	state: &AppState,
	account: &AccountId,
	vk: &VerifyingKeyBytes,
) -> Result<(), ApiError> {
	match state.accounts.key_status(account, vk).await.map_err(ledger_error)? {
		KeyStatus::Active => Ok(()),
		KeyStatus::UnknownAccount => Err((StatusCode::NOT_FOUND, "account not found".into())),
		_ => Err((StatusCode::UNAUTHORIZED, "key is not active".into())),
	}
}

// The session identifies a key. Derive permissions and any returned grants
// from the same, freshly loaded roles head and the same clock reading.
struct Authority {
	account: AccountId,
	now: i64,
	roles: Option<RolesState>,
	access: Access,
}

async fn authority(state: &AppState, account: AccountId) -> Result<Authority, ApiError> {
	let roles = state.accounts.roles().await.map_err(ledger_error)?;
	let now = state.clock.now_unix();
	let access = RolesState::access(state.accounts.rules(), roles.as_ref(), &account, now);
	Ok(Authority { account, now, roles, access })
}

async fn require(
	state: &AppState,
	headers: &HeaderMap,
	allowed: impl FnOnce(&Access) -> bool,
) -> Result<Authority, ApiError> {
	let auth = headers
		.get(header::AUTHORIZATION)
		.and_then(|v| v.to_str().ok())
		.ok_or((StatusCode::UNAUTHORIZED, "missing authorization".into()))?;
	let token = auth
		.strip_prefix("Bearer ")
		.ok_or((StatusCode::UNAUTHORIZED, "expected bearer token".into()))?;
	let session = state
		.sessions
		.get(token, state.clock.now_unix())
		.ok_or((StatusCode::UNAUTHORIZED, "invalid session".into()))?;
	require_active_key(state, &session.account_id, &session.vk).await?;
	let auth = authority(state, session.account_id).await?;
	if !allowed(&auth.access) {
		return Err((StatusCode::FORBIDDEN, "insufficient privileges".into()));
	}
	Ok(auth)
}

/// Shop uses the same short-lived challenge session and active account key.
pub(crate) async fn shopper(
	state: &AppState,
	headers: &HeaderMap,
) -> Result<AccountId, StatusCode> {
	require(state, headers, |_| true)
		.await
		.map(|auth| auth.account)
		.map_err(|e| e.0)
}

async fn require_edit(state: &AppState, headers: &HeaderMap, id: &str) -> Result<(), ApiError> {
	require(state, headers, |a| a.edit_all || a.edit.iter().any(|scope| scope == id)).await?;
	Ok(())
}

#[derive(Deserialize)]
struct AccessQuery {
	account: Option<AccountId>,
}

#[derive(Serialize)]
struct AccessView {
	labels: std::collections::BTreeMap<String, String>,
	chain: String,
	seq: u64,
	head: String,
	now: i64,
	account_id: AccountId,
	access: Access,
	grants: Vec<Grant>,
	lookup: Option<AccountId>,
}

async fn get_access(
	State(state): State<AppState>,
	headers: HeaderMap,
	Query(query): Query<AccessQuery>,
) -> Result<Json<AccessView>, ApiError> {
	let auth = require(&state, &headers, |a| a.manage).await?;
	if let Some(account) = query.account {
		if state.accounts.state(&account).await.map_err(ledger_error)?.is_none() {
			return Err((StatusCode::NOT_FOUND, "account not found".into()));
		}
	}
	let (seq, head, grants) = match auth.roles {
		Some(roles) => {
			let grants = roles.visible_grants(state.accounts.rules(), &auth.account, auth.now);
			(roles.next_seq, roles.head, grants)
		}
		None => (0, GENESIS_PREV.into(), Vec::new()),
	};
	// Only resolve public labels for accounts visible to this caller.
	let mut ids = std::collections::BTreeSet::from([auth.account.to_hex()]);
	if let Some(id) = query.account {
		ids.insert(id.to_hex());
	}
	for grant in &grants {
		ids.insert(grant.account.clone());
		ids.insert(grant.grantor.clone());
		ids.extend(grant.revoked_by.iter().cloned());
	}
	let mut labels = std::collections::BTreeMap::new();
	for hex in ids {
		let Ok(id) = AccountId::from_hex(&hex) else { continue };
		if let Ok(Some(profile)) = state.accounts.state(&id).await {
			if !profile.label.trim().is_empty() {
				labels.insert(hex, profile.label);
			}
		}
	}
	Ok(Json(AccessView {
		labels,
		chain: state.accounts.chain().to_owned(),
		seq,
		head,
		now: auth.now,
		account_id: auth.account,
		access: auth.access,
		grants,
		lookup: query.account,
	}))
}

async fn get_roles(
	State(state): State<AppState>,
	headers: HeaderMap,
) -> Result<Json<RolesView>, ApiError> {
	let auth = require(&state, &headers, |a| a.admin).await?;
	Ok(Json(RolesState::view_at(auth.roles.as_ref(), auth.now)))
}

async fn challenge(
	State(state): State<AppState>,
	Json(body): Json<ChallengeRequest>,
) -> Result<Json<ChallengeResponse>, (StatusCode, String)> {
	let account_id = AccountId::from_hex(body.account_id.trim())
		.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
	let vk = vk_from_hex(&body.vk_hex)?;
	require_active_key(&state, &account_id, &vk).await?;
	let mut nonce = [0u8; 32];
	use rand::RngCore;
	rand::thread_rng().fill_bytes(&mut nonce);
	let challenge_id = hex::encode(nonce);
	let payload =
		AuthChallengePayload::new(account_id, vk, challenge_id, nonce, state.clock.now_unix());
	state
		.challenges
		.lock()
		.expect("challenges")
		.insert(payload.challenge_id.clone(), payload.clone());
	Ok(Json(ChallengeResponse { payload }))
}

async fn session(
	State(state): State<AppState>,
	Json(body): Json<AuthChallengeResponse>,
) -> Result<Json<SessionView>, (StatusCode, String)> {
	let issued = {
		let mut map = state.challenges.lock().expect("challenges");
		map.remove(&body.payload.challenge_id)
			.ok_or((StatusCode::UNAUTHORIZED, "unknown challenge".into()))?
	};
	verify_auth_challenge(&issued, &body, state.clock.now_unix())
		.map_err(|e| (StatusCode::UNAUTHORIZED, e.to_string()))?;
	require_active_key(&state, &issued.account_id, &issued.vk).await?;
	bootstrap(&state, issued.account_id).await?;
	let auth = authority(&state, issued.account_id).await?;
	let session = state.sessions.issue(issued.account_id, issued.vk, auth.now);
	Ok(Json(SessionView {
		token: session.token,
		account_id: session.account_id.to_hex(),
		is_admin: auth.access.admin,
		access: auth.access,
		expires_at_unix: session.expires_at_unix,
	}))
}

/// Legacy rows and the pinned ID are migration inputs only. The operator
/// checks the full grant history before signing, including revoked grants.
/// First-login bootstrap additionally requires an empty stream at commit.
async fn bootstrap(state: &AppState, account: AccountId) -> Result<(), ApiError> {
	let pinned = state
		.bootstrap_admin
		.as_ref()
		.is_some_and(|id| AccountId::from_hex(id.trim()).ok() == Some(account));
	let legacy = state.store.has_role(&account, ROLE_ADMIN).await.map_err(store_error)?;
	if pinned || legacy {
		state.accounts.bootstrap_grant(account, false).await.map_err(ledger_error)?;
	} else if state.bootstrap_admin.is_none()
		&& state.allow_first_admin
		&& state.store.admin_count().await.map_err(store_error)? == 0
	{
		state.accounts.bootstrap_grant(account, true).await.map_err(ledger_error)?;
	}
	Ok(())
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<MeView>, ApiError> {
	let auth = require(&state, &headers, |_| true).await?;
	Ok(Json(MeView {
		account_id: auth.account.to_hex(),
		is_admin: auth.access.admin,
		access: auth.access,
	}))
}

async fn vocabulary(
	State(state): State<AppState>,
	headers: HeaderMap,
) -> Result<Json<Vec<VocabView>>, (StatusCode, String)> {
	require(&state, &headers, |a| a.elevated).await?;
	Ok(Json(
		VOCABULARY
			.iter()
			.map(|e| VocabView {
				key: e.key,
				label: e.label,
				group: match e.group {
					apa_kan_core::vocabulary::VocabGroup::Color => "color",
					apa_kan_core::vocabulary::VocabGroup::RingType => "type",
					apa_kan_core::vocabulary::VocabGroup::Emblem => "emblem",
					apa_kan_core::vocabulary::VocabGroup::Marks => "marks",
				},
			})
			.collect(),
	))
}

fn character_view(rec: CharacterRecord, embedding: Option<SparseCharacterRow>) -> CharacterView {
	CharacterView {
		character_id: rec.character_id,
		display_name: rec.display_name,
		has_image: rec.image_png.is_some(),
		created_at_unix: rec.created_at_unix,
		embedding: embedding.map(|row| row.to_json_value()),
	}
}

async fn live_embedding(
	state: &AppState,
	id: &str,
	version: u16,
) -> Result<Option<SparseCharacterRow>, (StatusCode, String)> {
	let tables = state.store.load_tables(version).await.ok();
	Ok(tables.and_then(|t| t.embedding_rows().iter().find(|r| r.id == id).cloned()))
}

async fn list_characters(
	State(state): State<AppState>,
	headers: HeaderMap,
) -> Result<Json<Vec<CharacterView>>, (StatusCode, String)> {
	require(&state, &headers, |a| a.elevated).await?;
	let pointer = state.store.pass_pointer().await.map_err(store_error)?;
	let tables = state.store.load_tables(pointer.draft_version).await.map_err(store_error)?;
	let rows = state.store.list_characters().await.map_err(store_error)?;
	let mut out = Vec::new();
	for rec in rows {
		let emb = tables.embedding_rows().iter().find(|row| row.id == rec.character_id).cloned();
		out.push(character_view(rec, emb));
	}
	Ok(Json(out))
}

async fn create_character(
	State(state): State<AppState>,
	headers: HeaderMap,
	Json(body): Json<NewCharacterBody>,
) -> Result<Json<CharacterView>, (StatusCode, String)> {
	require(&state, &headers, |a| a.create).await?;
	// Every new character must be addressable by an editor grant.
	if !Privilege::CharacterEditor.valid_scope(Some(&body.character_id)) {
		return Err((StatusCode::BAD_REQUEST, "invalid character ID".into()));
	}
	if state
		.store
		.get_character(&body.character_id)
		.await
		.map_err(store_error)?
		.is_some()
	{
		return Err((StatusCode::CONFLICT, "That character ID already exists.".into()));
	}
	let rec = CharacterRecord {
		character_id: body.character_id,
		display_name: body.display_name,
		image_png: None,
		created_at_unix: state.clock.now_unix(),
	};
	state.store.upsert_character(rec.clone()).await.map_err(store_error)?;
	Ok(Json(character_view(rec, None)))
}

async fn get_character(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
) -> Result<Json<CharacterView>, (StatusCode, String)> {
	require(&state, &headers, |a| a.elevated).await?;
	let rec = state
		.store
		.get_character(&id)
		.await
		.map_err(store_error)?
		.ok_or((StatusCode::NOT_FOUND, "not found".into()))?;
	let pointer = state.store.pass_pointer().await.map_err(store_error)?;
	let emb = live_embedding(&state, &id, pointer.draft_version).await?;
	Ok(Json(character_view(rec, emb)))
}

async fn update_character(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
	Json(body): Json<NewCharacterBody>,
) -> Result<Json<CharacterView>, (StatusCode, String)> {
	require_edit(&state, &headers, &id).await?;
	if id != body.character_id {
		return Err((StatusCode::BAD_REQUEST, "character_id mismatch".into()));
	}
	let existing = state
		.store
		.get_character(&id)
		.await
		.map_err(store_error)?
		.ok_or((StatusCode::NOT_FOUND, "not found".into()))?;
	let rec = CharacterRecord {
		character_id: id.clone(),
		display_name: body.display_name,
		image_png: existing.image_png,
		created_at_unix: existing.created_at_unix,
	};
	state.store.upsert_character(rec.clone()).await.map_err(store_error)?;
	let pointer = state.store.pass_pointer().await.map_err(store_error)?;
	let emb = live_embedding(&state, &id, pointer.draft_version).await?;
	Ok(Json(character_view(rec, emb)))
}

async fn set_embedding(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
	Json(body): Json<EmbeddingBody>,
) -> Result<Json<CharacterView>, (StatusCode, String)> {
	require_edit(&state, &headers, &id).await?;
	let rec = state
		.store
		.get_character(&id)
		.await
		.map_err(store_error)?
		.ok_or((StatusCode::NOT_FOUND, "not found".into()))?;
	let mut row =
		SparseCharacterRow::from_json_value(&body.row).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
	row.id = id.clone();
	row.validate().map_err(|e| (StatusCode::BAD_REQUEST, e))?;
	state.store.upsert_draft_embedding(row.clone()).await.map_err(store_error)?;
	Ok(Json(character_view(rec, Some(row))))
}

async fn get_image(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
) -> Result<(HeaderMap, Vec<u8>), (StatusCode, String)> {
	require(&state, &headers, |a| a.elevated).await?;
	let rec = state
		.store
		.get_character(&id)
		.await
		.map_err(store_error)?
		.ok_or((StatusCode::NOT_FOUND, "not found".into()))?;
	let png = rec.image_png.ok_or((StatusCode::NOT_FOUND, "no image".into()))?;
	let mut headers = HeaderMap::new();
	headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
	Ok((headers, png))
}

async fn put_image(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
	mut multipart: Multipart,
) -> Result<Json<CharacterView>, (StatusCode, String)> {
	require_edit(&state, &headers, &id).await?;
	let rec = state
		.store
		.get_character(&id)
		.await
		.map_err(store_error)?
		.ok_or((StatusCode::NOT_FOUND, "not found".into()))?;
	let mut png = None;
	while let Some(field) = multipart
		.next_field()
		.await
		.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
	{
		if field.name() == Some("image") || field.name() == Some("file") || png.is_none() {
			let bytes =
				field.bytes().await.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
			png = Some(bytes.to_vec());
		}
	}
	let png = png.ok_or((StatusCode::BAD_REQUEST, "missing image field".into()))?;
	if png.len() > MAX_PNG_BYTES {
		return Err((StatusCode::BAD_REQUEST, "image too large".into()));
	}
	if !png.starts_with(PNG_MAGIC) {
		return Err((StatusCode::BAD_REQUEST, "not a PNG".into()));
	}
	// The client can stall a multipart upload past expiry or revocation.
	require_edit(&state, &headers, &id).await?;
	state.store.set_character_image(&id, png).await.map_err(store_error)?;
	let pointer = state.store.pass_pointer().await.map_err(store_error)?;
	let emb = live_embedding(&state, &id, pointer.draft_version).await?;
	Ok(Json(character_view(rec, emb)))
}

async fn get_pass(
	State(state): State<AppState>,
	headers: HeaderMap,
) -> Result<Json<PassView>, (StatusCode, String)> {
	require(&state, &headers, |a| a.elevated).await?;
	pass_view(&state).await
}

async fn pass_view(state: &AppState) -> Result<Json<PassView>, ApiError> {
	let pointer = state.store.pass_pointer().await.map_err(store_error)?;
	let tables = state.store.load_tables(pointer.draft_version).await.map_err(store_error)?;
	Ok(Json(PassView {
		draft_version: pointer.draft_version,
		published_version: pointer.published_version,
		tau: tables.tau(),
		k: tables.k(),
		fallback: tables.fallback_ids().to_vec(),
	}))
}

async fn publish(
	State(state): State<AppState>,
	headers: HeaderMap,
) -> Result<Json<PassView>, (StatusCode, String)> {
	require(&state, &headers, |a| a.publish).await?;
	state.store.publish_draft().await.map_err(store_error)?;
	pass_view(&state).await
}

async fn set_config(
	State(state): State<AppState>,
	headers: HeaderMap,
	Json(body): Json<ConfigBody>,
) -> Result<Json<PassView>, (StatusCode, String)> {
	require(&state, &headers, |a| a.publish).await?;
	state.store.set_draft_config(body.tau, body.k).await.map_err(store_error)?;
	pass_view(&state).await
}

async fn set_fallback(
	State(state): State<AppState>,
	headers: HeaderMap,
	Json(body): Json<FallbackBody>,
) -> Result<Json<PassView>, (StatusCode, String)> {
	require(&state, &headers, |a| a.publish).await?;
	state.store.set_draft_fallback(body.ids).await.map_err(store_error)?;
	pass_view(&state).await
}

async fn set_specific(
	State(state): State<AppState>,
	headers: HeaderMap,
	Json(body): Json<SpecificBody>,
) -> Result<Json<PassView>, (StatusCode, String)> {
	require(&state, &headers, |a| a.publish).await?;
	let mut maps = std::collections::BTreeMap::new();
	for v in body.maps {
		let (key, chars) = apa_kan_core::character_pass::CoreKey::from_map_json(&v)
			.map_err(|e| (StatusCode::BAD_REQUEST, e))?;
		maps.insert(key, chars);
	}
	state.store.set_draft_specific(maps).await.map_err(store_error)?;
	pass_view(&state).await
}

async fn preview(
	State(state): State<AppState>,
	headers: HeaderMap,
	Json(body): Json<PreviewBody>,
) -> Result<Json<Vec<NeighborView>>, (StatusCode, String)> {
	require(&state, &headers, |a| a.elevated).await?;
	let pointer = state.store.pass_pointer().await.map_err(store_error)?;
	let version = body.version.unwrap_or(pointer.draft_version);
	let tables = state.store.load_tables(version).await.map_err(store_error)?;
	let query = if let Some(row) = body.row {
		let parsed =
			SparseCharacterRow::from_json_value(&row).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
		encode_character(&parsed)
	} else if let Some(core) = body.core_tile {
		let tile = parse_core_preview(&core)?;
		encode_tile(&tile)
	} else {
		return Err((StatusCode::BAD_REQUEST, "row or core_tile required".into()));
	};
	if query.len() != EMBED_DIM {
		return Err((StatusCode::BAD_REQUEST, "bad vector".into()));
	}
	let tau = body.tau.unwrap_or(tables.tau());
	let mut hits = state
		.store
		.nearest(version, &query, tau, body.k.or(Some(8)))
		.await
		.map_err(store_error)?;
	if hits.is_empty() {
		hits = neighborhood(&tables, &query)
			.into_iter()
			.map(|h| apa_kan_store::AnnHit { character_id: h.id, cosine: h.cosine })
			.collect();
	}
	Ok(Json(
		hits.into_iter()
			.map(|h| NeighborView { character_id: h.character_id, cosine: h.cosine })
			.collect(),
	))
}

fn parse_core_preview(p: &CoreTilePreview) -> Result<CoreTile, (StatusCode, String)> {
	let mut rings = Vec::new();
	let mut ring_type = Vec::new();
	for (c, t) in &p.rings {
		rings.push(TileColor::parse(c).map_err(|e| (StatusCode::BAD_REQUEST, e))?);
		ring_type.push(RingType::parse(t).map_err(|e| (StatusCode::BAD_REQUEST, e))?);
	}
	Ok(CoreTile {
		ring_type,
		rings,
		dots: p.dots,
		capture: CaptureMark::parse(&p.capture).map_err(|e| (StatusCode::BAD_REQUEST, e))?,
		emblem: Emblem::parse(&p.emblem).map_err(|e| (StatusCode::BAD_REQUEST, e))?,
	})
}

async fn list_tiles(
	State(state): State<AppState>,
	headers: HeaderMap,
	Query(q): Query<TileQuery>,
) -> Result<Json<Vec<TileView>>, (StatusCode, String)> {
	require(&state, &headers, |a| a.tiles).await?;
	let rows = state
		.store
		.list_issued(TileFilter {
			character_id: q.character,
			core_tile_id: q.core_tile,
			tile_type_id: q.tile_type,
			account_id: None,
			limit: Some(q.limit.unwrap_or(100).min(if q.preview { 32 } else { u32::MAX })),
			newest_first: q.newest_first,
			offset: q.offset,
		})
		.await
		.map_err(store_error)?;
	let mut tiles: Vec<_> = rows.into_iter().map(tile_view).collect();
	// Resolve only the displayed page. Many grants share the same core.
	if q.preview {
		let mut cores = std::collections::HashMap::new();
		for tile in &mut tiles {
			if tile.core_tile_id.is_empty() {
				continue;
			}
			if !cores.contains_key(&tile.core_tile_id) {
				let core =
					state.store.get_core_tile(&tile.core_tile_id).await.map_err(store_error)?;
				cores.insert(tile.core_tile_id.clone(), core);
			}
			tile.core.clone_from(&cores[&tile.core_tile_id]);
		}
	}
	Ok(Json(tiles))
}

fn tile_view(t: TileInstanceRow) -> TileView {
	TileView {
		instance_id: t.instance_id,
		core: None,
		account_id: t.account_id.to_hex(),
		tile_kind_id: t.tile_kind_id,
		origin: t.origin,
		generation_id: t.generation_id,
		core_tile_id: t.core_tile_id,
		tile_type_id: t.tile_type_id,
		character_id: t.character_id,
		pass_version: t.pass_version,
	}
}

pub async fn seed_if_needed(state: &AppState) -> Result<(), StoreError> {
	seed_bundled_v1(state.store.as_ref(), state.clock.now_unix()).await
}
