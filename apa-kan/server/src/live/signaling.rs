//! Socket-local, single-use account challenges. Sessions never become bearer
//! tokens and are never inserted in the admin session store.
use std::sync::MutexGuard;
use std::time::Duration;

use apa_kan_account::{verify_auth_challenge, AccountId, AuthChallengePayload};
use apa_kan_tx::live::{ClientFrame, ServerFrame, Signal};
use apa_kan_tx::{game_stream, KeyStatus};
use apa_kan_view::GamePhase;
use tokio::sync::mpsc::Sender;
use tokio::time::Instant;

use super::Room;
use crate::session::SESSION_TTL_SECS;
use crate::AppState;

type Out = Sender<ServerFrame>;

#[derive(Default)]
pub(super) struct Pair {
	seats: [Option<Out>; 2],
	generation: Option<u64>,
}

impl Pair {
	fn owns(&self, seat: usize, out: &Out) -> bool {
		self.seats[seat].as_ref().is_some_and(|s| s.same_channel(out))
	}

	fn negotiate(&mut self) {
		let [Some(a), Some(b)] = &self.seats else { return };
		let generation = rand::random();
		self.generation = Some(generation);
		for socket in [a, b] {
			let _ = socket.try_send(ServerFrame::Paired { generation });
		}
	}

	fn leave(&mut self, seat: usize, out: &Out) {
		if self.owns(seat, out) {
			self.seats[seat] = None;
			self.generation = None;
			if let Some(other) = &self.seats[1 - seat] {
				let _ = other.try_send(ServerFrame::Unpaired);
			}
		}
	}

	fn join(&mut self, seat: usize, out: &Out) {
		if let Some(old) = self.seats[seat].replace(out.clone()) {
			let _ = old.try_send(ServerFrame::Unpaired);
		}
		self.negotiate();
	}

	fn route(&mut self, seat: usize, out: &Out, generation: u64, signal: Signal) {
		if !self.owns(seat, out) || self.generation != Some(generation) {
			return;
		}
		match signal {
			Signal::Restart => self.negotiate(),
			Signal::Close => self.leave(seat, out),
			Signal::Offer(_) if seat != 0 => {}
			Signal::Answer(_) if seat != 1 => {}
			Signal::Candidate(ref candidate) if candidate.len() > 2048 => {}
			signal => {
				if let Some(other) = &self.seats[1 - seat] {
					// Signal congestion can cost a negotiation but never a host event.
					let _ = other.try_send(ServerFrame::Signal { generation, signal });
				}
			}
		}
	}
}

struct Access {
	seat: usize,
	identity: AuthChallengePayload,
	expires: i64,
}

pub(super) struct Signaling<'a> {
	room: &'a Room,
	state: &'a AppState,
	id: &'a str,
	out: Out,
	issued: Option<AuthChallengePayload>,
	last_challenge: Option<Instant>,
	access: Option<Access>,
}

impl<'a> Signaling<'a> {
	pub(super) fn new(room: &'a Room, state: &'a AppState, id: &'a str, out: Out) -> Self {
		Self { room, state, id, out, issued: None, last_challenge: None, access: None }
	}

	fn pair(&self) -> MutexGuard<'_, Pair> {
		self.room.pair.lock().unwrap_or_else(|e| e.into_inner())
	}

	fn leave(&mut self) {
		if let Some(access) = self.access.take() {
			self.pair().leave(access.seat, &self.out);
		}
	}

	pub(super) async fn check_access(&self) -> Option<()> {
		let Some(access) = &self.access else { return Some(()) };
		if self.state.clock.now_unix() > access.expires {
			return None;
		}
		let payload = &access.identity;
		let key = self.state.games.keys.status(&payload.account_id, &payload.vk).await.ok()?;
		match key {
			KeyStatus::Active => Some(()),
			KeyStatus::UnknownAccount
				if AccountId::from_genesis_vk(&payload.vk) == payload.account_id =>
			{
				Some(())
			}
			_ => None,
		}
	}

	pub(super) async fn can_deliver(&self, frame: &ServerFrame) -> Option<bool> {
		match frame {
			ServerFrame::Signal { generation, .. } | ServerFrame::Paired { generation } => {
				self.check_access().await?;
				let pair = self.pair();
				Some(
					pair.generation == Some(*generation)
						&& self.access.as_ref().is_some_and(|a| pair.owns(a.seat, &self.out)),
				)
			}
			_ => Some(true),
		}
	}

	pub(super) async fn receive(&mut self, frame: ClientFrame) -> Option<()> {
		let now = self.state.clock.now_unix();
		match frame {
			ClientFrame::Direct { account, vk } => {
				if self.last_challenge.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
					return None;
				}
				self.last_challenge = Some(Instant::now());
				self.leave();
				let challenge_id = format!(
					"live/{}/{}/{}",
					self.state.games.chain(),
					game_stream(self.id),
					hex::encode(rand::random::<[u8; 16]>())
				);
				let payload =
					AuthChallengePayload::new(account, vk, challenge_id, rand::random(), now);
				self.out.try_send(ServerFrame::Challenge(payload.clone())).ok()?;
				self.issued = Some(payload);
			}
			ClientFrame::Authenticate(response) => {
				let issued = self.issued.take()?;
				let identity = tokio::task::spawn_blocking(move || {
					verify_auth_challenge(&issued, &response, now).map(|()| issued)
				})
				.await
				.ok()?
				.ok()?;
				let view = self.state.games.view(self.id).await.ok()?;
				if !matches!(
					view.phase,
					GamePhase::Playing | GamePhase::Revealing | GamePhase::Drafting
				) || !view
					.seats
					.iter()
					.all(|s| s.as_ref().is_some_and(|c| c.preview_pk.is_some()))
				{
					self.out.try_send(ServerFrame::Unpaired).ok()?;
					return Some(());
				}
				let seat = usize::from(view.seat_of_account(&identity.account_id.to_hex())? - 1);
				self.access = Some(Access { seat, identity, expires: now + SESSION_TTL_SECS });
				self.check_access().await?;
				self.pair().join(seat, &self.out);
			}
			ClientFrame::Signal { generation, signal } => {
				self.check_access().await?;
				if let Some(access) = &self.access {
					self.pair().route(access.seat, &self.out, generation, signal);
				}
			}
			_ => return None,
		}
		Some(())
	}
}

impl Drop for Signaling<'_> {
	fn drop(&mut self) {
		self.leave();
	}
}
