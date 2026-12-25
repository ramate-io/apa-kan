//! Matched-draft experiment #210. The cell belongs to the benchmark, never to RuleSet.

mod decisions;
use super::{Action, EdgeChannels, Game, NodeId, RuleSet, Tile};
pub use decisions::Decision;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum Cell {
	#[default]
	C,
	D,
	E,
	F,
}

/// Normal/braid reduction at one receiver. Resolve E's gate on the full
/// snapshot before walking printed arcs, including parallel center arcs.
#[derive(Clone, Copy)]
pub(super) enum Reduction {
	Matches,
	Hostile,
	Failures,
	/// Diagnostic only: isolate F's removal of ordinary matches.
	Silent,
}

impl Cell {
	pub(super) fn reduction(self, enemies: impl FnOnce() -> u8) -> Reduction {
		match self {
			Self::D => Reduction::Hostile,
			Self::E if enemies() >= 2 => Reduction::Hostile,
			Self::C | Self::E => Reduction::Matches,
			Self::F => Reduction::Failures,
		}
	}
}

impl Reduction {
	pub(super) fn without_zs(self, tile: Tile, other: Tile, rules: &RuleSet) -> EdgeChannels {
		let mut ch = EdgeChannels::raw_between(tile, other, rules);
		if rules.is_pattern() {
			if matches!(self, Self::Failures | Self::Silent) {
				ch.normal_match = 0;
				ch.braid_match = 0;
			}
			if !(matches!(self, Self::Failures)
				|| (matches!(self, Self::Hostile) && tile.owner != other.owner))
			{
				ch.normal_mismatch = 0;
				ch.braid_mismatch = 0;
			}
		}
		ch
	}

	pub(super) fn channels(self, tile: Tile, other: Tile, rules: &RuleSet) -> EdgeChannels {
		self.without_zs(tile, other, rules).with_zs(tile, other, rules)
	}
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Site {
	pub node: NodeId,
	pub owner: u8,
	pub enemies: u8,
	pub ordinary: bool,
	pub failure: bool,
	pub c: bool,
	pub d: bool,
	pub e: bool,
	pub f: bool,
	pub no_penalties: bool,
}

impl Game {
	/// Select once on a fresh Developed game. The initial repetition entry
	/// normally appears only when the first legal action is accepted.
	pub fn study_cell(&mut self, cell: Cell) {
		assert!(
			self.rules.is_pattern() && self.turn_count == 0 && self.position_history.len() <= 1
		);
		self.study = cell;
		if !self.position_history.is_empty() {
			self.position_history[0] = self.repetition_hash();
		}
	}

	fn enemy_count(&self, node: NodeId, tile: Tile, extra: Option<(NodeId, Tile)>) -> u8 {
		self.board
			.neighbors(node)
			.iter()
			.filter_map(|&nb| self.tile_with_extra(nb, extra))
			.filter(|other| other.owner != tile.owner)
			.count() as u8
	}

	pub(super) fn receiver_reduction(
		&self,
		node: NodeId,
		tile: Tile,
		extra: Option<(NodeId, Tile)>,
	) -> Reduction {
		self.study.reduction(|| self.enemy_count(node, tile, extra))
	}

	/// Pair API used by MOVE support. Friendly contacts never need E's
	/// board lookup. For an unplaced tile, an isolated pair has no second enemy.
	pub(super) fn pair_reduction(&self, tile: Tile, other: Tile) -> Reduction {
		self.study.reduction(|| {
			if tile.owner == other.owner {
				return 0;
			}
			self.tiles()
				.find(|(_, t)| t.id == tile.id)
				.map_or(0, |(node, _)| self.enemy_count(node, tile, None))
		})
	}

