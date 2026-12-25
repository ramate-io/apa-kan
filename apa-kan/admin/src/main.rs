mod access;
mod client;
mod packs;
mod style;
mod ui;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use serde::Deserialize;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use apa_kan_account::crypto::Seed;
use client::Api;
use ui::{Body, Page};

#[derive(Clone)]
struct AppState {
	api: Api,
	sessions: Arc<Mutex<HashMap<String, UserSession>>>,
}

#[derive(Clone)]
struct UserSession {
	token: String,
	account_id: String,
	key_id: apa_kan_account::AccountId,
	csrf: String,
	message: Arc<Mutex<Option<String>>>,
	pending: Arc<Mutex<Option<access::Pending>>>,
	pack_review: Arc<Mutex<Option<packs::Review>>>,
}

impl UserSession {
	fn new(token: String, account_id: String, key_id: apa_kan_account::AccountId) -> Self {
		Self {
			token,
			account_id,
			key_id,
			csrf: uuid::Uuid::new_v4().to_string(),
			message: Default::default(),
			pending: Default::default(),
			pack_review: Default::default(),
		}
	}
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();
	let root =
		std::env::var("APA_KAN_SERVER_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
	let state = AppState { api: Api::new(root), sessions: Arc::new(Mutex::new(HashMap::new())) };
	let app = Router::new()
		.route("/", get(home))
		.route("/login", post(login))
		.route("/logout", get(logout))
		.route("/characters", get(characters).post(add_character))
		.route("/characters/{id}", get(character).post(save_character))
		.route("/characters/{id}/embedding", post(save_embedding))
		.route("/characters/{id}/image", post(upload_image))
		.route("/proxy/characters/{id}/image", get(proxy_image))
		.route("/access", get(access::panel))
		.route("/access/review", post(access::review))
		.route("/access/sign", post(access::sign))
		.route("/tiles", get(tiles))
		.route("/packs", get(packs::panel).post(packs::save))
		.route("/packs/confirm", post(packs::confirm))
		.route("/pass", get(pass))
		.route("/pass/config", post(save_tau))
		.route("/pass/publish", post(publish))
		.layer(axum::middleware::map_response(private_response))
		.route("/assets/{name}", get(style::asset))
		.with_state(state);
	let port: u16 = std::env::var("ADMIN_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3000);
	let addr = SocketAddr::from(([0, 0, 0, 0], port));
	let listener = TcpListener::bind(addr).await?;
	tracing::info!(%addr, "apa-kan-admin listening");
	axum::serve(listener, app).await?;
	Ok(())
}

async fn private_response(mut response: Response) -> Response {
	let headers = response.headers_mut();
	headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
	headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"));
	headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
	headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
	response
}

fn cloud_run() -> bool {
	std::env::var_os("K_SERVICE").is_some()
}

// Cloud Run terminates TLS upstream. The __Host- prefix prevents a sibling
// subdomain from setting a session cookie for the admin host.
fn cookie_prefix(secure: bool) -> &'static str {
	if secure {
		"__Host-ododo-admin="
	} else {
		"aka="
	}
}

fn session_cookie(sid: &str, secure: bool) -> String {
	let mut cookie = format!("{}{sid}; Path=/; HttpOnly; SameSite=Lax", cookie_prefix(secure));
	if secure {
		cookie.push_str("; Secure");
	}
	if sid.is_empty() {
		cookie.push_str("; Max-Age=0");
	}
	cookie
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
	let raw = headers.get(header::COOKIE)?.to_str().ok()?;
	raw.split(';').find_map(|part| {
		let part = part.trim();
		part.strip_prefix(cookie_prefix(cloud_run())).map(|s| s.to_string())
	})
}

fn session_of(state: &AppState, headers: &HeaderMap) -> Option<UserSession> {
	let token = cookie_token(headers)?;
	let map = state.sessions.lock().ok()?;
	map.get(&token).cloned()
}

fn html(page: Page) -> Html<String> {
	Html(ui::render(page))
}

async fn home(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
	if session_of(&state, &headers).is_some() {
		return Redirect::to("/characters").into_response();
	}
	html(Page {
		title: "Sign in".into(),
		active: "login".into(),
		access: None,
		flash: None,
		body: Body::Login { error: None },
	})
	.into_response()
}

#[derive(Deserialize)]
struct LoginForm {
	account_id: Option<String>,
	seed_hex: String,
}

fn decode_seed(input: String) -> Result<Seed, String> {
	let key = zeroize::Zeroizing::new(input);
	let mut seed = Seed::from_bytes([0; 32]);
	hex::decode_to_slice(key.trim(), &mut seed.0).map_err(|_| "Invalid signing key.".to_owned())?;
	Ok(seed)
}

async fn login(State(state): State<AppState>, Form(form): Form<LoginForm>) -> impl IntoResponse {
	let Ok(seed) = decode_seed(form.seed_hex) else {
		return html(Page {
			title: "Sign in".into(),
			active: "login".into(),
			access: None,
			flash: None,
			body: Body::Login {
				error: Some("Enter a signing key with 64 hexadecimal characters.".into()),
			},
		})
		.into_response();
	};
	match state.api.sign_in(&seed, form.account_id.as_deref()).await {
		Ok((account_id, token, key_id, elevated)) => {
			if !elevated {
				return html(Page {
					title: "Sign in".into(),
					active: "login".into(),
					access: None,
					flash: None,
					body: Body::Login {
						error: Some(format!("Account {account_id} has no admin access.")),
					},
				})
				.into_response();
			}
			let sid = uuid::Uuid::new_v4().to_string();
			state
				.sessions
				.lock()
				.expect("sessions")
				.insert(sid.clone(), UserSession::new(token, account_id, key_id));
			([(header::SET_COOKIE, session_cookie(&sid, cloud_run()))], Redirect::to("/characters"))
				.into_response()
		}
		Err(err) => html(Page {
			title: "Sign in".into(),
			active: "login".into(),
			access: None,
			flash: None,
			body: Body::Login { error: Some(err) },
		})
		.into_response(),
	}
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
	if let Some(sid) = cookie_token(&headers) {
		state.sessions.lock().expect("sessions").remove(&sid);
	}
	([(header::SET_COOKIE, session_cookie("", cloud_run()))], Redirect::to("/"))
}

fn need_session(state: &AppState, headers: &HeaderMap) -> Result<UserSession, Redirect> {
	session_of(state, headers).ok_or_else(|| Redirect::to("/"))
}

async fn characters(
	State(state): State<AppState>,
	headers: HeaderMap,
	Query(q): Query<FlashQ>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let Some(access) = access::permissions(&state, &sess).await else {
		return Redirect::to("/logout").into_response();
	};
	match state.api.get(&sess.token, "/v1/admin/characters").await {
		Ok(rows) => html(Page {
			title: "Characters".into(),
			active: "characters".into(),
			access: Some(access),
			flash: q.flash,
			body: Body::Characters { rows },
		})
		.into_response(),
		Err(err) => (StatusCode::BAD_GATEWAY, err).into_response(),
	}
}

#[derive(Deserialize)]
struct NewChar {
	character_id: String,
	display_name: String,
}

async fn add_character(
	State(state): State<AppState>,
	headers: HeaderMap,
	Form(form): Form<NewChar>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let result = state
		.api
		.send_json(
			&sess.token,
			reqwest::Method::POST,
			"/v1/admin/characters",
			&serde_json::json!({
				"character_id": form.character_id,
				"display_name": form.display_name,
			}),
		)
		.await;
	match result {
		Ok(_) => feedback(&format!("/characters/{}", form.character_id), Ok("Character created.")),
		Err(err) => feedback("/characters", Err(err)),
	}
}

fn feedback(path: &str, result: Result<&str, String>) -> Response {
	let message = match result {
		Ok(text) => text.to_owned(),
		Err(error) => format!("!{error}"),
	};
	Redirect::to(&format!("{path}?flash={}", urlencoding_lite(&message))).into_response()
}

// Match API IDs to their actual catalog labels and artwork availability.
async fn catalog(state: &AppState, token: &str) -> serde_json::Value {
	let mut lookup = serde_json::json!({});
	if let Ok(serde_json::Value::Array(rows)) = state.api.get(token, "/v1/admin/characters").await {
		for row in rows {
			if let Some(id) = row["character_id"].as_str() {
				lookup[id] = serde_json::json!({"display_name": row["display_name"], "has_image":row["has_image"]});
			}
		}
	}
	lookup
}

#[derive(Deserialize)]
struct FlashQ {
	flash: Option<String>,
}

async fn character(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
	Query(q): Query<FlashQ>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let Some(access) = access::permissions(&state, &sess).await else {
		return Redirect::to("/logout").into_response();
	};
	let path = format!("/v1/admin/characters/{id}");
	let (detail, vocab, pass, catalog) = tokio::join!(
		state.api.get(&sess.token, &path),
		state.api.get(&sess.token, "/v1/admin/vocabulary"),
		state.api.get(&sess.token, "/v1/admin/pass"),
		catalog(&state, &sess.token)
	);
	let mut detail = match detail {
		Ok(v) => v,
		Err(err) => return (StatusCode::BAD_GATEWAY, err).into_response(),
	};
	if let Ok(pass) = pass {
		detail["draft_version"] = pass["draft_version"].clone();
		detail["published_version"] = pass["published_version"].clone();
	}
	let vocab = vocab.unwrap_or(serde_json::json!([]));
	let mut preview = if let Some(row) = detail.get("embedding").filter(|r| !r.is_null()) {
		state
			.api
			.send_json(
				&sess.token,
				reqwest::Method::POST,
				"/v1/admin/preview",
				&serde_json::json!({ "row": row, "k": 8 }),
			)
			.await
			.unwrap_or(serde_json::json!([]))
	} else {
		serde_json::json!([])
	};
	if let Some(rows) = preview.as_array_mut() {
		for hit in rows {
			let info = &catalog[hit["character_id"].as_str().unwrap_or_default()];
			hit["has_image"] = info["has_image"].clone();
			hit["display_name"] = info["display_name"].clone();
		}
	}
	html(Page {
		title: id.clone(),
		active: "characters".into(),
		access: Some(access),
		flash: q.flash,
		body: Body::Character { id, detail, vocab, preview },
	})
	.into_response()
}

#[derive(Deserialize)]
struct NameForm {
	display_name: String,
}

async fn save_character(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
	Form(form): Form<NameForm>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let result = state
		.api
		.send_json(
			&sess.token,
			reqwest::Method::PUT,
			&format!("/v1/admin/characters/{id}"),
			&serde_json::json!({ "character_id": id, "display_name": form.display_name }),
		)
		.await;
	feedback(&format!("/characters/{id}"), result.map(|_| "Name saved."))
}

async fn save_embedding(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
	Form(form): Form<HashMap<String, String>>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let mut row = serde_json::json!({ "id": id });
	for (key, value) in form {
		let Ok(weight) = value.parse::<f32>() else { continue };
		if weight == 0.0 {
			continue;
		}
		let parts: Vec<&str> = key.split('.').collect();
		match parts.as_slice() {
			["color", c] => {
				row["color"][c] = serde_json::json!(weight);
			}
			["type", t] => {
				row["type"][t] = serde_json::json!(weight);
			}
			["emblem", e] => {
				row["emblem"][e] = serde_json::json!(weight);
			}
			["marks", "n_rings"] => row["marks"]["n_rings"] = serde_json::json!(weight),
			["marks", "dots"] => row["marks"]["dots"] = serde_json::json!(weight),
			["marks", "capture", c] => row["marks"]["capture"][c] = serde_json::json!(weight),
			_ => {}
		}
	}
	let result = state
		.api
		.send_json(
			&sess.token,
			reqwest::Method::PUT,
			&format!("/v1/admin/characters/{id}/embedding"),
			&serde_json::json!({ "row": row }),
		)
		.await;
	feedback(&format!("/characters/{id}"), result.map(|_| "Draft attributes saved."))
}

fn urlencoding_lite(s: &str) -> String {
	let mut out = String::new();
	for b in s.as_bytes() {
		match b {
			b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
				out.push(*b as char);
			}
			_ => out.push_str(&format!("%{b:02X}")),
		}
	}
	out
}

