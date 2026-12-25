//! Ranked lobbies poll with a signed game offer. A matching reservation
//! transitions into the same signed session used by private challenges.
use super::*;
use std::sync::Arc;
use web_time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// Only a short-lived public ticket reference survives reload. Never store
// signatures, keys or match capabilities. Resume only in this tab/account.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Pending {
	id: String,
	blitz: bool,
	closing: bool,
	seen: u64,
	owned: Vec<apa_kan_view::OwnedSlot>,
}
fn now_ms() -> u64 {
	SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
fn key(account: &str, api: &str) -> String {
	format!("ododo.queue.v1.{api}.{account}")
}
#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
	web_sys::window()?.session_storage().ok().flatten()
}
fn remember(_key: &str, _value: Option<&Pending>) {
	#[cfg(target_arch = "wasm32")]
	if let Some(storage) = storage() {
		if let Some(json) = _value.and_then(|v| serde_json::to_string(v).ok()) {
			let _ = storage.set_item(_key, &json);
		} else {
			let _ = storage.remove_item(_key);
		}
	}
}

#[cfg(any(target_arch = "wasm32", test))]
impl Pending {
	fn valid(&self, now: u64) -> bool {
		let prefix = if self.blitz { "rank-v1-2-" } else { "rank-v1-5-" };
		let Some((stamp, nonce)) = self.id.strip_prefix(prefix).and_then(|v| v.split_once('-'))
		else {
			return false;
		};
		self.seen.abs_diff(now) < 45_000
			&& self.owned.len() <= 27
			&& nonce.len() == 24
			&& nonce.bytes().all(|c| c.is_ascii_hexdigit())
			&& stamp.parse::<u64>().is_ok_and(|n| n.abs_diff(now) < 600_000)
	}
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn resume_search(host: &HostConfig) -> Option<bool> {
	let key = key(&identity::account_hex(), &host.api("/v1/matchmaking")?);
	let pending: Pending = serde_json::from_str(&storage()?.get_item(&key).ok()??).ok()?;
	if !pending.valid(now_ms()) {
		remember(&key, None);
		return None;
	}
	let blitz = pending.blitz;
	begin(host, pending).then_some(blitz)
}

type Swaps = Vec<apa_kan_view::OwnedSlot>;
static RESERVATION: Mutex<Option<(String, Swaps)>> = Mutex::new(None);
pub(super) fn reserved(id: &str) -> Option<Swaps> {
	RESERVATION
		.lock()
		.ok()?
		.as_ref()
		.filter(|(game, _)| game == id)
		.map(|(_, owned)| owned.clone())
}

struct Ticket {
	pending: Pending,
	account: String,
	url: String,
	offer: Vec<u8>,
	cancel: Vec<u8>,
	last: Option<Instant>,
	request: Option<Instant>,
	failed_at: Option<Instant>,
	elo: Option<i32>,
}
static QUEUE: Mutex<Option<Ticket>> = Mutex::new(None);

#[derive(serde::Deserialize)]
struct Search {
	game: Option<String>,
	owned: Option<Swaps>,
	waiting: bool,
	elo: i32,
}
pub fn searching() -> bool {
	QUEUE.lock().is_ok_and(|q| q.is_some())
}
pub fn label() -> Option<String> {
	let q = QUEUE.lock().ok()?;
	let t = q.as_ref()?;
	if t.pending.closing {
		return Some("Cancelling…".into());
	}
	if t.failed_at.is_some() {
		return Some("Reconnecting to the queue…".to_owned());
	}
	let elo = t.elo.map(|e| format!(" · {:.1} Elo", f64::from(e) / 1000.)).unwrap_or_default();
	Some(format!("Finding a player{elo}"))
}
pub fn cancel() {
	if let Ok(mut q) = QUEUE.lock() {
		if let Some(t) = q.as_mut() {
			t.pending.closing = true;
			remember(&key(&t.account, &t.url), Some(&t.pending));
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
	let stamp = now_ms();
	begin(
		host,
		Pending {
			id: format!("rank-v1-{}-{stamp}-{}", if blitz { 2 } else { 5 }, new_game_id()),
			blitz,
			closing: false,
			seen: stamp,
			owned: owned_slots(),
		},
	)
}
fn begin(host: &HostConfig, pending: Pending) -> bool {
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
	let id = pending.id.clone();
	let owned = pending.owned.clone();
	let stream = game_stream(&id);
	let account = signer.account().to_hex();
	if let Ok(mut q) = QUEUE.lock() {
		remember(&key(&account, &url), Some(&pending));
		*q = Some(Ticket {
			pending,
			account,
			url,
			offer: vec![],
			cancel: vec![],
			last: None,
			request: Some(Instant::now()),
			failed_at: None,
			elo: None,
		});
	}
	let mut req = ehttp::Request::get(info);
	req.timeout = Some(Duration::from_secs(8));
	ehttp::fetch(req, move |r| {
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
					owned,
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
		let Some(t) = q.as_mut().filter(|t| t.pending.id == id) else { return };
		if let Some((a, b)) = result {
			t.request = None;
			t.offer = a;
			t.cancel = b;
		} else {
			remember(&key(&t.account, &t.url), None);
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
		t.pending.closing = true;
	}
	// Browser fetch can outlive the request timeout. Free the lobby
	// without allowing stale responses to attach a later ticket.
	if t.request.is_some_and(|at| at.elapsed() > Duration::from_secs(15)) {
		remember(&key(&t.account, &t.url), None);
		*q = None;
		complete(Err("Search timed out. Unconfirmed tickets expire within 45 seconds.".into()));
		return;
	}
	if t.offer.is_empty()
		|| t.request.is_some()
		|| t.last.is_some_and(|t| t.elapsed() < Duration::from_secs(2))
	{
		return;
	}
	let id = t.pending.id.clone();
	let mut req = ehttp::Request::post(
		&t.url,
		if t.pending.closing { t.cancel.clone() } else { t.offer.clone() },
	);
	req.timeout = Some(Duration::from_secs(8));
	req.headers = ehttp::Headers::new(&[("Content-Type", "application/json")]);
	t.request = Some(Instant::now());
	t.last = Some(Instant::now());
	drop(q);
	ehttp::fetch(req, move |r| {
		let Ok(mut q) = QUEUE.lock() else { return };
		let Some(t) = q.as_mut().filter(|t| t.pending.id == id) else { return };
		t.request = None;
		let result = match r {
			Ok(r) if r.ok => serde_json::from_slice::<Search>(&r.bytes).ok(),
			Err(_) | Ok(ehttp::Response { status: 500..=599, .. })
				if t.failed_at.get_or_insert_with(Instant::now).elapsed()
					< Duration::from_secs(10) =>
			{
				return
			}
			_ => None,
		};
		if let Some(reply) = result {
			if reply.waiting {
				t.failed_at = None;
				t.pending.seen = now_ms();
				remember(&key(&t.account, &t.url), Some(&t.pending));
				t.elo = Some(reply.elo);
				return;
			}
			if let Some(game) = reply.game.filter(|_| identity::account_hex() == t.account) {
				if let Ok(mut handoff) = RESERVATION.lock() {
					*handoff = Some((
						game.clone(),
						reply.owned.unwrap_or_else(|| t.pending.owned.clone()),
					));
				}
				complete(Ok(game));
			} else if let Ok(mut lobby) = LOBBY.lock() {
				*lobby = Creation::Idle;
			}
		} else {
			complete(Err("Queue unavailable or expired. Check your account and retry.".into()));
		}
		remember(&key(&t.account, &t.url), None);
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
		let mut request = ehttp::Request::get(&self.url);
		request.timeout = Some(Duration::from_secs(6));
		ehttp::fetch(request, move |r| {
			let Some(r) = r.ok().filter(|r| r.ok) else { return };
			if let Ok(c) = serde_json::from_slice::<Score>(&r.bytes) {
				if let Ok(mut sample) = slot.lock() {
					if sample
						.as_ref()
						.is_none_or(|(t, previous)| previous.outcome.is_none() && *t < sent)
					{
						*sample = Some((Instant::now(), c));
					}
				}
			}
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn resume_only_fresh_clock_bound_tickets() {
		let mut t = Pending {
			id: "rank-v1-2-500000-0123456789abcdef01234567".into(),
			blitz: true,
			closing: false,
			seen: 510000,
			owned: vec![],
		};
		assert!(t.valid(520000));
		t.closing = true;
		assert!(t.valid(520000));
		assert!(!t.valid(555000));
		t.blitz = false;
		assert!(!t.valid(520000));
	}
}
