//! Every witness and mistake below goes through the playable solo rules.
use super::*;

#[test]
fn blue_crossing_counts_the_guardian_as_one_step() {
	let route = [add(0, 0), mv(0, 2)];
	assert_eq!(verify("crossing", &route), [route]);
	let mut g = game("crossing");
	g.apply(route[0]).unwrap();
	assert!(g.apply(mv(0, 1)).is_err());
	assert!(g.apply(swap(0, 1)).is_err());
	assert_eq!(g.tile_at(1).unwrap().owner, Player::Two);
	assert_eq!(g.legal_moves(), [route[1]]);

	let mut blocked = PuzzleSpec::load("crossing").unwrap();
	blocked.opponents[0].colors[0] = "orange".into();
	let mut g = blocked.build_game().unwrap();
	assert!(g.apply(route[0]).unwrap().removals.is_empty());
	assert!(!g.destinations(0).contains(&2));
}

#[test]
fn side_by_side_needs_the_friendly_match() {
	let route = [add(0, 0), mv(0, 1), add(0, 0), mv(0, 2)];
	assert_eq!(verify("beside", &route), [route]);
	let mut alone = game("beside");
	alone.apply(add(1, 0)).unwrap();
	let double = alone.tile_at(0).unwrap();
	assert!(alone.destinations(0).contains(&2));
	assert!(!alone.move_is_supported(0, double));
	assert!(!alone.legal_moves().contains(&route[3]));

	let mut pair = game("beside");
	for &a in &route[..3] {
		pair.apply(a).unwrap();
	}
	assert_eq!(pair.tile_at(0), Some(double));
	assert_eq!(pair.edge_score(double, pair.tile_at(1).unwrap()), (1, 0));
	assert!(pair.move_is_supported(0, double));
	assert!(pair.legal_moves().contains(&route[3]));
}

#[test]
fn change_places_needs_a_swap_to_change_sides() {
	let route = [add(0, 0), add(0, 1), mv(1, 2), swap(2, 0), mv(0, 3)];
	let wins = verify("exchange", &route);
	// A two-edge walk from either gold socket can reach only the
	// other gold socket. Only the single can initiate the exchange.
	assert!(wins.iter().all(|r| r.iter().any(|a| matches!(a, Action::Swap { .. }))));
	let mut g = game("exchange");
	g.apply(route[0]).unwrap();
	assert_eq!(g.destinations(0), [1]);
	assert!(g.legal_moves().is_empty());
	for &a in &route[1..3] {
		g.apply(a).unwrap();
	}
	assert_eq!(g.legal_swaps(), [route[3]]);
	g.apply(route[3]).unwrap();
	assert_eq!(g.tile_at(0).unwrap().dots, 1);
	assert_eq!(g.tile_at(2).unwrap().dots, 2);
	assert!(g.legal_swaps().is_empty());
}

#[test]
fn thorn_path_exposed_single_returns_to_hand() {
	let route = [add(0, 0), mv(0, 2), mv(2, 3)];
	assert_eq!(verify("thorn", &route), [route]);
	let mut g = game("thorn");
	let tile = g.bench(Player::One)[0];
	let guard = g.tile_at(4).unwrap();
	assert_eq!(g.edge_channels(tile, guard).zag_mismatch, 2);
	g.apply(route[0]).unwrap();
	let loss = g.apply(mv(0, 1)).unwrap();
	assert_eq!(loss.removals.len(), 1);
	let r = &loss.removals[0];
	assert_eq!((r.tile, r.node, r.matches, r.mismatches), (tile, 1, 1, 2));
	assert_eq!(g.tile_at(4), Some(guard));
	assert_eq!(g.tile_at(1), None);
	assert_eq!(g.bench(Player::One), [tile]);
	for a in route {
		g.apply(a).unwrap();
	}
	assert!(is_puzzle_win(g.status()));
}

#[test]
fn dewdrop_only_the_unmatched_bead_falls() {
	let route = [add(0, 0), mv(0, 2), add(0, 0), mv(0, 1)];
	let wins = verify("dew", &route);
	assert_eq!(wins.len(), 2);
	for path in wins {
		let mut g = game("dew");
		for a in path {
			assert!(g.apply(a).unwrap().removals.is_empty());
		}
		assert_eq!(g.tile_at(2).unwrap().bead_ring_count(), 1);
		assert_eq!(g.tile_at(1).unwrap().bead_ring_count(), 0);
	}
	let mut g = game("dew");
	let bead = g.bench(Player::One)[0];
	let plain = g.bench(Player::One)[1];
	let guard = g.tile_at(3).unwrap();
	let satisfied = g.edge_channels(bead, plain);
	assert_eq!((satisfied.bead_match, satisfied.bead_mismatch, satisfied.normal_match), (0, 0, 1));
	assert_eq!(g.edge_score(plain, guard), (0, 1));
	assert_eq!(g.edge_score(bead, guard), (0, 2));
	g.apply(add(0, 0)).unwrap();
	let loss = g.apply(mv(0, 1)).unwrap();
	assert_eq!(loss.removals.len(), 1);
	let r = &loss.removals[0];
	assert!(r.bead_needed && r.tile == bead);
	assert_eq!((r.matches, r.mismatches), (1, 2));
	assert_eq!(g.tile_at(3), Some(guard));
	assert_eq!(g.bench(Player::One), [plain, bead]);
	// Remove only the guardian's bead. A plain miss alone ties the single.
	let mut control = PuzzleSpec::load("dew").unwrap();
	control.opponents[0].beads.clear();
	let mut g = control.build_game().unwrap();
	g.apply(add(0, 0)).unwrap();
	assert!(g.apply(mv(0, 1)).unwrap().removals.is_empty());
	assert_eq!(g.tile_score(1), Some((1, 1)));
}

#[test]
fn woven_bridge_requires_both_braid_colors() {
	let route = [add(0, 0), mv(0, 1), add(0, 0), mv(0, 2), add(0, 0)];
	let wins = verify("weave", &route);
	assert_eq!(wins.len(), 2);
	for path in wins {
		let mut g = game("weave");
		for a in path {
			g.apply(a).unwrap();
		}
		let center = g.tile_at(0).unwrap();
		let end = [1, 2]
			.into_iter()
			.find(|&n| g.tile_at(n).unwrap().braid_ring_count() > 0)
			.unwrap();
		let ch = g.edge_channels(center, g.tile_at(end).unwrap());
		assert_eq!((ch.braid_match, ch.normal_match), (2, 1));
		for n in [1, 2] {
			assert!(g.linked(0, n) && g.linked(n, 0));
			assert_eq!(
				g.edge_score(center, g.tile_at(n).unwrap()),
				(if n == end { 2 } else { 1 }, 0)
			);
		}
	}
	// Keep the pink strand and change only one of the two braid
	// colors. The failed braid cancels the plain blue match.
	let mut partial = PuzzleSpec::load("weave").unwrap();
	partial.hand[2].rings[2] = TileColor::Orange;
	let mut g = partial.build_game().unwrap();
	assert!(!can_finish(&g, partial.par.unwrap()));
	for a in route {
		assert!(g.apply(a).unwrap().removals.is_empty());
	}
	assert!(g.linked(0, 1));
	assert_eq!(g.edge_score(g.tile_at(0).unwrap(), g.tile_at(2).unwrap()), (0, 0));
	assert!(!g.linked(0, 2));
	assert!(!is_puzzle_win(g.status()));
}
