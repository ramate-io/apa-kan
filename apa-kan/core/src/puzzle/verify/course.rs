//! The scored First Steps course. Each route is replayed and checked against
//! every legal sequence through par by the shared bounded verifier.
use super::*;
use crate::game::{Emblem, RingType};

#[test]
fn first_steps_minima() {
	let cases: &[(&str, usize, &[Action])] = &[
		("petal", 1, &[add(0, 0), mv(0, 2)]),
		("roads", 2, &[add(0, 0), mv(0, 1), add(0, 0), mv(0, 2)]),
		("helping", 1, &[add(0, 0), mv(0, 1), add(0, 0), mv(0, 2)]),
		("company", 3, &[add(0, 0), mv(0, 3), add(0, 0), mv(0, 2), add(0, 0), mv(0, 4)]),
		("narrows", 8, &[add(0, 0), mv(0, 2), add(0, 0), mv(0, 1), mv(1, 3), mv(2, 4)]),
		("morning", 8, &[add(0, 0), mv(0, 2), add(0, 0), mv(0, 1), mv(1, 3), mv(2, 4)]),
		("moon-pass", 1, &[add(0, 0), mv(0, 1), mv(1, 2), add(0, 0), mv(0, 3)]),
		("trading", 3, &[add(0, 0), add(0, 1), mv(1, 2), swap(2, 0), mv(0, 3)]),
		("threads", 4, &[add(0, 0), add(0, 1), mv(1, 2), add(0, 1)]),
		("sisters", 10, &[add(0, 0), add(0, 1), add(0, 2), mv(1, 4), mv(0, 3), mv(2, 5)]),
		("bond", 5, &[add(1, 0), mv(0, 3), add(0, 0), mv(0, 1), add(0, 0), mv(0, 6), mv(1, 2)]),
		("night-garden", 14, &[add(0, 2), add(2, 4), mv(2, 3), add(0, 2), add(0, 1), mv(4, 0)]),
	];
	for &(key, count, route) in cases {
		assert_eq!(verify(key, route).len(), count, "{key}");
	}
}

#[test]
fn neutral_support_and_distinct_helpers() {
	let mut g = game("company");
	for a in [add(0, 0), mv(0, 3), add(1, 0)] {
		g.apply(a).unwrap();
	}
	assert_eq!(g.edge_score(g.tile_at(0).unwrap(), g.tile_at(3).unwrap()), (0, 0));
	assert!(g.legal_moves().contains(&mv(0, 4)));

	let mut g = game("sisters");
	g.apply(add(0, 0)).unwrap();
	g.apply(add(0, 1)).unwrap();
	assert_eq!(g.edge_score(g.tile_at(0).unwrap(), g.tile_at(1).unwrap()), (2, 0));
	assert_eq!(g.support_count(0), 1);
	assert!(!g.legal_moves().contains(&mv(0, 3)));
	g.apply(add(0, 2)).unwrap();
	assert!(g.legal_moves().contains(&mv(0, 3)));
}

#[test]
fn moon_pass_compares_one_and_two_hits_from_a_single_neighbor() {
	let mut g = game("moon-pass");
	g.apply(add(0, 0)).unwrap();
	let moon = g.tile_at(0).unwrap();
	for (landing, guardian, hits) in [(1, 4, 1), (5, 6, 2)] {
		let mut branch = g.clone();
		let guard = branch.tile_at(guardian).unwrap();
		assert_eq!(branch.edge_channels(moon, guard).zag_mismatch, hits);
		assert_eq!(branch.occupied_adjacency_count(landing), 2); // origin and guard
		let outcome = branch.apply(mv(0, landing)).unwrap();
		assert_eq!(branch.occupied_adjacency_count(landing), 1);
		assert_eq!(outcome.emblem.crescent_saves, u8::from(hits == 1));
		if hits == 1 {
			assert!(outcome.removals.is_empty());
			assert_eq!(branch.tile_at(landing), Some(moon));
			assert!(branch.legal_moves().contains(&mv(landing, 2)));
		} else {
			assert_eq!(outcome.removals.len(), 1);
			assert_eq!(outcome.removals[0].tile, moon);
			assert_eq!(outcome.removals[0].mismatches, 2);
			assert!(branch.tile_at(landing).is_none());
			assert!(branch.bench(Player::One).contains(&moon));
		}
	}
}

#[test]
fn moon_pass_needs_the_crescent_and_an_empty_flank() {
	let mut g = game("moon-pass");
	g.apply(add(0, 0)).unwrap();
	assert_eq!(g.apply(mv(0, 1)).unwrap().emblem.crescent_saves, 1);
	assert_eq!(g.apply(add(0, 0)).unwrap().removals.len(), 1);
	assert!(g.tile_at(1).is_none());
	let mut plain = PuzzleSpec::load("moon-pass").unwrap();
	plain.hand[0].emblem = Emblem::None;
	assert!(!can_finish(&plain.build_game().unwrap(), plain.par.unwrap()));
}

fn can_finish(g: &Game, remaining: u32) -> bool {
	is_puzzle_win(g.status())
		|| (remaining > 0 && successors(g).any(|(_, next)| can_finish(&next, remaining - 1)))
}

#[test]
fn guarded_crossing_needs_the_full_braid_and_blue_beside_it() {
	for (helper, survives) in [(1, true), (2, false)] {
		let mut g = game("bond");
		for a in [add(helper, 0), mv(0, 3), add(0, 0), mv(0, 1)] {
			g.apply(a).unwrap();
		}
		assert_eq!(g.tile_at(1).is_some(), survives);
		if survives {
			assert_eq!(g.tile_score(1), Some((3, 2)));
		}
	}
	let mut plain = PuzzleSpec::load("bond").unwrap();
	plain.hand[0].ring_type.fill(RingType::Normal);
	assert!(!can_finish(&plain.build_game().unwrap(), plain.par.unwrap()));
}
