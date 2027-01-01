//! The common signed transaction envelope.

use apa_kan_account::canonical::to_canonical_json;
use apa_kan_account::crypto::{
	generate_keypair, message_id, sign_bytes, verify_bytes, Param, Seed, SignatureBytes,
	VerifyingKeyBytes,
};
use apa_kan_account::{AccountId, PasskeyWrappedSeed, RecoveryKind};
use apa_kan_view::{ActionWire, Seat};
use ml_dsa::SigningKey;
use serde::{Deserialize, Serialize};

use crate::admin::Privilege;
use crate::TxError;

/// Domain tag in every [`TxBody`]; bump the version for incompatible changes.
pub const TX_DOMAIN: &str = "apa-kan/tx/v1";

/// `prev` of a stream's first transaction (all-zero hash, hex).
pub const GENESIS_PREV: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The player's signature on an email intent. The operator's transaction
/// supplies the same domain, chain, stream, seq and prev. The challenge
/// identifies a single request; it is never an inbox code or address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailIntentProof {
	pub vk: VerifyingKeyBytes,
	pub challenge: String,
	pub sig: SignatureBytes,
}

/// What a transaction does. Tagged by `type`, namespaced by stream kind so
/// `account.*` and `admin.*` payloads can join without touching the envelope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum TxPayload {
	/// Replay only. Open a v1 `game/<id>` and take `seat`. Must be `seq = 0`. `seed_commit` is
	/// `game::seed_commitment(stream, salt)` for a secret 32-byte salt the
	/// creator reveals after the join. `preview_pk` (optional, 64 hex) is an
	/// ephemeral X25519 key for encrypted UDP previews ([`crate::preview`]).
	#[serde(rename = "game.create")]
	GameCreate {
		seat: Seat,
		label: String,
		seed_commit: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
	},
	/// Replay only. Historical v1 creation with human bench selection.
	#[serde(rename = "game.create_draft")]
	GameCreateDraft {
		seat: Seat,
		label: String,
		seed_commit: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
	},
	/// Developed C. The tag and setup mode are signed, and every subsequent
	/// action links back to this transaction through its previous hash.
	#[serde(rename = "game.create_v3")]
	GameCreateV3 {
		manual_bench: bool,
		seat: Seat,
		label: String,
		seed_commit: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
	},
	/// Developed C with two personal starter decks and mandatory signed 7+4.
	#[serde(rename = "game.create_starter_v1")]
	GameCreateStarterV1 {
		seat: Seat,
		label: String,
		seed_commit: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
	},
	/// Developed C personal starter with signed, server-authorized replacements.
	#[serde(rename = "game.create_owned_v1")]
	GameCreateOwnedV1 {
		seat: Seat,
		label: String,
		seed_commit: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
		owned: Vec<apa_kan_view::OwnedSlot>,
	},
	/// J7 personal starter with signed, server-authorized replacements.
	#[serde(rename = "game.create_owned_v2")]
	GameCreateOwnedV2 {
		seat: Seat,
		label: String,
		seed_commit: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
		owned: Vec<apa_kan_view::OwnedSlot>,
	},
	/// The other seat supplies its own independent replacements.
	#[serde(rename = "game.join_owned_v1")]
	GameJoinOwnedV1 {
		label: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
		owned: Vec<apa_kan_view::OwnedSlot>,
	},
	/// Take the open seat. The game then waits for the creator's reveal.
	/// `preview_pk` as in `game.create`.
	#[serde(rename = "game.join")]
	GameJoin {
		label: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		preview_pk: Option<String>,
	},
	/// Creator reveals the committed salt (hex); the deal seed mixes it with
	/// the join transaction's id.
	#[serde(rename = "game.reveal")]
	GameReveal { salt: String },
	/// Salted commitment to this seat's selection for the current round.
	#[serde(rename = "game.bench_commit")]
	GameBenchCommit { commitment: String },
	/// Open the commitment after both players have committed.
	#[serde(rename = "game.bench_reveal")]
	GameBenchReveal { indices: Vec<u8>, salt: String },
	/// One engine action by the seat to move.
	#[serde(rename = "game.move")]
	GameMove { action: ActionWire },
	/// Concede; the other seat wins.
	#[serde(rename = "game.resign")]
	GameResign,
	/// Creator withdraws an open game nobody joined, or the joiner abandons a
	/// game whose creator has not revealed.
	#[serde(rename = "game.cancel")]
	GameCancel,

	/// Open `account/<id>` (seq 0), signed by the genesis key `id` derives from.
	#[serde(rename = "account.register")]
	AccountRegister { label: String },
	/// Add `vk` to the account. `proof` is `vk`'s signature over
	/// [`link_proof_id`], so nobody can link a key they don't hold.
	#[serde(rename = "account.link_key")]
	AccountLinkKey { vk: VerifyingKeyBytes, label: String, proof: SignatureBytes },
	/// Revoke a key (never the last active one).
	#[serde(rename = "account.revoke_key")]
	AccountRevokeKey { vk: VerifyingKeyBytes },
	/// Set or clear the recovery email and its switches.
	#[serde(rename = "account.set_email")]
	AccountSetEmail { email: Option<String>, recovery_opt_in: bool, approve_via_email: bool },
	/// Signed by the key to be recovered (not on the account yet).
	/// `email_proof` = [`crate::account::email_proof`] for the email on file.
	#[serde(rename = "account.recovery_request")]
	/// `requested_at_unix` is the requester's clock; hosts admit it only
	/// within [`crate::account::MAX_CLOCK_SKEW_SECS`] of their own, and the
	/// expiry and cooldown rules compare signed times only, so replay is
	/// deterministic.
	AccountRecoveryRequest { kind: RecoveryKind, email_proof: String, requested_at_unix: i64 },
	/// Operator-signed: the host mailed a token whose hash this records, and
	/// the cooldown ends at `usable_at_unix`.
	#[serde(rename = "account.recovery_challenge")]
	AccountRecoveryChallenge { token_hash: String, usable_at_unix: i64 },
	/// Pending key proves it received the mailed token.
	#[serde(rename = "account.recovery_confirm")]
	AccountRecoveryConfirm { token: String },
	/// Pending key becomes active once the cooldown passed.
	#[serde(rename = "account.recovery_finish")]
	AccountRecoveryFinish,
	/// An active key stops a recovery in progress. New requests then wait
	/// out the chain's retry cooldown from `at_unix` (checked against the
	/// host clock like `requested_at_unix`).
	#[serde(rename = "account.recovery_cancel")]
	AccountRecoveryCancel { at_unix: i64 },

	/// Signed for the private mail API only. Never a standalone ledger event.
	#[serde(rename = "account.email_intent")]
	AccountEmailIntent { operation: String, challenge: String },
	/// Operator attests to inbox verification, co-signed by an active key.
	#[serde(rename = "account.verified_email_v2")]
	AccountVerifiedEmailV2 { email_ref: Option<String>, at_unix: i64, intent: EmailIntentProof },
	/// Operator attests to a verified claim, co-signed by the new key.
	#[serde(rename = "account.verified_recovery_v2")]
	AccountVerifiedRecoveryV2 { email_ref: String, at_unix: i64, intent: EmailIntentProof },
	/// Active key links the claimant immediately and consumes the recovery.
	#[serde(rename = "account.recovery_approve_v2")]
	AccountRecoveryApproveV2 { pending_vk: VerifyingKeyBytes },
	/// Active key rejects, or the claimant abandons, this claim.
	#[serde(rename = "account.recovery_cancel_v2")]
	AccountRecoveryCancelV2 { pending_vk: VerifyingKeyBytes },
	/// Claimant explicitly completes the full recovery after 72 hours.
	#[serde(rename = "account.recovery_finish_v2")]
	AccountRecoveryFinishV2 { pending_vk: VerifyingKeyBytes },

	/// Store (or replace, by credential id) a passkey-wrapped copy of an
	/// account seed, so the passkey can restore it on another device.
	#[serde(rename = "account.set_passkey_backup")]
	AccountSetPasskeyBackup { wrapped: PasskeyWrappedSeed },
	/// Drop a stored passkey backup.
	#[serde(rename = "account.remove_passkey_backup")]
	AccountRemovePasskeyBackup { credential_id: String },

	/// A grant is identified by this transaction's hash. The signing account
	/// issues it under one parent grant, or as a root if it is the operator.
	#[serde(rename = "admin.grant_privilege")]
	GrantPrivilege {
		account: AccountId,
		privilege: Privilege,
		character: Option<String>,
		#[serde(default)]
		delegable: bool,
		expires_at: Option<i64>,
		parent: Option<String>,
		at_unix: i64,
	},
	/// Withdraw one grant and all authority derived from it.
	#[serde(rename = "admin.revoke_privilege")]
	RevokePrivilege { grant_id: String, at_unix: i64 },

	/// Legacy role transactions are decoded only for historical replay.
	#[serde(rename = "admin.grant_role")]
	AdminGrantRole { account: AccountId, role: String },
	/// Take a role away.
	#[serde(rename = "admin.revoke_role")]
	AdminRevokeRole { account: AccountId, role: String },
}

