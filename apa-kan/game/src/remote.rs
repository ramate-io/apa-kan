//! Adapter from the Bevy schedule to a single hosted client. Setup transactions
//! and deliberate leave use the existing signed HTTP path. Gameplay signing is
//! dispatched only after the position and optional preview are available.
pub mod ranked;
mod sign;

pub use crate::identity;
use crate::{
	game::{Action, Game},
	host::HostConfig,
};
use apa_kan_net::{Client, HttpWebSocketHost, Session, Update, WebRtcPeer};
use apa_kan_tx::{
	game_stream, preview::PreviewKey, seed_commitment, TxPayload, TxResponse, GENESIS_PREV,
};
use apa_kan_view::{DraftRound, GamePhase, Seat};
use std::sync::{
	atomic::{AtomicBool, Ordering},
	Mutex, OnceLock,
};

const PREF: &str = "apakan.direct.v1";
fn preference() -> &'static AtomicBool {
	static ON: OnceLock<AtomicBool> = OnceLock::new();
	ON.get_or_init(|| {
		AtomicBool::new(
			identity::local_get(PREF).as_deref() == Some("true")
				|| std::env::var("APAKAN_DIRECT").as_deref() == Ok("1"),
		)
	})
}
pub fn direct_enabled() -> bool {
	preference().load(Ordering::Relaxed)
}
pub fn set_direct(enabled: bool) {
	preference().store(enabled, Ordering::Relaxed);
	identity::local_set(PREF, Some(if enabled { "true" } else { "false" }));
}

/// Optional process-relative timing only. Never collect an action or identity.
pub fn stamp(event: &str) {
	static START: OnceLock<web_time::Instant> = OnceLock::new();
	static ENABLED: OnceLock<bool> = OnceLock::new();
	if *ENABLED.get_or_init(|| {
		std::env::var("APAKAN_NET_TIMING").as_deref() == Ok("1")
			|| option_env!("APAKAN_NET_TIMING") == Some("1")
	}) {
		let us = START.get_or_init(web_time::Instant::now).elapsed().as_micros();
		bevy::log::info!("hosted {event} {us}us");
	}
}

pub fn game_link(host: &HostConfig, id: &str) -> String {
	host.share_url(&crate::route::Route::Game { id: id.into() })
}

pub fn new_game_id() -> String {
	hex::encode(rand::random::<[u8; 12]>())
}

// Only lobby creation predates a match. One slot transfers ownership of the
// ephemeral key to the resulting game route, and never to another attachment.
enum Creation {
	Idle,
	Creating,
	Ready(Result<String, String>, Option<PreviewKey>),
	Attach(String, PreviewKey),
}
static LOBBY: Mutex<Creation> = Mutex::new(Creation::Idle);

pub(crate) fn creating() -> bool {
	LOBBY.lock().is_ok_and(|s| !matches!(*s, Creation::Idle))
}

pub fn created() -> Option<Result<String, String>> {
	ranked::poll();
	let mut lobby = LOBBY.lock().ok()?;
	if !matches!(*lobby, Creation::Ready(..)) {
		return None;
	}
	let Creation::Ready(result, key) = std::mem::replace(&mut *lobby, Creation::Idle) else {
		return None;
	};
	if let (Ok(id), Some(key)) = (&result, key) {
		*lobby = Creation::Attach(id.clone(), key);
	}
	Some(result)
}

fn claim_key(id: &str) -> Option<PreviewKey> {
	let mut lobby = LOBBY.lock().ok()?;
	if matches!(&*lobby, Creation::Attach(game, _) if game == id) {
		if let Creation::Attach(_, key) = std::mem::replace(&mut *lobby, Creation::Idle) {
			return Some(key);
		}
	}
	None
}

#[derive(serde::Deserialize)]
struct Info {
	chain: String,
}

// Only this account's active replacement list crosses the web handoff.
// The server checks the paid, delivered instance at seat admission.
pub(crate) fn owned_slots() -> Vec<apa_kan_view::OwnedSlot> {
	#[cfg(target_arch = "wasm32")]
	{
		use wasm_bindgen::prelude::*;
		#[wasm_bindgen]
		extern "C" {
			#[wasm_bindgen(catch, js_namespace = globalThis, js_name = apakanDeck)]
			fn deck(account: &str) -> Result<String, JsValue>;
		}
		if !identity::is_locked() {
			return deck(&identity::account_hex())
				.ok()
				.and_then(|s| serde_json::from_str(&s).ok())
				.unwrap_or_default();
		}
	}
	Vec::new()
}

