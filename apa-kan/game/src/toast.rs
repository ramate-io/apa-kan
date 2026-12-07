//! Player-facing pop-up toasts ("Capture by P1!") and friendly error text.
//!
//! Pure data and timing only, no Bevy: the desktop UI turns every applied
//! [`ActionOutcome`] (and every rejected action) into short [`ToastSpec`]s
//! and animates them. Raw log lines stay in the JSONL game log; nothing
//! here changes rules or bot behavior.

use crate::game::{Action, ActionOutcome, EndReason, Game, GameStatus, Player};

/// Seconds a toast takes to pop in.
pub const TOAST_IN_SECS: f32 = 0.20;
/// Seconds a toast takes to fade out.
pub const TOAST_OUT_SECS: f32 = 0.50;
/// Default time a toast stays fully visible.
pub const TOAST_HOLD_SECS: f32 = 1.5;
/// Hold for game-ending toasts.
pub const TOAST_END_HOLD_SECS: f32 = 6.0;
/// Most toasts on screen at once (oldest are dropped first).
pub const TOAST_MAX_VISIBLE: usize = 4;

/// What a toast is about; picks its color.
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

impl Tone {
	pub fn rgb(self) -> [f32; 3] {
		match self {
			Tone::Player(Player::One) | Tone::Win(Player::One) => P1_TOAST_RGB,
			Tone::Player(Player::Two) | Tone::Win(Player::Two) => P2_TOAST_RGB,
			Tone::Warn => WARN_TOAST_RGB,
			Tone::Draw => DRAW_TOAST_RGB,
		}
	}
}

/// Light team: warm gold. Dark team: bright slate blue (reads on the dark
/// background, unlike the near-black tile fill).
pub const P1_TOAST_RGB: [f32; 3] = [0.98, 0.84, 0.42];
pub const P2_TOAST_RGB: [f32; 3] = [0.52, 0.68, 1.00];
pub const WARN_TOAST_RGB: [f32; 3] = [1.00, 0.58, 0.30];
pub const DRAW_TOAST_RGB: [f32; 3] = [0.80, 0.82, 0.86];

#[derive(Clone, Debug, PartialEq)]
pub struct ToastSpec {
	pub title: String,
	pub subtitle: Option<String>,
	pub tone: Tone,
	/// Seconds fully visible, between the pop-in and the fade-out.
	pub hold: f32,
}

impl ToastSpec {
	pub fn new(title: impl Into<String>, tone: Tone) -> Self {
		Self { title: title.into(), subtitle: None, tone, hold: TOAST_HOLD_SECS }
	}

	pub fn with_sub(mut self, subtitle: impl Into<String>) -> Self {
		self.subtitle = Some(subtitle.into());
		self
	}

	pub fn hold(mut self, secs: f32) -> Self {
		self.hold = secs;
		self
	}

	/// A friendly pop-up for a rejected action.
	pub fn warning(err: &str) -> Self {
		Self::new(friendly_error(err), Tone::Warn)
	}

	/// Total on-screen time in seconds.
	pub fn lifetime(&self) -> f32 {
		TOAST_IN_SECS + self.hold + TOAST_OUT_SECS
	}
}

/// Look of a toast `age` seconds after it appeared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastFrame {
	/// 0 (invisible) to 1 (fully visible).
	pub alpha: f32,
	/// Uniform scale: overshoots slightly while popping in.
	pub scale: f32,
	/// Vertical offset in pixels (negative is up): drifts up while fading.
	pub dy: f32,
}

pub fn toast_frame(age: f32, hold: f32) -> ToastFrame {
	let out_start = TOAST_IN_SECS + hold;
	if age < 0.0 {
		return ToastFrame { alpha: 0.0, scale: 0.6, dy: 10.0 };
	}
	if age < TOAST_IN_SECS {
		let u = age / TOAST_IN_SECS;
		// Ease-out-back: quick rise with a small overshoot.
		let c1 = 1.70158_f32;
		let c3 = c1 + 1.0;
		let back = 1.0 + c3 * (u - 1.0).powi(3) + c1 * (u - 1.0).powi(2);
		return ToastFrame {
			alpha: (u * 1.6).min(1.0),
			scale: 0.6 + 0.4 * back,
			dy: 10.0 * (1.0 - u),
		};
	}
	if age < out_start {
		return ToastFrame { alpha: 1.0, scale: 1.0, dy: 0.0 };
	}
	let u = ((age - out_start) / TOAST_OUT_SECS).clamp(0.0, 1.0);
	ToastFrame { alpha: 1.0 - u, scale: 1.0 - 0.04 * u, dy: -14.0 * u }
}

