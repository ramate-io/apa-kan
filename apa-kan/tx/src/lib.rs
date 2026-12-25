//! Write side of Apa Kan: one signed transaction envelope for every state
//! change, and the deterministic state machine that folds a ledger stream.
//!
//! - [`envelope`]: [`SignedTx`] = [`TxBody`] + ML-DSA signature. The body names
//!   the domain, chain, stream, sequence number, previous entry's hash, signing
//!   account and key, and a typed [`TxPayload`]. Signing mirrors
//!   `apa-kan-account`: canonical JSON (sorted keys), message id =
//!   SHA3-256(canonical ‖ signer_vk), ML-DSA-65 over the id. The id is also the
//!   entry hash the next transaction links to.
//! - [`game`]: [`GameState`] and [`GameState::apply`], the transition function
//!   for `game/<id>` streams (create, join, reveal, optional bench selection, move, resign, cancel).
//!   State is the fold of the stream: [`game::replay`] rebuilds it from
//!   committed entries.
//! - [`account`]: [`AccountState`] for `account/<id>` streams (register, link
//!   and revoke keys, recovery email, email recovery). The fold is the
//!   authority on which keys an account has.
//! - [`admin`]: [`RolesState`] for the `admin/roles` stream, signed by the
//!   operator or an account holding a delegable grant.
//!
//! Account authority uses the account crate's indirection: a transaction is
//! signed by one of the account's keys, the key travels in the body, and the
//! host checks it against the account's authorized keys ([`KeyStatus`]); an
//! account nobody has registered is self-certifying through its genesis key
//! (`AccountId = SHA3(domain ‖ genesis_vk)`).
//!
//! This crate performs no I/O. The host looks up key status and persists
//! entries via `apa-kan-ledger`. Clients send previews via `apa-kan-net`.

pub mod account;
pub mod admin;
mod draft;
pub mod envelope;
pub mod game;
pub mod live;
pub mod preview;

pub use account::{account_id_of, account_stream, AccountRules, AccountState};
pub use admin::{
	admin_stream, admin_topic_of, require_admin, RolesState, ROLES_STREAM, ROLES_TOPIC,
};
pub use apa_kan_core::deck::starter_decks;
pub use apa_kan_view::{owned_decks, OwnedSlot};
pub use draft::{bench_commitment, bench_decks, starter_seed, starter_seeds, validate_bench_pick};
pub use envelope::{
	admit, link_proof_id, verify_self_contained, KeyStatus, PreparedTx, SignedTx, TxBody,
	TxPayload, TxSigner, GENESIS_PREV, LINK_PROOF_DOMAIN, TX_DOMAIN,
};
pub use game::{deal_salt, game_id_of, game_stream, seed_commitment, GameState};

use apa_kan_view::{GamePhase, HostedGameView, Seat};
use serde::{Deserialize, Serialize};

/// What an accepted transaction did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TxReceipt {
	/// Hex id (= ledger entry hash) of the accepted transaction.
	pub tx_id: String,
	pub stream: String,
	/// `seq` of this transaction; the stream's next is `seq + 1`.
	pub seq: u64,
	pub kind: String,
	/// Game phase after a `game.*` transaction.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub phase: Option<GamePhase>,
	/// Engine log line for a move.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub log_line: Option<String>,
}

/// Host reply to an accepted transaction: the receipt plus the stream's view
/// after it ([`HostedGameView`] for games, `AccountView` for accounts,
/// `RolesView` for `admin/roles`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TxResponse<V = HostedGameView> {
	pub receipt: TxReceipt,
	pub view: V,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum TxError {
	#[error("stream not found")]
	NotFound,
	#[error("malformed transaction: {reason}")]
	BadEnvelope { reason: String },
	#[error("transaction is for chain {got}, this host is {expected}")]
	WrongChain { expected: String, got: String },
	#[error("unsupported stream {stream}")]
	UnsupportedStream { stream: String },
	#[error("signature does not verify")]
	BadSignature,
	#[error("signing key is not authorized for the account")]
	KeyNotAuthorized,
	#[error("stale sequence: stream is at {current}, transaction was built at {got}")]
	StaleSeq { current: u64, got: u64 },
	#[error("prev does not match the stream head {expected}")]
	PrevMismatch { expected: String },
	#[error("signer may not do that here")]
	Unauthorized,
	#[error("account already holds a seat")]
	AlreadySeated,
	#[error("game is {phase:?}")]
	WrongPhase { phase: GamePhase },
	#[error("game is over")]
	GameOver,
	#[error("not your turn: seat {to_move} is to move")]
	NotYourTurn { to_move: Seat },
	#[error("revealed salt does not match the creator's commitment")]
	BadReveal,
	#[error("rejected: {reason}")]
	Rejected { reason: String },
	#[error("too early: allowed from unix time {usable_at_unix}")]
	TooEarly { usable_at_unix: i64 },
	#[error("illegal action: {reason}")]
	Illegal { reason: String },
	#[error("host error: {reason}")]
	Host { reason: String },
}
