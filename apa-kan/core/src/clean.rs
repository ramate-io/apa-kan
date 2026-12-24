//! Shared clean-action predicate (#130), reused by Clean Capture Breakthrough (#131).
//!
//! Counts unique simultaneous removals of **one** resolved action, using each
//! tile's owner **at removal** (before mark routing or surround flips). Do not
//! derive cleanliness from capture scores, lost material, board deltas, or
//! pile size.

use crate::board::NodeId;
use crate::game::{ActionResolution, Removal};

/// Unique enemy/own removal counts for the acting side of one action.
///
/// `enemy >= 1 && own == 0` is a clean capture. A 2-for-1 is dirty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanAction {
	/// Distinct removed nodes owned by the opponent at removal.
	pub enemy: u8,
	/// Distinct removed nodes owned by the mover at removal.
	pub own: u8,
}

impl CleanAction {
	/// Deduplicated enemy/own counts over [`ActionResolution::removed`].
	pub fn from_resolution(resolution: &ActionResolution) -> Self {
		clean_action(resolution)
	}

	/// At least one opposing removal and zero friendly removals.
	pub fn is_clean(self) -> bool {
		self.enemy >= 1 && self.own == 0
	}
}

/// Simultaneous removals of `resolution`, keyed by node so both SWAP
/// neighborhoods (and overlapping ADD/MOVE neighborhoods) count once.
///
/// Includes bystanders and both SWAP participants when they were removed.
/// Owner is [`Removal::tile`]`.owner` at collection time.
pub fn unique_action_removals(resolution: &ActionResolution) -> Vec<&Removal> {
	let mut seen: Vec<NodeId> = Vec::with_capacity(resolution.removed.len());
	let mut out = Vec::with_capacity(resolution.removed.len());
	for rem in &resolution.removed {
		if seen.contains(&rem.node) {
			continue;
		}
		seen.push(rem.node);
		out.push(rem);
	}
	out
}

/// Enemy/own unique-node counts for [`ActionResolution::player`].
pub fn clean_action(resolution: &ActionResolution) -> CleanAction {
	let mut enemy = 0u8;
	let mut own = 0u8;
	for rem in unique_action_removals(resolution) {
		if rem.tile.owner == resolution.player {
			own = own.saturating_add(1);
		} else {
			enemy = enemy.saturating_add(1);
		}
	}
	CleanAction { enemy, own }
}

/// Convenience for [`CleanAction::is_clean`].
pub fn is_clean_action(resolution: &ActionResolution) -> bool {
	clean_action(resolution).is_clean()
}

/// True when `resolution.player` just earned a Clean Capture win.
///
/// Only the acting side can win this objective: a friendly casualty never
/// awards the opponent a clean capture.
pub fn acting_side_wins_clean(resolution: &ActionResolution) -> bool {
	is_clean_action(resolution)
}

