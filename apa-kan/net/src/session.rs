//! Session state is single threaded. Pass monotonically increasing milliseconds
//! to expire before processing each batch of callbacks. Only trusted host events
//! may enter commit or snapshot. Only decrypted opponent moves may enter preview.

use apa_kan_core::{ActionOutcome, Game};
use apa_kan_tx::{
	game_stream, live::CommittedTx, preview::Preview, GameState, PreparedTx, TxPayload, TxSigner,
	TX_DOMAIN,
};
use apa_kan_view::{
	player_of, ActionWire, GamePhase, GameResultView, GameView, HostedGameView, Seat,
};

/// A presentation instruction, consumed once. Only changed views can have results.
/// A promotion changes the confirmed view without replacing the displayed position.
#[derive(Default, PartialEq, Eq)]
pub struct Change {
	pub changed: bool,
	pub present: bool,
	pub corrected: bool,
	/// Recheck the current account before passing this to Session::play.
	pub reply: Option<ActionWire>,
}

struct Tentative {
	game: Game,
	outcome: ActionOutcome,
	id: String,
	incoming: bool,
	expires: u64,
	reply: Option<ActionWire>,
}

/// One game, one local identity. Dropping this value discards any private reply.
///
/// ```
/// use apa_kan_net::Session;
/// # use apa_kan_tx::live::CommittedTx;
/// # use apa_kan_view::HostedGameView;
/// # fn advance(view: HostedGameView, event: CommittedTx) -> Result<(), String> {
/// let mut session = Session::new(view.id.clone(), String::new()); // spectator
/// session.snapshot(&view)?;
/// let change = session.commit(&event)?;
/// if change.present {
///     let position_to_render = session.game();
/// }
/// # Ok(())
/// # }
/// ```
pub struct Session {
	id: String,
	account: String,
	view: Option<HostedGameView>,
	confirmed: Option<Game>,
	generation: Option<u64>,
	tentative: Option<Tentative>,
	conflicts: u8,
	pub(crate) selection: Option<crate::bench::Selection>,
}

impl Session {
	pub fn new(id: String, account: String) -> Self {
		Self {
			id,
			account,
			view: None,
			confirmed: None,
			generation: None,
			tentative: None,
			conflicts: 0,
			selection: None,
		}
	}

	pub fn view(&self) -> Option<&HostedGameView> {
		self.view.as_ref()
	}

	/// For display and interaction only. Read results from view().
	pub fn game(&self) -> Option<&Game> {
		self.tentative.as_ref().map(|t| &t.game).or(self.confirmed.as_ref())
	}

	pub fn seat(&self) -> Option<Seat> {
		self.view()?.seat_of_account(&self.account)
	}

	/// Reversible animation data for this position. A matching commit never
	/// issues it again.
	pub fn provisional(&self) -> Option<&ActionOutcome> {
		self.tentative.as_ref().map(|t| &t.outcome)
	}

	pub fn incoming(&self) -> bool {
		self.tentative.as_ref().is_some_and(|t| t.incoming)
	}

	pub fn pending(&self) -> bool {
		self.tentative.as_ref().is_some_and(|t| !t.incoming)
	}

	pub fn queued(&self) -> Option<ActionWire> {
		self.tentative.as_ref()?.reply
	}

	pub fn cancel_reply(&mut self) {
		if let Some(t) = &mut self.tentative {
			t.reply = None;
		}
	}

	pub fn queue(&mut self, action: ActionWire) -> Result<(), String> {
		let seat = self.seat();
		let t = self.tentative.as_mut().filter(|t| t.incoming).ok_or("No provisional move")?;
		if seat != Some(apa_kan_view::seat_of(t.game.current_player()))
			|| !t.game.legal_actions().contains(&action.into())
		{
			return Err("Illegal reply".into());
		}
		t.reply = Some(action);
		Ok(())
	}

	/// Immediately drop the provisional position and all private input.
	pub fn interrupt(&mut self) -> Change {
		let lost = self.tentative.take().is_some();
		Change { present: lost, corrected: lost, ..Change::default() }
	}

	pub fn expire(&mut self, now_ms: u64) -> Change {
		if self.tentative.as_ref().is_some_and(|t| now_ms >= t.expires) {
			return self.interrupt();
		}
		Change::default()
	}

