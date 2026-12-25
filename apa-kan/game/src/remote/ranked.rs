//! Ranked lobbies poll with a signed game offer. A matching reservation
//! transitions into the same signed session used by private challenges.
use super::*;
use std::sync::Arc;
use web_time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct Ticket {
	id: String,
	account: String,
	url: String,
	offer: Vec<u8>,
	cancel: Vec<u8>,
	last: Option<Instant>,
	sending: bool,
	closing: bool,
	elo: Option<i32>,
}
static QUEUE: Mutex<Option<Ticket>> = Mutex::new(None);

#[derive(serde::Deserialize)]
struct Search {
	game: Option<String>,
	waiting: bool,
	elo: i32,
}
pub fn searching() -> bool {
	QUEUE.lock().is_ok_and(|q| q.is_some())
}
pub fn label() -> Option<String> {
	let q = QUEUE.lock().ok()?;
	let t = q.as_ref()?;
	if t.closing {
		return Some("Cancelling…".into());
	}
	let elo = t.elo.map(|e| format!(" · {} Elo", e / 1000)).unwrap_or_default();
	Some(format!("Finding a player{elo}"))
}
pub fn cancel() {
	if let Ok(mut q) = QUEUE.lock() {
		if let Some(t) = q.as_mut() {
			t.closing = true;
			t.last = None;
		}
	}
}
fn complete(value: Result<String, String>) {
	if let Ok(mut lobby) = LOBBY.lock() {
		*lobby = Creation::Ready(value, None);
	}
}
pub fn start(host: &HostConfig, blitz: bool) -> bool {
	let (Some(info), Some(url), Some(signer)) =
		(host.api("/v1/ledger"), host.api("/v1/matchmaking"), identity::signer())
	else {
		return false;
	};
	{
		let Ok(mut lobby) = LOBBY.lock() else { return false };
		if !matches!(*lobby, Creation::Idle) {
			return false;
		}
		*lobby = Creation::Creating;
	}
	let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
	let id = format!("rank-v1-{}-{stamp}-{}", if blitz { 2 } else { 5 }, new_game_id());
	let stream = game_stream(&id);
	let account = signer.account().to_hex();
	if let Ok(mut q) = QUEUE.lock() {
		*q = Some(Ticket {
			id: id.clone(),
			account,
			url,
			offer: vec![],
			cancel: vec![],
			last: None,
			sending: false,
			closing: false,
			elo: None,
		});
	}
	ehttp::fetch(ehttp::Request::get(info), move |r| {
		let prepare = || {
			let header: Info = serde_json::from_slice(&r.ok().filter(|r| r.ok)?.bytes).ok()?;
			if identity::account_hex() != signer.account().to_hex() {
				return None;
			}
			let seed_commit = seed_commitment(&stream, &identity::deal_salt(&stream)?);
			let sign = |payload| {
				serde_json::to_vec(
					&signer.sign(&header.chain, &stream, 0, GENESIS_PREV, payload).ok()?,
				)
				.ok()
			};
			Some((
				sign(TxPayload::GameCreateOwnedV1 {
					owned: owned_slots(),
					seat: 1,
					label: String::new(),
					seed_commit,
					preview_pk: None,
				})?,
				sign(TxPayload::GameCancel)?,
			))
		};
		let result = prepare();
		let Ok(mut q) = QUEUE.lock() else { return };
		let Some(t) = q.as_mut().filter(|t| t.id == id) else { return };
		if let Some((a, b)) = result {
			t.offer = a;
			t.cancel = b;
		} else {
			*q = None;
			complete(Err("Could not sign the queue request.".into()));
		}
	});
	true
}
pub(super) fn poll() {
	let Ok(mut q) = QUEUE.lock() else { return };
	let Some(t) = q.as_mut() else { return };
	if t.account != identity::account_hex() {
		t.closing = true;
	}
	if t.offer.is_empty()
		|| t.sending
		|| t.last.is_some_and(|t| t.elapsed() < Duration::from_secs(2))
	{
		return;
	}
	let id = t.id.clone();
	let mut req =
		ehttp::Request::post(&t.url, if t.closing { t.cancel.clone() } else { t.offer.clone() });
	req.headers = ehttp::Headers::new(&[("Content-Type", "application/json")]);
	t.sending = true;
	t.last = Some(Instant::now());
	drop(q);
	ehttp::fetch(req, move |r| {
		let Ok(mut q) = QUEUE.lock() else { return };
		let Some(t) = q.as_mut().filter(|t| t.id == id) else { return };
		t.sending = false;
		let result = match r {
			Ok(r) if r.ok => serde_json::from_slice::<Search>(&r.bytes).ok(),
			Ok(r) if r.status == 503 => return,
			_ => None,
		};
		if let Some(reply) = result {
			if reply.waiting {
				t.elo = Some(reply.elo);
				return;
			}
			if let Some(game) = reply.game.filter(|_| identity::account_hex() == t.account) {
				complete(Ok(game));
			} else if let Ok(mut lobby) = LOBBY.lock() {
				*lobby = Creation::Idle;
			}
		} else {
			complete(Err("Queue unavailable or expired. Check your account and retry.".into()));
		}
		*q = None;
	});
}
#[derive(serde::Deserialize, Clone)]
pub struct Score {
	ms: [u64; 2],
	active: Option<u8>,
	pub outcome: Option<String>,
	pub winner: Option<u8>,
	pub delta: i32,
}
pub struct Timer {
	url: String,
	last: Option<Instant>,
	sample: Arc<Mutex<Option<(Instant, Score)>>>,
}
impl Timer {
	pub fn new(host: &HostConfig, id: &str) -> Option<Self> {
		if !id.starts_with("rank-v1-") {
			return None;
		}
		Some(Self {
			url: host.api(&format!("/v1/matchmaking/{id}"))?,
			last: None,
			sample: Arc::default(),
		})
	}
	pub fn score(&self) -> Option<Score> {
		Some(self.sample.lock().ok()?.as_ref()?.1.clone())
	}
	pub fn time(&self, side: crate::game::Player) -> Option<u64> {
		let guard = self.sample.lock().ok()?;
		let (at, score) = guard.as_ref()?;
		let elapsed = if score.active == Some(apa_kan_view::seat_of(side)) {
			at.elapsed().as_millis() as u64
		} else {
			0
		};
		Some(score.ms[side.index()].saturating_sub(elapsed))
	}
	pub fn tick(&mut self) {
		if self.last.is_some_and(|t| t.elapsed() < Duration::from_millis(1500))
			|| self.score().is_some_and(|c| c.outcome.is_some())
		{
			return;
		}
		let sent = Instant::now();
		self.last = Some(sent);
		let slot = self.sample.clone();
		ehttp::fetch(ehttp::Request::get(&self.url), move |r| {
			let Ok(r) = r else { return };
			if let Ok(c) = serde_json::from_slice::<Score>(&r.bytes) {
				if let Ok(mut sample) = slot.lock() {
					if sample.as_ref().is_none_or(|(t, _)| *t < sent) {
						*sample = Some((Instant::now(), c));
					}
				}
			}
		});
	}
}