async fn upload_image(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
	mut multipart: Multipart,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let path = format!("/characters/{id}");
	while let Ok(Some(field)) = multipart.next_field().await {
		if field.name() == Some("image") {
			if let Ok(bytes) = field.bytes().await {
				let result = state.api.upload_png(&sess.token, &id, bytes.to_vec()).await;
				return feedback(&path, result.map(|_| "Image saved."));
			}
		}
	}
	feedback(&path, Err("Choose a PNG smaller than 2 MB.".into()))
}

async fn proxy_image(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(id): Path<String>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return StatusCode::UNAUTHORIZED.into_response();
	};
	match reqwest::Client::new()
		.get(format!("{}/v1/admin/characters/{id}/image", state.api.root))
		.header("Authorization", format!("Bearer {}", sess.token))
		.send()
		.await
	{
		Ok(resp) if resp.status().is_success() => {
			let bytes = resp.bytes().await.unwrap_or_default();
			([(header::CONTENT_TYPE, "image/png")], bytes).into_response()
		}
		_ => StatusCode::NOT_FOUND.into_response(),
	}
}

const TILES_PER_PAGE: u32 = 7;

#[derive(Deserialize)]
struct TileQ {
	character: Option<String>,
	core_tile: Option<String>,
	tile_type: Option<String>,
	order: Option<String>,
	page: Option<u32>,
}

