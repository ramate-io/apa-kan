//! Offline #134 / #135 pattern catalog for the 25-node `rosette-8` board.
//!
//! This module is **analysis-only**. It is not wired into [`crate::game::Game`]
//! scoring, search identity, or live presets. Agent A's #133 matcher can reuse
//! the same geometry later; nothing here changes #125/#126/#127 play.
//!
//! Coordinates and family expansions are taken verbatim from
//! [issue #134](https://github.com/ramate-io/apa-kan/issues/134) and
//! [issue #133](https://github.com/ramate-io/apa-kan/issues/133).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::sync::OnceLock;

use crate::board::{Board, NodeId};

/// Bitmask of occupied / required nodes. Bit `i` is node `i` (`0..=24`).
pub type Bits = u32;

/// Catalog version frozen with this analysis PR. #139 should record this id.
pub const CATALOG_VERSION: &str = "pattern-book-134-v1";

/// #134 inner ring, counterclockwise from +x.
pub const RING_I: [NodeId; 8] = [1, 3, 6, 9, 12, 16, 18, 21];
/// #134 outer tips, corresponding to [`RING_I`].
pub const RING_O: [NodeId; 8] = [24, 4, 7, 10, 13, 15, 19, 22];
/// #134 middle / spawn ring, half a sector later than I/O.
pub const RING_S: [NodeId; 8] = [2, 5, 8, 11, 14, 17, 20, 23];

/// Top home diamond (live P2 spawn). Nodes `{5,6,7,8}`.
pub const HOME_TOP: [NodeId; 4] = [5, 6, 7, 8];
/// Bottom home diamond (live P1 spawn). Nodes `{17,18,19,20}`.
pub const HOME_BOT: [NodeId; 4] = [17, 18, 19, 20];

/// Braid seed from #134: run `2–4–7` with spur `24` via `4`.
pub const BRAID_SEED: [NodeId; 4] = [2, 4, 7, 24];

/// Crescent `111100` on a 6-cycle (#133).
const CRESCENT_PATTERN: [bool; 6] = [true, true, true, true, false, false];
/// Twins `110110` on a 6-cycle (#133).
const TWINS_PATTERN: [bool; 6] = [true, true, false, true, true, false];

/// Example printed-circle skip-0 cycle from #133.
pub const EXAMPLE_CIRCLE: [NodeId; 6] = [1, 2, 4, 7, 8, 9];

/// Default public book from #134.
pub const DEFAULT_TRIPLE: [Family; 3] = [Family::Crescent, Family::Twins, Family::Constellation];

/// Seven catalog families in issue-table order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
	Crescent,
	Twins,
	Constellation,
	Crown,
	Wheel,
	Bridge,
	Braid,
}

impl Family {
	pub const ALL: [Family; 7] = [
		Family::Crescent,
		Family::Twins,
		Family::Constellation,
		Family::Crown,
		Family::Wheel,
		Family::Bridge,
		Family::Braid,
	];

	pub fn id(self) -> &'static str {
		match self {
			Family::Crescent => "crescent",
			Family::Twins => "twins",
			Family::Constellation => "constellation",
			Family::Crown => "crown",
			Family::Wheel => "wheel",
			Family::Bridge => "bridge",
			Family::Braid => "braid",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.trim().to_ascii_lowercase().as_str() {
			"crescent" => Ok(Family::Crescent),
			"twins" => Ok(Family::Twins),
			"constellation" | "cross" => Ok(Family::Constellation),
			"crown" => Ok(Family::Crown),
			"wheel" => Ok(Family::Wheel),
			"bridge" => Ok(Family::Bridge),
			"braid" => Ok(Family::Braid),
			other => Err(format!("unknown pattern family '{other}'")),
		}
	}

	pub fn expected_count(self) -> usize {
		match self {
			Family::Crescent => 48,
			Family::Twins => 24,
			Family::Constellation => 6,
			Family::Crown => 8,
			Family::Wheel => 8,
			Family::Bridge => 4,
			Family::Braid => 16,
		}
	}