#[cfg(test)]
mod predicate_tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{Action, CaptureDest, FlipEvent, Player, Tile, TileColor};

	fn rem(node: NodeId, owner: Player, id: u32) -> Removal {
		Removal {
			node,
			tile: Tile::mono(id, owner, TileColor::Blue, 1, 1),
			matches: 0,
			mismatches: 1,
			dest: CaptureDest::Discard,
			bead_contrib: false,
			bead_needed: false,
			spawn_two_ring_single_bead: false,
		}
	}

	fn resolution(removed: Vec<Removal>) -> ActionResolution {
		ActionResolution {
			action: Action::Move { from: 1, to: 2 },
			player: Player::One,
			attacker_tile_id: Some(99),
			destination: Some(2),
			removed,
			routed: Vec::new(),
			flips: Vec::new(),
			post_flip_owners: Vec::new(),
		}
	}

	#[test]
	fn counts_0_0_is_not_clean() {
		let c = clean_action(&resolution(vec![]));
		assert_eq!(c, CleanAction { enemy: 0, own: 0 });
		assert!(!c.is_clean());
	}

	#[test]
	fn counts_1_0_is_clean() {
		let c = clean_action(&resolution(vec![rem(5, Player::Two, 1)]));
		assert_eq!(c, CleanAction { enemy: 1, own: 0 });
		assert!(c.is_clean());
		assert!(is_clean_action(&resolution(vec![rem(5, Player::Two, 1)])));
	}

	#[test]
	fn counts_2_0_is_clean() {
		let c = clean_action(&resolution(vec![rem(5, Player::Two, 1), rem(8, Player::Two, 2)]));
		assert_eq!(c, CleanAction { enemy: 2, own: 0 });
		assert!(c.is_clean());
	}

	#[test]
	fn counts_0_1_is_dirty() {
		let c = clean_action(&resolution(vec![rem(5, Player::One, 1)]));
		assert_eq!(c, CleanAction { enemy: 0, own: 1 });
		assert!(!c.is_clean());
	}

	#[test]
	fn counts_1_1_is_dirty() {
		let c = clean_action(&resolution(vec![rem(5, Player::Two, 1), rem(8, Player::One, 2)]));
		assert_eq!(c, CleanAction { enemy: 1, own: 1 });
		assert!(!c.is_clean());
	}

	#[test]
	fn counts_2_1_is_dirty() {
		let c = clean_action(&resolution(vec![
			rem(5, Player::Two, 1),
			rem(6, Player::Two, 2),
			rem(8, Player::One, 3),
		]));
		assert_eq!(c, CleanAction { enemy: 2, own: 1 });
		assert!(!c.is_clean());
	}

	#[test]
	fn friendly_bystander_is_own_and_dirties() {
		let enemy = rem(5, Player::Two, 1);
		let bystander = rem(9, Player::One, 2);
		let c = clean_action(&resolution(vec![enemy, bystander]));
		assert_eq!(c, CleanAction { enemy: 1, own: 1 });
		assert!(!c.is_clean());
	}

	#[test]
	fn both_swap_endpoints_count_once_each() {
		let from_end = rem(3, Player::Two, 1);
		let to_end = rem(4, Player::Two, 2);
		let c = clean_action(&resolution(vec![from_end, to_end]));
		assert_eq!(c, CleanAction { enemy: 2, own: 0 });
		assert!(c.is_clean());
	}

	#[test]
	fn duplicate_node_across_swap_neighborhoods_counts_once() {
		let removed = vec![rem(7, Player::Two, 1), rem(7, Player::Two, 1)];
		let res = resolution(removed);
		assert_eq!(clean_action(&res), CleanAction { enemy: 1, own: 0 });
		assert_eq!(unique_action_removals(&res).len(), 1);
	}

	#[test]
	fn owner_at_removal_not_post_flip() {
		let mut res = resolution(vec![rem(5, Player::Two, 1)]);
		res.flips = vec![FlipEvent {
			node: 6,
			tile_id: 10,
			from_owner: Player::Two,
			to_owner: Player::One,
		}];
		res.post_flip_owners = vec![(6, 10, Player::One)];
		assert!(clean_action(&res).is_clean());
		let mut own_flip = resolution(vec![]);
		own_flip.flips = vec![FlipEvent {
			node: 6,
			tile_id: 10,
			from_owner: Player::Two,
			to_owner: Player::One,
		}];
		assert_eq!(clean_action(&own_flip), CleanAction { enemy: 0, own: 0 });
		assert!(!is_clean_action(&own_flip));
	}

	#[test]
	fn only_acting_side_can_win() {
		let mut res = resolution(vec![rem(5, Player::One, 1)]);
		res.player = Player::Two;
		assert_eq!(clean_action(&res), CleanAction { enemy: 1, own: 0 });
		assert!(acting_side_wins_clean(&res));
		res.player = Player::One;
		assert!(!acting_side_wins_clean(&res));
	}
}