async fn tiles(
	State(state): State<AppState>,
	headers: HeaderMap,
	Query(q): Query<TileQ>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let Some(access) = access::permissions(&state, &sess).await else {
		return Redirect::to("/logout").into_response();
	};
	if !access.tiles {
		return Redirect::to("/characters").into_response();
	}
	let page = q.page.unwrap_or(1).max(1);
	let newest = q.order.as_deref() != Some("oldest");
	// Fetch one extra row to decide whether there is another page.
	let mut path = format!(
		"/v1/admin/tiles?preview=true&limit={}&offset={}&newest_first={newest}",
		TILES_PER_PAGE + 1,
		(page - 1).saturating_mul(TILES_PER_PAGE),
	);
	for (key, value) in
		[("character", &q.character), ("core_tile", &q.core_tile), ("tile_type", &q.tile_type)]
	{
		if let Some(v) = value.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
			path.push_str(&format!("&{key}={}", urlencoding_lite(v)));
		}
	}
	let (tiles, characters) = tokio::join!(
		state.api.get(&sess.token, &path),
		state.api.get(&sess.token, "/v1/admin/characters")
	);
	match tiles {
		Ok(items) => html(Page {
			title: "Issued tiles".into(),
			active: "tiles".into(),
			access: Some(access),
			flash: None,
			body: Body::Tiles {
				rows: serde_json::json!({
					"items": items, "characters": characters.ok(), "page": page, "newest": newest,
				}),
				character: q.character.unwrap_or_default().trim().into(),
				core: q.core_tile.unwrap_or_default().trim().into(),
				tile_type: q.tile_type.unwrap_or_default().trim().into(),
			},
		})
		.into_response(),
		Err(err) => (StatusCode::BAD_GATEWAY, err).into_response(),
	}
}