	/// Short printed instruction from #134 / #133.
	pub fn instruction(self) -> &'static str {
		match self {
			Family::Crescent => "Four consecutive on one printed circle, skipping the center.",
			Family::Twins => "Two split pairs on one printed circle, skipping the center.",
			Family::Constellation => "Every other node of any one of I, S or O (both parities).",
			Family::Crown => "Three consecutive outer tips and the inner node under the middle one.",
			Family::Wheel => "Any four consecutive inner nodes, wrapping allowed.",
			Family::Bridge => "Corresponding inner and outer nodes of two opposite spokes.",
			Family::Braid => {
				"Three consecutive positions and a spur on the crossing circle (rotations and reflections of {2,4,7,24})."
			}
		}
	}

	/// OTB readability 1–5 (human-spottable without a chart). Not a play score.
	pub fn readability(self) -> f64 {
		match self {
			Family::Crescent | Family::Constellation | Family::Bridge => 5.0,
			Family::Twins | Family::Crown | Family::Wheel => 4.0,
			Family::Braid => 2.0,
		}
	}
}

/// One four-node winning mask with family provenance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatternMask {
	pub family: Family,
	pub bits: Bits,
	pub nodes: [NodeId; 4],
	/// Printed-circle index for crescent/twins; ring (0=I,1=S,2=O) for constellation; else rotation index.
	pub provenance: u8,
}

impl PatternMask {
	fn from_nodes(family: Family, mut nodes: [NodeId; 4], provenance: u8) -> Self {
		nodes.sort_unstable();
		Self { family, bits: nodes_to_bits(&nodes), nodes, provenance }
	}

	pub fn contains_center(self) -> bool {
		self.bits & 1 != 0
	}

	pub fn home_top_count(self) -> u32 {
		(self.bits & home_top_bits()).count_ones()
	}

	pub fn home_bot_count(self) -> u32 {
		(self.bits & home_bot_bits()).count_ones()
	}

	pub fn max_home_count(self) -> u32 {
		self.home_top_count().max(self.home_bot_count())
	}
}

/// Compiled catalog: 114 unique four-node masks.
#[derive(Clone, Debug)]
pub struct Catalog {
	masks: Vec<PatternMask>,
	by_family: BTreeMap<Family, Vec<usize>>,
	unique: BTreeSet<Bits>,
}

impl Catalog {
	pub fn get() -> &'static Catalog {
		static CATALOG: OnceLock<Catalog> = OnceLock::new();
		CATALOG.get_or_init(build_catalog)
	}

	pub fn masks(&self) -> &[PatternMask] {
		&self.masks
	}

	pub fn unique_count(&self) -> usize {
		self.unique.len()
	}

	pub fn family_masks(&self, family: Family) -> impl Iterator<Item = PatternMask> + '_ {
		self.by_family
			.get(&family)
			.into_iter()
			.flat_map(|idxs| idxs.iter().map(|&i| self.masks[i]))
	}

	pub fn family_count(&self, family: Family) -> usize {
		self.by_family.get(&family).map(|v| v.len()).unwrap_or(0)
	}

	pub fn family_bits(&self, family: Family) -> BTreeSet<Bits> {
		self.family_masks(family).map(|m| m.bits).collect()
	}

	pub fn union_bits<'a, I: IntoIterator<Item = &'a Family>>(
		&self,
		families: I,
	) -> BTreeSet<Bits> {
		let mut out = BTreeSet::new();
		for &f in families {
			out.extend(self.family_masks(f).map(|m| m.bits));
		}
		out
	}

	pub fn default_triple_union(&self) -> BTreeSet<Bits> {
		self.union_bits(&DEFAULT_TRIPLE)
	}
}

/// Canonical sorted family triple (alphabetical ids), as `#139` CLI wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Triple {
	pub families: [Family; 3],
}

impl Triple {
	pub fn new(a: Family, b: Family, c: Family) -> Result<Self, String> {
		if a == b || b == c || a == c {
			return Err("pattern book requires three distinct families".into());
		}
		let mut families = [a, b, c];
		families.sort_by_key(|f| f.id());
		Ok(Self { families })
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		let parts: Vec<&str> = s.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
		if parts.len() != 3 {
			return Err(format!("expected three family ids, got {s:?}"));
		}
		Self::new(Family::parse(parts[0])?, Family::parse(parts[1])?, Family::parse(parts[2])?)
	}

	pub fn id(self) -> String {
		format!("{},{},{}", self.families[0].id(), self.families[1].id(), self.families[2].id())
	}

	pub fn default_book() -> Self {
		// Alphabetical ids: constellation, crescent, twins.
		Self { families: [Family::Constellation, Family::Crescent, Family::Twins] }
	}

