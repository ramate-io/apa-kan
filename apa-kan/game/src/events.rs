//! Match notices for the space below the turn heading. Keep scoring,
//! error wording and the permanent end result independent of the renderer.

use crate::game::{Action, ActionOutcome, EndReason, Game, GameStatus, Player};

/// What a notice is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
	/// An event by this player.
	Player(Player),
	/// A mistake or a loss the player should notice.
	Warn,
	/// Game over, with a winner.
	Win(Player),
	/// Game over, no winner.
	Draw,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
	pub title: String,
	pub subtitle: Option<String>,
	pub tone: Tone,
}

impl Notice {
	pub fn new(title: impl Into<String>, tone: Tone) -> Self {
		Self { title: title.into(), subtitle: None, tone }
	}

	pub fn with_sub(mut self, subtitle: impl Into<String>) -> Self {
		self.subtitle = Some(subtitle.into());
		self
	}
}

pub fn for_outcome(outcome: &ActionOutcome, game: &Game) -> Vec<Notice> {
	let mover = outcome.player;
	let p = mover.label();
	let mut out = Vec::new();
	let theirs = outcome.removals.iter().filter(|r| r.tile.owner != mover).count();
	let own = outcome.removals.iter().filter(|r| r.tile.owner == mover).count();

	match outcome.action {
		Action::Claim { .. } => {
			out.push(Notice::new(format!("Claim by {p}!"), Tone::Player(mover)));
		}
		Action::Recover => {
			out.push(Notice::new(format!("{p} recovers a tile"), Tone::Player(mover)));
		}
		Action::Pass => {
			out.push(Notice::new(format!("{p} passes"), Tone::Player(mover)));
		}
		Action::Convert { .. } => {
			out.push(Notice::new(format!("Flip by {p}!"), Tone::Player(mover)));
		}
		Action::Swap { .. } if theirs == 0 && own == 0 => {
			out.push(Notice::new(format!("Swap by {p}"), Tone::Player(mover)));
		}
		_ => {}
	}
	if theirs > 0 && !matches!(outcome.action, Action::Claim { .. }) {
		let title = match theirs {
			1 => format!("Capture by {p}!"),
			2 => format!("Double capture by {p}!"),
			3 => format!("Triple capture by {p}!"),
			n => format!("{n} captures by {p}!"),
		};
		out.push(Notice::new(title, Tone::Player(mover)));
	}
	if own > 0 && !matches!(outcome.action, Action::Claim { .. }) {
		let title =
			if own == 1 { "Own tile lost!".to_string() } else { "Own tiles lost!".to_string() };
		let sub = if own == 1 {
			format!("{p} took out its own tile")
		} else {
			format!("{p} lost {own} of its own tiles")
		};
		out.push(Notice::new(title, Tone::Warn).with_sub(sub));
	}
	if let Some(hold) = game.pattern_hold().filter(|_| !game.status().is_over()) {
		out.push(
			Notice::new(format!("Hold by {p}"), Tone::Player(mover))
				.with_sub(hold.masks.iter().map(|m| m.family.id()).collect::<Vec<_>>().join(", ")),
		);
	}
	if let Some(end) = end_notice(game) {
		out.push(end);
	}
	out
}

/// The game-over notice, when the position is final.
pub fn end_notice(game: &Game) -> Option<Notice> {
	match game.status() {
		GameStatus::InProgress => None,
		GameStatus::Won { winner, reason } => {
			let loser = winner.other().label();
			let sub = match reason {
				EndReason::PatternHold => "Held a formation through the reply".into(),
				EndReason::LockedOut => format!("{loser} had no legal move"),
				EndReason::Elimination => format!("{loser} has no tiles left"),
				EndReason::Flag => format!("{loser} ran out of time"),
				EndReason::Control | EndReason::CenterHold | EndReason::PetalMajority => {
					"Took control of the board".to_string()
				}
				_ => "Game over".to_string(),
			};
			Some(Notice::new(format!("{} wins!", winner.label()), Tone::Win(winner)).with_sub(sub))
		}
		GameStatus::Draw { reason } => {
			let sub = match reason {
				EndReason::TurnLimit => "Turn limit reached",
				EndReason::Repetition => "Position repeated",
				EndReason::DoublePass => "Both players passed",
				EndReason::FlagDraw => "Out of time, neither side can win",
				_ => "No winner",
			};
			Some(Notice::new("Draw!", Tone::Draw).with_sub(sub))
		}
	}
}

