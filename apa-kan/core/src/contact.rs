//! Pattern Maker resolution of the directed channels computed by [EdgeChannels::between].

use crate::board::NodeId;
use crate::game::{EdgeChannels, Game};

impl EdgeChannels {
	/// Compare candidates before winner selection. Even a neutral tie supports MOVE.
	pub fn supports(self) -> bool {
		self.match_candidates() >= self.mismatch_candidates()
	}
}

impl Game {
	/// Distinct friendly supporters as seen by the mover at its origin.
	/// Parallel center petals are separate scoring arcs but share one neighbor.
	pub fn support_count(&self, node: NodeId) -> usize {
		let Some(mover) = self.tile_at(node) else {
			return 0;
		};
		self.board()
			.neighbors(node)
			.iter()
			.filter_map(|&neighbor| self.tile_at(neighbor))
			.filter(|&other| {
				other.owner == mover.owner
					&& EdgeChannels::for_support(mover, other, self.rules()).supports()
			})
			.count()
	}
}

#[cfg(test)]
mod tests {
	use super::{EdgeChannels, Game};
	use crate::game::Player::{One, Two};
	use crate::game::RingType::{Bead, Braid, Normal, Zag};
	use crate::game::TileColor::{Blue, Green, Orange};
	use crate::game::{Action, Emblem, RuleSet, Tile};

	fn game() -> Game {
		Game::empty(RuleSet::developed_c())
	}

	#[test]
	fn j7_keeps_movement_support_independent_of_pressure() {
		let mut g = Game::empty(RuleSet::pattern_maker());
		let a = g.alloc_tile(One, Green, 1, 1);
		let b = g.alloc_tile(One, Blue, 1, 1);
		let bead = g.alloc_typed_rings(One, &[(Green, Bead)], 1, 1);
		let braid = g.alloc_typed_rings(One, &[(Blue, Braid)], 1, 1);
		assert_eq!(g.edge_score(a, b), (0, 1));
		assert_eq!(g.edge_score(bead, bead), (0, 0));
		assert_eq!(g.edge_score(bead, braid), (0, 1));
		assert_eq!(g.edge_score(braid, braid), (1, 0));
		g.place_tile(0, a);
		g.place_tile(1, b);
		assert_eq!(g.support_count(0), 1);
		assert_eq!(g.tile_score(0), Some((1, 2)));
		assert!(g
			.collect_captures_for(Action::Move { from: 3, to: 0 })
			.iter()
			.any(|r| r.node == 0));
	}
	#[test]
	fn j7_adds_matches_to_rings_and_only_shields_a_capturing_move() {
		let mut g = Game::empty(RuleSet::pattern_maker());
		let a = g.alloc_tile(One, Green, 1, 1);
		let b = g.alloc_tile(Two, Green, 1, 1);
		g.place_tile(0, a);
		g.place_tile(1, b);
		assert_eq!(g.tile_score(0), Some((3, 0)));
		let mut g = Game::empty(RuleSet::pattern_maker());
		let b = g.alloc_tile(Two, Blue, 1, 1);
		g.place_tile(0, a);
		g.place_tile(1, b);
		assert!(!g.overwhelms(a, 1, 1));
		assert_eq!(g.collect_captures_for(Action::Add { bench_index: 0, node: 0 }).len(), 2);
		let removals = g.collect_captures_for(Action::Move { from: 3, to: 0 });
		assert_eq!(removals.len(), 1);
		assert_eq!(removals[0].node, 1);
	}
	#[test]
	fn largest_candidate_wins_in_full_and_ties_support_move() {
		for (channels, score, supported) in [
			(
				EdgeChannels {
					normal_match: 1,
					bead_match: 1,
					bead_mismatch: 2,
					..Default::default()
				},
				(0, 2),
				false,
			),
			(
				EdgeChannels {
					braid_match: 3,
					bead_mismatch: 1,
					zag_mismatch: 2,
					..Default::default()
				},
				(3, 0),
				true,
			),
			(
				EdgeChannels { normal_match: 1, bead_mismatch: 1, ..Default::default() },
				(0, 0),
				true,
			),
			(EdgeChannels::default(), (0, 0), true),
		] {
			assert_eq!(channels.extremum_score(), score);
			assert_eq!(channels.supports(), supported);
		}
	}