/// Domain of the new key's proof in `account.link_key`.
pub const LINK_PROOF_DOMAIN: &str = "apa-kan/link-key/v1";

/// Message the new key signs to be linked to `account` on `chain`.
pub fn link_proof_id(chain: &str, account: &AccountId, vk: &VerifyingKeyBytes) -> [u8; 32] {
	let body = serde_json::json!({
		"domain": LINK_PROOF_DOMAIN,
		"chain": chain,
		"account": account.to_hex(),
	});
	// serde_json::Value always serializes.
	let canonical = to_canonical_json(&body).unwrap_or_default();
	message_id(canonical.as_bytes(), vk)
}

impl TxPayload {
	/// Admin topic (`admin/<topic>` stream) this payload belongs to, if it
	/// is an admin payload.
	pub fn admin_topic(&self) -> Option<&'static str> {
		match self {
			TxPayload::GrantPrivilege { .. }
			| TxPayload::RevokePrivilege { .. }
			| TxPayload::AdminGrantRole { .. }
			| TxPayload::AdminRevokeRole { .. } => Some(crate::admin::ROLES_TOPIC),
			_ => None,
		}
	}

	pub fn kind(&self) -> &'static str {
		match self {
			TxPayload::GameCreateV3 { .. } => "game.create_v3",
			TxPayload::GameCreateOwnedV2 { .. } => "game.create_owned_v2",
			TxPayload::GameCreateOwnedV1 { .. } => "game.create_owned_v1",
			TxPayload::GameJoinOwnedV1 { .. } => "game.join_owned_v1",
			TxPayload::GameCreateStarterV1 { .. } => "game.create_starter_v1",
			TxPayload::GameCreate { .. } => "game.create",
			TxPayload::GameCreateDraft { .. } => "game.create_draft",
			TxPayload::GameBenchCommit { .. } => "game.bench_commit",
			TxPayload::GameBenchReveal { .. } => "game.bench_reveal",
			TxPayload::GameJoin { .. } => "game.join",
			TxPayload::GameReveal { .. } => "game.reveal",
			TxPayload::GameMove { .. } => "game.move",
			TxPayload::GameResign => "game.resign",
			TxPayload::GameCancel => "game.cancel",
			TxPayload::AccountRegister { .. } => "account.register",
			TxPayload::AccountLinkKey { .. } => "account.link_key",
			TxPayload::AccountRevokeKey { .. } => "account.revoke_key",
			TxPayload::AccountSetEmail { .. } => "account.set_email",
			TxPayload::AccountRecoveryRequest { .. } => "account.recovery_request",
			TxPayload::AccountRecoveryChallenge { .. } => "account.recovery_challenge",
			TxPayload::AccountRecoveryConfirm { .. } => "account.recovery_confirm",
			TxPayload::AccountRecoveryFinish => "account.recovery_finish",
			TxPayload::AccountRecoveryCancel { .. } => "account.recovery_cancel",
			TxPayload::AccountEmailIntent { .. } => "account.email_intent",
			TxPayload::AccountVerifiedEmailV2 { .. } => "account.verified_email_v2",
			TxPayload::AccountVerifiedRecoveryV2 { .. } => "account.verified_recovery_v2",
			TxPayload::AccountRecoveryApproveV2 { .. } => "account.recovery_approve_v2",
			TxPayload::AccountRecoveryCancelV2 { .. } => "account.recovery_cancel_v2",
			TxPayload::AccountRecoveryFinishV2 { .. } => "account.recovery_finish_v2",
			TxPayload::AccountSetPasskeyBackup { .. } => "account.set_passkey_backup",
			TxPayload::AccountRemovePasskeyBackup { .. } => "account.remove_passkey_backup",
			TxPayload::GrantPrivilege { .. } => "admin.grant_privilege",
			TxPayload::RevokePrivilege { .. } => "admin.revoke_privilege",
			TxPayload::AdminGrantRole { .. } => "admin.grant_role",
			TxPayload::AdminRevokeRole { .. } => "admin.revoke_role",
		}
	}
}

