//! Small positions with exhaustive legal-reply checks, independent of move ordering.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::game::{Action::*, EndReason, GameStatus, Player::*, TileColor::*};
use crate::Family;
use rand::{rngs::StdRng, SeedableRng};

pub(super) fn fixture(p1: &[u8], p2: &[u8]) -> Game {
	let mut game = Game::empty(RuleSet::pattern_maker());
	game.force_post_opening();
	for (player, nodes) in [(One, p1), (Two, p2)] {
		for &node in nodes {
			let tile = game.alloc_tile(player, Green, 1, 1);
			game.place_tile(node, tile);
		}
	}
	game.set_current(One);
	game.refresh_pattern_from_board();
	game.set_current(Two);
	game
}

fn choose_seeded(game: &Game) -> (Action, u64, u8, i32) {
	let mut rng = StdRng::seed_from_u64(80300);
	let mut bot = Searcher::with_config(SearchConfig::exactplay());
	let limit = SearchLimit::work(LIGHT_NODES_PER_MOVE, LIGHT_ITERS_PER_MOVE);
	let action = bot.choose_with(game, Actor::Minimax, &mut rng, limit);
	let stats = bot.stats();
	assert!(game.legal_actions().contains(&action));
	assert!(stats.nodes <= LIGHT_NODES_PER_MOVE && stats.depth > 0);
	(action, stats.nodes, stats.depth, stats.score)
}

/// Compare every successor with the public engine. Search uses clone and
/// drop for undo, including all opening, return, Hold and repetition state.
fn replies(game: &Game) -> Vec<(Action, Game)> {
	let key = search_hash(game);
	let before = game.position_history().to_vec();
	let moves = legal_search_moves(game);
	let legal = game.legal_actions();
	for &a in &legal {
		assert!(moves.contains(&SearchMove::from_action(game, a).unwrap()));
	}
	let mut result = Vec::new();
	for mv in moves {
		let action = mv.to_action(game).unwrap();
		assert!(legal.contains(&action));
		let mut full = game.clone();
		full.apply(action).unwrap();
		let mut fast = game.clone();
		apply_move(&mut fast, mv).unwrap();
		assert_eq!(full.status(), fast.status());
		assert_eq!(full.pattern_report(), fast.pattern_report());
		assert_eq!(full.pattern_hold(), fast.pattern_hold());
		assert_eq!(full.position_history(), fast.position_history());
		assert_eq!(search_hash(&full), search_hash(&fast));
		result.push((action, full));
	}
	assert_eq!(key, search_hash(game));
	assert_eq!(before, game.position_history());
	assert!(!result.is_empty());
	result
}

fn breaks(game: &Game) -> Vec<Action> {
	let hold = game.pattern_hold().unwrap();
	let mut result = Vec::new();
	for (action, child) in replies(game) {
		let surviving = hold.surviving(child.pattern_occupancy(hold.player));
		let win = GameStatus::Won { winner: hold.player, reason: EndReason::PatternHold };
		assert_eq!(child.status() == win, !surviving.is_empty());
		if surviving.is_empty() {
			result.push(action);
		}
	}
	assert_eq!(game.pattern_hold_break_actions(), result);
	result
}

#[test]
fn only_one_swap_breaks_all_claims() {
	let g = fixture(&[0, 1, 3, 6, 9], &[2]);
	assert!(g.pattern_hold().unwrap().masks.len() >= 3);
	let save = Swap { from: 2, to: 3 };
	assert_eq!(breaks(&g), vec![save]);
	let pick = choose_seeded(&g);
	assert_eq!(pick.0, save);
	assert_eq!(pick, choose_seeded(&g));
}

#[test]
fn same_board_with_different_pending_masks_has_different_future() {
	let mut wheel = fixture(&[1, 3, 6, 9], &[2]);
	let center = wheel.alloc_tile(One, Green, 1, 1);
	wheel.place_tile(0, center);
	let mut all = wheel.clone();
	all.set_current(One);
	all.refresh_pattern_from_board();
	all.set_current(Two);
	assert!(all.tiles().eq(wheel.tiles()));
	assert_eq!(all.current_player(), wheel.current_player());
	assert_ne!(all.repetition_hash(), wheel.repetition_hash());
	assert_ne!(search_hash(&all), search_hash(&wheel));
	let partial = Swap { from: 2, to: 1 };
	assert!(breaks(&wheel).contains(&partial));
	assert!(!breaks(&all).contains(&partial));
}

