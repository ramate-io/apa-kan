//! Signed tickets are precommitted owned-deck game offers. The second
//! arrival creates the game. Both seats remain bound to the reservation.
//! Only ranked streams pass through this admission gate. The signed game
//! record stays replayable without consulting wall time or changing v4.
use crate::{
	api::{tx_error, GameApiError},
	streams::host_err,
	AppState,
};
use apa_kan_account::{crypto::VerifyingKeyBytes, AccountId};
use apa_kan_tx::{
	game_id_of, GameState, KeyStatus, SignedTx, TxError, TxPayload, TxResponse, GENESIS_PREV,
};
use apa_kan_view::{GamePhase, HostedGameView, OwnedSlot};
use axum::{
	extract::{Path, State},
	Json,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HEARTBEAT: i64 = 45_000;
const SETUP: i64 = 300_000;
const LEASE: i64 = 3_000;
const WINDOW: i64 = 600_000;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Pool {
	queue: Vec<Ticket>,
	games: BTreeMap<String, Match>,
	retired: BTreeMap<String, i64>,
}
#[derive(Serialize, Deserialize)]
struct Ticket {
	#[serde(default)]
	key: Option<VerifyingKeyBytes>,
	#[serde(default)]
	digest: String,
	#[serde(default)]
	issued: i64,
	#[serde(default)]
	chain: String,
	owned: Vec<OwnedSlot>,
	id: String,
	who: AccountId,
	elo: i32,
	since: i64,
	seen: i64,
	blitz: bool,
}
impl Ticket {
	fn fresh(&self, now: i64, chain: &str) -> bool {
		self.chain == chain
			&& self.key.is_some()
			&& (now - WINDOW..=now + 60_000).contains(&self.issued)
			&& now - self.seen < HEARTBEAT
	}
	async fn valid(&self, s: &AppState) -> Result<bool, TxError> {
		let Some(key) = &self.key else { return Ok(false) };
		let status = s.games.keys.status(&self.who, key).await.map_err(error)?;
		if status != KeyStatus::Active {
			return Ok(false);
		}
		match s.games.verify_slots(self.who, &self.owned, status).await {
			Ok(()) => Ok(true),
			Err(TxError::Unauthorized) => Ok(false),
			Err(e) => Err(e),
		}
	}

	fn compatible(&self, other: &Self, now: i64) -> bool {
		let steps = (now - self.since.min(other.since)).max(0) / 20_000;
		self.who != other.who
			&& self.blitz == other.blitz
			&& i64::from(self.elo.abs_diff(other.elo)) <= 150_000 + steps * 100_000
	}
}
#[derive(Serialize, Deserialize)]
struct Match {
	#[serde(default)]
	guest_id: String,
	#[serde(default)]
	command: Option<Box<SignedTx>>,
	guest: Vec<OwnedSlot>,
	players: [AccountId; 2],
	elo: [i32; 2],
	inc: i64,
	seq: u64,
	at: i64,
	pending: Option<i64>,
	clock: Score,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Score {
	ms: [i64; 2],
	active: Option<u8>,
	outcome: Option<String>,
	winner: Option<u8>,
	delta: i32,
}
#[derive(Serialize)]
pub struct Search {
	owned: Option<Vec<OwnedSlot>>,
	game: Option<String>,
	elo: i32,
	waiting: bool,
}

impl Match {
	fn running(&self) -> bool {
		self.clock.outcome.is_none()
	}
	fn display(&self, now: i64) -> Score {
		let mut c = self.clock.clone();
		if let Some(s) = c.active {
			let t = &mut c.ms[usize::from(s - 1)];
			*t = (*t - (now - self.at).max(0)).max(0);
		}
		c
	}
	fn end(
		&mut self,
		reason: &str,
		winner: Option<u8>,
		rated: bool,
		now: i64,
	) -> Vec<(AccountId, i32)> {
		if !self.running() {
			return vec![];
		}
		self.clock = self.display(now);
		self.clock.active = None;
		self.clock.outcome = Some(reason.into());
		self.clock.winner = winner;
		self.at = now;
		if !rated {
			return vec![];
		}
		let expected =
			1. / (1. + 10f64.powf((f64::from(self.elo[1]) - f64::from(self.elo[0])) / 400_000.));
		let score = match winner {
			Some(1) => 1.,
			Some(_) => 0.,
			None => 0.5,
		};
		let delta = (32_000. * (score - expected)).round() as i32;
		self.clock.delta = delta;
		vec![(self.players[0], delta), (self.players[1], -delta)]
	}
	fn expired(&self, now: i64) -> bool {
		self.running()
			&& self.pending.is_none()
			&& match self.clock.active {
				None => now - self.at >= SETUP,
				Some(s) => self.display(now).ms[usize::from(s - 1)] == 0,
			}
	}
	fn expire(&mut self, now: i64) -> Vec<(AccountId, i32)> {
		if let Some(s) = self.clock.active {
			self.end("timeout", Some(3 - s), true, now)
		} else {
			self.end("setup_expired", None, false, now)
		}
	}
	fn advance(&mut self, v: &HostedGameView, now: i64) -> Vec<(AccountId, i32)> {
		if !self.running() || self.seq >= v.ledger.seq {
			return vec![];
		}
		let now = now.max(self.at);
		self.seq = v.ledger.seq;
		self.clock = self.display(now);
		self.at = now;
		if v.phase == GamePhase::Cancelled {
			return self.end("cancelled", None, false, now);
		}
		if let Some(result) = &v.result {
			// A resignation while drafting must not create a rated game.
			return self.end(&result.reason, result.winner, self.clock.active.is_some(), now);
		}
		if let Some(position) = &v.game {
			if let Some(last) = self.clock.active {
				self.clock.ms[usize::from(last - 1)] += self.inc;
			}
			self.clock.active = Some(position.to_move);
		}
		vec![]
	}
}

fn error(_: impl std::fmt::Display) -> TxError {
	// A serialization failure may quote a private queue entry or pending
	// signed reveal. Do not reflect internal data to status readers.
	host_err("Ranked storage unavailable")
}
async fn read(s: &AppState) -> Result<(i64, Pool), TxError> {
	let (version, json) = s.store.ranked_read().await.map_err(error)?;
	Ok((
		version,
		if json.is_empty() {
			Pool::default()
		} else {
			serde_json::from_str(&json).map_err(error)?
		},
	))
}
async fn save(
	s: &AppState,
	version: i64,
	p: &mut Pool,
	game: Option<&str>,
	changes: &[(AccountId, i32)],
) -> Result<bool, TxError> {
	// Archive the final clock in the same transaction as both ratings. A
	// replay can outlive the queue, even if the last action was a timeout.
	let result = if let Some(id) = game.filter(|id| p.games.get(*id).is_some_and(|g| !g.running()))
	{
		let g = p.games.remove(id).ok_or(TxError::NotFound)?;
		p.retired.insert(id.to_owned(), g.at + WINDOW + 60_001);
		Some((id, serde_json::to_string(&g.clock).map_err(error)?))
	} else {
		None
	};
	let json = serde_json::to_string(p).map_err(error)?;
	s.store
		.ranked_write(
			version,
			&json,
			result.as_ref().map(|(id, score)| (*id, score.as_str())),
			changes,
		)
		.await
		.map_err(error)
}
fn busy() -> TxError {
	host_err("Ranked match update in progress. Retry shortly.")
}

pub(crate) fn reserved(stream: &str) -> bool {
	stream.starts_with("game/rank-v1-")
}

// The pool CAS reserves the next ledger sequence with the exact legal,
// authorized command. Recovery always completes that same append. Releasing a
// lease solely because its timer elapsed would let a delayed writer commit a
// move after the timeout or after a different reservation.
pub(crate) struct Command(SignedTx);
impl Command {
	pub(crate) fn into_parts(self) -> Result<(SignedTx, [u8; 32]), TxError> {
		let id = self.0.id()?;
		Ok((self.0, id))
	}
}

async fn finish(s: &AppState, id: &str, head: &HostedGameView) -> Result<(), TxError> {
	for _ in 0..16 {
		let (v, mut p) = read(s).await?;
		let Some(g) = p.games.get_mut(id) else { return Ok(()) };
		if g.seq >= head.ledger.seq {
			return Ok(());
		}
		let at = g.pending.ok_or_else(busy)?;
		if head.id != id
			|| head.ledger.seq != g.seq + 1
			|| g.command
				.as_ref()
				.is_some_and(|t| t.id_hex().ok().as_ref() != Some(&head.ledger.head))
		{
			return Err(busy());
		}
		g.pending = None;
		g.command = None;
		let changes = g.advance(head, at);
		if save(s, v, &mut p, Some(id), &changes).await? {
			return Ok(());
		}
	}
	Err(busy())
}
async fn commit(s: &AppState, id: &str, tx: SignedTx) -> Result<TxResponse, TxError> {
	let reply = Box::pin(s.games.append_ranked(Command(tx))).await?;
	finish(s, id, &reply.view).await?;
	Ok(reply)
}
async fn recover(s: &AppState, id: &str, g: &Match) -> Result<(), TxError> {
	if let Some(tx) = &g.command {
		if game_id_of(&tx.body.stream) != Some(id)
			|| tx.body.chain != s.games.chain()
			|| tx.body.seq != g.seq
		{
			return Err(busy());
		}
		match Box::pin(commit(s, id, *tx.clone())).await {
			Ok(_) => return Ok(()),
			Err(TxError::StaleSeq { .. }) => {}
			Err(e) => return Err(e),
		}
	}
	// The original worker already appended it. A second worker may have
	// settled and archived the result while this request was waiting.
	let view = s.games.view(id).await?;
	finish(s, id, &view).await
}

pub async fn submit(s: &AppState, tx: SignedTx) -> Result<TxResponse, TxError> {
	if !reserved(&tx.body.stream) {
		return Box::pin(s.games.submit(tx)).await;
	}
	let id = game_id_of(&tx.body.stream).ok_or(TxError::NotFound)?.to_owned();
	if tx.body.seq == 0
		|| matches!(tx.body.payload, TxPayload::GameCancel | TxPayload::GameJoin { .. })
	{
		return Err(TxError::Unauthorized);
	}
	let (tx, digest) = Box::pin(s.games.admit_game(tx, true)).await?;
	for _ in 0..16 {
		let (v, mut p) = read(s).await?;
		let Some(g) = p.games.get_mut(&id) else {
			return Err(if s.store.ranked_result(&id).await.map_err(error)?.is_some() {
				TxError::GameOver
			} else {
				TxError::NotFound
			});
		};
		if !g.players.contains(&tx.body.signer) {
			return Err(TxError::Unauthorized);
		}
		if let TxPayload::GameJoinOwnedV1 { owned, preview_pk, .. } = &tx.body.payload {
			if tx.body.signer != g.players[1] || *owned != g.guest || preview_pk.is_some() {
				return Err(TxError::Unauthorized);
			}
		}
		if !g.running() {
			return Err(TxError::GameOver);
		}
		let now = s.clock.now_ms();
		if let Some(at) = g.pending {
			if now - at >= LEASE {
				recover(s, &id, g).await?;
				continue;
			}
			return Err(busy());
		}
		if g.expired(now) {
			let changes = g.expire(now);
			if save(s, v, &mut p, Some(&id), &changes).await? {
				return Err(TxError::GameOver);
			}
			continue;
		}
		s.games.preflight_ranked(&tx, &digest).await?;
		g.pending = Some(now);
		g.command = Some(Box::new(tx.clone()));
		if save(s, v, &mut p, None, &[]).await? {
			return commit(s, &id, tx).await;
		}
	}
	Err(busy())
}

pub async fn status(
	State(s): State<AppState>,
	Path(id): Path<String>,
) -> Result<Json<Score>, GameApiError> {
	async fn clock(s: &AppState, id: &str) -> Result<Score, TxError> {
		for _ in 0..16 {
			let (v, mut p) = read(s).await?;
			let now = s.clock.now_ms();
			let Some(g) = p.games.get_mut(id) else {
				let json =
					s.store.ranked_result(id).await.map_err(error)?.ok_or(TxError::NotFound)?;
				return serde_json::from_str(&json).map_err(error);
			};
			if let Some(at) = g.pending {
				if now - at >= LEASE {
					recover(s, id, g).await?;
					continue;
				}
				return Ok(g.display(at));
			}
			if !g.expired(now) {
				return Ok(g.display(now));
			}
			let changes = g.expire(now);
			let score = g.clock.clone();
			if save(s, v, &mut p, Some(id), &changes).await? {
				return Ok(score);
			}
		}
		Err(busy())
	}
	clock(&s, &id).await.map(Json).map_err(tx_error)
}

pub async fn queue(
	State(s): State<AppState>,
	Json(tx): Json<SignedTx>,
) -> Result<Json<Search>, GameApiError> {
	Box::pin(pair(&s, tx)).await.map(Json).map_err(tx_error)
}
async fn rating(s: &AppState, who: &AccountId) -> Result<i32, TxError> {
	if let Some(row) = s.store.get_rating(who).await.map_err(error)? {
		return Ok(row.elo_milli);
	}
	// Registration can be interrupted between projection and rating insert.
	// Repair only an existing account, without overwriting any concurrent Elo.
	s.store.get_account(who).await.map_err(error)?.ok_or(TxError::Unauthorized)?;
	Ok(s.store
		.upsert_default_rating(who, crate::service::DEFAULT_ELO_MILLI)
		.await
		.map_err(error)?
		.elo_milli)
}

fn ticket_id(id: &str) -> Result<(bool, i64), TxError> {
	let mut parts = id.strip_prefix("rank-v1-").ok_or(TxError::Unauthorized)?.split('-');
	let blitz = match parts.next() {
		Some("2") => true,
		Some("5") => false,
		_ => return Err(TxError::Unauthorized),
	};
	let stamp = parts.next().ok_or(TxError::Unauthorized)?;
	let issued = stamp.parse::<i64>().map_err(|_| TxError::Unauthorized)?;
	let nonce = parts.next().ok_or(TxError::Unauthorized)?;
	if issued.to_string() != stamp
		|| nonce.len() != 24
		|| !nonce.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
		|| parts.next().is_some()
	{
		return Err(TxError::Unauthorized);
	}
	Ok((blitz, issued))
}

fn scoped(who: AccountId, id: &str) -> String {
	format!("{}:{id}", who.to_hex())
}

async fn pair(s: &AppState, tx: SignedTx) -> Result<Search, TxError> {
	let b = &tx.body;
	let who = b.signer;
	let id = game_id_of(&b.stream).ok_or(TxError::Unauthorized)?.to_owned();
	let (blitz, issued) = ticket_id(&id)?;
	if b.seq != 0 || b.prev != GENESIS_PREV {
		return Err(TxError::Unauthorized);
	}
	let (cancel, owned) = match &b.payload {
		TxPayload::GameCreateOwnedV1 { seat: 1, preview_pk: None, owned, .. }
			if owned.len() <= 27 =>
		{
			(false, owned.clone())
		}
		TxPayload::GameCancel => (true, vec![]),
		_ => return Err(TxError::Unauthorized),
	};
	let (tx, digest) = Box::pin(s.games.admit_game(tx, true)).await?;
	if !cancel {
		// Validate the seed commitment and whole deck before anyone can
		// encounter an unusable opponent. No stream is written here.
		GameState::apply(None, &tx, &digest)?;
	}
	let key = scoped(who, &id);
	let mut swept = false;
	for _ in 0..24 {
		let (v, mut p) = read(s).await?;
		let now = s.clock.now_ms();
		if issued > now + 60_000 || issued < now - WINDOW {
			return Err(TxError::Unauthorized);
		}
		p.retired.retain(|_, until| *until > now);
		if !swept {
			swept = true;
			if let Some((game, g)) = p
				.games
				.iter_mut()
				.find(|(_, g)| g.expired(now) || g.pending.is_some_and(|at| now - at >= LEASE))
			{
				if g.pending.is_some() {
					recover(s, game, g).await?;
				} else {
					let game = game.clone();
					let changes = g.expire(now);
					save(s, v, &mut p, Some(&game), &changes).await?;
				}
				continue;
			}
		}
		let elo = rating(s, &who).await?;
		let idle = || Search { game: None, owned: None, elo, waiting: false };
		if let Some((game, g)) =
			p.games.iter_mut().find(|(_, g)| g.running() && g.players.contains(&who))
		{
			if let Some(at) = g.pending {
				if now - at >= LEASE {
					recover(s, game, g).await?;
					continue;
				}
				if g.seq == 0 {
					return Err(busy());
				}
			}
			if g.expired(now) {
				let game = game.clone();
				let changes = g.expire(now);
				save(s, v, &mut p, Some(&game), &changes).await?;
				continue;
			}
			let guest = g.players[1] == who;
			if id != *game
				&& id != g.guest_id
				&& (cancel || p.retired.contains_key(&key) || p.retired.contains_key(&id))
			{
				return Ok(idle());
			}
			return Ok(Search {
				game: Some(game.clone()),
				owned: guest.then(|| g.guest.clone()),
				elo,
				waiting: false,
			});
		}
		if p.retired.contains_key(&id)
			|| p.retired.contains_key(&key)
			|| p.games.contains_key(&id)
			|| s.store.ranked_result(&id).await.map_err(error)?.is_some()
		{
			return Ok(idle());
		}
		// A missed heartbeat permanently closes this account's ticket. An
		// old signed request must never silently restart a cancelled search.
		let chain = s.games.chain();
		p.queue.retain(|q| {
			let keep = q.fresh(now, chain);
			if !keep {
				p.retired.insert(scoped(q.who, &q.id), now + WINDOW + 60_001);
			}
			keep
		});
		if p.retired.contains_key(&key) {
			if save(s, v, &mut p, None, &[]).await? {
				return Ok(idle());
			}
			continue;
		}
		if p.queue.iter().any(|q| q.id == id && q.who != who) {
			return Err(TxError::Unauthorized);
		}
		let old = p.queue.iter().position(|q| q.who == who);
		if old.is_some_and(|n| {
			p.queue[n].id != id || !cancel && p.queue[n].digest != hex::encode(digest)
		}) {
			return Err(TxError::AlreadySeated);
		}
		let since = old.map(|n| p.queue.remove(n).since).unwrap_or(now);
		if cancel {
			p.retired.insert(key.clone(), issued + WINDOW + 1);
			if save(s, v, &mut p, None, &[]).await? {
				return Ok(idle());
			}
			continue;
		}
		let me = Ticket {
			owned: owned.clone(),
			id: id.clone(),
			who,
			elo,
			since,
			seen: now,
			blitz,
			key: Some(tx.body.signer_vk.clone()),
			digest: hex::encode(digest),
			issued,
			chain: chain.to_owned(),
		};
		let rival = p
			.queue
			.iter()
			.enumerate()
			.filter(|(_, q)| q.compatible(&me, now))
			.min_by_key(|(_, q)| (q.elo.abs_diff(elo), q.since))
			.map(|(i, _)| i);
		if let Some(i) = rival {
			let mut q = p.queue.remove(i);
			if !q.valid(s).await? || p.games.values().any(|g| g.players.contains(&q.who)) {
				p.retired.insert(scoped(q.who, &q.id), now + WINDOW + 60_001);
				save(s, v, &mut p, None, &[]).await?;
				continue;
			}
			q.elo = rating(s, &q.who).await?;
			if !q.compatible(&me, now) {
				p.queue.push(q);
				save(s, v, &mut p, None, &[]).await?;
				continue;
			}
			if !me.valid(s).await? {
				return Err(TxError::Unauthorized);
			}
			s.games.preflight_ranked(&tx, &digest).await?;
			let at = s.clock.now_ms();
			if !q.fresh(at, chain) || !me.fresh(at, chain) {
				continue;
			}
			p.retired.insert(scoped(q.who, &q.id), at + WINDOW + 60_001);
			p.games.insert(
				id.clone(),
				Match {
					players: [who, q.who],
					guest_id: q.id,
					guest: q.owned,
					elo: [elo, q.elo],
					inc: if blitz { 1000 } else { 0 },
					seq: 0,
					at,
					pending: Some(at),
					command: Some(Box::new(tx.clone())),
					clock: Score {
						ms: [if blitz { 120_000 } else { 300_000 }; 2],
						..Score::default()
					},
				},
			);
			if !save(s, v, &mut p, None, &[]).await? {
				continue;
			}
			commit(s, &id, tx).await?;
			return Ok(Search { game: Some(id), owned: None, elo, waiting: false });
		}
		p.queue.push(me);
		if save(s, v, &mut p, None, &[]).await? {
			return Ok(Search { waiting: true, ..idle() });
		}
	}
	Err(busy())
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	#[test]
	fn widen_only_after_twenty_seconds_and_never_mix_clocks_or_accounts() {
		let make = |b, elo, blitz| Ticket {
			chain: String::new(),
			digest: String::new(),
			issued: 0,
			key: None,
			who: AccountId([b; 32]),
			elo,
			blitz,
			id: String::new(),
			since: 0,
			seen: 0,
			owned: vec![],
		};
		let a = make(1, 1_500_000, false);
		assert!(a.compatible(&make(2, 1_650_000, false), 0));
		let b = make(2, 1_650_001, false);
		assert!(!a.compatible(&b, 19_999));
		assert!(a.compatible(&b, 20_000));
		assert!(!a.compatible(&a, 50_000));
		assert!(!a.compatible(&make(2, 1_500_000, true), 50_000));
	}

	use apa_kan_account::Seed;
	use apa_kan_store::{memory::MemoryStore, FakeClock};
	use apa_kan_tx::{seed_commitment, TxSigner};
	use std::sync::Arc;
	fn state() -> (AppState, Arc<FakeClock>) {
		let clock = Arc::new(FakeClock::new(1700000000));
		let s = AppState::new(
			Arc::new(MemoryStore::default()),
			clock.clone(),
			Arc::new(crate::mailer::NoopMailer),
		);
		(s, clock)
	}
	async fn player(s: &AppState, seed: u8) -> Box<TxSigner> {
		let k = Box::new(TxSigner::from_seed(&Seed::from_bytes([seed; 32])));
		let tx = k
			.sign(
				s.games.chain(),
				&apa_kan_tx::account_stream(&k.account()),
				0,
				GENESIS_PREV,
				TxPayload::AccountRegister { label: String::new() },
			)
			.unwrap();
		s.accounts.submit(tx).await.unwrap();
		k
	}
	fn ticket(s: &AppState, k: &TxSigner, n: u32, age: i64, cancel: bool) -> SignedTx {
		let stamp = s.clock.now_ms() - age;
		let stream = format!("game/rank-v1-5-{stamp}-{n:024x}");
		k.sign(
			s.games.chain(),
			&stream,
			0,
			GENESIS_PREV,
			if cancel {
				TxPayload::GameCancel
			} else {
				TxPayload::GameCreateOwnedV1 {
					label: String::new(),
					seat: 1,
					owned: vec![],
					preview_pk: None,
					seed_commit: seed_commitment(&stream, &[5; 32]),
				}
			},
		)
		.unwrap()
	}
	#[tokio::test]
	async fn only_fresh_active_tickets_are_paired_and_cancellation_is_scoped() {
		let (s, clock) = state();
		let a = player(&s, 1).await;
		let b = player(&s, 2).await;
		let rogue = Box::new(TxSigner::from_seed(&Seed::from_bytes([3; 32])));
		s.store.upsert_default_rating(&rogue.account(), 1_500_000).await.unwrap();
		assert!(matches!(
			pair(&s, ticket(&s, &rogue, 1, 0, false)).await,
			Err(TxError::KeyNotAuthorized)
		));
		assert!(matches!(
			pair(&s, ticket(&s, &a, 1, WINDOW + 1, false)).await,
			Err(TxError::Unauthorized)
		));
		assert!(matches!(
			pair(&s, ticket(&s, &a, 1, -60_001, false)).await,
			Err(TxError::Unauthorized)
		));
		let old = ticket(&s, &a, 1, WINDOW - 1000, false);
		assert_eq!(s.games.submit(old.clone()).await.unwrap_err(), TxError::Unauthorized);
		assert!(pair(&s, old).await.unwrap().waiting);
		assert!(matches!(
			pair(&s, ticket(&s, &b, 1, WINDOW - 1000, true)).await,
			Err(TxError::Unauthorized)
		));
		// Ticket was just refreshed but the signed timestamp expired.
		clock.advance_secs(2);
		let current = ticket(&s, &b, 2, 0, false);
		assert!(pair(&s, current.clone()).await.unwrap().waiting);
		// A dead client cannot be paired and its stale offer cannot revive.
		clock.advance_secs(45);
		assert!(pair(&s, ticket(&s, &a, 3, 0, false)).await.unwrap().waiting);
		assert!(!pair(&s, current).await.unwrap().waiting);
		assert_eq!(read(&s).await.unwrap().1.queue.len(), 1);
		let id = pair(&s, ticket(&s, &b, 4, 0, false)).await.unwrap().game.unwrap();
		let clock_status = || status(State(s.clone()), Path(id.clone()));
		assert_eq!(clock_status().await.unwrap().0.ms, [300000, 300000]);
		clock.advance_secs(300);
		assert_eq!(clock_status().await.unwrap().0.outcome.as_deref(), Some("setup_expired"));
		for who in [&a, &b] {
			assert_eq!(s.store.get_rating(&who.account()).await.unwrap().unwrap().games, 0);
		}
	}

	#[tokio::test]
	async fn revoked_queued_signer_cannot_reserve_a_match() {
		let (s, _) = state();
		let a = player(&s, 1).await;
		let b = player(&s, 2).await;
		let alt = Box::new(TxSigner::for_account(&Seed::from_bytes([8; 32]), a.account()));
		assert!(pair(&s, ticket(&s, &a, 1, 0, false)).await.unwrap().waiting);
		for p in [
			TxPayload::AccountLinkKey {
				vk: alt.verifying_key().clone(),
				label: "alt".into(),
				proof: alt.link_proof(s.games.chain(), &a.account()),
			},
			TxPayload::AccountRevokeKey { vk: a.verifying_key().clone() },
		] {
			let h = s.accounts.view(&a.account()).await.unwrap().ledger;
			let tx = a.sign(&h.chain, &h.stream, h.seq, &h.head, p).unwrap();
			s.accounts.submit(tx).await.unwrap();
		}
		assert!(pair(&s, ticket(&s, &b, 2, 0, false)).await.unwrap().waiting);
		let pool = read(&s).await.unwrap().1;
		assert_eq!(pool.queue.len(), 1);
		assert_eq!(pool.queue[0].who, b.account());
		assert!(pool.games.is_empty());
	}

	#[tokio::test]
	async fn interrupted_reservations_complete_once_before_settlement() {
		let (s, clock) = state();
		let a = player(&s, 1).await;
		let b = player(&s, 2).await;
		assert!(pair(&s, ticket(&s, &b, 1, 0, false)).await.unwrap().waiting);
		let id = pair(&s, ticket(&s, &a, 2, 0, false)).await.unwrap().game.unwrap();
		for (who, payload, appended) in [
			(
				&b,
				TxPayload::GameJoinOwnedV1 {
					owned: vec![],
					label: String::new(),
					preview_pk: None,
				},
				false,
			),
			(&a, TxPayload::GameReveal { salt: hex::encode([5; 32]) }, true),
			(&b, TxPayload::GameResign, false),
		] {
			let h = s.games.view(&id).await.unwrap().ledger;
			let tx = who.sign(&h.chain, &h.stream, h.seq, &h.head, payload).unwrap();
			let (tx, digest) = s.games.admit_game(tx, true).await.unwrap();
			s.games.preflight_ranked(&tx, &digest).await.unwrap();
			let (version, mut pool) = read(&s).await.unwrap();
			let g = pool.games.get_mut(&id).unwrap();
			g.pending = Some(s.clock.now_ms());
			g.command = Some(Box::new(tx.clone()));
			assert!(save(&s, version, &mut pool, None, &[]).await.unwrap());
			if appended {
				s.games.append_ranked(Command(tx.clone())).await.unwrap();
			}
			// Drop the worker before/after append, then reconnect on a cold host.
			clock.advance_secs(4);
			s.games.clear_cache().await;
			let score = status(State(s.clone()), Path(id.clone())).await.unwrap().0;
			assert_eq!(s.games.view(&id).await.unwrap().ledger.seq, h.seq + 1);
			assert!(matches!(
				s.games.append_ranked(Command(tx)).await,
				Err(TxError::StaleSeq { .. })
			));
			if h.seq == 3 {
				assert_eq!(score.outcome.as_deref(), Some("resign"));
			}
		}
		clock.advance_secs(700);
		let score = status(State(s.clone()), Path(id)).await.unwrap().0;
		assert_eq!(score.outcome.as_deref(), Some("resign"));
		assert_eq!(score.delta, 0);
		for who in [&a, &b] {
			assert_eq!(s.store.get_rating(&who.account()).await.unwrap().unwrap().games, 0);
		}
	}
}