	pub fn set_generation(&mut self, generation: Option<u64>) -> Change {
		let replace = generation != self.generation && self.incoming();
		self.generation = generation;
		if replace {
			self.interrupt()
		} else {
			Change::default()
		}
	}

	fn candidate(
		&self,
		action: ActionWire,
		incoming: bool,
	) -> Result<(Game, ActionOutcome), String> {
		let v = self.view().ok_or("Loading game")?;
		let g = v.game.as_ref().ok_or("No game")?;
		let seat = self.seat().ok_or("Spectating")?;
		if v.phase != GamePhase::Playing
			|| (seat == g.to_move) == incoming
			|| !g.legal.contains(&action)
		{
			return Err("Illegal move".into());
		}
		let mut game = self.confirmed.clone().ok_or("No position")?;
		let outcome = game.apply(action.into())?;
		Ok((game, outcome))
	}

	pub fn play(
		&mut self,
		signer: &TxSigner,
		action: ActionWire,
		now_ms: u64,
	) -> Result<PreparedTx, String> {
		if self.tentative.is_some() || self.account != signer.account().to_hex() {
			return Err("Pending move or changed identity".into());
		}
		let (game, outcome) = self.candidate(action, false)?;
		let h = &self.view().ok_or("Loading game")?.ledger;
		let tx = signer
			.prepare(&h.chain, &h.stream, h.seq, &h.head, TxPayload::GameMove { action })
			.map_err(|e| e.to_string())?;
		self.tentative = Some(Tentative {
			game,
			outcome,
			id: hex::encode(tx.id()),
			incoming: false,
			expires: now_ms.saturating_add(15_000),
			reply: None,
		});
		Ok(tx)
	}

	/// The caller has authenticated the packet with the opposite seat's key
	/// for this game's create/join transcript. Returns whether to replace the board.
	pub fn preview(&mut self, p: &Preview, now_ms: u64) -> bool {
		let Some(view) = self.view() else { return false };
		if self.conflicts >= 2
			|| self.generation != Some(p.generation)
			|| p.seq != view.ledger.seq
			|| hex::encode(p.prev) != view.ledger.head
		{
			return false;
		}
		let Ok((game, outcome)) = self.candidate(p.action, true) else { return false };
		if let Some(t) = &self.tentative {
			if t.incoming && (t.outcome.action != p.action.into() || t.id != hex::encode(p.id)) {
				self.conflicts += 1;
				return self.interrupt().present;
			}
			return false;
		}
		self.tentative = Some(Tentative {
			game,
			outcome,
			id: hex::encode(p.id),
			incoming: true,
			expires: now_ms.saturating_add(3_000),
			reply: None,
		});
		true
	}

	/// Ordered delta from an authenticated host. The host has already performed
	/// key admission and signature verification. Check the canonical body ID and
	/// link before advancing. On error interrupt and request recovery from view().
	pub fn commit(&mut self, e: &CommittedTx) -> Result<Change, String> {
		let b = &e.tx.body;
		if b.domain != TX_DOMAIN || b.stream != game_stream(&self.id) || b.seq != e.seq {
			return Err("Wrong stream or sequence".into());
		}
		if let Some(v) = self.view() {
			let h = &v.ledger;
			if b.chain != h.chain || (e.seq.checked_add(1) == Some(h.seq) && e.hash != h.head) {
				return Err("Conflicting ledger".into());
			}
			if e.seq < h.seq {
				return Ok(Change::default());
			}
			if e.seq != h.seq || b.prev != h.head {
				return Err("Missing ledger entries".into());
			}
		}
		let id = e.tx.id().map_err(|e| e.to_string())?;
		if e.hash != hex::encode(id) {
			return Err("Invalid transaction ID".into());
		}
		let next = match self.view() {
			Some(v) => GameState::apply_after_view(v, self.confirmed.as_ref(), &e.tx, &id),
			None => GameState::apply_committed(None, &e.tx, &id).map(|(s, _)| s),
		}
		.map_err(|e| e.to_string())?;
		Ok(self.advance(next.view(), next.game))
	}