	pub fn is_default(self) -> bool {
		self == Self::default_book()
	}

	pub fn contains(self, f: Family) -> bool {
		self.families.contains(&f)
	}

	pub fn readability_mean(self) -> f64 {
		self.families.iter().map(|f| f.readability()).sum::<f64>() / 3.0
	}

	pub fn jaccard_distance_from_default(self) -> f64 {
		let def: BTreeSet<Family> = DEFAULT_TRIPLE.into_iter().collect();
		let me: BTreeSet<Family> = self.families.into_iter().collect();
		let inter = def.intersection(&me).count() as f64;
		let union = def.union(&me).count() as f64;
		if union == 0.0 {
			0.0
		} else {
			1.0 - inter / union
		}
	}

	pub fn distinct_from_default_count(self) -> usize {
		self.families.iter().filter(|f| !DEFAULT_TRIPLE.contains(f)).count()
	}
}

/// All 35 unordered triples of the seven families, canonical id order.
pub fn all_triples() -> Vec<Triple> {
	let fams = Family::ALL;
	let mut out = Vec::with_capacity(35);
	for i in 0..7 {
		for j in (i + 1)..7 {
			for k in (j + 1)..7 {
				let mut families = [fams[i], fams[j], fams[k]];
				families.sort_by_key(|f| f.id());
				out.push(Triple { families });
			}
		}
	}
	out.sort();
	out
}

pub fn nodes_to_bits(nodes: &[NodeId]) -> Bits {
	let mut bits = 0u32;
	for &n in nodes {
		bits |= 1u32 << n;
	}
	bits
}

pub fn bits_to_nodes(bits: Bits) -> Vec<NodeId> {
	(0..25u8).filter(|&i| bits & (1u32 << i) != 0).collect()
}

pub fn bits_to_array4(bits: Bits) -> Option<[NodeId; 4]> {
	let n = bits_to_nodes(bits);
	if n.len() != 4 {
		return None;
	}
	Some([n[0], n[1], n[2], n[3]])
}

pub fn home_top_bits() -> Bits {
	nodes_to_bits(&HOME_TOP)
}

pub fn home_bot_bits() -> Bits {
	nodes_to_bits(&HOME_BOT)
}

/// Live engine assignment from `rosette-8.toml`: P1 bottom, P2 top.
///
/// Issue #135's parenthetical P1=`{5,6,7,8}` inverts these labels. The node
/// *sets* are the same; fortress-by-player uses the engine assignment.
pub fn p1_home_bits(board: &Board) -> Bits {
	nodes_to_bits(board.team_spawns(0))
}

pub fn p2_home_bits(board: &Board) -> Bits {
	nodes_to_bits(board.team_spawns(1))
}

/// Skip node 0 on a generating-circle cycle and keep cyclic order (#133).
pub fn skip0_cycle(cycle: &[NodeId]) -> Vec<NodeId> {
	cycle.iter().copied().filter(|&n| n != 0).collect()
}

/// Eight generating-circle 6-cycles used for crescent / twins.
pub fn printed_circle_cycles(board: &Board) -> Vec<Vec<NodeId>> {
	(0..board.circle_count() as u8)
		.map(|c| skip0_cycle(board.circle_cycle(c)))
		.collect()
}

fn rotate6(pat: [bool; 6], k: usize) -> [bool; 6] {
	let mut out = [false; 6];
	for i in 0..6 {
		out[i] = pat[(i + k) % 6];
	}
	out
}

fn mask_from_pattern(cycle: &[NodeId], pat: [bool; 6]) -> [NodeId; 4] {
	let mut nodes = [0u8; 4];
	let mut w = 0usize;
	for i in 0..6 {
		if pat[i] {
			nodes[w] = cycle[i];
			w += 1;
		}
	}
	debug_assert_eq!(w, 4);
	nodes
}

fn distinct_rotations(pat: [bool; 6]) -> Vec<[bool; 6]> {
	let mut seen = BTreeSet::new();
	let mut out = Vec::new();
	for k in 0..6 {
		let r = rotate6(pat, k);
		if seen.insert(r) {
			out.push(r);
		}
	}
	out
}

