//! Pattern Maker resolution of the directed channels computed by [EdgeChannels::between].

use crate::board::NodeId;
use crate::game::{EdgeChannels, Game};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaptureRule {
	Additive,
	Extremum,
	ReducedExtremum,
}

impl CaptureRule {
	pub const ALL: [Self; 3] = [Self::Additive, Self::Extremum, Self::ReducedExtremum];

	pub const fn id(self) -> &'static str {
		match self {
			Self::Additive => "additive",
			Self::Extremum => "extremum",
			Self::ReducedExtremum => "reduced-extremum",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		Self::ALL.into_iter().find(|rule| rule.id() == s).ok_or_else(|| {
			format!("unknown capture rule '{s}' (expected additive|extremum|reduced-extremum)")
		})
	}
}

impl EdgeChannels {
	/// Column C suppresses just the two failure costs, before either scoring or MOVE.
	pub fn adjusted(mut self, rule: CaptureRule) -> Self {
		if rule == CaptureRule::ReducedExtremum {
			self.normal_mismatch = 0;
			self.braid_mismatch = 0;
		}
		self
	}

	/// Contributions of one scoring arc, after [Self::between] applies failure costs.
	pub fn resolved(self, rule: CaptureRule) -> (i32, i32) {
		match rule {
			CaptureRule::Additive => (self.match_weight(), self.mismatch_weight()),
			CaptureRule::Extremum | CaptureRule::ReducedExtremum => self.extremum_score(),
		}
	}

	/// Compare the strongest candidates even for additive captures. Ties include 0/0.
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
				other.owner == mover.owner && self.edge_channels(mover, other).supports()
			})
			.count()
	}
}

#[cfg(test)]
mod tests {
	use super::CaptureRule::{Additive, Extremum, ReducedExtremum};
	use super::{CaptureRule, EdgeChannels, Game};
	use crate::game::RingType::{Bead, Braid, Normal, Zag};
	use crate::game::TileColor::{Blue, Green, Orange};
	use crate::game::{Emblem, Player, RuleSet};
	use crate::PatternBook;

	fn game(rule: CaptureRule) -> Game {
		Game::empty(RuleSet::pattern_maker(PatternBook::Classic, rule))
	}

	#[test]
	fn capture_ids_round_trip() {
		for rule in CaptureRule::ALL {
			assert_eq!(CaptureRule::parse(rule.id()), Ok(rule));
		}
		assert!(CaptureRule::parse("independent-max").is_err());
	}

	#[test]
	fn pinned_capture_candidates_and_move_support_are_independent() {
		// Expected A/B results from #154 gain_score, independent of that revision's MOVE gate.
		for (channels, additive, extremum, supported) in [
			(
				EdgeChannels {
					normal_match: 1,
					bead_match: 1,
					bead_mismatch: 2,
					..Default::default()
				},
				(2, 2),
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
				(3, 3),
				(3, 0),
				true,
			),
			(
				EdgeChannels { normal_match: 1, bead_mismatch: 1, ..Default::default() },
				(1, 1),
				(0, 0),
				true,
			),
			(EdgeChannels::default(), (0, 0), (0, 0), true),
		] {
			for (rule, expected) in
				[(Additive, additive), (Extremum, extremum), (ReducedExtremum, extremum)]
			{
				let ch = channels.adjusted(rule);
				assert_eq!(ch.resolved(rule), expected);
				assert_eq!(ch.supports(), supported);
			}
		}
	}

	#[test]
	fn normal_and_braid_failure_costs_also_affect_mobility() {
		for (rule, score) in [(Additive, (0, 2)), (Extremum, (0, 1)), (ReducedExtremum, (0, 0))] {
			let mut g = game(rule);
			let a = g.alloc_typed_rings(Player::One, &[(Orange, Normal), (Blue, Braid)], 2, 1);
			let b = g.alloc_typed_rings(Player::One, &[(Green, Braid)], 1, 1);
			assert_eq!(g.edge_score(a, b), score);
			assert_eq!(g.edge_score(b, a), score);
			let center = g.board().center();
			let inner = g.board().inner_ring()[0];
			g.place_tile(center, a);
			g.place_tile(inner, b);
			assert_eq!(g.support_count(center), usize::from(rule == ReducedExtremum));
		}
	}

