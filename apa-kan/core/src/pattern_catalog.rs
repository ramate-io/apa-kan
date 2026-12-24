//! Data-driven 7-family pattern catalog for `--ruleset pattern-book` (#134).
//!
//! Masks are compiled once for `rosette-8` and consumed by the #133 matcher
//! via [`crate::pattern::PatternSet::from_masks`]. Family IDs, ring tables,
//! and expansions match PR #143 / issues #133–#135. Live defaults,
//! `capture-e`, `capture-simple`, and `pattern-pairs` do not use this module.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::sync::OnceLock;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::board::{Board, NodeId};
use crate::pattern::{
	bits_to_nodes, nodes_to_bits, printed_circle_cycles, Bits, Family, PatternGeometryError,
	PatternMask, PatternSet, HOME_BOT, HOME_TOP,
};

/// Catalog version frozen with this PR. Replay stores this id so a later
/// catalog cannot silently reroll historical books.
pub const CATALOG_VERSION: &str = "pattern-book-134-v1";

/// XOR mixed into the match seed for the book-selection stream. Distinct from
/// [`crate::bench_log::SEARCH_RNG_XOR`] and from the deal's `StdRng(seed)`.
pub const BOOK_RNG_XOR: u64 = 0x0134_B00C_CA7A_1067;

/// #134 inner ring, counterclockwise from +x.
pub const RING_I: [NodeId; 8] = [1, 3, 6, 9, 12, 16, 18, 21];
/// #134 outer tips, corresponding to [`RING_I`].
pub const RING_O: [NodeId; 8] = [24, 4, 7, 10, 13, 15, 19, 22];
/// #134 middle / spawn ring, half a sector later than I/O.
pub const RING_S: [NodeId; 8] = [2, 5, 8, 11, 14, 17, 20, 23];

/// Braid seed from #134: run `2–4–7` with spur `24` via `4`.
pub const BRAID_SEED: [NodeId; 4] = [2, 4, 7, 24];

/// Crescent `111100` on a 6-cycle (#133).
const CRESCENT_PATTERN: [bool; 6] = [true, true, true, true, false, false];
/// Twins `110110` on a 6-cycle (#133).
const TWINS_PATTERN: [bool; 6] = [true, true, false, true, true, false];

/// Default public book from #134 (issue-table order). Canonical id order is
/// alphabetical: `constellation,crescent,twins`.
pub const DEFAULT_TRIPLE: [Family; 3] = [Family::Crescent, Family::Twins, Family::Constellation];

/// Challenger triple from #135, used as a second playable pack.
pub const CHALLENGER_TRIPLE: [Family; 3] = [Family::Bridge, Family::Constellation, Family::Wheel];

/// Representative four-node mask drawn on each family's illustrated card.
pub fn card_example(family: Family) -> [NodeId; 4] {
	match family {
		Family::Crescent => [1, 2, 4, 7],
		Family::Twins => [1, 2, 7, 8],
		Family::Constellation => [1, 6, 12, 18],
		Family::Crown => [1, 4, 22, 24],
		Family::Wheel => [1, 3, 6, 9],
		Family::Bridge => [1, 12, 13, 24],
		Family::Braid => BRAID_SEED,
	}
}

/// Canonical sorted three-card book. Order of input IDs never affects rules
/// or search: families are sorted by [`Family::id`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatternBook {
	pub families: [Family; 3],
}

impl PatternBook {
	pub fn new(a: Family, b: Family, c: Family) -> Result<Self, String> {
		if a == b || b == c || a == c {
			return Err("pattern book requires three distinct canonical cards".into());
		}
		let mut families = [a, b, c];
		families.sort_by_key(|f| f.id());
		Ok(Self { families })
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		let trimmed = s.trim();
		if trimmed.eq_ignore_ascii_case("random") {
			return Err(
				"pass --pattern-book random as the whole value; a triple cannot mix random".into(),
			);
		}
		let parts: Vec<&str> =
			trimmed.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
		if parts.len() != 3 {
			return Err(format!(
				"pattern book requires three distinct cards, got {s:?} (expected e.g. crescent,twins,constellation)"
			));
		}
		Self::new(Family::parse(parts[0])?, Family::parse(parts[1])?, Family::parse(parts[2])?)
	}

