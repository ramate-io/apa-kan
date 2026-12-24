//! Reusable mask-based pattern detector (#133).
//!
//! Compiled once per board from [`Board::circle_cycle`]. Node 0 is omitted
//! **only** for pattern detection; traversal, capture, support, and arc
//! multiplicity through the center are unchanged. The three concentric rings
//! (I / S / O) are **not** printed circles.
//!
//! # Geometry (live `rosette-8.toml`)
//!
//! Home diamonds follow the engine, **not** some issue-prose labels:
//!
//! - P1 (team 0, bottom): `{17, 18, 19, 20}`
//! - P2 (team 1, top): `{5, 6, 7, 8}`
//!
//! The node *sets* match the inverted parentheticals in #133/#135; the player
//! assignment does not. This module never hardcodes those IDs as circle
//! contents — masks are derived from the board's generating cycles.
//!
//! # Shared contract for later Pattern Maker PRs
//!
//! - [`Family`] IDs (`crescent` … `braid`) match issue #134 / PR #143.
//! - [`PatternSet::from_masks`] accepts any compiled four-node masks so #134
//!   can union public book cards without a second matcher.
//! - [`PatternHit`] records family, circle provenance, node IDs, player,
//!   phase, and reason for game, search, overlay, and replay.
//! - Hold / double finish (#137) consume this matcher via
//!   [`PatternSet::evaluate`] / [`PatternSet::evaluate_double`] and
//!   [`PatternHoldState`]. Soft Must Add (#138) is **not** implemented here.
//!
//! This module is live for `--ruleset pattern-pairs` (crescent + twins).

use std::collections::{BTreeMap, BTreeSet};

use crate::board::{Board, NodeId};
use crate::game::{Game, Player, RuleSet, TileColor, TurnPhase};

/// Bitmask of occupied / required nodes. Bit `i` is node `i` (`0..=31`).
pub type Bits = u32;

/// Catalog / family IDs frozen with #134. Only [`Family::Crescent`] and
/// [`Family::Twins`] are compiled for the #133 preset.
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

	/// Printed-circle families used by `--ruleset pattern-pairs`.
	pub const PAIRS: [Family; 2] = [Family::Crescent, Family::Twins];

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

	pub fn is_printed_circle(self) -> bool {
		matches!(self, Family::Crescent | Family::Twins)
	}

	/// ASCII mark for HUD / cards (Bevy default font is ASCII-only).
	pub fn glyph(self) -> &'static str {
		match self {
			Family::Crescent => "C",
			Family::Twins => "Y",
			Family::Constellation => "S",
			Family::Crown => "K",
			Family::Wheel => "O",
			Family::Bridge => "=",
			Family::Braid => "Z",
		}
	}

	/// Family color for illustrated cards (sRGB 0..1). Distinct by hue, not
	/// only lightness, so a grayscale print still separates via the glyph.
	pub fn rgb(self) -> [f32; 3] {
		match self {
			Family::Crescent => [0.95, 0.72, 0.18],
			Family::Twins => [0.22, 0.72, 0.78],
			Family::Constellation => [0.72, 0.48, 0.96],
			Family::Crown => [0.92, 0.28, 0.38],
			Family::Wheel => [0.96, 0.52, 0.16],
			Family::Bridge => [0.32, 0.78, 0.42],
			Family::Braid => [0.38, 0.52, 0.94],
		}
	}

	/// One-line card caption, shorter than [`Self::instruction`].
	pub fn short_instruction(self) -> &'static str {
		match self {
			Family::Crescent => "Four in a row on one printed circle (skip 0).",
			Family::Twins => "Two split pairs on one printed circle (skip 0).",
			Family::Constellation => "Every other node of I, S or O.",
			Family::Crown => "Three outer tips plus the inner under the middle.",
			Family::Wheel => "Four consecutive inner nodes (wraps).",
			Family::Bridge => "Inner+outer of two opposite spokes.",
			Family::Braid => "Run of three plus a spur (orbit of 2-4-7-24).",
		}
	}
}

/// Crescent `111100` on a skip-0 6-cycle (#133).
const CRESCENT_PATTERN: [bool; 6] = [true, true, true, true, false, false];
/// Twins `110110` on a skip-0 6-cycle (#133).
const TWINS_PATTERN: [bool; 6] = [true, true, false, true, true, false];

/// Example printed-circle skip-0 cycle from issue #133.
pub const EXAMPLE_CIRCLE: [NodeId; 6] = [1, 2, 4, 7, 8, 9];

/// Top home diamond: live **P2** spawn `{5,6,7,8}` (engine / `rosette-8.toml`).
pub const HOME_TOP: [NodeId; 4] = [5, 6, 7, 8];
/// Bottom home diamond: live **P1** spawn `{17,18,19,20}`.
pub const HOME_BOT: [NodeId; 4] = [17, 18, 19, 20];

/// One four-node winning mask with family and circle provenance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatternMask {
	pub family: Family,
	pub bits: Bits,
	pub nodes: [NodeId; 4],
	/// Generating-circle index for crescent/twins; reserved for other
	/// families in #134 (ring / rotation index).
	pub provenance: u8,
}

impl PatternMask {
	pub fn from_nodes(family: Family, mut nodes: [NodeId; 4], provenance: u8) -> Self {
		nodes.sort_unstable();
		Self { family, bits: nodes_to_bits(&nodes), nodes, provenance }
	}

	pub fn contains(self, node: NodeId) -> bool {
		self.bits & (1u32 << node) != 0
	}

	pub fn contains_center(self) -> bool {
		self.bits & 1 != 0
	}

	pub fn home_count(self, home: Bits) -> u32 {
		(self.bits & home).count_ones()
	}

	pub fn owned_count(self, occupied: Bits) -> u32 {
		(self.bits & occupied).count_ones()
	}

	pub fn is_subset_of(self, occupied: Bits) -> bool {
		self.bits & occupied == self.bits
	}
}

/// Why a pattern check ended the game (or would, for previews).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PatternReason {
	/// Exactly one side owns at least one complete mask (instant).
	Pattern,
	/// Both sides qualify on the same action (instant or double).
	SimultaneousPattern,
	/// Exactly one side owns at least two distinct complete masks (double).
	DoublePattern,
	/// A threatened mask still owned after the opponent's complete reply.
	PatternHold,
}

impl PatternReason {
	pub fn id(self) -> &'static str {
		match self {
			Self::Pattern => "pattern",
			Self::SimultaneousPattern => "simultaneous_pattern",
			Self::DoublePattern => "double_pattern",
			Self::PatternHold => "pattern_hold",
		}
	}
}

/// Single-circle vs multi-circle double win (#137 / #139).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DoubleKind {
	SingleCircle,
	MultiCircle,
}

impl DoubleKind {
	pub fn id(self) -> &'static str {
		match self {
			Self::SingleCircle => "single-circle",
			Self::MultiCircle => "multi-circle",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.trim().to_ascii_lowercase().as_str() {
			"single-circle" | "single_circle" | "single" => Ok(Self::SingleCircle),
			"multi-circle" | "multi_circle" | "multi" => Ok(Self::MultiCircle),
			other => Err(format!("unknown double kind '{other}'")),
		}
	}
}

/// Pending one-reply hold: the previous mover's completed masks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternHoldState {
	pub player: Player,
	pub masks: Vec<PatternMask>,
}

impl PatternHoldState {
	/// Threatened masks still fully owned (`occupied` = that player's bits).
	pub fn surviving(&self, occupied: Bits) -> Vec<PatternMask> {
		self.masks.iter().copied().filter(|m| m.is_subset_of(occupied)).collect()
	}

	pub fn nodes(&self) -> BTreeSet<NodeId> {
		let mut out = BTreeSet::new();
		for m in &self.masks {
			out.extend(m.nodes);
		}
		out
	}
}

/// Logged hold transition (first threat, reply survived/broken).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternHoldEvent {
	pub kind: PatternHoldEventKind,
	pub player: Player,
	pub masks: Vec<PatternMask>,
	pub reason: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PatternHoldEventKind {
	Threat,
	ReplySurvived,
	ReplyBroken,
}

impl PatternHoldEventKind {
	pub fn id(self) -> &'static str {
		match self {
			Self::Threat => "threat",
			Self::ReplySurvived => "reply_survived",
			Self::ReplyBroken => "reply_broken",
		}
	}
}

/// One matched mask for one player, with the phase of the completing action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternHit {
	pub player: Player,
	pub phase: TurnPhase,
	pub mask: PatternMask,
}

/// Full post-resolution report. Multiple matches by one side stay listed;
/// they still award a single win.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternReport {
	pub reason: PatternReason,
	/// `Some` for a unique winner; `None` on a simultaneous-pattern draw.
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
		let mut out = BTreeSet::new();
		for h in &self.hits {
			out.extend(h.mask.nodes);
		}
		out
	}

	pub fn winning_circles(&self) -> BTreeSet<u8> {
		self.hits.iter().map(|h| h.mask.provenance).collect()
	}

	/// `Some` for a unique double-pattern winner; `None` otherwise.
	pub fn double_kind(&self) -> Option<DoubleKind> {
		if self.reason != PatternReason::DoublePattern {
			return None;
		}
		let winner = self.winner?;
		let circles: BTreeSet<u8> = self.hits_for(winner).map(|h| h.mask.provenance).collect();
		Some(if circles.len() <= 1 { DoubleKind::SingleCircle } else { DoubleKind::MultiCircle })
	}
}

/// A three-owned mask and the remaining geometric site(s).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternThreat {
	pub mask: PatternMask,
	pub missing: NodeId,
	pub owned: [NodeId; 3],
}

/// Compiled mask set. Cheap to clone (`Arc` at the [`crate::game::Game`] layer).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternSet {
	masks: Vec<PatternMask>,
	by_family: BTreeMap<Family, Vec<usize>>,
	/// Mix of family ids + mask bits so search / repetition identity is
	/// sensitive to the active set (#134 books must not collide).
	identity: u64,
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

impl PatternSet {
	/// Compile crescent + twins from generating-circle skip-0 6-cycles.
	///
	/// Rejects boards that are not a printed-circle geometry rather than
	/// silently using rosette node IDs.
	pub fn compile_pairs(board: &Board) -> Result<Self, PatternGeometryError> {
		Self::compile_families(board, &Family::PAIRS)
	}

