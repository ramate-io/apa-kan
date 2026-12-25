//! Handcrafted deals for Crown Ascent, using the illustrated Grove board.

use super::{PuzzleSpec, TileColor};
use crate::game::CaptureMark;

const PAR: [u32; 3] = [32, 36, 39];

pub const DEALS: usize = PAR.len();

/// Counts both placements and moves. The player can keep climbing past par.
pub fn par(index: usize) -> u32 {
	PAR[index % DEALS]
}

/// The first deal lives in grove.toml. Later deals change both the available
/// strides and their targets. The leaf order follows the crown left to right.
pub fn deal(spec: &PuzzleSpec, index: usize) -> PuzzleSpec {
	use CaptureMark::{Dot, Triangle};
	use TileColor::{Blue, Green, LavenderPink, Maroon, Orange, Teal};

	let mut result = spec.clone();
	result.par = Some(par(index));
	let (leaves, hand): (_, [(&[TileColor], u8, CaptureMark); 8]) = match index % DEALS {
		1 => (
			[Orange, Teal, Blue, Green, Maroon, Teal, Green, Blue],
			[
				(&[Teal, Blue, Maroon], 3, Triangle),
				(&[Green], 3, Dot),
				(&[Orange, Teal], 3, Triangle),
				(&[Green], 1, Dot),
				(&[Maroon], 3, Triangle),
				(&[Blue], 1, Dot),
				(&[Teal], 3, Triangle),
				(&[Blue], 3, Dot),
			],
		),
		2 => (
			[Blue, LavenderPink, LavenderPink, Orange, Green, Teal, Blue, Maroon],
			[
				(&[Maroon], 3, Triangle),
				(&[Orange], 3, Dot),
				(&[Blue], 3, Triangle),
				(&[Teal, Maroon], 2, Dot),
				(&[Green], 1, Triangle),
				(&[LavenderPink], 2, Dot),
				(&[Blue, Maroon, Teal], 3, Triangle),
				(&[LavenderPink], 2, Dot),
			],
		),
		_ => return result,
	};

	for (slot, color) in result.crowns.iter_mut().zip(leaves) {
		slot.color = Some(color);
	}
	for (tile, (rings, dots, capture)) in result.hand.iter_mut().zip(hand) {
		tile.rings = [rings[0]; 3];
		tile.rings[..rings.len()].copy_from_slice(rings);
		tile.n_rings = rings.len() as u8;
		tile.weight = tile.n_rings;
		tile.dots = dots;
		tile.capture = capture;
	}
	result
}

/// Preferred stops per tile, in hand order. The solver still has to find
/// an interleaving that supplies support at every origin and keeps shared
/// corridors clear. A route is only accepted after the actual engine wins.
fn climbs(index: usize) -> [&'static [u8]; 8] {
	match index {
		0 => [
			&[0, 3, 39, 59],
			&[10, 48, 63],
			&[5, 23, 21, 43, 54, 55],
			&[0, 3, 28, 56],
			&[5, 44, 51],
			&[6, 46, 53],
			&[11, 34, 36, 60, 61],
			&[11, 49, 39, 58],
		],
		1 => [
			&[10, 47, 37, 59],
			&[10, 32, 28, 56],
			&[0, 44, 51],
			&[10, 34, 33, 36, 37, 60, 69, 61],
			&[11, 49, 39, 58],
			&[11, 47, 48, 62, 70, 63],
			&[6, 46, 53],
			&[11, 32, 28, 55],
		],
		_ => [
			&[10, 48, 63],
			&[0, 3, 28, 56],
			&[0, 44, 51],
			&[0, 34, 36, 38, 59],
			&[10, 34, 33, 36, 37, 38, 39, 57, 67, 58],
			&[11, 34, 32, 43, 54, 55],
			&[10, 47, 37, 61],
			&[6, 45, 52, 53],
		],
	}
}