	/// Parse a CLI value: `random` or a comma triple. Equivalent aliases
	/// (`cross` → constellation) are canonicalized; repeats after aliasing fail.
	pub fn parse_spec(s: &str) -> Result<PatternBookSpec, String> {
		if s.trim().eq_ignore_ascii_case("random") {
			return Ok(PatternBookSpec::Random);
		}
		Ok(PatternBookSpec::Explicit(Self::parse(s)?))
	}

	pub fn id(self) -> String {
		format!("{},{},{}", self.families[0].id(), self.families[1].id(), self.families[2].id())
	}

	pub fn default_book() -> Self {
		Self { families: [Family::Constellation, Family::Crescent, Family::Twins] }
	}

	pub fn challenger() -> Self {
		Self { families: [Family::Bridge, Family::Constellation, Family::Wheel] }
	}

	pub fn is_default(self) -> bool {
		self == Self::default_book()
	}

	pub fn contains(self, f: Family) -> bool {
		self.families.contains(&f)
	}

	pub fn display_names(self) -> String {
		format!("{}/{}/{}", self.families[0].id(), self.families[1].id(), self.families[2].id())
	}
}

impl Default for PatternBook {
	fn default() -> Self {
		Self::default_book()
	}
}

/// CLI selection: an explicit canonical triple, or a deferred random draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternBookSpec {
	Explicit(PatternBook),
	Random,
}

/// All 35 unordered triples of the seven families, canonical id order.
pub fn all_triples() -> Vec<PatternBook> {
	let fams = Family::ALL;
	let mut out = Vec::with_capacity(35);
	for i in 0..7 {
		for j in (i + 1)..7 {
			for k in (j + 1)..7 {
				out.push(
					PatternBook::new(fams[i], fams[j], fams[k])
						.expect("index triples are distinct"),
				);
			}
		}
	}
	out.sort();
	out
}

/// Mix the match seed into a stream that is independent of the deal RNG
/// (`StdRng::seed_from_u64(seed)` in [`crate::deck`]).
pub fn book_rng_seed(match_seed: u64) -> u64 {
	splitmix64(match_seed ^ BOOK_RNG_XOR)
}

fn splitmix64(mut z: u64) -> u64 {
	z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
	z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
	z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
	z ^ (z >> 31)
}

/// Uniform draw from the 35 unordered triples, using [`book_rng_seed`].
pub fn select_random_book(match_seed: u64) -> PatternBook {
	let triples = all_triples();
	debug_assert_eq!(triples.len(), 35);
	let mut rng = StdRng::seed_from_u64(book_rng_seed(match_seed));
	let idx = rng.gen_range(0..triples.len());
	triples[idx]
}

/// If `rules.pattern_book_random`, draw the book from `seed` and freeze the
/// resolved triple. Deal RNG is not consulted.
pub fn resolve_pattern_book(rules: &mut crate::game::RuleSet, seed: u64) {
	if !rules.pattern_book_random {
		return;
	}
	let book = select_random_book(seed);
	rules.pattern_book = Some(book);
	rules.pattern_book_random = false;
}

/// Compiled catalog: 114 unique four-node masks across seven families.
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

	/// Matcher set for a public book: union of the three cards.
	pub fn pattern_set(&self, book: PatternBook) -> PatternSet {
		let mut masks = Vec::new();
		for f in book.families {
			masks.extend(self.family_masks(f));
		}
		PatternSet::from_masks(masks)
	}

	/// Compile a book on `board`. Non-rosette geometry is rejected rather
	/// than silently using hardcoded ring IDs.
	pub fn compile_book(
		board: &Board,
		book: PatternBook,
	) -> Result<PatternSet, PatternGeometryError> {
		verify_rosette_8(board)?;
		// Crescent/twins are derived from generating circles; other families
		// use the frozen ring tables, which only match rosette-8.
		let _ = printed_circle_cycles(board)?;
		Ok(Self::get().pattern_set(book))
	}
}

