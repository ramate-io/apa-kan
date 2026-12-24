//! Pattern Maker matches ownership after all action effects. The game checks
//! the previous mover's exact claims before arming the current mover's masks.

use std::collections::BTreeSet;

use crate::board::{Board, NodeId};
use crate::game::Player;
use crate::pattern_catalog::{generate, PatternBook};

/// Bit n represents site n, including the center at bit zero.
pub type Bits = u32;
pub const HOME_BOT: [NodeId; 4] = [17, 18, 19, 20];
pub const HOME_TOP: [NodeId; 4] = [5, 6, 7, 8];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
	Crescent,
	LongCrescent,
	Twins,
	Crown,
	Braid,
	DoubleTriangle,
	Wheel,
	Fan,
}

impl Family {
	pub const ALL: [Family; 8] = [
		Self::Crescent,
		Self::LongCrescent,
		Self::Twins,
		Self::Crown,
		Self::Braid,
		Self::DoubleTriangle,
		Self::Wheel,
		Self::Fan,
	];

	pub fn id(self) -> &'static str {
		match self {
			Self::Crescent => "crescent",
			Self::LongCrescent => "long-crescent",
			Self::Twins => "twins",
			Self::Crown => "crown",
			Self::Braid => "braid",
			Self::DoubleTriangle => "double-triangle",
			Self::Wheel => "wheel",
			Self::Fan => "fan",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		Self::ALL
			.into_iter()
			.find(|f| f.id().eq_ignore_ascii_case(s.trim()))
			.ok_or_else(|| format!("unknown pattern family '{s}'"))
	}

	pub fn is_printed_circle(self) -> bool {
		matches!(self, Self::Crescent | Self::LongCrescent | Self::Twins)
	}

