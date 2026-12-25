//! Private mailbox verification. A code proves inbox access only. The owner
//! or claimant still has to sign an intent for this exact request and head.
//! No endpoint takes an address, code, intent or request id in its URL.

use std::net::SocketAddr;
use std::time::Duration;

use apa_kan_account::{crypto::VerifyingKeyBytes, AccountId, AuthorizedKeyStatus};
use apa_kan_tx::{account_stream, verify_self_contained, AccountState, SignedTx, TxPayload};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, State};
use axum::http::StatusCode;
use axum::{routing::post, Json, Router};
use hmac::{Hmac, Mac};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;
use sqlx::{query, query_as, query_scalar};

use crate::mailer::{mail_db, random_id, PrivateMail};
use crate::AppState;

const TTL: i64 = 600;
const RESEND: i64 = 60;
const INVALID: StatusCode = StatusCode::FORBIDDEN;
const UNAVAILABLE: StatusCode = StatusCode::SERVICE_UNAVAILABLE;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
type Reply = Result<Json<Value>, StatusCode>;

pub fn router() -> Router<AppState> {
	Router::new()
		.route("/v1/email/start", post(start))
		.route("/v1/email/verify", post(verify))
		.route("/v1/email/commit", post(commit))
		.layer(DefaultBodyLimit::max(24 * 1024))
}

pub(crate) fn valid_address(address: &str) -> bool {
	let Some((local, domain)) = address.split_once('@') else { return false };
	address.len() <= 254
		&& !local.is_empty()
		&& local.len() <= 64
		&& !local.starts_with('.')
		&& !local.ends_with('.')
		&& !local.contains("..")
		&& local
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&b))
		&& domain.contains('.')
		&& domain.split('.').all(|part| {
			!part.is_empty()
				&& part.len() <= 63
				&& !part.starts_with('-')
				&& !part.ends_with('-')
				&& part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
		})
}

fn unavailable(_: sqlx::Error) -> StatusCode {
	tracing::warn!("private mail storage unavailable");
	UNAVAILABLE
}

fn service(state: &AppState) -> Result<&PrivateMail, StatusCode> {
	state.accounts.operator_hex().ok_or(UNAVAILABLE)?;
	state.mailer.private().ok_or(UNAVAILABLE)
}

async fn owner(state: &AppState, intent: &SignedTx) -> Result<AccountState, StatusCode> {
	let b = &intent.body;
	verify_self_contained(intent, state.accounts.chain()).map_err(|_| INVALID)?;
	let current = state.accounts.state(&b.signer).await.map_err(|_| UNAVAILABLE)?.ok_or(INVALID)?;
	if b.stream != account_stream(&b.signer)
		|| current.key_status(&b.signer_vk) != Some(AuthorizedKeyStatus::Active)
	{
		return Err(INVALID);
	}
	if b.seq != current.next_seq || b.prev != current.head {
		return Err(CONFLICT);
	}
	Ok(current)
}

fn code_mac(mail: &PrivateMail, id: &str, code: &str) -> Result<Hmac<Sha256>, StatusCode> {
	let mut mac = Hmac::<Sha256>::new_from_slice(&mail.secret).map_err(|_| UNAVAILABLE)?;
	mac.update(id.as_bytes());
	mac.update(code.as_bytes());
	Ok(mac)
}

#[derive(Deserialize)]
struct Start {
	email: String,
	vk: VerifyingKeyBytes,
	intent: Option<SignedTx>,
}

