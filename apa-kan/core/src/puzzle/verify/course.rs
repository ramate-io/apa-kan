//! The scored First Steps course. Each route is replayed and checked against
//! every legal sequence through par by the shared bounded verifier.
use super::*;
use crate::game::{Emblem, RingType};

#[test]
fn first_steps_minima() {
	let cases: &[(&str, usize, &[Action])] = &[
		("petal", 1, &[add(0, 0), mv(0, 2)]),
		("roads", 2, &[add(0, 0), mv(0, 3), add(0, 0), mv(0, 4)]),
		("helping", 1, &[add(0, 0), mv(0, 1), add(0, 0), mv(0, 2)]),
		("company", 8, &[add(0, 0), add(1, 1), mv(0, 3), add(0, 2), mv(1, 4), mv(2, 5)]),
		("narrows", 2, &[add(0, 0), mv(0, 2), mv(2, 4), add(0, 0), mv(0, 1), mv(1, 3)]),
		("morning", 4, &[add(0, 0), mv(0, 2), add(0, 0), mv(0, 1), mv(1, 3)]),
		("moon-pass", 1, &[add(0, 0), mv(0, 1), mv(1, 2), add(0, 0), mv(0, 3)]),
		(
			"trading",
			98,
			&[add(0, 0), add(1, 1), mv(1, 2), swap(2, 0), mv(0, 3), add(0, 1), mv(1, 4)],
		),
		("threads", 2, &[add(1, 0), add(0, 1), mv(1, 2), add(0, 1)]),
		("sisters", 10, &[add(0, 0), add(0, 1), add(0, 2), mv(1, 4), mv(0, 3), mv(2, 5)]),
		("bond", 5, &[add(1, 0), mv(0, 3), add(0, 0), mv(0, 1), mv(1, 2), add(0, 0), mv(0, 6)]),
		("night-garden", 66, &[add(0, 2), add(2, 4), mv(2, 3), add(0, 2), add(0, 1), mv(4, 0)]),
	];
	for &(key, count, route) in cases {
		let wins = verify(key, route);
		assert_eq!(wins.len(), count, "{key}");
		if key == "night-garden" {
			// Orders vary, but the exposed lantern always needs the smaller braid.
			for path in &wins {
				let mut g = game(key);
				for &a in path {
					g.apply(a).unwrap();
				}
				let exposed = g.tile_at(0).unwrap();
				assert_eq!((exposed.n_rings, exposed.braid_ring_count()), (2, 2));
				assert_eq!(g.tile_at(1).unwrap().n_rings, 3);
			}
		}
		if key == "trading" {
			assert!(wins.iter().all(|path| path.iter().any(|a| matches!(a, Action::Swap { .. }))));
		}
	}
}

#[test]
fn roads_require_the_guardian_to_share_the_movers_color() {
	for (index, goal, blocked) in [(0, 3, 4), (1, 4, 3)] {
		let mut g = game("roads");
		g.apply(add(index, 0)).unwrap();
		assert!(g.apply(mv(0, blocked)).is_err());
		assert_eq!(g.legal_destinations(0), [goal]);
		g.apply(mv(0, goal)).unwrap();
	}
}

#[test]
fn company_compares_the_same_two_doubles_next_to_the_guardian() {
	let spec = PuzzleSpec::load("company").unwrap();
	for (helper, beaded) in [(0, true), (1, false)] {
		let mut g = spec.build_game().unwrap();
		g.apply(add(0, 0)).unwrap();
		let tile = g.bench(Player::One)[helper];
		assert_eq!(tile.n_rings, 2);
		for neighbor in [0, 6] {
			assert_eq!(g.edge_score(tile, g.tile_at(neighbor).unwrap()), (0, 1));
		}
		assert!(g.apply(add(helper, 1)).unwrap().removals.is_empty());
		assert_eq!(g.tile_at(1), Some(tile));
		assert_eq!(g.tile_score(1), Some((2, 2)));
		assert_eq!(g.bench(Player::One).len(), 1);
		assert_eq!(g.support_count(0), usize::from(!beaded));
		assert_eq!(g.apply(mv(0, 3)).is_ok(), !beaded);
	}

	// The guardian alone cannot help a double leave the middle.
	let mut g = spec.build_game().unwrap();
	g.apply(add(2, 1)).unwrap();
	assert_eq!(g.support_count(1), 0);
	assert!(!g.legal_moves().contains(&mv(1, 4)));

	// Without the guardian one miss denies support but leaves both tiles in play.
	let mut unguarded = spec;
	unguarded.opponents.clear();
	let mut g = unguarded.build_game().unwrap();
	g.apply(add(0, 0)).unwrap();
	assert!(g.apply(add(0, 1)).unwrap().removals.is_empty());
	assert_eq!(g.tile_score(1), Some((2, 1)));
	assert_eq!(g.support_count(0), 0);
}