pub(super) fn coordinated_ascent(game: &super::Game) -> Option<Vec<super::Action>> {
	use super::{Action, Game, HashSet, Player::One};
	if game.board_count(One) != 0
		|| game.bench(One).len() != 8
		|| game.board().name() != "Crown Ascent"
	{
		return None;
	}
	// Every route is simple and there are no swaps or captures. The eight
	// cursors determine occupancy and the bench, and an origin never recurs.
	fn schedule(
		g: &Game,
		routes: &[&[u8]; 8],
		rings: &[u8; 8],
		at: [usize; 8],
		seen: &mut HashSet<[usize; 8]>,
		plan: &mut Vec<Action>,
	) -> bool {
		if super::is_crown_win(g.status()) {
			return true;
		}
		if !seen.insert(at) {
			return false;
		}
		// Bring in support before moving an existing helper away. Prefer
		// continuing an active climb when two candidates tie.
		let mut order = [0, 1, 2, 3, 4, 5, 6, 7];
		order.sort_by_key(|&i| {
			let from = at[i].checked_sub(1).map(|n| routes[i][n]);
			let to = routes[i].get(at[i]);
			let mut priority = match (from, rings[i]) {
				(_, 1) => 0,
				(None, _) => 1,
				(_, n) => i32::from(n),
			};
			for (site, tile) in g.tiles() {
				if tile.n_rings == 1 || g.is_crown_node(site) {
					continue;
				}
				let adjacent = g.board().neighbors(site);
				if to.is_some_and(|n| adjacent.contains(n)) {
					priority += i32::from(tile.n_rings) + 1;
				} else if from.is_some_and(|n| adjacent.contains(&n)) {
					priority -= 1;
				}
			}
			(-priority, from.is_none())
		});
		for i in order {
			let Some(&node) = routes[i].get(at[i]) else { continue };
			if g.tile_at(node).is_some() {
				continue;
			}
			let action = if at[i] == 0 {
				Action::Add { bench_index: at[..i].iter().filter(|&&n| n == 0).count(), node }
			} else {
				Action::Move { from: routes[i][at[i] - 1], to: node }
			};
			let mut next = g.clone();
			if next.apply(action).is_err() {
				continue;
			}
			let mut cursor = at;
			cursor[i] += 1;
			plan.push(action);
			if schedule(&next, routes, rings, cursor, seen, plan) {
				return true;
			}
			plan.pop();
		}
		false
	}
	let hand = game.bench(One);
	let index = (0..DEALS).find(|&i| {
		let spec = deal(PuzzleSpec::grove(), i);
		game.crown_slots() == spec.crowns
			&& game.board().spawns() == spec.board.spawns.open
			&& hand.iter().zip(&spec.hand).all(|(tile, expected)| {
				tile.ring_colors() == expected.ring_colors() && tile.dots == expected.dots
			})
	})?;
	let routes = climbs(index);
	let rings = std::array::from_fn(|i| hand[i].n_rings);
	let mut plan = vec![];
	schedule(game, &routes, &rings, [0; 8], &mut HashSet::new(), &mut plan).then_some(plan)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::Action;
	use crate::puzzle::{is_crown_win, solve_crown};

	#[test]
	fn triple_ring_climb_needs_two_distinct_helpers() -> Result<(), String> {
		let mut game = PuzzleSpec::grove().build_game()?;
		game.apply(Action::Add { bench_index: 4, node: 5 })?;
		let climb = Action::Move { from: 5, to: 44 };
		for (n, node) in [(0, 0), (1, 6)] {
			assert_eq!(game.support_count(5), n);
			assert!(!game.legal_actions().contains(&climb));
			assert!(game.apply(climb).is_err());
			game.apply(Action::Add { bench_index: 0, node })?;
		}
		assert!(game.legal_actions().contains(&climb));
		game.apply(climb)?;
		assert_eq!(game.support_count(44), 1);
		assert!(game.legal_destinations(44).is_empty());
		Ok(())
	}

	#[test]
	fn crown_deals_are_solvable_at_par() {
		let grove = PuzzleSpec::grove();
		assert_eq!(&deal(grove, 0), grove);
		assert_eq!(&deal(grove, DEALS), grove);
		for index in 0..DEALS {
			let spec = deal(grove, index);
			assert!(spec.opponents.is_empty());
			for count in 1..=3 {
				assert!(spec.hand.iter().any(|t| t.n_rings == count));
			}
			assert!(spec.crowns.iter().all(|slot| slot.color.is_some()));
			let mut game = spec.build_game().unwrap();
			let plan = solve_crown(&game).expect("deal should be solvable");
			assert_eq!(plan.len() as u32, par(index), "deal {}", index + 1);
			for &action in &plan {
				game.apply(action).expect("every action must be legal");
			}
			assert!(is_crown_win(game.status()));
			assert_eq!(game.crown_progress(), (8, 8));
		}
	}
}

#[cfg(test)]
mod movement {
	use super::PuzzleSpec;
	use crate::game::{Action, Player::One};

	#[test]
	fn swapped_tiles_cannot_return_in_either_direction_for_two_actions() -> Result<(), String> {
		let mut g = PuzzleSpec::grove().build_game()?;
		let t = g.bench(One).to_vec();
		g.apply(Action::Add { bench_index: 0, node: 0 })?;
		g.apply(Action::Add { bench_index: 0, node: 5 })?;
		let swap = Action::Swap { from: 0, to: 5 };
		assert!(!g.legal_swaps().contains(&Action::Swap { from: 5, to: 0 }));
		g.apply(swap)?;
		let back = Action::Swap { from: 5, to: 0 };
		for node in [10, 11] {
			assert!(g.no_return_blocks(t[0].id, 0));
			assert!(g.no_return_blocks(t[1].id, 5));
			assert!(!g.legal_swaps().contains(&back));
			assert!(g.apply(back).is_err());
			g.apply(Action::Add { bench_index: 0, node })?;
		}
		assert!(!g.no_return_blocks(t[0].id, 0));
		assert!(!g.no_return_blocks(t[1].id, 5));
		assert!(g.legal_swaps().contains(&back));
		g.apply(back)?;
		Ok(())
	}
	#[test]
	fn move_cannot_retrace_its_origin_until_two_other_actions() -> Result<(), String> {
		let mut g = PuzzleSpec::grove().build_game()?;
		g.apply(Action::Add { bench_index: 0, node: 0 })?;
		g.apply(Action::Move { from: 0, to: 3 })?;
		let back = Action::Move { from: 3, to: 0 };
		for node in [10, 11] {
			assert!(g.destinations(3).contains(&0));
			assert!(!g.legal_destinations(3).contains(&0));
			assert!(g.apply(back).is_err());
			g.apply(Action::Add { bench_index: 0, node })?;
		}
		g.apply(back)?;
		Ok(())
	}
}