async fn start(
	State(state): State<AppState>,
	peer: Option<Extension<ConnectInfo<SocketAddr>>>,
	Json(body): Json<Start>,
) -> Reply {
	let mail = service(&state)?;
	let address = body.email.trim().to_ascii_lowercase();
	if !valid_address(&address) || body.vk.decode().is_err() {
		return Err(StatusCode::BAD_REQUEST);
	}
	let (account, head) = if let Some(intent) = body.intent {
		if intent.body.signer_vk != body.vk
			|| !matches!(&intent.body.payload, TxPayload::AccountEmailIntent { operation, challenge }
				if operation == "request" && challenge == &address)
		{
			return Err(INVALID);
		}
		let current = owner(&state, &intent).await?;
		(Some(current.id.to_hex()), Some(current.head))
	} else {
		(None, None)
	};
	// Use the actual peer, never an untrusted X-Forwarded-For header.
	let network = peer
		.map(|Extension(ConnectInfo(addr))| addr.ip().to_string())
		.unwrap_or_default();
	let now = state.clock.now_unix();
	let id = random_id();
	let code = format!("{:08}", rand::rngs::OsRng.gen_range(0..100_000_000u32));
	let tag = code_mac(mail, &id, &code)?.finalize().into_bytes();
	mail_db!(mail, |db| {
		let mut tx = db.begin().await.map_err(unavailable)?;
		// Serialize the rate-limit decision and replacement across PostgreSQL
		// replicas. SQLite acquires its writer lock on the DELETE below.
		if mail.shared() {
			query("SELECT pg_advisory_xact_lock(21922049242748)")
				.execute(&mut *tx)
				.await
				.map_err(unavailable)?;
		}
		query(&mail.sql("DELETE FROM public.ododo_private_requests WHERE created<=$1"))
			.bind(now - 3600)
			.execute(&mut *tx)
			.await
			.map_err(unavailable)?;
		let limits = mail.sql(
			"SELECT (SELECT count(*) FROM public.ododo_private_requests WHERE peer=$1)>=100
                 OR (SELECT count(*) FROM public.ododo_private_requests WHERE address=$2)>=12
                 OR (SELECT count(*) FROM public.ododo_private_requests WHERE vk=$3)>=24
                 OR EXISTS(SELECT 1 FROM public.ododo_private_requests
                     WHERE address=$2 AND vk=$3 AND owner IS NOT DISTINCT FROM $4 AND created>$5)",
		);
		let limited: bool = query_scalar(&limits)
			.bind(&network)
			.bind(&address)
			.bind(body.vk.as_slice())
			.bind(&account)
			.bind(now - RESEND)
			.fetch_one(&mut *tx)
			.await
			.map_err(unavailable)?;
		if limited {
			return Err(StatusCode::TOO_MANY_REQUESTS);
		}
		let invalidate = mail.sql(
			"UPDATE public.ododo_private_requests SET spent=1
             WHERE address=$1 AND vk=$2 AND owner IS NOT DISTINCT FROM $3",
		);
		query(&invalidate)
			.bind(&address)
			.bind(body.vk.as_slice())
			.bind(&account)
			.execute(&mut *tx)
			.await
			.map_err(unavailable)?;
		let insert = mail.sql(
			"INSERT INTO public.ododo_private_requests(id,created,peer,address,vk,owner,head,mac)
             VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
		);
		query(&insert)
			.bind(&id)
			.bind(now)
			.bind(network)
			.bind(&address)
			.bind(body.vk.as_slice())
			.bind(&account)
			.bind(head)
			.bind(tag.as_slice())
			.execute(&mut *tx)
			.await
			.map_err(unavailable)?;
		if account.is_none() {
			// Snapshot opaque references. A later enrollment into this inbox
			// must never become recoverable through a pre-existing challenge.
			let snapshot = mail.sql(
				"INSERT INTO public.ododo_private_candidates
                 SELECT $1,reference FROM public.ododo_private_contacts WHERE address=$2",
			);
			query(&snapshot)
				.bind(&id)
				.bind(&address)
				.execute(&mut *tx)
				.await
				.map_err(unavailable)?;
		}
		tx.commit().await.map_err(unavailable)?;
	});
	if account.is_some() {
		deliver(mail, &id, &address, "enroll", &code).await?;
	} else {
		// Neither ledger lookup nor provider timing reaches the requesting browser.
		let request = id.clone();
		let shared = mail.shared();
		tokio::spawn(async move {
			if let Ok(mail) = service(&state) {
				match candidates(&state, mail, &request).await {
					Ok(rows) if rows.is_empty() => {}
					Ok(_) => {
						let _ = deliver(mail, &request, &address, "recover", &code).await;
					}
					Err(_) => tracing::warn!("recovery directory unavailable"),
				}
			}
		});
		// Cloud Run may suspend idle CPU immediately after the response. Give
		// the first delivery attempt request time even for an unknown address.
		// Keep this delay independent of the lookup and the provider response.
		if shared {
			tokio::time::sleep(Duration::from_secs(3)).await;
		}
	}
	Ok(Json(json!({"id":id, "resend_at_unix": now + RESEND})))
}

async fn deliver(
	mail: &PrivateMail,
	id: &str,
	to: &str,
	event: &str,
	code: &str,
) -> Result<(), StatusCode> {
	mail.deliver(id, to, event, Some(code)).await.map_err(|_| {
		tracing::warn!(event, "verification email delivery failed");
		UNAVAILABLE
	})?;
	mail_db!(mail, |db| query(
		&mail.sql("UPDATE public.ododo_private_requests SET delivered=1 WHERE id=$1")
	)
	.bind(id)
	.execute(db)
	.await
	.map(|_| ()))
	.map_err(unavailable)?;
	Ok(())
}