/// Player-facing wording for an engine error. Never mentions CLI flags.
pub fn friendly_error(err: &str) -> String {
	let e = err.to_ascii_lowercase();
	let known: &[(&str, &str)] = &[
		("add would only lose", "That tile would be captured on arrival"),
		("move needs", "Not enough matching neighbors to move there"),
		("too recently", "That tile can't go back there yet"),
		("straight back", "That tile can't go straight back"),
		("two consecutive turns", "Use a different tile this turn"),
		("no capture budget", "No spawn tokens left"),
		("team's spawn zone", "ADD on your own spawn zone"),
		("only legal on spawn nodes", "ADD on a spawn node"),
		("destination is occupied", "That spot is taken"),
		("not your tile", "That's not your tile"),
		("game is over", "The game is over"),
		("only claim an overwhelmed", "Nothing to claim there"),
		("illegal move destination", "Can't move there"),
		("illegal swap partner", "Can't swap with that tile"),
		("may initiate a swap", "Only single-ring tiles can swap"),
		("forced", "The opening placements are forced"),
		("pass is only legal", "You can't pass while you have a move"),
		("bench index", "Pick a tile from your deck"),
	];
	for (needle, text) in known {
		if e.contains(needle) {
			return (*text).to_string();
		}
	}
	sanitize(err)
}

