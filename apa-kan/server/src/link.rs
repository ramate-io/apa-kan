//! Ten-minute, single-host rendezvous. Nothing here authorizes a signing
//! key. Only the account fold can do that. A restart expires open links.
//! Keep all references in POST bodies, never routes, ledger events or logs.
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use apa_kan_account::{verify_bytes, AccountId, SignatureBytes, VerifyingKeyBytes};
use apa_kan_tx::{account_stream, link_proof_id, KeyStatus, SignedTx, TxPayload};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, State};
use axum::http::StatusCode;
use axum::{routing::post, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::AppState;

const TTL: i64 = 600;
const PREFIX: &str = "Browser ";
const BAD: StatusCode = StatusCode::BAD_REQUEST;
const DENIED: StatusCode = StatusCode::FORBIDDEN;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
const GONE: StatusCode = StatusCode::GONE;
const LIMIT: StatusCode = StatusCode::TOO_MANY_REQUESTS;

/// The ordinary transaction endpoint must reject claim-specific signed
/// approvals. Their expiry and cancellation are checked here at admission.
/// This public random label is independent of the private link reference.
pub fn reserved(tx: &SignedTx) -> bool {
	matches!(&tx.body.payload, TxPayload::AccountLinkKey { label, .. }
		if label.strip_prefix(PREFIX).is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())))
}

struct Proposal {
	account: AccountId,
	signer: VerifyingKeyBytes,
	receipt: String,
	proof: Option<SignatureBytes>,
}

struct Claim {
	label: String,
	vk: VerifyingKeyBytes,
	claimant: String,
	expires: i64,
	proposal: Option<Proposal>,
	committing: bool,
}

#[derive(Default)]
struct Links {
	claims: HashMap<String, Claim>,
	rates: HashMap<Option<IpAddr>, (i64, usize)>,
}

impl Links {
	fn check(&mut self, now: i64, ip: Option<IpAddr>, cost: usize) -> Result<(), StatusCode> {
		self.rates.retain(|_, (until, _)| *until > now);
		if self.rates.len() >= 4096 && !self.rates.contains_key(&ip) {
			return Err(LIMIT);
		}
		let (_, count) = self.rates.entry(ip).or_insert((now + 60, 0));
		*count = count.saturating_add(cost);
		if *count > 600 {
			return Err(LIMIT);
		}
		self.claims.retain(|_, claim| claim.expires > now);
		Ok(())
	}
}

type Shared = Arc<Mutex<Links>>;

pub fn router() -> Router<AppState> {
	Router::new()
		.route("/v1/link", post(handle))
		.layer(DefaultBodyLimit::max(40 * 1024))
		.layer(Extension(Shared::default()))
}