async fn candidates(
	state: &AppState,
	mail: &PrivateMail,
	id: &str,
) -> Result<Vec<(String, String)>, StatusCode> {
	let lookup = mail.sql(
		"SELECT account,reference FROM public.ododo_private_candidates
         JOIN public.ododo_private_contacts USING(reference) WHERE request=$1",
	);
	let rows: Vec<(String, String)> =
		mail_db!(mail, |db| query_as(&lookup).bind(id).fetch_all(db).await).map_err(unavailable)?;
	let mut matches = Vec::new();
	for (account, reference) in rows {
		let target = AccountId::from_hex(&account).map_err(|_| UNAVAILABLE)?;
		let current = state.accounts.state(&target).await.map_err(|_| UNAVAILABLE)?;
		if current.is_some_and(|s| {
			s.verified_email.as_ref() == Some(&reference)
				&& s.email_usable_at <= state.clock.now_unix()
		}) {
			matches.push((account, reference));
		}
	}
	Ok(matches)
}

#[derive(Deserialize)]
struct Verify {
	id: String,
	vk: VerifyingKeyBytes,
	code: String,
}

async fn verify(State(state): State<AppState>, Json(body): Json<Verify>) -> Reply {
	let mail = service(&state)?;
	if body.code.len() != 8 || !body.code.bytes().all(|b| b.is_ascii_digit()) {
		return Err(INVALID);
	}
	// Count failed attempts atomically, even across simultaneous guesses.
	let account = mail_db!(mail, |db| {
		let mut tx = db.begin().await.map_err(unavailable)?;
		let attempt = mail.sql(
			"UPDATE public.ododo_private_requests SET attempts=attempts+1
             WHERE id=$1 AND vk=$2 AND created>$3 AND attempts<5 AND spent=0 AND verified=0
             RETURNING mac,owner,delivered<>0",
		);
		let (tag, account, delivered): (Vec<u8>, Option<String>, bool) = query_as(&attempt)
			.bind(&body.id)
			.bind(body.vk.as_slice())
			.bind(state.clock.now_unix() - TTL)
			.fetch_optional(&mut *tx)
			.await
			.map_err(unavailable)?
			.ok_or(INVALID)?;
		let valid = code_mac(mail, &body.id, &body.code)?.verify_slice(&tag).is_ok();
		if !valid || !delivered {
			tx.commit().await.map_err(unavailable)?;
			return Err(INVALID);
		}
		query(&mail.sql("UPDATE public.ododo_private_requests SET verified=1 WHERE id=$1"))
			.bind(&body.id)
			.execute(&mut *tx)
			.await
			.map_err(unavailable)?;
		tx.commit().await.map_err(unavailable)?;
		account
	});
	let accounts = match account {
		Some(account) => vec![account],
		None => candidates(&state, mail, &body.id).await?.into_iter().map(|r| r.0).collect(),
	};
	if accounts.is_empty() {
		return Err(INVALID);
	}
	Ok(Json(json!({"accounts":accounts})))
}

#[derive(Deserialize)]
struct Commit {
	intent: SignedTx,
}

async fn commit(State(state): State<AppState>, Json(Commit { intent }): Json<Commit>) -> Reply {
	let TxPayload::AccountEmailIntent { operation, challenge } = &intent.body.payload else {
		return Err(INVALID);
	};
	let account = intent.body.signer.to_hex();
	if operation == "status" && challenge.is_empty() {
		let current = owner(&state, &intent).await?;
		let Ok(mail) = service(&state) else {
			return Ok(Json(json!({"enabled":false,"masked":null})));
		};
		let masked = if let Some(reference) = current.verified_email {
			let address = mail.address(&reference).await.map_err(|_| UNAVAILABLE)?;
			address
				.split_once('@')
				.map(|(local, domain)| format!("{}•••@{domain}", &local[..1]))
		} else {
			None
		};
		return Ok(Json(
			json!({"enabled":true,"masked":masked,"usable_at_unix":current.email_usable_at}),
		));
	}
	let mail = service(&state)?;
	if operation == "remove" && challenge.is_empty() {
		let previous = owner(&state, &intent).await?.verified_email;
		let view = state.accounts.verified_email(intent, None).await.map_err(|_| CONFLICT)?;
		retire(&state, mail, previous, "recovery email removed").await;
		return Ok(Json(json!(view)));
	}
	let enroll = operation == "enroll";
	if !enroll && operation != "recover" {
		return Err(INVALID);
	}
	verify_self_contained(&intent, state.accounts.chain()).map_err(|_| INVALID)?;
	let id = challenge.clone();
	let previous = if enroll { owner(&state, &intent).await?.verified_email } else { None };
	// Consume before committing. A host crash here requires a new code, and
	// cannot create a reusable permission. A changed head fails closed.
	let consume = mail.sql(
		"UPDATE public.ododo_private_requests SET spent=1
         WHERE id=$1 AND verified=1 AND created>$2 AND spent=0 AND vk=$3
           AND owner IS NOT DISTINCT FROM $4 AND head IS NOT DISTINCT FROM $5
         RETURNING address",
	);
	let address: String = mail_db!(mail, |db| {
		query_scalar(&consume)
			.bind(&id)
			.bind(state.clock.now_unix() - TTL)
			.bind(intent.body.signer_vk.as_slice())
			.bind(enroll.then_some(&account))
			.bind(enroll.then_some(&intent.body.prev))
			.fetch_optional(db)
			.await
	})
	.map_err(unavailable)?
	.ok_or(INVALID)?;
	if enroll {
		// Write private data first. Only the ledger reference makes it live.
		let reference = random_id();
		mail_db!(mail, |db| query(&mail.sql(
			"INSERT INTO public.ododo_private_contacts(reference,account,address) VALUES($1,$2,$3)"
		))
		.bind(&reference)
		.bind(&account)
		.bind(address)
		.execute(db)
		.await
		.map(|_| ()))
		.map_err(unavailable)?;
		let view = state
			.accounts
			.verified_email(intent, Some(reference))
			.await
			.map_err(|_| CONFLICT)?;
		retire(&state, mail, previous, "recovery email changed").await;
		return Ok(Json(json!(view)));
	}
	let (_, reference) = candidates(&state, mail, &id)
		.await?
		.into_iter()
		.find(|(a, _)| a == &account)
		.ok_or(INVALID)?;
	let view = state
		.accounts
		.verified_recovery(intent, reference.clone())
		.await
		.map_err(|_| CONFLICT)?;
	if let Some(at) = view.recovery.as_ref().and_then(|r| r.usable_at_unix) {
		if mail_db!(mail, |db| query(
			&mail.sql(
				"UPDATE public.ododo_private_contacts SET due=$1,notice=$2 WHERE reference=$3"
			)
		)
		.bind(at)
		.bind(random_id())
		.bind(&reference)
		.execute(db)
		.await
		.map(|_| ()))
		.is_err()
		{
			tracing::warn!("failed to schedule recovery eligibility notice");
		}
	}
	state.mailer.notify(&reference, "recovery requested").await;
	Ok(Json(json!(view)))
}