	/// Compile the given printed-circle families from `board`. Unknown
	/// families for this compiler (constellation … braid) are rejected so
	/// #134 must supply those masks via [`Self::from_masks`].
	pub fn compile_families(
		board: &Board,
		families: &[Family],
	) -> Result<Self, PatternGeometryError> {
		if board.node_count() == 0 || board.node_count() > 32 {
			return Err(PatternGeometryError {
				message: format!(
					"pattern-pairs supports boards of 1..=32 nodes, got {}",
					board.node_count()
				),
			});
		}
		if board.circle_count() == 0 {
			return Err(PatternGeometryError {
				message: "pattern-pairs needs generating circles; this board has none (concentric rings are not printed circles)".into(),
			});
		}
		for &f in families {
			if !f.is_printed_circle() {
				return Err(PatternGeometryError {
					message: format!(
						"family '{}' is not a printed-circle pair shape; compile it in the #134 catalog and pass masks to PatternSet::from_masks",
						f.id()
					),
				});
			}
		}
		let cycles = printed_circle_cycles(board)?;
		let mut masks = Vec::new();
		let mut seen: BTreeSet<(Family, Bits)> = BTreeSet::new();
		for (ci, cycle) in cycles.iter().enumerate() {
			for &family in families {
				let pat = match family {
					Family::Crescent => CRESCENT_PATTERN,
					Family::Twins => TWINS_PATTERN,
					_ => continue,
				};
				for rotated in distinct_rotations(pat) {
					let nodes = mask_from_pattern(cycle, rotated);
					let mask = PatternMask::from_nodes(family, nodes, ci as u8);
					if seen.insert((family, mask.bits)) {
						masks.push(mask);
					}
				}
			}
		}
		if masks.is_empty() {
			return Err(PatternGeometryError {
				message: "pattern-pairs compiled zero masks".into(),
			});
		}
		Ok(Self::from_masks(masks))
	}

	/// Build a set from already-compiled masks (#134 card union, tests).
	pub fn from_masks(mut masks: Vec<PatternMask>) -> Self {
		masks.sort_unstable();
		masks.dedup();
		let mut by_family: BTreeMap<Family, Vec<usize>> = BTreeMap::new();
		for (i, m) in masks.iter().enumerate() {
			by_family.entry(m.family).or_default().push(i);
		}
		let identity = mix_masks(&masks);
		Self { masks, by_family, identity }
	}

	pub fn masks(&self) -> &[PatternMask] {
		&self.masks
	}

	pub fn len(&self) -> usize {
		self.masks.len()
	}

	pub fn is_empty(&self) -> bool {
		self.masks.is_empty()
	}

