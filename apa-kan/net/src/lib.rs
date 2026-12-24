//! Nonblocking transports and deterministic multiplayer state.
use apa_kan_tx::live::{ClientFrame, CommittedTx, ServerFrame, Signal};
use apa_kan_tx::{SignedTx, TxResponse};
use apa_kan_view::{HostedGameView, LedgerHead, Seat};

pub enum HostEvent {
	Frame(ServerFrame),
	Snapshot(Box<HostedGameView>),
	History(Vec<CommittedTx>),
	Accepted(Box<TxResponse>),
	Rejected { id: String, message: String },
	Unknown { id: String },
	Unavailable,
	Disconnected,
}

pub trait HostTransport {
	fn subscribe(&mut self, cursor: LedgerHead);
	fn submit(&mut self, tx: SignedTx) -> bool;
	fn snapshot(&mut self);
	fn history(&mut self, from: u64);
	fn send(&mut self, frame: ClientFrame) -> bool;
	fn poll(&mut self, now_ms: u64) -> Option<HostEvent>;
	fn network_changed(&mut self);
}

pub enum PeerEvent {
	Signal(Signal),
	Connected,
	Packet(Vec<u8>),
	Failed,
}

pub trait PeerTransport {
	fn connect(&mut self, seat: Seat, generation: u64);
	fn signal(&mut self, generation: u64, signal: Signal);
	fn send(&mut self, packet: &[u8]) -> bool;
	fn poll(&mut self) -> Option<(u64, PeerEvent)>;
	fn close(&mut self);
}

#[cfg(feature = "host")]
mod host;
#[cfg(feature = "host")]
pub use host::HttpWebSocketHost;

mod bench;
mod session;
pub use session::{Change, Session};
pub mod simulation;
pub use simulation::NoPeer;

#[cfg(feature = "webrtc")]
mod peer;
#[cfg(feature = "webrtc")]
pub use peer::WebRtcPeer;

mod client;
pub use client::{Client, Update};