	#[test]
	fn active_failures_are_distinct_from_absent_channels_but_both_score_zero() {
		let mut g = game();
		let a = g.alloc_typed_rings(One, &[(Orange, Normal), (Blue, Braid)], 2, 1);
		let b = g.alloc_typed_rings(One, &[(Green, Braid)], 1, 1);
		for (x, y) in [(a, b), (b, a)] {
			let raw = EdgeChannels::raw_between(x, y, g.rules());
			assert_eq!(
				raw,
				EdgeChannels { normal_mismatch: 1, braid_mismatch: 1, ..Default::default() }
			);
			assert_eq!(g.edge_channels(x, y), EdgeChannels::default());
			assert_eq!(g.edge_score(x, y), (0, 0));
		}
		let center = g.board().center();
		g.place_tile(center, a);
		for (i, node) in g.board().inner_ring().to_vec().into_iter().enumerate() {
			let owner = if i == 0 { One } else { Two };
			let t = g.alloc_typed_rings(owner, &[(Green, Braid)], 1, 1);
			g.place_tile(node, t);
		}
		assert_eq!(g.support_count(center), 1);
		assert!(g.move_is_supported(center, a));
		assert!(g.overwhelmed_nodes().is_empty());
	}

	#[test]
	fn exact_braid_checks_required_color_counts_and_picks_largest() {
		let mut g = game();
		let one = g.alloc_typed_rings(One, &[(Orange, Braid), (Blue, Normal)], 2, 1);
		let extra = g.alloc_typed_rings(Two, &[(Orange, Normal), (Green, Normal)], 2, 1);
		let repeated = g.alloc_typed_rings(Two, &[(Orange, Normal), (Orange, Normal)], 2, 1);
		let two = g.alloc_typed_rings(Two, &[(Orange, Braid), (Blue, Braid)], 2, 1);
		assert_eq!(g.edge_channels(extra, one).braid_match, 1);
		assert_eq!(g.edge_score(extra, one), (1, 0));
		assert_eq!(g.edge_channels(one, repeated).braid_match, 0);
		assert_eq!(g.edge_score(one, two), (2, 0));
	}

	#[test]
	fn mixed_beads_keep_both_signs_and_count_misses_on_both_tiles() {
		let mut g = game();
		let a = g.alloc_typed_rings(One, &[(Orange, Bead), (Blue, Bead)], 2, 1);
		let b = g.alloc_typed_rings(Two, &[(Orange, Bead), (Green, Bead)], 2, 1);
		let ch = g.edge_channels(a, b);
		assert_eq!((ch.bead_match, ch.bead_mismatch), (1, 2));
		assert_eq!(g.edge_score(a, b), (0, 2));
	}

	#[test]
	fn zs_boosts_each_endpoint_once_only_on_a_hit_regardless_of_owner() {
		let mut g = game();
		let a = g.alloc_typed_rings(One, &[(Orange, Zag)], 1, 1);
		for owner in [One, Two] {
			for (ring, base) in [((Blue, Zag), 0), ((Orange, Normal), 1), ((Orange, Zag), 2)] {
				let b = g.alloc_typed_rings(owner, &[ring], 1, 1);
				for left in [Emblem::None, Emblem::TwoZagZs] {
					for right in [Emblem::None, Emblem::TwoZagZs] {
						let a = a.with_emblem(left);
						let b = b.with_emblem(right);
						let trigger = base > 0 && (left.is_two_zag_zs() || right.is_two_zag_zs());
						let expected = base + i32::from(trigger);
						for (x, y) in [(a, b), (b, a)] {
							assert_eq!(
								EdgeChannels::raw_between(x, y, g.rules()).zag_mismatch,
								base
							);
							assert_eq!(g.edge_channels(x, y).zag_mismatch, expected);
							assert_eq!(g.edge_score(x, y), (0, expected));
						}
					}
				}
			}
		}
	}

	#[test]
	fn legacy_zs_only_charges_the_bearer() {
		let mut g = Game::empty(RuleSet::legacy_control());
		let a = g.alloc_typed_rings(One, &[(Orange, Zag)], 1, 1).with_emblem(Emblem::TwoZagZs);
		let b = g.alloc_typed_rings(Two, &[(Orange, Zag)], 1, 1);
		assert_eq!(g.edge_channels(a, b).zag_mismatch, 3);
		assert_eq!(g.edge_channels(b, a).zag_mismatch, 2);
	}