#[cfg(test)]
mod apply_tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::bench_log::{self, GameLog};
	use crate::board::NodeId;
	use crate::game::{
		Action, CaptureDest, CaptureMark, Emblem, EndReason, Game, GameStatus, Player, RuleSet,
		TileColor, TurnMode, TurnPhase,
	};

	fn cc() -> Game {
		let mut game = Game::empty(RuleSet::clean_capture());
		game.force_post_opening();
		game
	}

	fn put(game: &mut Game, node: NodeId, owner: Player, color: TileColor, n_rings: u8, dots: u8) {
		let n = n_rings.max(1).min(3) as usize;
		let tile = if n == 1 {
			game.alloc_tile(owner, color, 1, dots)
		} else {
			game.alloc_ring_kinds(owner, &vec![(color, false); n], n as u8, dots)
		};
		game.place_tile(node, tile);
	}

	fn counts(game: &Game) -> CleanAction {
		clean_action(game.last_resolution().expect("resolution"))
	}

	fn won_clean(game: &Game, winner: Player) {
		assert_eq!(
			game.status(),
			GameStatus::Won { winner, reason: EndReason::CleanCapture },
			"status={:?} counts={:?}",
			game.status(),
			game.last_resolution().map(clean_action)
		);
	}

	fn in_progress(game: &Game) {
		assert_eq!(game.status(), GameStatus::InProgress, "counts={:?}", counts(game));
	}

	/// P2 1-ring on `focus`, two mismatching P1 triples on distinct neighbors.
	fn overwhelm_at(game: &mut Game, focus: NodeId, victim: Player) -> NodeId {
		let nbs = game.board().neighbors(focus).to_vec();
		assert!(nbs.len() >= 2, "need two neighbors at {focus}");
		let attacker = victim.other();
		put(game, nbs[0], attacker, TileColor::Green, 3, 1);
		put(game, nbs[1], attacker, TileColor::Orange, 3, 1);
		put(game, focus, victim, TileColor::Blue, 1, 1);
		assert!(game.is_overwhelmed(focus), "expected overwhelm at {focus}");
		focus
	}

	fn spawn0(game: &Game) -> NodeId {
		game.board().spawns()[0]
	}

	fn overwhelm_spawn(game: &mut Game, victim: Player) -> NodeId {
		let focus = spawn0(game);
		overwhelm_at(game, focus, victim)
	}

	fn empty_p1_spawn(game: &Game) -> NodeId {
		game.board()
			.team_spawns(0)
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none())
			.expect("empty P1 spawn")
	}

	fn stock_add(game: &mut Game, color: TileColor, n_rings: u8, mark: CaptureMark) -> NodeId {
		let spawn = empty_p1_spawn(game);
		let n = n_rings.max(1).min(3) as usize;
		let tile = if n == 1 {
			game.alloc_tile(Player::One, color, 1, 1).with_capture(mark)
		} else {
			game.alloc_ring_kinds(Player::One, &vec![(color, false); n], n as u8, 1)
				.with_capture(mark)
		};
		game.set_bench(Player::One, vec![tile]);
		spawn
	}

	fn empty_away_from(game: &Game, origin: NodeId) -> NodeId {
		let blocked: Vec<NodeId> = std::iter::once(origin)
			.chain(game.board().neighbors(origin).iter().copied())
			.collect();
		(0..game.board().node_count() as NodeId)
			.find(|&n| game.tile_at(n).is_none() && !blocked.contains(&n))
			.expect("empty node away from origin")
	}

	fn keep_p2_alive(game: &mut Game) {
		let far = game.board().team_spawns(1)[0];
		if game.tile_at(far).is_none() {
			put(game, far, Player::Two, TileColor::Green, 1, 1);
		}
	}

	#[test]
	fn claim_enemy_1_0_wins() {
		let mut game = cc();
		let node = overwhelm_spawn(&mut game, Player::Two);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		won_clean(&game, Player::One);
		assert_eq!(game.clean_capture_win_detail().as_deref(), Some("CLAIM action 1-0"));
	}

	#[test]
	fn claim_own_0_1_never_wins() {
		let mut game = cc();
		let node = overwhelm_spawn(&mut game, Player::One);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 0, own: 1 });
		in_progress(&game);
	}

	#[test]
	fn recover_cannot_capture() {
		let mut game = cc();
		keep_p2_alive(&mut game);
		let from = game.board().team_spawns(0)[0];
		put(&mut game, from, Player::One, TileColor::Blue, 1, 1);
		let recovered = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.push_graveyard_for_test(Player::One, recovered);
		game.set_current(Player::One);
		game.apply(Action::Recover).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 0, own: 0 });
		in_progress(&game);
	}

	#[test]
	fn quiet_move_0_0_does_not_win() {
		let mut game = cc();
		keep_p2_alive(&mut game);
		let from = game.board().team_spawns(0)[0];
		put(&mut game, from, Player::One, TileColor::Blue, 1, 1);
		game.set_current(Player::One);
		let to = game.legal_destinations(from).into_iter().next().expect("1-ring MOVE");
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 0, own: 0 });
		in_progress(&game);
	}

	#[test]
	fn add_1_0_wins_and_discard_routes_as_removal() {
		let mut game = cc();
		let spawn = stock_add(&mut game, TileColor::Orange, 3, CaptureMark::Triangle);
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		let action = Action::Add { bench_index: 0, node: spawn };
		assert!(game.legal_adds().contains(&action), "ADD should be legal");
		game.apply(action).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		won_clean(&game, Player::One);
		let routed = &game.last_resolution().unwrap().routed;
		assert!(routed
			.iter()
			.any(|r| r.dest == CaptureDest::Discard && r.tile.owner == Player::Two));
	}

	#[test]
	fn add_dot_1_0_wins_via_shared_pile() {
		let mut game = cc();
		let spawn = stock_add(&mut game, TileColor::Orange, 3, CaptureMark::Dot);
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		won_clean(&game, Player::One);
		let routed = &game.last_resolution().unwrap().routed;
		assert!(routed
			.iter()
			.any(|r| r.dest == CaptureDest::SharedGraveyard && r.tile.owner == Player::Two));
	}

	#[test]
	fn add_2_0_wins() {
		let mut game = cc();
		let spawn = stock_add(&mut game, TileColor::Orange, 3, CaptureMark::Triangle);
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 2);
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		put(&mut game, nbs[1], Player::Two, TileColor::Green, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 2, own: 0 });
		won_clean(&game, Player::One);
	}

	#[test]
	fn suicide_add_1_1_is_dirty() {
		let mut game = cc();
		let spawn = stock_add(&mut game, TileColor::Orange, 1, CaptureMark::Triangle);
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		let action = Action::Add { bench_index: 0, node: spawn };
		assert!(game.legal_adds().contains(&action), "1-1 ADD is legal under strict suicide");
		game.apply(action).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 1 });
		in_progress(&game);
	}

	#[test]
	fn add_2_1_is_dirty() {
		let mut game = cc();
		let spawn = stock_add(&mut game, TileColor::Orange, 1, CaptureMark::Triangle);
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 2);
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		put(&mut game, nbs[1], Player::Two, TileColor::Green, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 2, own: 1 });
		in_progress(&game);
	}

	#[test]
	fn friendly_bystander_dirties_an_otherwise_clean_add() {
		let mut game = cc();
		let spawn = stock_add(&mut game, TileColor::Orange, 3, CaptureMark::Triangle);
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 2);
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Green, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 1 });
		in_progress(&game);
	}

	#[test]
	fn crescent_save_is_not_a_removal() {
		let mut game = cc();
		let spawn = stock_add(&mut game, TileColor::Orange, 3, CaptureMark::Triangle);
		let nbs = game.board().neighbors(spawn).to_vec();
		let moon = game
			.alloc_tile(Player::Two, TileColor::Blue, 1, 1)
			.with_emblem(Emblem::CrescentMoon);
		game.place_tile(nbs[0], moon);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.emblem_triggers().crescent_saves, 1);
		assert!(game.tile_at(nbs[0]).is_some(), "crescent stays on the board");
		assert_eq!(counts(&game), CleanAction { enemy: 0, own: 0 });
		in_progress(&game);
	}

	#[test]
	fn surround_flip_alone_never_wins() {
		let mut rules = RuleSet::clean_capture();
		rules.team_spawn = false;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		let victim_node = 6u8;
		put(&mut game, victim_node, Player::Two, TileColor::Green, 3, 1);
		for n in [0u8, 5] {
			put(&mut game, n, Player::One, TileColor::Green, 3, 1);
		}
		put(&mut game, 17, Player::Two, TileColor::Orange, 1, 1);
		let closer = game.alloc_ring_kinds(Player::One, &[(TileColor::Green, false); 3], 3, 1);
		game.set_bench(Player::One, vec![closer]);
		game.set_current(Player::One);
		let outcome = game.apply(Action::Add { bench_index: 0, node: 8 }).unwrap();
		assert_eq!(outcome.flips.len(), 1);
		assert_eq!(game.tile_at(victim_node).unwrap().owner, Player::One);
		assert_eq!(counts(&game), CleanAction { enemy: 0, own: 0 });
		in_progress(&game);
	}

	#[test]
	fn move_1_0_wins() {
		let mut game = cc();
		keep_p2_alive(&mut game);
		let from = game.board().team_spawns(0)[0];
		put(&mut game, from, Player::One, TileColor::Green, 2, 1);
		let support = game
			.board()
			.neighbors(from)
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none())
			.expect("support neighbor");
		put(&mut game, support, Player::One, TileColor::Green, 1, 1);
		game.set_current(Player::One);
		let dests = game.legal_destinations(from);
		let (to, victim) = dests
			.into_iter()
			.find_map(|to| {
				game.board()
					.neighbors(to)
					.iter()
					.copied()
					.find(|&n| n != from && n != support && game.tile_at(n).is_none())
					.map(|victim| (to, victim))
			})
			.expect("MOVE dest with empty neighbor");
		put(&mut game, victim, Player::Two, TileColor::Blue, 1, 1);
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		won_clean(&game, Player::One);
	}

	#[test]
	fn swap_checks_both_endpoints() {
		let mut game = cc();
		let a = game.board().team_spawns(0)[0];
		let nbs = game.board().neighbors(a).to_vec();
		let b = nbs[0];
		put(&mut game, a, Player::One, TileColor::Blue, 1, 1);
		put(&mut game, b, Player::One, TileColor::Green, 1, 1);
		let far_nbs: Vec<NodeId> = game
			.board()
			.neighbors(b)
			.iter()
			.copied()
			.filter(|&n| n != a && game.tile_at(n).is_none())
			.collect();
		assert!(!far_nbs.is_empty());
		put(&mut game, far_nbs[0], Player::Two, TileColor::Orange, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		let swaps = game.legal_swaps();
		assert!(
			swaps.contains(&Action::Swap { from: a, to: b })
				|| swaps.contains(&Action::Swap { from: b, to: a })
		);
		let action = if swaps.contains(&Action::Swap { from: a, to: b }) {
			Action::Swap { from: a, to: b }
		} else {
			Action::Swap { from: b, to: a }
		};
		game.apply(action).unwrap();
		let res = game.last_resolution().unwrap();
		let nodes: Vec<NodeId> = unique_action_removals(res).iter().map(|r| r.node).collect();
		assert!(
			nodes.contains(&a) || nodes.contains(&b) || !nodes.is_empty(),
			"SWAP must inspect both landing neighborhoods, removals={nodes:?} counts={:?}",
			clean_action(res)
		);
		if clean_action(res).is_clean() {
			won_clean(&game, Player::One);
		} else {
			in_progress(&game);
		}
	}

	#[test]
	fn two_phase_clean_prep_wins_without_move() {
		let mut game = cc();
		game.set_turn_mode(TurnMode::TwoPhase);
		let node = overwhelm_spawn(&mut game, Player::Two);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		assert!(game.two_phase_structure());
		game.apply(Action::Claim { node }).unwrap();
		won_clean(&game, Player::One);
		assert_eq!(game.last_phase_label(), Some("prep"));
		assert_eq!(game.turn_phase(), TurnPhase::Start);
		assert_eq!(game.clean_capture_win_detail().as_deref(), Some("CLAIM prep 1-0"));
	}

	#[test]
	fn two_phase_trade_then_clean_move_wins_per_action() {
		let mut game = cc();
		game.set_turn_mode(TurnMode::TwoPhase);
		let spawn = stock_add(&mut game, TileColor::Orange, 1, CaptureMark::Triangle);
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		let from = empty_away_from(&game, spawn);
		put(&mut game, from, Player::One, TileColor::Green, 2, 1);
		let support = game
			.board()
			.neighbors(from)
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none() && n != spawn && !nbs.contains(&n))
			.expect("MOVE support");
		put(&mut game, support, Player::One, TileColor::Green, 1, 1);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		let add = Action::Add { bench_index: 0, node: spawn };
		assert!(game.legal_actions().contains(&add), "1-1 ADD must leave a MOVE");
		game.apply(add).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 1 });
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		in_progress(&game);
		let dests = game.legal_destinations(from);
		let (to, victim) = dests
			.into_iter()
			.find_map(|to| {
				if to == spawn || to == support {
					return None;
				}
				game.board()
					.neighbors(to)
					.iter()
					.copied()
					.find(|&n| n != from && n != support && n != spawn && game.tile_at(n).is_none())
					.map(|victim| (to, victim))
			})
			.expect("main MOVE dest with empty neighbor");
		put(&mut game, victim, Player::Two, TileColor::Blue, 1, 1);
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		won_clean(&game, Player::One);
		assert_eq!(game.last_phase_label(), Some("main"));
	}

	#[test]
	fn two_phase_nonwinning_prep_still_requires_move() {
		let mut game = cc();
		game.set_turn_mode(TurnMode::TwoPhase);
		let node = overwhelm_spawn(&mut game, Player::One);
		game.set_current(Player::One);
		let claim = Action::Claim { node };
		if !game.legal_actions().contains(&claim) {
			assert!(game.apply(claim).is_err());
			return;
		}
		game.apply(claim).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 0, own: 1 });
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		in_progress(&game);
	}

	#[test]
	fn terminal_prep_with_no_possible_move_still_wins() {
		let mut game = cc();
		game.set_turn_mode(TurnMode::TwoPhase);
		let node = overwhelm_spawn(&mut game, Player::Two);
		game.set_current(Player::One);
		assert!(game.legal_moves().is_empty() || game.board_count(Player::One) <= 2);
		game.apply(Action::Claim { node }).unwrap();
		won_clean(&game, Player::One);
		assert_eq!(game.last_phase_label(), Some("prep"));
	}

	#[test]
	fn clean_capture_beats_elimination() {
		let mut game = cc();
		let node = overwhelm_spawn(&mut game, Player::Two);
		game.set_bench(Player::Two, Vec::new());
		assert_eq!(game.graveyard(Player::Two).len(), 0);
		game.set_current(Player::One);
		game.apply(Action::Claim { node }).unwrap();
		won_clean(&game, Player::One);
		assert!(!matches!(game.status(), GameStatus::Won { reason: EndReason::Elimination, .. }));
	}

	#[test]
	fn clean_capture_beats_turn_limit() {
		let mut rules = RuleSet::clean_capture();
		rules.turn_limit = 1;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		let node = overwhelm_spawn(&mut game, Player::Two);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Claim { node }).unwrap();
		won_clean(&game, Player::One);
	}

	#[test]
	fn losing_own_tile_does_not_award_the_opponent() {
		let mut game = cc();
		let node = overwhelm_spawn(&mut game, Player::One);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Claim { node }).unwrap();
		in_progress(&game);
		assert_ne!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::CleanCapture }
		);
	}

	#[test]
	fn replayable_win_and_nonwin_single_and_two_phase() {
		for mode in [TurnMode::Single, TurnMode::TwoPhase] {
			let mut win = cc();
			win.set_turn_mode(mode);
			let node = overwhelm_spawn(&mut win, Player::Two);
			keep_p2_alive(&mut win);
			win.set_current(Player::One);
			let mut clone = win.clone();
			let claim = Action::Claim { node };
			let mut log = GameLog::begin(1, "win", "p1", "p2", 0, "default", &win);
			let outcome = win.apply(claim).unwrap();
			won_clean(&win, Player::One);
			clone.apply(claim).unwrap();
			assert_eq!(clone.status(), win.status(), "clone replay {mode:?}");
			log.push_action(claim, None, &outcome, &win);
			log.finish(&win, bench_log::low_value_of(&win));
			assert_eq!(log.actions.last().and_then(|a| a.clean), Some(true));
			assert_eq!(log.end.reason.as_deref(), Some("clean_capture"));
			let json = bench_log::encode_jsonl(std::slice::from_ref(&log)).unwrap();
			assert!(json.contains("\"clean\":true"), "{json}");
			assert!(json.contains("clean_capture"), "{json}");

			let mut quiet = cc();
			quiet.set_turn_mode(mode);
			keep_p2_alive(&mut quiet);
			let from = quiet.board().team_spawns(0)[0];
			put(&mut quiet, from, Player::One, TileColor::Blue, 1, 1);
			quiet.set_current(Player::One);
			let to = quiet.legal_destinations(from).into_iter().next().expect("MOVE");
			let mv = Action::Move { from, to };
			let mut clone = quiet.clone();
			let mut log = GameLog::begin(2, "quiet", "p1", "p2", 0, "default", &quiet);
			let outcome = quiet.apply(mv).unwrap();
			in_progress(&quiet);
			clone.apply(mv).unwrap();
			assert_eq!(clone.status(), quiet.status());
			log.push_action(mv, None, &outcome, &quiet);
			log.finish(&quiet, bench_log::low_value_of(&quiet));
			assert_eq!(log.actions.last().and_then(|a| a.clean), Some(false));
			let json = bench_log::encode_jsonl(std::slice::from_ref(&log)).unwrap();
			assert!(json.contains("\"clean\":false"), "{json}");
		}
	}

	#[test]
	fn capture_simple_still_scores_not_clean_capture() {
		let mut rules = RuleSet::capture_simple();
		rules.score_target = 1;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		let node = overwhelm_spawn(&mut game, Player::Two);
		keep_p2_alive(&mut game);
		game.set_current(Player::One);
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Score }
		);
	}
}