/// Everything a signature covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TxBody {
	/// Always [`TX_DOMAIN`].
	pub domain: String,
	/// Deployment / network id (stops replay across hosts or test nets).
	pub chain: String,
	/// Ledger stream, e.g. `game/<id>`.
	pub stream: String,
	/// Position in the stream (0 for the first transaction).
	pub seq: u64,
	/// Hex id of the stream's previous transaction, or [`GENESIS_PREV`].
	pub prev: String,
	/// Account acting.
	pub signer: AccountId,
	/// The account key that signed (one of the account's authorized keys).
	pub signer_vk: VerifyingKeyBytes,
	pub payload: TxPayload,
}

/// A body plus its ML-DSA signature. Same JSON over HTTP, in the ledger, or
/// in a peer datagram.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedTx {
	pub body: TxBody,
	pub sig: SignatureBytes,
}

impl TxBody {
	/// Message id, exactly as `apa-kan-account` computes it:
	/// SHA3-256(canonical_json(body) ‖ signer_vk). Also the ledger entry hash.
	pub fn id(&self) -> Result<[u8; 32], TxError> {
		let canonical =
			to_canonical_json(self).map_err(|e| TxError::BadEnvelope { reason: e.to_string() })?;
		Ok(message_id(canonical.as_bytes(), &self.signer_vk))
	}
}

