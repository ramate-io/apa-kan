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