pub fn request_starter_challenge(host: &HostConfig) -> bool {
	let (Some(info), Some(post), Some(signer)) =
		(host.api("/v1/ledger"), host.api("/v1/tx"), identity::signer())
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
	let id = new_game_id();
	let stream = game_stream(&id);
	let key = direct_enabled().then(PreviewKey::fresh);
	let public = key.as_ref().map(PreviewKey::public);
	let complete = move |result| {
		if let Ok(mut lobby) = LOBBY.lock() {
			*lobby = Creation::Ready(result, key);
		}
	};

	ehttp::fetch(ehttp::Request::get(info), move |res| {
		let prepare = || {
			let r = res.ok().filter(|r| r.ok)?;
			let info: Info = serde_json::from_slice(&r.bytes).ok()?;
			if !std::sync::Arc::ptr_eq(&identity::signer()?, &signer) {
				return None;
			}
			let seed_commit = seed_commitment(&stream, &identity::deal_salt(&stream)?);
			let payload = TxPayload::GameCreateOwnedV2 {
				owned: owned_slots(),
				seat: 1,
				label: String::new(),
				seed_commit,
				preview_pk: public,
			};
			signer.sign(&info.chain, &stream, 0, GENESIS_PREV, payload).ok()
		};
		let Some(tx) = prepare() else {
			return complete(Err("Cannot load the ledger or sign with this account.".into()));
		};
		let Ok(bytes) = serde_json::to_vec(&tx) else {
			return complete(Err("Cannot encode game.".into()));
		};
		let mut req = ehttp::Request::post(post, bytes);
		req.headers = ehttp::Headers::new(&[("Content-Type", "application/json")]);
		ehttp::fetch(req, move |res| {
			let result = res
				.ok()
				.filter(|r| r.ok)
				.and_then(|r| serde_json::from_slice::<TxResponse>(&r.bytes).ok())
				.filter(|r| {
					r.view.v == apa_kan_view::J7_OWNED_GAME_SCHEMA
						&& r.view.id == id && Some(r.receipt.tx_id.clone()) == tx.id_hex().ok()
				})
				.map(|_| id)
				.ok_or_else(|| "Host did not confirm game creation.".to_string());
			complete(result);
		});
	});
	true
}

type Live = Client<HttpWebSocketHost, WebRtcPeer>;

pub struct RemoteSession {
	pub ranked: Option<ranked::Timer>,
	pub id: String,
	pub invite: Option<String>,
	pub phase: GamePhase,
	pub seat: Option<Seat>,
	pub labels: [String; 2],
	pub loaded: bool,
	pub inflight: bool,
	account: String,
	live: Live,
	signing: Option<sign::Pending>,
	reset_board: bool,
	setup_attempt: Option<String>,
	pub(crate) pending_lineup: Option<(u64, u64)>,
	resigning: bool,
}

impl std::ops::Deref for RemoteSession {
	type Target = Live;
	fn deref(&self) -> &Live {
		&self.live
	}
}
impl std::ops::DerefMut for RemoteSession {
	fn deref_mut(&mut self) -> &mut Live {
		&mut self.live
	}
}

impl RemoteSession {
	pub fn connect(host: &HostConfig, id: &str) -> Self {
		let account = identity::account_hex();
		let stun = std::env::var("APAKAN_STUN_URL")
			.ok()
			.or_else(|| option_env!("APAKAN_STUN_URL").map(String::from));
		let creation = claim_key(id);
		let key = (!id.starts_with("rank-v1-") && direct_enabled())
			.then(|| creation.unwrap_or_else(PreviewKey::fresh));
		let live = Client::new(
			Session::new(id.into(), account.clone()),
			HttpWebSocketHost::new(host.api_url.as_deref().unwrap_or_default(), id),
			WebRtcPeer::new(stun),
			key,
		);
		Self {
			id: id.into(),
			account,
			invite: (!id.starts_with("rank-v1-")).then(|| game_link(host, id)),
			ranked: ranked::Timer::new(host, id),
			live,
			phase: GamePhase::Open,
			seat: None,
			labels: ["P1".into(), "P2".into()],
			loaded: false,
			inflight: false,
			signing: None,
			reset_board: false,
			setup_attempt: None,
			pending_lineup: None,
			resigning: false,
		}
	}