	/// Bootstrap or recover from a host view, including one attached to a POST.
	/// When a record already exists only apply its suffix.
	pub fn snapshot(&mut self, v: &HostedGameView) -> Result<Change, String> {
		let h = &v.ledger;
		v.rule_set()?;
		if v.phase == GamePhase::Drafting || v.game.is_some() {
			let expected = apa_kan_tx::starter_seeds(v.v, &v.seats)?;
			if v.game.as_ref().is_some_and(|g| g.record.setup.starter_seeds != expected) {
				return Err("Starter decks do not match the seated accounts".into());
			}
		}
		if v.id != self.id
			|| h.stream != game_stream(&self.id)
			|| h.seq == 0
			|| hex::decode(&h.head).map_or(true, |id| id.len() != 32)
		{
			return Err("Invalid game identity".into());
		}
		if let Some(old) = self.view() {
			if old.v != v.v || old.ledger.chain != h.chain || (old.ledger.seq == h.seq && old != v)
			{
				return Err("Conflicting snapshot".into());
			}
			if old.ledger.seq >= h.seq {
				return Ok(Change::default());
			}
			if old.seed_commit != v.seed_commit
				|| old.seats.iter().zip(&v.seats).enumerate().any(|(i, (before, after))| {
					before.is_some() && (before != after || old.owned[i] != v.owned[i])
				}) || matches!(old.phase, GamePhase::Finished | GamePhase::Cancelled)
			{
				return Err("Changed game identity".into());
			}
		}
		let game = if let Some(new) = &v.game {
			if new.id != self.id
				|| new.record.id != self.id
				|| new.seq != new.record.seq()
				|| !matches!(v.phase, GamePhase::Playing | GamePhase::Finished)
			{
				return Err("Invalid record".into());
			}
			let game = if let Some(old) = self.view().and_then(|v| v.game.as_ref()) {
				let n = old.record.actions.len();
				let mut prefix = new.record.clone();
				prefix.actions.truncate(n);
				if prefix != old.record {
					return Err("Changed deal, rules or history".into());
				}
				let mut g = self.confirmed.clone().ok_or("Missing confirmed position")?;
				for a in &new.record.actions[n..] {
					g.apply((*a).into())?;
				}
				g
			} else {
				new.replay()?
			};
			let resigned = v
				.result
				.as_ref()
				.filter(|result| result.reason == "resign")
				.and_then(|result| result.loser)
				.and_then(player_of);
			let result = GameResultView::from_position(&game, resigned);
			if (v.phase == GamePhase::Finished) != result.is_some()
				|| v.result != result
				|| *new != GameView::hosted(&new.record, &game, &v.seats, resigned)
			{
				return Err("Snapshot differs from replay".into());
			}
			Some(game)
		} else if self.confirmed.is_some()
			|| v.phase == GamePhase::Playing
			|| (v.phase == GamePhase::Finished
				&& !(v.draft.is_some() && v.result.as_ref().is_some_and(|r| r.reason == "resign")))
		{
			return Err("Missing position".into());
		} else {
			None
		};
		Ok(self.advance(v.clone(), game))
	}

	fn advance(&mut self, next: HostedGameView, position: Option<Game>) -> Change {
		let old_seq = self.view().and_then(|v| v.game.as_ref()).map(|g| g.seq);
		let new_seq = next.game.as_ref().map(|g| g.seq);
		let mut change =
			Change { changed: true, present: old_seq != new_seq, ..Default::default() };
		if let Some(t) = self.tentative.take() {
			let matched = Some(next.ledger.seq)
				== self.view().and_then(|v| v.ledger.seq.checked_add(1))
				&& next.ledger.head == t.id
				&& new_seq == old_seq.and_then(|n| n.checked_add(1))
				&& next.game.as_ref().and_then(|g| g.record.actions.last())
					== Some(&t.outcome.action.into());
			change.present = !matched;
			change.corrected = !matched;
			if !matched && t.incoming {
				self.conflicts += 1;
			}
			if matched && next.phase == GamePhase::Playing {
				change.reply = t.reply.filter(|a| {
					next.game.as_ref().is_some_and(|g| {
						Some(g.to_move) == next.seat_of_account(&self.account)
							&& g.legal.contains(a)
					})
				});
			}
		}
		self.confirmed = position;
		self.view = Some(next);
		self.reconcile_bench();
		change
	}
}
