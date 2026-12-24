//! The two public Pattern Maker books and their Rosette 8 geometry.

use std::collections::BTreeSet;

use crate::board::{Board, NodeId};
use crate::pattern::{
	nodes_to_bits, Family, PatternGeometryError, PatternMask, HOME_BOT, HOME_TOP,
};

pub const CATALOG_VERSION: &str = "pattern-maker-160-v1";
pub const RING_I: [NodeId; 8] = [1, 3, 6, 9, 12, 16, 18, 21];
pub const RING_O: [NodeId; 8] = [24, 4, 7, 10, 13, 15, 19, 22];
/// Shoulder i lies between tips i and i+1.
pub const RING_S: [NodeId; 8] = [2, 5, 8, 11, 14, 17, 20, 23];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PatternBook {
	Classic,
	Developed,
}

impl PatternBook {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.trim().to_ascii_lowercase().as_str() {
			"classic" => Ok(Self::Classic),
			"developed" => Ok(Self::Developed),
			_ => Err(format!("unknown pattern book '{s}' (expected classic or developed)")),
		}
	}

	pub fn id(self) -> &'static str {
		match self {
			Self::Classic => "classic",
			Self::Developed => "developed",
		}
	}

	pub fn families(self) -> [Family; 6] {
		use Family::*;
		match self {
			Self::Classic => [Crescent, Twins, Crown, Braid, Wheel, Fan],
			Self::Developed => [LongCrescent, Twins, Crown, DoubleTriangle, Wheel, Fan],
		}
	}
}

/// Representative shapes for the illustrated cards, all eligible for P1.
pub fn card_example(family: Family) -> Vec<NodeId> {
	use Family::*;
	match family {
		Crescent => vec![1, 2, 4, 7],
		LongCrescent => vec![0, 1, 2, 4, 7],
		Twins => vec![1, 4, 7, 9],
		Crown => vec![3, 4, 7, 24],
		Braid => vec![2, 4, 7, 24],
		DoubleTriangle => vec![2, 4, 5, 7, 24],
		Wheel => vec![1, 3, 6, 9],
		Fan => vec![0, 1, 3, 6],
	}
}

pub(crate) fn generate(
	board: &Board,
	book: PatternBook,
) -> Result<Vec<PatternMask>, PatternGeometryError> {
	use Family::*;
	if board.node_count() != 25
		|| board.center() != 0
		|| board.circle_count() != 8
		|| nodes_to_bits(board.inner_ring()) != nodes_to_bits(&RING_I)
		|| nodes_to_bits(board.team_spawns(0)) != nodes_to_bits(&HOME_BOT)
		|| nodes_to_bits(board.team_spawns(1)) != nodes_to_bits(&HOME_TOP)
	{
		return Err(PatternGeometryError {
			message: "Pattern Maker requires Rosette 8 with the standard home diamonds".into(),
		});
	}

	let mut masks = Vec::new();
	let mut seen = BTreeSet::new();
	// Family order is also card order. The first generator of a site set
	// supplies its provenance (Twins repeats at an offset of three).
	for family in book.families() {
		for i in 0..8 {
			let mut add = |nodes: &[NodeId]| {
				let mask = PatternMask::from_nodes(family, nodes, i as u8);
				if seen.insert(mask.bits) {
					masks.push(mask);
				}
			};
			let prev = (i + 7) % 8;
			let next = (i + 1) % 8;
			let [a, b, c] = [RING_O[prev], RING_O[i], RING_O[next]];
			let inner = |offset: usize| RING_I[(i + offset) % 8];
			match family {
				Crescent | LongCrescent | Twins => {
					let circle = board.circle_cycle(i as u8);
					if circle.len() != 7 || !circle.contains(&0) {
						return Err(PatternGeometryError {
							message: format!("expected seven sites including 0 on circle {i}"),
						});
					}
					let cycle: Vec<_> = circle
						.iter()
						.copied()
						.filter(|&n| n != 0 || family == LongCrescent)
						.collect();
					for start in 0..cycle.len() {
						let site = |offset: usize| cycle[(start + offset) % cycle.len()];
						if family == LongCrescent {
							let run = [site(0), site(1), site(2), site(3), site(4)];
							if run.contains(&0) {
								add(&run);
							}
						} else if family == Twins {
							add(&[site(0), site(1), site(3), site(4)]);
						} else {
							add(&[site(0), site(1), site(2), site(3)]);
						}
					}
				}
				Crown => add(&[a, b, c, inner(0)]),
				Braid => {
					add(&[a, b, c, RING_S[prev]]);
					add(&[a, b, c, RING_S[i]]);
				}
				DoubleTriangle => add(&[a, b, c, RING_S[prev], RING_S[i]]),
				Wheel => add(&[inner(0), inner(1), inner(2), inner(3)]),
				Fan => add(&[0, inner(0), inner(1), inner(2)]),
			}
		}
	}
	Ok(masks)
}