impl SignedTx {
	pub fn id(&self) -> Result<[u8; 32], TxError> {
		self.body.id()
	}

	pub fn id_hex(&self) -> Result<String, TxError> {
		self.id().map(hex::encode)
	}
}

pub(crate) fn is_hash(s: &str) -> bool {
	s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Checks that need nothing but the transaction and the chain id: domain,
/// chain, shape, and the signature against the key in the body. Replaying a
/// committed stream runs only this (key authority was checked at admission).
/// Returns the transaction id.
pub fn verify_self_contained(tx: &SignedTx, chain: &str) -> Result<[u8; 32], TxError> {
	let b = &tx.body;
	if b.domain != TX_DOMAIN {
		return Err(TxError::BadEnvelope { reason: format!("domain must be {TX_DOMAIN}") });
	}
	if b.chain != chain {
		return Err(TxError::WrongChain { expected: chain.into(), got: b.chain.clone() });
	}
	if !is_hash(&b.prev) {
		return Err(TxError::BadEnvelope { reason: "prev must be 64 lowercase hex".into() });
	}
	if (b.seq == 0) != (b.prev == GENESIS_PREV) {
		return Err(TxError::BadEnvelope { reason: "only seq 0 links to the genesis prev".into() });
	}
	let id = b.id()?;
	verify_bytes(&b.signer_vk, &id, &tx.sig).map_err(|_| TxError::BadSignature)?;
	Ok(id)
}

/// What the account directory says about `(signer, signer_vk)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyStatus {
	/// Registered account; the key is active on it.
	Active,
	/// Registered account; the key was revoked or is still in recovery cooldown.
	Inactive,
	/// Registered account; the key was never linked to it.
	NotOnAccount,
	/// No such account registered. Allowed only for its genesis key.
	UnknownAccount,
}