#[test]
fn narrows_choose_the_safe_bank_and_finish_before_adding_again() {
	for (index, wrong, safe) in [(0, 1, 2), (1, 2, 1)] {
		let mut g = game("narrows");
		g.apply(add(index, 0)).unwrap();
		let tile = g.tile_at(0).unwrap();
		let loss = g.clone().apply(mv(0, wrong)).unwrap();
		let r = &loss.removals[0];
		assert_eq!((r.tile, r.matches, r.mismatches), (tile, 1, 2));
		g.apply(mv(0, safe)).unwrap();
		assert_eq!(g.tile_score(safe), Some((1, 1)));
		let delayed = g.apply(add(0, 0)).unwrap();
		assert_eq!(delayed.removals[0].tile, tile);
		assert_eq!(g.bench(Player::One), [tile]);
	}
}

#[test]
fn morning_compares_the_same_blue_at_the_same_guardian() {
	for (index, captured) in [(0, true), (1, false)] {
		let mut g = game("morning");
		let tile = g.bench(Player::One)[index];
		g.apply(add(index, 0)).unwrap();
		if captured {
			let mut safe = g.clone();
			safe.apply(mv(0, 2)).unwrap();
			let edge = safe.edge_channels(tile, safe.tile_at(5).unwrap());
			assert_eq!((edge.bead_match, edge.bead_mismatch, edge.normal_match), (0, 0, 1));
			assert_eq!(safe.tile_score(2), Some((2, 0)));
		}
		let outcome = g.apply(mv(0, 1)).unwrap();
		assert_eq!(g.tile_at(1).is_none(), captured);
		if captured {
			let r = &outcome.removals[0];
			assert!(r.bead_needed);
			assert_eq!((r.matches, r.mismatches), (1, 2));
			assert!(g.bench(Player::One).contains(&tile));
		} else {
			assert_eq!(g.edge_score(tile, g.tile_at(4).unwrap()), (0, 1));
			assert!(outcome.removals.is_empty());
		}
	}
}

#[test]
fn only_the_plain_single_can_initiate_the_trade() {
	for (index, allowed) in [(0, false), (1, true)] {
		let mut g = game("trading");
		for action in [add(0, 0), add(index, 1), mv(1, 2)] {
			g.apply(action).unwrap();
		}
		let single = g.tile_at(2).unwrap();
		assert_eq!((single.n_rings, single.dots), (1, 1));
		assert!(g.legal_swap_partners(0).is_empty());
		assert_eq!(g.apply(swap(2, 0)).is_ok(), allowed);
	}
}

#[test]
fn threads_guardians_force_the_braid_without_a_link_goal() {
	let spec = PuzzleSpec::load("threads").unwrap();
	assert_eq!(spec.goal, Goal::Crown);
	assert!(spec.crowns.iter().all(|slot| slot.color.is_none()));
	for (helper, survives) in [(0, true), (1, false)] {
		let mut g = spec.build_game().unwrap();
		g.apply(add(0, 1)).unwrap();
		g.apply(add(helper, 0)).unwrap();
		// Both triples support departure, even with braid pressure.
		assert_eq!(g.support_count(1), 1);
		g.apply(mv(1, 2)).unwrap();
		let triple = g.bench(Player::One)[0];
		assert_eq!(triple.n_rings, 3);
		let score = |node| g.edge_score(triple, g.tile_at(node).unwrap());
		assert_eq!((score(3), score(0)), ((0, 3), (0, 0)));
		assert_eq!(score(2), if survives { (2, 0) } else { (0, 1) });
		let outcome = g.apply(add(0, 1)).unwrap();
		assert_eq!(is_crown_win(g.status()), survives);
		if survives {
			assert!(outcome.removals.is_empty());
			assert_eq!(g.tile_score(1), Some((5, 3)));
			assert_eq!(g.puzzle_progress(), (3, 3));
		} else {
			assert_eq!(outcome.removals.len(), 1);
			let r = &outcome.removals[0];
			assert_eq!((r.tile, r.matches, r.mismatches), (triple, 3, 4));
			assert!(g.tile_at(1).is_none());
			assert_eq!(g.bench(Player::One), [triple]);
			assert_eq!(g.puzzle_progress(), (2, 3));
		}
	}
	// Without the zag guardian the same wrong order wins by occupancy.
	let mut unguarded = spec.clone();
	unguarded.opponents.remove(0);
	let mut g = unguarded.build_game().unwrap();
	for a in [add(0, 1), add(1, 0), mv(1, 2), add(0, 1)] {
		g.apply(a).unwrap();
	}
	assert!(is_crown_win(g.status()));
	assert!(!g.linked(1, 2));
}