fn verify_rosette_8(board: &Board) -> Result<(), PatternGeometryError> {
	if board.node_count() != 25 || board.circle_count() != 8 {
		return Err(PatternGeometryError {
			message: format!(
				"pattern-book catalog is defined on rosette-8 (25 nodes, 8 circles); got {} nodes, {} circles",
				board.node_count(),
				board.circle_count()
			),
		});
	}
	if board.center() != 0 {
		return Err(PatternGeometryError {
			message: "pattern-book: rosette-8 center must be node 0".into(),
		});
	}
	if board.team_spawns(0) != HOME_BOT.as_slice() || board.team_spawns(1) != HOME_TOP.as_slice() {
		return Err(PatternGeometryError {
			message: "pattern-book: home diamonds must follow the engine (P1 {17,18,19,20}, P2 {5,6,7,8})".into(),
		});
	}
	Ok(())
}

pub fn bits_to_array4(bits: Bits) -> Option<[NodeId; 4]> {
	let n = bits_to_nodes(bits);
	if n.len() != 4 {
		return None;
	}
	Some([n[0], n[1], n[2], n[3]])
}

/// 16 board automorphisms: 8 rotations of 45° and 8 reflections (#134).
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

fn build_catalog() -> Catalog {
	let board = Board::rosette_8();
	let maps = match board_automorphisms(&board) {
		Ok(m) => m,
		Err(e) => panic!("rosette-8 automorphisms: {e}"),
	};
	let mut masks = Vec::with_capacity(114);
	let mut seen: BTreeSet<(Family, Bits)> = BTreeSet::new();

	let mut push = |m: PatternMask| {
		if seen.insert((m.family, m.bits)) {
			masks.push(m);
		}
	};

	let cycles = printed_circle_cycles(&board).expect("rosette-8 printed circles");
	let cres_pats = distinct_rotations(CRESCENT_PATTERN);
	let twin_pats = distinct_rotations(TWINS_PATTERN);
	for (ci, cycle) in cycles.iter().enumerate() {
		assert_eq!(cycle.len(), 6, "skip-0 printed circle is a 6-cycle");
		for pat in &cres_pats {
			push(PatternMask::from_nodes(
				Family::Crescent,
				mask_from_pattern(cycle, *pat),
				ci as u8,
			));
		}
		for pat in &twin_pats {
			push(PatternMask::from_nodes(Family::Twins, mask_from_pattern(cycle, *pat), ci as u8));
		}
	}

	for (ri, ring) in [RING_I, RING_S, RING_O].into_iter().enumerate() {
		for parity in 0..2u8 {
			let nodes = [
				ring[parity as usize],
				ring[parity as usize + 2],
				ring[parity as usize + 4],
				ring[parity as usize + 6],
			];
			push(PatternMask::from_nodes(Family::Constellation, nodes, (ri as u8) * 2 + parity));
		}
	}

	for i in 0..8usize {
		let nodes = [RING_O[(i + 7) % 8], RING_O[i], RING_O[(i + 1) % 8], RING_I[i]];
		push(PatternMask::from_nodes(Family::Crown, nodes, i as u8));
	}

	for i in 0..8usize {
		let nodes = [RING_I[i], RING_I[(i + 1) % 8], RING_I[(i + 2) % 8], RING_I[(i + 3) % 8]];
		push(PatternMask::from_nodes(Family::Wheel, nodes, i as u8));
	}

	for i in 0..4usize {
		let nodes = [RING_I[i], RING_O[i], RING_I[i + 4], RING_O[i + 4]];
		push(PatternMask::from_nodes(Family::Bridge, nodes, i as u8));
	}

	let seed = nodes_to_bits(&BRAID_SEED);
	let mut braid_orbit: Vec<Bits> = orbit_bits(seed, &maps).into_iter().collect();
	braid_orbit.sort_unstable();
	for (bi, bits) in braid_orbit.into_iter().enumerate() {
		let Some(nodes) = bits_to_array4(bits) else {
			continue;
		};
		push(PatternMask::from_nodes(Family::Braid, nodes, bi as u8));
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

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{Game, Player, RuleSet};
	use crate::pattern::{occupancy_from_board, skip0_cycle, PatternReason, EXAMPLE_CIRCLE};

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
	fn home_diamonds_follow_engine_not_issue_prose() {
		let b = board();
		assert_eq!(b.team_spawns(0), &HOME_BOT);
		assert_eq!(b.team_spawns(1), &HOME_TOP);
		assert_eq!(HOME_BOT, [17, 18, 19, 20]);
		assert_eq!(HOME_TOP, [5, 6, 7, 8]);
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
				let top = nodes_to_bits(&HOME_TOP);
				let bot = nodes_to_bits(&HOME_BOT);
				assert!(
					m.home_count(top) <= 2 && m.home_count(bot) <= 2,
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
		assert!(PatternBook::parse("crescent,twins,cross")
			.unwrap()
			.contains(Family::Constellation));
		assert!(PatternBook::parse("crescent,constellation,cross").is_err());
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
		let d = PatternBook::default_book();
		assert_eq!(d.id(), "constellation,crescent,twins");
		assert!(d.is_default());
		assert_eq!(PatternBook::parse("twins,crescent,constellation").unwrap(), d);
		assert_eq!(PatternBook::parse("CRESCENT, Twins, constellation").unwrap(), d);
		assert!(PatternBook::parse("crescent,crescent,twins").is_err());
		assert!(PatternBook::parse("crescent,twins").is_err());
		assert!(PatternBook::parse("moon,twins,crown").is_err());
		assert!(t.contains(&d));
		assert!(t.contains(&PatternBook::challenger()));
		assert_eq!(PatternBook::challenger().id(), "bridge,constellation,wheel");
	}

	#[test]
	fn card_order_does_not_affect_set_identity() {
		let a =
			Catalog::get().pattern_set(PatternBook::parse("crescent,twins,constellation").unwrap());
		let b =
			Catalog::get().pattern_set(PatternBook::parse("constellation,crescent,twins").unwrap());
		let c =
			Catalog::get().pattern_set(PatternBook::parse("twins,constellation,crescent").unwrap());
		assert_eq!(a.identity(), b.identity());
		assert_eq!(a.identity(), c.identity());
		assert_eq!(a.len(), 78);
		let chall = Catalog::get().pattern_set(PatternBook::challenger());
		assert_ne!(a.identity(), chall.identity());
		assert_eq!(chall.len(), 6 + 8 + 4);
	}

	#[test]
	fn example_circle_crescent_twins_and_negatives() {
		let cat = Catalog::get();
		let hold = nodes_to_bits(&[1, 2, 7]);
		let cres = hold | (1u32 << 4);
		let twins = hold | (1u32 << 8);
		assert!(cat.family_bits(Family::Crescent).contains(&cres));
		assert!(cat.family_bits(Family::Twins).contains(&twins));
		assert!(!cat.family_bits(Family::Crescent).contains(&hold));
		let wrap = nodes_to_bits(&[9, 1, 2, 4]);
		assert!(
			cat.family_bits(Family::Crescent).contains(&wrap)
				|| cat.family_bits(Family::Twins).contains(&wrap),
			"9-1 wrap pair participates in a four-node mask on the example circle"
		);
		let extra = cres | (1u32 << 9);
		assert_eq!(extra & cres, cres);
		let three = nodes_to_bits(&[1, 2, 4]);
		assert!(!cat.masks().iter().any(|m| m.bits & three == m.bits));
		assert!(
			printed_circle_cycles(&board())
				.unwrap()
				.iter()
				.any(|c| skip0_cycle(c) == skip0_cycle(&EXAMPLE_CIRCLE)
					|| c.iter().copied().collect::<BTreeSet<_>>()
						== EXAMPLE_CIRCLE.iter().copied().collect()),
			"example circle must appear"
		);
	}

	#[test]
	fn crown_wheel_bridge_wraparound_and_card_examples() {
		let cat = Catalog::get();
		let wrap_wheel = nodes_to_bits(&[RING_I[6], RING_I[7], RING_I[0], RING_I[1]]);
		assert!(cat.family_bits(Family::Wheel).contains(&wrap_wheel));
		let wrap_crown = nodes_to_bits(&[RING_O[7], RING_O[0], RING_O[1], RING_I[0]]);
		assert!(cat.family_bits(Family::Crown).contains(&wrap_crown));
		assert_eq!(cat.family_count(Family::Bridge), 4);
		assert_eq!(cat.family_count(Family::Crown), 8);
		assert_eq!(cat.family_count(Family::Wheel), 8);
		for f in Family::ALL {
			let bits = nodes_to_bits(&card_example(f));
			assert!(
				cat.family_bits(f).contains(&bits),
				"card example {:?} is a {} mask",
				card_example(f),
				f.id()
			);
		}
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
		let nbrs = b.neighbors(4);
		assert!(nbrs.contains(&2) && nbrs.contains(&7) && nbrs.contains(&24), "{nbrs:?}");
	}

	#[test]
	fn extra_pieces_ok_center_neither_contributes_nor_blocks() {
		let cat = Catalog::get();
		let cres = nodes_to_bits(&[1, 2, 4, 7]);
		let with_center = cres | 1;
		let with_extra = cres | (1u32 << 9);
		assert!(cat.family_masks(Family::Crescent).any(|m| m.is_subset_of(with_center)));
		assert!(cat.family_masks(Family::Crescent).any(|m| m.is_subset_of(with_extra)));
		assert!(!cat.masks().iter().any(|m| m.contains_center()));
	}

	#[test]
	fn every_card_and_all_35_books_compile() {
		let cat = Catalog::get();
		for f in Family::ALL {
			assert_eq!(cat.family_count(f), f.expected_count());
			assert!(!cat.family_bits(f).is_empty());
		}
		let mut ids = BTreeSet::new();
		for book in all_triples() {
			assert!(ids.insert(book.id()));
			let set = cat.pattern_set(book);
			assert!(!set.is_empty());
			assert_eq!(set.len(), book.families.iter().map(|f| f.expected_count()).sum::<usize>());
		}
		assert_eq!(ids.len(), 35);
	}

	#[test]
	fn random_book_is_stable_and_separate_from_deal() {
		let a = select_random_book(1);
		let b = select_random_book(1);
		assert_eq!(a, b);
		assert_eq!(a.id(), PINNED_RANDOM_SEED_1);
		assert_eq!(select_random_book(7).id(), PINNED_RANDOM_SEED_7);
		assert_eq!(select_random_book(42).id(), PINNED_RANDOM_SEED_42);
		let mut seen = BTreeSet::new();
		for seed in 0..200u64 {
			seen.insert(select_random_book(seed));
		}
		assert!(seen.len() >= 20, "200 seeds should cover many of 35 books, got {}", seen.len());

		let mut random_rules = RuleSet::pattern_book();
		random_rules.pattern_book_random = true;
		let live = Game::new(random_rules, 11);
		assert_eq!(live.rules().pattern_book.unwrap().id(), PINNED_RANDOM_SEED_11);
		assert!(!live.rules().pattern_book_random, "random freezes after deal");

		let mut explicit = RuleSet::pattern_book();
		explicit.pattern_book = live.rules().pattern_book;
		let same = Game::new(explicit, 11);
		assert_eq!(same.bench(Player::One), live.bench(Player::One));
		assert_eq!(same.bench(Player::Two), live.bench(Player::Two));

		let mut other = RuleSet::pattern_book();
		other.pattern_book = Some(PatternBook::challenger());
		let chall = Game::new(other, 11);
		assert_eq!(chall.bench(Player::One), live.bench(Player::One), "book must not perturb deal");
		assert_ne!(
			crate::ai::visible_hash(&live),
			crate::ai::visible_hash(&chall),
			"search identity includes the active set"
		);

		let pairs = Game::new(RuleSet::pattern_pairs(), 11);
		let simple = Game::new(RuleSet::capture_simple(), 11);
		assert_eq!(pairs.bench(Player::One), simple.bench(Player::One));
		assert_eq!(live.bench(Player::One), simple.bench(Player::One));
	}

	/// Pinned mapping for `--pattern-book random`. Changing [`BOOK_RNG_XOR`]
	/// or the SplitMix/StdRng draw is a catalog-version bump.
	const PINNED_RANDOM_SEED_1: &str = "bridge,constellation,crescent";
	const PINNED_RANDOM_SEED_7: &str = "braid,bridge,crown";
	const PINNED_RANDOM_SEED_11: &str = "constellation,crescent,wheel";
	const PINNED_RANDOM_SEED_42: &str = "braid,bridge,crown";

	#[test]
	fn matcher_reports_simultaneous_and_single_on_book_union() {
		let set = Catalog::get().pattern_set(PatternBook::default_book());
		let p1 = nodes_to_bits(&[1, 2, 4, 7]);
		let p2 = nodes_to_bits(&[1, 6, 12, 18]);
		let one = set.evaluate(p1, 0, crate::game::TurnPhase::Start).unwrap();
		assert_eq!(one.reason, PatternReason::Pattern);
		assert_eq!(one.winner, Some(Player::One));
		let both = set.evaluate(p1, p2, crate::game::TurnPhase::Main).unwrap();
		assert_eq!(both.reason, PatternReason::SimultaneousPattern);
		assert_eq!(both.winner, None);
	}

	#[test]
	fn occupancy_matches_catalog_examples() {
		let mut game = Game::empty(RuleSet::pattern_book());
		assert_eq!(game.pattern_set().unwrap().len(), 78);
		for n in [1, 2, 4, 7] {
			let tile = game.alloc_tile(Player::One, crate::game::TileColor::Green, 3, 1);
			game.place_tile(n, tile);
		}
		let occ = occupancy_from_board(game.tiles().map(|(n, t)| (n, t.owner)), Player::One);
		assert!(game
			.pattern_set()
			.unwrap()
			.matches(occ)
			.iter()
			.any(|m| m.family == Family::Crescent));
	}

	#[test]
	fn dual_complete_and_dual_develop_fixtures() {
		use crate::game::GameStatus;
		let dual = fixtures::dual_complete();
		assert_eq!(dual.status(), GameStatus::InProgress);
		let occ = occupancy_from_board(dual.tiles().map(|(n, t)| (n, t.owner)), Player::One);
		let threats = dual.pattern_set().unwrap().threats(occ);
		let missing: BTreeSet<NodeId> = threats.iter().map(|t| t.missing).collect();
		assert!(missing.contains(&2), "{missing:?}");
		let families: BTreeSet<Family> =
			threats.iter().filter(|t| t.missing == 2).map(|t| t.mask.family).collect();
		assert!(families.contains(&Family::Crescent), "{families:?}");
		assert!(families.contains(&Family::Constellation), "{families:?}");

		let mut win = dual.clone();
		let tile = win.alloc_tile(Player::One, crate::game::TileColor::Green, 3, 1);
		win.place_tile(2, tile);
		win.refresh_pattern_from_board();
		assert_eq!(
			win.status(),
			GameStatus::Won { winner: Player::One, reason: crate::game::EndReason::Pattern }
		);
		let report = win.pattern_report().unwrap();
		assert!(report.hits.iter().any(|h| h.mask.family == Family::Crescent));
		assert!(report.hits.iter().any(|h| h.mask.family == Family::Constellation));
		assert!(report.hits.len() >= 2, "one occupancy develops two cards");

		let develop = fixtures::dual_develop();
		let occ = occupancy_from_board(develop.tiles().map(|(n, t)| (n, t.owner)), Player::One);
		assert!(develop.pattern_set().unwrap().matches(occ).is_empty());
		let after = occ | (1u32 << 2);
		let threats = develop.pattern_set().unwrap().threats(after);
		let fams: BTreeSet<Family> = threats.iter().map(|t| t.mask.family).collect();
		assert!(fams.contains(&Family::Twins), "{fams:?}");
		assert!(fams.contains(&Family::Constellation), "{fams:?}");
		assert!(develop.pattern_set().unwrap().matches(after).is_empty());

		let mut defended = develop.clone();
		let block = defended.alloc_tile(Player::Two, crate::game::TileColor::Orange, 3, 1);
		defended.place_tile(8, block);
		let occ2 = occupancy_from_board(defended.tiles().map(|(n, t)| (n, t.owner)), Player::One);
		let after2 = occ2 | (1u32 << 2);
		assert!(
			defended.pattern_set().unwrap().matches(after2).is_empty(),
			"P2 on 8 contests the remaining shared site"
		);
	}

	#[test]
	fn challenger_triple_compiles_and_bridge_wins() {
		use crate::game::GameStatus;
		let game = fixtures::challenger_bridge();
		assert_eq!(game.rules().pattern_book.unwrap(), PatternBook::challenger());
		assert_eq!(game.pattern_set().unwrap().len(), 6 + 8 + 4);
		let occ = occupancy_from_board(game.tiles().map(|(n, t)| (n, t.owner)), Player::One);
		assert!(game
			.pattern_set()
			.unwrap()
			.matches(occ)
			.iter()
			.any(|m| m.family == Family::Bridge));
		let mut live = game.clone();
		live.refresh_pattern_from_board();
		assert_eq!(
			live.status(),
			GameStatus::Won { winner: Player::One, reason: crate::game::EndReason::Pattern }
		);
	}

	#[test]
	fn random_replay_does_not_reroll_and_identity_is_checked() {
		use crate::bench_log::{self, GameLog};
		use crate::game::Objective;

		let mut rules = RuleSet::pattern_book();
		rules.pattern_book_random = true;
		let live = Game::new(rules, 11);
		let book = live.rules().pattern_book.unwrap();
		assert_eq!(book.id(), PINNED_RANDOM_SEED_11);
		let mut log =
			GameLog::begin(1, "book vs book", "scripted", "scripted", 0, "default", &live);
		log.finish(&live, None);
		let json = serde_json::to_string(&log).unwrap();
		assert!(json.contains("\"pattern_book\":\"constellation,crescent,wheel\""), "{json}");
		assert!(json.contains(CATALOG_VERSION), "{json}");
		assert!(!json.contains("pattern_book_random"), "{json}");
		let parsed: GameLog = serde_json::from_str(&json).unwrap();
		let replayed = bench_log::replay(&parsed).unwrap();
		assert_eq!(replayed.rules().pattern_book, live.rules().pattern_book);
		assert!(!replayed.rules().pattern_book_random);
		assert_eq!(replayed.bench(Player::One), live.bench(Player::One));
		assert_eq!(parsed.rules.to_rules().unwrap().objective, Objective::Pattern);
		assert_eq!(parsed.rules.pattern_book, book.id());

		let mut other = RuleSet::pattern_book();
		other.pattern_book = Some(PatternBook::default_book());
		let def = Game::new(other, 11);
		assert_ne!(crate::ai::visible_hash(&live), crate::ai::visible_hash(&def));
	}

	#[test]
	fn two_phase_winning_prep_ends_immediately_on_a_book() {
		use crate::game::{Action, BudgetToken, EndReason, GameStatus, TurnMode};
		let set = Catalog::get().pattern_set(PatternBook::default_book());
		let homes = Board::rosette_8().team_spawns(0).to_vec();
		let mut won = false;
		for spawn in homes {
			for mask in set.masks() {
				if !mask.contains(spawn) {
					continue;
				}
				let mut game = Game::empty(RuleSet::pattern_book());
				game.force_post_opening();
				game.set_turn_mode(TurnMode::TwoPhase);
				for n in mask.nodes {
					if n != spawn {
						let tile =
							game.alloc_tile(Player::One, crate::game::TileColor::Green, 3, 1);
						game.place_tile(n, tile);
					}
				}
				let p2 = game
					.board()
					.team_spawns(1)
					.iter()
					.copied()
					.find(|&n| game.tile_at(n).is_none())
					.expect("P2 spawn");
				let t2 = game.alloc_tile(Player::Two, crate::game::TileColor::Orange, 3, 1);
				game.place_tile(p2, t2);
				let tile = game.alloc_tile(Player::One, crate::game::TileColor::Blue, 1, 1);
				game.set_bench(Player::One, vec![tile]);
				game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 3]);
				game.set_current(Player::One);
				let add = Action::Add { bench_index: 0, node: spawn };
				if !game.legal_actions().contains(&add) {
					continue;
				}
				game.apply(add).unwrap();
				assert!(game.status().is_over(), "terminal prep skips main");
				assert_eq!(game.last_phase_label(), Some("prep"));
				assert_eq!(
					game.status(),
					GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
				);
				won = true;
				break;
			}
			if won {
				break;
			}
		}
		assert!(won, "expected a terminal prep ADD onto a P1 home node of some book mask");
	}
}