/// Admission check at a host: [`verify_self_contained`] plus key authority.
pub fn admit(tx: &SignedTx, chain: &str, key: KeyStatus) -> Result<[u8; 32], TxError> {
	let id = verify_self_contained(tx, chain)?;
	match key {
		KeyStatus::Active => Ok(id),
		KeyStatus::UnknownAccount
			if AccountId::from_genesis_vk(&tx.body.signer_vk) == tx.body.signer =>
		{
			Ok(id)
		}
		_ => Err(TxError::KeyNotAuthorized),
	}
}

/// Canonical body and its pre-signature ledger ID. Neither can change after preparation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedTx {
	body: TxBody,
	id: [u8; 32],
}
impl PreparedTx {
	pub fn from_body(body: TxBody) -> Result<Self, TxError> {
		Ok(Self { id: body.id()?, body })
	}
	pub fn body(&self) -> &TxBody {
		&self.body
	}
	pub fn id(&self) -> [u8; 32] {
		self.id
	}
}

/// Holds one account key and signs bodies with it.
pub struct TxSigner {
	sk: SigningKey<Param>,
	vk: VerifyingKeyBytes,
	account: AccountId,
}

impl TxSigner {
	/// Key from a 32-byte seed. The account is the one this key is genesis
	/// for; use [`TxSigner::for_account`] for a linked key.
	pub fn from_seed(seed: &Seed) -> Self {
		let (sk, vk) = generate_keypair(seed);
		let account = AccountId::from_genesis_vk(&vk);
		Self { sk, vk, account }
	}

	/// A key linked to an existing `account`.
	pub fn for_account(seed: &Seed, account: AccountId) -> Self {
		let (sk, vk) = generate_keypair(seed);
		Self { sk, vk, account }
	}

	pub fn account(&self) -> AccountId {
		self.account
	}

	pub fn verifying_key(&self) -> &VerifyingKeyBytes {
		&self.vk
	}

	/// This key's proof for `account.link_key` onto `account`.
	pub fn link_proof(&self, chain: &str, account: &AccountId) -> SignatureBytes {
		sign_bytes(&self.sk, &link_proof_id(chain, account, &self.vk))
	}

	pub fn sign(
		&self,
		chain: &str,
		stream: &str,
		seq: u64,
		prev: &str,
		payload: TxPayload,
	) -> Result<SignedTx, TxError> {
		self.sign_prepared(self.prepare(chain, stream, seq, prev, payload)?)
	}

	pub fn prepare(
		&self,
		chain: &str,
		stream: &str,
		seq: u64,
		prev: &str,
		payload: TxPayload,
	) -> Result<PreparedTx, TxError> {
		PreparedTx::from_body(TxBody {
			domain: TX_DOMAIN.into(),
			chain: chain.into(),
			stream: stream.into(),
			seq,
			prev: prev.into(),
			signer: self.account,
			signer_vk: self.vk.clone(),
			payload,
		})
	}

	pub fn sign_prepared(&self, job: PreparedTx) -> Result<SignedTx, TxError> {
		if job.body.signer != self.account
			|| job.body.signer_vk != self.vk
			|| job.body.domain != TX_DOMAIN
		{
			return Err(TxError::KeyNotAuthorized);
		}
		Ok(SignedTx { sig: sign_bytes(&self.sk, &job.id), body: job.body })
	}