/// 16 board automorphisms: 8 rotations of 45° and 8 reflections (#134/#135).
///
/// Issue #135 says "D4 symmetry orbits" while also requiring "eight rotations
/// and their reflections". That is the octagonal dihedral group of order 16
/// (D8 in the 2n convention, D_8 in the n-gon convention). We use all 16.
pub fn board_automorphisms(board: &Board) -> Result<Vec<Vec<NodeId>>, String> {
	let tol = board.construction_radius() * 2.0e-5;
	let mut maps = Vec::with_capacity(16);
	for k in 0..8 {
		let radians = (k as f64) * PI / 4.0;
		let map = board
			.rotation_map(radians, tol)
			.ok_or_else(|| format!("rotation {k}*45° does not map rosette-8 nodes to nodes"))?;
		maps.push(map);
	}
	for k in 0..8 {
		let angle = (k as f64) * PI / 8.0;
		maps.push(reflection_map(board, angle, tol)?);
	}
	let unique: BTreeSet<&[NodeId]> = maps.iter().map(|m| m.as_slice()).collect();
	if unique.len() != 16 {
		return Err(format!("expected 16 distinct automorphisms, got {}", unique.len()));
	}
	Ok(maps)
}

fn reflection_map(board: &Board, axis_from_x: f64, tol: f64) -> Result<Vec<NodeId>, String> {
	let n = board.node_count();
	let mut map = vec![0u8; n];
	let mut used = vec![false; n];
	let (s, c) = axis_from_x.sin_cos();
	for i in 0..n {
		let p = board.position(i as NodeId);
		let dot = p[0] * c + p[1] * s;
		let q = [2.0 * dot * c - p[0], 2.0 * dot * s - p[1]];
		let mut best = 0usize;
		let mut best_d = f64::INFINITY;
		for j in 0..n {
			let r = board.position(j as NodeId);
			let dx = r[0] - q[0];
			let dy = r[1] - q[1];
			let d = dx * dx + dy * dy;
			if d < best_d {
				best_d = d;
				best = j;
			}
		}
		if best_d.sqrt() > tol {
			return Err(format!(
				"reflection over {axis_from_x:.4} rad: node {i} image not on a node (d={})",
				best_d.sqrt()
			));
		}
		if used[best] {
			return Err(format!("reflection over {axis_from_x:.4} rad: collision at node {best}"));
		}
		used[best] = true;
		map[i] = best as NodeId;
	}
	Ok(map)
}

pub fn map_bits(bits: Bits, map: &[NodeId]) -> Bits {
	let mut out = 0u32;
	for i in 0..25u8 {
		if bits & (1u32 << i) != 0 {
			out |= 1u32 << map[i as usize];
		}
	}
	out
}

pub fn orbit_bits(bits: Bits, maps: &[Vec<NodeId>]) -> BTreeSet<Bits> {
	maps.iter().map(|m| map_bits(bits, m)).collect()
}

pub fn canonical_bits(bits: Bits, maps: &[Vec<NodeId>]) -> Bits {
	orbit_bits(bits, maps).into_iter().next().unwrap_or(bits)
}

/// All-pairs unique-neighbor graph distances on `rosette-8`.
pub fn all_pairs_distance(board: &Board) -> [[u8; 25]; 25] {
	let n = board.node_count();
	debug_assert_eq!(n, 25);
	let mut dist = [[u8::MAX; 25]; 25];
	for s in 0..n {
		dist[s][s] = 0;
		let mut q = std::collections::VecDeque::new();
		q.push_back(s);
		while let Some(u) = q.pop_front() {
			let du = dist[s][u];
			for &v in board.neighbors(u as NodeId) {
				let v = v as usize;
				if dist[s][v] == u8::MAX {
					dist[s][v] = du + 1;
					q.push_back(v);
				}
			}
		}
	}
	dist
}

pub fn mask_pairwise_stats(nodes: [NodeId; 4], dist: &[[u8; 25]; 25]) -> (u8, f64) {
	let mut max_d = 0u8;
	let mut sum = 0u32;
	let mut n = 0u32;
	for i in 0..4 {
		for j in (i + 1)..4 {
			let d = dist[nodes[i] as usize][nodes[j] as usize];
			max_d = max_d.max(d);
			sum += u32::from(d);
			n += 1;
		}
	}
	(max_d, f64::from(sum) / f64::from(n.max(1)))
}