/// Drop CLI-flag fragments such as ` (--no-suicide-add)` and capitalize.
fn sanitize(err: &str) -> String {
	let mut s = String::with_capacity(err.len());
	let mut depth = 0usize;
	let mut chunk = String::new();
	for c in err.chars() {
		match c {
			'(' => {
				depth += 1;
				chunk.clear();
				chunk.push(c);
			}
			')' if depth > 0 => {
				depth -= 1;
				chunk.push(c);
				if depth == 0 {
					if !chunk.contains("--") {
						s.push_str(&chunk);
					}
					chunk.clear();
				}
			}
			_ if depth > 0 => chunk.push(c),
			_ => s.push(c),
		}
	}
	let cleaned: Vec<&str> = s.split_whitespace().filter(|w| !w.starts_with("--")).collect();
	let mut out = cleaned.join(" ");
	let mut cs = out.chars();
	if let Some(first) = cs.next() {
		out = first.to_uppercase().collect::<String>() + cs.as_str();
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn suicide_add_has_friendly_text_without_flags() {
		let t = friendly_error("ADD would only lose the added tile (--no-suicide-add)");
		assert_eq!(t, "That tile would be captured on arrival");
	}

	#[test]
	fn every_known_error_is_flag_free() {
		for e in [
			"MOVE needs 1 + matched neighbors >= ring count (--move-support)",
			"that tile left this node too recently (--no-return-turns)",
			"recover needs --graveyard on or --mark-capture-routing",
			"something unexpected (--weird-flag) happened",
		] {
			let t = friendly_error(e);
			assert!(!t.contains("--"), "{t}");
			assert!(!t.contains('('), "{t}");
		}
		assert_eq!(
			friendly_error("something unexpected (--weird-flag) happened"),
			"Something unexpected happened"
		);
	}

	fn synthetic(
		game: &mut Game,
		mover: Player,
		action: Action,
		owners: &[Player],
	) -> ActionOutcome {
		use crate::game::{CaptureDest, EmblemTrigger, Removal, TileColor};
		let removals = owners
			.iter()
			.enumerate()
			.map(|(i, o)| Removal {
				node: i as u8,
				tile: game.alloc_tile(*o, TileColor::Green, 2, 1),
				matches: 0,
				mismatches: 2,
				dest: CaptureDest::Discard,
				bead_contrib: false,
				bead_needed: false,
				spawn_two_ring_single_bead: false,
			})
			.collect();
		ActionOutcome {
			action,
			player: mover,
			removals,
			draws: 0,
			log_line: String::new(),
			emblem: EmblemTrigger::default(),
			flips: Vec::new(),
		}
	}

	fn titles(v: &[Notice]) -> Vec<&str> {
		v.iter().map(|t| t.title.as_str()).collect()
	}

	#[test]
	fn captures_and_own_losses_get_short_player_phrases() {
		use crate::game::RuleSet;
		let mut game = Game::empty(RuleSet::pattern_maker(
			apa_kan_core::PatternBook::Classic,
			crate::game::CaptureRule::Additive,
		));
		let add = Action::Add { bench_index: 0, node: 0 };
		let o = synthetic(&mut game, Player::One, add, &[Player::Two]);
		let t = for_outcome(&o, &game);
		assert_eq!(titles(&t), ["Capture by P1!"]);
		assert_eq!(t[0].tone, Tone::Player(Player::One));

		let o = synthetic(&mut game, Player::Two, add, &[Player::One, Player::One]);
		assert_eq!(titles(&for_outcome(&o, &game)), ["Double capture by P2!"]);

		let o = synthetic(&mut game, Player::One, add, &[Player::One]);
		let t = for_outcome(&o, &game);
		assert_eq!(titles(&t), ["Own tile lost!"]);
		assert_eq!(t[0].tone, Tone::Warn);

		let o = synthetic(&mut game, Player::One, add, &[Player::Two, Player::One]);
		assert_eq!(titles(&for_outcome(&o, &game)), ["Capture by P1!", "Own tile lost!"]);

		let quiet = synthetic(&mut game, Player::One, add, &[]);
		assert!(for_outcome(&quiet, &game).is_empty(), "plain ADDs stay quiet");
		let rec = synthetic(&mut game, Player::Two, Action::Recover, &[]);
		assert_eq!(titles(&for_outcome(&rec, &game)), ["P2 recovers a tile"]);
		let claim = synthetic(&mut game, Player::Two, Action::Claim { node: 0 }, &[Player::One]);
		assert_eq!(titles(&for_outcome(&claim, &game)), ["Claim by P2!"]);
	}

	#[test]
	fn every_notice_text_is_hud_safe_ascii() {
		use crate::game::RuleSet;
		let mut game = Game::empty(RuleSet::pattern_maker(
			apa_kan_core::PatternBook::Classic,
			crate::game::CaptureRule::Additive,
		));
		let add = Action::Add { bench_index: 0, node: 0 };
		let o = synthetic(&mut game, Player::One, add, &[Player::Two, Player::One, Player::Two]);
		for t in for_outcome(&o, &game) {
			assert!(crate::visual::is_hud_safe(&t.title), "{}", t.title);
			assert!(t.subtitle.as_deref().is_none_or(crate::visual::is_hud_safe));
		}
	}

	#[test]
	fn status_line_is_mode_and_scores() {
		use crate::game::RuleSet;
		let game = Game::empty(RuleSet::pattern_maker(
			apa_kan_core::PatternBook::Classic,
			crate::game::CaptureRule::Additive,
		));
		let st = crate::visual::status_line(&game);
		assert_eq!(st.mode, "Pattern Maker");
		assert_eq!(st.scores, ["0".to_string(), "0".to_string()]);
		assert_eq!(st.active, Some(Player::One));
		let ctl = crate::visual::status_line(&Game::empty(RuleSet::default()));
		assert_eq!(ctl.mode, "Control");
		assert_eq!(
			crate::visual::game_mode_name(&RuleSet::pattern_maker(
				apa_kan_core::PatternBook::Classic,
				crate::game::CaptureRule::Additive
			)),
			"Pattern Maker"
		);
		assert_eq!(crate::visual::game_mode_name(&RuleSet::default()), "Control");
	}
}