	pub fn authenticate_live(
		&self,
		payload: apa_kan_account::AuthChallengePayload,
		chain: &str,
		stream: &str,
	) -> Result<apa_kan_account::AuthChallengeResponse, TxError> {
		if payload.account_id != self.account
			|| payload.vk != self.vk
			|| payload.domain != apa_kan_account::envelope::DOMAIN_AUTH_CHALLENGE
			|| !payload.challenge_id.starts_with(&format!("live/{chain}/{stream}/"))
		{
			return Err(TxError::KeyNotAuthorized);
		}
		let id = payload.message_id().map_err(|_| TxError::BadSignature)?;
		Ok(apa_kan_account::AuthChallengeResponse { payload, signature: sign_bytes(&self.sk, &id) })
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;

	fn signer(n: u8) -> TxSigner {
		TxSigner::from_seed(&Seed::from_bytes([n; 32]))
	}

	#[test]
	fn immutable_preparation_binds_key_and_id() {
		let key = signer(1);
		let job = key
			.prepare(
				"c",
				"game/one",
				3,
				&"12".repeat(32),
				TxPayload::GameMove { action: ActionWire::Pass },
			)
			.unwrap();
		assert_eq!(signer(2).sign_prepared(job.clone()), Err(TxError::KeyNotAuthorized));
		let signed = key.sign_prepared(job.clone()).unwrap();
		assert_eq!(&signed.body, job.body());
		assert_eq!(verify_self_contained(&signed, "c").unwrap(), job.id());
	}

	#[test]
	fn sign_verify_and_tamper() {
		let s = signer(1);
		let tx = s
			.sign(
				"c",
				"game/g",
				0,
				GENESIS_PREV,
				TxPayload::GameCreate {
					seat: 1,
					label: "a".into(),
					seed_commit: "00".repeat(32),
					preview_pk: None,
				},
			)
			.unwrap();
		let id = verify_self_contained(&tx, "c").unwrap();
		assert_eq!(hex::encode(id), tx.id_hex().unwrap());
		assert_eq!(admit(&tx, "c", KeyStatus::UnknownAccount), Ok(id));
		assert_eq!(admit(&tx, "c", KeyStatus::Active), Ok(id));
		assert_eq!(admit(&tx, "c", KeyStatus::Inactive), Err(TxError::KeyNotAuthorized));
		assert_eq!(admit(&tx, "c", KeyStatus::NotOnAccount), Err(TxError::KeyNotAuthorized));
		assert!(matches!(verify_self_contained(&tx, "other"), Err(TxError::WrongChain { .. })));

		let mut t = tx.clone();
		t.body.payload = TxPayload::GameCreate {
			seat: 2,
			label: "a".into(),
			seed_commit: "00".repeat(32),
			preview_pk: None,
		};
		assert_eq!(verify_self_contained(&t, "c"), Err(TxError::BadSignature));
		let mut t = tx.clone();
		t.body.domain = "apa-kan/action/v1".into();
		assert!(matches!(verify_self_contained(&t, "c"), Err(TxError::BadEnvelope { .. })));
		let mut t = tx.clone();
		t.body.seq = 1;
		assert!(matches!(verify_self_contained(&t, "c"), Err(TxError::BadEnvelope { .. })));
		// A key claiming someone else's unregistered account is refused.
		let other = signer(2);
		let mut t = tx;
		t.body.signer = other.account();
		let id = t.body.id().unwrap();
		t.sig = sign_bytes(&s.sk, &id);
		assert!(verify_self_contained(&t, "c").is_ok());
		assert_eq!(admit(&t, "c", KeyStatus::UnknownAccount), Err(TxError::KeyNotAuthorized));
		// ...but is fine once the directory says the key is linked there.
		assert!(admit(&t, "c", KeyStatus::Active).is_ok());
	}

	#[test]
	fn wire_shape_and_canonical_id() {
		let s = signer(3);
		let tx = s
			.sign(
				"c",
				"game/g",
				4,
				&"ab".repeat(32),
				TxPayload::GameMove { action: ActionWire::Move { from: 1, to: 2 } },
			)
			.unwrap();
		let json = serde_json::to_value(&tx).unwrap();
		assert_eq!(json["body"]["payload"]["type"], "game.move");
		assert_eq!(json["body"]["payload"]["action"]["kind"], "move");
		assert_eq!(json["body"]["domain"], TX_DOMAIN);
		assert_eq!(json["body"]["signer"], s.account().to_hex());
		// Field order on the wire does not matter: the id is over canonical JSON.
		let back: SignedTx = serde_json::from_str(&serde_json::to_string(&json).unwrap()).unwrap();
		assert_eq!(back.id().unwrap(), tx.id().unwrap());
		assert!(verify_self_contained(&back, "c").is_ok());
	}
}