fn build_catalog() -> Catalog {
	let board = Board::rosette_8();
	let maps = match board_automorphisms(&board) {
		Ok(m) => m,
		Err(e) => panic!("rosette-8 automorphisms: {e}"),
	};
	let mut masks = Vec::with_capacity(114);
	let mut seen = BTreeSet::new();

	let push = |masks: &mut Vec<PatternMask>, seen: &mut BTreeSet<Bits>, m: PatternMask| {
		if seen.insert(m.bits) {
			masks.push(m);
		} else {
			// Duplicate within a family is collapsed; cross-family collision is
			// reported by tests (expected: none).
			let existing = masks.iter().find(|e| e.bits == m.bits).copied();
			if let Some(e) = existing {
				if e.family == m.family {
					return;
				}
			}
			masks.push(m);
		}
	};

	// Crescent + twins from printed circles (#133).
	let cycles = printed_circle_cycles(&board);
	let cres_pats = distinct_rotations(CRESCENT_PATTERN);
	let twin_pats = distinct_rotations(TWINS_PATTERN);
	for (ci, cycle) in cycles.iter().enumerate() {
		assert_eq!(cycle.len(), 6, "skip-0 printed circle is a 6-cycle");
		for pat in &cres_pats {
			push(
				&mut masks,
				&mut seen,
				PatternMask::from_nodes(Family::Crescent, mask_from_pattern(cycle, *pat), ci as u8),
			);
		}
		for pat in &twin_pats {
			push(
				&mut masks,
				&mut seen,
				PatternMask::from_nodes(Family::Twins, mask_from_pattern(cycle, *pat), ci as u8),
			);
		}
	}

	// Constellation: every other node of I, S, or O, both parities (#134).
	for (ri, ring) in [RING_I, RING_S, RING_O].into_iter().enumerate() {
		for parity in 0..2u8 {
			let nodes = [
				ring[parity as usize],
				ring[parity as usize + 2],
				ring[parity as usize + 4],
				ring[parity as usize + 6],
			];
			push(
				&mut masks,
				&mut seen,
				PatternMask::from_nodes(Family::Constellation, nodes, (ri as u8) * 2 + parity),
			);
		}
	}

	// Crown: O[i-1], O[i], O[i+1], I[i].
	for i in 0..8usize {
		let nodes = [RING_O[(i + 7) % 8], RING_O[i], RING_O[(i + 1) % 8], RING_I[i]];
		push(&mut masks, &mut seen, PatternMask::from_nodes(Family::Crown, nodes, i as u8));
	}

	// Wheel: four consecutive inner nodes, wrapping.
	for i in 0..8usize {
		let nodes = [RING_I[i], RING_I[(i + 1) % 8], RING_I[(i + 2) % 8], RING_I[(i + 3) % 8]];
		push(&mut masks, &mut seen, PatternMask::from_nodes(Family::Wheel, nodes, i as u8));
	}

	// Bridge: I[i], O[i], I[i+4], O[i+4] — four distinct, i and i+4 coincide.
	for i in 0..4usize {
		let nodes = [RING_I[i], RING_O[i], RING_I[i + 4], RING_O[i + 4]];
		push(&mut masks, &mut seen, PatternMask::from_nodes(Family::Bridge, nodes, i as u8));
	}

	// Braid: eight rotations and their reflections of {2,4,7,24}.
	let seed = nodes_to_bits(&BRAID_SEED);
	let mut braid_orbit: Vec<Bits> = orbit_bits(seed, &maps).into_iter().collect();
	braid_orbit.sort_unstable();
	for (bi, bits) in braid_orbit.into_iter().enumerate() {
		let Some(nodes) = bits_to_array4(bits) else {
			continue;
		};
		push(&mut masks, &mut seen, PatternMask::from_nodes(Family::Braid, nodes, bi as u8));
	}

	masks.sort_by_key(|m| (m.family, m.nodes, m.provenance));
	let mut by_family: BTreeMap<Family, Vec<usize>> = BTreeMap::new();
	let mut unique = BTreeSet::new();
	for (i, m) in masks.iter().enumerate() {
		by_family.entry(m.family).or_default().push(i);
		unique.insert(m.bits);
	}
	Catalog { masks, by_family, unique }
}

/// Cross (#134) is constellation on I: every other inner node, both parities.
pub fn cross_bits() -> BTreeSet<Bits> {
	let mut out = BTreeSet::new();
	for parity in 0..2usize {
		out.insert(nodes_to_bits(&[
			RING_I[parity],
			RING_I[parity + 2],
			RING_I[parity + 4],
			RING_I[parity + 6],
		]));
	}
	out
}

