//! Signed tickets are precommitted owned-deck game offers. The second
//! arrival creates the game. Both seats remain bound to the reservation.
//! Only ranked streams pass through this admission gate. The signed game
//! record stays replayable without consulting wall time or changing v4.
use crate::{
	api::{tx_error, GameApiError},
	streams::host_err,
	AppState,
};
use apa_kan_account::AccountId;
use apa_kan_tx::{admit, game_id_of, SignedTx, TxError, TxPayload, TxResponse, GENESIS_PREV};
use apa_kan_view::{GamePhase, HostedGameView, OwnedSlot};
use axum::{
	extract::{Path, State},
	Json,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HEARTBEAT: i64 = 45_000;
const SETUP: i64 = 300_000;
const LEASE: i64 = 30_000;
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
	owned: Vec<OwnedSlot>,
	id: String,
	who: AccountId,
	elo: i32,
	since: i64,
	seen: i64,
	blitz: bool,
}
impl Ticket {
	fn compatible(&self, other: &Self, now: i64) -> bool {
		let steps = (now - self.since.min(other.since)).max(0) / 20_000;
		self.who != other.who
			&& self.blitz == other.blitz
			&& i64::from(self.elo.abs_diff(other.elo)) <= 150_000 + steps * 100_000
	}
}
#[derive(Serialize, Deserialize)]
struct Match {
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
		if self.seq >= v.ledger.seq {
			return vec![];
		}
		self.seq = v.ledger.seq;
		self.clock = self.display(now);
		self.at = now;
		if let Some(result) = &v.result {
			return self.end(&result.reason, result.winner, true, now);
		}
		if v.phase == GamePhase::Cancelled {
			return self.end("cancelled", None, false, now);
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

fn error(e: impl std::fmt::Display) -> TxError {
	host_err(e.to_string())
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

// A durable lease closes the gap between the ledger CAS and the ratings CAS.
// On interruption, recover the committed head before releasing the lease.
async fn finish(s: &AppState, id: &str, at: i64) -> Result<(), TxError> {
	let head = match s.games.view(id).await {
		Ok(v) => Some(v),
		Err(TxError::NotFound) => None,
		Err(e) => return Err(e),
	};
	for _ in 0..16 {
		let (v, mut p) = read(s).await?;
		let g = p.games.get_mut(id).ok_or(TxError::NotFound)?;
		if g.pending != Some(at) {
			return Ok(());
		}
		g.pending = None;
		let changes = if let Some(view) = &head {
			g.advance(view, at)
		} else {
			g.end("cancelled", None, false, at)
		};
		if save(s, v, &mut p, Some(id), &changes).await? {
			return Ok(());
		}
	}
	Err(busy())
}
async fn commit(s: &AppState, id: &str, tx: SignedTx, at: i64) -> Result<TxResponse, TxError> {
	let result = Box::pin(s.games.submit(tx)).await;
	finish(s, id, at).await?;
	result
}

pub async fn submit(s: &AppState, tx: SignedTx) -> Result<TxResponse, TxError> {
	let id = game_id_of(&tx.body.stream).ok_or(TxError::NotFound)?.to_owned();
	if !id.starts_with("rank-v1-") {
		return Box::pin(s.games.submit(tx)).await;
	}
	if tx.body.seq == 0 {
		return Err(TxError::Unauthorized);
	}
	for _ in 0..16 {
		let (v, mut p) = read(s).await?;
		let now = s.clock.now_ms();
		let Some(g) = p.games.get_mut(&id) else {
			return Err(if s.store.ranked_result(&id).await.map_err(error)?.is_some() {
				TxError::GameOver
			} else {
				TxError::NotFound
			});
		};
		if let TxPayload::GameJoinOwnedV1 { owned, .. } = &tx.body.payload {
			if tx.body.signer != g.players[1] || *owned != g.guest {
				return Err(TxError::Unauthorized);
			}
		}
		if !g.players.contains(&tx.body.signer) {
			return Err(TxError::Unauthorized);
		}
		if !g.running() {
			return Err(TxError::GameOver);
		}
		if let Some(at) = g.pending {
			if now - at >= LEASE {
				finish(s, &id, at).await?;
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
		g.pending = Some(now);
		if save(s, v, &mut p, None, &[]).await? {
			return commit(s, &id, tx, now).await;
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
					finish(s, id, at).await?;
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
async fn pair(s: &AppState, tx: SignedTx) -> Result<Search, TxError> {
	let b = &tx.body;
	let who = b.signer;
	let id = game_id_of(&b.stream).ok_or(TxError::Unauthorized)?.to_owned();
	let mut parts = id.strip_prefix("rank-v1-").ok_or(TxError::Unauthorized)?.split('-');
	let blitz = match parts.next() {
		Some("2") => true,
		Some("5") => false,
		_ => return Err(TxError::Unauthorized),
	};
	let issued = parts.next().and_then(|x| x.parse::<i64>().ok()).ok_or(TxError::Unauthorized)?;
	if parts.next().is_none_or(|n| n.len() != 24)
		|| parts.next().is_some()
		|| b.seq != 0
		|| b.prev != GENESIS_PREV
	{
		return Err(TxError::Unauthorized);
	}
	let cancel = match &b.payload {
		TxPayload::GameCreateOwnedV1 { seat: 1, preview_pk: None, .. } => false,
		TxPayload::GameCancel => true,
		_ => return Err(TxError::Unauthorized),
	};
	let owned = match &b.payload {
		TxPayload::GameCreateOwnedV1 { owned, .. } if owned.len() <= 27 => owned.clone(),
		TxPayload::GameCancel => vec![],
		_ => return Err(TxError::Unauthorized),
	};
	let key = s.games.keys.status(&who, &b.signer_vk).await.map_err(error)?;
	let chain = s.games.chain().to_owned();
	let tx = tokio::task::spawn_blocking(move || admit(&tx, &chain, key).map(|_| tx))
		.await
		.map_err(error)??;
	s.games.verify_owned(&tx, key).await?;
	let mut swept = false;
	for _ in 0..24 {
		let (v, mut p) = read(s).await?;
		let now = s.clock.now_ms();
		if issued > now + 60_000 || issued < now - WINDOW {
			return Err(TxError::Unauthorized);
		}
		p.retired.retain(|_, until| *until > now);
		// Reap at most one abandoned game per request, including games
		// where neither participant ever comes back. Keep pairing bounded.
		if !swept {
			swept = true;
			if let Some((game, g)) = p
				.games
				.iter_mut()
				.find(|(_, g)| g.expired(now) || g.pending.is_some_and(|at| now - at >= LEASE))
			{
				if let Some(at) = g.pending {
					finish(s, game, at).await?;
				} else {
					let game = game.clone();
					let changes = g.expire(now);
					save(s, v, &mut p, Some(&game), &changes).await?;
				}
				continue;
			}
		}

		let elo = s
			.store
			.get_rating(&who)
			.await
			.map_err(error)?
			.ok_or(TxError::Unauthorized)?
			.elo_milli;
		if let Some((game, g)) =
			p.games.iter_mut().find(|(_, g)| g.running() && g.players.contains(&who))
		{
			if let Some(at) = g.pending {
				if now - at >= LEASE {
					finish(s, game, at).await?;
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
			return Ok(Search { game: Some(game.clone()), elo, waiting: false });
		}
		if p.retired.contains_key(&id) || p.games.contains_key(&id) {
			return Ok(Search { game: None, elo, waiting: false });
		}
		p.queue.retain(|q| now - q.seen < HEARTBEAT);
		let old = p.queue.iter().position(|q| q.who == who);
		if old.is_some_and(|n| p.queue[n].id != id) {
			return Err(TxError::AlreadySeated);
		}
		let since = old.map(|n| p.queue.remove(n).since).unwrap_or(now);
		if cancel {
			p.retired.insert(id.clone(), issued + WINDOW + 1);
			if save(s, v, &mut p, None, &[]).await? {
				return Ok(Search { game: None, elo, waiting: false });
			}
			continue;
		}
		let me = Ticket { owned: owned.clone(), id: id.clone(), who, elo, since, seen: now, blitz };
		let rival = p
			.queue
			.iter()
			.enumerate()
			.filter(|(_, q)| q.compatible(&me, now))
			.min_by_key(|(_, q)| (q.elo.abs_diff(elo), q.since))
			.map(|(i, _)| i);
		if let Some(i) = rival {
			let q = p.queue.remove(i);
			p.retired.insert(q.id, now + WINDOW + 60_001);
			p.games.insert(
				id.clone(),
				Match {
					players: [who, q.who],
					guest: q.owned,
					elo: [elo, q.elo],
					inc: if blitz { 1000 } else { 0 },
					seq: 0,
					at: now,
					pending: Some(now),
					clock: Score {
						ms: [if blitz { 120_000 } else { 300_000 }; 2],
						..Score::default()
					},
				},
			);
			if !save(s, v, &mut p, None, &[]).await? {
				continue;
			}
			commit(s, &id, tx, now).await?;
			return Ok(Search { game: Some(id), elo, waiting: false });
		}
		p.queue.push(me);
		if save(s, v, &mut p, None, &[]).await? {
			return Ok(Search { game: None, elo, waiting: true });
		}
	}
	Err(busy())
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn widen_only_after_twenty_seconds_and_never_mix_clocks_or_accounts() {
		let make = |b, elo, blitz| Ticket {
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
}
