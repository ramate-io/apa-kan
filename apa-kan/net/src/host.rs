//! One client per game. Dropping it invalidates every outstanding callback.
//! A read, a signed POST and the socket can all make progress independently.
use super::*;
use ewebsock::{WsEvent, WsMessage, WsSender};
use std::ops::ControlFlow;
use std::sync::{
	mpsc::{sync_channel, Receiver, SyncSender, TryRecvError},
	Mutex,
};
use std::time::Duration;

#[cfg(target_arch = "wasm32")]
type Sender = send_wrapper::SendWrapper<WsSender>;
#[cfg(not(target_arch = "wasm32"))]
type Sender = WsSender;

struct Socket {
	sender: Sender,
	events: Mutex<Receiver<WsEvent>>,
	ping: u64,
	deadline: u64,
	ready: bool,
}

pub struct HttpWebSocketHost {
	base: String,
	id: String,
	cursor: Option<LedgerHead>,
	socket: Option<Socket>,
	retry: u64,
	backoff: u64,
	fallback: u64,
	now: u64,
	http: SyncSender<HostEvent>,
	events: Mutex<Receiver<HostEvent>>,
	reading: bool,
	writing: Option<(u64, String)>,
	snapshots: u64,
}

impl HttpWebSocketHost {
	pub fn new(base: &str, id: &str) -> Self {
		let (http, events) = sync_channel(4);
		Self {
			base: base.trim_end_matches('/').to_owned(),
			id: id.into(),
			cursor: None,
			socket: None,
			retry: 0,
			backoff: 500,
			fallback: 0,
			now: 0,
			http,
			events: Mutex::new(events),
			reading: false,
			writing: None,
			snapshots: 0,
		}
	}
	pub fn push_ready(&self) -> bool {
		self.socket.as_ref().is_some_and(|s| s.ready)
	}
	pub fn snapshot_count(&self) -> u64 {
		self.snapshots
	}

	fn completed(&mut self, id: &str) {
		if self.writing.as_ref().is_some_and(|(_, tx)| tx == id) {
			self.writing = None;
		}
	}

	fn connect(&mut self) -> Option<Socket> {
		let url = format!("{}/v1/games/{}/live", self.base.replacen("http", "ws", 1), self.id);
		let (tx, rx) = sync_channel(64);
		let options = ewebsock::Options {
			max_incoming_frame_size: 64 * 1024,
			read_timeout: Some(Duration::from_millis(3)),
			..Default::default()
		};
		let sender = ewebsock::ws_connect(
			url,
			options,
			Box::new(move |event| {
				if tx.try_send(event).is_ok() {
					ControlFlow::Continue(())
				} else {
					ControlFlow::Break(())
				}
			}),
		)
		.ok()?;
		#[cfg(target_arch = "wasm32")]
		let sender = send_wrapper::SendWrapper::new(sender);
		Some(Socket {
			sender,
			events: Mutex::new(rx),
			ping: self.now + 10_000,
			deadline: self.now + 10_000,
			ready: false,
		})
	}

	fn lost(&mut self) -> Option<HostEvent> {
		self.socket = None;
		self.retry = self.now + self.backoff + rand::random::<u64>() % 500;
		self.backoff = (self.backoff * 2).min(30_000);
		Some(HostEvent::Disconnected)
	}
	fn socket_event(&mut self) -> Option<HostEvent> {
		let s = self.socket.as_mut()?;
		let event = s.events.get_mut().ok()?.try_recv();
		match event {
			Ok(WsEvent::Opened) => {
				// The host waits for Subscribe before sending its first frame.
				// A queued close can overtake a stalled browser's first update.
				// Reconnect instead of writing to a socket that has already closed.
				if !matches!(s.events.get_mut().ok()?.try_recv(), Err(TryRecvError::Empty)) {
					return self.lost();
				}
				self.send(ClientFrame::Subscribe(self.cursor.clone()?));
			}
			Ok(WsEvent::Message(WsMessage::Text(text))) if text.len() <= 65536 => {
				let Ok(frame) = serde_json::from_str::<ServerFrame>(&text) else {
					return self.lost();
				};
				if matches!(frame, ServerFrame::Ready(_)) {
					s.ready = true;
					self.backoff = 500;
				}
				if matches!(frame, ServerFrame::Resync) {
					self.network_changed();
				} else {
					s.deadline = self.now + 25_000;
				}
				return Some(HostEvent::Frame(frame));
			}
			Ok(WsEvent::Message(_)) => {}
			Err(TryRecvError::Empty) => {
				if self.now >= s.deadline {
					return self.lost();
				}
				if self.now >= s.ping {
					s.ping = self.now + 10_000;
					self.send(ClientFrame::Ping);
				}
			}
			_ => return self.lost(),
		}
		None
	}

