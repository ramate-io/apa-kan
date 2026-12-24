//! JSON text frames on /v1/games/{id}/live. Only the host sends commits.
use crate::SignedTx;
use apa_kan_account::{
	crypto::VerifyingKeyBytes, AccountId, AuthChallengePayload, AuthChallengeResponse,
};
use apa_kan_view::LedgerHead;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommittedTx {
	pub seq: u64,
	pub hash: String,
	pub committed_at_unix: i64,
	pub tx: SignedTx,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
	Offer(String),
	Answer(String),
	/// RTCIceCandidateInit serialized to JSON.
	Candidate(String),
	End,
	Restart,
	Close,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientFrame {
	Subscribe(LedgerHead),
	/// Explicit opt-in, only after the client has a usable preview key pair.
	Direct {
		account: AccountId,
		vk: VerifyingKeyBytes,
	},
	Authenticate(AuthChallengeResponse),
	Signal {
		generation: u64,
		signal: Signal,
	},
	Ping,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerFrame {
	Commit(Box<CommittedTx>),
	Ready(LedgerHead),
	Resync,
	Challenge(AuthChallengePayload),
	Paired { generation: u64 },
	Signal { generation: u64, signal: Signal },
	Unpaired,
	Pong,
}
