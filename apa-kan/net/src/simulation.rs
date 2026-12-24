//! Deterministic transports. Give events explicit delivery times. Duplicate by
//! scheduling twice, drop by omitting, and drain requests to inspect disclosure.

use std::collections::VecDeque;

use super::*;

/// Server-only mode. Never gathers addresses or emits signaling.
#[derive(Default)]
pub struct NoPeer;
impl PeerTransport for NoPeer {
	fn connect(&mut self, _: Seat, _: u64) {}
	fn signal(&mut self, _: u64, _: Signal) {}
	fn send(&mut self, _: &[u8]) -> bool {
		false
	}
	fn poll(&mut self) -> Option<(u64, PeerEvent)> {
		None
	}
	fn close(&mut self) {}
}

const CAPACITY: usize = 64;

pub enum Request {
	Subscribe(LedgerHead),
	Submit(SignedTx),
	Snapshot,
	History(u64),
	Frame(ClientFrame),
	NetworkChanged,
}

#[derive(Default)]
pub struct SimHost {
	events: VecDeque<(u64, HostEvent)>,
	requests: VecDeque<Request>,
	overflow: bool,
}

impl SimHost {
	pub fn schedule(&mut self, at_ms: u64, event: HostEvent) -> bool {
		if self.events.len() == CAPACITY {
			self.overflow = true;
			return false;
		}
		let i = self.events.partition_point(|(at, _)| *at <= at_ms);
		self.events.insert(i, (at_ms, event));
		true
	}
	pub fn take(&mut self) -> Option<Request> {
		self.requests.pop_front()
	}
	fn request(&mut self, request: Request) -> bool {
		if self.requests.len() == CAPACITY {
			self.overflow = true;
			return false;
		}
		self.requests.push_back(request);
		true
	}
}

impl HostTransport for SimHost {
	fn subscribe(&mut self, cursor: LedgerHead) {
		self.request(Request::Subscribe(cursor));
	}
	fn submit(&mut self, tx: SignedTx) -> bool {
		self.request(Request::Submit(tx))
	}
	fn snapshot(&mut self) {
		self.request(Request::Snapshot);
	}
	fn history(&mut self, from: u64) {
		self.request(Request::History(from));
	}
	fn send(&mut self, frame: ClientFrame) -> bool {
		self.request(Request::Frame(frame))
	}
	fn poll(&mut self, now_ms: u64) -> Option<HostEvent> {
		if std::mem::take(&mut self.overflow) {
			return Some(HostEvent::Unavailable);
		}
		if self.events.front()?.0 > now_ms {
			return None;
		}
		self.events.pop_front().map(|(_, event)| event)
	}
	fn network_changed(&mut self) {
		self.request(Request::NetworkChanged);
	}
}

#[derive(Default)]
pub struct SimPeer {
	generation: Option<u64>,
	events: VecDeque<(u64, PeerEvent)>,
	packets: VecDeque<(u64, Vec<u8>)>,
}

impl SimPeer {
	pub fn deliver(&mut self, generation: u64, event: PeerEvent) -> bool {
		if self.generation != Some(generation) || self.events.len() == CAPACITY {
			return false;
		}
		self.events.push_back((generation, event));
		true
	}
	pub fn take(&mut self) -> Option<(u64, Vec<u8>)> {
		self.packets.pop_front()
	}
}

impl PeerTransport for SimPeer {
	fn connect(&mut self, _: Seat, generation: u64) {
		self.close();
		self.generation = Some(generation);
		self.deliver(generation, PeerEvent::Connected);
	}
	fn signal(&mut self, generation: u64, signal: Signal) {
		if self.generation == Some(generation) && matches!(signal, Signal::Close) {
			self.close();
			self.events.push_back((generation, PeerEvent::Failed));
		}
	}
	fn send(&mut self, packet: &[u8]) -> bool {
		let Some(g) = self.generation else { return false };
		if self.packets.len() == CAPACITY || packet.len() > 128 {
			return false;
		}
		self.packets.push_back((g, packet.to_vec()));
		true
	}
	fn poll(&mut self) -> Option<(u64, PeerEvent)> {
		self.events.pop_front()
	}
	fn close(&mut self) {
		self.generation = None;
		self.packets.clear();
		self.events.clear();
	}
}