	fn read(&mut self, from: Option<u64>) {
		if self.reading {
			return;
		}
		self.reading = true;
		let mut url = format!("{}/v1/games/{}", self.base, self.id);
		if let Some(seq) = from {
			url.push_str(&format!("/txs?from={seq}"));
		} else {
			self.snapshots += 1;
		}
		let tx = self.http.clone();
		let mut request = ehttp::Request::get(url);
		request.timeout = Some(Duration::from_secs(8));
		ehttp::fetch(request, move |r| {
			let event = r.ok().filter(|r| r.ok).and_then(|r| {
				if from.is_some() {
					serde_json::from_slice(&r.bytes).ok().map(HostEvent::History)
				} else {
					serde_json::from_slice(&r.bytes).ok().map(HostEvent::Snapshot)
				}
			});
			let _ = tx.try_send(event.unwrap_or(HostEvent::Unavailable));
		});
	}
}

impl HostTransport for HttpWebSocketHost {
	/// Call after accepting each verified advance, even if push is healthy.
	fn subscribe(&mut self, cursor: LedgerHead) {
		if cursor.stream == apa_kan_tx::game_stream(&self.id) {
			self.cursor = Some(cursor);
		}
	}
	fn snapshot(&mut self) {
		self.read(None);
	}
	fn history(&mut self, from: u64) {
		self.read(Some(from));
	}

	fn submit(&mut self, tx: SignedTx) -> bool {
		if self.writing.as_ref().is_some_and(|(seq, _)| *seq >= tx.body.seq)
			|| tx.body.stream != apa_kan_tx::game_stream(&self.id)
		{
			return false;
		}
		let (Ok(id), Ok(body)) = (tx.id_hex(), serde_json::to_vec(&tx)) else { return false };
		let mut req = ehttp::Request::post(format!("{}/v1/tx", self.base), body);
		req.headers = ehttp::Headers::new(&[
			("Content-Type", "application/json"),
			("Accept", "application/json"),
		]);
		req.timeout = Some(Duration::from_secs(10));
		self.writing = Some((tx.body.seq, id.clone()));
		let out = self.http.clone();
		ehttp::fetch(req, move |r| {
			let event = match r {
				Ok(r) if r.ok => serde_json::from_slice::<TxResponse>(&r.bytes)
					.ok()
					.filter(|x| x.receipt.tx_id == id && x.view.ledger.head == id)
					.map(|x| HostEvent::Accepted(Box::new(x)))
					.unwrap_or(HostEvent::Unknown { id }),
				Ok(r) if (400..500).contains(&r.status) => HostEvent::Rejected {
					id,
					message: serde_json::from_slice::<apa_kan_tx::TxError>(&r.bytes)
						.map(|e| e.to_string())
						.unwrap_or_else(|_| format!("HTTP {}", r.status)),
				},
				_ => HostEvent::Unknown { id },
			};
			let _ = out.try_send(event);
		});
		true
	}
	fn send(&mut self, frame: ClientFrame) -> bool {
		let (Some(s), Ok(text)) = (&mut self.socket, serde_json::to_string(&frame)) else {
			return false;
		};
		if text.len() > 65536 {
			return false;
		}
		s.sender.send(WsMessage::Text(text));
		true
	}
	fn poll(&mut self, now_ms: u64) -> Option<HostEvent> {
		self.now = now_ms;
		if let Ok(e) = self.events.get_mut().ok()?.try_recv() {
			match e {
				HostEvent::Snapshot(_) | HostEvent::Unavailable | HostEvent::History(_) => {
					self.reading = false;
					self.fallback = now_ms + 1500;
				}
				HostEvent::Accepted(ref reply) => self.completed(&reply.receipt.tx_id),
				HostEvent::Rejected { ref id, .. } | HostEvent::Unknown { ref id } => {
					self.completed(id);
				}
				_ => {}
			}
			return Some(e);
		}
		if !self.push_ready() && now_ms >= self.fallback {
			self.snapshot();
		}
		if self.socket.is_none() && self.cursor.is_some() && now_ms >= self.retry {
			self.socket = self.connect();
			if self.socket.is_none() {
				return self.lost();
			}
		}
		self.socket_event()
	}
	fn network_changed(&mut self) {
		// Every callback captures its own generation's sender. Replacing the
		// receiver invalidates both pre-suspend reads and ambiguous writes.
		let (http, events) = sync_channel(4);
		self.http = http;
		self.events = Mutex::new(events);
		self.reading = false;
		self.writing = None;
		self.socket = None;
		self.retry = 0;
		self.fallback = 0;
		self.backoff = 500;
	}
}