	#[test]
	fn zs_breaks_a_positive_tie_for_both_movers_on_both_center_arcs() {
		let mut g = game();
		let center = g.board().center();
		let inner = g.board().inner_ring()[0];
		let a = g.alloc_typed_rings(One, &[(Orange, Normal), (Blue, Zag)], 2, 1);
		let b = g.alloc_typed_rings(One, &[(Orange, Normal), (Blue, Normal)], 2, 1);
		g.place_tile(center, a);
		g.place_tile(inner, b);
		assert_eq!(g.edge_score(a, b), (0, 0));
		for (site, tile) in [(center, a), (inner, b)] {
			assert_eq!(g.support_count(site), 1);
			assert!(g.move_is_supported(site, tile));
			assert!(!g.is_overwhelmed(site));
		}
		let zs = a.with_emblem(Emblem::TwoZagZs);
		g.place_tile(center, zs);
		for (site, tile) in [(center, zs), (inner, b)] {
			assert_eq!(g.zs_bonus_count(site, tile), 2);
			assert_eq!(g.tile_score(site), Some((2, 4)));
			assert_eq!(g.support_count(site), 0);
			assert!(!g.move_is_supported(site, tile));
			assert!(g.is_overwhelmed(site));
		}
		let triggers = g.emblem_triggers();
		assert_eq!(triggers.zs_bonuses, 2);
		assert_eq!(triggers.zs_score_changes, 2);
	}

	#[test]
	fn stronger_beads_hide_a_real_zs_trigger() {
		let mut g = game();
		let a = g
			.alloc_typed_rings(One, &[(Green, Bead), (Green, Bead), (Orange, Zag)], 3, 1)
			.with_emblem(Emblem::TwoZagZs);
		let b = g.alloc_typed_rings(Two, &[(Orange, Normal), (Blue, Bead)], 2, 1);
		g.place_tile(17, a);
		g.place_tile(18, b);
		assert_eq!(g.edge_channels(a, b).zag_mismatch, 2);
		assert_eq!(g.edge_score(a, b), (0, 3));
		let triggers = g.emblem_triggers();
		assert_eq!(triggers.zs_bonuses, 1);
		assert_eq!(triggers.zs_score_changes, 0);
	}

	#[test]
	fn zs_turns_a_banned_suicide_add_into_a_simultaneous_trade() -> Result<(), String> {
		let mut g = game();
		let a = g.alloc_typed_rings(One, &[(Orange, Zag)], 1, 1);
		let b = g.alloc_typed_rings(Two, &[(Orange, Normal), (Green, Normal)], 2, 1);
		let add = Action::Add { bench_index: 0, node: 18 };
		g.place_tile(17, b);
		g.set_bench(One, vec![a]);
		assert!(g.would_overwhelm_add(a, 18));
		assert!(g.add_is_banned_suicide(0, 18));
		assert!(!g.legal_actions().contains(&add));
		assert!(g.apply(add).is_err());

		let zs = a.with_emblem(Emblem::TwoZagZs);
		g.set_bench(One, vec![zs]);
		g.place_tile(17, Tile { owner: One, ..b });
		assert!(g.add_is_banned_suicide(0, 18));
		g.place_tile(17, b);
		assert!(g.would_overwhelm_add(zs, 18));
		assert!(!g.add_is_banned_suicide(0, 18));
		assert!(g.legal_actions().contains(&add));
		assert_eq!(g.apply(add)?.removals.len(), 2);
		assert!(g.tile_at(17).is_none() && g.tile_at(18).is_none());
		Ok(())
	}

	#[test]
	fn crescent_counts_one_neighbor_for_two_arcs_and_saves_only_equality() {
		let mut g = game();
		let center = g.board().center();
		let first = g.board().inner_ring()[0];
		let second = g.board().inner_ring()[1];
		let moon = g
			.alloc_typed_rings(One, &[(Orange, Normal), (Green, Normal)], 2, 1)
			.with_emblem(Emblem::CrescentMoon);
		let hit = g.alloc_typed_rings(Two, &[(Orange, Zag)], 1, 1);
		g.place_tile(center, moon);
		g.place_tile(first, hit);
		assert_eq!(g.occupied_adjacency_count(center), 1);
		assert_eq!(g.tile_score(center), Some((2, 2)));
		assert!(!g.is_overwhelmed(center));
		g.place_tile(first, hit.with_emblem(Emblem::TwoZagZs));
		assert!(g.is_overwhelmed(center));
		g.place_tile(first, hit);
		let neutral = g.alloc_tile(One, Blue, 1, 1);
		g.place_tile(second, neutral);
		assert_eq!(g.tile_score(center), Some((2, 2)));
		assert!(g.is_overwhelmed(center));
	}

