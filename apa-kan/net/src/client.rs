//! Drive both transports on a caller-provided clock. No threads, timers or
//! platform APIs here. Only Session owns a position or releases private input.
use super::*;
use apa_kan_core::Game;
use apa_kan_tx::{
	preview::{PreviewKey, PreviewSession},
	PreparedTx, TxSigner,
};
use apa_kan_view::{ActionWire, GamePhase};

#[derive(Default)]
pub struct Update {
	pub present: bool,
	pub corrected: bool,
	pub committed: Option<Game>,
	pub warning: Option<String>,
	pub reply: Option<ActionWire>,
}

impl Update {
	fn merge(&mut self, c: Change) {
		self.present |= c.present;
		self.corrected |= c.corrected;
		if c.corrected || c.changed {
			self.reply = c.reply;
		}
	}
}

pub struct Client<H, P> {
	pub session: Session,
	pub host: H,
	pub peer: P,
	pub online: bool,
	pub push: bool,
	pub direct: bool,
	key: Option<PreviewKey>,
	cipher: Option<PreviewSession>,
	auth_sent: bool,
	history_requested: bool,
	generation: Option<u64>,
	restart: u64,
	backoff: u64,
	now: u64,
	pending: Option<(u64, String)>,
	refresh: bool,
}

impl<H: HostTransport, P: PeerTransport> Client<H, P> {
	pub fn new(session: Session, host: H, peer: P, key: Option<PreviewKey>) -> Self {
		Self {
			session,
			host,
			peer,
			key,
			online: false,
			push: false,
			direct: false,
			auth_sent: false,
			history_requested: false,
			cipher: None,
			generation: None,
			restart: 0,
			backoff: 1000,
			now: 0,
			pending: None,
			refresh: false,
		}
	}

	pub fn pending(&self) -> bool {
		self.pending.is_some()
	}
	pub fn preview_public(&self) -> Option<String> {
		self.key.as_ref().map(PreviewKey::public)
	}

	/// Returned work is the only input to the signing worker. A queued
	/// response never reaches this function before its parent commits.
	pub fn play(&mut self, signer: &TxSigner, action: ActionWire) -> Result<PreparedTx, String> {
		if !self.online || self.pending() {
			return Err("Waiting for the host".into());
		}
		let job = self.session.play(signer, action, self.now)?;
		if let (true, Some(generation), Some(cipher)) =
			(self.direct, self.generation, &mut self.cipher)
		{
			if let Some(packet) = cipher.seal_move(generation, &job) {
				self.peer.send(&packet);
			}
		}
		Ok(job)
	}

	pub fn submit(&mut self, tx: SignedTx) -> bool {
		let Ok(id) = tx.id_hex() else { return false };
		let seq = tx.body.seq;
		if !self.online
			|| self.pending()
			|| !self.session.view().is_some_and(|v| {
				v.ledger.seq == seq
					&& v.ledger.head == tx.body.prev
					&& v.ledger.stream == tx.body.stream
					&& v.ledger.chain == tx.body.chain
			}) || !self.host.submit(tx)
		{
			return false;
		}
		self.pending = Some((seq, id));
		true
	}
	fn detach(&mut self, out: &mut Update) {
		self.direct = false;
		self.generation = None;
		self.peer.close();
		out.merge(self.session.set_generation(None));
	}

	pub fn network_changed(&mut self) -> Change {
		self.host.network_changed();
		self.history_requested = false;
		self.refresh = true;
		self.push = false;
		self.online = false;
		self.auth_sent = false;
		let change = self.session.interrupt();
		self.detach(&mut Update::default());
		change
	}

	fn recover(&mut self, out: &mut Update) {
		out.merge(self.network_changed());
		self.host.snapshot();
		out.reply = None;
	}

	fn advance(&mut self, result: Result<Change, String>, out: &mut Update) {
		let Ok(c) = result else {
			self.recover(out);
			return;
		};
		if c.changed {
			if let Some(v) = self.session.view() {
				self.host.subscribe(v.ledger.clone());
				if self.pending.as_ref().is_some_and(|(seq, _)| v.ledger.seq > *seq) {
					self.pending = None;
				}
				if matches!(v.phase, GamePhase::Finished | GamePhase::Cancelled) {
					self.detach(out);
				}
			}
			out.committed = self.session.game().cloned();
			self.online = true;
		}
		out.merge(c);
	}

	fn frame(&mut self, f: ServerFrame, signer: Option<&TxSigner>, out: &mut Update) {
		match f {
			ServerFrame::Commit(event) => {
				let result = self.session.commit(&event);
				self.advance(result, out);
			}
			ServerFrame::Ready(cursor) => {
				if self.session.view().is_some_and(|v| {
					v.ledger == cursor
						|| (v.ledger.chain == cursor.chain
							&& v.ledger.stream == cursor.stream
							&& v.ledger.seq > cursor.seq)
				}) {
					self.push = true;
					self.online = true;
					// Ready follows catch-up to the current durable head.
					if self.refresh {
						self.pending = None;
						self.refresh = false;
					}
				} else {
					self.recover(out);
				}
			}
			ServerFrame::Resync => self.recover(out),
			ServerFrame::Challenge(challenge) if self.auth_sent => {
				if let (Some(key), Some(v)) = (signer, self.session.view()) {
					if let Ok(proof) =
						key.authenticate_live(challenge, &v.ledger.chain, &v.ledger.stream)
					{
						self.host.send(ClientFrame::Authenticate(proof));
					}
				}
			}
			ServerFrame::Paired { generation } if self.auth_sent && self.cipher.is_some() => {
				if let Some(seat) = self.session.seat() {
					self.detach(out);
					self.generation = Some(generation);
					self.session.set_generation(self.generation);
					self.restart = self.now + 20_000;
					self.peer.connect(seat, generation);
				}
			}
			ServerFrame::Unpaired => self.detach(out),
			ServerFrame::Signal { generation, signal } if self.generation == Some(generation) => {
				self.peer.signal(generation, signal);
			}
			_ => {}
		}
	}