	pub fn player(&self) -> Option<crate::game::Player> {
		self.seat.and_then(apa_kan_view::player_of)
	}
	pub fn status(&self) -> &'static str {
		if self.ranked_over() {
			"Match over"
		} else if self.resigning {
			"Confirming resignation"
		} else if !self.online {
			"Reconnecting"
		} else if self.phase == GamePhase::Drafting {
			if self.signer().is_none() {
				"Unlock your account"
			} else if self.bench_prompt().is_some() {
				"Preparing your deck"
			} else if self.live.pending() {
				"Confirming deck"
			} else {
				"Waiting for opponent’s deck"
			}
		} else if self.session.queued().is_some() {
			"Reply queued privately"
		} else if self.session.incoming() {
			"Provisional"
		} else if self.session.pending() {
			"Confirming"
		} else if !self.push {
			"HTTP fallback"
		} else if self.direct {
			"Direct + host"
		} else if self.ranked.is_none() && direct_enabled() {
			"Host · direct unavailable"
		} else {
			"Server only"
		}
	}
	fn signer(&self) -> Option<std::sync::Arc<apa_kan_tx::TxSigner>> {
		identity::signer().filter(|s| s.account().to_hex() == self.account)
	}
	pub(crate) fn ranked_over(&self) -> bool {
		self.ranked
			.as_ref()
			.and_then(|t| t.score())
			.is_some_and(|s| s.outcome.is_some())
	}
	pub fn can_act(&self, game: &Game) -> Result<(), &'static str> {
		if self.ranked_over() {
			return Err("Match over");
		}
		if self.resigning {
			return Err("Confirming resignation");
		}
		if !self.online {
			return Err("Waiting for the host…");
		}
		if self.phase != GamePhase::Playing {
			return Err(match self.phase {
				GamePhase::Open => "Waiting for the other seat…",
				GamePhase::Revealing => "Dealing…",
				_ => "Game over.",
			});
		}
		if self.inflight {
			return Err("Confirming move…");
		}
		if self.player().is_none() {
			return Err("Spectating.");
		}
		if self.signer().is_none() {
			return Err("Unlock your playing account in Settings.");
		}
		if self.player() != Some(game.current_player()) || game.status().is_over() {
			return Err("Waiting for the other seat…");
		}
		Ok(())
	}

	pub fn act(&mut self, action: Action) -> Result<bool, String> {
		self.can_act(self.session.game().ok_or("Loading game")?)?;
		if self.session.incoming() {
			self.session.queue(action.into())?;
			return Ok(false);
		}
		let key = self.signer().ok_or("Account locked")?;
		let job = self.live.play(&key, action.into())?;
		stamp("prepared");
		match sign::start(job) {
			Ok(worker) => {
				self.signing = Some(worker);
				self.inflight = true;
				Ok(true)
			}
			Err(e) => {
				self.session.interrupt();
				Err(e)
			}
		}
	}

	fn setup_or_leave(&mut self, payload: TxPayload) -> bool {
		let (Some(signer), Some(view)) = (self.signer(), self.session.view()) else { return false };
		let h = &view.ledger;
		let Ok(tx) = signer.sign(&h.chain, &h.stream, h.seq, &h.head, payload) else {
			return false;
		};
		self.live.submit(tx)
	}

	pub fn bench_prompt(&self) -> Option<(u64, DraftRound, [Vec<u8>; 2])> {
		if self.ranked_over() || self.resigning {
			return None;
		}
		self.session.bench_prompt()
	}

	pub fn choose_bench(&mut self, indices: Vec<u8>) -> Result<(), String> {
		let (seed, round, _) = self.bench_prompt().ok_or("No selection due")?;
		let seat = self.seat.ok_or("No seat")?;
		let chain = &self.session.view().ok_or("No game")?.ledger.chain;
		self.signer().ok_or("Unlock your playing account in Settings.")?;
		// Separate namespaces from game/<id> and from each other. After a
		// restart the original device can re-enter the same ordered choices.
		let stage = match round {
			DraftRound::Opening => "opening",
			DraftRound::Extend => "extend",
		};
		let salt =
			identity::deal_salt(&format!("bench/v1/{chain}/{}/{seed}/{seat}/{stage}", self.id))
				.ok_or("Account locked")?;
		self.session.choose_bench(indices, salt)
	}

	// A ranked resignation must survive a pending move or a stale head.
	// Keep the transport alive until the server confirms the result.
	pub fn resign_ranked(&mut self) -> bool {
		if self.ranked.is_none()
			|| self.ranked_over()
			|| self.seat.is_none()
			|| !matches!(self.phase, GamePhase::Playing | GamePhase::Drafting)
		{
			return false;
		}
		self.resigning = true;
		self.session.cancel_reply();
		true
	}

	pub fn leave(&mut self) {
		if self.ranked_over() {
			return;
		}
		if self.seat.is_some() && matches!(self.phase, GamePhase::Playing | GamePhase::Drafting) {
			self.setup_or_leave(TxPayload::GameResign);
		}
	}
	pub fn resume(&mut self) {
		self.signing = None;
		self.setup_attempt = None;
		self.reset_board |= self.live.network_changed().present;
	}
	fn setup(&mut self) {
		if self.ranked_over() {
			return;
		}
		let Some(view) = self.session.view() else { return };
		let h = &view.ledger;
		if self.setup_attempt.as_ref() == Some(&h.head)
			|| !self.online
			|| self.live.pending()
			|| self.signer().is_none()
		{
			return;
		}
		let payload = match (view.phase, self.seat) {
			(GamePhase::Playing | GamePhase::Drafting, Some(_)) if self.resigning => {
				TxPayload::GameResign
			}
			(GamePhase::Drafting, Some(_)) => {
				let Some(payload) = self.session.bench_transaction() else { return };
				payload
			}
			(GamePhase::Open, None) if apa_kan_view::uses_owned_decks(view.v) => {
				TxPayload::GameJoinOwnedV1 {
					label: String::new(),
					preview_pk: self.live.preview_public(),
					owned: ranked::reserved(&self.id).unwrap_or_else(owned_slots),
				}
			}
			(GamePhase::Open, None) => {
				TxPayload::GameJoin { label: String::new(), preview_pk: self.live.preview_public() }
			}
			(GamePhase::Revealing, Some(_)) => {
				let Some(salt) = identity::deal_salt(&h.stream) else { return };
				if seed_commitment(&h.stream, &salt) != view.seed_commit {
					return;
				}
				TxPayload::GameReveal { salt: hex::encode(salt) }
			}
			_ => return,
		};
		let head = h.head.clone();
		if self.setup_or_leave(payload) {
			self.setup_attempt = Some(head);
		}
	}
	pub fn tick(&mut self, now: u64) -> Update {
		if let Some(t) = self.ranked.as_mut() {
			t.tick();
		}
		let key = self.signer();
		let incoming = self.session.incoming();
		let mut out = self.live.tick(now, key.as_deref());
		if (!self.live.online || out.warning.is_some()) && !self.live.pending() {
			self.setup_attempt = None;
		}
		if out.committed.is_some() {
			stamp("confirmed");
		}
		if !incoming && self.session.incoming() {
			stamp("preview");
		}
		if std::mem::take(&mut self.reset_board) {
			out.present = true;
			out.corrected = true;
		}
		if let Some(view) = self.live.session.view() {
			self.loaded = true;
			self.seat = self.live.session.seat();
			self.phase = view.phase;
			self.labels = [0, 1].map(|i| {
				view.seats[i]
					.as_ref()
					.map_or_else(|| format!("P{}", i + 1), |s| s.label.clone())
			});
		}
		if !self.session.pending() {
			self.signing = None;
		}
		if let Some(result) = self.signing.as_mut().and_then(sign::Pending::poll) {
			self.signing = None;
			if let Err(e) = result.and_then(|tx| {
				self.live.submit(tx).then_some(()).ok_or("Could not submit move.".to_owned())
			}) {
				self.session.interrupt();
				out.present = true;
				out.corrected = true;
				out.warning = Some(e);
			}
		}
		self.setup();
		self.inflight = self.session.pending() || self.live.pending();
		if let Some(action) = out.reply.take() {
			if self.act(action.into()).is_ok() {
				out.present = true;
			} else {
				out.warning = Some("Queued reply cancelled.".into());
			}
		}
		out
	}
}
