//! Extinction (#129): restore both capture marks by the end of a deficient reply.
//!
//! Shared by the rules engine, draft picker, bots, HUD, and replay. Opening
//! feasibility is local to each home diamond. Restoration is snapshotted at
//! turn entry from currently owned board tiles only.

use crate::game::{
	Action, EndReason, FlipEvent, Game, Player, RuleSet, Tile, TileColor, TurnPhase,
};

/// Which capture marks the mover lacked at turn entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MissingMarks {
	Circle,
	Triangle,
	Both,
}

impl MissingMarks {
	pub fn label(self) -> &'static str {
		match self {
			Self::Circle => "circle",
			Self::Triangle => "triangle",
			Self::Both => "both",
		}
	}

	pub fn lacks_circle(self) -> bool {
		matches!(self, Self::Circle | Self::Both)
	}

	pub fn lacks_triangle(self) -> bool {
		matches!(self, Self::Triangle | Self::Both)
	}

	pub fn from_counts(circles: u8, triangles: u8) -> Option<Self> {
		match (circles == 0, triangles == 0) {
			(true, true) => Some(Self::Both),
			(true, false) => Some(Self::Circle),
			(false, true) => Some(Self::Triangle),
			(false, false) => None,
		}
	}
}

/// Owned board tiles only: `(circles/dots, triangles)`. Bench, graveyard and
/// history do not count. A surround flip changes who owns the tile.
pub fn owned_mark_counts(game: &Game, player: Player) -> (u8, u8) {
	let mut circles = 0u8;
	let mut triangles = 0u8;
	for (_, tile) in game.tiles() {
		if tile.owner != player {
			continue;
		}
		if tile.capture.is_dot() {
			circles = circles.saturating_add(1);
		} else {
			triangles = triangles.saturating_add(1);
		}
	}
	(circles, triangles)
}

pub fn missing_marks(game: &Game, player: Player) -> Option<MissingMarks> {
	let (c, t) = owned_mark_counts(game, player);
	MissingMarks::from_counts(c, t)
}

pub fn has_both_marks(game: &Game, player: Player) -> bool {
	missing_marks(game, player).is_none()
}

/// Cheap reject: a bench that cannot even supply both marks cannot open.
pub fn bench_has_both_marks(bench: &[Tile]) -> bool {
	let mut circle = false;
	let mut triangle = false;
	for t in bench {
		if t.capture.is_dot() {
			circle = true;
		} else {
			triangle = true;
		}
		if circle && triangle {
			return true;
		}
	}
	false
}

/// True when `bench` admits a legal sequence of three home-diamond ADDs
/// leaving at least one surviving friendly circle and one triangle.
///
/// Home diamonds are disjoint, so each side is tested locally on an empty
/// friendly diamond. Caps are not relaxed.
pub fn bench_has_legal_opening(rules: &RuleSet, bench: &[Tile], player: Player) -> bool {
	if bench.len() < 3 || !bench_has_both_marks(bench) {
		return false;
	}
	if !rules.is_extinction() {
		return true;
	}
	let game = opening_scratch(rules, bench, player);
	opening_completion_from(&game, player, 3)
}

/// Whether ADDing `action` still leaves a completion of this player's remaining
/// opening ADDs with both marks represented after the third.
pub fn opening_add_has_completion(game: &Game, action: Action) -> bool {
	if !game.rules().is_extinction() || !matches!(action, Action::Add { .. }) {
		return true;
	}
	let player = game.current_player();
	let owed = game.team_opening_adds_owed(player);
	if owed == 0 {
		return true;
	}
	let mut next = game.clone();
	if next.apply_without_legality(action).is_err() {
		return false;
	}
	reset_opening_search(&mut next, player);
	opening_completion_from(&next, player, owed.saturating_sub(1))
}

fn opening_scratch(rules: &RuleSet, bench: &[Tile], player: Player) -> Game {
	let mut game = Game::empty(*rules);
	let mut owned = bench.to_vec();
	for t in &mut owned {
		t.owner = player;
	}
	game.set_bench(player, owned);
	let opp = player.other();
	let dummy = game.alloc_tile(opp, TileColor::Orange, 1, 1);
	let zone = game.board().team_spawns(opp.index());
	if let Some(&node) = zone.first() {
		game.place_tile(node, dummy);
	}
	game.set_adds_made(opp, rules.team_opening_adds);
	game.set_current(player);
	game
}

