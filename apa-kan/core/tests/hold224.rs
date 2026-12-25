//! Test an exact-site replacement, and the same reply with one neighbor removed.
use apa_kan_core::game::study::Cell;
use apa_kan_core::game::{
	Action, EndReason, Game, GameStatus, Player::*, RingType::*, TileColor::*,
};
fn pending(pressure: bool, cell: Cell) -> Game {
	let mut g = Game::empty(Default::default());
	g.study(cell);
	g.force_post_opening();
	let mut sites = vec![1, 3, 6, 9];
	sites.extend_from_slice(g.board().neighbors(9));
	sites.sort();
	sites.dedup();
	for n in sites {
		if n == 0 {
			continue;
		}
		let t = if pressure && n == 9 {
			g.alloc_typed_rings(One, &[(Green, Zag)], 1, 1)
		} else {
			g.alloc_tile(One, Green, 1, 1)
		};
		g.place_tile(n, t);
	}
	let t = g.alloc_tile(Two, Blue, 1, 1);
	g.place_tile(0, t);
	for player in [One, Two] {
		let t = g.alloc_tile(player, Blue, 1, 1);
		g.set_bench(player, vec![t]);
	}
	let a = if cell.removals() {
		let t = g.alloc_tile(Two, Blue, 1, 1);
		g.push_graveyard_for_test(One, t);
		g.apply(Action::Recover).unwrap()
	} else {
		g.apply(Action::Add { bench_index: 0, node: 19 }).unwrap()
	};
	assert!(a.removals.is_empty() && a.flips.is_empty());
	assert!(g.pattern_hold().unwrap().masks.iter().any(|m| m.nodes() == [1, 3, 6, 9]));
	g
}
#[test]
fn replacing_a_site_really_can_preserve_the_held_wheel() {
	for pressure in [false, true] {
		let mut g = pending(pressure, Cell::C);
		let id = g.tile_at(0).unwrap().id;
		let action = Action::Swap { from: 0, to: 9 };
		let h = g.half_position(action).unwrap();
		assert!(h.surrounded_nodes().contains(&9));
		assert!(h
			.board()
			.neighbors(9)
			.iter()
			.all(|&n| h.edge_score(h.tile_at(9).unwrap(), h.tile_at(n).unwrap()) == (0, 0)));
		let before = h.collect_captures_for(action);
		assert_eq!(before.iter().any(|r| r.node == 0), pressure);
		let r = g.apply(action).unwrap();
		assert_eq!(g.tile_at(9).unwrap().id, id);
		assert_eq!(g.tile_at(9).unwrap().owner, if pressure { Two } else { One });
		assert_eq!(r.flips.iter().any(|f| f.node == 9), !pressure);
		assert_eq!(
			g.status() == GameStatus::Won { winner: One, reason: EndReason::PatternHold },
			!pressure
		);
	}
}
#[test]
fn removing_the_neighbor_denies_the_surround_only_with_pressure_enabled() {
	for cell in [Cell::C, Cell::Remove, Cell::Flip, Cell::Neither] {
		for pressure in [false, true] {
			let mut g = pending(pressure, cell);
			let action = Action::Swap { from: 0, to: 9 };
			let flipped = cell.flips() && !(pressure && cell.removals());
			assert_eq!(g.pattern_hold_break_actions().contains(&action), !flipped);
			let decision = g.audit(action).unwrap();
			assert_eq!(decision["swap"]["intact"], true);
			assert_eq!(decision["swap"]["flipped"], flipped);
			g.apply(action).unwrap();
			assert_eq!(
				g.status() == GameStatus::Won { winner: One, reason: EndReason::PatternHold },
				flipped
			);
		}
	}
}