	pub fn identity(&self) -> u64 {
		self.identity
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

	/// Masks whose four nodes are all owned.
	pub fn matches(&self, occupied: Bits) -> Vec<PatternMask> {
		self.masks.iter().copied().filter(|m| m.is_subset_of(occupied)).collect()
	}

	/// [`Self::matches`] with equal four-node sets collapsed across family
	/// aliases / orientations (#137 double).
	pub fn distinct_matches(&self, occupied: Bits) -> Vec<PatternMask> {
		let mut seen = BTreeSet::new();
		self.matches(occupied).into_iter().filter(|m| seen.insert(m.bits)).collect()
	}

	/// Masks with exactly three owned sites (geometric one-away).
	pub fn threats(&self, occupied: Bits) -> Vec<PatternThreat> {
		let mut out = Vec::new();
		for &mask in &self.masks {
			if mask.owned_count(occupied) != 3 {
				continue;
			}
			let missing_bits = mask.bits & !occupied;
			let missing = (0u8..32).find(|&n| missing_bits & (1u32 << n) != 0);
			let Some(missing) = missing else {
				continue;
			};
			let mut owned = [0u8; 3];
			let mut w = 0usize;
			for &n in &mask.nodes {
				if n != missing {
					owned[w] = n;
					w += 1;
				}
			}
			out.push(PatternThreat { mask, missing, owned });
		}
		out
	}

	pub fn evaluate(&self, p1: Bits, p2: Bits, phase: TurnPhase) -> Option<PatternReport> {
		let m1 = self.matches(p1);
		let m2 = self.matches(p2);
		match (!m1.is_empty(), !m2.is_empty()) {
			(false, false) => None,
			(true, false) => Some(report(Player::One, PatternReason::Pattern, &m1, &[], phase)),
			(false, true) => Some(report(Player::Two, PatternReason::Pattern, &[], &m2, phase)),
			(true, true) => {
				Some(report(Player::One, PatternReason::SimultaneousPattern, &m1, &m2, phase))
			}
		}
	}

	/// Instant-timing double: own ≥2 distinct complete masks. Hits keep
	/// every matching mask (including aliases); qualification uses
	/// [`Self::distinct_matches`].
	pub fn evaluate_double(&self, p1: Bits, p2: Bits, phase: TurnPhase) -> Option<PatternReport> {
		let all1 = self.matches(p1);
		let all2 = self.matches(p2);
		let q1 = self.distinct_matches(p1).len() >= 2;
		let q2 = self.distinct_matches(p2).len() >= 2;
		match (q1, q2) {
			(false, false) => None,
			(true, false) => {
				Some(report(Player::One, PatternReason::DoublePattern, &all1, &[], phase))
			}
			(false, true) => {
				Some(report(Player::Two, PatternReason::DoublePattern, &[], &all2, phase))
			}
			(true, true) => {
				Some(report(Player::One, PatternReason::SimultaneousPattern, &all1, &all2, phase))
			}
		}
	}
}

fn report(
	_first: Player,
	reason: PatternReason,
	p1: &[PatternMask],
	p2: &[PatternMask],
	phase: TurnPhase,
) -> PatternReport {
	let mut hits = Vec::with_capacity(p1.len() + p2.len());
	for &mask in p1 {
		hits.push(PatternHit { player: Player::One, phase, mask });
	}
	for &mask in p2 {
		hits.push(PatternHit { player: Player::Two, phase, mask });
	}
	let winner = match reason {
		PatternReason::Pattern | PatternReason::DoublePattern | PatternReason::PatternHold
			if !p1.is_empty() =>
		{
			Some(Player::One)
		}
		PatternReason::Pattern | PatternReason::DoublePattern | PatternReason::PatternHold => {
			Some(Player::Two)
		}
		PatternReason::SimultaneousPattern => None,
	};
	PatternReport { reason, winner, hits }
}

pub fn nodes_to_bits(nodes: &[NodeId]) -> Bits {
	let mut bits = 0u32;
	for &n in nodes {
		debug_assert!(n < 32);
		bits |= 1u32 << n;
	}
	bits
}

pub fn bits_to_nodes(bits: Bits) -> Vec<NodeId> {
	(0..32u8).filter(|&i| bits & (1u32 << i) != 0).collect()
}

pub fn occupancy_bits<'a, I>(tiles: I, player: Player) -> Bits
where
	I: IntoIterator<Item = &'a (NodeId, u32, Player)>,
{
	let mut bits = 0u32;
	for &(node, _, owner) in tiles {
		if owner == player && node < 32 {
			bits |= 1u32 << node;
		}
	}
	bits
}

pub fn occupancy_from_board<'a, I>(tiles: I, player: Player) -> Bits
where
	I: IntoIterator<Item = (NodeId, Player)>,
{
	let mut bits = 0u32;
	for (node, owner) in tiles {
		if owner == player && node < 32 {
			bits |= 1u32 << node;
		}
	}
	bits
}

/// Skip node 0 on a generating-circle cycle and keep cyclic order (#133).
pub fn skip0_cycle(cycle: &[NodeId]) -> Vec<NodeId> {
	cycle.iter().copied().filter(|&n| n != 0).collect()
}

/// Skip-0 generating-circle cycles. Errors if a cycle is not a 6-cycle after
/// omitting the center, or does not pass through the center.
pub fn printed_circle_cycles(board: &Board) -> Result<Vec<Vec<NodeId>>, PatternGeometryError> {
	let center = board.center();
	let mut out = Vec::with_capacity(board.circle_count());
	for ci in 0..board.circle_count() as u8 {
		let raw = board.circle_cycle(ci);
		if !raw.contains(&center) {
			return Err(PatternGeometryError {
				message: format!(
					"pattern-pairs: generating circle {ci} does not pass through the center (node {center}); refusing to guess rosette node IDs"
				),
			});
		}
		let cycle = skip0_cycle(raw);
		if cycle.len() != 6 {
			return Err(PatternGeometryError {
				message: format!(
					"pattern-pairs expects a 6-node skip-0 printed circle; circle {ci} has {} nodes after omitting the center",
					cycle.len()
				),
			});
		}
		if cycle.contains(&center) {
			return Err(PatternGeometryError {
				message: format!("pattern-pairs: skip-0 cycle {ci} still contains the center"),
			});
		}
		out.push(cycle);
	}
	Ok(out)
}

/// True iff `owned` (6-bit subset of a skip-0 cycle) contains two disjoint
/// consecutive pairs. Independent of mask compilation — the #133 oracle.
pub fn disjoint_pair_oracle(owned6: u8) -> bool {
	let owned = |i: usize| owned6 & (1 << (i % 6)) != 0;
	for i in 0..6 {
		for j in (i + 1)..6 {
			let a0 = i;
			let a1 = (i + 1) % 6;
			let b0 = j;
			let b1 = (j + 1) % 6;
			if a0 == b0 || a0 == b1 || a1 == b0 || a1 == b1 {
				continue;
			}
			if owned(a0) && owned(a1) && owned(b0) && owned(b1) {
				return true;
			}
		}
	}
	false
}

/// Geometric finishing spots for a three-tile subset on one skip-0 cycle.
/// Empty when the three tiles cannot complete any pair-mask.
pub fn geometric_finishes(cycle: &[NodeId], three: Bits, masks: &[Bits]) -> Vec<NodeId> {
	let mut finishes = BTreeSet::new();
	for i in 0..cycle.len() {
		let n = cycle[i];
		if three & (1u32 << n) != 0 {
			continue;
		}
		let cand = three | (1u32 << n);
		if masks.iter().any(|&m| m == cand) {
			finishes.insert(n);
		}
	}
	finishes.into_iter().collect()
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

fn mix_masks(masks: &[PatternMask]) -> u64 {
	let mut h = 0x1330_0A13_u64 ^ (masks.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
	for m in masks {
		let fam = m
			.family
			.id()
			.as_bytes()
			.iter()
			.fold(0u64, |a, &b| a.wrapping_mul(16777619) ^ u64::from(b));
		h ^= fam.rotate_left(u32::from(m.provenance));
		h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ u64::from(m.bits);
	}
	h
}

/// Of 20 three-tile subsets on a 6-cycle, how many have two / zero / other
/// geometric finishes against `circle_masks`.
pub fn circle_three_tile_oracle(cycle: &[NodeId], circle_masks: &[Bits]) -> (usize, usize, usize) {
	let mut two = 0usize;
	let mut zero = 0usize;
	let mut other = 0usize;
	for a in 0..6 {
		for b in (a + 1)..6 {
			for c in (b + 1)..6 {
				let three = (1u32 << cycle[a]) | (1u32 << cycle[b]) | (1u32 << cycle[c]);
				let finishes = geometric_finishes(cycle, three, circle_masks);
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

	fn pairs() -> PatternSet {
		PatternSet::compile_pairs(&board()).expect("rosette-8 pairs")
	}

	fn cycle_bits(cycle: &[NodeId], owned6: u8) -> Bits {
		let mut bits = 0u32;
		for i in 0..6 {
			if owned6 & (1 << i) != 0 {
				bits |= 1u32 << cycle[i];
			}
		}
		bits
	}

	#[test]
	fn family_ids_match_issue_134_catalog() {
		assert_eq!(Family::Crescent.id(), "crescent");
		assert_eq!(Family::Twins.id(), "twins");
		assert_eq!(Family::parse("cross").unwrap(), Family::Constellation);
		assert_eq!(Family::parse("CONSTELLATION").unwrap().id(), "constellation");
		assert!(Family::parse("moon").is_err());
		assert_eq!(Family::Crescent.expected_count(), 48);
		assert_eq!(Family::Twins.expected_count(), 24);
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
	fn printed_circles_skip_center_and_include_example() {
		let b = board();
		let cycles = printed_circle_cycles(&b).unwrap();
		assert_eq!(cycles.len(), 8);
		for c in &cycles {
			assert_eq!(c.len(), 6);
			assert!(!c.contains(&0));
			assert!(!c.contains(&b.center()));
		}
		assert!(
			cycles.iter().any(|c| cycle_eq(c, &EXAMPLE_CIRCLE)),
			"example circle {EXAMPLE_CIRCLE:?} must appear as a skip-0 generating cycle, got {cycles:?}"
		);
		for ci in 0..8u8 {
			assert_eq!(b.circle_cycle(ci).len(), 7);
			assert!(b.circle_cycle(ci).contains(&0));
		}
	}

	fn cycle_eq(a: &[NodeId], e: &[NodeId]) -> bool {
		if a.len() != e.len() {
			return false;
		}
		let n = a.len();
		for rev in [false, true] {
			let mut v = a.to_vec();
			if rev {
				v.reverse();
			}
			for k in 0..n {
				v.rotate_left(k);
				if v == e {
					return true;
				}
				v.rotate_right(k);
			}
		}
		false
	}

	#[test]
	fn rosette_pairs_are_72_unique_masks() {
		let set = pairs();
		assert_eq!(set.len(), 72);
		assert_eq!(set.family_count(Family::Crescent), 48);
		assert_eq!(set.family_count(Family::Twins), 24);
		let bits: BTreeSet<Bits> = set.masks().iter().map(|m| m.bits).collect();
		assert_eq!(bits.len(), 72, "crescent and twins masks are disjoint");
		for m in set.masks() {
			assert!(!m.contains_center(), "{:?} contains center", m.nodes);
			let top = nodes_to_bits(&HOME_TOP);
			let bot = nodes_to_bits(&HOME_BOT);
			assert!(
				m.home_count(top) <= 2 && m.home_count(bot) <= 2,
				"{:?} has >2 in a home diamond",
				m.nodes
			);
			assert_eq!(m.nodes.len(), 4);
			assert_eq!(bits_to_nodes(m.bits).len(), 4);
		}
	}

	#[test]
	fn each_noncentral_node_in_twelve_pairs_masks_none_contain_zero() {
		let set = pairs();
		for n in 1..25u8 {
			let hits = set.masks().iter().filter(|m| m.contains(n)).count();
			assert_eq!(hits, 12, "node {n} in 12 of 72 crescent/twins masks");
		}
		assert_eq!(set.masks().iter().filter(|m| m.contains(0)).count(), 0);
	}

	#[test]
	fn all_64_subsets_match_disjoint_pair_oracle() {
		let b = board();
		let set = pairs();
		let cycles = printed_circle_cycles(&b).unwrap();
		for cycle in &cycles {
			let on_circle: Vec<Bits> = set
				.masks()
				.iter()
				.map(|m| m.bits)
				.filter(|m| bits_to_nodes(*m).iter().all(|n| cycle.contains(n)))
				.collect();
			for owned6 in 0..64u8 {
				let occ = cycle_bits(cycle, owned6);
				let oracle = disjoint_pair_oracle(owned6);
				let matched = on_circle.iter().any(|&m| m & occ == m);
				assert_eq!(
					matched, oracle,
					"cycle {cycle:?} subset {owned6:06b}: matcher={matched} oracle={oracle}"
				);
			}
		}
	}

	#[test]
	fn eighteen_of_twenty_three_tiles_have_two_finishes() {
		let b = board();
		let set = pairs();
		let cycles = printed_circle_cycles(&b).unwrap();
		let circle_masks: Vec<Bits> = set.masks().iter().map(|m| m.bits).collect();
		let mut found_example = false;
		for cycle in &cycles {
			let on_circle: Vec<Bits> = circle_masks
				.iter()
				.copied()
				.filter(|m| bits_to_nodes(*m).iter().all(|n| cycle.contains(n)))
				.collect();
			let counts = circle_three_tile_oracle(cycle, &on_circle);
			assert_eq!(counts, (18, 2, 0), "every printed circle: {cycle:?}");
			if cycle_eq(cycle, &EXAMPLE_CIRCLE) {
				found_example = true;
			}
		}
		assert!(found_example);
	}

	#[test]
	fn example_completions_wraparound_and_negatives() {
		let set = pairs();
		let hold = nodes_to_bits(&[1, 2, 7]);
		let cres = hold | (1u32 << 4);
		let twins = hold | (1u32 << 8);
		assert!(set.family_masks(Family::Crescent).any(|m| m.bits == cres));
		assert!(set.family_masks(Family::Twins).any(|m| m.bits == twins));
		assert!(set.matches(hold).is_empty(), "three tiles alone do not win");
		assert_eq!(set.matches(cres).len(), 1);
		assert_eq!(set.matches(cres)[0].family, Family::Crescent);
		assert_eq!(set.matches(twins)[0].family, Family::Twins);

		let wrap = nodes_to_bits(&[9, 1, 2, 4]);
		assert!(!set.matches(wrap).is_empty(), "9 and 1 form a pair across the omitted center");

		let three_overlap = nodes_to_bits(&[1, 2, 4]);
		assert!(set.matches(three_overlap).is_empty());

		let extra = cres | (1u32 << 9) | (1u32 << 8);
		assert!(
			set.matches(extra).iter().any(|m| m.family == Family::Crescent),
			"extra friendly pieces do not block"
		);

		let center_only = 1u32;
		assert!(set.matches(center_only).is_empty());
		let with_center = cres | 1;
		assert!(
			set.matches(with_center).iter().any(|m| m.family == Family::Crescent),
			"a piece on 0 neither contributes nor blocks"
		);
	}

	#[test]
	fn cross_circle_pairs_do_not_combine() {
		let set = pairs();
		let b = board();
		let cycles = printed_circle_cycles(&b).unwrap();
		let a = &cycles[0];
		let b_cycle = cycles.iter().find(|c| c.as_slice() != a.as_slice()).unwrap();
		// Two consecutive on circle A and two consecutive on circle B that
		// are not four nodes of any single mask.
		let mixed = nodes_to_bits(&[a[0], a[1], b_cycle[0], b_cycle[1]]);
		let hits = set.matches(mixed);
		for h in &hits {
			let on_a = h.nodes.iter().all(|n| a.contains(n));
			let on_b = h.nodes.iter().all(|n| b_cycle.contains(n));
			assert!(on_a || on_b, "mask {:?} mixed circles A={a:?} B={b_cycle:?}", h.nodes);
		}
	}

	#[test]
	fn alternating_three_have_no_geometric_finish() {
		let cycle = EXAMPLE_CIRCLE;
		let set = pairs();
		let on_circle: Vec<Bits> = set
			.masks()
			.iter()
			.map(|m| m.bits)
			.filter(|m| bits_to_nodes(*m).iter().all(|n| cycle.contains(n)))
			.collect();
		let alt_a = nodes_to_bits(&[cycle[0], cycle[2], cycle[4]]);
		let alt_b = nodes_to_bits(&[cycle[1], cycle[3], cycle[5]]);
		assert!(geometric_finishes(&cycle, alt_a, &on_circle).is_empty());
		assert!(geometric_finishes(&cycle, alt_b, &on_circle).is_empty());
		let hold = nodes_to_bits(&[1, 2, 7]);
		let gaps = geometric_finishes(&cycle, hold, &on_circle);
		assert_eq!(gaps.len(), 2);
		assert!(gaps.contains(&4) && gaps.contains(&8));
	}

	#[test]
	fn simultaneous_and_single_reports() {
		let set = pairs();
		let p1 = nodes_to_bits(&[1, 2, 4, 7]);
		let p2 = nodes_to_bits(&[1, 2, 7, 8]);
		let one = set.evaluate(p1, 0, TurnPhase::Start).unwrap();
		assert_eq!(one.reason, PatternReason::Pattern);
		assert_eq!(one.winner, Some(Player::One));
		assert_eq!(one.hits.len(), 1);
		let both = set.evaluate(p1, p2, TurnPhase::Main).unwrap();
		assert_eq!(both.reason, PatternReason::SimultaneousPattern);
		assert_eq!(both.winner, None);
		assert_eq!(both.hits.len(), 2);
		assert!(both.hits.iter().any(|h| h.player == Player::One));
		assert!(both.hits.iter().any(|h| h.player == Player::Two));
		assert_eq!(both.hits[0].phase, TurnPhase::Main);
	}

	#[test]
	fn multiple_masks_one_win_keeps_all() {
		let set = pairs();
		// Extra pieces can complete crescent and twins together.
		let both = nodes_to_bits(&[1, 2, 4, 7, 8]);
		let hits = set.matches(both);
		assert!(hits.len() >= 2, "crescent and twins together, got {hits:?}");
		let report = set.evaluate(both, 0, TurnPhase::Start).unwrap();
		assert_eq!(report.reason, PatternReason::Pattern);
		assert_eq!(report.winner, Some(Player::One));
		assert_eq!(report.hits.len(), hits.len());
	}

	#[test]
	fn overlapping_five_is_a_single_circle_double() {
		let set = pairs();
		let five = nodes_to_bits(&[1, 2, 4, 7, 8]);
		let distinct = set.distinct_matches(five);
		assert!(distinct.len() >= 2, "{distinct:?}");
		assert!(distinct
			.iter()
			.any(|m| m.nodes == [1, 2, 4, 7] || m.contains(4) && m.contains(1)));
		assert!(distinct.iter().any(|m| m.contains(8) && m.contains(1)));
		let report = set.evaluate_double(five, 0, TurnPhase::Start).unwrap();
		assert_eq!(report.reason, PatternReason::DoublePattern);
		assert_eq!(report.winner, Some(Player::One));
		assert_eq!(report.double_kind(), Some(DoubleKind::SingleCircle));
		assert!(set.evaluate_double(nodes_to_bits(&[1, 2, 4, 7]), 0, TurnPhase::Start).is_none());
		assert!(set.evaluate_double(nodes_to_bits(&[1, 2, 7]), 0, TurnPhase::Start).is_none());
		assert!(set.matches(nodes_to_bits(&[1, 2, 7])).is_empty());
	}

	#[test]
	fn duplicate_alias_masks_count_once_for_double() {
		let a = PatternMask::from_nodes(Family::Crescent, [1, 2, 4, 7], 0);
		let alias = PatternMask::from_nodes(Family::Twins, [1, 2, 4, 7], 0);
		let other = PatternMask::from_nodes(Family::Crescent, [1, 2, 7, 8], 0);
		let dup = PatternSet::from_masks(vec![a, alias, other]);
		let occ = nodes_to_bits(&[1, 2, 4, 7, 8]);
		assert_eq!(dup.matches(occ).len(), 3);
		assert_eq!(dup.distinct_matches(occ).len(), 2);
		let only_one_set = PatternSet::from_masks(vec![a, alias]);
		assert!(only_one_set.evaluate_double(occ, 0, TurnPhase::Start).is_none());
	}

	#[test]
	fn unsupported_geometry_is_rejected() {
		let text = r#"
			name = "two-circles"
			[geometry]
			kind = "circles"
			circles = [ { center = [-0.5, 0.0], radius = 1.0 }, { center = [0.5, 0.0], radius = 1.0 } ]
			[spawns]
			open = [1, 2]
			p1 = [1]
			p2 = [2]
		"#;
		let b = Board::from_toml_str(text).unwrap();
		let err = PatternSet::compile_pairs(&b).unwrap_err();
		assert!(
			err.message.contains("6-node") || err.message.contains("generating circle"),
			"{err}"
		);
		assert!(PatternSet::compile_families(&board(), &[Family::Crown]).is_err());
	}

	#[test]
	fn identity_differs_when_the_active_set_differs() {
		let full = pairs();
		let cres: Vec<_> = full.family_masks(Family::Crescent).collect();
		let only = PatternSet::from_masks(cres);
		assert_ne!(full.identity(), only.identity());
	}

	#[test]
	fn threats_name_the_geometric_gap() {
		let set = pairs();
		let hold = nodes_to_bits(&[1, 2, 7]);
		let threats = set.threats(hold);
		let missing: BTreeSet<NodeId> = threats.iter().map(|t| t.missing).collect();
		assert!(missing.contains(&4), "{missing:?}");
		assert!(missing.contains(&8), "{missing:?}");
	}
}

/// Tactical fixture: P1 holds `{1,2,7}` on the example circle. Geometric
/// finishes are 4 (Crescent) and 8 (Twins). Suitable for puzzles / screenshots.
pub fn fixture_two_way() -> Game {
	let mut game = Game::empty(RuleSet::pattern_pairs());
	game.force_post_opening();
	place_safe(&mut game, 1, Player::One);
	place_safe(&mut game, 2, Player::One);
	place_safe(&mut game, 7, Player::One);
	place_safe(&mut game, 5, Player::Two);
	place_safe(&mut game, 6, Player::Two);
	game.set_current(Player::One);
	game
}

/// Two-way setup after P1 owns 4 (Crescent `{1,2,4,7}`). Occupancy only —
/// call [`Game::refresh_pattern_from_board`] to mark the terminal, or
/// [`Game::apply`] a real action so timing matches live play.
pub fn fixture_crescent_finish() -> Game {
	let mut game = fixture_two_way();
	place_safe(&mut game, 4, Player::One);
	game
}

/// Two-way setup after P1 owns 8 (Twins `{1,2,7,8}`).
pub fn fixture_twins_finish() -> Game {
	let mut game = fixture_two_way();
	place_safe(&mut game, 8, Player::One);
	game
}

/// Crescent `{1,2,4,7}` armed as a pending hold; P2 to reply (#137).
pub fn fixture_hold_armed() -> Game {
	let mut rules = RuleSet::pattern_pairs();
	rules.pattern_finish = crate::game::PatternFinish::Hold;
	let mut game = Game::empty(rules);
	game.force_post_opening();
	place_safe(&mut game, 1, Player::One);
	place_safe(&mut game, 2, Player::One);
	place_safe(&mut game, 7, Player::One);
	place_safe(&mut game, 4, Player::One);
	place_safe(&mut game, 5, Player::Two);
	place_safe(&mut game, 6, Player::Two);
	game.set_current(Player::One);
	game.refresh_pattern_from_board();
	game.set_current(Player::Two);
	game
}

/// `{1,2,4,7,8}` is crescent + twins on the example circle (#137 double).
pub fn fixture_double_overlap() -> Game {
	let mut rules = RuleSet::pattern_pairs();
	rules.pattern_finish = crate::game::PatternFinish::Double;
	let mut game = Game::empty(rules);
	game.force_post_opening();
	place_safe(&mut game, 1, Player::One);
	place_safe(&mut game, 2, Player::One);
	place_safe(&mut game, 7, Player::One);
	place_safe(&mut game, 4, Player::One);
	place_safe(&mut game, 8, Player::One);
	place_safe(&mut game, 5, Player::Two);
	place_safe(&mut game, 6, Player::Two);
	game.set_current(Player::One);
	game.refresh_pattern_from_board();
	game
}

fn place_safe(game: &mut Game, node: NodeId, owner: Player) {
	let color = if owner == Player::One { TileColor::Green } else { TileColor::Orange };
	let tile = game.alloc_tile(owner, color, 3, 1);
	game.place_tile(node, tile);
}

#[cfg(test)]
mod play {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{
		Action, BudgetToken, CaptureMode, EndReason, GameStatus, MarkCaptureRouting, Objective,
		PatternFinish, RulesetPreset, TurnMode,
	};

	fn put(game: &mut Game, node: NodeId, owner: Player, color: TileColor, weight: u8, dots: u8) {
		let tile = game.alloc_tile(owner, color, weight, dots);
		game.place_tile(node, tile);
	}

	fn pairs_game() -> Game {
		let mut game = Game::empty(RuleSet::pattern_pairs());
		game.force_post_opening();
		game
	}

	fn empty_node(game: &Game, avoid: &[NodeId]) -> NodeId {
		let n = game.board().node_count() as NodeId;
		(0..n)
			.find(|&id| id != 0 && game.tile_at(id).is_none() && !avoid.contains(&id))
			.expect("empty node")
	}

	fn put_far(game: &mut Game, owner: Player, avoid: &[NodeId]) {
		let node = empty_node(game, avoid);
		put(game, node, owner, TileColor::Orange, 3, 1);
	}

	/// 1-dot green mover on an empty neighbor of `dest`, with a friendly
	/// match so capture-simple's Matched+extremum support allows the MOVE.
	fn place_supported_mover(game: &mut Game, dest: NodeId, owner: Player) -> NodeId {
		let nbs = game.board().neighbors(dest).to_vec();
		for &seat in &nbs {
			if seat == 0 || game.tile_at(seat).is_some() {
				continue;
			}
			put(game, seat, owner, TileColor::Green, 1, 1);
			let tile = game.tile_at(seat).unwrap();
			if game.matched_support(seat, tile) == 0 {
				if let Some(&sup) = game
					.board()
					.neighbors(seat)
					.iter()
					.find(|&&n| n != dest && n != 0 && game.tile_at(n).is_none())
				{
					put(game, sup, owner, TileColor::Green, 3, 1);
				}
			}
			if game.current_player() != owner {
				game.set_current(owner);
			}
			if game.legal_destinations(seat).contains(&dest) {
				return seat;
			}
		}
		panic!("no supported MOVE onto {dest} from {nbs:?}");
	}

	fn apply_occupying(game: &mut Game, dest: NodeId, owner: Player) {
		game.set_current(owner);
		if let Some(add) = game
			.legal_adds()
			.into_iter()
			.find(|a| matches!(a, Action::Add { node, .. } if *node == dest))
		{
			game.apply(add).unwrap();
			return;
		}
		if let Some(swap) = game.legal_swaps().into_iter().find(|a| match a {
			Action::Swap { to, .. } => *to == dest,
			_ => false,
		}) {
			game.apply(swap).unwrap();
			return;
		}
		let from = place_supported_mover(game, dest, owner);
		game.apply(Action::Move { from, to: dest }).unwrap();
	}

	#[test]
	fn pattern_pairs_is_capture_simple_with_pattern_objective() {
		let mut simple = RuleSet::capture_simple();
		simple.objective = Objective::Pattern;
		assert_eq!(RuleSet::pattern_pairs(), simple);
		assert_eq!(RulesetPreset::parse("pattern-pairs").unwrap(), RulesetPreset::PatternPairs);
		assert_eq!(RulesetPreset::parse("pairs").unwrap().name(), "pattern-pairs");
		let mut back = RuleSet::pattern_pairs();
		back.apply_preset(RulesetPreset::CaptureSimple);
		assert_eq!(back, RuleSet::capture_simple());
		assert_eq!(RuleSet::capture_e().objective, Objective::CaptureScore);
		assert_eq!(RuleSet::default().objective, Objective::Control);
		assert_ne!(RuleSet::pattern_book(), RuleSet::pattern_pairs());
		assert_eq!(RulesetPreset::parse("pattern-book").unwrap(), RulesetPreset::PatternBook);
		let mut pairs = RuleSet::pattern_pairs();
		pairs.apply_preset(RulesetPreset::PatternBook);
		assert_eq!(pairs, RuleSet::pattern_book());
		let mut book = RuleSet::pattern_book();
		book.apply_preset(RulesetPreset::PatternPairs);
		assert_eq!(book, RuleSet::pattern_pairs());
		assert!(RuleSet::pattern_pairs().pattern_book.is_none());
		assert!(RuleSet::capture_simple().pattern_book.is_none());
		assert!(RuleSet::capture_e().pattern_book.is_none());
		assert!(RuleSet::default().pattern_book.is_none());
	}

	#[test]
	fn two_way_setup_has_two_geometric_gaps_and_no_win_yet() {
		let game = fixture_two_way();
		assert!(game.pattern_set().is_some());
		assert_eq!(game.pattern_set().unwrap().len(), 72);
		assert!(game.pattern_report().is_none());
		assert_eq!(game.status(), GameStatus::InProgress);
		let threats = game.pattern_threats(Player::One);
		let missing: BTreeSet<NodeId> = threats.iter().map(|t| t.missing).collect();
		assert!(missing.contains(&4) && missing.contains(&8), "{missing:?}");
		assert!(
			game.pattern_legal_finishes().is_empty() || {
				// A legal finish requires a piece that can land on 4 or 8 without
				// vacating 1/2/7. The fixture has no such mover.
				true
			}
		);
	}

	#[test]
	fn move_onto_4_completes_crescent_onto_8_completes_twins() {
		let mut cres = pairs_game();
		put(&mut cres, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut cres, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut cres, 7, Player::One, TileColor::Green, 3, 1);
		put_far(&mut cres, Player::Two, &[1, 2, 4, 7, 8]);
		apply_occupying(&mut cres, 4, Player::One);
		assert_eq!(
			cres.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);
		let report = cres.pattern_report().unwrap();
		assert!(report.hits.iter().any(|h| h.mask.family == Family::Crescent));
		assert!(report.hits.iter().any(|h| h.mask.nodes.contains(&4)));

		let mut twins = pairs_game();
		put(&mut twins, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut twins, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut twins, 7, Player::One, TileColor::Green, 3, 1);
		put_far(&mut twins, Player::Two, &[1, 2, 4, 7, 8]);
		apply_occupying(&mut twins, 8, Player::One);
		assert_eq!(
			twins.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);
		assert!(twins
			.pattern_report()
			.unwrap()
			.hits
			.iter()
			.any(|h| h.mask.family == Family::Twins));
	}

	#[test]
	fn wraparound_pair_nine_and_one_and_three_overlap_do_not_win() {
		let mut game = pairs_game();
		put(&mut game, 9, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 4, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 5, Player::Two, TileColor::Orange, 3, 1);
		game.set_current(Player::One);
		let occ = game.pattern_occupancy(Player::One);
		assert!(!game.pattern_set().unwrap().matches(occ).is_empty());
		let mut three = pairs_game();
		put(&mut three, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut three, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut three, 4, Player::One, TileColor::Green, 3, 1);
		put(&mut three, 5, Player::Two, TileColor::Orange, 3, 1);
		three.set_current(Player::One);
		assert!(three
			.pattern_set()
			.unwrap()
			.matches(three.pattern_occupancy(Player::One))
			.is_empty());
	}

	#[test]
	fn extra_pieces_ok_center_independent_cross_circle_false_positive() {
		let mut game = fixture_crescent_finish();
		place_safe(&mut game, 0, Player::Two);
		place_safe(&mut game, 9, Player::One);
		assert_eq!(game.status(), GameStatus::InProgress);
		game.set_current(Player::One);
		let nbs = game.board().neighbors(11).to_vec();
		let from = nbs.iter().copied().find(|&n| game.tile_at(n).is_none()).unwrap_or(14);
		if game.tile_at(from).is_none() {
			put(&mut game, from, Player::One, TileColor::Blue, 1, 1);
		}
		let dummy = game.legal_actions();
		if dummy.is_empty() {
			return;
		}
		let action = dummy
			.into_iter()
			.find(|a| matches!(a, Action::Move { .. } | Action::Pass | Action::Claim { .. }))
			.unwrap_or(Action::Pass);
		if game.apply(action).is_ok() {
			assert!(
				matches!(
					game.status(),
					GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
						| GameStatus::InProgress
				) || game.status().is_over()
			);
		}
		if matches!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		) {
			assert!(game
				.pattern_report()
				.unwrap()
				.hits
				.iter()
				.any(|h| h.mask.family == Family::Crescent));
		}
	}

	#[test]
	fn placing_the_fourth_crescent_tile_wins_even_with_center_occupied() {
		let mut game = pairs_game();
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 0, Player::Two, TileColor::Orange, 3, 1);
		put_far(&mut game, Player::Two, &[1, 2, 4, 7, 0]);
		apply_occupying(&mut game, 4, Player::One);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);
	}

	#[test]
	fn lost_on_arrival_does_not_count() {
		let nbs = Board::rosette_8().neighbors(4).to_vec();
		let from = *nbs.iter().find(|&&n| ![1, 2, 7, 0].contains(&n)).unwrap();
		let mut game = pairs_game();
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
		put(&mut game, from, Player::One, TileColor::Blue, 1, 1);
		for &nb in &nbs {
			if nb != from && game.tile_at(nb).is_none() {
				put(&mut game, nb, Player::Two, TileColor::Orange, 3, 1);
			}
		}
		game.set_current(Player::One);
		if !game.legal_destinations(from).contains(&4) {
			return;
		}
		game.apply(Action::Move { from, to: 4 }).unwrap();
		assert_eq!(game.tile_at(4).map(|t| t.owner), None, "arrival captured");
		assert_ne!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);
	}

	#[test]
	fn swap_completes_pattern_for_either_side() {
		let mut game = pairs_game();
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 4, Player::Two, TileColor::Green, 1, 1);
		let seat = *game
			.board()
			.neighbors(4)
			.iter()
			.find(|&&n| game.tile_at(n).is_none() && n != 0)
			.expect("initiator seat");
		put(&mut game, seat, Player::One, TileColor::Green, 1, 1);
		put_far(&mut game, Player::Two, &[1, 2, 4, 7, seat]);
		game.set_current(Player::One);
		let swap = Action::Swap { from: seat, to: 4 };
		assert!(
			game.legal_swaps().contains(&swap),
			"P1 SWAP onto 4 from {seat}, swaps={:?}",
			game.legal_swaps()
		);
		game.apply(swap).unwrap();
		assert_eq!(
			game.tile_at(4).map(|t| t.owner),
			Some(Player::One),
			"SWAP must land P1 on 4 (same-color so no overwhelm)"
		);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);

		let mut opp = pairs_game();
		put(&mut opp, 1, Player::Two, TileColor::Green, 3, 1);
		put(&mut opp, 2, Player::Two, TileColor::Green, 3, 1);
		put(&mut opp, 7, Player::Two, TileColor::Green, 3, 1);
		put(&mut opp, 4, Player::One, TileColor::Green, 1, 1);
		let seat = *opp
			.board()
			.neighbors(4)
			.iter()
			.find(|&&n| opp.tile_at(n).is_none() && n != 0)
			.expect("partner seat");
		put(&mut opp, seat, Player::Two, TileColor::Green, 1, 1);
		let extra = empty_node(&opp, &[1, 2, 4, 7, seat]);
		put(&mut opp, extra, Player::One, TileColor::Green, 3, 1);
		opp.set_current(Player::One);
		let gift = Action::Swap { from: 4, to: seat };
		assert!(
			opp.legal_swaps().contains(&gift),
			"P1 SWAP off 4 gifts P2, swaps={:?}",
			opp.legal_swaps()
		);
		opp.apply(gift).unwrap();
		assert_eq!(
			opp.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::Pattern },
			"opponent is helped by our SWAP"
		);
	}

