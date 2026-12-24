//! Disposable DataChannel. Both seats negotiate the same channel out of band,
//! so an unexpected incoming channel can never become our preview channel.
use super::{PeerEvent, PeerTransport, Seat, Signal};
use tokio::sync::mpsc::{channel, Receiver, Sender};

#[cfg(target_arch = "wasm32")]
use browser as platform;
#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(not(target_arch = "wasm32"))]
use native as platform;
#[cfg(not(target_arch = "wasm32"))]
mod native;

const LABEL: &str = "apa-kan/preview/v1";
const LIMIT: usize = 128;
const QUEUE: usize = 64;

enum Command {
	Signal(Signal),
	Send(Vec<u8>),
}

struct Path {
	generation: u64,
	commands: Sender<Command>,
	events: Receiver<PeerEvent>,
	connected: bool,
	failed: bool,
}

/// Creating this handle does not create a PeerConnection or gather candidates.
/// Call connect only after the host pairs two authenticated, consenting seats.
pub struct WebRtcPeer {
	stun: Option<String>,
	path: Option<Path>,
}

impl WebRtcPeer {
	/// Optional STUN URL (e.g. `stun:stun.example.org:3478`). No public default.
	pub fn new(stun: Option<String>) -> Self {
		Self { stun: stun.filter(|s| s.starts_with("stun:")), path: None }
	}
}

impl PeerTransport for WebRtcPeer {
	fn connect(&mut self, seat: Seat, generation: u64) {
		self.close();
		let (commands, rx) = channel(QUEUE);
		let (tx, events) = channel(QUEUE);
		self.path = Some(Path { generation, commands, events, connected: false, failed: false });
		if matches!(seat, 1 | 2) {
			platform::spawn(run(seat, self.stun.clone(), rx, tx));
		}
	}

	fn signal(&mut self, generation: u64, signal: Signal) {
		if let Some(path) = self.path.as_mut().filter(|p| p.generation == generation) {
			// Never use an incomplete signaling transcript.
			if path.commands.try_send(Command::Signal(signal)).is_err() {
				path.failed = true;
			}
		}
	}

	fn send(&mut self, packet: &[u8]) -> bool {
		(1..=LIMIT).contains(&packet.len())
			&& self.path.as_ref().is_some_and(|p| {
				p.connected
					&& !p.failed && p.commands.try_send(Command::Send(packet.to_vec())).is_ok()
			})
	}

	fn poll(&mut self) -> Option<(u64, PeerEvent)> {
		let p = self.path.as_mut()?;
		let generation = p.generation;
		let event = if p.failed || p.commands.is_closed() {
			PeerEvent::Failed
		} else {
			p.events.try_recv().ok()?
		};
		match &event {
			PeerEvent::Connected => p.connected = true,
			PeerEvent::Failed => self.close(),
			_ => {}
		}
		Some((generation, event))
	}

	fn close(&mut self) {
		// Each generation has distinct queues. Dropping both ends here cuts off
		// old callbacks immediately and wakes the worker to close its socket.
		self.path = None;
	}
}

async fn run(
	seat: Seat,
	stun: Option<String>,
	mut rx: Receiver<Command>,
	events: Sender<PeerEvent>,
) {
	let Ok(channel) = platform::Channel::open(stun, events.clone()).await else { return };
	let _ = negotiate(&channel, seat, &mut rx, &events).await;
	channel.close().await;
}

async fn negotiate(
	channel: &platform::Channel,
	seat: Seat,
	rx: &mut Receiver<Command>,
	events: &Sender<PeerEvent>,
) -> Result<(), ()> {
	let send = |s| events.try_send(PeerEvent::Signal(s)).map_err(|_| ());
	if seat == 1 {
		send(Signal::Offer(channel.describe(true).await?))?;
	}
	let mut described = false;
	let mut pending = Vec::new();
	while let Some(command) = rx.recv().await {
		if rx.is_closed() {
			break;
		}
		match command {
			Command::Signal(Signal::Offer(sdp)) if seat == 2 && !described => {
				channel.remote(true, sdp).await?;
				send(Signal::Answer(channel.describe(false).await?))?;
			}
			Command::Signal(Signal::Answer(sdp)) if seat == 1 && !described => {
				channel.remote(false, sdp).await?;
			}
			Command::Signal(s @ (Signal::Candidate(_) | Signal::End)) => {
				let candidate = if let Signal::Candidate(s) = s { Some(s) } else { None };
				if described {
					channel.ice(candidate).await;
				} else if pending.len() < QUEUE {
					pending.push(candidate);
				} else {
					return Err(());
				}
				continue;
			}
			Command::Signal(Signal::Close | Signal::Restart) => break,
			Command::Signal(_) => continue, // wrong negotiation role or duplicate
			Command::Send(packet) => {
				channel.send(packet).await?;
				continue;
			}
		}
		described = true;
		for ice in pending.drain(..) {
			channel.ice(ice).await;
		}
	}
	Ok(())
}