async fn retire(state: &AppState, mail: &PrivateMail, previous: Option<String>, event: &str) {
	if let Some(reference) = previous {
		state.mailer.notify(&reference, event).await;
		if mail_db!(mail, |db| query(
			&mail.sql("DELETE FROM public.ododo_private_contacts WHERE reference=$1")
		)
		.bind(reference)
		.execute(db)
		.await
		.map(|_| ()))
		.is_err()
		{
			tracing::warn!("private address cleanup failed");
		}
	}
}

/// Persist the delivery identifier so a restart between sending and marking
/// eligibility notifications complete retries the same message.
pub fn start_notifications(state: AppState) {
	if service(&state).is_err() {
		return;
	}
	tokio::spawn(async move {
		let mut interval = tokio::time::interval(Duration::from_secs(60));
		loop {
			interval.tick().await;
			if notifications(&state).await.is_err() {
				tracing::warn!("recovery notification check failed");
			}
		}
	});
}

async fn notifications(state: &AppState) -> Result<(), StatusCode> {
	let mail = service(state)?;
	let now = state.clock.now_unix();
	mail_db!(mail, |db| query(
		&mail.sql("DELETE FROM public.ododo_private_requests WHERE created<=$1")
	)
	.bind(now - 3600)
	.execute(db)
	.await
	.map(|_| ()))
	.map_err(unavailable)?;
	let rows: Vec<(String, String, i64, String)> = mail_db!(mail, |db| query_as(&mail.sql(
		"SELECT reference,account,due,notice FROM public.ododo_private_contacts WHERE due<=$1"
	))
	.bind(now)
	.fetch_all(db)
	.await)
	.map_err(unavailable)?;
	for (reference, account, at, notice) in rows {
		let id = AccountId::from_hex(&account).map_err(|_| UNAVAILABLE)?;
		let current = state.accounts.state(&id).await.map_err(|_| UNAVAILABLE)?;
		if current.is_some_and(|s| {
			s.verified_email.as_ref() == Some(&reference)
				&& matches!(s.recovery.map(|r|r.stage),
				Some(apa_kan_tx::account::Stage::Verified{usable_at_unix, expires_at_unix})
				if usable_at_unix == at && now < expires_at_unix)
		}) && mail
			.notice(&reference, "recovery eligible for completion", &notice)
			.await
			.is_err()
		{
			tracing::warn!("eligibility notice failed; retrying");
			continue;
		}
		mail_db!(mail, |db| query(
			&mail.sql(
				"UPDATE public.ododo_private_contacts SET due=NULL,notice=NULL WHERE notice=$1"
			)
		)
		.bind(notice)
		.execute(db)
		.await
		.map(|_| ()))
		.map_err(unavailable)?;
	}
	Ok(())
}

#[cfg(test)]
#[path = "email_tests.rs"]
pub(crate) mod tests;
