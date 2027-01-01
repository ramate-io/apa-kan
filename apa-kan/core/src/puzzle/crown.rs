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

/// (Original hand slot, destination) for each action. Index by the original
/// slot so a climb stays identifiable as the hand compacts. The three schedules
/// attain the geometric bounds without a search on the client.
#[rustfmt::skip]
const ASCENTS: [&[(usize, u8)]; DEALS] = [
	&[
		(1, 10), (0, 0), (6, 11), (6, 34), (7, 11), (4, 5), (5, 6), (4, 44),
		(0, 3), (3, 0), (0, 39), (0, 59), (3, 3), (3, 28), (3, 56), (2, 5),
		(2, 23), (4, 51), (2, 21), (2, 43), (2, 54), (2, 55), (5, 46), (5, 53),
		(7, 49), (1, 48), (1, 63), (6, 36), (6, 60), (6, 61), (7, 39), (7, 58),
	],
	&[
		(0, 10), (2, 0), (4, 11), (4, 49), (5, 11), (5, 47), (7, 11), (5, 48),
		(0, 47), (0, 37), (5, 62), (5, 70), (5, 63), (7, 32), (1, 10), (2, 44),
		(6, 6), (2, 51), (6, 46), (6, 53), (7, 28), (1, 32), (7, 55), (1, 28),
		(1, 56), (3, 10), (3, 34), (3, 33), (3, 36), (0, 59), (3, 37), (3, 60),
		(3, 69), (3, 61), (4, 39), (4, 58),
	],
	&[
		(3, 10), (4, 11), (4, 47), (4, 33), (0, 12), (2, 0), (3, 47), (6, 10),
		(3, 49), (4, 36), (4, 37), (4, 38), (0, 48), (5, 11), (6, 47), (6, 37),
		(6, 61), (4, 39), (3, 38), (3, 59), (4, 57), (4, 67), (4, 58), (0, 63),
		(5, 34), (5, 32), (5, 43), (5, 54), (5, 55), (1, 6), (1, 46), (1, 28),
		(1, 56), (2, 44), (2, 51), (7, 6), (7, 45), (7, 52), (7, 53),
	],
];

pub(super) fn coordinated_ascent(game: &super::Game) -> Option<Vec<super::Action>> {
	use super::{Action, Player::One};
	if game.board_count(One) != 0
		|| game.bench(One).len() != 8
		|| game.board().name() != "Crown Ascent"
	{
		return None;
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
	let mut g = game.clone();
	let mut sites = [None; 8];
	let mut plan = Vec::with_capacity(ASCENTS[index].len());
	for &(slot, node) in ASCENTS[index] {
		let action = match sites[slot] {
			None => Action::Add {
				bench_index: sites[..slot].iter().filter(|s| s.is_none()).count(),
				node,
			},
			Some(from) => Action::Move { from, to: node },
		};
		// A returned tile would invalidate both the recorded stops and hand order.
		if !g.apply(action).ok()?.removals.is_empty() {
			return None;
		}
		sites[slot] = Some(node);
		plan.push(action);
	}
	super::is_crown_win(g.status()).then_some(plan)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::Action;
	use crate::puzzle::is_crown_win;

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
			let start = std::time::Instant::now();
			let plan = coordinated_ascent(&game).expect("deal should be solvable");
			println!("deal {} solved in {} actions ({:?})", index + 1, plan.len(), start.elapsed());
			assert_eq!(plan.len() as u32, par(index), "deal {}", index + 1);
			for &action in &plan {
				assert!(game
					.apply(action)
					.expect("every action must be legal")
					.removals
					.is_empty());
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
