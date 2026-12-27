//! Review binds an exact transaction to one session and ledger head. The
//! signing form supplies only a one-use reference and a browser-signed transaction.
use apa_kan_account::AccountId;
use apa_kan_tx::admin::{Access, Grant, Privilege};
use apa_kan_tx::{SignedTx, TxPayload, ROLES_STREAM};
use axum::extract::{Form, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{html, session_of, AppState, Body, Page, UserSession};

pub async fn permissions(state: &AppState, session: &UserSession) -> Option<Access> {
	let me = state.api.get(&session.token, "/v1/auth/me").await.ok()?;
	let access: Access = serde_json::from_value(me["access"].clone()).ok()?;
	(access.elevated && me["account_id"] == session.account_id).then_some(access)
}

#[derive(Deserialize, Serialize)]
struct View {
	#[serde(default)]
	labels: std::collections::BTreeMap<String, String>,
	chain: String,
	seq: u64,
	head: String,
	now: i64,
	account_id: String,
	access: Access,
	grants: Vec<Grant>,
	lookup: Option<AccountId>,
	#[serde(default)]
	characters: Vec<Value>,
}

async fn load(
	state: &AppState,
	session: &UserSession,
	account: Option<AccountId>,
) -> Result<View, String> {
	let mut path = "/v1/admin/access".to_owned();
	if let Some(id) = account {
		path.push_str(&format!("?account={id}"));
	}
	let (data, characters) = tokio::try_join!(
		state.api.get(&session.token, &path),
		state.api.get(&session.token, "/v1/admin/characters")
	)?;
	let mut view: View = serde_json::from_value(data).map_err(|_| "Invalid access records.")?;
	if view.account_id != session.account_id || !view.access.manage || view.lookup != account {
		return Err("Access unavailable.".into());
	}
	view.characters = serde_json::from_value(characters).map_err(|_| "Invalid catalog.")?;
	Ok(view)
}

impl View {
	fn render(
		&self,
		session: &UserSession,
		tab: &str,
		selected: &str,
		review: Value,
		flash: Option<String>,
	) -> Response {
		let mut data = json!(self);
		data["tab"] = json!(tab);
		data["selected"] = json!(selected);
		data["key_id"] = json!(session.key_id.to_hex());
		data["csrf"] = json!(session.csrf);
		data["review"] = review;
		html(Page {
			title: "Access".into(),
			active: "access".into(),
			access: Some(self.access.clone()),
			flash,
			body: Body::Access { data },
		})
		.into_response()
	}
}

#[derive(Deserialize, Default)]
pub struct Selection {
	tab: Option<String>,
	selected: Option<String>,
	account: Option<String>,
}

fn parse_id(raw: &str) -> Result<AccountId, String> {
	AccountId::from_hex(raw.trim())
		.map_err(|_| "Enter the full 64-character public account ID.".into())
}

pub async fn panel(
	State(state): State<AppState>,
	headers: HeaderMap,
	Query(query): Query<Selection>,
) -> Response {
	let Some(session) = session_of(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	let mut tab = match query.tab.as_deref() {
		Some(t @ ("roles" | "history" | "account" | "grant" | "revoke")) => t,
		_ => "people",
	};
	let mut selected = query.selected.unwrap_or_default();
	if selected.len() > 64 || !selected.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
		selected.clear();
	}
	let raw = query
		.account
		.as_deref()
		.or_else(|| (tab == "account").then_some(selected.as_str()));
	let account = raw.map(parse_id).transpose();
	let result = match account {
		Ok(id) => load(&state, &session, id).await,
		Err(message) => Err(message),
	};
	match result {
		Ok(view) => {
			if let Some(id) = view.lookup {
				selected = id.to_hex();
				if tab != "history" {
					tab = "account";
				}
			}
			let flash = session.message.lock().expect("message").take();
			view.render(&session, tab, &selected, Value::Null, flash)
		}
		Err(err) if raw.is_some() => feedback(&session, Err(err)),
		Err(err) => match permissions(&state, &session).await {
			Some(a) if a.manage => (StatusCode::BAD_GATEWAY, err).into_response(),
			Some(_) => Redirect::to("/characters").into_response(),
			None => Redirect::to("/logout").into_response(),
		},
	}
}

pub struct Pending {
	token: String,
	chain: String,
	seq: u64,
	head: String,
	created: i64,
	valid_until: i64,
	payload: TxPayload,
}

#[derive(Deserialize)]
pub struct Change {
	csrf: String,
	grant_id: Option<String>,
	account: Option<String>,
	privilege: Option<Privilege>,
	scope: Option<String>,
	character: Option<String>,
	delegable: Option<String>,
	expires: Option<String>,
	parent: Option<String>,
}

impl Change {
	fn payload(self, view: &View) -> Result<TxPayload, String> {
		let at_unix = view.now;
		if let Some(grant_id) = self.grant_id {
			if !view.access.can_revoke(&view.grants, &grant_id) {
				return Err("You cannot revoke this grant.".into());
			}
			return Ok(TxPayload::RevokePrivilege { grant_id, at_unix });
		}
		let account = view.lookup.ok_or("Choose a registered account.")?;
		if account.to_hex() == view.account_id {
			return Err("Choose another account.".into());
		}
		let privilege = self.privilege.ok_or("Select a role.")?;
		let character = self.character.filter(|s| !s.is_empty());
		if privilege == Privilege::CharacterEditor
			&& !matches!(
				(self.scope.as_deref(), character.as_deref()),
				(Some("one"), Some(_)) | (Some("all"), None)
			) {
			return Err("Choose one character or explicitly select all characters.".into());
		}
		if !privilege.valid_scope(character.as_deref())
			|| character
				.as_ref()
				.is_some_and(|id| !view.characters.iter().any(|c| c["character_id"] == *id))
		{
			return Err("Invalid character scope.".into());
		}
		let expires_at = self.expires.filter(|s| !s.is_empty()).map(|s| expiry(&s)).transpose()?;
		if expires_at.is_some_and(|end| end <= at_unix) {
			return Err("Choose an expiry date today or later.".into());
		}
		let parent = self.parent.filter(|s| !s.is_empty());
		let allowed = match &parent {
			None => view.access.operator,
			Some(id) => view.grants.iter().any(|g| {
				g.account == view.account_id
					&& g.id == *id && g.allows(privilege, character.as_deref(), expires_at)
			}),
		};
		if !allowed {
			return Err("The role, scope or expiration exceeds your authority.".into());
		}
		Ok(TxPayload::GrantPrivilege {
			account,
			privilege,
			character,
			delegable: self.delegable.as_deref() == Some("yes"),
			expires_at,
			parent,
			at_unix,
		})
	}
}

async fn prepare(
	state: &AppState,
	session: &UserSession,
	change: Change,
) -> Result<Response, String> {
	let account = change.account.as_deref().map(parse_id).transpose()?;
	let view = load(state, session, account).await?;
	let payload = change.payload(&view)?;
	let mut review = json!(payload);
	let token = Uuid::new_v4().to_string();
	review["token"] = json!(token);
	review["intent"] =
		json!({"chain":view.chain,"seq":view.seq,"head":view.head,"payload":payload});
	// Time can change the revocation impact even without a new ledger entry.
	let valid_until = view
		.grants
		.iter()
		.filter(|g| g.active)
		.filter_map(|g| g.expires_at)
		.fold(view.now.saturating_add(300), i64::min);
	let response = view.render(session, "review", "", review, None);
	*session.pending.lock().expect("review") = Some(Pending {
		token,
		chain: view.chain,
		seq: view.seq,
		head: view.head,
		created: view.now,
		valid_until,
		payload,
	});
	Ok(response)
}

fn feedback(session: &UserSession, result: Result<&str, String>) -> Response {
	*session.message.lock().expect("message") =
		Some(result.map(str::to_owned).unwrap_or_else(|err| format!("!{err}")));
	Redirect::to("/access").into_response()
}

pub async fn review(
	State(state): State<AppState>,
	headers: HeaderMap,
	Form(change): Form<Change>,
) -> Response {
	let Some(session) = session_of(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	if change.csrf != session.csrf {
		return StatusCode::FORBIDDEN.into_response();
	}
	match prepare(&state, &session, change).await {
		Ok(response) => response,
		Err(err) => feedback(&session, Err(err)),
	}
}

#[derive(Deserialize)]
pub struct Signature {
	csrf: String,
	token: String,
	#[serde(default)]
	transaction: String,
}

const STALE: &str = "Access changed or the review expired. Review the change again.";

async fn submit(
	state: &AppState,
	session: &UserSession,
	form: Signature,
) -> Result<&'static str, String> {
	let pending = {
		let mut slot = session.pending.lock().expect("review");
		slot.take_if(|p| p.token == form.token).ok_or(STALE)?
	};
	let tx: SignedTx =
		serde_json::from_str(&form.transaction).map_err(|_| "Invalid signed change.")?;
	let b = &tx.body;
	if b.signer != parse_id(&session.account_id)?
		|| AccountId::from_genesis_vk(&b.signer_vk) != session.key_id
	{
		return Err("The signing key does not match the signed-in account.".into());
	}
	if b.stream != ROLES_STREAM
		|| b.seq != pending.seq
		|| b.prev != pending.head
		|| b.payload != pending.payload
		|| apa_kan_tx::verify_self_contained(&tx, &pending.chain).is_err()
	{
		return Err("Signature does not match this review.".into());
	}
	let live = load(state, session, None).await?;
	if live.chain != pending.chain
		|| live.seq != pending.seq
		|| live.head != pending.head
		|| !(pending.created..pending.valid_until).contains(&live.now)
	{
		return Err(STALE.into());
	}
	let success = if matches!(pending.payload, TxPayload::RevokePrivilege { .. }) {
		"Access revoked."
	} else {
		"Access granted."
	};
	state
		.api
		.send_json(&session.token, reqwest::Method::POST, "/v1/tx", &json!(tx))
		.await?;
	Ok(success)
}

pub async fn sign(
	State(state): State<AppState>,
	headers: HeaderMap,
	Form(form): Form<Signature>,
) -> Response {
	let Some(session) = session_of(&state, &headers) else {
		return Redirect::to("/").into_response();
	};
	if form.csrf != session.csrf {
		return StatusCode::FORBIDDEN.into_response();
	}
	feedback(&session, submit(&state, &session, form).await)
}

const DAY: i64 = 86_400;

fn months(year: i64) -> [i64; 12] {
	let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
	[31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
}

// Calendar dates in the form include the full selected UTC day.
fn expiry(raw: &str) -> Result<i64, String> {
	let invalid = "Enter a valid expiration date.";
	if raw.len() != 10 || !raw.is_ascii() || &raw[4..5] != "-" || &raw[7..8] != "-" {
		return Err(invalid.into());
	}
	let year: i64 = raw[..4].parse().map_err(|_| invalid)?;
	let month: usize = raw[5..7].parse().map_err(|_| invalid)?;
	let day: i64 = raw[8..].parse().map_err(|_| invalid)?;
	let lengths = months(year);
	if year < 1970 || !(1..=12).contains(&month) || !(1..=lengths[month - 1]).contains(&day) {
		return Err(invalid.into());
	}
	let years: i64 = (1970..year).map(|y| months(y).iter().sum::<i64>()).sum();
	Ok((years + lengths[..month - 1].iter().sum::<i64>() + day) * DAY)
}

pub fn date_label(timestamp: i64) -> String {
	const NAMES: [&str; 12] =
		["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
	if timestamp <= 0 {
		return "Unknown".into();
	}
	let mut days = timestamp / DAY;
	for year in 1970..=9999 {
		let lengths = months(year);
		let total = lengths.iter().sum::<i64>();
		if days < total {
			for (name, length) in NAMES.iter().zip(lengths) {
				if days < length {
					return format!("{} {name} {year}", days + 1);
				}
				days -= length;
			}
		}
		days -= total;
	}
	"Unknown".into()
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn missing_single_character_never_broadens_a_grant() {
		let view = View {
			labels: Default::default(),
			chain: "test".into(),
			seq: 0,
			head: String::new(),
			now: 1,
			account_id: "issuer".into(),
			access: Access { operator: true, ..Default::default() },
			grants: Vec::new(),
			lookup: Some(AccountId([1; 32])),
			characters: vec![json!({"character_id":"rose"})],
		};
		let mut data = json!({"csrf":"csrf","privilege":"character_editor","scope":"one"});
		let payload = |data: Value| serde_json::from_value::<Change>(data).unwrap().payload(&view);
		assert!(payload(data.clone()).is_err());
		data["character"] = json!("unknown");
		assert!(payload(data.clone()).is_err());
		data["character"] = json!("rose");
		assert!(
			matches!(payload(data),Ok(TxPayload::GrantPrivilege{character:Some(id),delegable:false,..}) if id=="rose")
		);
	}

	#[test]
	fn expiry_includes_utc_day_and_observes_leap_years() {
		assert_eq!(expiry("1970-01-01").unwrap(), DAY);
		assert_eq!(expiry("2024-02-29").unwrap(), 1709251200);
		assert_eq!(date_label(1709251199), "29 Feb 2024");
		assert_eq!(date_label(1709251200), "1 Mar 2024");
		assert!(expiry("2100-02-29").is_err());
		assert!(expiry("2024-00-30").is_err());
		assert!(expiry("2024-04-31").is_err());
		assert!(expiry("2024-04-あ").is_err());
	}
}