async fn pass(
	State(state): State<AppState>,
	headers: HeaderMap,
	Query(q): Query<FlashQ>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let Some(access) = access::permissions(&state, &sess).await else {
		return Redirect::to("/logout").into_response();
	};
	let (pass, catalog) =
		tokio::join!(state.api.get(&sess.token, "/v1/admin/pass"), catalog(&state, &sess.token));
	match pass {
		Ok(mut pass) => {
			pass["catalog"] = catalog;
			html(Page {
				title: "Pass version".into(),
				active: "pass".into(),
				access: Some(access),
				flash: q.flash,
				body: Body::Pass { pass },
			})
			.into_response()
		}
		Err(err) => (StatusCode::BAD_GATEWAY, err).into_response(),
	}
}

#[derive(Deserialize)]
struct TauForm {
	tau: f32,
}

async fn save_tau(
	State(state): State<AppState>,
	headers: HeaderMap,
	Form(form): Form<TauForm>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	if !(0.0..=1.0).contains(&form.tau) {
		return feedback("/pass", Err("Choose a threshold between 0 and 1.".into()));
	}
	let pass = match state.api.get(&sess.token, "/v1/admin/pass").await {
		Ok(value) => value,
		Err(e) => return feedback("/pass", Err(e)),
	};
	if pass["tau"].as_f64().map(|v| v as f32) == Some(form.tau) {
		return feedback("/pass", Ok("The threshold is unchanged."));
	}
	let result = state
		.api
		.send_json(
			&sess.token,
			reqwest::Method::PUT,
			"/v1/admin/pass/config",
			&serde_json::json!({ "tau": form.tau, "k": pass["k"] }),
		)
		.await;
	feedback("/pass", result.map(|_| "Draft threshold saved."))
}