#[test]
fn sisters_need_distinct_helpers() {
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
fn moon_pass_compares_two_and_three_hits_from_a_single_neighbor() {
	let mut g = game("moon-pass");
	g.apply(add(0, 0)).unwrap();
	let moon = g.tile_at(0).unwrap();
	for (landing, guardian, hits) in [(1, 4, 2), (5, 6, 3)] {
		let mut branch = g.clone();
		let guard = branch.tile_at(guardian).unwrap();
		assert_eq!(branch.edge_channels(moon, guard).zag_mismatch, hits);
		assert_eq!(branch.occupied_adjacency_count(landing), 2); // origin and guard
		let outcome = branch.apply(mv(0, landing)).unwrap();
		assert_eq!(branch.occupied_adjacency_count(landing), 1);
		assert_eq!(outcome.emblem.crescent_saves, u8::from(hits == 2));
		if hits == 2 {
			assert!(outcome.removals.is_empty());
			assert_eq!(branch.tile_at(landing), Some(moon));
			assert_eq!(branch.tile_score(landing), Some((2, 2)));
			assert!(branch.legal_moves().contains(&mv(landing, 2)));
		} else {
			assert_eq!(outcome.removals.len(), 1);
			assert_eq!(outcome.removals[0].tile, moon);
			assert_eq!((outcome.removals[0].matches, outcome.removals[0].mismatches), (2, 3));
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
	let crowded = g.apply(add(0, 0)).unwrap();
	assert_eq!(crowded.emblem.crescent_saves, 0);
	assert_eq!(crowded.removals[0].matches, 1);
	assert!(g.tile_at(1).is_none());
	let mut plain = PuzzleSpec::load("moon-pass").unwrap();
	plain.hand[0].emblem = Emblem::None;
	assert!(!can_finish(&plain.build_game().unwrap(), plain.par.unwrap()));
}

#[test]
fn guarded_crossing_needs_the_full_braid_and_blue_beside_it() {
	for (helper, survives) in [(1, true), (2, false)] {
		let mut g = game("bond");
		for a in [add(helper, 0), mv(0, 3), add(0, 0)] {
			g.apply(a).unwrap();
		}
		let outcome = g.apply(mv(0, 1)).unwrap();
		assert_eq!(g.tile_at(1).is_some(), survives);
		if survives {
			assert_eq!(g.tile_score(1), Some((4, 4)));
			assert!(g.legal_moves().contains(&mv(1, 2)));
		} else {
			let r = &outcome.removals[0];
			assert_eq!((r.matches, r.mismatches), (4, 5));
		}
	}
	let mut no_blue = PuzzleSpec::load("bond").unwrap();
	no_blue.hand[1].rings[0] = crate::game::TileColor::Orange;
	assert!(!can_finish(&no_blue.build_game().unwrap(), no_blue.par.unwrap()));
	let mut plain = PuzzleSpec::load("bond").unwrap();
	plain.hand[0].ring_type.fill(RingType::Normal);
	assert!(!can_finish(&plain.build_game().unwrap(), plain.par.unwrap()));
}

#[test]
fn night_garden_guardian_forces_the_left_lantern_without_a_link_goal() {
	let mut spec = PuzzleSpec::load("night-garden").unwrap();
	assert_eq!(spec.goal, Goal::Crown);
	assert_eq!(spec.crowns.len(), 4);
	assert!(spec.crowns.iter().all(|slot| slot.color.is_none()));
	let setup = |spec: &PuzzleSpec| {
		let mut g = spec.build_game().unwrap();
		for action in [add(0, 2), add(2, 4), mv(2, 3), add(0, 2), add(0, 1)] {
			assert!(g.apply(action).unwrap().removals.is_empty());
		}
		assert_eq!(g.puzzle_progress(), (3, 4));
		g
	};
	let mut g = setup(&spec);
	let mut miss = g.clone();
	let guard = g.tile_at(5).unwrap();
	let carved = g.tile_at(6).unwrap();
	let triple = g.tile_at(1).unwrap();
	let double = g.tile_at(4).unwrap();
	assert_eq!(g.edge_channels(double, carved).zag_mismatch, 0);
	assert_eq!(g.edge_channels(triple, carved).zag_mismatch, 3);
	assert_eq!(g.edge_channels(double, guard).zag_mismatch, 2);
	assert_eq!(g.edge_channels(triple, guard).zag_mismatch, 3);
	assert!(g.apply(mv(4, 0)).unwrap().removals.is_empty());
	assert_eq!(g.tile_score(0), Some((4, 3)));
	assert_eq!(g.puzzle_progress(), (4, 4));
	assert!(is_crown_win(g.status()));

	let outcome = miss.apply(mv(1, 0)).unwrap();
	assert_eq!(outcome.removals.len(), 1);
	let r = &outcome.removals[0];
	assert_eq!((r.tile, r.matches, r.mismatches), (triple, 5, 6));
	assert!(miss.bench(Player::One).contains(&triple));
	assert!(miss.tile_at(0).is_none());
	assert_eq!(miss.puzzle_progress(), (2, 4));

	// Removing the orange sentry makes the triple safe on the same landing.
	spec.opponents.pop();
	let mut old = setup(&spec);
	assert!(old.apply(mv(1, 0)).unwrap().removals.is_empty());
	old.apply(mv(4, 1)).unwrap();
	assert!(!old.linked(1, 2));
	assert!(is_crown_win(old.status()));
}