#[test]
fn outside_removal_and_surround_are_legal_breaks() {
	let mut g = fixture(&[1, 3, 6, 9], &[]);
	let attacker = g.alloc_ring_kinds(Two, &[(Green, true)], 1, 1);
	g.place_tile(13, attacker);
	let save = Move { from: 13, to: 11 };
	assert_eq!(breaks(&g), vec![save]);
	assert_eq!(choose_seeded(&g).0, save);
	let out = g.apply(save).unwrap();
	assert!(out.removals.iter().any(|r| r.node == 9));

	let mut g = fixture(&[1, 3, 6, 9], &[0, 8, 13]);
	assert!(breaks(&g).contains(&save));
	let out = g.apply(save).unwrap();
	assert!(out.flips.iter().any(|f| f.node == 9));
}

#[test]
fn unbreakable_wheel_beats_counter_fan() {
	let mut g = fixture(&[1, 3, 6, 9], &[12, 16, 18, 21]);
	assert!(breaks(&g).is_empty());
	assert_eq!(terminal_score(&g, Two), None);
	assert!(choose_seeded(&g).3 < -WIN / 2);
	g.apply(Move { from: 21, to: 0 }).unwrap();
	assert!(g.pattern_complete_masks(Two).iter().any(|m| m.family == Family::Fan));
	assert_eq!(g.status(), GameStatus::Won { winner: One, reason: EndReason::PatternHold });
}

#[test]
fn a_blocked_wheel_can_switch_to_fan() {
	let mut g = fixture(&[1, 3, 6, 9], &[0]);
	assert_eq!(g.pattern_hold().unwrap().masks[0].family, Family::Wheel);
	let block = Swap { from: 0, to: 1 };
	assert!(breaks(&g).contains(&block));
	g.apply(block).unwrap();
	assert_eq!(g.pattern_hold(), None);
	let fan = Swap { from: 0, to: 3 };
	assert!(g
		.pattern_legal_finishes()
		.iter()
		.any(|&(a, m)| a == fan && m.family == Family::Fan));
	g.apply(fan).unwrap();
	assert!(breaks(&g).is_empty());
}

#[test]
fn threats_use_own_home_and_resolved_landings() {
	for (sites, missing, eligible) in [([1, 3, 9], 6, One), ([12, 16, 21], 18, Two)] {
		for player in [One, Two] {
			let g = if player == One { fixture(&sites, &[]) } else { fixture(&[], &sites) };
			assert_eq!(
				g.pattern_threats(player)
					.iter()
					.any(|t| t.mask.family == Family::Wheel && t.missing == missing),
				player == eligible
			);
		}
	}
	let mut g = fixture(&[2, 3, 6, 9], &[16]);
	let enemy = g.alloc_ring_kinds(Two, &[(Green, true)], 1, 1);
	g.place_tile(23, enemy);
	g.set_current(One);
	let landing = Move { from: 2, to: 1 };
	assert!(g
		.pattern_threats(One)
		.iter()
		.any(|t| t.mask.family == Family::Wheel && t.missing == 1));
	assert!(g.pattern_legal_finishes().iter().all(|&(a, _)| a != landing));
	let (_, child) = replies(&g).into_iter().find(|(a, _)| *a == landing).unwrap();
	assert_eq!(child.tile_at(1), None);
	assert_eq!(child.pattern_hold(), None);
}

#[test]
fn exactplay_matches_the_developed_work_budget_baseline() {
	// Seeded Developed C reference values before removing the legacy search.
	// Scores are from the side to move, while the static eval uses P1.
	let save = Swap { from: 2, to: 3 };
	let doomed = Move { from: 12, to: 0 };
	for (game, eval, minimax, mcts, depth, nodes, score) in [
		(fixture(&[0, 1, 3, 6, 9], &[2]), 4720, save, save, 3, 2000, -49998),
		(fixture(&[1, 3, 6, 9], &[12, 16, 18, 21]), 2400, doomed, doomed, 16, 192, -49999),
		(
			fixture(&[1, 3, 7], &[2, 6, 12]),
			94,
			Move { from: 2, to: 4 },
			Swap { from: 2, to: 1 },
			3,
			2000,
			-130,
		),
		(
			Game::new(RuleSet::pattern_maker(), 11),
			0,
			Add { bench_index: 6, node: 17 },
			Add { bench_index: 0, node: 17 },
			2,
			2000,
			0,
		),
	] {
		assert_eq!(evaluate(&game, One, 0), eval);
		for (actor, expected) in [(Actor::Minimax, minimax), (Actor::Mcts, mcts)] {
			let mut rng = StdRng::seed_from_u64(80300);
			let mut bot = Searcher::with_config(SearchConfig::exactplay());
			let pick = bot.choose_with(&game, actor, &mut rng, SearchLimit::work(2000, 32));
			assert_eq!(pick, expected, "{actor:?}");
			let stats = bot.stats();
			if actor == Actor::Minimax {
				assert_eq!((stats.depth, stats.nodes, stats.score), (depth, nodes, score));
			} else {
				assert_eq!(stats.iterations, 32);
			}
		}
	}
}
