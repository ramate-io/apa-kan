//! Handcrafted deals for Crown Ascent, using the illustrated Grove board.

use super::{PuzzleSpec, TileColor};
use crate::game::CaptureMark;

const PAR: [u32; 3] = [32, 34, 38];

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
		// A short stride for the nearest leaf and a pair of long climbs
		// through the central fork.
		1 => (
			[Orange, Teal, Blue, Green, Maroon, Teal, Green, Blue],
			[
				(&[Teal, Blue], 3, Triangle),
				(&[Green, Orange], 3, Dot),
				(&[Orange], 1, Dot),
				(&[Green, Blue], 2, Triangle),
				(&[Green], 2, Triangle),
				(&[Green, Blue, Maroon], 3, Dot),
				(&[Teal, Blue, Green], 3, Dot),
				(&[Teal, Orange], 2, Dot),
			],
		),
		// Two short strides and six colors leave less choice of which
		// tile to send to the distant leaves.
		2 => (
			[Blue, Green, LavenderPink, Orange, Green, Teal, Blue, Maroon],
			[
				(&[Maroon], 1, Triangle),
				(&[Orange, Maroon], 2, Dot),
				(&[Blue], 1, Dot),
				(&[Teal, Blue], 2, Triangle),
				(&[Green, Maroon], 2, Dot),
				(&[LavenderPink, Blue, Orange], 3, Triangle),
				(&[Blue, Green, Teal], 3, Triangle),
				(&[Maroon, LavenderPink, Blue], 3, Triangle),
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

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::Action;
	use crate::puzzle::{is_crown_win, solve_crown};

	#[test]
	fn first_deal_right_fork_needs_a_wide_enough_bridge() {
		// Both potential bridges show orange and two dots. Only the
		// orange-blue tile has enough rings for teal-orange to pass.
		for (bridge, can_cross) in [(2, false), (6, true)] {
			let mut game = PuzzleSpec::grove().build_game().unwrap();
			game.apply(Action::Add { bench_index: bridge, node: 11 }).unwrap();
			game.apply(Action::Add { bench_index: 1, node: 12 }).unwrap();
			assert_eq!(game.legal_destinations(12).contains(&47), can_cross);
			if can_cross {
				for (from, to) in [(12, 47), (47, 62), (62, 63)] {
					game.apply(Action::Move { from, to }).unwrap();
				}
				assert_eq!(game.crown_progress(), (1, 8));
			}
		}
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
