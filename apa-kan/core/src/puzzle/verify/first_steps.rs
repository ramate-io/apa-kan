//! No shortest solution needs support, pressure, crossing or swapping.
use super::*;
use crate::game::RingType;

#[test]
fn first_steps_use_plain_single_rings() {
	for key in ["sprout", "stones", "fork", "colors"] {
		let g = game(key);
		assert!((3..=6).contains(&g.board().node_count()));
		assert_eq!(g.board().spawns(), &[0]);
		assert_eq!(g.tiles().count(), 0);
		let hand = g.bench(Player::One);
		assert_eq!(hand.len(), g.crown_slots().len());
		for tile in hand {
			assert_eq!(tile.n_rings, 1);
			assert_eq!(tile.ring_type[0], RingType::Normal);
			assert_eq!(tile.dots, if key == "stones" { 2 } else { 1 });
			assert_eq!(g.crown_slots().iter().filter(|slot| slot.accepts(*tile)).count(), 1);
		}
	}
}

#[test]
fn sprout_has_only_one_destination() {
	let mut g = game("sprout");
	assert_eq!(g.legal_actions(), [add(0, 0)]);
	g.apply(add(0, 0)).unwrap();
	assert_eq!(g.legal_actions(), [mv(0, 1)]);
	assert_eq!(verify("sprout", &[add(0, 0), mv(0, 1)]).len(), 1);
}

#[test]
fn stepping_stones_cannot_land_halfway() {
	let mut g = game("stones");
	g.apply(add(0, 0)).unwrap();
	assert_eq!(g.legal_actions(), [mv(0, 2)]);
	assert!(g.apply(mv(0, 1)).is_err());
	assert!(g.tile_at(0).is_some());
	assert_eq!(verify("stones", &[add(0, 0), mv(0, 2)]).len(), 1);
}

#[test]
fn the_fork_has_a_recoverable_detour() {
	let mut g = game("fork");
	g.apply(add(0, 0)).unwrap();
	assert_eq!(g.legal_actions().len(), 2);
	let mut detour = g.clone();
	for action in [mv(0, 2), mv(2, 4), mv(4, 3)] {
		detour.apply(action).unwrap();
	}
	assert!(is_puzzle_win(detour.status()));
	assert_eq!(verify("fork", &[add(0, 0), mv(0, 1), mv(1, 3)]).len(), 1);
}

#[test]
fn two_colors_accepts_either_order_at_par() {
	let pink_first = [add(0, 0), mv(0, 1), add(0, 0), mv(0, 2)];
	let blue_first = [add(1, 0), mv(0, 2), add(0, 0), mv(0, 1)];
	let wins = verify("colors", &pink_first);
	assert_eq!(wins.len(), 2);
	assert!(wins.iter().any(|path| path == &blue_first));

	let mut g = game("colors");
	for action in [add(0, 0), mv(0, 2), add(0, 0), mv(0, 1)] {
		g.apply(action).unwrap();
	}
	assert!(!is_puzzle_win(g.status()));
	assert_eq!(g.crown_progress(), (0, 2));
}