	pub fn short_instruction(self) -> &'static str {
		match self {
			Self::Crescent => "Four in a row on a circle (skip 0).",
			Self::LongCrescent => "Five in a row on a circle including 0.",
			Self::Twins => "Two pairs a site apart on a circle (skip 0).",
			Self::Crown => "Three outer tips and the inner under the middle.",
			Self::Braid => "Three outer tips and either shoulder between.",
			Self::DoubleTriangle => "Three outer tips and both shoulders between.",
			Self::Wheel => "Four consecutive inner sites.",
			Self::Fan => "Center and three consecutive inner sites.",
		}
	}

	pub fn glyph(self) -> &'static str {
		match self {
			Self::Crescent => "C",
			Self::LongCrescent => "L",
			Self::Twins => "Y",
			Self::Crown => "K",
			Self::Braid => "Z",
			Self::DoubleTriangle => "D",
			Self::Wheel => "O",
			Self::Fan => "F",
		}
	}

	pub fn rgb(self) -> [f32; 3] {
		match self {
			Self::Crescent | Self::LongCrescent => [0.95, 0.72, 0.18],
			Self::Twins => [0.22, 0.72, 0.78],
			Self::Crown => [0.92, 0.28, 0.38],
			Self::Braid | Self::DoubleTriangle => [0.38, 0.52, 0.94],
			Self::Wheel => [0.96, 0.52, 0.16],
			Self::Fan => [0.32, 0.78, 0.42],
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatternMask {
	pub family: Family,
	pub bits: Bits,
	/// Zero-based printed circle for circle families, rotation otherwise.
	pub provenance: u8,
}

impl PatternMask {
	pub fn from_nodes(family: Family, nodes: &[NodeId], provenance: u8) -> Self {
		Self { family, bits: nodes_to_bits(nodes), provenance }
	}

	pub fn nodes(self) -> Vec<NodeId> {
		bits_to_nodes(self.bits)
	}

	pub fn contains(self, node: NodeId) -> bool {
		self.bits & (1 << node) != 0
	}

	pub fn owned_count(self, occupied: Bits) -> u32 {
		(self.bits & occupied).count_ones()
	}

	pub fn missing(self, occupied: Bits) -> Bits {
		self.bits & !occupied
	}

	pub fn is_subset_of(self, occupied: Bits) -> bool {
		self.missing(occupied) == 0
	}
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PatternHoldState {
	pub player: Player,
	pub masks: Vec<PatternMask>,
}

impl PatternHoldState {
	/// Only the original claims can survive, even if a reply creates new ones.
	pub fn surviving(&self, occupied: Bits) -> Vec<PatternMask> {
		self.masks.iter().copied().filter(|m| m.is_subset_of(occupied)).collect()
	}

	pub fn nodes(&self) -> BTreeSet<NodeId> {
		self.masks.iter().flat_map(|m| m.nodes()).collect()
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternHit {
	pub player: Player,
	pub mask: PatternMask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternReport {
	pub winner: Option<Player>,
	pub hits: Vec<PatternHit>,
}

impl PatternReport {
	pub fn hits_for(&self, player: Player) -> impl Iterator<Item = PatternHit> + '_ {
		self.hits.iter().copied().filter(move |h| h.player == player)
	}

	pub fn families(&self) -> BTreeSet<Family> {
		self.hits.iter().map(|h| h.mask.family).collect()
	}

	pub fn winning_nodes(&self) -> BTreeSet<NodeId> {
		self.hits.iter().flat_map(|h| h.mask.nodes()).collect()
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternThreat {
	pub mask: PatternMask,
	pub missing: NodeId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternGeometryError {
	pub message: String,
}

impl std::fmt::Display for PatternGeometryError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.message)
	}
}

impl std::error::Error for PatternGeometryError {}

impl From<PatternGeometryError> for String {
	fn from(e: PatternGeometryError) -> Self {
		e.message
	}
}

/// Compiled once per game. Each side's list already excludes all shapes
/// touching that side's home, even if those sites are currently empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternSet {
	masks: [Vec<PatternMask>; 2],
	identity: u64,
}

impl PatternSet {
	pub fn compile(board: &Board, book: PatternBook) -> Result<Self, PatternGeometryError> {
		let shapes = generate(board, book)?;
		let masks = std::array::from_fn(|team| {
			let home = nodes_to_bits(board.team_spawns(team));
			shapes.iter().copied().filter(|m| m.bits & home == 0).collect::<Vec<_>>()
		});
		// Fingerprint both sides' ordered masks for the search cache.
		let mut identity = 0xcbf29ce484222325_u64;
		for mask in masks.iter().flatten() {
			for byte in mask.family.id().bytes().chain(mask.bits.to_le_bytes()) {
				identity = (identity ^ byte as u64).wrapping_mul(0x100000001b3);
			}
		}
		Ok(Self { masks, identity })
	}

	pub fn identity(&self) -> u64 {
		self.identity
	}

	pub fn masks(&self, player: Player) -> &[PatternMask] {
		&self.masks[player.index()]
	}

	pub fn matches(&self, player: Player, occupied: Bits) -> Vec<PatternMask> {
		self.masks(player)
			.iter()
			.copied()
			.filter(|m| m.is_subset_of(occupied))
			.collect()
	}

	pub fn threats(&self, player: Player, occupied: Bits) -> Vec<PatternThreat> {
		self.masks(player)
			.iter()
			.filter_map(|&mask| {
				let missing = mask.missing(occupied);
				missing
					.is_power_of_two()
					.then(|| PatternThreat { mask, missing: missing.trailing_zeros() as NodeId })
			})
			.collect()
	}
}

pub fn nodes_to_bits(nodes: &[NodeId]) -> Bits {
	nodes.iter().fold(0, |bits, &n| bits | (1 << n))
}

pub fn bits_to_nodes(mut bits: Bits) -> Vec<NodeId> {
	let mut nodes = Vec::with_capacity(bits.count_ones() as usize);
	while bits != 0 {
		nodes.push(bits.trailing_zeros() as NodeId);
		bits &= bits - 1;
	}
	nodes
}

pub fn occupancy_bits<'a>(
	tiles: impl IntoIterator<Item = &'a (NodeId, u32, Player)>,
	player: Player,
) -> Bits {
	occupancy_from_board(tiles.into_iter().map(|&(node, _, owner)| (node, owner)), player)
}

pub fn occupancy_from_board(
	tiles: impl IntoIterator<Item = (NodeId, Player)>,
	player: Player,
) -> Bits {
	tiles
		.into_iter()
		.filter(|&(n, owner)| owner == player && n < 32)
		.fold(0, |bits, (n, _)| bits | (1 << n))
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	use crate::pattern_catalog::{card_example, PatternBook::*, RING_I, RING_O, RING_S};
	use Family::*;
	use Player::{One, Two};

	fn compile(book: PatternBook) -> PatternSet {
		PatternSet::compile(&Board::rosette_8(), book).unwrap()
	}

	#[test]
	fn books_are_stable_distinct_and_home_symmetric() {
		assert_ne!(compile(Classic).identity(), compile(Developed).identity());
		for (book, total, counts) in
			[(Classic, 64, [28, 12, 5, 10, 4, 5]), (Developed, 55, [24, 12, 5, 5, 4, 5])]
		{
			assert_eq!(PatternBook::parse(book.id()), Ok(book));
			let set = compile(book);
			assert_eq!(set, compile(book));
			for (player, home) in [(One, HOME_BOT), (Two, HOME_TOP)] {
				let masks = set.masks(player);
				assert_eq!(masks.len(), total);
				assert_eq!(masks.iter().map(|m| m.bits).collect::<BTreeSet<_>>().len(), total);
				for (family, count) in book.families().into_iter().zip(counts) {
					assert_eq!(Family::parse(family.id()), Ok(family));
					assert_eq!(masks.iter().filter(|m| m.family == family).count(), count);
				}
				for mask in masks {
					assert_eq!(mask.bits & nodes_to_bits(&home), 0);
					let five = matches!(mask.family, LongCrescent | DoubleTriangle);
					assert_eq!(mask.bits.count_ones(), if five { 5 } else { 4 });
					assert_eq!(mask.contains(0), matches!(mask.family, LongCrescent | Fan));
					// In particular no Developed five contains any winning four.
					assert_eq!(set.matches(player, mask.bits), [*mask]);
				}
			}
			let mut opposite = [0; 25];
			for ring in [RING_I, RING_O, RING_S] {
				for (i, n) in ring.into_iter().enumerate() {
					opposite[n as usize] = ring[(i + 4) % 8];
				}
			}
			for m in set.masks(One) {
				let rotated =
					m.nodes().iter().fold(0, |bits, &n| bits | (1 << opposite[n as usize]));
				assert!(set.masks(Two).iter().any(|r| r.bits == rotated && r.family == m.family));
			}
		}
		assert!(PatternBook::parse("random").is_err());
		assert!(PatternBook::parse("crescent,twins,crown").is_err());
		assert!(PatternSet::compile(
			&Board::rosette_8().with_team_spawns([vec![], vec![]]),
			Classic
		)
		.is_err());
	}

	#[test]
	fn developed_examples_and_their_classic_subsets() {
		let classic = compile(Classic);
		let developed = compile(Developed);
		for family in Family::ALL {
			let nodes = card_example(family);
			let bits = nodes_to_bits(&nodes);
			for (book, set) in [(Classic, &classic), (Developed, &developed)] {
				let exact = set
					.matches(One, bits)
					.into_iter()
					.any(|m| m.family == family && m.nodes() == nodes);
				assert_eq!(exact, book.families().contains(&family));
				// All illustrations happen to touch P2 home.
				assert!(set.matches(Two, bits).is_empty());
			}
		}
		let classic_subsets = |nodes: &[NodeId]| {
			classic
				.matches(One, nodes_to_bits(nodes))
				.iter()
				.map(|m| (m.family, m.nodes()))
				.collect::<BTreeSet<_>>()
		};
		assert_eq!(
			classic_subsets(&[0, 1, 2, 4, 7]),
			BTreeSet::from([(Crescent, vec![1, 2, 4, 7])])
		);
		assert_eq!(
			classic_subsets(&[2, 4, 5, 7, 24]),
			BTreeSet::from([(Braid, vec![2, 4, 7, 24]), (Braid, vec![4, 5, 7, 24])])
		);
	}

	#[test]
	fn wraps_gaps_and_center() {
		let classic = compile(Classic);
		let developed = compile(Developed);
		let has = |set: &PatternSet, family, nodes: &[NodeId]| {
			set.matches(One, nodes_to_bits(nodes)).iter().any(|m| m.family == family)
		};
		assert!(has(&classic, Crescent, &[8, 9, 1, 2]));
		assert!(has(&developed, LongCrescent, &[8, 9, 0, 1, 2]));
		assert!(!has(&developed, LongCrescent, &[1, 2, 4, 7, 8]));
		assert!(!has(&classic, Crescent, &[1, 2, 4, 8]));
		assert!(!has(&classic, Twins, &[1, 2, 4, 8]));
		assert!(has(&classic, Wheel, &[21, 1, 3, 6]));
		assert!(has(&developed, Fan, &[0, 21, 1, 3]));
		assert!(!has(&developed, Fan, &[0, 21, 1, 6]));
		assert!(has(&developed, DoubleTriangle, &[22, 24, 4, 23, 2]));
	}

	#[test]
	fn every_single_missing_site_is_a_threat_even_at_zero() {
		for set in [compile(Classic), compile(Developed)] {
			for player in [One, Two] {
				for &mask in set.masks(player) {
					assert!(set.matches(player, Bits::MAX).contains(&mask));
					assert!(!set.threats(player, mask.bits).iter().any(|t| t.mask == mask));
					for missing in mask.nodes() {
						let owned = mask.bits ^ (1 << missing);
						assert_eq!(mask.owned_count(owned), mask.bits.count_ones() - 1);
						assert_eq!(mask.missing(owned), 1 << missing);
						assert!(set
							.threats(player, owned)
							.contains(&PatternThreat { mask, missing }));
						let two_short = owned & (owned - 1);
						assert!(!set.threats(player, two_short).iter().any(|t| t.mask == mask));
					}
				}
			}
		}
	}

	#[test]
	fn only_original_masks_survive_even_with_new_occupants() {
		let set = compile(Classic);
		let pending = PatternHoldState {
			player: One,
			masks: set.matches(One, nodes_to_bits(&[2, 4, 5, 7, 24])),
		};
		assert_eq!(pending.masks.len(), 2);
		let reply = [(2, 1, Two), (4, 2, One), (5, 3, One), (7, 4, One), (24, 5, One)];
		let survivors = pending.surviving(occupancy_bits(&reply, One));
		assert_eq!(survivors.len(), 1);
		assert_eq!(survivors[0].nodes(), [4, 5, 7, 24]);
		assert!(pending.surviving(nodes_to_bits(&[2, 4, 5, 24])).is_empty());
		let replacement = nodes_to_bits(&[22, 23, 24, 4]);
		assert_eq!(set.matches(One, replacement)[0].family, Braid);
		assert!(pending.surviving(replacement).is_empty());
	}
}