/// Toasts for one applied action. `score_before` is each player's
/// capture-score (index = [`Player::index`]) before the action; `game` is the
/// position after it.
pub fn for_outcome(outcome: &ActionOutcome, game: &Game, score_before: [u8; 2]) -> Vec<ToastSpec> {
	let mover = outcome.player;
	let p = mover.label();
	let mut out = Vec::new();
	let theirs = outcome.removals.iter().filter(|r| r.tile.owner != mover).count();
	let own = outcome.removals.iter().filter(|r| r.tile.owner == mover).count();
	let scoring = game.rules().is_capture_score();
	let target = game.rules().score_target;
	let now = game.capture_score(mover);
	let before = score_before[mover.index()];

	match outcome.action {
		Action::Claim { .. } => {
			out.push(ToastSpec::new(format!("Claim by {p}!"), Tone::Player(mover)));
		}
		Action::Recover => {
			out.push(ToastSpec::new(format!("{p} recovers a tile"), Tone::Player(mover)));
		}
		Action::Pass => {
			out.push(ToastSpec::new(format!("{p} passes"), Tone::Player(mover)));
		}
		Action::Convert { .. } => {
			out.push(ToastSpec::new(format!("Flip by {p}!"), Tone::Player(mover)));
		}
		Action::Swap { .. } if theirs == 0 && own == 0 => {
			out.push(ToastSpec::new(format!("Swap by {p}"), Tone::Player(mover)));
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
		let mut spec = ToastSpec::new(title, Tone::Player(mover));
		if scoring && now > before {
			spec = spec.with_sub(format!("Score {now} / {target}"));
		}
		out.push(spec);
	}
	if own > 0 && !matches!(outcome.action, Action::Claim { .. }) {
		let title =
			if own == 1 { "Own tile lost!".to_string() } else { "Own tiles lost!".to_string() };
		let sub = if own == 1 {
			format!("{p} took out its own tile")
		} else {
			format!("{p} lost {own} of its own tiles")
		};
		out.push(ToastSpec::new(title, Tone::Warn).with_sub(sub));
	}
	if scoring && now > before && target >= 2 && now + 1 == target && !game.status().is_over() {
		out.push(
			ToastSpec::new(format!("Match point: {p}!"), Tone::Player(mover))
				.with_sub("One more capture wins"),
		);
	}
	if let Some(end) = end_toast(game) {
		out.push(end);
	}
	out
}

/// The game-over toast, when the position is final.
pub fn end_toast(game: &Game) -> Option<ToastSpec> {
	match game.status() {
		GameStatus::InProgress => None,
		GameStatus::Won { winner, reason } => {
			let loser = winner.other().label();
			let sub = match reason {
				EndReason::Score => format!("First to {} captures", game.rules().score_target),
				EndReason::LockedOut => format!("{loser} had no legal move"),
				EndReason::Elimination => format!("{loser} has no tiles left"),
				EndReason::Repetition => "Ahead on captures when the position repeated".to_string(),
				EndReason::TurnLimit => "Ahead on captures at the turn limit".to_string(),
				EndReason::Flag => format!("{loser} ran out of time"),
				EndReason::Control | EndReason::CenterHold | EndReason::PetalMajority => {
					"Took control of the board".to_string()
				}
				_ => "Game over".to_string(),
			};
			Some(
				ToastSpec::new(format!("{} wins!", winner.label()), Tone::Win(winner))
					.with_sub(sub)
					.hold(TOAST_END_HOLD_SECS),
			)
		}
		GameStatus::Draw { reason } => {
			let sub = match reason {
				EndReason::TurnLimit => "Turn limit reached",
				EndReason::Repetition => "Position repeated",
				EndReason::DoublePass => "Both players passed",
				EndReason::FlagDraw => "Out of time, neither side can win",
				_ => "No winner",
			};
			Some(ToastSpec::new("Draw!", Tone::Draw).with_sub(sub).hold(TOAST_END_HOLD_SECS))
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

	#[test]
	fn toast_frame_pops_in_holds_and_fades() {
		let f0 = toast_frame(0.0, 1.5);
		assert!(f0.alpha < 0.1 && f0.scale < 0.7);
		let mid = toast_frame(TOAST_IN_SECS + 0.5, 1.5);
		assert_eq!(mid.alpha, 1.0);
		assert_eq!(mid.scale, 1.0);
		let end = toast_frame(TOAST_IN_SECS + 1.5 + TOAST_OUT_SECS, 1.5);
		assert_eq!(end.alpha, 0.0);
		let overshoot = (0..20)
			.map(|i| toast_frame(TOAST_IN_SECS * i as f32 / 20.0, 1.5).scale)
			.fold(0.0_f32, f32::max);
		assert!(overshoot > 1.0, "pop-in overshoots a little");
	}

	#[test]
	fn lifetime_adds_up() {
		let t = ToastSpec::new("x", Tone::Warn);
		assert!((t.lifetime() - (TOAST_IN_SECS + TOAST_HOLD_SECS + TOAST_OUT_SECS)).abs() < 1e-6);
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
		}
	}

	fn titles(v: &[ToastSpec]) -> Vec<&str> {
		v.iter().map(|t| t.title.as_str()).collect()
	}

	#[test]
	fn captures_and_own_losses_get_short_player_phrases() {
		use crate::game::RuleSet;
		let mut game = Game::empty(RuleSet::capture_e());
		let add = Action::Add { bench_index: 0, node: 0 };
		let o = synthetic(&mut game, Player::One, add, &[Player::Two]);
		let t = for_outcome(&o, &game, [0, 0]);
		assert_eq!(titles(&t), ["Capture by P1!"]);
		assert_eq!(t[0].tone, Tone::Player(Player::One));

		let o = synthetic(&mut game, Player::Two, add, &[Player::One, Player::One]);
		assert_eq!(titles(&for_outcome(&o, &game, [0, 0])), ["Double capture by P2!"]);

		let o = synthetic(&mut game, Player::One, add, &[Player::One]);
		let t = for_outcome(&o, &game, [0, 0]);
		assert_eq!(titles(&t), ["Own tile lost!"]);
		assert_eq!(t[0].tone, Tone::Warn);

		let o = synthetic(&mut game, Player::One, add, &[Player::Two, Player::One]);
		assert_eq!(titles(&for_outcome(&o, &game, [0, 0])), ["Capture by P1!", "Own tile lost!"]);

		let quiet = synthetic(&mut game, Player::One, add, &[]);
		assert!(for_outcome(&quiet, &game, [0, 0]).is_empty(), "plain ADDs stay quiet");
		let rec = synthetic(&mut game, Player::Two, Action::Recover, &[]);
		assert_eq!(titles(&for_outcome(&rec, &game, [0, 0])), ["P2 recovers a tile"]);
		let claim = synthetic(&mut game, Player::Two, Action::Claim { node: 0 }, &[Player::One]);
		assert_eq!(titles(&for_outcome(&claim, &game, [0, 0])), ["Claim by P2!"]);
	}

	#[test]
	fn every_toast_text_is_hud_safe_ascii() {
		use crate::game::RuleSet;
		let mut game = Game::empty(RuleSet::capture_e());
		let add = Action::Add { bench_index: 0, node: 0 };
		let o = synthetic(&mut game, Player::One, add, &[Player::Two, Player::One, Player::Two]);
		for t in for_outcome(&o, &game, [0, 0]) {
			assert!(crate::visual::is_hud_safe(&t.title), "{}", t.title);
			assert!(t.subtitle.as_deref().is_none_or(crate::visual::is_hud_safe));
		}
	}

	#[test]
	fn status_line_is_mode_and_scores() {
		use crate::game::RuleSet;
		let game = Game::empty(RuleSet::capture_e());
		let st = crate::visual::status_line(&game);
		assert_eq!(st.mode, "Capture");
		assert_eq!(st.scores, ["0/5".to_string(), "0/5".to_string()]);
		assert_eq!(st.active, Some(Player::One));
		let ctl = crate::visual::status_line(&Game::empty(RuleSet::default()));
		assert_eq!(ctl.mode, "Control");
		assert_eq!(crate::visual::game_mode_name(&RuleSet::capture_e()), "Capture");
		assert_eq!(crate::visual::game_mode_name(&RuleSet::default()), "Control");
	}
}