/// Of C(6,3)=20 three-tile subsets on one printed circle, how many have two
/// geometric finishes vs none (#133: 18 with two, 2 with none).
pub fn circle_three_tile_oracle(cycle: &[NodeId], circle_masks: &[Bits]) -> (usize, usize, usize) {
	assert_eq!(cycle.len(), 6);
	let mut two = 0usize;
	let mut zero = 0usize;
	let mut other = 0usize;
	for a in 0..6 {
		for b in (a + 1)..6 {
			for c in (b + 1)..6 {
				let three = (1u32 << cycle[a]) | (1u32 << cycle[b]) | (1u32 << cycle[c]);
				let mut finishes = BTreeSet::new();
				for i in 0..6 {
					if i == a || i == b || i == c {
						continue;
					}
					let cand = three | (1u32 << cycle[i]);
					if circle_masks.iter().any(|&m| m == cand) {
						finishes.insert(cycle[i]);
					}
				}
				match finishes.len() {
					2 => two += 1,
					0 => zero += 1,
					_ => other += 1,
				}
			}
		}
	}
	(two, zero, other)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;

	fn board() -> Board {
		Board::rosette_8()
	}

	#[test]
	fn published_rings_match_rosette_radii_and_toml() {
		let b = board();
		assert_eq!(b.node_count(), 25);
		assert_eq!(b.center(), 0);
		assert_eq!(b.circle_count(), 8);
		assert_eq!(b.spawns(), &RING_S);

		let r = b.construction_radius();
		let inner: Vec<NodeId> = (0..25u8)
			.filter(|&id| {
				id != 0 && (b.radius_of(id) - 2.0 * r * (3.0 * PI / 8.0).cos()).abs() < 0.05 * r
			})
			.collect();
		assert_eq!(inner, RING_I.as_slice());

		let mut outer: Vec<NodeId> = (0..25u8).filter(|&id| b.radius_of(id) > 1.6 * r).collect();
		// Canonical I/O pairing is by spoke, not by id sort.
		let mut outer_sorted = RING_O.to_vec();
		outer_sorted.sort_unstable();
		outer.sort_unstable();
		assert_eq!(outer, outer_sorted);

		for i in 0..8 {
			let inner_ang = b.position(RING_I[i])[1].atan2(b.position(RING_I[i])[0]);
			let outer_ang = b.position(RING_O[i])[1].atan2(b.position(RING_O[i])[0]);
			let mut d = (inner_ang - outer_ang).abs();
			if d > PI {
				d = 2.0 * PI - d;
			}
			assert!(d < 1e-6, "I[{i}] and O[{i}] are the same spoke, d={d}");
		}
	}

	#[test]
	fn home_diamonds_and_center() {
		let b = board();
		assert_eq!(b.center(), 0);
		assert_eq!(b.team_spawns(0), &HOME_BOT);
		assert_eq!(b.team_spawns(1), &HOME_TOP);
		assert_eq!(p1_home_bits(&b), home_bot_bits());
		assert_eq!(p2_home_bits(&b), home_top_bits());
	}

	#[test]
	fn printed_circles_skip_center_and_include_example() {
		let b = board();
		let cycles = printed_circle_cycles(&b);
		assert_eq!(cycles.len(), 8);
		for c in &cycles {
			assert_eq!(c.len(), 6);
			assert!(!c.contains(&0));
		}
		assert!(
			cycles.iter().any(|c| {
				let mut a = c.clone();
				let e = EXAMPLE_CIRCLE.to_vec();
				// Compare as cycles: rotate until first matches.
				if a[0] != e[0] {
					if let Some(i) = a.iter().position(|&n| n == e[0]) {
						a.rotate_left(i);
					}
				}
				if a == e {
					return true;
				}
				a.reverse();
				if let Some(i) = a.iter().position(|&n| n == e[0]) {
					a.rotate_left(i);
				}
				a == e
			}),
			"example circle {EXAMPLE_CIRCLE:?} must appear as a skip-0 generating cycle"
		);
		for ci in 0..8u8 {
			assert_eq!(b.circle_cycle(ci).len(), 7);
			assert!(b.circle_cycle(ci).contains(&0));
		}
	}

	#[test]
	fn family_counts_are_exact_and_union_is_114() {
		let cat = Catalog::get();
		assert_eq!(cat.unique_count(), 114, "seven families, 114 unique masks");
		assert_eq!(cat.masks().len(), 114, "families are disjoint");
		for f in Family::ALL {
			assert_eq!(cat.family_count(f), f.expected_count(), "{} count", f.id());
			for m in cat.family_masks(f) {
				assert!(!m.contains_center(), "{} mask {:?} contains center", f.id(), m.nodes);
				assert!(
					m.max_home_count() <= 2,
					"{} mask {:?} has >2 in a home diamond",
					f.id(),
					m.nodes
				);
			}
		}
		assert_eq!(cat.default_triple_union().len(), 78);
		let pairs = cat.union_bits(&[Family::Crescent, Family::Twins]);
		assert_eq!(pairs.len(), 72, "#133 72-mask baseline");
	}

	#[test]
	fn cross_collapses_into_constellation() {
		let cat = Catalog::get();
		let cross = cross_bits();
		assert_eq!(cross.len(), 2);
		let cons = cat.family_bits(Family::Constellation);
		assert!(cross.is_subset(&cons), "Cross is constellation on I");
		assert_eq!(Family::parse("cross").unwrap(), Family::Constellation);
	}

	#[test]
	fn default_triple_overlap_is_zero() {
		let cat = Catalog::get();
		let a = cat.family_bits(Family::Crescent);
		let b = cat.family_bits(Family::Twins);
		let c = cat.family_bits(Family::Constellation);
		assert!(a.is_disjoint(&b));
		assert!(a.is_disjoint(&c));
		assert!(b.is_disjoint(&c));
		assert_eq!(a.len() + b.len() + c.len(), 78);
	}

	#[test]
	fn thirty_five_distinct_triples_and_canonical_ids() {
		let t = all_triples();
		assert_eq!(t.len(), 35);
		let ids: BTreeSet<String> = t.iter().map(|x| x.id()).collect();
		assert_eq!(ids.len(), 35);
		let d = Triple::default_book();
		assert_eq!(d.id(), "constellation,crescent,twins");
		assert!(d.is_default());
		assert_eq!(Triple::parse("twins,crescent,constellation").unwrap(), d);
		assert!(Triple::parse("crescent,crescent,twins").is_err());
		assert!(t.contains(&d));
	}

	#[test]
	fn example_circle_crescent_and_twins_completions() {
		let cat = Catalog::get();
		let _cycle = EXAMPLE_CIRCLE;
		// Holding 1,2,7: add 4 → crescent {1,2,4,7}; add 8 → twins {1,2,7,8}.
		let hold = nodes_to_bits(&[1, 2, 7]);
		let cres = hold | (1u32 << 4);
		let twins = hold | (1u32 << 8);
		assert!(cat.family_bits(Family::Crescent).contains(&cres));
		assert!(cat.family_bits(Family::Twins).contains(&twins));
		assert!(!cat.family_bits(Family::Crescent).contains(&hold));
		// Wraparound pair 9 and 1 across omitted center.
		let wrap = nodes_to_bits(&[9, 1, 2, 4]);
		assert!(
			cat.family_bits(Family::Crescent).contains(&wrap)
				|| cat.family_bits(Family::Twins).contains(&wrap)
				|| cat.masks().iter().any(|m| m.bits == wrap),
			"9-1 wrap pair participates in a four-node mask on the example circle"
		);
		// Extra pieces do not block: superset of a crescent still contains it.
		let extra = cres | (1u32 << 9);
		assert_eq!(extra & cres, cres);
		// Three overlapping tiles 1,2,4 alone do not win.
		let three = nodes_to_bits(&[1, 2, 4]);
		assert!(!cat.masks().iter().any(|m| m.bits & three == m.bits));
	}

	#[test]
	fn eighteen_of_twenty_three_tiles_have_two_finishes() {
		let b = board();
		let cat = Catalog::get();
		let cycles = printed_circle_cycles(&b);
		let circle_masks: Vec<Bits> = cat
			.masks()
			.iter()
			.filter(|m| m.family == Family::Crescent || m.family == Family::Twins)
			.map(|m| m.bits)
			.collect();
		let mut found = false;
		for cycle in &cycles {
			let on_circle: Vec<Bits> = circle_masks
				.iter()
				.copied()
				.filter(|m| bits_to_nodes(*m).iter().all(|n| cycle.contains(n)))
				.collect();
			let (two, zero, other) = circle_three_tile_oracle(cycle, &on_circle);
			if cycle[..] == EXAMPLE_CIRCLE[..]
				|| cycle.iter().copied().collect::<BTreeSet<_>>()
					== EXAMPLE_CIRCLE.iter().copied().collect()
			{
				assert_eq!((two, zero, other), (18, 2, 0), "example circle oracle");
				found = true;
			}
			assert_eq!((two, zero, other), (18, 2, 0), "every printed circle: {cycle:?}");
		}
		assert!(
			found
				|| cycles.iter().any(|c| {
					let mut s: Vec<_> = c.clone();
					s.sort();
					let mut e = EXAMPLE_CIRCLE.to_vec();
					e.sort();
					s == e
				})
		);
	}

	#[test]
	fn each_noncentral_node_in_twelve_pairs_masks() {
		let cat = Catalog::get();
		let pairs = cat.union_bits(&[Family::Crescent, Family::Twins]);
		assert_eq!(pairs.len(), 72);
		for n in 1..25u8 {
			let hits = pairs.iter().filter(|&&m| m & (1u32 << n) != 0).count();
			assert_eq!(hits, 12, "node {n} in 12 of 72 crescent/twins masks");
		}
		let center_hits = pairs.iter().filter(|&&m| m & 1 != 0).count();
		assert_eq!(center_hits, 0);
	}

	#[test]
	fn braid_orbit_is_sixteen_and_uses_board_automorphisms() {
		let b = board();
		let maps = board_automorphisms(&b).unwrap();
		assert_eq!(maps.len(), 16);
		assert_eq!(maps[0], (0..25u8).collect::<Vec<_>>(), "rotation 0 is identity");
		let seed = nodes_to_bits(&BRAID_SEED);
		let orbit = orbit_bits(seed, &maps);
		assert_eq!(orbit.len(), 16);
		assert_eq!(Catalog::get().family_count(Family::Braid), 16);
		// Spur geometry: 4 is the junction of run 2–4–7 and spur 24.
		let nbrs = b.neighbors(4);
		assert!(nbrs.contains(&2) && nbrs.contains(&7) && nbrs.contains(&24), "{nbrs:?}");
	}

	#[test]
	fn automorphisms_preserve_adjacency_and_fix_center() {
		let b = board();
		let maps = board_automorphisms(&b).unwrap();
		assert_eq!(maps.len(), 16);
		for map in &maps {
			assert_eq!(map[0], 0, "center is fixed");
			for id in 0..25u8 {
				let mut nbs: Vec<NodeId> =
					b.neighbors(id).iter().map(|&n| map[n as usize]).collect();
				let mut rnbs: Vec<NodeId> = b.neighbors(map[id as usize]).to_vec();
				nbs.sort_unstable();
				rnbs.sort_unstable();
				assert_eq!(nbs, rnbs, "adjacency preserved for node {id}");
			}
		}
		// Spawn homes are a distinguished opposite pair. 180° rotation swaps them;
		// 45° rotation sends a home diamond to a geometrically similar but non-home
		// 4-set. The ≤2 home filter is therefore applied to every placement in an orbit.
		let rot180 = &maps[4];
		let mut img_top = 0u32;
		for &n in &HOME_TOP {
			img_top |= 1u32 << rot180[n as usize];
		}
		assert_eq!(img_top, home_bot_bits(), "180° swaps the two home diamonds");
	}

	#[test]
	fn crown_wheel_bridge_wraparound() {
		let cat = Catalog::get();
		// Wheel wrapping across I[7]→I[0].
		let wrap_wheel = nodes_to_bits(&[RING_I[6], RING_I[7], RING_I[0], RING_I[1]]);
		assert!(cat.family_bits(Family::Wheel).contains(&wrap_wheel));
		// Crown wrapping O around index 0.
		let wrap_crown = nodes_to_bits(&[RING_O[7], RING_O[0], RING_O[1], RING_I[0]]);
		assert!(cat.family_bits(Family::Crown).contains(&wrap_crown));
		assert_eq!(cat.family_count(Family::Bridge), 4);
		assert_eq!(cat.family_count(Family::Crown), 8);
		assert_eq!(cat.family_count(Family::Wheel), 8);
	}

	#[test]
	fn alias_parse_and_catalog_version() {
		assert_eq!(CATALOG_VERSION, "pattern-book-134-v1");
		assert_eq!(Family::parse("CONSTELLATION").unwrap().id(), "constellation");
		assert!(Family::parse("moon").is_err());
	}
}