#[derive(Deserialize)]
struct Review {
	version: u64,
	tau: f32,
}

async fn publish(
	State(state): State<AppState>,
	headers: HeaderMap,
	Form(review): Form<Review>,
) -> impl IntoResponse {
	let Ok(sess) = need_session(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let pass = match state.api.get(&sess.token, "/v1/admin/pass").await {
		Ok(value) => value,
		Err(e) => return feedback("/pass", Err(e)),
	};
	if pass["draft_version"] != review.version
		|| pass["published_version"] == review.version
		|| pass["tau"].as_f64().map(|v| v as f32) != Some(review.tau)
	{
		return feedback(
			"/pass",
			Err("The pass changed. Review the current draft before publishing.".into()),
		);
	}
	let result = state
		.api
		.send_json(
			&sess.token,
			reqwest::Method::POST,
			"/v1/admin/pass/publish",
			&serde_json::json!({}),
		)
		.await;
	feedback("/pass", result.map(|_| "Draft published."))
}

#[cfg(test)]
mod security_tests {
	use super::*;

	#[test]
	fn secure_cookie_is_host_scoped_and_local_http_still_works() {
		let issued = session_cookie("test", true);
		assert_eq!(issued, "__Host-ododo-admin=test; Path=/; HttpOnly; SameSite=Lax; Secure");
		assert_eq!(
			session_cookie("", true),
			"__Host-ododo-admin=; Path=/; HttpOnly; SameSite=Lax; Secure; Max-Age=0"
		);
		assert_eq!(session_cookie("test", false), "aka=test; Path=/; HttpOnly; SameSite=Lax");
	}

	#[tokio::test]
	async fn sign_out_revokes_panel_session_and_prevents_caching() {
		let state =
			AppState { api: Api::new("http://127.0.0.1".to_owned()), sessions: Default::default() };
		state.sessions.lock().unwrap().insert(
			"test".into(),
			UserSession::new("test".into(), "admin".into(), apa_kan_account::AccountId([0; 32])),
		);
		let mut headers = HeaderMap::new();
		headers.insert(
			header::COOKIE,
			format!("other=x; {}test", cookie_prefix(cloud_run())).parse().unwrap(),
		);
		assert!(session_of(&state, &headers).is_some());
		let response = logout(State(state.clone()), headers.clone()).await.into_response();
		assert!(session_of(&state, &headers).is_none());
		let response = private_response(response).await;
		assert_eq!(response.headers()[header::CACHE_CONTROL], "private, no-store");
		assert_eq!(response.headers()[header::SET_COOKIE], session_cookie("", cloud_run()));
	}
}