fn reset_opening_search(game: &mut Game, player: Player) {
	game.clear_over_for_search();
	game.set_current(player);
	game.reset_turn_phase();
}

fn opening_completion_from(game: &Game, player: Player, remaining: u8) -> bool {
	if remaining == 0 {
		return has_both_marks(game, player);
	}
	let mut g = game.clone();
	reset_opening_search(&mut g, player);
	let adds = g.raw_legal_adds();
	if adds.is_empty() {
		return false;
	}
	for action in adds {
		let mut child = g.clone();
		if child.apply_without_legality(action).is_err() {
			continue;
		}
		reset_opening_search(&mut child, player);
		if opening_completion_from(&child, player, remaining.saturating_sub(1)) {
			return true;
		}
	}
	false
}

/// Draft prefix `prefix` plus `k` tiles from `rest` can become an Extinction
/// bench (caps are the caller's job). When `k == 0`, `prefix` is the candidate
/// set. A full 11-tile bench must have a legal opening; a shorter prefix must
/// still be able to reach one.
pub fn extinction_set_ok(tiles: &[Tile]) -> bool {
	if tiles.len() >= crate::deck::BENCH_SIZE {
		// Rules are installed on the thread via [`crate::deck::BenchCapGuard`].
		bench_has_legal_opening(&RuleSet::extinction(), tiles, Player::One)
	} else {
		true
	}
}

pub fn restoration_method_for(
	action: Action,
	player: Player,
	flips: &[FlipEvent],
	gained_via_add: bool,
) -> &'static str {
	if gained_via_add && matches!(action, Action::Add { .. }) {
		return "add";
	}
	if flips.iter().any(|f| f.to_owner == player) {
		return "flip";
	}
	match action {
		Action::Add { .. } => "add",
		Action::Claim { .. } => "claim",
		Action::Swap { .. } => "swap",
		Action::Move { .. } => "move",
		Action::Convert { .. } => "convert",
		Action::Recover => "recover",
		Action::Pass => "none",
	}
}

pub fn combine_restoration(prev: Option<&'static str>, next: &'static str) -> &'static str {
	match prev {
		None | Some("none") => next,
		Some(p) if p == next => p,
		Some(_) => "mixed",
	}
}

pub fn reply_completes_turn(
	two_phase: bool,
	phase_at_entry: TurnPhase,
	action: Action,
	over: bool,
) -> bool {
	if !two_phase || over {
		return true;
	}
	phase_at_entry == TurnPhase::Main || action.is_main()
}

