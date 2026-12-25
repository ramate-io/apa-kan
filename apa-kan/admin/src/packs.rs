//! The API owns catalog validation and access. Every publication and retirement
//! is bound to one session, its last review and the exact pack version.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use apa_kan_tx::admin::Access;
use axum::extract::{Form, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{access, html, session_of, AppState, Body, Page, UserSession};

const API: &str = "/v1/admin/packs";

#[derive(Deserialize)]
pub struct Selection {
	sku: Option<String>,
	view: Option<String>,
	revision: Option<u64>,
}

pub struct Review {
	id: String,
	created: Instant,
	sku: String,
	action: &'static str,
	expect: Value,
}

fn valid_sku(sku: &str) -> bool {
	sku.len() <= 64
		&& sku.starts_with(|c: char| c.is_ascii_lowercase())
		&& sku.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

async fn administrator(state: &AppState, session: &UserSession) -> Result<Access, Response> {
	match access::permissions(state, session).await {
		Some(access) if access.admin => Ok(access),
		Some(_) => {
			Err((StatusCode::FORBIDDEN, "Packs requires Administrator access.").into_response())
		}
		None => Err(Redirect::to("/logout").into_response()),
	}
}

fn result(session: &UserSession, sku: &str, message: String) -> Response {
	*session.message.lock().expect("messages") = Some(message);
	let url = if valid_sku(sku) { format!("/packs?sku={sku}") } else { "/packs".into() };
	Redirect::to(&url).into_response()
}

fn ticket(data: &Value, sku: &str, action: &'static str) -> Review {
	let offer = &data["selected"]["draft"];
	Review {
		id: Uuid::new_v4().to_string(),
		created: Instant::now(),
		sku: sku.to_owned(),
		action,
		expect: json!({
			"expected": data["selected"]["version"],
			"revision": offer["revision"],
			"confirm_live": data["mode"] == "live"
		}),
	}
}

pub async fn panel(
	State(state): State<AppState>,
	headers: HeaderMap,
	Query(query): Query<Selection>,
) -> Response {
	let Some(session) = session_of(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let access = match administrator(&state, &session).await {
		Ok(access) => access,
		Err(response) => return response,
	};
	let mut data = match state.api.get(&session.token, API).await {
		Ok(data) => data,
		Err(err) => return (StatusCode::BAD_GATEWAY, err).into_response(),
	};
	let sku = query.sku.unwrap_or_default();
	let view = query.view.as_deref().unwrap_or(if sku.is_empty() { "list" } else { "detail" });
	data["view"] = json!(view);
	data["csrf"] = json!(session.csrf);
	if !sku.is_empty() {
		let Some(pack) = data["packs"]
			.as_array()
			.and_then(|packs| packs.iter().find(|pack| pack["draft"]["sku"] == sku))
		else {
			return (StatusCode::NOT_FOUND, "Unknown pack.").into_response();
		};
		data["selected"] = pack.clone();
		if let Some(rev) = query.revision {
			let Some(entry) = data["selected"]["history"]
				.as_array()
				.and_then(|h| h.iter().find(|v| v["offer"]["revision"] == rev))
			else {
				return (StatusCode::NOT_FOUND, "Unknown revision.").into_response();
			};
			if view != "edit" {
				return StatusCode::BAD_REQUEST.into_response();
			}
			data["selected"]["draft"] = entry["offer"].clone();
		}
		if matches!(view, "review" | "retire") {
			let review = ticket(&data, &sku, if view == "review" { "publish" } else { "retire" });
			data["review"] = json!(review.id);
			*session.pack_review.lock().expect("pack review") = Some(review);
		}
	} else if !matches!(view, "new" | "list") {
		return StatusCode::BAD_REQUEST.into_response();
	}
	let flash = session.message.lock().expect("messages").take();
	html(Page {
		title: "Packs".into(),
		active: "packs".into(),
		access: Some(access),
		flash,
		body: Body::Packs { data },
	})
	.into_response()
}

type Fields = HashMap<String, String>;

fn draft(fields: &Fields) -> Result<Value, &'static str> {
	let get = |key: &str| fields.get(key).map(|v| v.trim()).unwrap_or_default();
	let sku = get("sku");
	if !valid_sku(sku) {
		return Err("Use a lowercase SKU starting with a letter.");
	}
	let mut items = vec![];
	for (name, input) in fields {
		if let Some(id) = name.strip_prefix("quantity.") {
			if input.is_empty() || input == "0" {
				continue;
			}
			let quantity = input.parse::<u32>().map_err(|_| "Use whole quantities.")?;
			items.push(json!({"core_tile_id":id,"quantity":quantity}));
		}
	}
	items.sort_by_key(|i| i["core_tile_id"].to_string());
	Ok(json!({
		"sku":sku,
		"expected":get("expected").parse::<u64>().map_err(|_|"Reload the draft.")?,
		"name":get("name"),"description":get("description"),"art":get("art"),
		"position":get("position").parse::<i32>().map_err(|_|"Enter a whole position.")?,
		"price":get("price"),"items":items,"demo":get("demo")=="true",
	}))
}

pub async fn save(
	State(state): State<AppState>,
	headers: HeaderMap,
	Form(fields): Form<Fields>,
) -> Response {
	let Some(session) = session_of(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	if fields.get("csrf") != Some(&session.csrf) {
		return StatusCode::FORBIDDEN.into_response();
	}
	if let Err(response) = administrator(&state, &session).await {
		return response;
	}
	let body = match draft(&fields) {
		Ok(body) => body,
		Err(error) => return (StatusCode::BAD_REQUEST, error).into_response(),
	};
	let sku = body["sku"].as_str().unwrap_or_default();
	match state.api.send_json(&session.token, reqwest::Method::POST, API, &body).await {
		Ok(_) => result(&session, sku, "Draft saved. The storefront is unchanged.".into()),
		Err(err) => {
			let path = if body["expected"] == 0 { "" } else { sku };
			result(&session, path, format!("!Draft not saved. {err}"))
		}
	}
}

pub async fn confirm(
	State(state): State<AppState>,
	headers: HeaderMap,
	Form(fields): Form<Fields>,
) -> Response {
	let Some(session) = session_of(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	if fields.get("csrf") != Some(&session.csrf)
		|| fields.get("confirm").map(String::as_str) != Some("yes")
	{
		return StatusCode::FORBIDDEN.into_response();
	}
	if let Err(response) = administrator(&state, &session).await {
		return response;
	}
	let review = {
		let mut pending = session.pack_review.lock().expect("pack review");
		if !pending.as_ref().is_some_and(|t| {
			fields.get("review") == Some(&t.id) && t.created.elapsed() < Duration::from_secs(300)
		}) {
			return result(
				&session,
				"",
				"!Review expired or already used. Review the pack again.".into(),
			);
		}
		pending.take().expect("validated review")
	};
	let path = format!("{API}/{}/{}", review.sku, review.action);
	let message = match state
		.api
		.send_json(&session.token, reqwest::Method::POST, &path, &review.expect)
		.await
	{
		Ok(pack) if pack["status"] == "published" => {
			"Published. The new revision is available in Shop.".into()
		}
		Ok(pack) if pack["status"] == "retired" => {
			"Retired. Open orders keep their original contents.".into()
		}
		Ok(_) => "Check the publication status below.".into(),
		Err(error) => format!("!Could not complete this change. {error}"),
	};
	result(&session, &review.sku, message)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_draft_fields_cross_the_api_boundary() {
		let fields = [
			("sku", "starter-2"),
			("name", "Garden"),
			("expected", "7"),
			("price", "23.01"),
			("position", "-2"),
			("quantity.c", "0"),
			("quantity.b", "2"),
			("quantity.a", "1"),
			("grant", "forged"),
			("confirm_live", "true"),
			("status", "published"),
		]
		.map(|(k, v)| (k.to_owned(), v.to_owned()))
		.into_iter()
		.collect::<Fields>();
		let body = draft(&fields).unwrap();
		assert_eq!(
			body["items"],
			json!([{"core_tile_id":"a","quantity":1},{"core_tile_id":"b","quantity":2}])
		);
		assert_eq!(body["price"], "23.01");
		assert_eq!(body["expected"], 7);
		assert!(body.get("confirm_live").is_none());
		assert!(body.get("grant").is_none());
		assert!(body.get("status").is_none());
		assert!(!valid_sku("../pass"));
		assert!(!valid_sku("a?view=retire"));
	}

	#[test]
	fn review_binds_only_the_server_revision_and_mode() {
		let mut data = json!({"mode":"sandbox","selected":{"draft":{"revision":2},"version":9}});
		let first = ticket(&data, "garden", "publish");
		assert_eq!(first.expect, json!({"expected":9,"revision":2,"confirm_live":false}));
		data["mode"] = json!("live");
		let second = ticket(&data, "garden", "publish");
		assert_ne!(first.id, second.id);
		assert_eq!(first.expect["confirm_live"], false);
		assert_eq!(second.expect["confirm_live"], true);
	}

	#[tokio::test]
	async fn invalid_csrf_and_missing_confirmation_fail_before_api_work() {
		let state = AppState {
			api: crate::Api::new("http://127.0.0.1".into()),
			sessions: Default::default(),
		};
		let session =
			UserSession::new("token".into(), "owner".into(), apa_kan_account::AccountId([0; 32]));
		state.sessions.lock().unwrap().insert("test".into(), session.clone());
		let mut headers = HeaderMap::new();
		headers.insert(
			axum::http::header::COOKIE,
			crate::session_cookie("test", crate::cloud_run()).parse().unwrap(),
		);
		assert_eq!(
			save(State(state.clone()), headers.clone(), Form(Fields::new())).await.status(),
			StatusCode::FORBIDDEN
		);
		let fields = Fields::from([("csrf".into(), session.csrf)]);
		assert_eq!(
			confirm(State(state), headers, Form(fields)).await.status(),
			StatusCode::FORBIDDEN
		);
	}
}