	#[test]
	fn exact_braid_checks_required_color_counts_and_picks_largest() {
		for rule in CaptureRule::ALL {
			let mut g = game(rule);
			let one = g.alloc_typed_rings(Player::One, &[(Orange, Braid), (Blue, Normal)], 2, 1);
			let extra =
				g.alloc_typed_rings(Player::Two, &[(Orange, Normal), (Green, Normal)], 2, 1);
			let repeated =
				g.alloc_typed_rings(Player::Two, &[(Orange, Normal), (Orange, Normal)], 2, 1);
			let two = g.alloc_typed_rings(Player::Two, &[(Orange, Braid), (Blue, Braid)], 2, 1);
			assert_eq!(g.edge_channels(extra, one).braid_match, 1);
			assert_eq!(g.edge_channels(one, repeated).braid_match, 0);
			assert_eq!(g.edge_channels(one, two).braid_match, 2);
		}
	}

	#[test]
	fn mixed_beads_keep_both_signs_and_count_misses_on_both_tiles() {
		for rule in CaptureRule::ALL {
			let mut g = game(rule);
			let a = g.alloc_typed_rings(Player::One, &[(Orange, Bead), (Blue, Bead)], 2, 1);
			let b = g.alloc_typed_rings(Player::Two, &[(Orange, Bead), (Green, Bead)], 2, 1);
			let ch = g.edge_channels(a, b);
			assert_eq!((ch.bead_match, ch.bead_mismatch), (1, 2));
			assert_eq!(g.edge_score(a, b), if rule == Additive { (1, 2) } else { (0, 2) });
		}
	}

	#[test]
	fn zag_hits_sum_and_zs_only_boosts_the_receiving_endpoint_on_hit() {
		for rule in CaptureRule::ALL {
			let mut g = game(rule);
			let a = g
				.alloc_typed_rings(Player::One, &[(Orange, Zag), (Orange, Zag)], 2, 1)
				.with_emblem(Emblem::TwoZagZs);
			let b = g.alloc_typed_rings(Player::One, &[(Orange, Zag)], 1, 1);
			let miss = g.alloc_typed_rings(Player::One, &[(Blue, Zag)], 1, 1);
			assert_eq!(g.edge_score(a, b), (0, 4));
			assert_eq!(g.edge_score(b, a), (0, 3));
			assert_eq!(g.edge_score(a, miss), (0, 0));
			let center = g.board().center();
			let inner = g.board().inner_ring()[0];
			g.place_tile(center, a);
			g.place_tile(inner, miss);
			assert_eq!(g.support_count(center), 1);
		}
	}

	#[test]
	fn a_positive_tie_supports_only_the_endpoint_without_the_zs_bonus() {
		for rule in CaptureRule::ALL {
			let mut g = game(rule);
			let center = g.board().center();
			let inner = g.board().inner_ring()[0];
			let a = g
				.alloc_typed_rings(Player::One, &[(Orange, Normal), (Blue, Zag)], 2, 1)
				.with_emblem(Emblem::TwoZagZs);
			let b = g.alloc_typed_rings(Player::One, &[(Orange, Normal), (Blue, Normal)], 2, 1);
			g.place_tile(center, a);
			g.place_tile(inner, b);
			assert_eq!(g.support_count(center), 0);
			assert_eq!(g.support_count(inner), 1);
		}
	}

	#[test]
	fn parallel_petals_score_twice_and_only_one_friend_supports() {
		for rule in CaptureRule::ALL {
			let mut g = game(rule);
			let center = g.board().center();
			let inner = g.board().inner_ring()[0];
			let a = g.alloc_typed_rings(Player::One, &[(Orange, Braid), (Green, Braid)], 2, 1);
			let b = g.alloc_typed_rings(Player::One, &[(Orange, Normal), (Green, Normal)], 2, 1);
			g.place_tile(center, a);
			assert_eq!(g.support_count(center), 0);
			g.place_tile(inner, b);
			let score = if rule == Additive { 3 } else { 2 };
			assert_eq!(g.edge_score(a, b), (score, 0));
			assert_eq!(g.tile_score(center), Some((2 + 2 * score, 0)));
			assert_eq!(g.support_count(center), 1);
			g.place_tile(inner, crate::game::Tile { owner: Player::Two, ..b });
			assert_eq!(g.support_count(center), 0);
		}
	}
}