	/// Apply the selected cell's legal action once. Evaluate every comparison
	/// on that same half position, independent of counterfactual legality.
	pub fn study_sites(&self, action: Action) -> Vec<Site> {
		let Some(half) = self.half_position(action) else {
			panic!("study requires a legal action {action:?}");
		};
		half.local_sites(action)
			.into_iter()
			.filter_map(|node| {
				let tile = half.tile_at(node)?;
				let enemies = half.enemy_count(node, tile, None);
				let ordinary_tile = |t: Tile| t.zag_ring_count() == 0 && t.bead_ring_count() == 0;
				let mut ordinary = ordinary_tile(tile);
				let mut failure = false;
				for other in half.board.neighbors(node).iter().filter_map(|&nb| half.tile_at(nb)) {
					ordinary &= ordinary_tile(other);
					if tile.owner != other.owner {
						let raw = EdgeChannels::raw_between(tile, other, &half.rules);
						failure |= raw.normal_mismatch > 0 || raw.braid_mismatch > 0;
					}
				}

				let adj = half.occupied_adjacency_count(node);
				let removed = |reduction| {
					let (m, x) = half.contact_totals(node, tile, None, reduction);
					Self::overwhelms(tile, adj, half.pressure(m, x, tile.n_rings))
				};
				let [c, d, e, f] = [Cell::C, Cell::D, Cell::E, Cell::F]
					.map(|cell| removed(cell.reduction(|| enemies)));
				Some(Site {
					node,
					owner: tile.owner.index() as u8 + 1,
					enemies,
					ordinary,
					failure,
					c,
					d,
					e,
					f,
					no_penalties: if self.study == Cell::F {
						removed(Reduction::Silent)
					} else {
						c
					},
				})
			})
			.collect()
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	use crate::ai::{Actor, SearchConfig, SearchLimit, Searcher};
	use crate::game::{
		Action::{Add, Move, Recover, Swap},
		Emblem,
		Player::{self, One, Two},
		RingType::{Bead, Braid, Normal, Zag},
		TileColor::{self, Blue, Green, Orange},
	};
	use rand::{rngs::StdRng, SeedableRng};
	use Cell::{C, D, E, F};

	const ADD: Action = Add { bench_index: 0, node: 18 };

	fn position(cell: Cell, singles: &[(NodeId, Player, TileColor)]) -> Game {
		let mut g = Game::empty(RuleSet::default());
		g.study_cell(cell);
		for &(node, player, color) in singles {
			let tile = g.alloc_tile(player, color, 1, 1);
			g.place_tile(node, tile);
		}
		g
	}

	fn incoming(g: &mut Game) {
		let tile = g.alloc_tile(One, Green, 1, 1);
		g.set_bench(One, vec![tile]);
	}

	fn check_action(g: &Game, action: Action, expected: &[NodeId]) {
		assert!(g.legal_actions().contains(&action));
		let key = g.repetition_hash();
		let sites = g.study_sites(action);
		let nodes: Vec<_> = sites
			.iter()
			.filter(|s| match g.study {
				C => s.c,
				D => s.d,
				E => s.e,
				F => s.f,
			})
			.map(|s| s.node)
			.collect();
		assert_eq!(nodes, expected, "{sites:?}");
		let mut full = g.clone();
		let outcome = full.apply(action).unwrap();
		assert_eq!(outcome.removals.iter().map(|r| r.node).collect::<Vec<_>>(), expected);
		let mut fast = g.clone();
		fast.apply_search(action).unwrap();
		assert_eq!(full.status(), fast.status());
		assert_eq!(full.repetition_hash(), fast.repetition_hash());
		assert_eq!(full.position_history(), fast.position_history());
		assert_eq!(full.legal_actions(), fast.legal_actions());
		assert_eq!(g.repetition_hash(), key);
		let mut replay = g.clone();
		assert_eq!(replay.apply(action).unwrap(), outcome);
		assert_eq!(replay.repetition_hash(), full.repetition_hash());
	}

	#[test]
	fn signature_captures_and_repetition_keys_distinguish_all_four_cells() {
		// 15 supplies a second enemy for 17 outside the local set.
		// 20 is friendly to 18. Only F charges their contact.
		let mut start = position(C, &[(15, One, Green), (17, Two, Blue), (20, One, Blue)]);
		incoming(&mut start);
		let mut keys = std::collections::HashSet::new();
		for (cell, expected) in [(C, &[][..]), (D, &[17, 18]), (E, &[17]), (F, &[17, 18, 20])] {
			let mut g = start.clone();
			g.position_history.push(start.repetition_hash());
			g.study_cell(cell);
			assert_eq!(cell == C, g.repetition_hash() == start.repetition_hash());
			assert!(keys.insert(g.repetition_hash()));
			assert_eq!(g.position_history(), &[g.repetition_hash()]);
			let sites = g.study_sites(ADD);
			assert_eq!(
				sites.iter().map(|s| (s.node, s.owner, s.enemies)).collect::<Vec<_>>(),
				[(17, 2, 2), (18, 1, 1), (20, 1, 0)]
			);
			assert!(sites
				.iter()
				.all(|s| s.ordinary && !s.no_penalties && s.failure == (s.node != 20)));
			check_action(&g, ADD, expected);

			let mut bot = Searcher::with_config(SearchConfig::exactplay());
			let mut rng = StdRng::seed_from_u64(42);
			let chosen = bot.choose_with(&g, Actor::Minimax, &mut rng, SearchLimit::work(128, 4));
			assert!(g.legal_actions().contains(&chosen));
			assert_eq!(g.position_history(), &[g.repetition_hash()]);
		}
	}

	#[test]
	fn isolated_mismatches_and_matches_follow_current_owners() {
		for cell in [C, D, E, F] {
			for (owner, color) in [(Two, Blue), (One, Blue), (Two, Green)] {
				let g = position(cell, &[(17, owner, color), (18, One, Green)]);
				let charged = color == Blue && (cell == F || (cell == D && owner == Two));
				assert_eq!(g.overwhelmed_nodes(), if charged { vec![17, 18] } else { vec![] });
				assert_eq!(g.support_count(18), usize::from(owner == One && !charged));
				assert_eq!(
					g.edge_score(g.tile_at(17).unwrap(), g.tile_at(18).unwrap()),
					(i32::from(color == Green && cell != F), i32::from(charged))
				);
			}
		}
	}

	#[test]
	fn raw_success_precedes_reduction_and_failures_never_stack() {
		let mut g = position(D, &[]);
		let a = g.alloc_typed_rings(One, &[(Blue, Braid), (Green, Braid)], 2, 1);
		let b = g.alloc_typed_rings(Two, &[(Green, Braid), (Blue, Braid)], 2, 1);
		let missed = g.alloc_typed_rings(Two, &[(Orange, Braid)], 1, 1);
		let mixed = g.alloc_typed_rings(One, &[(Green, Normal), (Blue, Braid)], 2, 1);
		let normal = g.alloc_tile(Two, Green, 1, 1);
		let bead = g.alloc_typed_rings(One, &[(Green, Normal), (Blue, Bead)], 2, 1);
		let blue = g.alloc_typed_rings(Two, &[(Blue, Bead)], 1, 1);
		assert_eq!(g.edge_score(a, b), (2, 0));
		for (x, y) in [(mixed, normal), (normal, mixed)] {
			let ch = g.edge_channels(x, y);
			assert_eq!((ch.normal_match, ch.braid_mismatch), (1, 1));
			assert_eq!(ch.extremum_score(), (0, 0));
		}
		for cell in [D, F] {
			g.study_cell(cell);
			assert_eq!(
				g.edge_channels(a, missed),
				EdgeChannels { braid_mismatch: 1, ..Default::default() }
			);
			let ch = g.edge_channels(mixed, missed);
			assert_eq!((ch.normal_mismatch, ch.braid_mismatch), (1, 1));
			assert_eq!(ch.extremum_score(), (0, 1));
		}
		assert_eq!(g.edge_channels(a, b), EdgeChannels::default());
		let tie = g.edge_channels(bead, blue);
		assert_eq!((tie.bead_match, tie.normal_mismatch), (1, 1));
		assert!(tie.supports());
		assert_eq!(tie.extremum_score(), (0, 0));
	}

	#[test]
	fn parallel_petals_count_as_one_enemy_then_score_twice() {
		let mut g = position(D, &[(0, One, Green), (18, Two, Blue)]);
		assert_eq!(g.tile_score(0), Some((1, 2)));
		assert_eq!(g.tile_score(18), Some((1, 2)));
		g.study_cell(E);
		assert!(g.overwhelmed_nodes().is_empty());
		let second = g.alloc_tile(Two, Green, 1, 1);
		g.place_tile(6, second);
		assert_eq!(g.tile_score(0), Some((2, 2)));
		assert_eq!(g.tile_score(18), Some((1, 0)));
		assert_eq!(g.overwhelmed_nodes(), [0]);
	}

	#[test]
	fn e_uses_each_receivers_distinct_enemies_including_projected_add() {
		let mut g = position(E, &[(17, Two, Blue), (20, Two, Blue)]);
		incoming(&mut g);
		assert!(g.would_overwhelm_add(g.bench(One)[0], 18));
		assert!(g.add_is_banned_suicide(0, 18));
		assert!(!g.legal_actions().contains(&ADD));
		assert!(g.apply(ADD).is_err());

		let ally = g.alloc_tile(One, Green, 1, 1);
		g.place_tile(15, ally);
		assert!(!g.add_is_banned_suicide(0, 18));
		let half = g.half_position(ADD).unwrap();
		assert_eq!(half.tile_score(18), Some((1, 2)));
		assert_eq!(half.tile_score(17), Some((1, 2)));
		assert_eq!(half.tile_score(20), Some((1, 0)));
		check_action(&g, ADD, &[17, 18]);
	}

	#[test]
	fn swap_uses_displaced_owners_and_scores_both_neighborhoods_once() {
		let mut g =
			position(D, &[(5, One, Blue), (6, Two, Blue), (7, One, Green), (8, One, Green)]);
		g.force_post_opening();
		let swap = Swap { from: 5, to: 6 };
		let sites = g.study_sites(swap);
		assert_eq!(
			sites.iter().map(|s| (s.node, s.owner)).collect::<Vec<_>>(),
			[(5, 2), (6, 1), (7, 1), (8, 1)]
		);
		check_action(&g, swap, &[5, 7]);
	}

	#[test]
	fn e_removes_surrounded_tile_before_any_flip() {
		let mut g =
			position(E, &[(18, One, Green), (0, Two, Blue), (17, Two, Blue), (19, Two, Blue)]);
		g.force_post_opening();
		g.set_current(Two);
		let step = Move { from: 19, to: 20 };
		assert!(g.half_position(step).unwrap().surrounded_nodes().contains(&18));
		check_action(&g, step, &[18]);
		assert!(g.apply(step).unwrap().flips.is_empty());
	}

	#[test]
	fn f_uses_its_own_candidates_for_origin_support_and_suicide() {
		let step = Move { from: 18, to: 0 };
		for cell in [C, D, E, F] {
			let mut g = position(cell, &[(17, One, Blue)]);
			let double = g.alloc_rings(One, &[Green, Orange], 2, 1);
			g.place_tile(18, double);
			assert_eq!(g.support_count(18), usize::from(cell != F));
			assert_eq!(g.legal_moves().contains(&step), cell != F);
			assert_eq!(g.apply(step).is_ok(), cell != F);

			let mut g = position(cell, &[(17, One, Blue)]);
			incoming(&mut g);
			assert_eq!(g.add_is_banned_suicide(0, 18), cell == F);
			assert_eq!(g.legal_actions().contains(&ADD), cell != F);
			assert_eq!(g.apply(ADD).is_ok(), cell != F);
		}
		let mut g = position(F, &[(17, Two, Blue)]);
		incoming(&mut g);
		check_action(&g, ADD, &[17, 18]);
	}

	#[test]
	fn f_diagnostic_isolates_match_loss_and_recover_has_no_receivers() {
		let mut g = position(F, &[(0, One, Blue), (17, One, Blue), (18, One, Blue)]);
		let zag = g.alloc_typed_rings(Two, &[(Blue, Zag)], 1, 1);
		g.place_tile(20, zag);
		g.force_post_opening();
		let swap = Swap { from: 17, to: 18 };
		let s = g.study_sites(swap).into_iter().find(|s| s.node == 18).unwrap();
		assert!(!s.ordinary && !s.c && s.no_penalties && s.f);
		check_action(&g, swap, &[18, 20]);
		let dead = g.alloc_tile(Two, Green, 1, 1);
		g.graveyard.push(dead);
		assert!(g.study_sites(Recover).is_empty());
	}

	#[test]
	fn e_needs_two_enemies_even_when_a_friendly_bystander_mismatches() {
		for (owner, color, score) in
			[(One, Blue, (1, 0)), (Two, Blue, (1, 2)), (Two, Green, (1, 1))]
		{
			let g = position(E, &[(17, Two, Blue), (18, One, Green), (20, owner, color)]);
			assert_eq!(g.tile_score(18), Some(score));
			assert_eq!(g.is_overwhelmed(18), owner == Two);
			assert!(!g.is_overwhelmed(17) && !g.is_overwhelmed(20));
		}
	}

	#[test]
	fn bead_necessity_uses_the_selected_cells_ordinary_failures() {
		for cell in [C, D, E, F] {
			let mut g = position(cell, &[]);
			let bead = g.alloc_typed_rings(Two, &[(Blue, Bead)], 1, 1);
			g.place_tile(17, bead);
			incoming(&mut g);
			let sites = g.study_sites(ADD);
			assert!(sites.iter().all(|s| !s.ordinary && s.failure && s.no_penalties));
			let out = g.apply(ADD).unwrap();
			assert_eq!(out.removals.len(), 2);
			for removal in out.removals {
				assert!(removal.bead_contrib);
				assert_eq!(removal.bead_needed, matches!(cell, C | E));
			}
		}
	}

	#[test]
	fn crescent_and_symmetric_zs_survive_all_reductions() {
		for cell in [C, D, E, F] {
			let mut g = position(cell, &[]);
			let target = g.alloc_tile(One, Green, 1, 1).with_emblem(Emblem::CrescentMoon);
			let zag = g.alloc_typed_rings(Two, &[(Green, Zag)], 1, 1);
			g.place_tile(17, zag);
			g.place_tile(18, target);
			assert_eq!(g.overwhelmed_nodes(), [17]);
			assert_eq!(g.emblem_triggers().crescent_saves, 1);
			g.place_tile(17, zag.with_emblem(Emblem::TwoZagZs));
			assert_eq!(g.overwhelmed_nodes(), [17, 18]);
			assert_eq!(g.tile_score(17), Some((1, 2)));
			assert_eq!(g.tile_score(18), Some((1, 2)));
			assert_eq!(g.emblem_triggers().zs_score_changes, 1);
		}
	}
}