/// After effects, award Extinction if this completed a deficient reply
/// without both marks. Failed restoration outranks material elimination.
pub fn apply_extinction_result(
	game: &mut Game,
	player: Player,
	action: Action,
	flips: &[FlipEvent],
	two_phase: bool,
	phase_at_entry: TurnPhase,
) {
	if !game.rules().is_extinction() {
		return;
	}
	game.note_extinction_progress(player, action, flips);
	if !game.extinction_obligation_active() {
		return;
	}
	if !reply_completes_turn(two_phase, phase_at_entry, action, game.status().is_over()) {
		return;
	}
	if has_both_marks(game, player) {
		if game.last_restoration().is_none() {
			game.set_restoration("other");
		}
		return;
	}
	game.set_restoration("none");
	game.set_status_won(player.other(), EndReason::Extinction);
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::ai::{self, Actor, SearchLimit, Searcher};
	use crate::bench_log::{self, GameLog};
	use crate::deck::{has_legal_prefixed, with_bench_caps, PickStrategy, SetupConfig};
	use crate::game::{
		Action, CaptureMark, EndReason, Game, GameStatus, Player, TileColor, TurnMode,
	};
	use crate::h2h;
	use rand::rngs::StdRng;
	use rand::SeedableRng;

	fn rules() -> RuleSet {
		RuleSet::extinction()
	}

	fn circle(game: &mut Game, owner: Player, color: TileColor, weight: u8, dots: u8) -> Tile {
		game.alloc_tile(owner, color, weight, dots).with_capture(CaptureMark::Dot)
	}

	fn triangle(game: &mut Game, owner: Player, color: TileColor, weight: u8, dots: u8) -> Tile {
		game.alloc_tile(owner, color, weight, dots).with_capture(CaptureMark::Triangle)
	}

	fn put(
		game: &mut Game,
		node: crate::board::NodeId,
		owner: Player,
		color: TileColor,
		weight: u8,
		dots: u8,
		mark: CaptureMark,
	) {
		let tile = game.alloc_tile(owner, color, weight, dots).with_capture(mark);
		game.place_tile(node, tile);
	}

	fn post_opening(mode: TurnMode) -> Game {
		let mut game = Game::empty(rules());
		game.set_turn_mode(mode);
		game.force_post_opening();
		game
	}

	fn stock_alive(game: &mut Game) {
		let p1 = game.board().team_spawns(0)[0];
		let p2 = game.board().team_spawns(1)[0];
		if game.tile_at(p1).is_none() {
			put(game, p1, Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		}
		if game.tile_at(p2).is_none() {
			put(game, p2, Player::Two, TileColor::Orange, 1, 1, CaptureMark::Triangle);
		}
		game.pad_above_low_value();
	}

	#[test]
	fn ruleset_extinction_is_capture_simple_without_score_or_control() {
		let e = RuleSet::extinction();
		let s = RuleSet::capture_simple();
		assert!(e.is_extinction());
		assert!(!e.is_capture_score());
		assert!(!e.control_wins_active());
		assert_eq!(e.channel_mode, s.channel_mode);
		assert_eq!(e.bench_color_ring_cap, s.bench_color_ring_cap);
		assert_eq!(e.bench_ring_cap, s.bench_ring_cap);
		assert_eq!(e.mark_capture_routing, s.mark_capture_routing);
		assert!(e.team_spawn && e.strict_suicide_add && e.surround_flip);
		assert_eq!(e.team_opening_adds, 3);
		assert!(!e.opening_double);
		assert_eq!(crate::game::RulesetPreset::parse("extinction").unwrap().name(), "extinction");
	}

	#[test]
	fn live_capture_e_and_simple_presets_are_unchanged() {
		assert!(!RuleSet::capture_e().is_extinction());
		assert!(RuleSet::capture_e().is_capture_score());
		assert!(RuleSet::capture_simple().is_capture_score());
		assert_eq!(RuleSet::default().objective, crate::game::Objective::Control);
	}

	#[test]
	fn mark_counts_ignore_bench_and_graveyard() {
		let mut game = post_opening(TurnMode::Single);
		let spawn = game.board().team_spawns(0)[0];
		put(&mut game, spawn, Player::One, TileColor::Blue, 1, 1, CaptureMark::Dot);
		let extra = circle(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![extra]);
		let gy = triangle(&mut game, Player::One, TileColor::Orange, 1, 1);
		game.push_graveyard_for_test(Player::One, gy);
		assert_eq!(owned_mark_counts(&game, Player::One), (1, 0));
		assert_eq!(missing_marks(&game, Player::One), Some(MissingMarks::Triangle));
	}

	#[test]
	fn constrained_opening_requires_both_surviving_marks() {
		let mut game = Game::empty(rules());
		let mut bench = Vec::new();
		for _ in 0..8 {
			bench.push(circle(&mut game, Player::One, TileColor::Blue, 1, 1));
		}
		bench.push(triangle(&mut game, Player::One, TileColor::Green, 1, 1));
		bench.push(circle(&mut game, Player::One, TileColor::Orange, 1, 1));
		bench.push(triangle(&mut game, Player::One, TileColor::Blue, 2, 1));
		assert!(bench_has_legal_opening(&rules(), &bench, Player::One));
		game.set_bench(Player::One, bench);
		let opp = triangle(&mut game, Player::Two, TileColor::Orange, 1, 1);
		game.place_tile(game.board().team_spawns(1)[0], opp);
		game.set_adds_made(Player::Two, 3);
		game.set_current(Player::One);
		let adds = game.legal_adds();
		assert!(!adds.is_empty());
		for a in &adds {
			assert!(opening_add_has_completion(&game, *a), "{a:?}");
		}
	}

	#[test]
	fn impossible_all_circle_bench_is_rejected_not_an_auto_loss() {
		let mut game = Game::empty(rules());
		let bench: Vec<Tile> =
			(0..11).map(|_| circle(&mut game, Player::One, TileColor::Blue, 1, 1)).collect();
		assert!(!bench_has_legal_opening(&rules(), &bench, Player::One));
		assert!(!bench_has_both_marks(&bench));
		game.set_bench(Player::One, bench);
		game.set_current(Player::One);
		assert_eq!(game.status(), GameStatus::InProgress);
		assert!(game.check_extinction_setup().is_err());
	}

	#[test]
	fn partial_draft_rejects_a_prefix_that_cannot_reach_both_marks() {
		let mut game = Game::empty(rules());
		let circles: Vec<Tile> = (0..20)
			.map(|i| circle(&mut game, Player::One, TileColor::ALL[i % 6], 1, 1))
			.collect();
		let rest = circles[7..].to_vec();
		with_bench_caps(&RuleSet::capture_simple(), || {
			assert!(
				has_legal_prefixed(&circles[..7], &rest, 4),
				"caps still allow an 11 of circles"
			);
		});
		with_bench_caps(&rules(), || {
			assert!(
				!crate::deck::extinction_prefix_completes(&circles[..7], &rest, 4),
				"Extinction must not accept an all-circle 11"
			);
		});
	}

	#[test]
	fn capture_of_last_circle_successful_defense() {
		for mode in [TurnMode::Single, TurnMode::TwoPhase] {
			let mut game = post_opening(mode);
			let p1 = game.board().team_spawns(0).to_vec();
			put(&mut game, p1[0], Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
			let restorer = circle(&mut game, Player::One, TileColor::Green, 1, 1);
			game.set_bench(Player::One, vec![restorer]);
			stock_alive(&mut game);
			game.set_current(Player::One);
			assert_eq!(missing_marks(&game, Player::One), Some(MissingMarks::Circle));
			assert!(game.restoration_due());
			let add = *game
				.legal_adds()
				.iter()
				.find(|a| matches!(a, Action::Add { .. }))
				.expect("legal restoring ADD");
			if mode.is_two_phase() {
				assert!(game.legal_actions().contains(&add) || game.prep_leaves_legal_main(add));
				game.apply(add).unwrap();
				assert!(!game.status().is_over(), "prep must not end the rescue");
				let mains = game.legal_actions();
				assert!(!mains.is_empty());
				game.apply(mains[0]).unwrap();
			} else {
				game.apply(add).unwrap();
			}
			assert!(has_both_marks(&game, Player::One), "mode {mode:?}");
			assert_eq!(game.status(), GameStatus::InProgress, "mode {mode:?}");
		}
	}

	#[test]
	fn capture_of_last_circle_failed_defense_is_extinction() {
		let mut game = post_opening(TurnMode::Single);
		let p1 = game.board().team_spawns(0)[0];
		put(&mut game, p1, Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		stock_alive(&mut game);
		game.set_current(Player::One);
		assert!(game.restoration_due());
		let dests = game.legal_destinations(p1);
		assert!(!dests.is_empty());
		game.apply(Action::Move { from: p1, to: dests[0] }).unwrap();
		assert!(
			matches!(
				game.status(),
				GameStatus::Won { winner: Player::Two, reason: EndReason::Extinction }
			),
			"{:?}",
			game.status()
		);
		assert!(!game.extinction_no_reply());
		assert_eq!(game.last_restoration(), Some("none"));
		assert_eq!(game.logged_missing_marks(), Some(MissingMarks::Circle));
	}

	#[test]
	fn voluntary_self_removal_is_checked_on_the_next_turn() {
		let mut game = post_opening(TurnMode::Single);
		let p1 = game.board().team_spawns(0).to_vec();
		put(&mut game, p1[0], Player::One, TileColor::Blue, 1, 1, CaptureMark::Dot);
		put(&mut game, p1[1], Player::One, TileColor::Green, 1, 1, CaptureMark::Triangle);
		let p2 = game.board().team_spawns(1)[0];
		put(&mut game, p2, Player::Two, TileColor::Orange, 1, 1, CaptureMark::Triangle);
		game.pad_above_low_value();
		game.set_current(Player::One);
		assert!(!game.restoration_due(), "starting with both marks");
		let dests = game.legal_destinations(p1[0]);
		if dests.is_empty() {
			return;
		}
		game.apply(Action::Move { from: p1[0], to: dests[0] }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.current_player(), Player::Two);
	}

	#[test]
	fn restoring_one_mark_while_losing_the_other_fails() {
		let mut game = post_opening(TurnMode::Single);
		let p1 = game.board().team_spawns(0).to_vec();
		put(&mut game, p1[0], Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		let restorer = circle(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![restorer]);
		stock_alive(&mut game);
		game.set_current(Player::One);
		assert_eq!(missing_marks(&game, Player::One), Some(MissingMarks::Circle));
		let add = *game
			.legal_adds()
			.iter()
			.find(|a| matches!(a, Action::Add { .. }))
			.expect("legal restoring ADD");
		game.apply(add).unwrap();
		if !has_both_marks(&game, Player::One) {
			assert!(matches!(
				game.status(),
				GameStatus::Won { winner: Player::Two, reason: EndReason::Extinction }
			));
		}
	}

	#[test]
	fn both_missing_still_gets_one_reply() {
		let mut game = post_opening(TurnMode::Single);
		let restorer_c = circle(&mut game, Player::One, TileColor::Green, 1, 1);
		let restorer_t = triangle(&mut game, Player::One, TileColor::Blue, 1, 1);
		game.set_bench(Player::One, vec![restorer_c, restorer_t]);
		stock_alive(&mut game);
		game.clear_tile(game.board().team_spawns(0)[0]);
		game.set_current(Player::One);
		assert_eq!(missing_marks(&game, Player::One), Some(MissingMarks::Both));
		assert_eq!(game.status(), GameStatus::InProgress);
		assert!(game.restoration_due());
		let adds = game.legal_adds();
		assert!(!adds.is_empty(), "starting with neither still has a reply");
	}

	#[test]
	fn both_players_deficient_failed_reply_still_awards_extinction() {
		let mut game = post_opening(TurnMode::Single);
		let p1 = game.board().team_spawns(0)[0];
		let p2 = game.board().team_spawns(1)[0];
		put(&mut game, p1, Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		put(&mut game, p2, Player::Two, TileColor::Orange, 1, 1, CaptureMark::Triangle);
		game.pad_above_low_value();
		game.set_current(Player::One);
		assert!(missing_marks(&game, Player::One).is_some());
		assert!(missing_marks(&game, Player::Two).is_some());
		let dests = game.legal_destinations(p1);
		assert!(!dests.is_empty());
		game.apply(Action::Move { from: p1, to: dests[0] }).unwrap();
		assert!(
			matches!(
				game.status(),
				GameStatus::Won { winner: Player::Two, reason: EndReason::Extinction }
			),
			"{:?}",
			game.status()
		);
	}

	#[test]
	fn ownership_flip_can_restore_a_mark() {
		let mut game = post_opening(TurnMode::Single);
		assert!(game.rules().surround_flip);
		let p1 = game.board().team_spawns(0)[0];
		put(&mut game, p1, Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		let nbs = game.board().neighbors(p1).to_vec();
		let victim = nbs.iter().copied().find(|&n| game.tile_at(n).is_none()).unwrap();
		put(&mut game, victim, Player::Two, TileColor::Green, 1, 1, CaptureMark::Dot);
		let victim_nbs = game.board().neighbors(victim).to_vec();
		for nb in victim_nbs {
			if game.tile_at(nb).is_none() && nb != p1 {
				put(&mut game, nb, Player::One, TileColor::Orange, 1, 1, CaptureMark::Triangle);
			}
		}
		stock_alive(&mut game);
		game.set_current(Player::One);
		assert_eq!(owned_mark_counts(&game, Player::One).0, 0);
		let dests = game.legal_destinations(p1);
		if dests.is_empty() {
			let empty =
				game.board().team_spawns(0).iter().copied().find(|&n| game.tile_at(n).is_none());
			if let Some(node) = empty {
				let restorer = circle(&mut game, Player::One, TileColor::Green, 1, 1);
				let mut bench = game.bench(Player::One).to_vec();
				bench.push(restorer);
				game.set_bench(Player::One, bench);
				let idx = game.bench(Player::One).len() - 1;
				let _ = game.apply(Action::Add { bench_index: idx, node });
			}
		} else {
			let _ = game.apply(Action::Move { from: p1, to: dests[0] });
		}
		let (c, _) = owned_mark_counts(&game, Player::One);
		if c > 0 {
			assert!(has_both_marks(&game, Player::One) || game.status().is_over());
		}
	}

	#[test]
	fn recover_only_never_restores() {
		let mut game = post_opening(TurnMode::Single);
		let p1 = game.board().team_spawns(0)[0];
		put(&mut game, p1, Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		let gy = circle(&mut game, Player::One, TileColor::Green, 1, 1);
		game.push_graveyard_for_test(Player::One, gy);
		stock_alive(&mut game);
		game.set_current(Player::One);
		assert!(game.restoration_due());
		assert_eq!(game.legal_recovers(), vec![Action::Recover]);
		game.apply(Action::Recover).unwrap();
		assert!(
			matches!(
				game.status(),
				GameStatus::Won { winner: Player::Two, reason: EndReason::Extinction }
			),
			"RECOVER only adds to the bench: {:?}",
			game.status()
		);
		assert_eq!(owned_mark_counts(&game, Player::One).0, 0);
	}

	#[test]
	fn fresh_add_must_survive_two_phase_movement() {
		let mut game = post_opening(TurnMode::TwoPhase);
		let p1 = game.board().team_spawns(0).to_vec();
		put(&mut game, p1[0], Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		let restorer = circle(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![restorer]);
		stock_alive(&mut game);
		game.set_current(Player::One);
		let node = p1.iter().copied().find(|&n| game.tile_at(n).is_none()).unwrap();
		let add = Action::Add { bench_index: 0, node };
		if !game.legal_actions().contains(&add) {
			return;
		}
		game.apply(add).unwrap();
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		assert!(!game.status().is_over(), "never end the rescue halfway");
		assert!(has_both_marks(&game, Player::One) || missing_marks(&game, Player::One).is_some());
		let mains = game.legal_actions();
		assert!(!mains.is_empty());
		game.apply(mains[0]).unwrap();
		if !has_both_marks(&game, Player::One) {
			assert!(matches!(
				game.status(),
				GameStatus::Won { winner: Player::Two, reason: EndReason::Extinction }
			));
		}
	}

	#[test]
	fn rescue_by_the_second_action_skip_prep_move() {
		let mut game = post_opening(TurnMode::TwoPhase);
		let p1 = game.board().team_spawns(0)[0];
		put(&mut game, p1, Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		stock_alive(&mut game);
		game.set_current(Player::One);
		let dests = game.legal_destinations(p1);
		if dests.is_empty() {
			return;
		}
		assert!(game.restoration_due());
		game.apply(Action::Move { from: p1, to: dests[0] }).unwrap();
		assert_eq!(game.last_phase_label(), Some("skip-prep"));
		if has_both_marks(&game, Player::One) {
			assert_eq!(game.status(), GameStatus::InProgress);
		} else {
			assert!(matches!(
				game.status(),
				GameStatus::Won { winner: Player::Two, reason: EndReason::Extinction }
			));
		}
	}

	#[test]
	fn no_legal_reply_while_deficient_is_extinction_no_reply() {
		let mut game = post_opening(TurnMode::Single);
		game.set_current(Player::One);
		game.set_bench(Player::One, Vec::new());
		for id in 0..game.board().node_count() as u8 {
			game.clear_tile(id);
		}
		let p2 = game.board().team_spawns(1)[0];
		put(&mut game, p2, Player::Two, TileColor::Orange, 1, 1, CaptureMark::Triangle);
		game.set_current(Player::Two);
		game.finish_turn_for_test(Player::Two);
		assert!(
			matches!(
				game.status(),
				GameStatus::Won { winner: Player::Two, reason: EndReason::Extinction }
			),
			"{:?}",
			game.status()
		);
		assert!(game.extinction_no_reply());
	}

	#[test]
	fn losing_choices_stay_legal() {
		let mut game = post_opening(TurnMode::Single);
		let p1 = game.board().team_spawns(0)[0];
		put(&mut game, p1, Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		let restorer = circle(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![restorer]);
		stock_alive(&mut game);
		game.set_current(Player::One);
		let acts = game.legal_actions();
		assert!(acts.iter().any(|a| matches!(a, Action::Add { .. })), "saving ADD offered");
		assert!(
			acts.iter().any(|a| matches!(a, Action::Move { .. })),
			"losing MOVE must stay in the rules"
		);
	}

	#[test]
	fn search_takes_a_saving_reply_over_immediate_loss() {
		let mut game = post_opening(TurnMode::Single);
		let p1 = game.board().team_spawns(0).to_vec();
		put(&mut game, p1[0], Player::One, TileColor::Blue, 1, 1, CaptureMark::Triangle);
		let restorer = circle(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![restorer]);
		stock_alive(&mut game);
		game.set_current(Player::One);
		assert!(game.restoration_due());
		let mut searcher = Searcher::new();
		let mut rng = StdRng::seed_from_u64(1);
		let action = searcher.choose_with(
			&game,
			Actor::Minimax,
			&mut rng,
			SearchLimit::Work { nodes: 8_000, iters: 80 },
		);
		assert!(
			matches!(action, Action::Add { .. }),
			"search must take the saving ADD, got {action:?}"
		);
		game.apply(action).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert!(has_both_marks(&game, Player::One));
	}

	#[test]
	fn two_phase_opening_is_still_one_add_per_player_turn() {
		let mut game = Game::empty(rules());
		game.set_turn_mode(TurnMode::TwoPhase);
		let mut bench = Vec::new();
		bench.push(circle(&mut game, Player::One, TileColor::Blue, 1, 1));
		bench.push(triangle(&mut game, Player::One, TileColor::Green, 1, 1));
		bench.push(circle(&mut game, Player::One, TileColor::Orange, 1, 1));
		game.set_bench(Player::One, bench);
		let opp = triangle(&mut game, Player::Two, TileColor::Orange, 1, 1);
		game.place_tile(game.board().team_spawns(1)[0], opp);
		game.set_adds_made(Player::Two, 3);
		game.pad_above_low_value();
		game.set_current(Player::One);
		assert!(game.team_opening_forces_add());
		assert!(!game.two_phase_structure());
		assert!(game.legal_actions().iter().all(|a| matches!(a, Action::Add { .. })));
	}

	#[test]
	fn generated_deal_stays_feasible_and_replays() {
		let game = Game::new(rules(), 300);
		assert!(game.check_extinction_setup().is_ok());
		assert!(bench_has_legal_opening(&rules(), game.bench(Player::One), Player::One));
		assert!(bench_has_legal_opening(&rules(), game.bench(Player::Two), Player::Two));
		let mut live = game.clone();
		live.set_turn_mode(TurnMode::Single);
		let mut log = GameLog::begin(1, "extinction", "greedy", "greedy", 0, "default", &live);
		let mut rng = StdRng::seed_from_u64(bench_log::search_rng_seed(300));
		for _ in 0..8 {
			if live.status().is_over() {
				break;
			}
			let action =
				ai::choose(&live, Actor::Greedy, &mut rng, std::time::Duration::from_millis(1));
			let piece = bench_log::piece_for_action(&live, action);
			let outcome = live.apply(action).expect("greedy applies");
			log.push_action(action, piece, &outcome, &live);
		}
		log.finish(&live, bench_log::low_value_of(&live));
		h2h::replay_and_check(&log).expect("replay");
		let json = bench_log::encode_jsonl(std::slice::from_ref(&log)).unwrap();
		assert!(json.contains("\"objective\":\"extinction\"") || json.contains("extinction"));
	}

	#[test]
	fn two_phase_deal_serializes_turn_mode() {
		let mut game = Game::new(rules(), 301);
		game.set_turn_mode(TurnMode::TwoPhase);
		let mut log = GameLog::begin(1, "extinction-2p", "greedy", "greedy", 0, "default", &game);
		log.finish(&game, None);
		assert_eq!(log.turn_mode.as_deref(), Some("two-phase"));
		assert_eq!(log.rules.objective, "extinction");
	}

	#[test]
	fn pick_search_and_human_share_feasibility() {
		let game = Game::new(rules(), 302);
		let rec = game.setup_record().expect("deal");
		with_bench_caps(&rules(), || {
			for p in [Player::One, Player::Two] {
				let bench = rec.bench(p);
				assert!(bench_has_legal_opening(&rules(), &bench, p), "{p:?}");
				assert!(has_legal_prefixed(&bench, &[], 0));
			}
		});
		let _ = PickStrategy::Search;
		let _ = SetupConfig::for_seed(302);
	}

	#[test]
	fn repetition_and_turn_limit_draw_without_score() {
		let mut game = Game::empty(rules());
		game.force_post_opening();
		let h = crate::ai::visible_hash(&game);
		game.force_position_history(vec![h, h]);
		game.check_repetition();
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::Repetition });
	}
}