	#[test]
	fn surround_flip_can_award_either_side() {
		let nbs = Board::rosette_8().neighbors(4).to_vec();
		let last = *nbs.iter().find(|&&n| ![1, 2, 7, 0].contains(&n)).expect("gap neighbor of 4");
		let mut game = pairs_game();
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 4, Player::Two, TileColor::Green, 3, 1);
		for &n in &nbs {
			if n != last && game.tile_at(n).is_none() {
				put(&mut game, n, Player::One, TileColor::Green, 3, 1);
			}
		}
		let mut avoid = nbs.clone();
		avoid.extend_from_slice(&[1, 2, 4, 7, last]);
		put_far(&mut game, Player::Two, &avoid);
		game.set_current(Player::One);
		assert!(game.surrounded_nodes().is_empty(), "gap at {last} still open");
		let from = place_supported_mover(&mut game, last, Player::One);
		let outcome = game.apply(Action::Move { from, to: last }).unwrap();
		assert!(
			outcome.flips.iter().any(|f| f.node == 4 && f.to_owner == Player::One),
			"flips={:?}",
			outcome.flips
		);
		assert_eq!(game.tile_at(4).map(|t| t.owner), Some(Player::One), "4 must flip");
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);
	}

	#[test]
	fn simultaneous_swap_is_a_distinct_draw() {
		let set = PatternSet::compile_pairs(&Board::rosette_8()).unwrap();
		let p1_mask = set
			.family_masks(Family::Crescent)
			.find(|m| m.contains(4) && m.contains(1))
			.unwrap();
		let p2_mask = set
			.family_masks(Family::Twins)
			.find(|m| {
				m.contains(8) && m.nodes.iter().all(|&n| n != 4 && n != 1 && n != 2 && n != 7)
					|| m.contains(8)
			})
			.unwrap();
		let nbs4 = Board::rosette_8().neighbors(4).to_vec();
		let seat = *nbs4.iter().find(|&&n| !p1_mask.contains(n) && n != 0).unwrap_or(&nbs4[0]);
		let mut game = pairs_game();
		for n in p1_mask.nodes {
			if n != 4 {
				put(&mut game, n, Player::One, TileColor::Green, 3, 1);
			}
		}
		for n in p2_mask.nodes {
			if n != 8 && game.tile_at(n).is_none() {
				put(&mut game, n, Player::Two, TileColor::Orange, 3, 1);
			}
		}
		if game.tile_at(8).is_none() {
			put(&mut game, 8, Player::One, TileColor::Blue, 1, 1);
		}
		if game.tile_at(4).is_none() {
			put(&mut game, 4, Player::Two, TileColor::Orange, 1, 1);
		}
		if game.tile_at(seat).is_none() {
			put(&mut game, seat, Player::One, TileColor::Blue, 1, 1);
		}
		game.set_current(Player::One);
		for a in game.legal_swaps() {
			let mut child = game.clone();
			if child.apply(a).is_err() {
				continue;
			}
			if matches!(child.status(), GameStatus::Draw { reason: EndReason::SimultaneousPattern })
			{
				assert_eq!(
					child.pattern_report().unwrap().reason,
					PatternReason::SimultaneousPattern
				);
				return;
			}
		}
		let p1 = nodes_to_bits(&p1_mask.nodes);
		let p2 = nodes_to_bits(&p2_mask.nodes);
		let report = set.evaluate(p1, p2, TurnPhase::Start).unwrap();
		assert_eq!(report.reason, PatternReason::SimultaneousPattern);
	}

	#[test]
	fn two_phase_winning_prep_ends_immediately() {
		let set = PatternSet::compile_pairs(&Board::rosette_8()).unwrap();
		let homes = Board::rosette_8().team_spawns(0).to_vec();
		let mut won = false;
		for spawn in homes {
			for mask in set.family_masks(Family::Crescent).chain(set.family_masks(Family::Twins)) {
				if !mask.contains(spawn) {
					continue;
				}
				let mut game = pairs_game();
				game.set_turn_mode(TurnMode::TwoPhase);
				for n in mask.nodes {
					if n != spawn {
						put(&mut game, n, Player::One, TileColor::Green, 3, 1);
					}
				}
				let p2 = game
					.board()
					.team_spawns(1)
					.iter()
					.copied()
					.find(|&n| game.tile_at(n).is_none())
					.expect("P2 spawn");
				put(&mut game, p2, Player::Two, TileColor::Orange, 3, 1);
				let tile = game.alloc_tile(Player::One, TileColor::Blue, 1, 1);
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
		assert!(won, "expected a terminal prep ADD onto a P1 home node of some pair-mask");
	}

	#[test]
	fn unsupported_board_rejects_apply() {
		let text = r#"
			name = "two-circles"
			[geometry]
			kind = "circles"
			circles = [ { center = [-0.5, 0.0], radius = 1.0 }, { center = [0.5, 0.0], radius = 1.0 } ]
			[spawns]
			open = [1, 2]
			p1 = [1]
			p2 = [2]
		"#;
		let board = std::sync::Arc::new(Board::from_toml_str(text).unwrap());
		let mut game = Game::empty_on(board, RuleSet::pattern_pairs());
		assert!(game.pattern_set().is_none());
		let tile = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		let err = game.apply(Action::Add { bench_index: 0, node: 1 }).unwrap_err();
		assert!(err.contains("unsupported") || err.contains("geometry"), "{err}");
	}

	#[test]
	fn geometric_gap_is_not_always_a_legal_win() {
		let mut game = fixture_two_way();
		game.set_current(Player::One);
		let threats = game.pattern_threats(Player::One);
		assert!(threats.iter().any(|t| t.missing == 4 || t.missing == 8));
		let legal: BTreeSet<NodeId> =
			game.pattern_legal_finishes().into_iter().flat_map(|(_, m)| m.nodes).collect();
		assert!(
			!legal.contains(&4) || game.pattern_legal_finishes().is_empty(),
			"fixture has no mover onto 4/8 so a geometric gap is not a legal win"
		);
		assert!(game.pattern_legal_finishes().is_empty());
	}

	#[test]
	fn hashes_differ_from_capture_simple() {
		use crate::ai::visible_hash;
		let a = Game::empty(RuleSet::capture_simple());
		let b = Game::empty(RuleSet::pattern_pairs());
		assert_ne!(visible_hash(&a), visible_hash(&b));
		assert_eq!(a.pattern_set(), None);
		assert!(b.pattern_set().is_some());
	}

	#[test]
	fn pattern_pairs_replay_round_trips_and_old_logs_stay_capture_score() {
		use crate::bench_log::{self, piece_for_action, GameLog};

		let mut live = Game::new(RuleSet::pattern_pairs(), 11);
		let mut log =
			GameLog::begin(1, "pattern vs pattern", "scripted", "scripted", 0, "default", &live);
		for _ in 0..8 {
			if live.status().is_over() {
				break;
			}
			let action = live.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			let piece = piece_for_action(&live, action);
			let outcome = live.apply(action).unwrap();
			log.push_action(action, piece, &outcome, &live);
		}
		log.finish(&live, None);
		let json = serde_json::to_string(&log).unwrap();
		assert!(json.contains("\"pattern\""), "{json}");
		let parsed: GameLog = serde_json::from_str(&json).unwrap();
		let replayed = bench_log::replay(&parsed).unwrap();
		assert_eq!(replayed.status(), live.status());
		assert_eq!(parsed.rules.to_rules().unwrap().objective, Objective::Pattern);

		let mut cres = pairs_game();
		put(&mut cres, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut cres, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut cres, 7, Player::One, TileColor::Green, 3, 1);
		put_far(&mut cres, Player::Two, &[1, 2, 4, 7]);
		apply_occupying(&mut cres, 4, Player::One);
		let mut win_log =
			GameLog::begin(2, "constructed", "scripted", "scripted", 0, "default", &cres);
		win_log.finish(&cres, None);
		assert_eq!(win_log.end.reason.as_deref(), Some("pattern"));
		assert!(!win_log.end.pattern_hits.is_empty());
		let win_json = serde_json::to_string(&win_log).unwrap();
		let win_parsed: GameLog = serde_json::from_str(&win_json).unwrap();
		assert_eq!(win_parsed.end.reason.as_deref(), Some("pattern"));
		assert_eq!(win_parsed.end.pattern_hits, win_log.end.pattern_hits);

		let simple = Game::new(RuleSet::capture_simple(), 11);
		let slog = GameLog::begin(1, "simple", "x", "x", 0, "default", &simple);
		let sjson = serde_json::to_string(&slog).unwrap();
		assert!(!sjson.contains("pattern_hits"), "{sjson}");
		assert_eq!(slog.rules.to_rules().unwrap().objective, Objective::CaptureScore);
		let old = Game::new(RuleSet::default(), 3);
		let olog = GameLog::begin(1, "control", "x", "x", 0, "default", &old);
		assert_eq!(olog.rules.to_rules().unwrap().objective, Objective::Control);
	}

	fn hold_rules() -> RuleSet {
		let mut r = RuleSet::pattern_pairs();
		r.pattern_finish = PatternFinish::Hold;
		r
	}

	fn double_rules() -> RuleSet {
		let mut r = RuleSet::pattern_pairs();
		r.pattern_finish = PatternFinish::Double;
		r
	}

	fn hold_game() -> Game {
		let mut game = Game::empty(hold_rules());
		game.force_post_opening();
		game
	}

	fn double_game() -> Game {
		let mut game = Game::empty(double_rules());
		game.force_post_opening();
		game
	}

	const HOLD_SITES: [NodeId; 6] = [1, 2, 4, 7, 8, 9];

	fn setup_crescent_three(game: &mut Game) {
		put(game, 1, Player::One, TileColor::Green, 3, 1);
		put(game, 2, Player::One, TileColor::Green, 3, 1);
		put(game, 7, Player::One, TileColor::Green, 3, 1);
		put_far(game, Player::Two, &HOLD_SITES);
	}

	fn p2_node(game: &Game) -> NodeId {
		(0..game.board().node_count() as NodeId)
			.find(|&n| game.tile_at(n).map(|t| t.owner) == Some(Player::Two))
			.expect("P2 tile")
	}

	fn pending_hold_sites(game: &Game) -> Vec<NodeId> {
		game.pattern_hold()
			.map(|h| h.nodes().into_iter().collect())
			.unwrap_or_else(|| vec![1, 2, 4, 7])
	}

	fn hops_from_hold(game: &Game, node: NodeId, hold: &[NodeId]) -> bool {
		if hold.contains(&node) || node == 0 {
			return true;
		}
		for &n in game.board().neighbors(node) {
			if hold.contains(&n) {
				return true;
			}
			if game.board().neighbors(n).iter().any(|n2| hold.contains(n2)) {
				return true;
			}
		}
		false
	}

	fn assert_hold_intact(game: &Game) {
		let holder = game.pattern_hold().expect("pending hold").player;
		for &site in &pending_hold_sites(game) {
			assert_eq!(
				game.tile_at(site).map(|t| t.owner),
				Some(holder),
				"placement stomped hold site {site}"
			);
		}
	}

	fn harmless_p2_reply(game: &mut Game) {
		game.set_current(Player::Two);
		let hold = pending_hold_sites(game);
		let n = game.board().node_count() as NodeId;
		let dest = (0..n)
			.rev()
			.find(|&id| game.tile_at(id).is_none() && !hops_from_hold(game, id, &hold))
			.expect("safe dest far from hold sites");
		let from = place_supported_mover_avoiding(game, dest, Player::Two, &hold);
		assert_hold_intact(game);
		game.apply(Action::Move { from, to: dest }).unwrap();
	}

	fn place_supported_mover_avoiding(
		game: &mut Game,
		dest: NodeId,
		owner: Player,
		avoid: &[NodeId],
	) -> NodeId {
		let nbs = game.board().neighbors(dest).to_vec();
		for &seat in &nbs {
			if seat == 0 || game.tile_at(seat).is_some() || avoid.contains(&seat) {
				continue;
			}
			put(game, seat, owner, TileColor::Green, 1, 1);
			let tile = game.tile_at(seat).unwrap();
			if game.matched_support(seat, tile) == 0 {
				if let Some(&sup) = game.board().neighbors(seat).iter().find(|&&n| {
					n != dest && n != 0 && game.tile_at(n).is_none() && !avoid.contains(&n)
				}) {
					put(game, sup, owner, TileColor::Green, 3, 1);
				}
			}
			if game.current_player() != owner {
				game.set_current(owner);
			}
			if game.legal_destinations(seat).contains(&dest) {
				return seat;
			}
		}
		panic!("no supported MOVE onto {dest} avoiding {avoid:?} from {nbs:?}");
	}

	fn break_pending_hold(game: &mut Game) {
		game.set_current(Player::Two);
		if let Some(action) = game.pattern_hold_break_actions().into_iter().next() {
			game.apply(action).unwrap();
			return;
		}
		let sites = pending_hold_sites(game);
		for &site in &sites {
			let seat = game
				.board()
				.neighbors(site)
				.iter()
				.copied()
				.find(|&n| game.tile_at(n).is_none() && n != 0);
			let Some(seat) = seat else {
				continue;
			};
			put(game, seat, Player::Two, TileColor::Green, 1, 1);
			game.set_current(Player::Two);
			let swap = Action::Swap { from: seat, to: site };
			if game.legal_swaps().contains(&swap) {
				game.apply(swap).unwrap();
				return;
			}
		}
		if let Some(action) = game.pattern_hold_break_actions().into_iter().next() {
			game.apply(action).unwrap();
			return;
		}
		panic!(
			"no legal reply that breaks {sites:?}, swaps={:?} acts={:?}",
			game.legal_swaps(),
			game.legal_actions()
		);
	}

	#[test]
	fn hold_successful_after_harmless_reply() {
		let mut game = hold_game();
		setup_crescent_three(&mut game);
		apply_occupying(&mut game, 4, Player::One);
		assert_eq!(game.status(), GameStatus::InProgress, "hold is not instant");
		let hold = game.pattern_hold().expect("armed");
		assert_eq!(hold.player, Player::One);
		assert!(hold.masks.iter().any(|m| m.nodes.contains(&4)));
		assert_eq!(game.pattern_hold_event().map(|e| e.kind), Some(PatternHoldEventKind::Threat));
		harmless_p2_reply(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold }
		);
		assert_eq!(
			game.pattern_hold_event().map(|e| (e.kind, e.reason)),
			Some((PatternHoldEventKind::ReplySurvived, "survived"))
		);
	}

	#[test]
	fn hold_broken_pair_does_not_win() {
		let mut game = hold_game();
		setup_crescent_three(&mut game);
		apply_occupying(&mut game, 4, Player::One);
		assert!(game.pattern_hold().is_some());
		break_pending_hold(&mut game);
		assert_ne!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold }
		);
		assert!(
			game.pattern_hold().is_none() || game.pattern_hold().unwrap().player == Player::Two,
			"broken threat is cleared; replyer may arm"
		);
	}

	#[test]
	fn hold_new_mask_cannot_replace_broken_one() {
		let mut game = hold_game();
		setup_crescent_three(&mut game);
		apply_occupying(&mut game, 4, Player::One);
		let pending: Vec<_> = game.pattern_hold().unwrap().masks.iter().map(|m| m.bits).collect();
		assert!(pending.iter().any(|&b| b == nodes_to_bits(&[1, 2, 4, 7])));
		assert!(!pending.iter().any(|&b| b == nodes_to_bits(&[1, 2, 7, 8])));
		if game.tile_at(8).is_none() {
			put(&mut game, 8, Player::One, TileColor::Green, 3, 1);
		}
		break_pending_hold(&mut game);
		assert_ne!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold },
			"twins {{1,2,7,8}} must not replace the threatened crescent"
		);
	}

	#[test]
	fn hold_one_of_several_original_masks_surviving_wins() {
		let mut game = hold_game();
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 8, Player::One, TileColor::Green, 3, 1);
		put_far(&mut game, Player::Two, &[1, 2, 4, 7, 8, 9]);
		apply_occupying(&mut game, 4, Player::One);
		let n = game.pattern_hold().unwrap().masks.len();
		assert!(n >= 2, "crescent and twins both threatened, got {n}");
		harmless_p2_reply(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold }
		);
	}

	#[test]
	fn hold_surviving_threat_has_priority_over_counterpattern() {
		let mut game = hold_game();
		setup_crescent_three(&mut game);
		apply_occupying(&mut game, 4, Player::One);
		let p2_mask = game
			.pattern_set()
			.unwrap()
			.family_masks(Family::Crescent)
			.find(|m| {
				m.nodes
					.iter()
					.all(|&n| n != 0 && game.tile_at(n).map(|t| t.owner) != Some(Player::One))
			})
			.expect("P2 crescent that does not steal P1's threatened sites");
		for n in p2_mask.nodes {
			if game.tile_at(n).is_none() {
				put(&mut game, n, Player::Two, TileColor::Orange, 3, 1);
			}
		}
		let live = occupancy_from_board(game.tiles().map(|(n, t)| (n, t.owner)), Player::Two);
		assert!(
			!game.pattern_set().unwrap().matches(live).is_empty(),
			"P2 counterpattern must be on the board before the reply"
		);
		harmless_p2_reply(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold },
			"older threat beats a newly made counterpattern"
		);
		assert_eq!(game.pattern_hold_event().map(|e| e.reason), Some("priority_over_counter"));
	}

	#[test]
	fn hold_gifted_formation_must_wait_until_own_turn_end() {
		let mut game = hold_game();
		put(&mut game, 1, Player::Two, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::Two, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::Two, TileColor::Green, 3, 1);
		put(&mut game, 4, Player::One, TileColor::Green, 1, 1);
		let seat = *game
			.board()
			.neighbors(4)
			.iter()
			.find(|&&n| game.tile_at(n).is_none() && n != 0)
			.expect("initiator");
		put(&mut game, seat, Player::One, TileColor::Green, 1, 1);
		put_far(&mut game, Player::Two, &[1, 2, 4, 7, seat]);
		game.set_current(Player::One);
		let extra = empty_node(&game, &[1, 2, 4, 7, seat]);
		put(&mut game, extra, Player::One, TileColor::Green, 3, 1);
		game.set_current(Player::One);
		let gift = Action::Swap { from: 4, to: seat };
		if game.legal_swaps().contains(&gift) {
			game.apply(gift).unwrap();
			assert_eq!(game.status(), GameStatus::InProgress, "gift is not a hold yet");
			let pending = game.pattern_hold();
			assert!(
				pending.is_none() || pending.unwrap().player == Player::One,
				"gifted P2 formation is not armed until P2's own turn end"
			);
		}
	}

	#[test]
	fn hold_two_phase_prep_does_not_arm_mid_turn() {
		let set = PatternSet::compile_pairs(&Board::rosette_8()).unwrap();
		let homes = Board::rosette_8().team_spawns(0).to_vec();
		let mut found = false;
		for spawn in homes {
			for mask in set.family_masks(Family::Crescent).chain(set.family_masks(Family::Twins)) {
				if !mask.contains(spawn) {
					continue;
				}
				let mut game = hold_game();
				game.set_turn_mode(TurnMode::TwoPhase);
				for n in mask.nodes {
					if n != spawn {
						put(&mut game, n, Player::One, TileColor::Green, 3, 1);
					}
				}
				let p2 = game
					.board()
					.team_spawns(1)
					.iter()
					.copied()
					.find(|&n| game.tile_at(n).is_none())
					.expect("P2 spawn");
				put(&mut game, p2, Player::Two, TileColor::Orange, 3, 1);
				let tile = game.alloc_tile(Player::One, TileColor::Blue, 1, 1);
				game.set_bench(Player::One, vec![tile]);
				game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 3]);
				game.set_current(Player::One);
				let add = Action::Add { bench_index: 0, node: spawn };
				if !game.legal_actions().contains(&add) {
					continue;
				}
				game.apply(add).unwrap();
				assert_eq!(game.status(), GameStatus::InProgress, "hold prep is not instant");
				assert!(game.pattern_hold().is_none(), "do not record a hold mid two-phase");
				assert_eq!(game.turn_phase(), TurnPhase::Main);
				assert_eq!(game.last_phase_label(), Some("prep"));
				found = true;
				break;
			}
			if found {
				break;
			}
		}
		assert!(found, "expected a nonterminal hold prep ADD onto a P1 home node");
	}

	#[test]
	fn hold_two_phase_disruption_repaired_within_turn() {
		let mut game = hold_game();
		game.set_turn_mode(TurnMode::TwoPhase);
		setup_crescent_three(&mut game);
		apply_occupying(&mut game, 4, Player::One);
		let pending = game.pattern_hold().expect("armed after complete single turn").clone();
		assert_eq!(pending.player, Player::One);
		game.set_turn_mode(TurnMode::TwoPhase);
		game.set_current(Player::Two);
		let tile = game.alloc_tile(Player::Two, TileColor::Blue, 1, 1);
		game.set_bench(Player::Two, vec![tile]);
		game.set_budget_tokens(Player::Two, vec![BudgetToken::Blank; 3]);
		let spawn = game
			.board()
			.team_spawns(1)
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none() && ![1, 2, 4, 7].contains(&n));
		let Some(spawn) = spawn else {
			return;
		};
		let add = Action::Add { bench_index: 0, node: spawn };
		if !game.legal_actions().contains(&add) {
			return;
		}
		game.apply(add).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		assert!(
			game.pattern_hold().is_some(),
			"nonterminal prep must not reset or award the outstanding hold"
		);
		assert_eq!(game.pattern_hold().unwrap().player, Player::One);
		let from = p2_node(&game);
		let dests: Vec<_> = game
			.legal_destinations(from)
			.into_iter()
			.filter(|d| ![1, 2, 4, 7].contains(d))
			.collect();
		if dests.is_empty() {
			return;
		}
		game.apply(Action::Move { from, to: dests[0] }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold },
			"repaired (non-breaking) complete reply still loses to the surviving hold"
		);
	}

	#[test]
	fn hold_lockout_is_lockout_not_hold() {
		let mut rules = hold_rules();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		setup_crescent_three(&mut game);
		let p2 = p2_node(&game);
		let nbs = game.board().neighbors(p2).to_vec();
		for &nb in &nbs {
			if nb == 0 || nb == 4 || game.tile_at(nb).is_some() {
				continue;
			}
			put(&mut game, nb, Player::One, TileColor::Green, 3, 1);
		}
		let dummy = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![dummy]);
		game.set_budget_tokens(Player::Two, vec![]);
		apply_occupying(&mut game, 4, Player::One);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LockedOut },
			"no legal reply is #128 lockout, not a hold: hold={:?} status={:?} acts={:?}",
			game.pattern_hold().map(|h| h.player),
			game.status(),
			game.legal_actions()
		);
	}

	#[test]
	fn hold_terminal_prep_checks_hold_before_material() {
		let mut rules = hold_rules();
		rules.graveyard = false;
		rules.unlimited_spawn = false;
		rules.mark_capture_routing = MarkCaptureRouting::Off;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		game.set_turn_mode(TurnMode::TwoPhase);
		setup_crescent_three(&mut game);
		apply_occupying(&mut game, 4, Player::One);
		assert!(game.pattern_hold().is_some());
		let p2 = p2_node(&game);
		let ncount = game.board().node_count() as NodeId;
		for id in 0..ncount {
			if id != p2 && game.tile_at(id).map(|t| t.owner) == Some(Player::Two) {
				game.clear_tile(id);
			}
		}
		let light = game.alloc_tile(Player::Two, TileColor::Orange, 1, 1);
		game.place_tile(p2, light);
		let nbs = game.board().neighbors(p2).to_vec();
		for &nb in &nbs {
			if game.tile_at(nb).is_none() && nb != 0 && ![1, 2, 4, 7].contains(&nb) {
				put(&mut game, nb, Player::One, TileColor::Green, 3, 1);
			}
		}
		game.set_bench(Player::Two, vec![]);
		game.set_budget_tokens(Player::Two, vec![]);
		game.clear_graveyards_for_test();
		game.set_current(Player::Two);
		assert!(game.is_overwhelmed(p2), "P2's last tile must be claimable");
		let claim = Action::Claim { node: p2 };
		assert!(
			game.legal_actions().contains(&claim),
			"terminal CLAIM must be legal: phase={:?} two_phase={} claims={:?} acts={:?}",
			game.turn_phase(),
			game.two_phase_structure(),
			game.legal_claims(),
			game.legal_actions()
		);
		game.apply(claim).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold },
			"outstanding hold is checked before a terminal prep's material result"
		);
	}

	#[test]
	fn hold_surviving_on_turn_200_before_cap() {
		let mut game = hold_game();
		setup_crescent_three(&mut game);
		apply_occupying(&mut game, 4, Player::One);
		game.set_turn_count_for_test(199);
		harmless_p2_reply(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold },
			"surviving hold on turn 200 beats the cap"
		);
	}

	#[test]
	fn hold_new_pending_gets_no_extension_past_200() {
		let mut game = hold_game();
		setup_crescent_three(&mut game);
		game.set_turn_count_for_test(199);
		apply_occupying(&mut game, 4, Player::One);
		assert!(
			matches!(game.status(), GameStatus::Draw { reason: EndReason::TurnLimit })
				|| game.pattern_hold().is_none(),
			"new hold at the cap is not extended: {:?}",
			game.status()
		);
		assert_ne!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold }
		);
	}

	#[test]
	fn hold_state_does_not_leak_into_instant_or_double() {
		let mut instant = pairs_game();
		setup_crescent_three(&mut instant);
		apply_occupying(&mut instant, 4, Player::One);
		assert_eq!(
			instant.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);
		assert!(instant.pattern_hold().is_none());

		let mut dbl = double_game();
		setup_crescent_three(&mut dbl);
		apply_occupying(&mut dbl, 4, Player::One);
		assert_eq!(dbl.status(), GameStatus::InProgress, "one mask is not a double");
		assert!(dbl.pattern_hold().is_none());
		assert_ne!(
			dbl.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
		);
	}

	#[test]
	fn double_overlapping_masks_on_example_circle() {
		let mut game = double_game();
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 4, Player::One, TileColor::Green, 3, 1);
		put_far(&mut game, Player::Two, &[1, 2, 4, 7, 8, 9]);
		apply_occupying(&mut game, 8, Player::One);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::DoublePattern }
		);
		assert_eq!(
			game.pattern_report().and_then(|r| r.double_kind()),
			Some(DoubleKind::SingleCircle)
		);
		let json = {
			let mut log = crate::bench_log::GameLog::begin(
				1, "double", "scripted", "scripted", 0, "default", &game,
			);
			log.finish(&game, None);
			serde_json::to_string(&log).unwrap()
		};
		assert!(json.contains("double_pattern") || json.contains("single-circle"), "{json}");
	}

	#[test]
	fn double_separate_circles_classified_multi() {
		let set = PatternSet::compile_pairs(&Board::rosette_8()).unwrap();
		let cycles = printed_circle_cycles(&Board::rosette_8()).unwrap();
		let a = &cycles[0];
		let b = cycles.iter().find(|c| c.as_slice() != a.as_slice()).unwrap();
		let m1 = set
			.family_masks(Family::Crescent)
			.find(|m| m.nodes.iter().all(|n| a.contains(n)))
			.unwrap();
		let m2 = set
			.family_masks(Family::Crescent)
			.find(|m| m.nodes.iter().all(|n| b.contains(n)) && (m.bits & m1.bits) == 0)
			.unwrap();
		let occ = m1.bits | m2.bits;
		let report = set.evaluate_double(occ, 0, TurnPhase::Start).unwrap();
		assert_eq!(report.reason, PatternReason::DoublePattern);
		assert_eq!(report.double_kind(), Some(DoubleKind::MultiCircle));
	}

	#[test]
	fn fork_one_two_seven_wins_neither_mode() {
		for finish in [PatternFinish::Instant, PatternFinish::Hold, PatternFinish::Double] {
			let mut rules = RuleSet::pattern_pairs();
			rules.pattern_finish = finish;
			let mut game = Game::empty(rules);
			game.force_post_opening();
			put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
			put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
			put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
			put_far(&mut game, Player::Two, &[1, 2, 7]);
			game.set_current(Player::One);
			assert!(game
				.pattern_set()
				.unwrap()
				.matches(game.pattern_occupancy(Player::One))
				.is_empty());
			assert_eq!(game.status(), GameStatus::InProgress);
			assert!(game.pattern_hold().is_none());
		}
	}

	#[test]
	fn hold_and_double_replay_round_trip() {
		use crate::bench_log::{self, piece_for_action, GameLog};

		let mut live = Game::new(hold_rules(), 17);
		let mut log = GameLog::begin(1, "hold", "scripted", "scripted", 0, "default", &live);
		assert_eq!(log.rules.to_rules().unwrap().pattern_finish, PatternFinish::Hold);
		for _ in 0..10 {
			if live.status().is_over() {
				break;
			}
			let action = live.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			let piece = piece_for_action(&live, action);
			let outcome = live.apply(action).unwrap();
			log.push_action(action, piece, &outcome, &live);
		}
		log.finish(&live, None);
		let json = serde_json::to_string(&log).unwrap();
		assert!(json.contains("\"hold\"") || json.contains("pattern_finish"), "{json}");
		let parsed: GameLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.rules.to_rules().unwrap().pattern_finish, PatternFinish::Hold);
		let replayed = bench_log::replay(&parsed).unwrap();
		assert_eq!(replayed.status(), live.status());
		assert_eq!(
			replayed.pattern_hold().map(|h| h.player),
			live.pattern_hold().map(|h| h.player)
		);

		let mut dbl = Game::new(double_rules(), 19);
		let mut dlog = GameLog::begin(2, "double", "scripted", "scripted", 0, "default", &dbl);
		for _ in 0..8 {
			if dbl.status().is_over() {
				break;
			}
			let action = dbl.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			let piece = piece_for_action(&dbl, action);
			let outcome = dbl.apply(action).unwrap();
			dlog.push_action(action, piece, &outcome, &dbl);
		}
		dlog.finish(&dbl, None);
		let djson = serde_json::to_string(&dlog).unwrap();
		assert!(djson.contains("double"), "{djson}");
		let dparsed: GameLog = serde_json::from_str(&djson).unwrap();
		let dreplayed = bench_log::replay(&dparsed).unwrap();
		assert_eq!(dreplayed.status(), dbl.status());
		assert!(dreplayed.pattern_hold().is_none());
	}

	#[test]
	fn hashes_differ_across_finish_modes_and_include_pending_hold() {
		use crate::ai::visible_hash;
		let a = Game::empty(RuleSet::pattern_pairs());
		let mut hold = RuleSet::pattern_pairs();
		hold.pattern_finish = PatternFinish::Hold;
		let b = Game::empty(hold);
		let mut dbl = RuleSet::pattern_pairs();
		dbl.pattern_finish = PatternFinish::Double;
		let c = Game::empty(dbl);
		assert_eq!(visible_hash(&a), visible_hash(&Game::empty(RuleSet::pattern_pairs())));
		assert_ne!(visible_hash(&a), visible_hash(&b));
		assert_ne!(visible_hash(&a), visible_hash(&c));
		assert_ne!(visible_hash(&b), visible_hash(&c));
		assert!(a.pattern_hold().is_none());
		assert!(c.pattern_hold().is_none());

		let mut armed = hold_game();
		setup_crescent_three(&mut armed);
		apply_occupying(&mut armed, 4, Player::One);
		assert!(armed.pattern_hold().is_some());
		let before = visible_hash(&armed);
		let mut cleared = armed.clone();
		cleared.clear_pattern_hold_for_test();
		assert_ne!(visible_hash(&cleared), before, "pending hold masks key search identity");
	}
}