	#[test]
	fn parallel_petals_score_twice_but_provide_only_one_supporter() {
		let mut g = game();
		let center = g.board().center();
		let inner = g.board().inner_ring()[0];
		let a = g.alloc_typed_rings(One, &[(Orange, Braid), (Green, Braid), (Blue, Normal)], 3, 1);
		let b = g.alloc_typed_rings(One, &[(Orange, Normal), (Green, Normal)], 2, 1);
		g.place_tile(center, a);
		assert_eq!(g.support_count(center), 0);
		g.place_tile(inner, b);
		assert_eq!(g.edge_score(a, b), (2, 0));
		assert_eq!(g.tile_score(center), Some((4, 0)));
		assert_eq!(g.support_count(center), 1);
		assert!(!g.move_is_supported(center, a));
		g.place_tile(inner, Tile { owner: Two, ..b });
		assert_eq!(g.support_count(center), 0);
	}
}

#[test]
fn solo_and_j7_agree_on_contact_decisions() {
	use crate::game::{Emblem, Player::*, RingType::*, RuleSet, Tile, TileColor::*};
	for rules in [RuleSet::puzzle(), RuleSet::pattern_maker()] {
		let mut g = Game::empty(rules);
		let blue = Tile::with_typed_rings(1, One, &[(Blue, Normal)], 1, 1);
		let bead = Tile::with_typed_rings(2, One, &[(Green, Bead)], 1, 1);
		let braid = Tile::with_typed_rings(3, One, &[(Blue, Braid), (Green, Braid)], 2, 1);
		let pair = Tile::with_typed_rings(4, One, &[(Blue, Normal), (Green, Normal)], 2, 1);
		let other = Tile::with_typed_rings(5, One, &[(Orange, Normal)], 1, 1);
		let hits = Tile::with_typed_rings(6, Two, &[(Blue, Zag), (Blue, Zag)], 2, 1);
		assert_eq!(g.edge_score(blue, other), (0, 1));
		assert_eq!(g.edge_score(bead, bead), (0, 0));
		assert_eq!(g.edge_score(bead, blue), (0, 1));
		assert_eq!(g.edge_score(braid, other), (0, 1));
		assert_eq!(g.edge_score(braid, pair), (2, 0));
		g.place_tile(17, blue);
		g.place_tile(18, other);
		assert_eq!(g.tile_score(17), Some((1, 1)));
		assert!(!g.is_overwhelmed(17));
		assert_eq!(g.support_count(17), 1);
		g.place_tile(18, hits);
		assert!(g.is_overwhelmed(17));
		g.place_tile(17, blue.with_emblem(Emblem::CrescentMoon));
		assert_eq!(g.tile_score(17), Some((2, 2)));
		assert!(!g.is_overwhelmed(17));
	}
}

#[cfg(test)]
#[test]
fn solo_contacts_match_j7_in_both_directions() {
	use crate::game::{Emblem, Player::*, RingType::*, RuleSet, Tile, TileColor::*};
	let mut solo = Game::empty(RuleSet::puzzle());
	let mut duel = Game::empty(RuleSet::pattern_maker());
	for kind in [Normal, Bead, Braid, Zag] {
		for emblem in
			[Emblem::None, Emblem::TwoZagZs, Emblem::CrescentMoon, Emblem::Blocker, Emblem::Rosette]
		{
			let a = Tile::with_typed_rings(1, One, &[(Blue, kind), (Green, kind)], 2, 2)
				.with_emblem(emblem);
			for other in [Normal, Bead, Braid, Zag] {
				let b = Tile::with_typed_rings(2, Two, &[(Blue, other), (Orange, other)], 2, 1);
				for (x, y) in [(a, b), (b, a)] {
					for g in [&mut solo, &mut duel] {
						g.place_tile(0, x);
						g.place_tile(1, y);
					}
					assert_eq!(solo.edge_score(x, y), duel.edge_score(x, y));
					assert_eq!(solo.tile_score(0), duel.tile_score(0));
					assert_eq!(solo.is_overwhelmed(0), duel.is_overwhelmed(0));
					assert_eq!(solo.zs_bonus_count(0, x), duel.zs_bonus_count(0, x));
				}
			}
		}
	}
}