/// Constructed #134 fixtures. Occupancy only — call
/// [`crate::game::Game::refresh_pattern_from_board`] to mark a terminal.
pub mod fixtures {
	use super::*;
	use crate::game::{Game, Player, RuleSet, TileColor};

	fn place(game: &mut Game, node: NodeId, owner: Player) {
		let color = if owner == Player::One { TileColor::Green } else { TileColor::Orange };
		let tile = game.alloc_tile(owner, color, 3, 1);
		game.place_tile(node, tile);
	}

	/// Dual-complete: occupying node 2 finishes Crescent `{1,2,4,7}` and
	/// Constellation `{2,8,14,20}` together. P2 sits on 11 (can contest 2)
	/// and 5 (home).
	pub fn dual_complete() -> Game {
		let mut game = Game::empty(RuleSet::pattern_book());
		game.force_post_opening();
		for n in [1, 4, 7, 8, 14, 20] {
			place(&mut game, n, Player::One);
		}
		place(&mut game, 11, Player::Two);
		place(&mut game, 5, Player::Two);
		game.set_current(Player::One);
		game
	}

	/// Dual-develop: occupying node 2 takes Twins `{1,2,7,8}` and
	/// Constellation `{2,8,14,20}` from 2/4 to 3/4. Neither wins yet. P2
	/// can occupy 8 (the remaining shared site) or capture a support tile.
	pub fn dual_develop() -> Game {
		let mut game = Game::empty(RuleSet::pattern_book());
		game.force_post_opening();
		place(&mut game, 1, Player::One);
		place(&mut game, 7, Player::One);
		place(&mut game, 14, Player::One);
		place(&mut game, 20, Player::One);
		place(&mut game, 11, Player::Two);
		place(&mut game, 5, Player::Two);
		game.set_current(Player::One);
		game
	}

	/// Challenger pack (`bridge,constellation,wheel`) after a Bridge
	/// `{1,12,13,24}` occupancy. For screenshots / smoke.
	pub fn challenger_bridge() -> Game {
		let mut rules = RuleSet::pattern_book();
		rules.pattern_book = Some(PatternBook::challenger());
		let mut game = Game::empty(rules);
		game.force_post_opening();
		for n in [1, 12, 13, 24] {
			place(&mut game, n, Player::One);
		}
		place(&mut game, 5, Player::Two);
		game.set_current(Player::One);
		game
	}
}