	fn setup(&mut self, signer: Option<&TxSigner>) {
		let (Some(key), Some(v), Some(_)) = (signer, self.session.view(), self.session.seat())
		else {
			return;
		};
		if !self.push
			|| !self.online
			|| self.auth_sent
			|| !matches!(v.phase, GamePhase::Playing | GamePhase::Revealing | GamePhase::Drafting)
			|| !v.seats.iter().all(|s| s.as_ref().is_some_and(|s| s.preview_pk.is_some()))
		{
			return;
		}
		if self.cipher.is_some() {
			self.auth_sent = self.host.send(ClientFrame::Direct {
				account: key.account(),
				vk: key.verifying_key().clone(),
			});
		} else if self.key.is_some() && !self.history_requested {
			self.history_requested = true;
			self.host.history(0);
		}
	}

	fn host_event(&mut self, event: HostEvent, signer: Option<&TxSigner>, out: &mut Update) {
		match event {
			HostEvent::Frame(frame) => self.frame(frame, signer, out),
			HostEvent::Snapshot(view) => {
				self.history_requested = false;
				let result = self.session.snapshot(&view);
				if result.is_ok() {
					if self.refresh {
						self.pending = None;
					}
					self.online = true;
					self.refresh = false;
				}
				self.advance(result, out);
			}
			HostEvent::Accepted(reply) => {
				let result = self.session.snapshot(&reply.view);
				self.advance(result, out);
			}
			HostEvent::History(entries) => {
				self.history_requested = false;
				if let (Some(v), Some(seat), Some(key)) =
					(self.session.view(), self.session.seat(), self.key.take())
				{
					self.cipher = key.establish(v, seat, &entries);
				}
			}
			HostEvent::Disconnected => {
				self.push = false;
				self.auth_sent = false;
				self.detach(out);
				out.reply = None;
				// A broken WebSocket alone does not imply a broken write path.
				if self.online {
					self.host.snapshot();
				}
			}
			HostEvent::Unavailable => {
				self.history_requested = false;
				if !self.push || self.refresh {
					self.online = false;
					out.merge(self.session.interrupt());
					out.reply = None;
				}
			}
			HostEvent::Rejected { id, message } if self.outstanding(&id) => {
				self.pending = None;
				out.warning = Some(message);
				self.recover(out);
			}
			HostEvent::Unknown { id } if self.outstanding(&id) => {
				self.pending = None;
				out.warning = Some("Checking whether the host received your move…".into());
				self.recover(out);
			}
			_ => {}
		}
	}

	fn outstanding(&self, id: &str) -> bool {
		self.pending.as_ref().is_some_and(|(_, h)| h == id)
	}

	/// A failed ICE path never clears the ledger, account or encryption counters.
	pub fn peer_failed(&mut self) -> Change {
		self.peer.close();
		self.direct = false;
		self.restart = self.now + self.backoff;
		self.backoff = (self.backoff * 2).min(30_000);
		self.session.set_generation(None)
	}

	pub fn tick(&mut self, now: u64, signer: Option<&TxSigner>) -> Update {
		self.now = now;
		let mut out = Update::default();
		let was_incoming = self.session.incoming();
		if self.session.expire(now).corrected {
			out.present = true;
			out.corrected = true;
			if was_incoming {
				self.host.snapshot();
			} else {
				self.recover(&mut out);
			}
		}
		if signer.is_none() && self.auth_sent {
			out.merge(self.network_changed());
		}
		for _ in 0..64 {
			let Some(event) = self.host.poll(now) else { break };
			self.host_event(event, signer, &mut out);
		}
		self.setup(signer);
		if let Some(generation) = self.generation {
			if !self.direct && now >= self.restart {
				self.host.send(ClientFrame::Signal { generation, signal: Signal::Restart });
				self.restart = now + 20_000;
			}
			for _ in 0..64 {
				let Some((g, event)) = self.peer.poll() else { break };
				if g != generation {
					continue;
				}
				match event {
					PeerEvent::Connected => {
						self.direct = true;
						self.backoff = 1000;
					}
					PeerEvent::Failed => {
						out.merge(self.peer_failed());
						break;
					}
					PeerEvent::Signal(signal) => {
						self.host.send(ClientFrame::Signal { generation, signal });
					}
					PeerEvent::Packet(packet) if self.online && self.direct && signer.is_some() => {
						if let Some(p) = self.cipher.as_mut().and_then(|c| c.open_move(g, &packet))
						{
							if self.session.preview(&p, now) {
								out.present = true;
								out.corrected |= !self.session.incoming();
							}
						}
					}
					_ => {}
				}
			}
		}
		out
	}
}