fn random() -> String {
	hex::encode(rand::random::<[u8; 24]>())
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Operation {
	Create { vk: VerifyingKeyBytes },
	Inspect,
	Poll { claimant: String },
	Cancel { claimant: String },
	Reject,
	Propose { account: AccountId, signer: VerifyingKeyBytes },
	Consent { claimant: String, account: AccountId, proof: SignatureBytes },
	Wait { receipt: String },
	Commit { receipt: String, tx: Box<SignedTx> },
}

#[derive(Deserialize)]
struct Request {
	#[serde(default)]
	token: String,
	#[serde(flatten)]
	operation: Operation,
}

type Reply = Result<Json<Value>, StatusCode>;

async fn handle(
	State(state): State<AppState>,
	Extension(shared): Extension<Shared>,
	peer: Option<Extension<ConnectInfo<SocketAddr>>>,
	Json(req): Json<Request>,
) -> Reply {
	let ip = peer.map(|Extension(ConnectInfo(addr))| addr.ip());
	let cost = match req.operation {
		Operation::Create { .. } => 30,
		Operation::Consent { .. } | Operation::Propose { .. } | Operation::Commit { .. } => 10,
		_ => 1,
	};
	let lock = || shared.lock().map_err(|_| StatusCode::SERVICE_UNAVAILABLE);
	lock()?.check(state.clock.now_unix(), ip, cost)?;
	if let Operation::Propose { account, ref signer } = req.operation {
		if !lock()?.claims.contains_key(&req.token) {
			return Err(GONE);
		}
		let status = state.accounts.key_status(&account, signer).await.map_err(|_| DENIED)?;
		if status != KeyStatus::Active {
			return Err(DENIED);
		}
	}
	let token = req.token.clone();
	let admission = {
		let mut links = lock()?;
		transition(&mut links, req, state.clock.now_unix(), state.accounts.chain())?
	};
	match admission {
		Outcome::Reply(v) => Ok(Json(v)),
		Outcome::Submit(tx) => {
			let result = state.accounts.submit(*tx).await;
			lock()?.claims.remove(&token);
			result.map_err(|_| CONFLICT)?;
			Ok(Json(json!({})))
		}
	}
}

enum Outcome {
	Reply(Value),
	Submit(Box<SignedTx>),
}

/// The rendezvous lock orders cancellation, rejection, and final admission.
/// Consume before handing a transaction to the ledger. A failed commit requires
/// a new claim, and a lost response can be reconciled against the account view.
fn transition(
	links: &mut Links,
	req: Request,
	now: i64,
	chain: &str,
) -> Result<Outcome, StatusCode> {
	use Operation::*;
	if let Create { vk } = req.operation {
		vk.decode().map_err(|_| BAD)?;
		if links.claims.len() >= 2048 {
			return Err(LIMIT);
		}
		if links.claims.values().any(|c| c.vk == vk) {
			return Err(CONFLICT);
		}
		let token = random();
		let claimant = random();
		let label = format!("{PREFIX}{}", hex::encode(rand::random::<[u8; 16]>()));
		let reply =
			json!({"token":token, "claimant":claimant, "label":label, "expires_at_unix":now+TTL});
		links.claims.insert(
			token,
			Claim { label, vk, claimant, expires: now + TTL, proposal: None, committing: false },
		);
		return Ok(Outcome::Reply(reply));
	}
	let c = links.claims.get_mut(&req.token).filter(|c| c.expires > now).ok_or(GONE)?;
	if c.committing && !matches!(req.operation, Poll { .. }) {
		return Err(CONFLICT);
	}
	let reply = match req.operation {
		Create { .. } => return Err(BAD),
		Inspect => json!({"vk":c.vk, "label":c.label, "expires_at_unix":c.expires}),
		Poll { claimant } => {
			if claimant != c.claimant {
				return Err(DENIED);
			}
			json!({"proposed":c.proposal.as_ref().map(|p|p.account), "accepted":c.proposal.as_ref().is_some_and(|p|p.proof.is_some())})
		}
		Cancel { ref claimant } if claimant != &c.claimant => return Err(DENIED),
		Cancel { .. } | Reject => {
			links.claims.remove(&req.token);
			json!({})
		}
		Propose { account, signer } => {
			if c.proposal.is_some() {
				return Err(CONFLICT);
			}
			let receipt = random();
			let reply = json!({"receipt":receipt});
			c.proposal = Some(Proposal { account, signer, receipt, proof: None });
			reply
		}
		Consent { claimant, account, proof } => {
			let p = c.proposal.as_mut().ok_or(CONFLICT)?;
			if c.claimant != claimant || p.account != account || p.proof.is_some() {
				return Err(DENIED);
			}
			verify_bytes(&c.vk, &link_proof_id(chain, &account, &c.vk), &proof)
				.map_err(|_| DENIED)?;
			p.proof = Some(proof);
			json!({})
		}
		Wait { receipt } => {
			let p = c.proposal.as_ref().filter(|p| p.receipt == receipt).ok_or(DENIED)?;
			json!({"proof":p.proof})
		}
		Commit { receipt, tx } => {
			let p = c.proposal.as_ref().filter(|p| p.receipt == receipt).ok_or(DENIED)?;
			let b = &tx.body;
			let TxPayload::AccountLinkKey { vk, label, proof } = &b.payload else {
				return Err(BAD);
			};
			if p.proof.as_ref() != Some(proof)
				|| vk != &c.vk
				|| label != &c.label
				|| b.signer != p.account
				|| b.signer_vk != p.signer
				|| b.stream != account_stream(&p.account)
			{
				return Err(DENIED);
			}
			c.committing = true;
			return Ok(Outcome::Submit(tx));
		}
	};
	Ok(Outcome::Reply(reply))
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	use apa_kan_account::Seed;
	use apa_kan_tx::TxSigner;
	use Operation::*;

	#[test]
	fn consent_and_approval_bind_one_invitation() {
		let mut links = Links::default();
		let owner = TxSigner::from_seed(&Seed::random());
		let device = TxSigner::from_seed(&Seed::random());
		let vk = device.verifying_key().clone();
		let account = owner.account();
		let mut run = |token: &str, operation, now| {
			transition(&mut links, Request { token: token.into(), operation }, now, "test")
		};
		let Outcome::Reply(created) = run("", Create { vk: vk.clone() }, 0).unwrap() else {
			panic!()
		};
		let token = created["token"].as_str().unwrap();
		let claimant = created["claimant"].as_str().unwrap().to_owned();
		let label = created["label"].as_str().unwrap().to_owned();
		assert!(matches!(run(token, Cancel { claimant: token.into() }, 1), Err(DENIED)));
		let propose = || Propose { account, signer: owner.verifying_key().clone() };
		let Outcome::Reply(offer) = run(token, propose(), 2).unwrap() else { panic!() };
		assert!(matches!(run(token, propose(), 2), Err(CONFLICT)));
		let receipt = offer["receipt"].as_str().unwrap().to_owned();
		let consent = |chain| Consent {
			claimant: claimant.clone(),
			account,
			proof: device.link_proof(chain, &account),
		};
		assert!(matches!(run(token, consent("other"), 3), Err(DENIED)));
		assert!(run(token, consent("test"), 4).is_ok());
		assert!(matches!(run(token, Wait { receipt: token.into() }, 5), Err(DENIED)));
		let commit = |label| {
			let tx = owner
				.sign(
					"test",
					&account_stream(&account),
					1,
					&"aa".repeat(32),
					TxPayload::AccountLinkKey {
						vk: vk.clone(),
						label,
						proof: device.link_proof("test", &account),
					},
				)
				.unwrap();
			Commit { receipt: receipt.clone(), tx: Box::new(tx) }
		};
		assert!(matches!(run(token, commit("another".into()), 6), Err(DENIED)));
		let Outcome::Submit(tx) = run(token, commit(label.clone()), 7).unwrap() else { panic!() };
		assert!(reserved(&tx));
		assert!(matches!(run(token, commit(label), 8), Err(CONFLICT)));
		assert!(matches!(run(token, Reject, 8), Err(CONFLICT)));
	}

	#[test]
	fn cancelled_rejected_and_expired_links_cannot_resume() {
		for close in ["cancel", "reject", "expire"] {
			let mut links = Links::default();
			let vk = TxSigner::from_seed(&Seed::random()).verifying_key().clone();
			let Outcome::Reply(created) = transition(
				&mut links,
				Request { token: String::new(), operation: Create { vk } },
				0,
				"test",
			)
			.unwrap() else {
				panic!()
			};
			let token = created["token"].as_str().unwrap();
			let claimant = created["claimant"].as_str().unwrap().to_owned();
			let mut run = |operation, now| {
				transition(&mut links, Request { token: token.into(), operation }, now, "test")
			};
			assert!(run(Inspect, TTL - 1).is_ok());
			if close != "expire" {
				let op = if close == "cancel" { Cancel { claimant } } else { Reject };
				assert!(run(op, TTL - 1).is_ok());
				assert!(matches!(run(Inspect, TTL - 1), Err(GONE)));
			}
			assert!(matches!(run(Inspect, TTL), Err(GONE)));
		}
	}
}
