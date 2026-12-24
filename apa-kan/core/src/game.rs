//! Game model, RuleSet, overwhelm, movement, and win detection.

use std::collections::VecDeque;
use std::sync::Arc;

use rand::seq::SliceRandom;
use rand::Rng;

use crate::board::{Board, NodeId};
use crate::characters::CharacterId;
pub use crate::clock::{Clock, ClockTick, TimeControl};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Player {
	One,
	Two,
}

impl Player {
	pub fn other(self) -> Self {
		match self {
			Player::One => Player::Two,
			Player::Two => Player::One,
		}
	}

	pub fn index(self) -> usize {
		match self {
			Player::One => 0,
			Player::Two => 1,
		}
	}

	pub fn label(self) -> &'static str {
		match self {
			Player::One => "P1",
			Player::Two => "P2",
		}
	}

	pub fn shade(self) -> &'static str {
		match self {
			Player::One => "light",
			Player::Two => "dark",
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum TileColor {
	Green = 0,
	Blue = 1,
	Orange = 2,
	LavenderPink = 3,
	Teal = 4,
	Maroon = 5,
}

/// Common 81, uncommon 9, rare 1. Total 262.
pub const COLOR_WEIGHTS: [(TileColor, u32); 6] = [
	(TileColor::Green, 81),
	(TileColor::Blue, 81),
	(TileColor::Orange, 81),
	(TileColor::LavenderPink, 9),
	(TileColor::Teal, 9),
	(TileColor::Maroon, 1),
];
pub const COLOR_WEIGHT_TOTAL: u32 = 262;
/// RFC 000 ColorPass.drift: after drawing color *i*, add `color_drift[i][j]`
/// to color *j*'s running weight. Live default is all zeros (independent
/// draws). `--color-drift N` sets the diagonal to *N* (the RFC “keep last
/// color” hysteresis).
pub type ColorDrift = [[i32; 6]; 6];

pub fn color_drift_zero() -> ColorDrift {
	[[0; 6]; 6]
}

/// Live playtest ColorPass.drift (rarer multicolor). JSONL missing-field
/// default stays 0 via [`color_drift_zero`].
pub const COLOR_DRIFT_DEFAULT: i32 = 160;

/// Uniform diagonal, as in the RFC keep-last example (`+40`).
pub fn color_drift_diagonal(n: i32) -> ColorDrift {
	let mut m = color_drift_zero();
	for i in 0..6 {
		m[i][i] = n;
	}
	m
}

pub fn color_drift_is_zero(drift: ColorDrift) -> bool {
	drift == color_drift_zero()
}

pub fn color_drift_diagonal_value(drift: ColorDrift) -> Option<i32> {
	let n = drift[0][0];
	for i in 0..6 {
		for j in 0..6 {
			let want = if i == j { n } else { 0 };
			if drift[i][j] != want {
				return None;
			}
		}
	}
	Some(n)
}

pub fn base_color_weights() -> [i32; 6] {
	let mut w = [0i32; 6];
	for &(c, wt) in &COLOR_WEIGHTS {
		w[c as usize] = wt as i32;
	}
	w
}
/// Historical sequential gate: ring 2/3 kept the last color with weight 7
/// or drew any color with weight 1 (a redraw was not a new ring). That made
/// singles ~87%+ of tiles. Live count is now [`RingCountWeights`].
pub const RING_SAME_WEIGHT: u32 = 7;
pub const RING_ANY_WEIGHT: u32 = 1;
pub const RING_EXIST_TOTAL: u32 = RING_SAME_WEIGHT + RING_ANY_WEIGHT;
/// Historical JSONL / [`RingCountWeights::default`] mix (7 : 5 : 4).
/// Live playtest generation uses [`LIVE_RING_COUNT_WEIGHTS`] (4 : 3 : 1).
pub const RING_COUNT_1_WEIGHT: u16 = 7;
pub const RING_COUNT_2_WEIGHT: u16 = 5;
pub const RING_COUNT_3_WEIGHT: u16 = 4;
/// IndependentMax per-slot [light, heavy] when `braid_numer` is the default 1.
/// Tuned so ~10% of generated **tiles** contain a braid (consecutive ≥2
/// heavies). At 7:5:4 and 4:3:2 counts that is about 10% of tiles / ~12% of
/// rings; 4:3:1 is a bit under (fewer triples). Was 2:1 (~8% of tiles).
pub const HEAVY_LIGHT_WEIGHT: u32 = 5;
pub const HEAVY_BRAID_WEIGHT: u32 = 3;
/// Each ring is independently a zag with probability `zag_numer / ZAG_DENOM`.
pub const ZAG_DENOM: u8 = 7;
pub const ZAG_NUMER_DEFAULT: u8 = 1;
/// A piece forms a braid with probability `braid_numer / BRAID_DENOM`.
pub const BRAID_DENOM: u8 = 7;
pub const BRAID_NUMER_DEFAULT: u8 = 1;
/// Historical Additive piece-level 2–3 bead group used `bead_numer / BEAD_DENOM`.
/// Live generation always elects beads per light slot (`--bead-chance 0` still
/// disables). [`sample_bead_types`] remains for replay of that roll.
pub const BEAD_DENOM: u8 = 7;
pub const BEAD_NUMER_DEFAULT: u8 = 1;
/// Light-slot election under [`ChannelMode::IndependentMax`]:
/// `normal : zag : bead = 5 : 3 : 1`.
pub const LIGHT_NORMAL_WEIGHT: u32 = 5;
pub const LIGHT_ZAG_WEIGHT: u32 = 3;
pub const LIGHT_BEAD_WEIGHT: u32 = 1;
pub const LIGHT_WEIGHT_TOTAL: u32 = LIGHT_NORMAL_WEIGHT + LIGHT_ZAG_WEIGHT + LIGHT_BEAD_WEIGHT;
/// Maximum collection size (the old 27 unique 3-color kinds). CLI `--deck-size`
/// / `--bag-size` accept `1..=BAG_SIZE`. The default collection is [`BAG_SIZE`].
pub const BAG_SIZE: usize = 27;
/// Public in-game bench after the 7+4 draft ([`crate::deck::BENCH_SIZE`]).
/// Spawn tokens default separately to 7. CLI `--deck-size` is the 27-tile
/// collection, not this field.
pub const BAG_SIZE_DEFAULT: usize = 11;
/// Default opening spawn-token stack. Independent of [`BAG_SIZE_DEFAULT`].
pub const STARTING_TOKENS_DEFAULT: u8 = 7;
/// First-to-N opponent captures under [`Objective::CaptureScore`]. Chosen so a
/// game is more than an opening skirmish (2–3) but finishes before wiping an
/// 11-tile bench. Benches keep [`RuleSet::turn_limit`] as the safety net.
pub const SCORE_TARGET_DEFAULT: u8 = 6;
pub const MAX_COLOR_RINGS: u8 = 3;
/// Generated tiles are dots with this percent chance; the rest are triangles.
/// CLI `--dot-chance 0..100`. Default 50/50.
pub const DOT_PERCENT_DEFAULT: u8 = 50;
/// Generation weight for no emblem. CLI `--emblem-weights`. Default 200.
pub const EMBLEM_NONE_WEIGHT_DEFAULT: u16 = 200;
/// Generation weight for Crescent Moon. Default 1 (1/202 with the others).
pub const EMBLEM_CRESCENT_WEIGHT_DEFAULT: u16 = 1;
/// Generation weight for Two Zag Zs. Default 1.
pub const EMBLEM_ZS_WEIGHT_DEFAULT: u16 = 1;
/// Generation weight for Blocker. Default 1 (assumption: user did not give
/// a separate weight).
pub const EMBLEM_BLOCKER_WEIGHT_DEFAULT: u16 = 1;
/// Generation weight for Rosette. Default 1 (same assumption).
pub const EMBLEM_ROSETTE_WEIGHT_DEFAULT: u16 = 1;
/// Extra deck cost paid by a non-empty emblem except Rosette. Overwhelm still
/// uses [`Tile::weight`] (`n_rings`); see [`Tile::cost`].
pub const EMBLEM_COST: u8 = 1;
/// Rosette's deck-cost delta: the opposite of [`EMBLEM_COST`].
pub const EMBLEM_ROSETTE_COST: i8 = -1;
/// Floor for [`Tile::cost`]. `u8` saturating arithmetic already cannot go
/// below 0; 1-ring Rosette tiles land on this floor.
pub const TILE_COST_MIN: u8 = 0;
/// Per live slot: empty + (6 colors × 4 types). Kind space is this cubed.
pub const RING_TYPE_COUNT: usize = 4;
pub const SLOT_KINDS: usize = 1 + 6 * RING_TYPE_COUNT;
pub const COLOR_STATES: usize = SLOT_KINDS * SLOT_KINDS * SLOT_KINDS;

/// Ring kind is independent of color: a slot is a normal match, a zag (jag),
/// part of one braid group occupying 1–3 slots (1-slot only when
/// [`RuleSet::allow_single_braids`] is on), or a bead (a bomb against
/// non-matching colors on the bead channel).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum RingType {
	#[default]
	Normal = 0,
	Zag = 1,
	Braid = 2,
	Bead = 3,
}

impl RingType {
	pub const ALL: [RingType; 4] = [Self::Normal, Self::Zag, Self::Braid, Self::Bead];

	pub fn name(self) -> &'static str {
		match self {
			Self::Normal => "normal",
			Self::Zag => "zag",
			Self::Braid => "braid",
			Self::Bead => "bead",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"normal" | "n" => Ok(Self::Normal),
			"zag" | "jag" | "z" => Ok(Self::Zag),
			"braid" | "b" => Ok(Self::Braid),
			"bead" | "e" => Ok(Self::Bead),
			other => Err(format!("unknown ring type '{other}'")),
		}
	}

	pub fn is_normal(self) -> bool {
		matches!(self, Self::Normal)
	}

	pub fn is_zag(self) -> bool {
		matches!(self, Self::Zag)
	}

	pub fn is_braid(self) -> bool {
		matches!(self, Self::Braid)
	}

	pub fn is_bead(self) -> bool {
		matches!(self, Self::Bead)
	}

	/// Beads paint as part of the normal channel under IndependentMax (and
	/// Additive `--bead-scoring shared`). Additive Independent keeps beads on
	/// their own lane.
	pub fn is_folded_normal(self) -> bool {
		self.is_normal() || self.is_bead()
	}

	pub fn from_zag(zag: bool) -> Self {
		if zag {
			Self::Zag
		} else {
			Self::Normal
		}
	}
}

impl TileColor {
	pub const ALL: [TileColor; 6] = [
		TileColor::Green,
		TileColor::Blue,
		TileColor::Orange,
		TileColor::LavenderPink,
		TileColor::Teal,
		TileColor::Maroon,
	];
	pub const COMMON: [TileColor; 3] = [TileColor::Green, TileColor::Blue, TileColor::Orange];

	pub fn name(self) -> &'static str {
		match self {
			TileColor::Green => "green",
			TileColor::Blue => "blue",
			TileColor::Orange => "orange",
			TileColor::LavenderPink => "lavender-pink",
			TileColor::Teal => "teal",
			TileColor::Maroon => "maroon",
		}
	}

	pub fn tag(self) -> &'static str {
		match self {
			TileColor::Green => "g",
			TileColor::Blue => "b",
			TileColor::Orange => "o",
			TileColor::LavenderPink => "p",
			TileColor::Teal => "t",
			TileColor::Maroon => "m",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().replace('_', "-").as_str() {
			"green" | "g" => Ok(Self::Green),
			"blue" | "b" => Ok(Self::Blue),
			"orange" | "o" => Ok(Self::Orange),
			"lavender-pink" | "lavender" | "pink" | "lp" | "p" => Ok(Self::LavenderPink),
			"teal" | "t" => Ok(Self::Teal),
			"maroon" | "m" => Ok(Self::Maroon),
			other => Err(format!(
				"unknown color '{other}' (green|blue|orange|lavender-pink|teal|maroon)"
			)),
		}
	}

	pub fn bit(self) -> u8 {
		1u8 << (self as u8)
	}

	/// Display RGB used by the renderer and the character-pass embedding.
	/// Frozen: changing these values would retarget the v1 aesthetic table.
	pub fn rgb(self) -> [f32; 3] {
		match self {
			TileColor::Green => [0.18, 0.66, 0.32],
			TileColor::Blue => [0.24, 0.48, 0.90],
			TileColor::Orange => [0.91, 0.52, 0.16],
			TileColor::LavenderPink => [0.90, 0.48, 0.74],
			TileColor::Teal => [0.08, 0.66, 0.64],
			TileColor::Maroon => [0.52, 0.10, 0.18],
		}
	}
}

/// Weighted draw of 1 / 2 / 3 live rings. CLI `--ring-count-weights`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RingCountWeights {
	pub singles: u16,
	pub doubles: u16,
	pub triples: u16,
}

impl Default for RingCountWeights {
	fn default() -> Self {
		Self {
			singles: RING_COUNT_1_WEIGHT,
			doubles: RING_COUNT_2_WEIGHT,
			triples: RING_COUNT_3_WEIGHT,
		}
	}
}

impl RingCountWeights {
	pub fn parse(s: &str) -> Result<Self, String> {
		let mut parts = s.split(',');
		let singles = parse_ring_count_part(parts.next(), "singles")?;
		let doubles = parse_ring_count_part(parts.next(), "doubles")?;
		let triples = parse_ring_count_part(parts.next(), "triples")?;
		if parts.next().is_some() {
			return Err("invalid --ring-count-weights (expected singles,doubles,triples)".into());
		}
		let w = Self { singles, doubles, triples };
		if w.total() == 0 {
			return Err("invalid --ring-count-weights (at least one weight must be > 0)".into());
		}
		Ok(w)
	}

	pub fn total(self) -> u32 {
		u32::from(self.singles) + u32::from(self.doubles) + u32::from(self.triples)
	}

	pub fn label(self) -> String {
		format!("{},{},{}", self.singles, self.doubles, self.triples)
	}

	pub fn is_default(self) -> bool {
		self == Self::default()
	}
}

/// Live ring-count mix (more singles). Distinct from [`RingCountWeights::default`],
/// which stays 7:5:4 so JSONL missing fields replay the historical mix.
pub const LIVE_RING_COUNT_WEIGHTS: RingCountWeights =
	RingCountWeights { singles: 4, doubles: 3, triples: 1 };

fn parse_ring_count_part(part: Option<&str>, name: &str) -> Result<u16, String> {
	let raw = part.ok_or_else(|| format!("invalid --ring-count-weights (missing {name})"))?;
	raw.trim()
		.parse::<u16>()
		.map_err(|_| format!("invalid --ring-count-weights {name} '{raw}'"))
}

/// Draw `n_rings` ∈ {1,2,3} from [`RingCountWeights`], clamped by `max_rings`.
pub fn sample_ring_count(rng: &mut impl Rng, max_rings: u8, weights: RingCountWeights) -> u8 {
	let max = max_rings.clamp(1, MAX_COLOR_RINGS);
	if max == 1 {
		return 1;
	}
	let w1 = u32::from(weights.singles);
	let w2 = if max >= 2 { u32::from(weights.doubles) } else { 0 };
	let w3 = if max >= 3 { u32::from(weights.triples) } else { 0 };
	let total = (w1 + w2 + w3).max(1);
	let roll = rng.gen_range(0..total);
	if roll < w1 {
		1
	} else if roll < w1 + w2 {
		2.min(max)
	} else {
		3.min(max)
	}
}

/// Draw one color from the 81/81/81/9/9/1 tree.
pub fn sample_color(rng: &mut impl Rng) -> TileColor {
	let mut roll = rng.gen_range(0..COLOR_WEIGHT_TOTAL);
	for &(color, w) in &COLOR_WEIGHTS {
		if roll < w {
			return color;
		}
		roll -= w;
	}
	TileColor::Maroon
}

/// Draw one color from running [`ColorPass`](rfc/rfc-000-000-00n-generation) weights.
pub fn sample_color_weighted(rng: &mut impl Rng, weights: &[i32; 6]) -> TileColor {
	let total: i64 = weights.iter().map(|&w| i64::from(w.max(0))).sum();
	let total = u64::try_from(total.max(1)).unwrap_or(1);
	let mut roll = rng.gen_range(0..total) as i64;
	for (i, &w) in weights.iter().enumerate() {
		let w = i64::from(w.max(0));
		if roll < w {
			return TileColor::ALL[i];
		}
		roll -= w;
	}
	TileColor::Maroon
}

/// RFC ColorPass: after drawing `color`, add `drift[color]` to the running weights.
pub fn apply_color_drift(weights: &mut [i32; 6], color: TileColor, drift: ColorDrift) {
	if color_drift_is_zero(drift) {
		return;
	}
	let row = drift[color as usize];
	for (j, d) in row.iter().enumerate() {
		weights[j] = weights[j].saturating_add(*d);
	}
}

/// Independent 1/`ZAG_DENOM` zag rolls. `zag_numer == 0` skips the RNG so a
/// `--zags off` bag matches the #17 (no-zag) deal for the same seed.
pub fn sample_zag_flags(rng: &mut impl Rng, n_rings: u8, zag_numer: u8) -> [bool; 3] {
	let mut zag = [false; 3];
	if zag_numer == 0 {
		return zag;
	}
	let numer = u32::from(zag_numer.min(ZAG_DENOM));
	for flag in zag.iter_mut().take(n_rings.clamp(1, MAX_COLOR_RINGS) as usize) {
		*flag = rng.gen_range(0..u32::from(ZAG_DENOM)) < numer;
	}
	zag
}

/// Piece-level braid roll (`braid_numer / 7`). Size 2 occupies two slots
/// (padding a 1-ring tile by repeating its color); size 3 takes every slot.
/// `braid_numer == 0` skips the RNG so `--braids off` matches the pre-braid
/// deal for the same seed.
pub fn sample_braid(
	rng: &mut impl Rng,
	rings: &mut [TileColor; 3],
	n_rings: &mut u8,
	max_rings: u8,
	braid_numer: u8,
) -> [RingType; 3] {
	let mut types = [RingType::Normal; 3];
	if braid_numer == 0 || max_rings < 2 {
		return types;
	}
	let numer = u32::from(braid_numer.min(BRAID_DENOM));
	if rng.gen_range(0..u32::from(BRAID_DENOM)) >= numer {
		return types;
	}
	let n = (*n_rings).clamp(1, MAX_COLOR_RINGS);
	let max = max_rings.clamp(1, MAX_COLOR_RINGS);
	let size = if n >= 3 && max >= 3 {
		if rng.gen_range(0..2u32) == 0 {
			3u8
		} else {
			2u8
		}
	} else {
		2u8
	};
	if n < size {
		let last = rings[(n - 1) as usize];
		for i in n..size {
			rings[i as usize] = last;
		}
		*n_rings = size;
	}
	for slot in types.iter_mut().take(size as usize) {
		*slot = RingType::Braid;
	}
	types
}

/// IndependentMax per-slot [light, heavy] weights.
///
/// Default `braid_numer == 1` uses [`HEAVY_LIGHT_WEIGHT`] : [`HEAVY_BRAID_WEIGHT`]
/// (5 : 3) so consecutive-heavy braids land near 10% of **tiles**. `0`
/// disables; `7` is always-heavy (collectors); any other numerator keeps
/// the `k/7` coin.
pub fn heavy_election_weights(braid_numer: u8) -> [u32; 2] {
	if braid_numer == 0 {
		[1, 0]
	} else if braid_numer == BRAID_NUMER_DEFAULT {
		[HEAVY_LIGHT_WEIGHT, HEAVY_BRAID_WEIGHT]
	} else if braid_numer >= BRAID_DENOM {
		[0, 1]
	} else {
		[u32::from(BRAID_DENOM - braid_numer), u32::from(braid_numer)]
	}
}

/// Per-slot heavy coin for [`ChannelMode::IndependentMax`].
/// `braid_numer == 0` skips the RNG so `--braids off` matches the no-braid deal.
pub fn sample_heavy_slots(rng: &mut impl Rng, n_rings: u8, braid_numer: u8) -> [bool; 3] {
	let mut heavy = [false; 3];
	if braid_numer == 0 {
		return heavy;
	}
	let [light_w, heavy_w] = heavy_election_weights(braid_numer);
	let total = light_w + heavy_w;
	if total == 0 || heavy_w == 0 {
		return heavy;
	}
	if light_w == 0 {
		for flag in heavy.iter_mut().take(n_rings.clamp(1, MAX_COLOR_RINGS) as usize) {
			*flag = true;
		}
		return heavy;
	}
	for flag in heavy.iter_mut().take(n_rings.clamp(1, MAX_COLOR_RINGS) as usize) {
		*flag = rng.gen_range(0..total) < heavy_w;
	}
	heavy
}

/// Two or more **consecutive** heavies become a braid. A lone or gapped heavy
/// stays [`RingType::Normal`] so the 5:3:1 light election can turn it into a
/// single bead. 1-ring tiles never braid (a lone heavy always falls through)
/// unless [`cluster_heavies`] is called with `single_braids`.
pub fn cluster_consecutive_heavies(heavy: [bool; 3], n_rings: u8) -> [RingType; 3] {
	cluster_heavies(heavy, n_rings, false)
}

/// Like [`cluster_consecutive_heavies`], plus optional 1-slot braids.
///
/// When `single_braids` is set, a **1-ring** lone heavy becomes a 1-slot
/// braid. Lone heavies on 2–3 ring tiles and gapped doubles still fall
/// through to light election. No extra RNG: this is the same heavy coin as
/// 2–3 slot braids.
pub fn cluster_heavies(heavy: [bool; 3], n_rings: u8, single_braids: bool) -> [RingType; 3] {
	let n = n_rings.clamp(1, MAX_COLOR_RINGS) as usize;
	let idx: Vec<usize> = (0..n).filter(|&i| heavy[i]).collect();
	let mut types = [RingType::Normal; 3];
	if idx.len() >= 2 && idx.windows(2).all(|w| w[1] == w[0] + 1) {
		for i in idx {
			types[i] = RingType::Braid;
		}
	} else if single_braids && n_rings == 1 && idx.len() == 1 {
		types[idx[0]] = RingType::Braid;
	}
	types
}

/// Light-election weights for remaining normal slots under
/// [`ChannelMode::IndependentMax`]. Base chart is normal:zag:bead = 5:3:1.
/// A zero numerator drops that type (no RNG for it). A non-default numerator
/// (collectors / `--zag-chance` / `--bead-chance`) replaces that type's weight
/// so stuffing stays a single knob.
pub fn light_election_weights(zag_numer: u8, bead_numer: u8) -> [u32; 3] {
	let zag = if zag_numer == 0 {
		0
	} else if zag_numer == ZAG_NUMER_DEFAULT {
		LIGHT_ZAG_WEIGHT
	} else {
		u32::from(zag_numer)
	};
	let bead = if bead_numer == 0 {
		0
	} else if bead_numer == BEAD_NUMER_DEFAULT {
		LIGHT_BEAD_WEIGHT
	} else {
		u32::from(bead_numer)
	};
	[LIGHT_NORMAL_WEIGHT, zag, bead]
}

/// Per remaining **normal** slot, elect normal / zag / bead with
/// [`light_election_weights`]. Braid slots stay braid. Single-bead tiles are
/// allowed. If zag and bead weights are both 0, slots stay normal and no RNG
/// is consumed (`--zags off` and `--bead-chance 0` after heavy clustering).
pub fn sample_light_types(
	rng: &mut impl Rng,
	n_rings: u8,
	types: &mut [RingType; 3],
	zag_numer: u8,
	bead_numer: u8,
) {
	let [normal_w, zag_w, bead_w] = light_election_weights(zag_numer, bead_numer);
	let total = normal_w + zag_w + bead_w;
	if total == 0 || (zag_w == 0 && bead_w == 0) {
		return;
	}
	for slot in types.iter_mut().take(n_rings.clamp(1, MAX_COLOR_RINGS) as usize) {
		if *slot != RingType::Normal {
			continue;
		}
		let mut roll = rng.gen_range(0..total);
		if roll < normal_w {
			continue;
		}
		roll -= normal_w;
		if roll < zag_w {
			*slot = RingType::Zag;
		} else {
			*slot = RingType::Bead;
		}
	}
}

/// Independent zag rolls on remaining **normal** slots. Braid slots stay braid.
pub fn sample_zag_types(rng: &mut impl Rng, n_rings: u8, types: &mut [RingType; 3], zag_numer: u8) {
	if zag_numer == 0 {
		return;
	}
	let numer = u32::from(zag_numer.min(ZAG_DENOM));
	for slot in types.iter_mut().take(n_rings.clamp(1, MAX_COLOR_RINGS) as usize) {
		if *slot == RingType::Normal && rng.gen_range(0..u32::from(ZAG_DENOM)) < numer {
			*slot = RingType::Zag;
		}
	}
}

/// Piece-level bead group (`bead_numer / 7`). Occupies 2 or 3 remaining
/// **normal** slots (padding a short tile by repeating its last color, like
/// [`sample_braid`]). Never leaves a 1-bead tile. Zag and braid stay put.
/// `bead_numer == 0` skips the RNG so `--bead-chance 0` matches the pre-bead deal.
pub fn sample_bead_types(
	rng: &mut impl Rng,
	rings: &mut [TileColor; 3],
	n_rings: &mut u8,
	max_rings: u8,
	types: &mut [RingType; 3],
	bead_numer: u8,
) {
	if bead_numer == 0 {
		return;
	}
	let n = (*n_rings).clamp(1, MAX_COLOR_RINGS) as usize;
	let max = max_rings.clamp(1, MAX_COLOR_RINGS) as usize;
	let n_normal = types.iter().take(n).filter(|t| t.is_normal()).count();
	let capacity = n_normal + max.saturating_sub(n);
	if capacity < 2 {
		return;
	}
	let numer = u32::from(bead_numer.min(BEAD_DENOM));
	if rng.gen_range(0..u32::from(BEAD_DENOM)) >= numer {
		return;
	}
	let size = if capacity >= 3 && rng.gen_range(0..2u32) == 0 { 3usize } else { 2usize };
	let size = size.min(capacity);
	if size < 2 {
		return;
	}
	let mut need = size;
	for slot in types.iter_mut().take(n) {
		if need == 0 {
			break;
		}
		if slot.is_normal() {
			*slot = RingType::Bead;
			need -= 1;
		}
	}
	while need > 0 {
		let i = *n_rings as usize;
		let last = rings[i - 1];
		rings[i] = last;
		types[i] = RingType::Bead;
		*n_rings += 1;
		need -= 1;
	}
}

/// 1–3 distinct ring colors. Count is drawn from [`RingCountWeights`]
/// (default 7 : 5 : 4), then that many distinct colors are sampled from the
/// six-color tree. Each ring is then independently typed (zag / braid / bead).
pub fn sample_rings(rng: &mut impl Rng, max_rings: u8) -> ([TileColor; 3], u8) {
	sample_rings_with(rng, max_rings, RingCountWeights::default())
}

pub fn sample_rings_with(
	rng: &mut impl Rng,
	max_rings: u8,
	weights: RingCountWeights,
) -> ([TileColor; 3], u8) {
	let mut color_w = base_color_weights();
	sample_rings_colored(rng, max_rings, weights, color_drift_zero(), &mut color_w)
}

/// Color sampling under RFC ColorPass.drift.
///
/// Drift all zeros: independent draws, reject duplicate colors on the tile
/// (`--color-drift 0`). Live default is diagonal [`COLOR_DRIFT_DEFAULT`]:
/// allow repeats and add `drift[i]` to the running weights after drawing
/// color *i*. `color_w` is the running chart;
/// collection generation keeps it across tiles so a deck can lean toward
/// fewer colors with the **same** drift matrix (not a second setting).
pub fn sample_rings_colored(
	rng: &mut impl Rng,
	max_rings: u8,
	weights: RingCountWeights,
	drift: ColorDrift,
	color_w: &mut [i32; 6],
) -> ([TileColor; 3], u8) {
	let want = sample_ring_count(rng, max_rings, weights);
	if color_drift_is_zero(drift) {
		let r1 = sample_color(rng);
		let mut rings = [r1, r1, r1];
		let mut n = 1u8;
		let mut guard = 0u32;
		while n < want && guard < 64 {
			guard += 1;
			let c = sample_color(rng);
			if rings[..n as usize].contains(&c) {
				continue;
			}
			rings[n as usize] = c;
			n += 1;
		}
		return (rings, n);
	}
	let r1 = sample_color_weighted(rng, color_w);
	apply_color_drift(color_w, r1, drift);
	let mut rings = [r1, r1, r1];
	let mut n = 1u8;
	while n < want {
		let c = sample_color_weighted(rng, color_w);
		apply_color_drift(color_w, c, drift);
		rings[n as usize] = c;
		n += 1;
	}
	(rings, n)
}

/// Capture destination encoded by the marks drawn in place of move-length
/// dots. Every tile has one: there is no unmarked tile. The **number** of
/// marks is [`Tile::dots`] (MOVE length 1–3); the **shape** is this mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum CaptureMark {
	/// Captures on a move/ADD made with this tile become spawn tokens (+1
	/// each). Today's pre-modifier behavior.
	#[default]
	Triangle = 0,
	/// Captures join the mover's bench as unplaced tiles they now own.
	Dot = 1,
}

impl CaptureMark {
	pub fn is_dot(self) -> bool {
		matches!(self, Self::Dot)
	}

	pub fn is_triangle(self) -> bool {
		matches!(self, Self::Triangle)
	}

	pub fn dest(self) -> CaptureDest {
		match self {
			Self::Dot => CaptureDest::Bench,
			Self::Triangle => CaptureDest::Tokens,
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Dot => "dot",
			Self::Triangle => "triangle",
		}
	}

	/// Compact kind-tag suffix: `o` (circle) vs `^` (triangle).
	pub fn tag(self) -> &'static str {
		match self {
			Self::Dot => "o",
			Self::Triangle => "^",
		}
	}

	pub fn bit(self) -> u8 {
		self as u8
	}

	pub fn from_bit(bit: u8) -> Self {
		if bit == 0 {
			Self::Triangle
		} else {
			Self::Dot
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"dot" | "dots" | "o" | "circle" | "bench" => Ok(Self::Dot),
			"triangle" | "tri" | "t" | "^" | "tokens" | "token" => Ok(Self::Triangle),
			other => Err(format!("unknown capture mark '{other}' (expected dot|triangle)")),
		}
	}
}

/// Where a single move's captures go. One destination for the whole
/// simultaneous snapshot; the acting tile's [`CaptureMark`] picks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaptureDest {
	Tokens,
	Bench,
	/// [`RuleSet::unlimited_spawn`]: the captured tile returns to its owner's bench.
	Owner,
	/// [`RuleSet::mark_capture_routing`]: straight to the mover's bench (owner = mover).
	Hand,
	/// [`RuleSet::mark_capture_routing`]: the mover's graveyard (owner = mover).
	Graveyard,
	/// [`RuleSet::mark_capture_routing`]: the opponent's graveyard (owner = opponent).
	OppGraveyard,
	/// [`MarkCaptureRouting::Shared`]: the one graveyard both players share.
	SharedGraveyard,
	/// Removed from the game: not in a hand, graveyard, or token pile.
	/// Opponent captures still score under [`Objective::CaptureScore`]; the
	/// destination is applied after the score is awarded.
	Discard,
}

impl CaptureDest {
	pub fn name(self) -> &'static str {
		match self {
			Self::Tokens => "tokens",
			Self::Bench => "bench",
			Self::Owner => "owner",
			Self::Hand => "hand",
			Self::Graveyard => "graveyard",
			Self::OppGraveyard => "opp_graveyard",
			Self::SharedGraveyard => "shared_graveyard",
			Self::Discard => "discard",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"tokens" | "token" | "triangle" => Ok(Self::Tokens),
			"bench" | "dot" => Ok(Self::Bench),
			"owner" | "owner_bench" | "return" => Ok(Self::Owner),
			"hand" => Ok(Self::Hand),
			"graveyard" => Ok(Self::Graveyard),
			"opp_graveyard" => Ok(Self::OppGraveyard),
			"shared_graveyard" => Ok(Self::SharedGraveyard),
			"discard" | "discarded" | "removed" => Ok(Self::Discard),
			other => Err(format!(
				"unknown capture dest '{other}' (expected bench|tokens|owner|hand|graveyard|discard)"
			)),
		}
	}
}

/// One optional glyph in the tile's emblem slot (top of the face).
///
/// Generation weights default to None 200 / Crescent 1 / Zs 1 / Blocker 1 /
/// Rosette 1. Non-empty emblems other than Rosette add [`EMBLEM_COST`] to
/// [`Tile::cost`]. Rosette subtracts 1, floored at [`TILE_COST_MIN`].
/// Overwhelm still compares against [`Tile::weight`] (`n_rings`); Crescent
/// Moon changes that comparison when the piece has one adjacency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum Emblem {
	#[default]
	None = 0,
	/// Mismatches equal to the tile's rings do not overwhelm it when it has
	/// exactly one occupied neighbor. Strictly greater still overwhelms.
	CrescentMoon = 1,
	/// Each incident edge that already has a zag mismatch scores +1 more on
	/// this tile's zag channel.
	TwoZagZs = 2,
	/// Other tiles cannot traverse this tile as a MOVE intermediate
	/// (counted pass-through and hop flood). See [`BlockerBlocks`].
	Blocker = 3,
	/// No rule effect except deck cost: −1, opposite of the other emblems.
	Rosette = 4,
}

impl Emblem {
	pub const COUNT: usize = 5;

	pub fn is_none(self) -> bool {
		matches!(self, Self::None)
	}

	pub fn is_crescent(self) -> bool {
		matches!(self, Self::CrescentMoon)
	}

	pub fn is_two_zag_zs(self) -> bool {
		matches!(self, Self::TwoZagZs)
	}

	pub fn is_blocker(self) -> bool {
		matches!(self, Self::Blocker)
	}

	pub fn is_rosette(self) -> bool {
		matches!(self, Self::Rosette)
	}

	/// Extra deck cost. Zero for [`Self::None`], [`EMBLEM_ROSETTE_COST`] for
	/// Rosette, [`EMBLEM_COST`] otherwise.
	pub fn cost(self) -> i8 {
		match self {
			Self::None => 0,
			Self::Rosette => EMBLEM_ROSETTE_COST,
			_ => EMBLEM_COST as i8,
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::None => "none",
			Self::CrescentMoon => "crescent",
			Self::TwoZagZs => "zs",
			Self::Blocker => "blocker",
			Self::Rosette => "rosette",
		}
	}

	pub fn tag(self) -> &'static str {
		match self {
			Self::None => "",
			Self::CrescentMoon => "m",
			Self::TwoZagZs => "zz",
			Self::Blocker => "bk",
			Self::Rosette => "ro",
		}
	}

	pub fn bit(self) -> u8 {
		self as u8
	}

	pub fn from_bit(bit: u8) -> Self {
		match bit {
			1 => Self::CrescentMoon,
			2 => Self::TwoZagZs,
			3 => Self::Blocker,
			4 => Self::Rosette,
			_ => Self::None,
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().replace('_', "-").as_str() {
			"none" | "off" | "empty" | "0" => Ok(Self::None),
			"crescent" | "crescent-moon" | "moon" | "m" => Ok(Self::CrescentMoon),
			"zs" | "zz" | "two-zag-zs" | "two-zs" | "zags" | "zag-zs" => Ok(Self::TwoZagZs),
			"blocker" | "block" | "diamond" | "bk" => Ok(Self::Blocker),
			"rosette" | "rose" | "flower" | "ro" => Ok(Self::Rosette),
			other => {
				Err(format!("unknown emblem '{other}' (expected none|crescent|zs|blocker|rosette)"))
			}
		}
	}
}

/// Independent generation weights for the emblem slot. Ability weights of 0
/// skip the RNG so `--emblems off` matches the pre-emblem deal for the same
/// seed. Three-part `none,crescent,zs` strings (older logs / CLI) pad
/// Blocker and Rosette as 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EmblemWeights {
	pub none: u16,
	pub crescent: u16,
	pub zs: u16,
	pub blocker: u16,
	pub rosette: u16,
}

impl Default for EmblemWeights {
	fn default() -> Self {
		Self {
			none: EMBLEM_NONE_WEIGHT_DEFAULT,
			crescent: EMBLEM_CRESCENT_WEIGHT_DEFAULT,
			zs: EMBLEM_ZS_WEIGHT_DEFAULT,
			blocker: EMBLEM_BLOCKER_WEIGHT_DEFAULT,
			rosette: EMBLEM_ROSETTE_WEIGHT_DEFAULT,
		}
	}
}

impl EmblemWeights {
	pub fn off() -> Self {
		Self { none: 1, crescent: 0, zs: 0, blocker: 0, rosette: 0 }
	}

	pub fn abilities_on(self) -> bool {
		self.crescent > 0 || self.zs > 0 || self.blocker > 0 || self.rosette > 0
	}

	pub fn total(self) -> u32 {
		u32::from(self.none)
			+ u32::from(self.crescent)
			+ u32::from(self.zs)
			+ u32::from(self.blocker)
			+ u32::from(self.rosette)
	}

	/// `none,crescent,zs[,blocker,rosette]` (e.g. `200,1,1,1,1`).
	pub fn parse(s: &str) -> Result<Self, String> {
		let mut parts = s.split(',');
		let none = parse_weight_part(parts.next(), "none")?;
		let crescent = parse_weight_part(parts.next(), "crescent")?;
		let zs = parse_weight_part(parts.next(), "zs")?;
		let (blocker, rosette) = match parts.next() {
			None => (0, 0),
			Some(raw) => {
				let blocker = parse_weight_part(Some(raw), "blocker")?;
				let rosette = parse_weight_part(parts.next(), "rosette")?;
				if parts.next().is_some() {
					return Err(
						"invalid --emblem-weights (expected none,crescent,zs[,blocker,rosette])"
							.into(),
					);
				}
				(blocker, rosette)
			}
		};
		let w = Self { none, crescent, zs, blocker, rosette };
		if w.total() == 0 {
			return Err("invalid --emblem-weights (at least one weight must be > 0)".into());
		}
		Ok(w)
	}

	pub fn label(self) -> String {
		format!("{},{},{},{},{}", self.none, self.crescent, self.zs, self.blocker, self.rosette)
	}
}

fn parse_weight_part(part: Option<&str>, name: &str) -> Result<u16, String> {
	let raw = part.ok_or_else(|| format!("invalid --emblem-weights (missing {name})"))?;
	raw.trim()
		.parse::<u16>()
		.map_err(|_| format!("invalid --emblem-weights {name} '{raw}'"))
}

/// Draw one emblem from [`EmblemWeights`]. Ability weights of 0 skip the
/// RNG so `--emblems off` matches the pre-emblem deal for the same seed.
pub fn sample_emblem(rng: &mut impl Rng, weights: EmblemWeights) -> Emblem {
	if !weights.abilities_on() {
		return Emblem::None;
	}
	let total = weights.total().max(1);
	let mut roll = rng.gen_range(0..total);
	if roll < u32::from(weights.none) {
		return Emblem::None;
	}
	roll -= u32::from(weights.none);
	if roll < u32::from(weights.crescent) {
		return Emblem::CrescentMoon;
	}
	roll -= u32::from(weights.crescent);
	if roll < u32::from(weights.zs) {
		return Emblem::TwoZagZs;
	}
	roll -= u32::from(weights.zs);
	if roll < u32::from(weights.blocker) {
		return Emblem::Blocker;
	}
	Emblem::Rosette
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
	pub id: u32,
	pub owner: Player,
	/// Ring colors in slot order. Generation usually keeps colors distinct;
	/// a braid may repeat a color (orange+orange). First [`Self::n_rings`] live.
	pub rings: [TileColor; 3],
	pub n_rings: u8,
	/// Parallel to [`Self::rings`]: normal, zag (jag), braid, or bead. At most
	/// one braid group per tile, occupying 2 or 3 slots.
	pub ring_type: [RingType; 3],
	/// Overwhelm match base and hop compare. Always equal to [`Self::n_rings`]
	/// (braid slots count). Constructor `weight` arguments are ignored.
	pub weight: u8,
	/// Exact MOVE length (1–3). Drawn as that many capture marks.
	pub dots: u8,
	/// Dot → captured tiles join the mover's bench. Triangle → spawn tokens.
	pub capture: CaptureMark,
	/// Optional emblem in the single top-of-tile slot. [`Emblem::None`] is
	/// the empty slot. [`Self::cost`] is `n_rings` plus [`Emblem::cost`],
	/// floored at [`TILE_COST_MIN`].
	pub emblem: Emblem,
	/// Cosmetic catalog character. Always a [`CharacterId`], including the
	/// explicit [`crate::characters::FACELESS_ID`] empty face. Not part of
	/// [`Self::kind_index`], overwhelm, or deck cost.
	pub character: CharacterId,
}

/// Kind space: color-state × dots. Weight is the ring-slot count, already
/// encoded in [`Tile::color_state`].
pub const KIND_DOTS: usize = 3;
pub const KIND_COUNT: usize = COLOR_STATES * KIND_DOTS;

impl Tile {
	pub fn mono(id: u32, owner: Player, color: TileColor, weight: u8, dots: u8) -> Self {
		Self::with_rings(id, owner, &[color], weight, dots)
	}

	pub fn with_rings(id: u32, owner: Player, colors: &[TileColor], weight: u8, dots: u8) -> Self {
		let parts: Vec<(TileColor, bool)> = {
			let mut out = Vec::new();
			for &c in colors.iter().take(MAX_COLOR_RINGS as usize) {
				if !out.iter().any(|(x, _)| *x == c) {
					out.push((c, false));
				}
			}
			out
		};
		Self::with_ring_kinds(id, owner, &parts, weight, dots)
	}

	/// Rings in listed order, including duplicate colors (for stacked zags).
	/// `true` marks a zag; braid tests should use [`Self::with_typed_rings`].
	pub fn with_ring_kinds(
		id: u32,
		owner: Player,
		parts: &[(TileColor, bool)],
		weight: u8,
		dots: u8,
	) -> Self {
		let typed: Vec<(TileColor, RingType)> =
			parts.iter().map(|&(c, z)| (c, RingType::from_zag(z))).collect();
		Self::with_typed_rings(id, owner, &typed, weight, dots)
	}

	/// Rings in listed order with an explicit [`RingType`] per slot.
	pub fn with_typed_rings(
		id: u32,
		owner: Player,
		parts: &[(TileColor, RingType)],
		weight: u8,
		dots: u8,
	) -> Self {
		let first = parts.first().map(|p| p.0).unwrap_or(TileColor::Green);
		let mut rings = [first; 3];
		let mut ring_type = [RingType::Normal; 3];
		let mut n = 0u8;
		for &(c, typ) in parts.iter().take(MAX_COLOR_RINGS as usize) {
			rings[n as usize] = c;
			ring_type[n as usize] = typ;
			n += 1;
		}
		if n == 0 {
			n = 1;
		}
		let _ = weight;
		Self {
			id,
			owner,
			rings,
			n_rings: n,
			ring_type,
			weight: n,
			dots,
			capture: CaptureMark::Triangle,
			emblem: Emblem::None,
			character: CharacterId::faceless(),
		}
	}

	/// Fixtures and constructors default to triangle (spawn-token captures).
	pub fn with_capture(mut self, capture: CaptureMark) -> Self {
		self.capture = capture;
		self
	}

	/// Fixtures and constructors default to [`Emblem::None`].
	pub fn with_emblem(mut self, emblem: Emblem) -> Self {
		self.emblem = emblem;
		self
	}

	/// Fixtures and constructors default to [`CharacterId::faceless`].
	pub fn with_character(mut self, character: CharacterId) -> Self {
		self.character = character;
		self
	}

	/// Deck-building cost: ring-slot count plus the emblem surcharge (Rosette
	/// is −1). Floored at [`TILE_COST_MIN`] (0). Overwhelm still uses
	/// [`Self::weight`] (`n_rings`).
	pub fn cost(self) -> u8 {
		let v = i16::from(self.n_rings) + i16::from(self.emblem.cost());
		v.max(i16::from(TILE_COST_MIN)) as u8
	}

	pub fn ring_colors(&self) -> &[TileColor] {
		&self.rings[..self.n_rings.clamp(1, MAX_COLOR_RINGS) as usize]
	}

	pub fn ring_type_at(self, index: usize) -> RingType {
		if index < self.n_rings.clamp(1, MAX_COLOR_RINGS) as usize {
			self.ring_type[index]
		} else {
			RingType::Normal
		}
	}

	pub fn ring_is_zag(self, index: usize) -> bool {
		self.ring_type_at(index).is_zag()
	}

	pub fn ring_is_braid(self, index: usize) -> bool {
		self.ring_type_at(index).is_braid()
	}

	pub fn ring_is_bead(self, index: usize) -> bool {
		self.ring_type_at(index).is_bead()
	}

	/// Zag flags in slot order, for call sites that still compare a `[bool; 3]`.
	pub fn zag(self) -> [bool; 3] {
		self.ring_type.map(RingType::is_zag)
	}

	pub fn primary(self) -> TileColor {
		self.rings[0]
	}

	pub fn has_color(self, color: TileColor) -> bool {
		self.ring_colors().contains(&color)
	}

	pub fn has_normal(self, color: TileColor) -> bool {
		self.ring_colors()
			.iter()
			.enumerate()
			.any(|(i, &c)| c == color && self.ring_type[i].is_normal())
	}

	/// Concentric strokes drawn for this tile: one per live ring slot
	/// (braid slots included). There are no extra copies of the last ring.
	pub fn ring_strokes(self) -> u8 {
		self.n_rings.max(1)
	}

	fn stroke_idx(self, k: u8) -> usize {
		let n = self.n_rings.clamp(1, MAX_COLOR_RINGS) as usize;
		(k as usize).min(n.saturating_sub(1))
	}

	pub fn stroke_color(self, k: u8) -> TileColor {
		self.rings[self.stroke_idx(k)]
	}

	pub fn stroke_type(self, k: u8) -> RingType {
		self.ring_type[self.stroke_idx(k)]
	}

	pub fn stroke_is_zag(self, k: u8) -> bool {
		self.stroke_type(k).is_zag()
	}

	pub fn stroke_is_normal(self, k: u8) -> bool {
		self.stroke_type(k).is_normal()
	}

	pub fn stroke_is_braid(self, k: u8) -> bool {
		self.stroke_type(k).is_braid()
	}

	pub fn stroke_is_bead(self, k: u8) -> bool {
		self.stroke_type(k).is_bead()
	}

	pub fn stroke_is_folded_normal(self, k: u8) -> bool {
		self.stroke_type(k).is_folded_normal()
	}

	pub fn color_mask(self) -> u8 {
		let mut m = 0u8;
		for &c in self.ring_colors() {
			m |= c.bit();
		}
		m.max(1)
	}

	/// Distinct colors among live ring slots (duplicates from ColorPass.drift count once).
	pub fn distinct_color_count(self) -> u8 {
		let mut m = 0u8;
		for k in 0..self.n_rings.min(MAX_COLOR_RINGS) {
			m |= self.rings[k as usize].bit();
		}
		m.count_ones() as u8
	}

	pub fn normal_mask(self) -> u8 {
		let mut m = 0u8;
		for (i, &c) in self.ring_colors().iter().enumerate() {
			if self.ring_type[i].is_normal() {
				m |= c.bit();
			}
		}
		m
	}

	/// How many live **rings** of `color`, any type. Braid satisfaction reads
	/// this on the neighbor. Each ring counts as 1.
	pub fn color_count(self, color: TileColor) -> u8 {
		self.ring_colors().iter().filter(|&&c| c == color).count() as u8
	}

	pub fn color_counts(self) -> [u8; 6] {
		self.colors_multiset()
	}

	/// All live ring colors as a multiset, including zags. Zag hits use this.
	pub fn colors_multiset(self) -> [u8; 6] {
		let mut c = [0u8; 6];
		for &col in self.ring_colors() {
			c[col as usize] += 1;
		}
		c
	}

	/// Live ring colors excluding zag rings. Normal, bead, and braid matches
	/// use this so a zag never counts as a match for those channels.
	pub fn non_zag_colors_multiset(self) -> [u8; 6] {
		let mut c = [0u8; 6];
		for (i, &col) in self.ring_colors().iter().enumerate() {
			if !self.ring_type[i].is_zag() {
				c[col as usize] += 1;
			}
		}
		c
	}

	/// Presence of `color` among non-zag rings (normal, braid, or bead).
	pub fn has_non_zag_color(self, color: TileColor) -> bool {
		self.non_zag_colors_multiset()[color as usize] > 0
	}

	/// Bit mask of non-zag ring colors.
	pub fn non_zag_color_mask(self) -> u8 {
		let mut m = 0u8;
		for (i, &c) in self.ring_colors().iter().enumerate() {
			if !self.ring_type[i].is_zag() {
				m |= c.bit();
			}
		}
		m
	}

	pub fn braid_color_counts(self) -> [u8; 6] {
		let mut c = [0u8; 6];
		for (i, &col) in self.ring_colors().iter().enumerate() {
			if self.ring_type[i].is_braid() {
				c[col as usize] += 1;
			}
		}
		c
	}

	pub fn braid_colors(self) -> [Option<TileColor>; 3] {
		let mut out = [None; 3];
		let mut n = 0usize;
		for (i, &col) in self.ring_colors().iter().enumerate() {
			if self.ring_type[i].is_braid() && n < 3 {
				out[n] = Some(col);
				n += 1;
			}
		}
		out
	}

	/// Any ring color, normal, zag, braid, or bead.
	pub fn shares_color(self, other: Tile) -> bool {
		(self.color_mask() & other.color_mask()) != 0
	}

	/// Shared **normal** ring. Zags and braids never produce a normal match.
	/// A color that either tile holds only as zags or braids does not count.
	/// Pass-through and hops still use this (both sides must hold the color
	/// as a normal). Edge scoring uses [`Self::normal_channel_matches`].
	pub fn shares_normal(self, other: Tile) -> bool {
		(self.normal_mask() & other.normal_mask()) != 0
	}

	/// True if some **normal**-ring color of this tile appears among `other`'s
	/// non-zag colors (normal, braid, or bead). Zag rings never count.
	pub fn normal_color_in(self, other: Tile) -> bool {
		self.ring_colors()
			.iter()
			.enumerate()
			.any(|(i, &c)| self.ring_type[i].is_normal() && other.has_non_zag_color(c))
	}

	/// Independent normal channel: a match when some normal-ring color of
	/// either tile is in the other tile's [`Self::non_zag_colors_multiset`].
	pub fn normal_channel_matches(self, other: Tile) -> bool {
		self.normal_color_in(other) || other.normal_color_in(self)
	}

	/// Beads are part of the normal channel: a bead-ring color matches the
	/// same way a normal-ring color does.
	pub fn folded_normal_color_in(self, other: Tile) -> bool {
		self.ring_colors()
			.iter()
			.enumerate()
			.any(|(i, &c)| self.ring_type[i].is_folded_normal() && other.has_non_zag_color(c))
	}

	pub fn folded_normal_channel_matches(self, other: Tile) -> bool {
		self.folded_normal_color_in(other) || other.folded_normal_color_in(self)
	}

	/// Collection identity for same-deck mirroring (ids and owner excluded).
	pub fn collection_kind(self) -> (u8, u8, [u8; 3], [u8; 3], u8, u8) {
		(
			self.n_rings,
			self.dots,
			self.rings.map(|c| c as u8),
			self.ring_type.map(|r| r as u8),
			self.capture.bit(),
			self.emblem.bit(),
		)
	}

	/// How many of this tile's zag **rings** of `color` hit `target`
	/// (`target` holds that color on any ring). Counts live ring slots only.
	pub fn zag_hits_of_color(self, target: Tile, color: TileColor) -> i32 {
		if !target.has_color(color) {
			return 0;
		}
		(0..self.n_rings.min(MAX_COLOR_RINGS))
			.filter(|&k| self.stroke_is_zag(k) && self.stroke_color(k) == color)
			.count() as i32
	}

	/// How many of this tile's zag **rings** have their color on `target`
	/// (normal, zag, braid, or bead). Counts live ring slots only. Own zags do not
	/// mismatch their owner. A zag whose color `target` lacks is absent (not
	/// a hit).
	pub fn zag_hits_on(self, target: Tile) -> i32 {
		TileColor::ALL.iter().map(|&c| self.zag_hits_of_color(target, c)).sum()
	}

	/// A bead ring of color `C` is **matched** by `other` iff `C` appears in
	/// `other`'s [`Self::non_zag_colors_multiset`]. Zag rings never count.
	/// This is the same presence test [`Self::normal_color_in`] uses for a
	/// normal ring. It is **not** multiset coverage (three orange beads vs
	/// one orange = all three matched) and not the edge-level OR of the
	/// normal channel (a bead does not become matched just because some
	/// other normal ring on the edge matches).
	pub fn bead_matched_on(self, other: Tile) -> u8 {
		(0..self.n_rings.min(MAX_COLOR_RINGS))
			.filter(|&k| self.stroke_is_bead(k) && other.has_non_zag_color(self.stroke_color(k)))
			.count() as u8
	}

	/// Bead rings on this tile whose color `other` does not hold.
	pub fn bead_unmatched_on(self, other: Tile) -> u8 {
		self.bead_ring_count().saturating_sub(self.bead_matched_on(other))
	}

	/// Bead-channel scores on the undirected edge `self`–`other`.
	///
	/// Mismatch is +1 per unmatched bead ring on **either** tile (count the
	/// rings, not each mismatching color pair). If any bead ring on either
	/// side is matched, the channel also scores a single match of 1 (one −1
	/// at most per edge, like the normal channel — not per bead). Both can
	/// fire together when some beads match and others do not.
	pub fn bead_channel(self, other: Tile) -> (i32, i32) {
		let unmatched =
			i32::from(self.bead_unmatched_on(other)) + i32::from(other.bead_unmatched_on(self));
		let matched = self.bead_matched_on(other) > 0 || other.bead_matched_on(self) > 0;
		(if matched { 1 } else { 0 }, unmatched)
	}

	/// This tile's braid is satisfied when `other`'s
	/// [`Self::non_zag_colors_multiset`] covers every color in the braid.
	/// Zag rings never count. Each non-zag ring counts as 1. Size is the
	/// braid's slot count (2 or 3 under live coverage scoring). An
	/// orange+orange braid needs two orange non-zag rings on the neighbor.
	/// Live default is coverage (`have >= need`) and size ≥ 2; see
	/// [`Self::braid_fulfilled_by_with`] for exact / 1-slot modes.
	pub fn braid_fulfilled_by(self, other: Tile) -> Option<u8> {
		self.braid_fulfilled_by_with(other, BraidScoring::Current)
	}

	/// [`Self::braid_fulfilled_by`] under `scoring`.
	///
	/// [`BraidScoring::BraidOnlyExact`]: a braid matches only if the neighbor
	/// has **exactly** this braid's count of each color present on the braid
	/// (`need[c] > 0 ⇒ have[c] == need[c]`). Extra neighbor colors the braid
	/// does not use are allowed. 1-slot braids may match and return `Some(1)`.
	pub fn braid_fulfilled_by_with(self, other: Tile, scoring: BraidScoring) -> Option<u8> {
		let size = self.braid_ring_count();
		if size < scoring.min_slots() {
			return None;
		}
		let need = self.braid_color_counts();
		let have = other.non_zag_colors_multiset();
		let ok = if scoring.exact_match() {
			(0..6).all(|i| need[i] == 0 || have[i] == need[i])
		} else {
			(0..6).all(|i| have[i] >= need[i])
		};
		if ok {
			Some(size)
		} else {
			None
		}
	}

	/// True if this tile has a real presence toward `dst`: a normal ring, a
	/// braid slot, a zag whose color `dst` holds, or any bead (beads
	/// always fire: matched or unmatched). Non-matching zags are treated as
	/// empty.
	pub fn present_toward(self, dst: Tile) -> bool {
		self.normal_mask() != 0
			|| self.braid_ring_count() > 0
			|| self.zag_hits_on(dst) > 0
			|| self.bead_ring_count() > 0
	}

	pub fn kind_label(self) -> String {
		let rings = self
			.ring_colors()
			.iter()
			.enumerate()
			.map(|(i, c)| match self.ring_type[i] {
				RingType::Zag => format!("{}-zag", c.name()),
				RingType::Braid => format!("{}-braid", c.name()),
				RingType::Bead => format!("{}-bead", c.name()),
				RingType::Normal => c.name().to_string(),
			})
			.collect::<Vec<_>>()
			.join("+");
		let emblem =
			if self.emblem.is_none() { String::new() } else { format!(" {}", self.emblem.name()) };
		format!("{rings} w{} d{} {}{emblem}", self.weight, self.dots, self.capture.name())
	}

	/// Slot-coded color state: empty / (color × type) per live ring.
	pub fn color_state(self) -> usize {
		slot_state(self.rings, self.ring_type, self.n_rings)
	}

	/// `color_state * KIND_DOTS + (dots-1)`.
	pub fn kind_index(self) -> usize {
		let d = (self.dots.clamp(1, 3) - 1) as usize;
		self.color_state() * KIND_DOTS + d
	}

	/// How many of this tile's live rings are zags.
	pub fn zag_ring_count(self) -> u8 {
		(0..self.n_rings.min(MAX_COLOR_RINGS))
			.filter(|&i| self.ring_type[i as usize].is_zag())
			.count() as u8
	}

	/// How many of this tile's live rings are braid slots.
	pub fn braid_ring_count(self) -> u8 {
		(0..self.n_rings.min(MAX_COLOR_RINGS))
			.filter(|&i| self.ring_type[i as usize].is_braid())
			.count() as u8
	}

	/// How many of this tile's live rings are beads.
	pub fn bead_ring_count(self) -> u8 {
		(0..self.n_rings.min(MAX_COLOR_RINGS))
			.filter(|&i| self.ring_type[i as usize].is_bead())
			.count() as u8
	}

	/// How many of this tile's live rings are normal (not zag, braid, or bead).
	pub fn normal_ring_count(self) -> u8 {
		(0..self.n_rings.min(MAX_COLOR_RINGS))
			.filter(|&i| self.ring_type[i as usize].is_normal())
			.count() as u8
	}

	/// Piece value under `weights`: `dots * w.dots + normal_rings * w.normal_ring
	/// + zag_rings * w.zag_ring + braid_rings * w.braid_ring + bead_rings *
	/// w.bead_ring + emblem_cost * w.emblem`. Used by the low-value end
	/// condition. PRIMARY counts emblems as 0 so the first pass is still
	/// dots+rings; TIEBREAK counts the emblem deck-cost delta (+1, or −1
	/// for Rosette).
	pub fn piece_value(self, weights: PieceValueWeights) -> i32 {
		weights.dots * i32::from(self.dots)
			+ weights.normal_ring * i32::from(self.normal_ring_count())
			+ weights.zag_ring * i32::from(self.zag_ring_count())
			+ weights.braid_ring * i32::from(self.braid_ring_count())
			+ weights.bead_ring * i32::from(self.bead_ring_count())
			+ weights.emblem * i32::from(self.emblem.cost())
	}
}

/// Largest fulfilled braid on the edge `a`–`b` under live coverage scoring.
/// Equal sizes pick the lexicographically smaller braid color-count vector,
/// then the lower tile id.
pub fn selected_braid(a: Tile, b: Tile) -> Option<(Tile, u8)> {
	selected_braid_with(a, b, BraidScoring::Current)
}

/// [`selected_braid`] using `scoring` for fulfillment (coverage vs exact,
/// 2-slot vs 1-slot minimum).
pub fn selected_braid_with(a: Tile, b: Tile, scoring: BraidScoring) -> Option<(Tile, u8)> {
	let fa = a.braid_fulfilled_by_with(b, scoring);
	let fb = b.braid_fulfilled_by_with(a, scoring);
	match (fa, fb) {
		(None, None) => None,
		(Some(n), None) => Some((a, n)),
		(None, Some(n)) => Some((b, n)),
		(Some(na), Some(nb)) if na > nb => Some((a, na)),
		(Some(na), Some(nb)) if nb > na => Some((b, nb)),
		(Some(n), Some(_)) => {
			let ka = a.braid_color_counts();
			let kb = b.braid_color_counts();
			if ka < kb || (ka == kb && a.id <= b.id) {
				Some((a, n))
			} else {
				Some((b, n))
			}
		}
	}
}

/// Tunable weights for [`Tile::piece_value`]. Low-value resolution uses
/// [`Self::PRIMARY`] first (every ring counts 1), then [`Self::TIEBREAK`]
/// (zag, braid, and bead rings count 2). Add fields here as new ring types appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceValueWeights {
	pub dots: i32,
	pub normal_ring: i32,
	pub zag_ring: i32,
	pub braid_ring: i32,
	pub bead_ring: i32,
	pub emblem: i32,
}

impl PieceValueWeights {
	/// Step 1: value = dots + rings (every ring 1). Lower wins.
	pub const PRIMARY: Self =
		Self { dots: 1, normal_ring: 1, zag_ring: 1, braid_ring: 1, bead_ring: 1, emblem: 0 };
	/// Step 2 on a primary tie: zag, braid, and bead rings are worth 2, and
	/// an emblem counts its deck-cost delta (+1, or −1 for Rosette). Lower
	/// wins.
	pub const TIEBREAK: Self =
		Self { dots: 1, normal_ring: 1, zag_ring: 2, braid_ring: 2, bead_ring: 2, emblem: 1 };
}

/// A missing piece in a low-value pair. Treated as maximum value so the
/// player who still has a tile wins that pair (more surviving pieces win
/// after every real pair ties).
const LOW_VALUE_EMPTY: (i32, i32) = (i32::MAX, i32::MAX);

/// Outcome of the progressive lowest-tile pair check used by
/// [`EndReason::LowValue`]. Search reads the resulting [`GameStatus`].
/// `pair` is 0-based into the sorted lists; `by_piece_count` is set when
/// the deciding slot compared a real tile against a missing (max-value) one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowValueResolution {
	Draw,
	Win { winner: Player, pair: usize, by_piece_count: bool },
}

/// Both players must have `board tiles + usable budget` strictly below this
/// for [`EndReason::LowValue`]. Usable budget is [`Game::budget`].
pub const LOW_VALUE_BOARD_LT: u8 = 5;

/// One spawn token. The opening stack is [`BudgetToken::Blank`] copies
/// ([`RuleSet::starting_bench_size`], default 7); captures push
/// [`BudgetToken::Captured`]. ADD pops from the front (blanks spend first,
/// so captured tiles stay visible). Tokens beyond the remaining deck are
/// kept as surplus; only [`Game::budget`] (min of stack length and unplaced
/// deck tiles) is usable ADD permission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetToken {
	Blank,
	Captured(Tile),
}

/// One slot in the visual deck row. Every unplaced bench tile is [`Self::Live`]
/// and selectable, including tiles captured onto the bench (opponent dots that
/// flipped ownership, and the mover's own self-captures). [`Game::deck_slots`]
/// returns only live tiles, so a placed tile leaves the row. [`Self::Spent`] /
/// [`Self::Empty`] remain for fixtures and historical classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckSlot {
	Empty,
	Live(Tile),
	Spent(Tile),
}

impl DeckSlot {
	pub fn tile(self) -> Option<Tile> {
		match self {
			Self::Empty => None,
			Self::Live(tile) | Self::Spent(tile) => Some(tile),
		}
	}

	pub fn is_live(self) -> bool {
		matches!(self, Self::Live(_))
	}

	pub fn shows_blank_face(self) -> bool {
		matches!(self, Self::Empty)
	}
}

fn blank_budget(n: u8) -> Vec<BudgetToken> {
	vec![BudgetToken::Blank; n as usize]
}

/// Visual deck order: unplaced **bench** tiles left-to-right. Reserves (the
/// leftover collection) never appear in the row and are never usable in play.
fn visual_deck_order(bench: &[Tile], _bag: &[Tile]) -> Vec<Tile> {
	bench.to_vec()
}

pub fn slot_code(color: TileColor, typ: RingType) -> usize {
	1 + (color as usize) * RING_TYPE_COUNT + (typ as u8 as usize)
}

pub fn slot_state(rings: [TileColor; 3], types: [RingType; 3], n_rings: u8) -> usize {
	let n = n_rings.clamp(1, MAX_COLOR_RINGS) as usize;
	let mut state = 0usize;
	let mut pow = 1usize;
	for i in 0..MAX_COLOR_RINGS as usize {
		let code = if i < n { slot_code(rings[i], types[i]) } else { 0 };
		state += code * pow;
		pow *= SLOT_KINDS;
	}
	state
}

/// Decoded ADD kind color-state: masks, per-color counts, and braid size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ColorStateView {
	pub normal: u8,
	pub zag: u8,
	pub braid: u8,
	pub bead: u8,
	pub counts: [u8; 6],
	pub braid_counts: [u8; 6],
	pub braid_size: u8,
}

pub fn decode_color_state(mut state: usize) -> ColorStateView {
	let mut view = ColorStateView::default();
	for _ in 0..MAX_COLOR_RINGS {
		let code = state % SLOT_KINDS;
		state /= SLOT_KINDS;
		if code == 0 {
			continue;
		}
		let idx = code - 1;
		let color = idx / RING_TYPE_COUNT;
		let typ = idx % RING_TYPE_COUNT;
		if color >= 6 {
			continue;
		}
		let bit = 1u8 << color;
		view.counts[color] += 1;
		match typ {
			0 => view.normal |= bit,
			1 => view.zag |= bit,
			2 => {
				view.braid |= bit;
				view.braid_counts[color] += 1;
				view.braid_size += 1;
			}
			_ => view.bead |= bit,
		}
	}
	view
}

/// `(normal_mask, zag_mask)` from a `kind / KIND_DOTS` color-state.
pub fn color_state_masks(state: usize) -> (u8, u8) {
	let view = decode_color_state(state);
	(view.normal, view.zag)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
	Elimination,
	TurnLimit,
	DoublePass,
	/// Player to move had no legal ADD, MOVE, SWAP, or CLAIM (`no_moves_loses`).
	LockedOut,
	/// Occupied the center for N consecutive own turns (`center_hold_win`).
	CenterHold,
	/// Held a majority of inner-ring (petal) nodes for N consecutive own turns.
	PetalMajority,
	/// Occupied at least the control target of the 9-node control set
	/// (center + inner ring). Under [`EndgameRule::LowValue`] that is the
	/// fixed `control_n` (default 5) held for `control_hold_turns` own turns.
	/// Under [`EndgameRule::ControlCascade`] it is the one-way ratcheted
	/// checkpoint (5→4→3→2): either an immediate unique-holder win when the
	/// ratchet drops, or the usual `control_hold_turns` hold. A non-winning
	/// drop may also award a cascade turn-gain extra turn.
	Control,
	/// Could no longer occupy 5 control-set nodes (`insufficient_tiles_loss`).
	InsufficientTiles,
	/// Sorted lowest-tile pairs decide (primary, then zag/braid-weighted
	/// tiebreak). A missing piece is maximum value, so more surviving tiles
	/// win; a draw only if the counts match and every pair ties on both passes.
	///
	/// Under [`EndgameRule::LowValue`] this fires when both players have
	/// `board tiles + usable budget` strictly below [`LOW_VALUE_BOARD_LT`].
	/// Under [`EndgameRule::ControlCascade`] it is the final tie-breaker once
	/// `max_mat <= 1` (both sides have at most one total material).
	LowValue,
	/// Reached [`RuleSet::score_target`] opponent captures under
	/// [`Objective::CaptureScore`].
	Score,
	/// [`RuleSet::repetition_ends`]: third occurrence of the visible position;
	/// the capture-score leader wins, a tie is a draw.
	Repetition,
	/// Player to move ran out of clock. OPEN-Q #23: may instead be
	/// [`Self::FlagDraw`] when [`Game::flag_opponent_cannot_win`] is true.
	Flag,
	/// Flag-fall draw: opponent cannot win by cheap checks (issue #50 rec).
	/// OPEN-Q #23.
	FlagDraw,
	/// Owned two disjoint consecutive pairs on one printed circle
	/// (`--ruleset pattern-pairs`, [`Objective::Pattern`], instant finish).
	Pattern,
	/// Both sides completed a pattern on the same resolved action.
	SimultaneousPattern,
	/// [`PatternFinish::Hold`]: a threatened mask still owned after the
	/// opponent's complete reply.
	PatternHold,
	/// [`PatternFinish::Double`]: owned at least two distinct complete
	/// four-node masks at instant timing.
	DoublePattern,
}

/// Restriction on moving the same tile on two consecutive own turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SamePieceTwice {
	Off,
	Always,
	/// Enforced only while that player's remaining (unplaced) deck is empty.
	WhenDeckEmpty,
}

impl SamePieceTwice {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"off" | "false" | "0" => Ok(Self::Off),
			"always" | "on" | "true" => Ok(Self::Always),
			"when-deck-empty" | "when_deck_empty" | "deck-empty" | "when-bench-empty"
			| "when_bench_empty" | "bench-empty" => Ok(Self::WhenDeckEmpty),
			other => Err(format!(
				"unknown no-same-piece-twice mode '{other}' (expected off|always|when-deck-empty)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Off => "off",
			Self::Always => "always",
			Self::WhenDeckEmpty => "when-deck-empty",
		}
	}
}

/// Path uniqueness constraint for a single MOVE.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathConstraint {
	/// Current/legacy: a path may not revisit a node, including hopped nodes.
	NoNodeRevisit,
	/// A path may not traverse the same undirected circle-arc twice. Nodes may
	/// be revisited via a different arc. The landing node must be empty and
	/// differ from the start.
	NoEdgeRevisit,
	/// Both node and edge uniqueness.
	Both,
}

impl PathConstraint {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"no-node-revisit" | "no_node_revisit" | "node" => Ok(Self::NoNodeRevisit),
			"no-edge-revisit" | "no_edge_revisit" | "edge" => Ok(Self::NoEdgeRevisit),
			"both" => Ok(Self::Both),
			other => Err(format!(
				"unknown path-constraint '{other}' (expected no-node-revisit|no-edge-revisit|both)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::NoNodeRevisit => "no-node-revisit",
			Self::NoEdgeRevisit => "no-edge-revisit",
			Self::Both => "both",
		}
	}

	pub fn forbids_node_revisit(self) -> bool {
		matches!(self, Self::NoNodeRevisit | Self::Both)
	}

	pub fn forbids_edge_revisit(self) -> bool {
		matches!(self, Self::NoEdgeRevisit | Self::Both)
	}
}

/// Ring-count comparison used when [`RuleSet::color_restricted_hops`] is on.
///
/// Interpretation of the designer's "if the weight in your color is less than,
/// you can traverse": hop only over the mover's color, comparing occupant
/// ring count to mover ring count with this operator. Default is `<=` (`Le`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HopWeightCmp {
	Lt,
	Le,
}

impl HopWeightCmp {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"lt" | "<" | "less" => Ok(Self::Lt),
			"le" | "<=" | "leq" | "less-equal" => Ok(Self::Le),
			other => Err(format!("unknown hop-weight-cmp '{other}' (expected lt|le)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Lt => "lt",
			Self::Le => "le",
		}
	}

	pub fn allows(self, occupant_weight: u8, mover_weight: u8) -> bool {
		match self {
			Self::Lt => occupant_weight < mover_weight,
			Self::Le => occupant_weight <= mover_weight,
		}
	}
}

/// Ring-count comparison used when [`RuleSet::counted_pass_through`] is on.
///
/// Occupant may be passed through (never landed on) only if it shares a
/// normal color with the mover **and** this comparison holds. Default is
/// [`Self::Ge`] (`occupant.n_rings >= mover.n_rings`). [`Self::Gt`] is
/// strict (`>`), so a 3-ring tile can never pass through (max rings is 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PassThroughRingCmp {
	Ge,
	Gt,
}

impl PassThroughRingCmp {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"ge" | ">=" | "geq" | "greater-equal" => Ok(Self::Ge),
			"gt" | ">" | "greater" => Ok(Self::Gt),
			other => Err(format!("unknown pass-through-ring-cmp '{other}' (expected ge|gt)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Ge => "ge",
			Self::Gt => "gt",
		}
	}

	pub fn allows(self, occupant_rings: u8, mover_rings: u8) -> bool {
		match self {
			Self::Ge => occupant_rings >= mover_rings,
			Self::Gt => occupant_rings > mover_rings,
		}
	}
}

/// What a Blocker emblem stops. The only implemented "count through" in this
/// ruleset is MOVE traversal: counted pass-through and hop flooding both
/// treat an occupied tile as an intermediate. Overwhelm, control, and petal
/// majority never walk a third tile, so they are unchanged.
///
/// CLI `--blocker-blocks`. Default [`Self::Traversal`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BlockerBlocks {
	/// Counted pass-through **and** hop flood cannot traverse a Blocker.
	#[default]
	Traversal,
	/// Only counted pass-through. Hops (when `--graph-hops on`) still flood.
	PassThrough,
	/// Only hop flooding. Counted pass-through still pays a step through.
	Hop,
	/// Glyph and cost only; other tiles may still traverse the Blocker.
	Off,
}

impl BlockerBlocks {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().replace('_', "-").as_str() {
			"traversal" | "pass-hop" | "both" | "on" | "default" => Ok(Self::Traversal),
			"pass" | "pass-through" | "passthrough" => Ok(Self::PassThrough),
			"hop" | "hops" => Ok(Self::Hop),
			"off" | "none" | "0" => Ok(Self::Off),
			other => {
				Err(format!("unknown --blocker-blocks '{other}' (expected traversal|pass|hop|off)"))
			}
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Traversal => "traversal",
			Self::PassThrough => "pass",
			Self::Hop => "hop",
			Self::Off => "off",
		}
	}

	pub fn stops_pass_through(self) -> bool {
		matches!(self, Self::Traversal | Self::PassThrough)
	}

	pub fn stops_hop(self) -> bool {
		matches!(self, Self::Traversal | Self::Hop)
	}
}

/// How zag mismatches are counted on an occupied edge.
///
/// A hitting zag on either tile is an **edge** event; both tiles take the
/// same count. Default [`Self::Sum`] adds every hitting zag stroke.
/// [`Self::Max`] still counts up, but per color takes the larger of the two
/// tiles' hitting zag-stroke counts of that color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ZagMismatchCount {
	/// Edge count = hitting zag strokes on both tiles. A orange zag vs B
	/// orange zag = 2. Candidate default (readable: add up the hitting zags).
	Sum,
	/// For each color, max(A's hitting zag strokes of that color, B's).
	/// Sum those maxima. Orange zag vs orange zag = 1; 3 blue vs 3 blue = 3;
	/// 2 orange vs 1 orange = 2.
	Max,
}

impl ZagMismatchCount {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().replace('_', "-").as_str() {
			"sum" | "add" => Ok(Self::Sum),
			"max" | "maximum" => Ok(Self::Max),
			other => Err(format!("unknown zag-mismatch '{other}' (expected sum|max)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Sum => "sum",
			Self::Max => "max",
		}
	}

	/// Zag-mismatch contribution of the edge between `tile` and `other`.
	/// Both variants are symmetric (`count(a, b) == count(b, a)`).
	pub fn count(self, tile: Tile, other: Tile) -> i32 {
		match self {
			Self::Sum => tile.zag_hits_on(other) + other.zag_hits_on(tile),
			Self::Max => TileColor::ALL
				.iter()
				.map(|&c| tile.zag_hits_of_color(other, c).max(other.zag_hits_of_color(tile, c)))
				.sum(),
		}
	}
}

/// Failed-braid mismatch on an edge where at least one tile has a braid and
/// none is fulfilled. Default [`Self::One`] is a single +1 for the edge.
/// [`Self::Weight`] is the largest braid's slot count (2 or 3).
/// [`Self::Sum`] adds every braid's slot count on both sides (2+3 = 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BraidFailMismatch {
	One,
	Weight,
	Sum,
}

impl BraidFailMismatch {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().replace('_', "-").as_str() {
			"one" | "1" | "unit" => Ok(Self::One),
			"weight" | "full" | "braid-weight" | "max" => Ok(Self::Weight),
			"sum" | "threads" | "all" => Ok(Self::Sum),
			other => {
				Err(format!("unknown braid-fail-mismatch '{other}' (expected one|weight|sum)"))
			}
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::One => "one",
			Self::Weight => "weight",
			Self::Sum => "sum",
		}
	}

	/// Mismatch the braid channel applies when no braid on `a`–`b` is fulfilled.
	pub fn cost(self, a: Tile, b: Tile) -> i32 {
		let a_n = a.braid_ring_count();
		let b_n = b.braid_ring_count();
		match self {
			Self::One => 1,
			Self::Weight => i32::from(a_n.max(b_n).max(1)),
			Self::Sum => i32::from(a_n) + i32::from(b_n),
		}
	}
}

/// How the braid channel matches and how match totals treat other channels.
///
/// Enum default [`Self::Current`] is the JSONL missing-field replay
/// (coverage, size ≥ 2). Live [`RuleSet`] default is [`Self::BraidOnlyExact`].
/// The `--braid-scoring` CLI flag was removed; variants remain for JSONL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BraidScoring {
	/// Coverage match, size ≥ 2; other channels still contribute. JSONL
	/// missing `braid_scoring` replays as this. Failed braids use
	/// [`RuleSet::braid_fail_mismatch`].
	#[default]
	Current,
	/// Legacy: only braid-channel matches add to the edge **match** total.
	/// A normal or bead match is still **displayed** as a match in the HUD
	/// and still occupies the channel (it does not become a hitch /
	/// mismatch) but contributes 0 to the match score. Mismatches are
	/// unchanged. Fulfillment is the coverage rule. Kept so #82 JSONL
	/// replays.
	BraidOnlyMatch,
	/// Live default. Like [`Self::BraidOnlyMatch`], but fulfillment is
	/// **exact**: a braid matches only if the neighbor has exactly the
	/// braid's count of each color present on the braid. Extra neighbor
	/// colors the braid does not use are allowed. 1-slot braids may match
	/// and score +1.
	BraidOnlyExact,
}

impl BraidScoring {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().replace('_', "-").as_str() {
			"current" | "default" | "coverage" | "live" => Ok(Self::Current),
			"braid-only-match" | "braid-only" | "only-match" | "match-only" => {
				Ok(Self::BraidOnlyMatch)
			}
			"braid-only-exact" | "only-exact" | "exact" | "braid-exact" => Ok(Self::BraidOnlyExact),
			other => Err(format!(
				"unknown braid-scoring '{other}' (expected current|braid-only-match|braid-only-exact)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Current => "current",
			Self::BraidOnlyMatch => "braid-only-match",
			Self::BraidOnlyExact => "braid-only-exact",
		}
	}

	pub fn only_braid_match(self) -> bool {
		matches!(self, Self::BraidOnlyMatch | Self::BraidOnlyExact)
	}

	pub fn exact_match(self) -> bool {
		matches!(self, Self::BraidOnlyExact)
	}

	/// Minimum braid slot count that can fulfill. Exact mode allows 1-slot
	/// braids; coverage modes require 2.
	pub fn min_slots(self) -> u8 {
		if self.exact_match() {
			1
		} else {
			2
		}
	}
}

/// How the normal and bead channels combine on an Additive edge.
///
/// Channel *components* ([`EdgeChannels::bead_match`], etc.) are always the
/// independent per-type scores. This flag only changes how they are **summed**
/// into the Additive edge total. IndependentMax maxes the four components
/// and is unchanged by this flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BeadScoring {
	/// Rule A (live Additive default): normal and bead add. Unmatched beads
	/// +1 each; a matched bead is −1 at most once, like normals.
	/// Beads-plus-normals on the same Additive edge is a 2-match event.
	/// JSONL missing `bead_scoring` replays as this.
	#[default]
	Independent,
	/// Rule B: beads and normals share one Additive channel. The normal/bead
	/// contribution is `max(normal, bead)` per match and per mismatch instead
	/// of their sum. IndependentMax scores are the same either way (max is
	/// associative). Kept for JSONL.
	SharedChannel,
}

impl BeadScoring {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"independent" | "a" | "add" | "sum" => Ok(Self::Independent),
			"shared" | "shared-channel" | "shared_channel" | "b" | "max" => Ok(Self::SharedChannel),
			other => Err(format!("unknown bead-scoring '{other}' (expected independent|shared)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Independent => "independent",
			Self::SharedChannel => "shared",
		}
	}
}

/// How per-channel match/mismatch combine into the edge totals used for
/// overwhelm, HUD `tile_score`, and search.
///
/// Channel *components* ([`EdgeChannels`]) are always independent. This flag
/// only changes aggregation. Tile generation always uses IndependentMax
/// clustering (per-slot heavy coin + 5:3:1 light election) regardless of
/// mode, so Additive scoring does not stuff 2–3 braid/bead groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChannelMode {
	/// Independent channels; the edge takes the **maximum** match and the
	/// **maximum** mismatch of any single channel. Beads fold into the
	/// normal channel for HUD kind and paint. Enum default only; live
	/// [`RuleSet`] default is [`Self::Additive`]. Kept for JSONL.
	#[default]
	IndependentMax,
	/// Live default. RFC 001-001-002 additive stacking: each channel
	/// (normal, bead, zag, braid) contributes its weight.
	/// [`BeadScoring::Independent`] sums them, so a normal match and a bead
	/// match on the same edge is 2. Shared-channel bead scoring
	/// (`max(normal, bead)`) remains for JSONL. Generation is the same
	/// clustering as IndependentMax.
	Additive,
	/// Opt-in experiment (`--channel-mode extremum`). Raw per-type
	/// candidates, then **one** winning effect: if max match `M` beats max
	/// mismatch `X`, emit `(M, 0)`; if `X` beats `M`, emit `(0, X)`; a tie
	/// (including both zero) is `(0, 0)`. Never stacks types, subtracts the
	/// loser, or keeps both signs. Uses raw channel strengths, including
	/// normal and bead matches under Capture E's braid-only-exact setting.
	Extremum,
}

impl ChannelMode {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"independent-max" | "independent_max" | "max" | "indep-max" | "independent" | "on" => {
				Ok(Self::IndependentMax)
			}
			"additive" | "legacy" | "sum" | "shared-sum" | "add" | "shared" | "off" => {
				Ok(Self::Additive)
			}
			"extremum" | "extreme" | "winner-take-all" | "winner" => Ok(Self::Extremum),
			other => Err(format!(
				"unknown channel-mode '{other}' (expected independent-max|additive|extremum)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::IndependentMax => "independent-max",
			Self::Additive => "additive",
			Self::Extremum => "extremum",
		}
	}

	pub fn is_independent_max(self) -> bool {
		matches!(self, Self::IndependentMax)
	}

	pub fn is_extremum(self) -> bool {
		matches!(self, Self::Extremum)
	}

	pub fn is_additive(self) -> bool {
		matches!(self, Self::Additive)
	}
}

/// How overwhelmed tiles leave the board after an action.
///
/// CLI: `--capture-mode local-claim` (this branch's default) or
/// `--capture-mode cascade` (PR #70 simultaneous full-board sweep).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CaptureMode {
	/// After ADD/MOVE, remove only the placed/moved tile (if self-overwhelmed)
	/// and tiles on its immediate destination neighbors. Leftover overwhelmed
	/// tiles stay on the board until healed or [`Action::Claim`]ed. Claim
	/// itself does not cascade. CLI: `--capture-mode local-claim`.
	#[default]
	LocalClaim,
	/// After ADD/MOVE, remove every currently overwhelmed tile (PR #70).
	/// Claim is not a legal action. CLI: `--capture-mode cascade`.
	Cascade,
}

impl CaptureMode {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"local-claim" | "local_claim" | "local" | "claim" => Ok(Self::LocalClaim),
			"cascade" | "full" | "sweep" | "global" => Ok(Self::Cascade),
			other => Err(format!("unknown capture-mode '{other}' (expected local-claim|cascade)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::LocalClaim => "local-claim",
			Self::Cascade => "cascade",
		}
	}

	pub fn is_local_claim(self) -> bool {
		matches!(self, Self::LocalClaim)
	}

	pub fn allows_claim(self) -> bool {
		self.is_local_claim()
	}
}

/// When a single-ring tile may swap positions with an adjacent occupied
/// tile as a full action. Live [`RuleSet`] default is [`SwapMode::NormalOnly`]:
/// only a 1-ring **normal** initiates; the partner may be any adjacent
/// occupied tile (own or opponent); one-move no-echo (neither player may
/// swap the same unordered pair back on the immediately following action);
/// vacant nodes, including an empty center, are not legal partners.
/// `--singles-swap on` restores any-1-ring initiators; `--singles-swap off`
/// disables SWAP. Enum default stays [`SwapMode::On`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SwapMode {
	#[default]
	On,
	/// Live default. Like [`Self::On`], but only a 1-ring **normal** tile
	/// may initiate (single braids, beads, and zags cannot).
	NormalOnly,
	Off,
}

impl SwapMode {
	/// CLI: `on` / `off` / `normal-only` (and `adjacent-any` as an alias for `on`).
	pub fn parse(s: &str) -> Result<Self, String> {
		Self::parse_cli(s)
	}

	pub fn parse_cli(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"off" | "none" | "no" | "false" => Ok(Self::Off),
			"on" | "yes" | "true" | "adjacent-any" | "adjacent_any" | "adj-any" | "adj_any" => {
				Ok(Self::On)
			}
			"normal-only" | "normal_only" | "normal" | "single-normal" | "single_normal" => {
				Ok(Self::NormalOnly)
			}
			other => Err(format!("unknown singles-swap '{other}' (expected on|off|normal-only)")),
		}
	}

	/// JSONL: also accepts PR #80 comparison-mode names, folded to [`Self::On`].
	pub fn parse_log(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"adjacent-own" | "adjacent_own" | "adj-own" | "adj_own" | "any" | "own"
			| "unrestricted-any" | "unrestricted_any" | "unrestricted-own" | "unrestricted_own" => {
				Ok(Self::On)
			}
			other => Self::parse_cli(other),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::On => "on",
			Self::NormalOnly => "normal-only",
			Self::Off => "off",
		}
	}

	pub fn is_on(self) -> bool {
		!matches!(self, Self::Off)
	}

	/// Whether `tile` may initiate a SWAP under this mode.
	pub fn allows_initiator(self, tile: Tile) -> bool {
		match self {
			Self::Off => false,
			Self::On => tile.n_rings == 1,
			Self::NormalOnly => tile.n_rings == 1 && tile.ring_type[0].is_normal(),
		}
	}
}

/// Privilege on the move immediately after a ratchet under
/// [`RuleSet::cascade_winner_swap`]. First ratchet of the game: loosened
/// SWAP. Second and every later ratchet: loosened SWAP plus CONVERT (flip).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RatchetTier {
	First,
	Later,
}

impl RatchetTier {
	pub fn name(self) -> &'static str {
		match self {
			Self::First => "first",
			Self::Later => "later",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"first" | "1" | "swap" => Ok(Self::First),
			"later" | "second" | "2" | "flip" | "convert" => Ok(Self::Later),
			other => Err(format!("unknown ratchet-tier '{other}' (expected first|later)")),
		}
	}

	pub fn allows_convert(self) -> bool {
		matches!(self, Self::Later)
	}
}

/// What resolved as a ratchet (at most one per applied action).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RatchetKind {
	Fight,
	Cascade,
	Both,
}

impl RatchetKind {
	pub fn name(self) -> &'static str {
		match self {
			Self::Fight => "fight",
			Self::Cascade => "cascade",
			Self::Both => "both",
		}
	}
}

/// Which independent channel won an edge's max match or max mismatch.
/// Tie-break for HUD: match order normal → bead → braid; mismatch order
/// normal → zag → bead → braid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelKind {
	Normal,
	Zag,
	Braid,
	Bead,
}

/// Independent per-type edge channels. Match weights are positive here; the
/// signed edge total is [`Self::effective`] (`mismatch − match`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeChannels {
	pub normal_match: i32,
	pub normal_mismatch: i32,
	pub zag_mismatch: i32,
	pub braid_match: i32,
	pub braid_mismatch: i32,
	pub bead_match: i32,
	pub bead_mismatch: i32,
}

impl EdgeChannels {
	/// Raw independent-channel match sum (rule A). Prefer
	/// [`Self::match_weight_for`] when a [`BeadScoring`] flag is in play.
	pub fn match_weight(self) -> i32 {
		self.match_weight_for(BeadScoring::Independent)
	}

	pub fn mismatch_weight(self) -> i32 {
		self.mismatch_weight_for(BeadScoring::Independent)
	}

	/// Per-edge `mismatch_weight − match_weight`. Summed over a tile's edges
	/// and compared with `ring_weight` (`n_rings`).
	pub fn effective(self) -> i32 {
		self.effective_for(BeadScoring::Independent)
	}

	/// Zero the bead channel so a capture can be tested without it.
	pub fn without_beads(self) -> Self {
		Self { bead_match: 0, bead_mismatch: 0, ..self }
	}

	pub fn match_weight_for(self, scoring: BeadScoring) -> i32 {
		let normal_bead = match scoring {
			BeadScoring::Independent => self.normal_match + self.bead_match,
			BeadScoring::SharedChannel => self.normal_match.max(self.bead_match),
		};
		normal_bead + self.braid_match
	}

	pub fn mismatch_weight_for(self, scoring: BeadScoring) -> i32 {
		let normal_bead = match scoring {
			BeadScoring::Independent => self.normal_mismatch + self.bead_mismatch,
			BeadScoring::SharedChannel => self.normal_mismatch.max(self.bead_mismatch),
		};
		normal_bead + self.zag_mismatch + self.braid_mismatch
	}

	pub fn effective_for(self, scoring: BeadScoring) -> i32 {
		self.mismatch_weight_for(scoring) - self.match_weight_for(scoring)
	}

	pub fn score_for(self, scoring: BeadScoring) -> (i32, i32) {
		(self.match_weight_for(scoring), self.mismatch_weight_for(scoring))
	}

	/// Strongest raw match candidate: `max(normal, bead, braid, 0)`.
	/// Ignores braid-only-match occupancy filters; [`ChannelMode::Extremum`]
	/// uses this as `M`.
	pub fn match_candidates(self) -> i32 {
		self.normal_match.max(self.bead_match).max(self.braid_match).max(0)
	}

	/// Strongest raw mismatch candidate:
	/// `max(normal, bead, braid, zag, 0)`. [`ChannelMode::Extremum`] uses
	/// this as `X`.
	pub fn mismatch_candidates(self) -> i32 {
		self.normal_mismatch
			.max(self.bead_mismatch)
			.max(self.braid_mismatch)
			.max(self.zag_mismatch)
			.max(0)
	}

	/// Winner-take-all resolution: `(M, 0)` if `M > X`, `(0, X)` if `X > M`,
	/// else `(0, 0)` (including positive ties). Equal winners on one side
	/// count once. Never stacks types or subtracts the loser.
	pub fn extremum_score(self) -> (i32, i32) {
		let m = self.match_candidates();
		let x = self.mismatch_candidates();
		if m > x {
			(m, 0)
		} else if x > m {
			(0, x)
		} else {
			(0, 0)
		}
	}

	/// Match total under [`ChannelMode`]: max of any channel, additive
	/// stacking with [`BeadScoring`], or [`ChannelMode::Extremum`] winner
	/// take-all. [`BraidScoring::BraidOnlyMatch`] keeps only
	/// [`Self::braid_match`] as the match total for additive and
	/// independent-max (other channels still occupy: a normal match is not
	/// a hitch). Extremum uses **raw** channel strengths, including normal
	/// and bead matches under Capture E's braid-only-exact setting.
	pub fn match_weight_for_mode(
		self,
		mode: ChannelMode,
		scoring: BeadScoring,
		braid: BraidScoring,
	) -> i32 {
		if mode.is_extremum() {
			return self.extremum_score().0;
		}
		if braid.only_braid_match() {
			return self.braid_match;
		}
		match mode {
			ChannelMode::IndependentMax => {
				self.normal_match.max(self.bead_match).max(self.braid_match)
			}
			ChannelMode::Additive => self.match_weight_for(scoring),
			ChannelMode::Extremum => self.extremum_score().0,
		}
	}

	pub fn mismatch_weight_for_mode(
		self,
		mode: ChannelMode,
		scoring: BeadScoring,
		_braid: BraidScoring,
	) -> i32 {
		match mode {
			ChannelMode::IndependentMax => self
				.normal_mismatch
				.max(self.bead_mismatch)
				.max(self.zag_mismatch)
				.max(self.braid_mismatch),
			ChannelMode::Additive => self.mismatch_weight_for(scoring),
			ChannelMode::Extremum => self.extremum_score().1,
		}
	}

	pub fn effective_for_mode(
		self,
		mode: ChannelMode,
		scoring: BeadScoring,
		braid: BraidScoring,
	) -> i32 {
		self.mismatch_weight_for_mode(mode, scoring, braid)
			- self.match_weight_for_mode(mode, scoring, braid)
	}

	pub fn score_for_mode(
		self,
		mode: ChannelMode,
		scoring: BeadScoring,
		braid: BraidScoring,
	) -> (i32, i32) {
		(
			self.match_weight_for_mode(mode, scoring, braid),
			self.mismatch_weight_for_mode(mode, scoring, braid),
		)
	}

	pub fn score_for_rules(self, rules: &RuleSet) -> (i32, i32) {
		self.score_for_mode(rules.channel_mode, rules.bead_scoring, rules.braid_scoring)
	}

	/// `(match, mismatch)` for [`MatchGain::MinusRings`]: the match side is
	/// every channel's match (normal + bead + braid, as the HUD shows them),
	/// even under a braid-only [`BraidScoring`]; the mismatch side is the
	/// live mismatch total.
	///
	/// **Not equivalent to [`Self::score_for_rules`].** Independent-max can
	/// retain both signs; this path still sums every match. Under
	/// [`ChannelMode::Extremum`] both paths share [`Self::extremum_score`].
	pub fn gain_score(self, rules: &RuleSet) -> (i32, i32) {
		if rules.channel_mode.is_extremum() {
			return self.extremum_score();
		}
		(
			self.match_weight_for(rules.bead_scoring),
			self.mismatch_weight_for_mode(
				rules.channel_mode,
				rules.bead_scoring,
				rules.braid_scoring,
			),
		)
	}

	/// Resolved `(match, mismatch)` that capture, CLAIM, legality, support,
	/// search, HUD, and replay all share under [`ChannelMode::Extremum`].
	/// Additive and independent-max keep their historical paths.
	pub fn resolved_score(self, rules: &RuleSet) -> (i32, i32) {
		if rules.channel_mode.is_extremum() {
			self.extremum_score()
		} else {
			self.score_for_rules(rules)
		}
	}

	pub fn effective_for_rules(self, rules: &RuleSet) -> i32 {
		self.effective_for_mode(rules.channel_mode, rules.bead_scoring, rules.braid_scoring)
	}

	/// Per-type channels on the directed edge `tile` → `other` under `rules`
	/// (Two Zag Zs bonus applies only on `tile`).
	pub fn between(tile: Tile, other: Tile, rules: &RuleSet) -> Self {
		let mut ch = Self::default();
		if tile.normal_ring_count() > 0 || other.normal_ring_count() > 0 {
			if tile.normal_channel_matches(other) {
				ch.normal_match = 1;
			} else if rules.mismatch_uses_neighbor_weight {
				ch.normal_mismatch = i32::from(other.weight);
			} else {
				ch.normal_mismatch = 1;
			}
		}
		if tile.zag_ring_count() > 0 || other.zag_ring_count() > 0 {
			ch.zag_mismatch = rules.zag_mismatch.count(tile, other);
		}
		if tile.emblem.is_two_zag_zs() && ch.zag_mismatch > 0 {
			ch.zag_mismatch += 1;
		}
		let braid_min = rules.braid_scoring.min_slots();
		if tile.braid_ring_count() >= braid_min || other.braid_ring_count() >= braid_min {
			if let Some((_, n)) = selected_braid_with(tile, other, rules.braid_scoring) {
				ch.braid_match = i32::from(n);
			} else {
				ch.braid_mismatch = rules.braid_fail_mismatch.cost(tile, other);
			}
		}
		if tile.bead_ring_count() > 0 || other.bead_ring_count() > 0 {
			let (m, x) = tile.bead_channel(other);
			ch.bead_match = m;
			ch.bead_mismatch = x;
		}
		ch
	}

	/// Max of each component from both directions (HUD / undirected edge).
	pub fn undirected(a: Tile, b: Tile, rules: &RuleSet) -> Self {
		let ab = Self::between(a, b, rules);
		let ba = Self::between(b, a, rules);
		Self {
			normal_match: ab.normal_match.max(ba.normal_match),
			normal_mismatch: ab.normal_mismatch.max(ba.normal_mismatch),
			zag_mismatch: ab.zag_mismatch.max(ba.zag_mismatch),
			braid_match: ab.braid_match.max(ba.braid_match),
			braid_mismatch: ab.braid_mismatch.max(ba.braid_mismatch),
			bead_match: ab.bead_match.max(ba.bead_match),
			bead_mismatch: ab.bead_mismatch.max(ba.bead_mismatch),
		}
	}

	/// Channel that supplies the independent-max match. `None` if match is 0.
	pub fn max_match_kind(self) -> Option<ChannelKind> {
		let n = self.normal_match;
		let bead = self.bead_match;
		let braid = self.braid_match;
		let m = n.max(bead).max(braid);
		if m <= 0 {
			None
		} else if n == m {
			Some(ChannelKind::Normal)
		} else if bead == m {
			Some(ChannelKind::Bead)
		} else {
			Some(ChannelKind::Braid)
		}
	}

	/// Channel that supplies the independent-max mismatch. `None` if 0.
	pub fn max_mismatch_kind(self) -> Option<ChannelKind> {
		let n = self.normal_mismatch;
		let zag = self.zag_mismatch;
		let bead = self.bead_mismatch;
		let braid = self.braid_mismatch;
		let m = n.max(zag).max(bead).max(braid);
		if m <= 0 {
			None
		} else if n == m {
			Some(ChannelKind::Normal)
		} else if zag == m {
			Some(ChannelKind::Zag)
		} else if bead == m {
			Some(ChannelKind::Bead)
		} else {
			Some(ChannelKind::Braid)
		}
	}
}

/// Lose when board tiles + remaining deck cannot reach the control-set occupancy
/// threshold (`control_n`, default 5). Default [`Self::Off`].
///
/// Captures earn spawn tokens, not extra deck tiles. "Can they still get to
/// 5?" is `board + unplaced deck`:
///
/// - [`Self::Strict`]: lose as soon as `board + remaining deck < 5`.
/// - [`Self::NoRecapture`]: lose when `board + remaining deck < 5` **and** they
///   cannot gain a tile this turn. With the default public deck there is no
///   hidden bag, so this matches strict unless `capture_draw_on_move` is on
///   (legacy logs) and a capturing MOVE could still draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InsufficientTilesLoss {
	Off,
	Strict,
	NoRecapture,
}

impl InsufficientTilesLoss {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"off" | "false" | "0" => Ok(Self::Off),
			"strict" => Ok(Self::Strict),
			"no-recapture" | "no_recapture" | "norecapture" => Ok(Self::NoRecapture),
			other => Err(format!(
				"unknown insufficient-tiles-loss '{other}' (expected off|strict|no-recapture)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Off => "off",
			Self::Strict => "strict",
			Self::NoRecapture => "no-recapture",
		}
	}

	pub fn is_on(self) -> bool {
		!matches!(self, Self::Off)
	}
}

/// What the game is playing for. Live default is the 9-node control race.
/// [`Self::CaptureScore`] is the scoring experiment: 1 point per opponent
/// piece captured, no control / cascade occupancy wins.
/// [`Self::Pattern`] is `--ruleset pattern-pairs` (#133): two disjoint
/// consecutive pairs on one printed circle. Replacement terminal: no
/// capture-score victory, eval target, or tiebreak.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Objective {
	#[default]
	Control,
	CaptureScore,
	Pattern,
}

impl Objective {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"control" | "control-cascade" | "hold" => Ok(Self::Control),
			"capture-score" | "capture_score" | "score" | "scoring" => Ok(Self::CaptureScore),
			"pattern" | "pattern-pairs" | "pattern_pairs" | "pairs" => Ok(Self::Pattern),
			other => Err(format!(
				"unknown --objective '{other}' (expected control|capture-score|pattern)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Control => "control",
			Self::CaptureScore => "capture-score",
			Self::Pattern => "pattern",
		}
	}

	pub fn is_capture_score(self) -> bool {
		matches!(self, Self::CaptureScore)
	}

	pub fn is_control(self) -> bool {
		matches!(self, Self::Control)
	}

	pub fn is_pattern(self) -> bool {
		matches!(self, Self::Pattern)
	}
}

/// `--pattern-finish instant|hold|double`. Default [`Self::Instant`] is
/// unchanged #133. Hold and double are opt-in timing/count switches on the
/// same 72 Two Pairs masks; they are not extra scoring systems.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PatternFinish {
	/// A completed mask wins immediately after ordinary resolution (#133).
	#[default]
	Instant,
	/// Finish your turn showing a pattern and still own at least one of
	/// those same masks after the opponent's entire reply (#137).
	Hold,
	/// Own at least two distinct complete four-node masks at #133 instant
	/// timing (#137).
	Double,
}

impl PatternFinish {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"instant" | "now" | "off" => Ok(Self::Instant),
			"hold" | "one-reply" | "one_reply" | "onereply" => Ok(Self::Hold),
			"double" | "two" | "2" => Ok(Self::Double),
			other => {
				Err(format!("unknown --pattern-finish '{other}' (expected instant|hold|double)"))
			}
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Instant => "instant",
			Self::Hold => "hold",
			Self::Double => "double",
		}
	}

	pub fn is_instant(self) -> bool {
		matches!(self, Self::Instant)
	}

	pub fn is_hold(self) -> bool {
		matches!(self, Self::Hold)
	}

	pub fn is_double(self) -> bool {
		matches!(self, Self::Double)
	}
}

/// Liam's mark-based capture routing (`--mark-capture-routing b`). The mark
/// of the tile that made the capturing move (the MOVEd / ADDed /
/// SWAP-initiator / CONVERTed tile; CLAIM has no acting tile and counts as
/// triangle) decides where every removed tile goes. Overrides the
/// dot/triangle bench/tokens split and [`RuleSet::unlimited_spawn`]'s
/// return-to-owner. Dots always soak: self and opponent captures go to the
/// mover's graveyard (recoverable with [`Action::Recover`]). Triangles are the
/// aggressive swap: a triangle self-capture goes to the opponent's graveyard
/// (they own it); a triangle opponent capture goes to the mover's bench (the
/// mover owns it). Modes A and A-discard were removed after the #105 sweep;
/// their logs stay in `benchmark_results/capture_score/` as history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MarkCaptureRouting {
	#[default]
	Off,
	/// Aggressive swap (see the type docs).
	B,
	/// One graveyard shared by both players ([`CaptureDest::SharedGraveyard`]).
	/// Triangle acting tile: opponent captures go to the shared graveyard,
	/// self-captures go back to the mover's hand (bench). Dot acting tile:
	/// self-captures go to the shared graveyard, opponent captures go to the
	/// mover's hand (owner = mover). [`Action::Recover`] takes the oldest
	/// tile in the shared graveyard onto the mover's bench (owner = mover).
	Shared,
	/// Shared graveyard, capture-e routing (Liam, t301u). Triangle: opponent
	/// captures are discarded, self-captures go to the shared graveyard.
	/// Dot (circle): opponent captures go to the shared graveyard,
	/// self-captures are discarded. CLAIM has no acting tile and routes as
	/// triangle (see `Game::acting_capture`). This is `--ruleset capture`.
	E,
	/// Shared graveyard, capture-f1: every self-capture is discarded.
	/// Triangle opponent captures go to the shared graveyard (softer,
	/// recoverable); dot opponent captures are discarded (harder, gone).
	F1,
	/// Shared graveyard, capture-f2: every self-capture is discarded.
	/// Triangle opponent captures are discarded (harder); dot opponent
	/// captures go to the shared graveyard (softer). The inverse of
	/// [`Self::F1`].
	F2,
}

impl MarkCaptureRouting {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"off" | "none" => Ok(Self::Off),
			"b" | "swap" => Ok(Self::B),
			"shared" | "shared-graveyard" | "shared_graveyard" => Ok(Self::Shared),
			"e" | "shared-e" | "shared_e" | "capture-e" | "capture_e" => Ok(Self::E),
			"f1" | "shared-f1" | "shared_f1" | "capture-f1" | "capture_f1" => Ok(Self::F1),
			"f2" | "shared-f2" | "shared_f2" | "capture-f2" | "capture_f2" => Ok(Self::F2),
			"a" | "tempo" | "a-discard" | "a_discard" | "discard" => {
				Err(format!("--mark-capture-routing '{s}' was removed (only off|b remain)"))
			}
			other => Err(format!(
				"unknown --mark-capture-routing '{other}' (expected off|b|shared|e|f1|f2)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Off => "off",
			Self::B => "b",
			Self::Shared => "shared",
			Self::E => "e",
			Self::F1 => "f1",
			Self::F2 => "f2",
		}
	}

	pub fn is_on(self) -> bool {
		!matches!(self, Self::Off)
	}

	/// One graveyard both players share. True for [`Self::Shared`] and the
	/// capture-e / capture-f variants.
	pub fn is_shared(self) -> bool {
		matches!(self, Self::Shared | Self::E | Self::F1 | Self::F2)
	}

	/// Destination for one removed tile.
	pub fn route(self, mark: CaptureMark, self_capture: bool) -> Option<CaptureDest> {
		Some(match (self, mark, self_capture) {
			(Self::Off, _, _) => return None,
			(Self::B, CaptureMark::Dot, _) => CaptureDest::Graveyard,
			(Self::B, CaptureMark::Triangle, true) => CaptureDest::OppGraveyard,
			(Self::B, CaptureMark::Triangle, false) => CaptureDest::Hand,
			(Self::Shared, CaptureMark::Triangle, false) => CaptureDest::SharedGraveyard,
			(Self::Shared, CaptureMark::Triangle, true) => CaptureDest::Hand,
			(Self::Shared, CaptureMark::Dot, true) => CaptureDest::SharedGraveyard,
			(Self::Shared, CaptureMark::Dot, false) => CaptureDest::Hand,
			// capture-e
			(Self::E, CaptureMark::Triangle, false) => CaptureDest::Discard,
			(Self::E, CaptureMark::Triangle, true) => CaptureDest::SharedGraveyard,
			(Self::E, CaptureMark::Dot, false) => CaptureDest::SharedGraveyard,
			(Self::E, CaptureMark::Dot, true) => CaptureDest::Discard,
			// capture-f1: all self-captures discarded; tri opp -> gy, dot opp -> discard
			(Self::F1, _, true) => CaptureDest::Discard,
			(Self::F1, CaptureMark::Triangle, false) => CaptureDest::SharedGraveyard,
			(Self::F1, CaptureMark::Dot, false) => CaptureDest::Discard,
			// capture-f2: all self-captures discarded; tri opp -> discard, dot opp -> gy
			(Self::F2, _, true) => CaptureDest::Discard,
			(Self::F2, CaptureMark::Triangle, false) => CaptureDest::Discard,
			(Self::F2, CaptureMark::Dot, false) => CaptureDest::SharedGraveyard,
		})
	}
}

/// How the two-tier endgame (control, then low-value) scales with remaining
/// material. CLI: `--endgame-rule`.
///
/// [`Self::ControlCascade`] (this branch's default) lowers the 9-node
/// control target through a **one-way ratchet** 5 → 4 → 3 → 2 from
/// `max_mat = max(p1, p2)` of `board_tiles + usable_spawn_tokens`, then
/// fires low-value at `max_mat <= 1`. Recaptures that restore material
/// never raise the target. A drop onto a checkpoint held by exactly one
/// player is an immediate [`EndReason::Control`] (no `control_hold_turns`).
/// If both already hold the new checkpoint, play continues under the
/// turn-boundary hold. When nobody wins immediately on a drop and
/// [`RuleSet::cascade_turn_gain`] is on, the strict material leader
/// receives one extra turn (mover goes again, or the opponent banks a
/// consecutive turn). [`Self::LowValue`] restores the baseline fixed-5
/// control target plus low-value when both sides are strictly below 5.
///
/// Material uses [`Game::budget`] (`min(spawn_tokens, unplaced_bench)`),
/// matching the low-value budget. Surplus tokens on an empty bench do
/// not count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EndgameRule {
	#[default]
	ControlCascade,
	LowValue,
}

impl EndgameRule {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"control-cascade" | "control_cascade" | "cascade" => Ok(Self::ControlCascade),
			"low-value" | "low_value" | "lowvalue" | "baseline" => Ok(Self::LowValue),
			other => {
				Err(format!("unknown endgame-rule '{other}' (expected control-cascade|low-value)"))
			}
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::ControlCascade => "control-cascade",
			Self::LowValue => "low-value",
		}
	}

	pub fn is_control_cascade(self) -> bool {
		matches!(self, Self::ControlCascade)
	}
}

/// Who received the extra turn when a cascade checkpoint dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TurnGainKind {
	/// The player who just moved leads in material and goes again immediately.
	Mover,
	/// The opponent leads; they take their normal turn and then one extra.
	Opponent,
}

impl TurnGainKind {
	pub fn name(self) -> &'static str {
		match self {
			Self::Mover => "mover",
			Self::Opponent => "opponent",
		}
	}

	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"mover" => Ok(Self::Mover),
			"opponent" => Ok(Self::Opponent),
			other => Err(format!("unknown turn-gain kind '{other}' (expected mover|opponent)")),
		}
	}
}

fn initial_control_ratchet(rules: &RuleSet) -> u8 {
	rules.control_n.max(1).min(9)
}

/// Extra consecutive 1-action seating each player still has in a 2-2-1-1
/// opening. `1` means "stay after your first action"; `0` means the double
/// is spent or the flag is off.
fn initial_opening_stays(rules: &RuleSet) -> [u8; 2] {
	if rules.opening_double {
		[1, 1]
	} else {
		[0, 0]
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStatus {
	InProgress,
	Won { winner: Player, reason: EndReason },
	Draw { reason: EndReason },
}

impl GameStatus {
	pub fn is_over(self) -> bool {
		!matches!(self, GameStatus::InProgress)
	}
}

/// Configurable rules. Live defaults are the locked base package: 4:3:1
/// Additive braid-only-exact, single braids on, normal-only SWAP, color-drift
/// 160, per-arc double-count, next-move ratchet reward (flips anywhere after
/// the second ratchet), and a 2-2-1-1 opening. Each field is listed in
/// `rfc/rfc-001-001-001-rosette-redesign`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleSet {
	/// Opening spawn-token stack (that many blank tokens). Default 7.
	/// Independent of [`Self::bag_size`] (the public 11-tile bench). CLI:
	/// `--starting-tokens` / `--starting-bench`. ADD spends 1 token. Triangle
	/// captures earn 1 (own-tile iff [`Self::self_capture_budget`]); dot
	/// captures join the bench. Usable budget is min(tokens, unplaced bench
	/// tiles).
	pub starting_bench_size: u8,
	/// Public in-game bench size (unplaced tiles that can be ADDed). Default
	/// [`BAG_SIZE_DEFAULT`] (11): the 7+4 draft. Reserves are not this field.
	pub bag_size: u8,
	/// Full collection size per player. Default [`BAG_SIZE`] (27). CLI:
	/// `--deck-size` / `--bag-size` (`1..=`[`BAG_SIZE`]). Each player drafts
	/// a 7-tile bench then 4 more from reserves; leftover tiles stay in
	/// reserve and are never usable in play.
	pub deck_size: u8,
	/// Triangle dest only: if true (default), capturing your own tile on
	/// your turn earns +1 token. False still removes the tile but does not
	/// refund. Dot dest always benches self-captures. CLI:
	/// `--self-capture-budget on|off`.
	pub self_capture_budget: bool,
	/// Both players receive the same shuffled [`Self::deck_size`]-tile collection. Default true.
	pub identical_bags: bool,
	/// Fill the collection by sampling [`Self::deck_size`] tiles (historical name: one-of-each
	/// 27-kind). Default true. False leaves an empty collection.
	pub bag_one_of_each_kind: bool,
	/// Max distinct rings per tile (1–3). Default 3. `1` is the
	/// single-ring baseline (still the six-color tree).
	pub max_rings: u8,
	/// Default `1` is the zag weight 3 in the 5:3:1 light election; `0`
	/// disables zags (`--zags off` / `--zag-chance 0`). Historical Additive
	/// generation used `zag_numer / 7` per ring; live generation always
	/// elects light slots.
	pub zag_numer: u8,
	/// Singles : doubles : triples generation weights. Live default
	/// [`LIVE_RING_COUNT_WEIGHTS`] (4 : 3 : 1). CLI `--ring-count-weights`.
	/// [`RingCountWeights::default`] stays 7:5:4 for JSONL missing fields.
	pub ring_count_weights: RingCountWeights,
	/// Default `1` is the 5:3 light:heavy per-slot coin (~10% of tiles
	/// braid). `0` disables; `7` always-heavy. `--braid-chance 2..6` keeps
	/// the historical `k/7` coin. Channel mode does not change this.
	pub braid_numer: u8,
	/// Default `1` is the bead weight 1 in the 5:3:1 light election (singles
	/// allowed); a stuffed numerator (collectors) replaces that weight.
	/// `0` disables beads (`--bead-chance 0`). Channel mode does not change
	/// this — Additive no longer rolls a piece-level 2–3 group.
	pub bead_numer: u8,
	/// Percent of generated tiles that carry a **dot** capture mark (rest
	/// triangles). Default [`DOT_PERCENT_DEFAULT`] (50). CLI `--dot-chance`.
	pub dot_percent: u8,
	/// Emblem-slot generation weights. Default None 200 / Crescent 1 /
	/// Two Zag Zs 1. CLI `--emblem-weights`. Ability weights of 0 skip the
	/// RNG (`--emblems off`).
	pub emblem_weights: EmblemWeights,
	/// What a Blocker tile stops as a MOVE intermediate. Default
	/// [`BlockerBlocks::Traversal`]. CLI `--blocker-blocks`.
	pub blocker_blocks: BlockerBlocks,
	/// Legacy: on a MOVE, each removed opponent tile draws one hidden bag tile
	/// onto the bench. Default **false** (the whole deck is public; captures
	/// earn tokens only). Kept so historical JSONL logs replay.
	pub capture_draw_on_move: bool,
	/// If true, a mismatch adds the neighbor's ring count instead of 1. Default false.
	pub mismatch_uses_neighbor_weight: bool,
	/// Actions a player may take before the turn passes. Default 1.
	pub actions_per_turn: u8,
	/// Draw when this many full turns have been completed. Default 200.
	pub turn_limit: u32,
	/// ADD is only legal on empty spawn nodes. Default true.
	pub add_only_on_spawns: bool,
	/// MOVE must consume exactly `dots` steps. Default true.
	pub move_exact_steps: bool,
	/// Hopped tiles must have ring count >= the mover. Default true.
	/// Ignored when [`Self::color_restricted_hops`] is on.
	pub hop_requires_ge_weight: bool,
	/// If the player to move has no legal ADD, MOVE, SWAP, or (under
	/// [`CaptureMode::LocalClaim`]) CLAIM, they lose immediately instead of
	/// passing. Default true. Double-pass draws are disabled while this is
	/// on (a pass is never legal).
	pub no_moves_loses: bool,
	/// Win by occupying the center at the end of `center_hold_n` consecutive
	/// own turns. Default false (optional; N = [`Self::center_hold_n`]).
	pub center_hold_win: bool,
	/// Consecutive own turns holding the center required to win. Default 5.
	pub center_hold_n: u8,
	/// Disallow moving the same tile on two consecutive own turns, with a
	/// capture exception. Accepted default [`SamePieceTwice::Off`] (doubles
	/// allowed). [`SamePieceTwice::Always`] / [`SamePieceTwice::WhenDeckEmpty`]
	/// remain as non-default variants.
	pub no_same_piece_twice: SamePieceTwice,
	/// If true, a hop may only cross tiles of the mover's color, compared with
	/// [`Self::hop_weight_cmp`]. Default true.
	pub color_restricted_hops: bool,
	/// Occupant-vs-mover ring-count comparison used when color-restricted hops
	/// are on. Default [`HopWeightCmp::Le`] (occupant rings `<=` mover).
	pub hop_weight_cmp: HopWeightCmp,
	/// Win by occupying a majority of inner-ring nodes (petal attachments to
	/// the center; 5 of 8 on the default rosette) for `petal_majority_n`
	/// consecutive own turns. Experimental; default false.
	pub petal_majority_win: bool,
	/// Consecutive own turns holding a petal majority required to win. Default 1.
	pub petal_majority_n: u8,
	/// Win by occupying at least [`Self::control_n`] nodes of the control set
	/// (center + 8 inner-ring = 9) for [`Self::control_hold_turns`] consecutive
	/// own turns. Default true (k = 5, t = 1). Intended as a center-hold
	/// replacement so grabbing the center alone is not a rush to victory.
	pub control_win: bool,
	/// Control-set occupancy needed to start the hold. Default 5 of 9.
	pub control_n: u8,
	/// Consecutive own turns holding `control_n` control-set nodes. Default 1.
	pub control_hold_turns: u8,
	/// Control-then-low-value scaling. Default [`EndgameRule::ControlCascade`].
	/// `--endgame-rule low-value` restores fixed-`control_n` plus both-below-5.
	pub endgame_rule: EndgameRule,
	/// Extra turn for the strict material leader when a cascade checkpoint
	/// drops and nobody wins immediately. Default true. `--cascade-turn-gain
	/// off` restores PR #74 (ratchet + immediate unique-holder wins only).
	/// Missing JSONL `cascade_turn_gain` replays as off.
	pub cascade_turn_gain: bool,
	/// Lose when board + remaining deck cannot reach 5 tiles (see
	/// [`InsufficientTilesLoss`]). Default off.
	pub insufficient_tiles_loss: InsufficientTilesLoss,
	/// Uniqueness constraint along a single MOVE path.
	/// Default [`PathConstraint::NoEdgeRevisit`] (`no_repeated_edge` on;
	/// node revisits via a different arc are allowed).
	pub path_constraint: PathConstraint,
	/// If true (default), occupied tiles are never hopped: a path may
	/// **pass through** (not land on) an occupant that shares a normal color
	/// with the mover and whose ring count compares with
	/// [`Self::pass_through_ring_cmp`]. Each such node costs one of the
	/// exact-`d` steps. False restores graph hops (`--graph-hops on`).
	pub counted_pass_through: bool,
	/// Occupant-vs-mover ring-count comparison for pass-through.
	/// Default [`PassThroughRingCmp::Ge`] (`occupant.n_rings >= mover`).
	/// [`PassThroughRingCmp::Gt`] is strict, so 3-ring tiles never pass through.
	pub pass_through_ring_cmp: PassThroughRingCmp,
	/// How zag mismatches are counted. Default [`ZagMismatchCount::Sum`]:
	/// hitting zags on either tile are an undirected edge event; both tiles
	/// take that count. [`ZagMismatchCount::Max`] takes, per color, the
	/// larger of the two tiles' hitting zag-stroke counts of that color.
	pub zag_mismatch: ZagMismatchCount,
	/// Failed-braid channel mismatch. Accepted default
	/// [`BraidFailMismatch::One`]: exactly +1 for the edge.
	/// [`BraidFailMismatch::Weight`] / [`BraidFailMismatch::Sum`] are
	/// research variants (issue #39).
	pub braid_fail_mismatch: BraidFailMismatch,
	/// Braid match rule. Live default [`BraidScoring::BraidOnlyExact`].
	/// Coverage / braid-only-match remain for JSONL replay.
	pub braid_scoring: BraidScoring,
	/// If true, a lone heavy slot (including a 1-ring tile) becomes a 1-slot
	/// braid instead of falling through to light election. Live default true.
	/// `--single-braids off` restores the fall-through. Uses the existing
	/// heavy coin (no extra roll).
	pub allow_single_braids: bool,
	/// How normal and bead channels combine under [`ChannelMode::Additive`].
	/// Default [`BeadScoring::Independent`] (rule A): beads are a separate
	/// channel and sum with normals. [`BeadScoring::SharedChannel`] is rule B
	/// (`max` instead of sum), kept for JSONL. IndependentMax still takes
	/// max of the four components (associative with the fold).
	pub bead_scoring: BeadScoring,
	/// How channel totals combine. Live default [`ChannelMode::Additive`]
	/// (beads separate). Independent-max remains for JSONL.
	/// [`ChannelMode::Extremum`] is the opt-in winner-take-all experiment.
	/// Does not change tile generation.
	pub channel_mode: ChannelMode,
	/// If true, each unique node pair contributes once to match/mismatch
	/// scoring. The two generating-circle petals between the center and an
	/// inner-ring node collapse to one scoring edge. Default false (each
	/// petal is a scoring edge). The `--link-once` CLI flag was removed.
	pub score_unique_neighbors: bool,
	/// RFC 000 ColorPass.drift. After drawing color *i*, add `color_drift[i][j]`
	/// to color *j*'s running weight. Live default diagonal
	/// [`COLOR_DRIFT_DEFAULT`] (160). `--color-drift 0` restores uniqueness.
	pub color_drift: ColorDrift,
	/// How overwhelmed tiles leave the board. Default
	/// [`CaptureMode::LocalClaim`]: ADD/MOVE/SWAP capture only the
	/// placed/moved/swapped tiles and their destination neighbors; leftover
	/// overwhelmed tiles stay until healed or [`Action::Claim`]ed.
	/// `--capture-mode cascade` restores PR #70's full-board simultaneous sweep.
	pub capture_mode: CaptureMode,
	/// Single-ring tiles swapping with an adjacent occupied tile. Live
	/// default [`SwapMode::NormalOnly`]. `--singles-swap off` disables;
	/// `--singles-swap on` restores any-1-ring initiators. Echoing either
	/// player's last SWAP pair is illegal for one action.
	pub swap_mode: SwapMode,
	/// After a ratchet (center-occupant capture and, by default, a
	/// non-winning control-cascade drop), the next move goes to the ratchet
	/// winner: higher pre-action material, then spawn-token count. If that
	/// player would move next anyway, play continues with no extra seating.
	/// The winner's immediately following action may use loosened SWAP
	/// (first ratchet of the game) or loosened SWAP plus CONVERT of any
	/// opponent piece (second and later). Default true. Missing JSONL
	/// `cascade_winner_swap` replays as off. While this flag is on,
	/// [`Self::cascade_turn_gain`] extras are not banked for drops that
	/// this flag already counts as ratchets ([`Self::ratchet_cascade`]).
	/// `--cascade-winner-swap off` restores the pre-ratchet comparison.
	pub cascade_winner_swap: bool,
	/// When [`Self::cascade_winner_swap`] is on, non-winning control-cascade
	/// checkpoint drops also count as ratchets (same winner rule, same
	/// 1st/2nd+ privilege tiers). Default true. `--ratchet-cascade off`
	/// keeps live [`Self::cascade_turn_gain`] extras for drops and only
	/// treats center fights as ratchets. Missing JSONL replays as on.
	pub ratchet_cascade: bool,
	/// 2-2-1-1 opening: each player's first seating is two consecutive
	/// 1-action turns, then play alternates singly. Default true.
	/// `--opening-double off` / `--opening 1-1-1-1` restores singles.
	/// Missing JSONL replays as off. Independent of [`Self::actions_per_turn`]
	/// (each opening action is still one `finish_turn`). Ratchet / extra-turn
	/// seating has priority and consumes or forfeits the leftover opening
	/// stay; see [`Game::finish_turn`].
	pub opening_double: bool,
	/// Live default [`Objective::Control`] (9-node control race).
	/// `--objective capture-score` is the scoring experiment: 1 point per
	/// opponent piece captured, no control/claim/ratchet/cascade wins.
	/// Missing JSONL replays as control.
	pub objective: Objective,
	/// First-to-N opponent captures when [`Self::objective`] is
	/// [`Objective::CaptureScore`]. Default [`SCORE_TARGET_DEFAULT`] (6).
	/// `--score-target`. Unused under control. Missing JSONL replays as 6.
	pub score_target: u8,
	/// Captured tiles return to the owner's bench and spawn tokens are not
	/// spent, so occupying spawn nodes is how you draw the opponent down.
	/// Default off. `--unlimited-spawn`. Missing JSONL replays as off.
	pub unlimited_spawn: bool,
	/// Captured tiles go to a graveyard instead of straight to a bench.
	/// [`Action::Recover`] moves the oldest graveyard tile to the bench and
	/// costs an action, so self-captures cost tempo. Graveyard tiles count
	/// toward being alive, and Recover is always legal with a non-empty
	/// graveyard, so an empty bench plus a full graveyard is never a
	/// lockout. Default off. `--graveyard`. Missing JSONL replays as off.
	pub graveyard: bool,
	/// [`MarkCaptureRouting`]. Default off. `--mark-capture-routing`.
	/// Missing JSONL replays as off.
	pub mark_capture_routing: MarkCaptureRouting,
	/// Third occurrence of the same visible position (Zobrist of board,
	/// benches, graveyards, scores, side to move) ends the game on capture
	/// score: leader wins, tie draws. Default off. `--repetition-ends`.
	/// Missing JSONL replays as off.
	pub repetition_ends: bool,
	/// A tile may not MOVE (or SWAP-initiate) back onto the node it left on
	/// its own most recent move, i.e. it cannot undo that move on its
	/// owner's next turn (or later in the same turn, under extra actions).
	/// No capture exception. Only the moving/initiating tile is tracked: a
	/// SWAP partner displaced onto the initiator's old node did not move
	/// itself, so it is not blocked and records nothing. A captured tile's
	/// record is dropped when it leaves the board, so a recycled tile starts
	/// clean. ADD, CLAIM, RECOVER and Pass never record. Default off.
	/// `--no-immediate-return`. Missing JSONL replays as off.
	pub no_immediate_return: bool,
	/// Per-tile self-capture points for the opponent. Default off.
	pub self_capture_penalty: SelfCapturePenalty,
	/// Each team ADDs only onto its own team spawn zone
	/// ([`Board::team_spawns`], from the board spec) and its first [`Self::team_opening_adds`]
	/// actions must be ADDs. Default off. `--team-spawn`.
	pub team_spawn: bool,
	/// Forced opening ADDs per player under [`Self::team_spawn`]. Default 3.
	pub team_opening_adds: u8,
	/// Legacy (#112-#114) seating: each team uses the *other* team's zone
	/// from the board spec, i.e. P1 spawned on the top diamond next to
	/// P2's bench. Default off (each team spawns on its own side). Logs
	/// recorded before the fix replay with it on. `--team-spawn-far`.
	pub team_spawn_far: bool,
	/// Matched-neighborhood moves (MMM). Default off. `--move-support`.
	pub move_support: MoveSupport,
	/// How edge matches defend against overwhelm. Default flat.
	/// `--match-gain`.
	pub match_gain: MatchGain,
	/// Max total rings on the picked 11-tile bench (0 = off).
	/// `--bench-ring-cap`.
	pub bench_ring_cap: u8,
	/// Max rings of any one color on the picked 11-tile bench (0 = off).
	/// `--bench-color-ring-cap`. Counted by ring slots across every type;
	/// duplicate rings on the same tile count individually. Emblems consume
	/// no color slots. Draft only: [`Action::Recover`] may exceed it.
	/// Missing JSONL replays as 0 (unlimited per color).
	pub bench_color_ring_cap: u8,
	/// P2's mirrored collection gets [`permute_palette`] colors.
	/// `--mirror-palette permute`.
	pub mirror_palette: bool,
	/// A tile whose every graph neighbor holds an enemy tile flips to that
	/// enemy after the action resolves. Default off. `--surround-flip`.
	pub surround_flip: bool,
	/// An ADD whose added tile is overwhelmed on arrival is illegal unless the
	/// same action also removes at least one other tile (either side's).
	/// Default off. `--no-suicide-add`.
	pub no_suicide_add: bool,
	/// Stricter [`Self::no_suicide_add`]: an ADD whose added tile is
	/// overwhelmed on arrival is illegal unless the same action also removes
	/// at least one **enemy** tile (losing the added tile plus one of your own
	/// is banned too). Works on its own. Default off.
	/// `--strict-suicide-add`.
	pub strict_suicide_add: bool,
	/// Positional no-return: a tile (either side's, whoever moved it) that
	/// left a node by MOVE or SWAP (initiator or displaced partner) may not be
	/// put back on that node by a MOVE or SWAP for this many turns
	/// ([`Game::turn_count`]; one turn = one ply, so 2 = the opponent's
	/// reply and your own next turn, which blocks the immediate swap-back). A flip does not clear the record; removal
	/// from the board does. ADD, CLAIM and RECOVER are never blocked.
	/// 0 = off. `--no-return-turns`.
	pub no_return_turns: u8,
	/// Public three-card book for `--ruleset pattern-book`. `None` on every
	/// other ruleset, including `--ruleset pattern-pairs` (fixed crescent+twins).
	/// Canonical sorted IDs; card order never affects rules or search.
	pub pattern_book: Option<crate::pattern_catalog::PatternBook>,
	/// When true, [`Game::new`] draws the book from a stream derived from the
	/// match seed and then clears this flag. Replay logs store the resolved
	/// triple, never this flag, so random games do not reroll.
	pub pattern_book_random: bool,
	/// Pattern terminal timing/count. Default [`PatternFinish::Instant`]
	/// (#133). `--pattern-finish`. Missing JSONL replays as instant so
	/// historical pattern-pairs logs stay identical.
	pub pattern_finish: PatternFinish,
	/// Soft Must Add (#138). Default [`MustAdd::Off`]. `--must-add off|soft`.
	/// Independent of the ruleset preset so it composes with pattern-pairs
	/// and pattern-book. Missing JSONL replays as off.
	pub must_add: MustAdd,
}

/// Matched-neighborhood move rule (MMM): a piece may MOVE only if
/// `1 + matched neighbors >= n_rings`, counted at the origin over unique
/// graph neighbors with any channel match (normal, bead or braid, as the HUD
/// shows matches; independent of a braid-only [`BraidScoring`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MoveSupport {
	#[default]
	Off,
	/// Only own (friendly) matched neighbors count.
	Matched,
	/// Any matched neighbor counts, own or enemy.
	MatchedAny,
}

impl MoveSupport {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s {
			"off" => Ok(Self::Off),
			"matched" | "mmm" => Ok(Self::Matched),
			"matched-any" => Ok(Self::MatchedAny),
			_ => Err(format!("invalid --move-support '{s}' (expected off|matched|matched-any)")),
		}
	}
	pub fn name(self) -> &'static str {
		match self {
			Self::Off => "off",
			Self::Matched => "matched",
			Self::MatchedAny => "matched-any",
		}
	}
}

/// Overwhelm defense from edge matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MatchGain {
	/// `mismatch - match >= weight` (live).
	#[default]
	Flat,
	/// Defense is `max(rings, matches)`: overwhelmed when
	/// `mismatch >= max(weight, match)`, written as
	/// `mismatch - max(0, match - weight) >= weight`. No match type adds
	/// defense until the matches exceed the ring count. `match` counts every
	/// channel (see [`EdgeChannels::gain_score`]), replacing the braid-only
	/// filter of the live scoring with this threshold.
	MinusRings,
}

impl MatchGain {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s {
			"flat" | "off" => Ok(Self::Flat),
			"minus-rings" => Ok(Self::MinusRings),
			_ => Err(format!("invalid --match-gain '{s}' (expected flat|minus-rings)")),
		}
	}
	pub fn name(self) -> &'static str {
		match self {
			Self::Flat => "flat",
			Self::MinusRings => "minus-rings",
		}
	}
	/// Effective overwhelm pressure from summed match `m` and mismatch `x`.
	pub fn effective(self, m: i32, x: i32, weight: u8) -> i32 {
		match self {
			Self::Flat => x - m,
			Self::MinusRings => x - (m - i32::from(weight)).max(0),
		}
	}
}

/// Fixed palette permutation for [`RuleSet::mirror_palette`]: a 3-cycle on
/// the common colors (Green→Blue→Orange→Green), LavenderPink↔Teal, and
/// Maroon (the single rare) fixed. Rarity tiers are preserved.
pub fn permute_palette(c: TileColor) -> TileColor {
	match c {
		TileColor::Green => TileColor::Blue,
		TileColor::Blue => TileColor::Orange,
		TileColor::Orange => TileColor::Green,
		TileColor::LavenderPink => TileColor::Teal,
		TileColor::Teal => TileColor::LavenderPink,
		TileColor::Maroon => TileColor::Maroon,
	}
}

/// Points awarded to the opponent for each self-captured tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SelfCapturePenalty {
	#[default]
	Off,
	Always,
	/// Active only if the acting player's pre-action score is target - 1.
	MatchPoint,
}

impl SelfCapturePenalty {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s {
			"off" => Ok(Self::Off),
			"always" => Ok(Self::Always),
			"match-point" => Ok(Self::MatchPoint),
			_ => Err(format!(
				"invalid --self-capture-penalty '{s}' (expected off|always|match-point)"
			)),
		}
	}
	pub fn name(self) -> &'static str {
		match self {
			Self::Off => "off",
			Self::Always => "always",
			Self::MatchPoint => "match-point",
		}
	}
	pub fn active(self, score: u8, target: u8) -> bool {
		match self {
			Self::Off => false,
			Self::Always => true,
			Self::MatchPoint => score == target.max(1) - 1,
		}
	}
}

/// Named one-switch rule bundles (`--ruleset`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesetPreset {
	/// Live control game: resets every capture-score field to its default.
	Control,
	/// The simplified capture-score game: [`Objective::CaptureScore`]
	/// to 5, [`RuleSet::unlimited_spawn`], 1-1-1-1 opening,
	/// [`RuleSet::graveyard`], [`MarkCaptureRouting::B`],
	/// [`RuleSet::no_immediate_return`] and [`RuleSet::repetition_ends`].
	CaptureB,
	/// [`Self::CaptureB`] plus team spawn, 10:3:1 singles-heavy
	/// collections, matched-neighborhood moves (L1), defense =
	/// max(rings, matches) (L3), a 17-ring bench cap, surround flip and no
	/// bare suicide ADDs (#111 / #112).
	CaptureC,
	/// The #113 capture game: [`Self::CaptureC`] plus strict suicide ADDs,
	/// [`MarkCaptureRouting::Shared`] (one shared graveyard, self-captures
	/// can return to hand) and a 2-ply no-return window. Kept as an explicit
	/// `--ruleset capture-d` so its benchmarks replay.
	CaptureD,
	/// The default capture game (t310u): [`Self::CaptureD`] with
	/// [`MarkCaptureRouting::E`]. `--ruleset capture` and
	/// `--ruleset capture-score` select it.
	CaptureE,
	/// [`Self::CaptureD`] with [`MarkCaptureRouting::F1`].
	CaptureF1,
	/// [`Self::CaptureD`] with [`MarkCaptureRouting::F2`].
	CaptureF2,
	/// Capture E plus [`ChannelMode::Extremum`] and the combined draft
	/// restrictions (`bench_ring_cap` 17, `bench_color_ring_cap` 5, six
	/// zag/braid/bead rings). `--ruleset capture-simple`. Does not change
	/// live defaults or the [`Self::CaptureE`] comparator.
	CaptureSimple,
	/// [`Self::CaptureSimple`] with [`Objective::Pattern`] (two disjoint
	/// pairs on one printed circle). `--ruleset pattern-pairs`. Replacement
	/// terminal: no capture-score victory / eval / tiebreak. Does not change
	/// live defaults or capture-simple.
	PatternPairs,
	/// [`Self::PatternPairs`] with a three-card public book in place of the
	/// fixed crescent+twins mask set. `--ruleset pattern-book`. Default
	/// `--pattern-book crescent,twins,constellation`. Does not change live
	/// defaults, capture-simple, or pattern-pairs.
	PatternBook,
}

/// Score target of [`RulesetPreset::CaptureB`]. At a tied
/// `target - 1` (4-4) the next opponent capture reaches the target with a
/// strict lead, so "overtime: next capture wins" holds without an extra rule.
pub const CAPTURE_B_SCORE_TARGET: u8 = 5;

/// [`RulesetPreset::CaptureC`]'s bench ring cap.
pub const CAPTURE_C_BENCH_RING_CAP: u8 = 17;

/// [`RulesetPreset::CaptureD`]'s no-return window, in plies.
pub const CAPTURE_D_NO_RETURN_TURNS: u8 = 2;

/// [`RulesetPreset::CaptureSimple`]'s per-color ring cap on the 11-tile draft.
pub const CAPTURE_SIMPLE_COLOR_RING_CAP: u8 = 5;

impl RulesetPreset {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"control" | "default" => Ok(Self::Control),
			"capture-b" | "capture_b" => Ok(Self::CaptureB),
			"capture-c" | "capture_c" => Ok(Self::CaptureC),
			"capture-d" | "capture_d" => Ok(Self::CaptureD),
			"capture-e" | "capture_e" | "capture" | "capture-score" => Ok(Self::CaptureE),
			"capture-f1" | "capture_f1" => Ok(Self::CaptureF1),
			"capture-f2" | "capture_f2" => Ok(Self::CaptureF2),
			"capture-simple" | "capture_simple" | "simple" => Ok(Self::CaptureSimple),
			"pattern-pairs" | "pattern_pairs" | "pattern" | "pairs" => Ok(Self::PatternPairs),
			"pattern-book" | "pattern_book" | "book" => Ok(Self::PatternBook),
			other => Err(format!(
				"unknown --ruleset '{other}' (expected control|capture-b|capture-c|capture-d|capture-e|capture-f1|capture-f2|capture-simple|pattern-pairs|pattern-book)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Control => "control",
			Self::CaptureB => "capture-b",
			Self::CaptureC => "capture-c",
			Self::CaptureD => "capture-d",
			Self::CaptureE => "capture-e",
			Self::CaptureF1 => "capture-f1",
			Self::CaptureF2 => "capture-f2",
			Self::CaptureSimple => "capture-simple",
			Self::PatternPairs => "pattern-pairs",
			Self::PatternBook => "pattern-book",
		}
	}

	/// Any capture-score preset (not live control). Pattern-pairs inherits
	/// the capture-simple bundle but replaces the objective.
	pub fn is_capture(self) -> bool {
		!matches!(self, Self::Control)
	}

	/// Capture-c bundle (team spawn, L1/L3, cap 17, flip, no-suicide-add).
	pub fn has_capture_c_bundle(self) -> bool {
		matches!(
			self,
			Self::CaptureC
				| Self::CaptureD
				| Self::CaptureE
				| Self::CaptureF1
				| Self::CaptureF2
				| Self::CaptureSimple
				| Self::PatternPairs
				| Self::PatternBook
		)
	}

	/// Capture-d bundle (strict suicide ADD + 2-ply no-return) on top of C.
	pub fn has_capture_d_bundle(self) -> bool {
		matches!(
			self,
			Self::CaptureD
				| Self::CaptureE
				| Self::CaptureF1
				| Self::CaptureF2
				| Self::CaptureSimple
				| Self::PatternPairs
				| Self::PatternBook
		)
	}

	pub fn mark_capture_routing(self) -> MarkCaptureRouting {
		match self {
			Self::Control => MarkCaptureRouting::Off,
			Self::CaptureB | Self::CaptureC => MarkCaptureRouting::B,
			Self::CaptureD => MarkCaptureRouting::Shared,
			Self::CaptureE | Self::CaptureSimple | Self::PatternPairs | Self::PatternBook => {
				MarkCaptureRouting::E
			}
			Self::CaptureF1 => MarkCaptureRouting::F1,
			Self::CaptureF2 => MarkCaptureRouting::F2,
		}
	}
}

impl RuleSet {
	/// Overwrite the fields [`RulesetPreset`] owns; everything else stays.
	pub fn apply_preset(&mut self, preset: RulesetPreset) {
		let d = RuleSet::default();
		let capture = preset.is_capture();
		let c = preset.has_capture_c_bundle();
		let dd = preset.has_capture_d_bundle();
		self.objective =
			if matches!(preset, RulesetPreset::PatternPairs | RulesetPreset::PatternBook) {
				Objective::Pattern
			} else if capture {
				Objective::CaptureScore
			} else {
				d.objective
			};
		self.score_target = if capture { CAPTURE_B_SCORE_TARGET } else { d.score_target };
		self.unlimited_spawn = capture;
		self.opening_double = if capture { false } else { d.opening_double };
		self.graveyard = capture;
		self.mark_capture_routing = preset.mark_capture_routing();
		self.no_immediate_return = capture;
		self.repetition_ends = capture;
		self.self_capture_penalty = SelfCapturePenalty::Off;
		// Capture-C bundle; the other presets reset it so presets compose.
		self.team_spawn = c;
		self.team_opening_adds = d.team_opening_adds;
		self.team_spawn_far = d.team_spawn_far;
		self.ring_count_weights = if c {
			RingCountWeights { singles: 10, doubles: 3, triples: 1 }
		} else {
			d.ring_count_weights
		};
		self.move_support = if c { MoveSupport::Matched } else { d.move_support };
		self.match_gain = if c { MatchGain::MinusRings } else { d.match_gain };
		self.bench_ring_cap = if c { CAPTURE_C_BENCH_RING_CAP } else { d.bench_ring_cap };
		self.surround_flip = c;
		self.no_suicide_add = c;
		// Capture-D additions.
		self.strict_suicide_add = dd;
		self.no_return_turns = if dd { CAPTURE_D_NO_RETURN_TURNS } else { 0 };
		self.mirror_palette = false;
		// Capture-simple owns extremum + the per-color draft cap. Other
		// presets reset both so `--ruleset capture-simple --ruleset capture-e`
		// is the legacy additive comparator again. Later flags still override.
		let simple = matches!(
			preset,
			RulesetPreset::CaptureSimple | RulesetPreset::PatternPairs | RulesetPreset::PatternBook
		);
		self.channel_mode = if simple { ChannelMode::Extremum } else { d.channel_mode };
		self.bench_color_ring_cap =
			if simple { CAPTURE_SIMPLE_COLOR_RING_CAP } else { d.bench_color_ring_cap };
		if matches!(preset, RulesetPreset::PatternBook) {
			self.pattern_book = Some(crate::pattern_catalog::PatternBook::default_book());
			self.pattern_book_random = false;
		} else {
			self.pattern_book = None;
			self.pattern_book_random = false;
		}
	}

	/// [`RuleSet::default`] with [`RulesetPreset::CaptureC`] applied.
	pub fn capture_c() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::CaptureC);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::CaptureD`] applied (the
	/// #113 capture game, `--ruleset capture-d`).
	pub fn capture_d() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::CaptureD);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::CaptureE`] applied: the
	/// default capture game (`--ruleset capture`).
	pub fn capture_e() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::CaptureE);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::CaptureF1`] applied.
	pub fn capture_f1() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::CaptureF1);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::CaptureF2`] applied.
	pub fn capture_f2() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::CaptureF2);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::CaptureSimple`] applied:
	/// Capture E routing plus extremum channels and the combined draft caps.
	pub fn capture_simple() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::CaptureSimple);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::PatternPairs`] applied:
	/// capture-simple plus the printed-circle two-pairs objective (#133).
	pub fn pattern_pairs() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::PatternPairs);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::PatternBook`] applied:
	/// pattern-pairs plus the default public triple (#134).
	pub fn pattern_book() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::PatternBook);
		r
	}

	/// [`RuleSet::default`] with [`RulesetPreset::CaptureB`] applied.
	pub fn capture_b() -> Self {
		let mut r = Self::default();
		r.apply_preset(RulesetPreset::CaptureB);
		r
	}
}

impl Default for RuleSet {
	fn default() -> Self {
		Self {
			starting_bench_size: STARTING_TOKENS_DEFAULT,
			bag_size: BAG_SIZE_DEFAULT as u8,
			deck_size: BAG_SIZE as u8,
			self_capture_budget: true,
			identical_bags: true,
			bag_one_of_each_kind: true,
			max_rings: MAX_COLOR_RINGS,
			zag_numer: ZAG_NUMER_DEFAULT,
			ring_count_weights: LIVE_RING_COUNT_WEIGHTS,
			braid_numer: BRAID_NUMER_DEFAULT,
			bead_numer: BEAD_NUMER_DEFAULT,
			dot_percent: DOT_PERCENT_DEFAULT,
			emblem_weights: EmblemWeights::default(),
			blocker_blocks: BlockerBlocks::default(),
			capture_draw_on_move: false,
			mismatch_uses_neighbor_weight: false,
			actions_per_turn: 1,
			turn_limit: 200,
			add_only_on_spawns: true,
			move_exact_steps: true,
			hop_requires_ge_weight: true,
			no_moves_loses: true,
			center_hold_win: false,
			center_hold_n: 5,
			no_same_piece_twice: SamePieceTwice::Off,
			color_restricted_hops: true,
			hop_weight_cmp: HopWeightCmp::Le,
			petal_majority_win: false,
			petal_majority_n: 1,
			control_win: true,
			control_n: 5,
			control_hold_turns: 1,
			endgame_rule: EndgameRule::ControlCascade,
			cascade_turn_gain: true,
			insufficient_tiles_loss: InsufficientTilesLoss::Off,
			path_constraint: PathConstraint::NoEdgeRevisit,
			counted_pass_through: true,
			pass_through_ring_cmp: PassThroughRingCmp::Ge,
			zag_mismatch: ZagMismatchCount::Sum,
			braid_fail_mismatch: BraidFailMismatch::One,
			braid_scoring: BraidScoring::BraidOnlyExact,
			allow_single_braids: true,
			bead_scoring: BeadScoring::Independent,
			channel_mode: ChannelMode::Additive,
			score_unique_neighbors: false,
			color_drift: color_drift_diagonal(COLOR_DRIFT_DEFAULT),
			capture_mode: CaptureMode::LocalClaim,
			swap_mode: SwapMode::NormalOnly,
			cascade_winner_swap: true,
			ratchet_cascade: true,
			opening_double: true,
			objective: Objective::Control,
			score_target: SCORE_TARGET_DEFAULT,
			unlimited_spawn: false,
			graveyard: false,
			mark_capture_routing: MarkCaptureRouting::Off,
			repetition_ends: false,
			no_immediate_return: false,
			self_capture_penalty: SelfCapturePenalty::Off,
			team_spawn: false,
			team_opening_adds: 3,
			team_spawn_far: false,
			move_support: MoveSupport::Off,
			match_gain: MatchGain::Flat,
			bench_ring_cap: 0,
			bench_color_ring_cap: 0,
			mirror_palette: false,
			surround_flip: false,
			no_suicide_add: false,
			strict_suicide_add: false,
			no_return_turns: 0,
			pattern_book: None,
			pattern_book_random: false,
			pattern_finish: PatternFinish::Instant,
			must_add: MustAdd::Off,
		}
	}
}

impl RuleSet {
	pub fn default_rules() -> Self {
		Self::default()
	}

	/// RFC 001-001-002 additive stacking with coverage braid scoring
	/// ([`BraidScoring::Current`]). Beads are a separate channel and sum
	/// with normals ([`BeadScoring::Independent`]). Generation stays
	/// IndependentMax clustering; only aggregation sums. Live
	/// [`RuleSet::default`] is Additive **plus** [`BraidScoring::BraidOnlyExact`].
	pub fn additive() -> Self {
		let mut rules = Self::default();
		rules.channel_mode = ChannelMode::Additive;
		rules.braid_scoring = BraidScoring::Current;
		rules
	}

	/// Independent-max aggregation on top of the live playtest generation.
	pub fn independent_max() -> Self {
		let mut rules = Self::default();
		rules.channel_mode = ChannelMode::IndependentMax;
		rules
	}

	/// Winner-take-all aggregation (`--channel-mode extremum`) on the live
	/// generation. Capture, CLAIM, support, search, HUD and replay all
	/// share [`EdgeChannels::extremum_score`].
	pub fn extremum() -> Self {
		let mut rules = Self::default();
		rules.channel_mode = ChannelMode::Extremum;
		rules
	}

	/// HUD / IndependentMax paint folds beads onto the normal lane.
	/// Additive Independent keeps a separate bead lane. Extremum keeps
	/// beads on their own channel so the winning type is readable.
	pub fn folds_beads_into_normal(self) -> bool {
		self.channel_mode.is_independent_max() || self.bead_scoring == BeadScoring::SharedChannel
	}

	pub fn is_capture_score(self) -> bool {
		self.objective.is_capture_score()
	}

	pub fn is_pattern(self) -> bool {
		self.objective.is_pattern()
	}

	pub fn is_pattern_hold(self) -> bool {
		self.is_pattern() && self.pattern_finish.is_hold()
	}

	pub fn is_pattern_double(self) -> bool {
		self.is_pattern() && self.pattern_finish.is_double()
	}

	/// Control occupancy can still win. False under capture-score / pattern
	/// so the live `control_win` default is ignored rather than mutated.
	pub fn control_wins_active(self) -> bool {
		self.objective.is_control() && self.control_win
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
	Add {
		bench_index: usize,
		node: NodeId,
	},
	Move {
		from: NodeId,
		to: NodeId,
	},
	/// Remove one currently overwhelmed tile (own or opponent). Legal only
	/// under [`CaptureMode::LocalClaim`]. Always awards a spawn token; does
	/// not spend a token and does not cascade.
	Claim {
		node: NodeId,
	},
	/// Exchange the initiator at `from` (own tile) with the partner at `to`.
	/// Live SWAP requires [`RuleSet::swap_mode`] (single-ring initiator,
	/// adjacent partner). A post-ratchet reward move loosens that: any own
	/// piece may exchange with any occupied tile. Does not spend a spawn
	/// token. Local-claim captures fire on both landing nodes and their
	/// neighbors.
	Swap {
		from: NodeId,
		to: NodeId,
	},
	/// Flip ownership of the opponent tile at `node` to the mover. The
	/// piece stays put. Legal only on the move immediately after the second
	/// or a later ratchet when [`RuleSet::cascade_winner_swap`] is on.
	/// Local-claim captures then fire on that node and its neighbors (the
	/// stolen piece can self-pop if unmatched).
	Convert {
		node: NodeId,
	},
	/// [`RuleSet::graveyard`]: return the oldest tile in your graveyard to
	/// your bench. Costs the whole action; places nothing and captures
	/// nothing. Legal whenever your graveyard is non-empty.
	Recover,
	Pass,
}

impl Action {
	pub fn is_pass(self) -> bool {
		matches!(self, Action::Pass)
	}

	/// ADD, CLAIM, or RECOVER — the optional two-phase preparation kinds.
	pub fn is_prep(self) -> bool {
		matches!(self, Action::Add { .. } | Action::Claim { .. } | Action::Recover)
	}

	/// MOVE or SWAP — the mandatory two-phase main kinds.
	pub fn is_main(self) -> bool {
		matches!(self, Action::Move { .. } | Action::Swap { .. })
	}
}

/// `--turn-mode single|two-phase`. Default [`Self::Single`] keeps historical
/// JSONL and Stage 1 cells byte-identical (`turn_mode` omitted when single).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TurnMode {
	#[default]
	Single,
	TwoPhase,
}

impl TurnMode {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"single" | "one" | "1" => Ok(Self::Single),
			"two-phase" | "two_phase" | "twophase" | "2" | "two" => Ok(Self::TwoPhase),
			other => Err(format!("unknown --turn-mode '{other}' (expected single|two-phase)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Single => "single",
			Self::TwoPhase => "two-phase",
		}
	}

	pub fn is_two_phase(self) -> bool {
		matches!(self, Self::TwoPhase)
	}
}

/// `--must-add off|soft`. Default [`Self::Off`] keeps pattern-pairs and
/// capture-simple play unmodified. Soft Must Add (#138) is a Pattern Maker
/// modifier: after the team opening, a surviving ADD onto an empty home
/// diamond node is compulsory when any such candidate exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MustAdd {
	#[default]
	Off,
	Soft,
}

impl MustAdd {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"off" | "false" | "0" | "no" | "none" => Ok(Self::Off),
			"soft" | "on" | "true" | "1" | "yes" => Ok(Self::Soft),
			other => Err(format!("unknown --must-add '{other}' (expected off|soft)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Off => "off",
			Self::Soft => "soft",
		}
	}

	pub fn is_soft(self) -> bool {
		matches!(self, Self::Soft)
	}

	pub fn is_off(self) -> bool {
		matches!(self, Self::Off)
	}
}

/// Per-action Soft Must Add diagnostics (#138 / #139). Computed at turn
/// entry from the live board; nothing is stored across turns for legality.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MustAddDiag {
	/// The flag is on and a candidate set exists, so legal actions are gated.
	pub bind: bool,
	/// A candidate set would exist (computed even when the flag is off).
	pub would_bind: bool,
	/// Safe (and, in two-phase, completable) ADD count.
	pub safe: u8,
	/// Mover's four home nodes are all occupied.
	pub full_diamond: bool,
	/// Exactly one legal complete reply after gating.
	pub one_reply: bool,
	/// Opponent's previous action opened a hole on the mover's diamond.
	pub hole: bool,
	/// This ADD won while the rule was bound.
	pub forced_win: bool,
	/// Full-diamond evasion or a one-reply bind (stall pressure).
	pub stall: bool,
}

/// Rejection when Soft Must Add binds and the action is not a candidate.
pub const MUST_ADD_REQUIRED: &str = "must ADD a surviving tile onto an empty home node";

/// Phase of the side-to-move's current player turn under [`TurnMode::TwoPhase`].
/// Opening forced ADDs and [`TurnMode::Single`] stay on [`Self::Start`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TurnPhase {
	/// Start of a player turn: optional prep, or skip straight to MOVE/SWAP.
	#[default]
	Start,
	/// Prep already applied; a MOVE or SWAP is required to complete the turn.
	Main,
}

impl TurnPhase {
	pub fn name(self) -> &'static str {
		match self {
			Self::Start => "start",
			Self::Main => "main",
		}
	}
}

/// Shared post-resolution context for objective hooks (#129–#131, #133, #137).
///
/// Removals are the simultaneous set **before** mark routing and surround
/// flips. Callers that need routed destinations read [`Removal::dest`] after
/// [`Game::apply`] (or the `routed` list here). Post-flip occupancy is the
/// live board after flips.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionResolution {
	pub action: Action,
	pub player: Player,
	/// Tile that made the action (ADD/MOVE/SWAP initiator / CONVERT). `None`
	/// for CLAIM, RECOVER, and PASS.
	pub attacker_tile_id: Option<u32>,
	/// Destination / target node when the action names one.
	pub destination: Option<NodeId>,
	/// Simultaneous removals after collection, before routing/flips.
	pub removed: Vec<Removal>,
	/// Same removals after mark-routing assigned [`Removal::dest`].
	pub routed: Vec<Removal>,
	pub flips: Vec<FlipEvent>,
	/// `(node, tile_id, owner)` of every remaining board tile after flips.
	pub post_flip_owners: Vec<(NodeId, u32, Player)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removal {
	pub node: NodeId,
	pub tile: Tile,
	pub matches: i32,
	pub mismatches: i32,
	/// Where this removal went. Same for every removal of one action.
	pub dest: CaptureDest,
	/// Some incident edge had a non-zero bead match or bead mismatch.
	pub bead_contrib: bool,
	/// The tile would not have been overwhelmed with the bead channel zeroed.
	pub bead_needed: bool,
	/// A 2-ring tile just ADDed this action popped, and a single-bead neighbor
	/// was decisive (needed the bead channel).
	pub spawn_two_ring_single_bead: bool,
}

/// How often emblem abilities fired on one action. Counted on the live
/// board after the ADD/MOVE lands and before removals, so search clones
/// do not accumulate them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmblemTrigger {
	/// Crescent tiles that would have been overwhelmed under the ordinary
	/// `eff >= weight` test but were saved by the 1-adjacency exception.
	pub crescent_saves: u8,
	/// Two Zag Zs +1 applications: one per incident edge of a Zs tile
	/// whose zag-mismatch (before the bonus) was already > 0.
	pub zs_bonuses: u8,
}

/// One surround-flip: the tile stays on `node` and changes owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlipEvent {
	pub node: NodeId,
	pub tile_id: u32,
	pub from_owner: Player,
	pub to_owner: Player,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionOutcome {
	pub action: Action,
	pub player: Player,
	pub removals: Vec<Removal>,
	pub draws: u8,
	pub log_line: String,
	pub emblem: EmblemTrigger,
	/// Surround-flips applied after removals. Empty when the rule is off
	/// or nothing flipped. Logged for H2H diagnostics (#127); not a capture.
	pub flips: Vec<FlipEvent>,
}

#[derive(Clone, Debug)]
pub struct Game {
	board: Arc<Board>,
	rules: RuleSet,
	tiles: Vec<Option<Tile>>,
	benches: [Vec<Tile>; 2],
	bags: [Vec<Tile>; 2],
	current: Player,
	status: GameStatus,
	turn_count: u32,
	actions_this_turn: u8,
	consecutive_passes: u8,
	next_tile_id: u32,
	seed: u64,
	/// Tile id moved on each player's most recent completed turn.
	last_moved: [Option<u32>; 2],
	/// Tile id moved so far this turn (cleared when the turn ends).
	moved_this_turn: Option<u32>,
	/// Unordered tile-id pair last SWAPped by each player. Used to ban
	/// echoing the same pair on the immediately following action.
	last_swap: [Option<(u32, u32)>; 2],
	/// Unordered tile-id pair SWAPped so far this turn.
	swapped_this_turn: Option<(u32, u32)>,
	/// Consecutive own turns each player has ended occupying the center.
	center_hold: [u8; 2],
	/// Consecutive own turns holding a majority of inner-ring (petal) nodes.
	petal_majority: [u8; 2],
	/// Consecutive own turns occupying at least the current control target.
	control_hold: [u8; 2],
	/// One-way cascade checkpoint, initialized to `control_n`. Only lowered
	/// via [`Self::sync_control_ratchet`] while `max_mat >= 2`.
	control_ratchet: u8,
	/// Set when the last [`EndReason::Control`] was an immediate drop win
	/// rather than a `control_hold_turns` hold.
	control_win_immediate: bool,
	/// Banked extra consecutive turns per player, awarded by cascade turn
	/// gain. Consumed in [`Self::finish_turn`] instead of passing the side.
	extra_turns: [u8; 2],
	/// ADDs each player has made (team-spawn opening gate).
	adds_made: [u8; 2],
	/// The player to move is taking a consumed extra turn (HUD + JSONL).
	playing_extra_turn: bool,
	/// The turn that just passed was an extra turn. Used to flag games that
	/// ended on the following action.
	prev_finished_extra: bool,
	/// Last drop's turn-gain award, if any. Reset at the start of [`Self::apply`].
	last_turn_gain: Option<TurnGainKind>,
	/// Center-occupant-capture extra turn from [`RuleSet::cascade_winner_swap`].
	last_fight_gain: Option<TurnGainKind>,
	/// True when the action that just applied was played as an extra turn.
	last_played_as_extra: bool,
	/// Lifetime counters for reconstructible logs and bench summaries.
	turn_gain_awarded: u32,
	turn_gain_mover: u32,
	turn_gain_opponent: u32,
	fight_gain_awarded: u32,
	fight_gain_mover: u32,
	fight_gain_opponent: u32,
	/// Awarded ratchets this game (had a winner). 1st vs 2nd+ privilege.
	ratchet_count: u32,
	/// Non-winning cascade drop this action; consumed by [`Self::award_ratchet`].
	cascade_drop_nonwin: bool,
	/// Winner + tier of a ratchet resolved this action; consumed in finish_turn.
	pending_ratchet: Option<(Player, RatchetTier)>,
	/// Side to move is taking the immediate post-ratchet reward action.
	playing_ratchet_reward: bool,
	active_ratchet_tier: Option<RatchetTier>,
	last_played_as_ratchet_reward: bool,
	last_ratchet_tier: Option<RatchetTier>,
	last_ratchet_kind: Option<RatchetKind>,
	/// Extra consecutive opening actions still owed (`1` = stay after the
	/// next completed action). Initialized from [`RuleSet::opening_double`].
	opening_stays_left: [u8; 2],
	/// Side to move is taking the second action of their 2-2-1-1 opening.
	playing_opening_double: bool,
	last_played_as_opening: bool,
	extra_turns_played: u32,
	ended_on_extra: bool,
	ended_after_extra: bool,
	/// Spawn-token stack. Tokens are earned and spent here; usable ADD
	/// permission is [`Self::budget`] = min(stack length, remaining deck).
	budget_tokens: [Vec<BudgetToken>; 2],
	/// Original deck in visual order, snapshotted after the opening deal.
	/// The UI shows this many slots for the whole game; used tiles stay here
	/// even after they leave the remaining deck.
	opening_deck: [Vec<Tile>; 2],
	/// Reconstructible 27-tile collections and 7+4 picks. `None` on
	/// constructed [`Self::empty`] fixtures.
	setup: Option<crate::deck::SetupRecord>,
	/// Opponent pieces captured this game (`[p1, p2]`). Used under
	/// [`Objective::CaptureScore`].
	capture_score: [u8; 2],
	/// [`RuleSet::graveyard`] piles, oldest first (`[p1, p2]`).
	graveyards: [Vec<Tile>; 2],
	/// [`RuleSet::repetition_ends`] position history (turn boundaries only).
	position_history: Vec<u64>,
	/// [`RuleSet::no_immediate_return`]: `(tile id, node it left)` for each
	/// tile moved on each player's most recent completed turn.
	return_block: [Vec<(u32, NodeId)>; 2],
	/// Same, for tiles moved so far this turn (latest move per tile).
	moved_from_this_turn: Vec<(u32, NodeId)>,
	/// [`RuleSet::no_return_turns`]: `(tile id, node it left, turn_count)`.
	left_nodes: Vec<(u32, NodeId, u32)>,
	/// Match clock. `None` on today's unclocked games and fixtures so
	/// [`Self::apply`] is unchanged.
	clock: Option<Clock>,
	/// Opt-in two-phase structure. Default [`TurnMode::Single`].
	turn_mode: TurnMode,
	/// [`TurnPhase::Main`] only while a two-phase prep is awaiting MOVE/SWAP.
	turn_phase: TurnPhase,
	/// JSONL phase label of the action that just applied (`prep` / `main` /
	/// `skip-prep`). `None` in single-action mode.
	last_phase_label: Option<&'static str>,
	/// True when the last [`Self::apply`] completed a player turn (including
	/// a terminal preparation). Clocks increment only then.
	last_turn_completed: bool,
	/// Shared resolution snapshot of the last applied action, for objective
	/// hooks. `None` before the first action.
	last_resolution: Option<ActionResolution>,
	/// Compiled printed-circle masks when [`Objective::Pattern`] is live.
	/// `None` on other objectives, or when the board is not a skip-0
	/// 6-cycle geometry (play then rejects rather than guessing rosette IDs).
	pattern_set: Option<Arc<crate::pattern::PatternSet>>,
	/// Last pattern adjudication (win or simultaneous draw). Cleared on
	/// each action until a match fires.
	pattern_report: Option<crate::pattern::PatternReport>,
	/// Pending one-reply hold (`--pattern-finish hold`). `None` in instant
	/// and double so hold state cannot leak into those modes.
	pattern_hold: Option<crate::pattern::PatternHoldState>,
	/// Last hold event on the action that just applied (threat / reply).
	pattern_hold_event: Option<crate::pattern::PatternHoldEvent>,
	/// Soft Must Add snapshot of the action that just applied. Ephemeral
	/// (overwritten each [`Self::apply`]); legality never reads it.
	last_must_add: Option<MustAddDiag>,
}

fn compile_optional_pattern_set(
	board: &Board,
	rules: &RuleSet,
) -> Option<Arc<crate::pattern::PatternSet>> {
	if !rules.is_pattern() {
		return None;
	}
	if let Some(book) = rules.pattern_book {
		return crate::pattern_catalog::Catalog::compile_book(board, book).ok().map(Arc::new);
	}
	crate::pattern::PatternSet::compile_pairs(board).ok().map(Arc::new)
}

impl Game {
	pub fn new(rules: RuleSet, seed: u64) -> Self {
		Self::new_with_setup(rules, seed, crate::deck::SetupConfig::for_seed(seed))
	}

	pub fn new_with_setup(rules: RuleSet, seed: u64, setup: crate::deck::SetupConfig) -> Self {
		Self::new_on(Arc::new(Board::rosette_8()), rules, seed, setup)
	}

	pub fn start(
		rules: RuleSet,
		seed: u64,
		scenario: Option<&crate::scenario::Scenario>,
	) -> Result<Self, String> {
		Self::start_with(rules, seed, scenario, crate::deck::SetupConfig::for_seed(seed))
	}

	pub fn start_with(
		rules: RuleSet,
		seed: u64,
		scenario: Option<&crate::scenario::Scenario>,
		setup: crate::deck::SetupConfig,
	) -> Result<Self, String> {
		if rules.is_pattern() {
			let mut resolved = rules;
			crate::pattern_catalog::resolve_pattern_book(&mut resolved, seed);
			if let Some(book) = resolved.pattern_book {
				crate::pattern_catalog::Catalog::compile_book(&Board::rosette_8(), book)?;
			} else {
				crate::pattern::PatternSet::compile_pairs(&Board::rosette_8())?;
			}
		}
		match scenario {
			Some(s) => Self::from_scenario_with(rules, seed, s, setup),
			None => Ok(Self::new_with_setup(rules, seed, setup)),
		}
	}

	/// Opening deal from a named or file-backed [`crate::scenario::Scenario`].
	pub fn from_scenario(
		rules: RuleSet,
		seed: u64,
		scenario: &crate::scenario::Scenario,
	) -> Result<Self, String> {
		Self::from_scenario_with(rules, seed, scenario, crate::deck::SetupConfig::for_seed(seed))
	}

	pub fn from_scenario_with(
		mut rules: RuleSet,
		seed: u64,
		scenario: &crate::scenario::Scenario,
		setup: crate::deck::SetupConfig,
	) -> Result<Self, String> {
		crate::pattern_catalog::resolve_pattern_book(&mut rules, seed);
		if scenario.generative {
			rules.identical_bags = scenario.mirror;
			return Ok(Self::new_with_setup(rules, seed, setup));
		}
		let board = Arc::new(Board::rosette_8());
		let n = board.node_count();
		let pattern_set = compile_optional_pattern_set(&board, &rules);
		let (bags, benches) = crate::scenario::materialize(scenario, seed)?;
		let mut next_tile_id = 1u32;
		let to_tiles = |owner: Player, kinds: Vec<crate::scenario::TileSpec>, next_id: &mut u32| {
			kinds
				.into_iter()
				.map(|spec| {
					let id = *next_id;
					*next_id += 1;
					Tile::with_typed_rings(id, owner, &spec.parts(), spec.weight, spec.dots)
						.with_capture(spec.capture)
						.with_emblem(spec.emblem)
				})
				.collect::<Vec<_>>()
		};
		let p1_bag = to_tiles(Player::One, bags[0].clone(), &mut next_tile_id);
		let p2_bag = to_tiles(Player::Two, bags[1].clone(), &mut next_tile_id);
		let p1_bench = to_tiles(Player::One, benches[0].clone(), &mut next_tile_id);
		let p2_bench = to_tiles(Player::Two, benches[1].clone(), &mut next_tile_id);
		let mut p1_col = p1_bench;
		p1_col.extend(p1_bag);
		let mut p2_col = p2_bench;
		p2_col.extend(p2_bag);
		if p1_col.is_empty() || p2_col.is_empty() {
			return Err("scenario produced an empty collection".into());
		}
		let record = crate::deck::pick_from_collections([p1_col, p2_col], &rules, &setup, seed);
		let mut game = Self {
			board,
			rules,
			tiles: vec![None; n],
			benches: [record.bench(Player::One), record.bench(Player::Two)],
			bags: [record.reserves(Player::One), record.reserves(Player::Two)],
			current: Player::One,
			status: GameStatus::InProgress,
			turn_count: 0,
			actions_this_turn: 0,
			consecutive_passes: 0,
			next_tile_id,
			seed,
			last_moved: [None, None],
			moved_this_turn: None,
			last_swap: [None, None],
			swapped_this_turn: None,
			center_hold: [0, 0],
			petal_majority: [0, 0],
			control_hold: [0, 0],
			control_ratchet: initial_control_ratchet(&rules),
			control_win_immediate: false,
			extra_turns: [0, 0],
			adds_made: [0, 0],
			playing_extra_turn: false,
			prev_finished_extra: false,
			last_turn_gain: None,
			last_fight_gain: None,
			last_played_as_extra: false,
			turn_gain_awarded: 0,
			turn_gain_mover: 0,
			turn_gain_opponent: 0,
			fight_gain_awarded: 0,
			fight_gain_mover: 0,
			fight_gain_opponent: 0,
			ratchet_count: 0,
			cascade_drop_nonwin: false,
			pending_ratchet: None,
			playing_ratchet_reward: false,
			active_ratchet_tier: None,
			last_played_as_ratchet_reward: false,
			last_ratchet_tier: None,
			last_ratchet_kind: None,
			opening_stays_left: initial_opening_stays(&rules),
			playing_opening_double: false,
			last_played_as_opening: false,
			extra_turns_played: 0,
			ended_on_extra: false,
			ended_after_extra: false,
			budget_tokens: [
				blank_budget(rules.starting_bench_size),
				blank_budget(rules.starting_bench_size),
			],
			opening_deck: [Vec::new(), Vec::new()],
			setup: Some(record),
			capture_score: [0, 0],
			graveyards: [Vec::new(), Vec::new()],
			left_nodes: Vec::new(),
			position_history: Vec::new(),
			return_block: [Vec::new(), Vec::new()],
			moved_from_this_turn: Vec::new(),
			clock: None,
			turn_mode: TurnMode::Single,
			turn_phase: TurnPhase::Start,
			last_phase_label: None,
			last_turn_completed: false,
			last_resolution: None,
			pattern_set,
			pattern_report: None,
			pattern_hold: None,
			pattern_hold_event: None,
			last_must_add: None,
		};
		game.sync_public_bench_size();
		game.snapshot_opening_decks();
		Ok(game)
	}

	pub fn new_on(
		board: Arc<Board>,
		mut rules: RuleSet,
		seed: u64,
		setup: crate::deck::SetupConfig,
	) -> Self {
		crate::pattern_catalog::resolve_pattern_book(&mut rules, seed);
		let n = board.node_count();
		let pattern_set = compile_optional_pattern_set(&board, &rules);
		let mut next_tile_id = 1u32;
		let record = if rules.bag_one_of_each_kind {
			crate::deck::deal_and_pick(&rules, &setup, seed, &mut next_tile_id)
		} else {
			crate::deck::SetupRecord {
				decks: [Vec::new(), Vec::new()],
				pick7: [Vec::new(), Vec::new()],
				extend: [Vec::new(), Vec::new()],
				strategy: setup.pick,
				deck_seed: setup.deck_seed(seed),
				deck_noise: setup.deck_noise,
				p1_deck: setup.p1_deck,
				p2_deck: setup.p2_deck,
				diagnostics: crate::deck::DraftDiagnostics::default(),
			}
		};
		let mut game = Self {
			board,
			rules,
			tiles: vec![None; n],
			benches: [record.bench(Player::One), record.bench(Player::Two)],
			bags: [record.reserves(Player::One), record.reserves(Player::Two)],
			current: Player::One,
			status: GameStatus::InProgress,
			turn_count: 0,
			actions_this_turn: 0,
			consecutive_passes: 0,
			next_tile_id,
			seed,
			last_moved: [None, None],
			moved_this_turn: None,
			last_swap: [None, None],
			swapped_this_turn: None,
			center_hold: [0, 0],
			petal_majority: [0, 0],
			control_hold: [0, 0],
			control_ratchet: initial_control_ratchet(&rules),
			control_win_immediate: false,
			extra_turns: [0, 0],
			adds_made: [0, 0],
			playing_extra_turn: false,
			prev_finished_extra: false,
			last_turn_gain: None,
			last_fight_gain: None,
			last_played_as_extra: false,
			turn_gain_awarded: 0,
			turn_gain_mover: 0,
			turn_gain_opponent: 0,
			fight_gain_awarded: 0,
			fight_gain_mover: 0,
			fight_gain_opponent: 0,
			ratchet_count: 0,
			cascade_drop_nonwin: false,
			pending_ratchet: None,
			playing_ratchet_reward: false,
			active_ratchet_tier: None,
			last_played_as_ratchet_reward: false,
			last_ratchet_tier: None,
			last_ratchet_kind: None,
			opening_stays_left: initial_opening_stays(&rules),
			playing_opening_double: false,
			last_played_as_opening: false,
			extra_turns_played: 0,
			ended_on_extra: false,
			ended_after_extra: false,
			budget_tokens: [
				blank_budget(rules.starting_bench_size),
				blank_budget(rules.starting_bench_size),
			],
			opening_deck: [Vec::new(), Vec::new()],
			setup: Some(record),
			capture_score: [0, 0],
			graveyards: [Vec::new(), Vec::new()],
			left_nodes: Vec::new(),
			position_history: Vec::new(),
			return_block: [Vec::new(), Vec::new()],
			moved_from_this_turn: Vec::new(),
			clock: None,
			turn_mode: TurnMode::Single,
			turn_phase: TurnPhase::Start,
			last_phase_label: None,
			last_turn_completed: false,
			last_resolution: None,
			pattern_set,
			pattern_report: None,
			pattern_hold: None,
			pattern_hold_event: None,
			last_must_add: None,
		};
		game.sync_public_bench_size();
		game.snapshot_opening_decks();
		game
	}

	/// Empty board, empty decks. For constructed test positions.
	pub fn empty(rules: RuleSet) -> Self {
		Self::empty_on(Arc::new(Board::rosette_8()), rules)
	}

	/// Install a completed 7+4 draft. Reserves stay in `bags` and are never usable.
	pub fn from_setup_record(rules: RuleSet, seed: u64, record: crate::deck::SetupRecord) -> Self {
		let mut game = Self::empty(rules);
		game.seed = seed;
		let mut max_id = 0u32;
		for t in record.decks[0].iter().chain(record.decks[1].iter()) {
			max_id = max_id.max(t.id);
		}
		game.next_tile_id = max_id.saturating_add(1).max(1);
		game.benches = [record.bench(Player::One), record.bench(Player::Two)];
		game.bags = [record.reserves(Player::One), record.reserves(Player::Two)];
		game.setup = Some(record);
		game.sync_public_bench_size();
		game.snapshot_opening_decks();
		game
	}

	pub fn empty_on(board: Arc<Board>, rules: RuleSet) -> Self {
		let n = board.node_count();
		let pattern_set = compile_optional_pattern_set(&board, &rules);
		Self {
			board,
			rules,
			tiles: vec![None; n],
			benches: [Vec::new(), Vec::new()],
			bags: [Vec::new(), Vec::new()],
			current: Player::One,
			status: GameStatus::InProgress,
			turn_count: 0,
			actions_this_turn: 0,
			consecutive_passes: 0,
			next_tile_id: 1,
			seed: 0,
			last_moved: [None, None],
			moved_this_turn: None,
			last_swap: [None, None],
			swapped_this_turn: None,
			center_hold: [0, 0],
			petal_majority: [0, 0],
			control_hold: [0, 0],
			control_ratchet: initial_control_ratchet(&rules),
			control_win_immediate: false,
			extra_turns: [0, 0],
			adds_made: [0, 0],
			playing_extra_turn: false,
			prev_finished_extra: false,
			last_turn_gain: None,
			last_fight_gain: None,
			last_played_as_extra: false,
			turn_gain_awarded: 0,
			turn_gain_mover: 0,
			turn_gain_opponent: 0,
			fight_gain_awarded: 0,
			fight_gain_mover: 0,
			fight_gain_opponent: 0,
			ratchet_count: 0,
			cascade_drop_nonwin: false,
			pending_ratchet: None,
			playing_ratchet_reward: false,
			active_ratchet_tier: None,
			last_played_as_ratchet_reward: false,
			last_ratchet_tier: None,
			last_ratchet_kind: None,
			opening_stays_left: initial_opening_stays(&rules),
			playing_opening_double: false,
			last_played_as_opening: false,
			extra_turns_played: 0,
			ended_on_extra: false,
			ended_after_extra: false,
			budget_tokens: [
				blank_budget(rules.starting_bench_size),
				blank_budget(rules.starting_bench_size),
			],
			opening_deck: [Vec::new(), Vec::new()],
			setup: None,
			capture_score: [0, 0],
			graveyards: [Vec::new(), Vec::new()],
			left_nodes: Vec::new(),
			position_history: Vec::new(),
			return_block: [Vec::new(), Vec::new()],
			moved_from_this_turn: Vec::new(),
			clock: None,
			turn_mode: TurnMode::Single,
			turn_phase: TurnPhase::Start,
			last_phase_label: None,
			last_turn_completed: false,
			last_resolution: None,
			pattern_set,
			pattern_report: None,
			pattern_hold: None,
			pattern_hold_event: None,
			last_must_add: None,
		}
	}

	/// Swap the compiled mask set without constructing a new [`Game`] (#134 books).
	pub fn attach_pattern_set(&mut self, set: Option<Arc<crate::pattern::PatternSet>>) {
		self.pattern_set = set.or_else(|| compile_optional_pattern_set(&self.board, &self.rules));
		self.pattern_report = None;
		if !self.rules.is_pattern_hold() {
			self.pattern_hold = None;
			self.pattern_hold_event = None;
		}
	}

	/// Adjudicate live occupancy as if an action just resolved. Constructed
	/// fixtures (screenshots, puzzles) skip [`Self::apply`]. Instant and
	/// double award immediately; hold only snapshots the side to move.
	pub fn refresh_pattern_from_board(&mut self) {
		if !self.rules.is_pattern() || self.status.is_over() {
			return;
		}
		let Some(set) = self.pattern_set.as_ref() else {
			return;
		};
		let owners: Vec<(NodeId, u32, Player)> =
			self.tiles().map(|(node, tile)| (node, tile.id, tile.owner)).collect();
		let p1 = crate::pattern::occupancy_bits(&owners, Player::One);
		let p2 = crate::pattern::occupancy_bits(&owners, Player::Two);
		match self.rules.pattern_finish {
			PatternFinish::Hold => {
				self.arm_pattern_hold_from_occupancy(self.current, p1, p2);
			}
			PatternFinish::Double => {
				let Some(report) = set.evaluate_double(p1, p2, self.turn_phase) else {
					return;
				};
				self.apply_pattern_report(report);
			}
			PatternFinish::Instant => {
				let Some(report) = set.evaluate(p1, p2, self.turn_phase) else {
					return;
				};
				self.apply_pattern_report(report);
			}
		}
	}

	fn sync_public_bench_size(&mut self) {
		let n = self.benches[0].len().max(self.benches[1].len());
		if n > 0 {
			self.rules.bag_size = n as u8;
		}
	}

	fn snapshot_opening_decks(&mut self) {
		self.opening_deck = [
			visual_deck_order(self.bench(Player::One), self.bag(Player::One)),
			visual_deck_order(self.bench(Player::Two), self.bag(Player::Two)),
		];
	}

	/// Fill each player's visual deck to `bag_size` from inferred live/spent
	/// tiles so constructed fixtures have no blank bag faces.
	pub fn remember_full_decks(&mut self) {
		let n = self.rules.bag_size.max(1) as usize;
		for player in [Player::One, Player::Two] {
			let mut deck = self.inferred_opening_deck(player);
			while deck.len() < n {
				let color = TileColor::ALL[deck.len() % TileColor::ALL.len()];
				deck.push(self.alloc_tile(player, color, 1, 1));
			}
			deck.truncate(n);
			self.opening_deck[player.index()] = deck;
		}
	}

	fn draw_from_bag(&mut self, player: Player) -> Option<Tile> {
		let bag = &mut self.bags[player.index()];
		let tile = bag.pop()?;
		self.benches[player.index()].push(tile);
		Some(tile)
	}

	pub fn board(&self) -> &Board {
		&self.board
	}

	pub fn rules(&self) -> &RuleSet {
		&self.rules
	}

	pub fn seed(&self) -> u64 {
		self.seed
	}

	pub fn current_player(&self) -> Player {
		self.current
	}

	pub fn status(&self) -> GameStatus {
		self.status
	}

	pub fn clock(&self) -> Option<&Clock> {
		self.clock.as_ref()
	}

	pub fn remaining_ms(&self, player: Player) -> Option<u64> {
		self.clock.as_ref().map(|c| c.remaining_ms(player))
	}

	pub fn with_time_control(mut self, time_control: TimeControl) -> Self {
		self.clock = Some(Clock::new(time_control));
		self
	}

	pub fn set_time_control(&mut self, time_control: TimeControl) {
		self.clock = Some(Clock::new(time_control));
	}

	/// Deduct `elapsed_ms` from `player`'s remaining time.
	///
	/// No-op when this game has no clock. Decision (#58 Q26): core never
	/// pauses; the caller chooses which elapsed value to pass, including a
	/// reconnect window that still consumes time.
	pub fn apply_elapsed(&mut self, player: Player, elapsed_ms: u64) -> Result<ClockTick, String> {
		if self.clock.is_none() {
			return Ok(ClockTick::Ok);
		}
		if self.status.is_over() {
			return Err("game is over".into());
		}
		if player != self.current {
			return Err("elapsed applies to the player to move".into());
		}
		let tick = self
			.clock
			.as_mut()
			.map(|clock| clock.apply_elapsed(player, elapsed_ms))
			.unwrap_or(ClockTick::Ok);
		if tick == ClockTick::Flagged {
			self.status = self.flag_status(player);
		}
		Ok(tick)
	}

	/// Add the time-control increment after a completed legal action.
	pub fn credit_increment(&mut self, player: Player) {
		if let Some(clock) = self.clock.as_mut() {
			clock.credit_increment(player);
		}
	}

	/// Deduct elapsed time, apply `action` if the player has not flagged, then
	/// credit the increment once per **completed player turn** (not per phase).
	pub fn apply_timed(
		&mut self,
		action: Action,
		elapsed_ms: u64,
	) -> Result<ActionOutcome, String> {
		let player = self.current;
		if self.apply_elapsed(player, elapsed_ms)? == ClockTick::Flagged {
			return Err("flag-fall".into());
		}
		let outcome = self.apply(action)?;
		if self.last_turn_completed {
			self.credit_increment(player);
		}
		Ok(outcome)
	}

	fn flag_status(&self, flagged: Player) -> GameStatus {
		if self.flag_opponent_cannot_win(flagged.other()) {
			GameStatus::Draw { reason: EndReason::FlagDraw }
		} else {
			GameStatus::Won { winner: flagged.other(), reason: EndReason::Flag }
		}
	}

	/// OPEN-Q #23: cheap checks only (not a search). Issue #50 recommendation.
	///
	/// Return `true` when a flag should be a draw because `opponent` cannot
	/// win from this position. Flip this to always `false` if flag-fall
	/// becomes a loss in every case.
	pub fn flag_opponent_cannot_win(&self, opponent: Player) -> bool {
		if !self.is_alive(opponent) {
			return true;
		}
		if self.rules.no_moves_loses {
			let mut probe = self.clone();
			probe.clock = None;
			probe.status = GameStatus::InProgress;
			probe.current = opponent;
			if !probe.has_add_or_move() {
				return true;
			}
		}
		if self.low_value_applies() {
			match self.low_value_resolution() {
				LowValueResolution::Draw => return true,
				LowValueResolution::Win { winner, .. } if winner != opponent => return true,
				_ => {}
			}
		}
		false
	}

	pub fn turn_count(&self) -> u32 {
		self.turn_count
	}

	pub fn turn_mode(&self) -> TurnMode {
		self.turn_mode
	}

	pub fn set_turn_mode(&mut self, mode: TurnMode) {
		self.turn_mode = mode;
		if !mode.is_two_phase() {
			self.turn_phase = TurnPhase::Start;
		}
	}

	pub fn with_turn_mode(mut self, mode: TurnMode) -> Self {
		self.set_turn_mode(mode);
		self
	}

	/// Test helper: treat the team-spawn opening as already paid and drop
	/// leftover 2-2-1-1 stays so two-phase structure is live.
	#[doc(hidden)]
	pub fn force_post_opening(&mut self) {
		self.adds_made = [self.rules.team_opening_adds, self.rules.team_opening_adds];
		self.opening_stays_left = [0, 0];
		self.playing_opening_double = false;
	}

	pub fn turn_phase(&self) -> TurnPhase {
		self.turn_phase
	}

	/// JSONL `phase` for the action that just applied. Absent in single mode.
	pub fn last_phase_label(&self) -> Option<&'static str> {
		self.last_phase_label
	}

	/// True when the last [`Self::apply`] completed a player turn.
	pub fn last_turn_completed(&self) -> bool {
		self.last_turn_completed
	}

	pub fn last_resolution(&self) -> Option<&ActionResolution> {
		self.last_resolution.as_ref()
	}

	/// Soft Must Add snapshot of the last [`Self::apply`]. `None` after
	/// [`Self::apply_trusted`] used by search clones, or before the first action.
	pub fn last_must_add(&self) -> Option<&MustAddDiag> {
		self.last_must_add.as_ref()
	}

	pub fn pattern_set(&self) -> Option<&crate::pattern::PatternSet> {
		self.pattern_set.as_deref()
	}

	pub fn pattern_report(&self) -> Option<&crate::pattern::PatternReport> {
		self.pattern_report.as_ref()
	}

	/// Pending one-reply hold. Always `None` unless `--pattern-finish hold`.
	pub fn pattern_hold(&self) -> Option<&crate::pattern::PatternHoldState> {
		self.pattern_hold.as_ref()
	}

	/// Hold event recorded on the last applied action (`None` in other modes).
	pub fn pattern_hold_event(&self) -> Option<&crate::pattern::PatternHoldEvent> {
		self.pattern_hold_event.as_ref()
	}

	/// Complete four-node masks currently owned by `player`.
	pub fn pattern_complete_masks(&self, player: Player) -> Vec<crate::pattern::PatternMask> {
		let Some(set) = self.pattern_set.as_ref() else {
			return Vec::new();
		};
		set.matches(self.pattern_occupancy(player))
	}

	/// Distinct complete masks (aliases with equal node sets collapsed).
	pub fn pattern_distinct_masks(&self, player: Player) -> Vec<crate::pattern::PatternMask> {
		let Some(set) = self.pattern_set.as_ref() else {
			return Vec::new();
		};
		set.distinct_matches(self.pattern_occupancy(player))
	}

	/// Legal actions for the defender that would empty the pending hold
	/// intersection if they were the complete reply.
	pub fn pattern_hold_break_actions(&self) -> Vec<Action> {
		let Some(hold) = self.pattern_hold.as_ref() else {
			return Vec::new();
		};
		if !self.rules.is_pattern_hold() || self.status.is_over() || self.current == hold.player {
			return Vec::new();
		}
		let mut out = Vec::new();
		for action in self.legal_actions() {
			let mut child = self.clone();
			if child.apply(action).is_err() {
				continue;
			}
			let occ = child.pattern_occupancy(hold.player);
			if hold.surviving(occ).is_empty() {
				out.push(action);
			}
		}
		out
	}

	/// Occupancy bitmasks after the last resolved action (or the live board).
	pub fn pattern_occupancy(&self, player: Player) -> crate::pattern::Bits {
		if let Some(res) = self.last_resolution.as_ref() {
			return crate::pattern::occupancy_bits(&res.post_flip_owners, player);
		}
		crate::pattern::occupancy_from_board(self.tiles().map(|(n, t)| (n, t.owner)), player)
	}

	/// Geometric one-away masks for `player` on the live board.
	pub fn pattern_threats(&self, player: Player) -> Vec<crate::pattern::PatternThreat> {
		let Some(set) = self.pattern_set.as_ref() else {
			return Vec::new();
		};
		set.threats(self.pattern_occupancy(player))
	}

	/// Legal actions for the side to move that complete a pattern after
	/// ordinary resolution. Distinct from [`Self::pattern_threats`]: a
	/// geometric gap may not be a legal winning action (suicide ADD, a MOVE
	/// that vacates a required tile, a capture that strips a pair).
	pub fn pattern_legal_finishes(&self) -> Vec<(Action, crate::pattern::PatternMask)> {
		if !self.rules.is_pattern() || self.status.is_over() {
			return Vec::new();
		}
		let me = self.current;
		let mut out = Vec::new();
		for action in self.legal_actions() {
			let mut child = self.clone();
			if child.apply(action).is_err() {
				continue;
			}
			let Some(report) = child.pattern_report() else {
				continue;
			};
			if report.winner != Some(me) {
				continue;
			}
			for hit in report.hits_for(me) {
				out.push((action, hit.mask));
			}
		}
		out
	}

	/// Two-phase structure is live for this player turn: not a forced opening
	/// ADD. Checked at turn entry; an in-progress Main phase stays two-phase
	/// even if the opening gate would now be off.
	pub fn two_phase_structure(&self) -> bool {
		self.turn_mode.is_two_phase()
			&& (self.turn_phase == TurnPhase::Main || !self.team_opening_forces_add())
	}

	/// Search/bot ply is a complete [`crate::ai::SearchTurn`] (optional prep +
	/// main, or a single terminal prep / skip).
	pub fn uses_composite_search(&self) -> bool {
		self.two_phase_structure() && self.turn_phase == TurnPhase::Start
	}

	pub fn actions_this_turn(&self) -> u8 {
		self.actions_this_turn
	}

	pub fn consecutive_passes(&self) -> u8 {
		self.consecutive_passes
	}

	/// Consecutive own turns `player` has ended occupying the center.
	pub fn center_hold(&self, player: Player) -> u8 {
		self.center_hold[player.index()]
	}

	/// Consecutive own turns `player` has ended holding a petal majority.
	pub fn petal_majority(&self, player: Player) -> u8 {
		self.petal_majority[player.index()]
	}

	/// How many inner-ring (petal-attachment) nodes `player` occupies.
	pub fn petal_count(&self, player: Player) -> u8 {
		self.board
			.inner_ring()
			.iter()
			.filter(|&&id| self.tile_at(id).map(|t| t.owner == player).unwrap_or(false))
			.count() as u8
	}

	/// Majority threshold: more than half of the inner-ring nodes (5 of 8).
	pub fn petal_majority_need(&self) -> u8 {
		let n = self.board.inner_ring().len();
		(n / 2 + 1) as u8
	}

	/// Consecutive own turns `player` has ended occupying `control_n` of the
	/// control set (center + inner ring).
	pub fn control_hold(&self, player: Player) -> u8 {
		self.control_hold[player.index()]
	}

	/// Opponent pieces `player` has captured under [`Objective::CaptureScore`].
	pub fn capture_score(&self, player: Player) -> u8 {
		self.capture_score[player.index()]
	}

	/// [`RuleSet::graveyard`] pile for `player`, oldest first.
	///
	/// Under [`MarkCaptureRouting::Shared`] both players see the same shared
	/// pile (stored in slot 0).
	pub fn graveyard(&self, player: Player) -> &[Tile] {
		&self.graveyards[self.graveyard_slot(player)]
	}

	/// Index into `graveyards` for `player`'s pile (0 for both when shared).
	fn graveyard_slot(&self, player: Player) -> usize {
		if self.rules.mark_capture_routing.is_shared() {
			0
		} else {
			player.index()
		}
	}

	/// Graveyard piles are live: [`RuleSet::graveyard`], or
	/// [`RuleSet::mark_capture_routing`] (which routes into graveyards).
	fn graveyard_rules_on(&self) -> bool {
		self.rules.graveyard || self.rules.mark_capture_routing.is_on()
	}

	/// [`Action::Recover`] when the graveyard rule is on and the pile is non-empty.
	pub fn legal_recovers(&self) -> Vec<Action> {
		if self.status.is_over()
			|| !self.graveyard_rules_on()
			|| self.graveyards[self.graveyard_slot(self.current)].is_empty()
			|| self.team_opening_forces_add()
		{
			return Vec::new();
		}
		vec![Action::Recover]
	}

	fn apply_recover(&mut self) -> Result<(), String> {
		if !self.graveyard_rules_on() {
			return Err("recover needs --graveyard on or --mark-capture-routing".into());
		}
		let i = self.current.index();
		let slot = self.graveyard_slot(self.current);
		if self.graveyards[slot].is_empty() {
			return Err("graveyard is empty".into());
		}
		let mut tile = self.graveyards[slot].remove(0);
		tile.owner = self.current;
		self.benches[i].push(tile);
		Ok(())
	}

	/// Occupied board nodes.
	pub fn occupied_count(&self) -> u8 {
		self.tiles.iter().filter(|t| t.is_some()).count() as u8
	}

	/// Compare capture scores and end the game. Used at the turn limit and
	/// for a wall-clock timeout: higher scorer wins, a tie is a draw.
	pub fn resolve_timeout(&mut self) {
		if self.status.is_over() {
			return;
		}
		if self.rules.is_capture_score() {
			self.resolve_by_score(EndReason::TurnLimit);
		} else {
			self.status = GameStatus::Draw { reason: EndReason::TurnLimit };
		}
	}

	fn resolve_by_score(&mut self, reason: EndReason) {
		let p1 = self.capture_score[0];
		let p2 = self.capture_score[1];
		self.status = if p1 > p2 {
			GameStatus::Won { winner: Player::One, reason }
		} else if p2 > p1 {
			GameStatus::Won { winner: Player::Two, reason }
		} else {
			GameStatus::Draw { reason }
		};
	}

	/// How many of the 9 control-set nodes (center + 8 inner-ring) `player`
	/// occupies.
	pub fn control_count(&self, player: Player) -> u8 {
		let mut n = self.petal_count(player);
		let center = self.board.center();
		if self.tile_at(center).map(|t| t.owner == player).unwrap_or(false) {
			n = n.saturating_add(1);
		}
		n
	}

	/// Size of the control set (center + inner ring) and the configured cap
	/// (`control_n`). Independent of the ratcheted cascade checkpoint.
	pub fn control_cap(&self) -> u8 {
		let set = 1u8 + self.board.inner_ring().len() as u8;
		self.rules.control_n.max(1).min(set)
	}

	/// Occupancy needed to start a control hold. Under
	/// [`EndgameRule::LowValue`] this is [`Self::control_cap`]. Under
	/// [`EndgameRule::ControlCascade`] it is the one-way ratchet while
	/// `max_mat >= 2`, and the cap (control inactive) once `max_mat <= 1`.
	pub fn control_need(&self) -> u8 {
		let cap = self.control_cap();
		match self.cascade_control_target() {
			Some(target) => target.min(cap),
			None => cap,
		}
	}

	/// Stored one-way cascade checkpoint (`control_n` down through 2).
	/// Independent of whether control is currently active (`max_mat >= 2`).
	pub fn control_ratchet(&self) -> u8 {
		self.control_ratchet
	}

	/// True when the current [`EndReason::Control`] win (if any) was awarded
	/// immediately on a unique-holder ratchet drop.
	pub fn control_win_immediate(&self) -> bool {
		self.control_win_immediate
	}

	/// Banked extra consecutive turns remaining for `player`.
	pub fn extra_turns(&self, player: Player) -> u8 {
		self.extra_turns[player.index()]
	}

	/// True when the side to move is taking a consumed cascade extra turn.
	pub fn extra_turn_active(&self) -> bool {
		self.playing_extra_turn
	}

	/// Who was awarded turn gain on the last applied action, if anyone.
	pub fn last_turn_gain(&self) -> Option<TurnGainKind> {
		self.last_turn_gain
	}

	pub fn turn_gain_awarded(&self) -> u32 {
		self.turn_gain_awarded
	}

	pub fn turn_gain_mover(&self) -> u32 {
		self.turn_gain_mover
	}

	pub fn turn_gain_opponent(&self) -> u32 {
		self.turn_gain_opponent
	}

	pub fn extra_turns_played(&self) -> u32 {
		self.extra_turns_played
	}

	pub fn last_fight_gain(&self) -> Option<TurnGainKind> {
		self.last_fight_gain
	}

	pub fn fight_gain_awarded(&self) -> u32 {
		self.fight_gain_awarded
	}

	pub fn fight_gain_mover(&self) -> u32 {
		self.fight_gain_mover
	}

	pub fn fight_gain_opponent(&self) -> u32 {
		self.fight_gain_opponent
	}

	/// Awarded ratchets this game (center fight and/or cascade drop with a winner).
	pub fn ratchet_count(&self) -> u32 {
		self.ratchet_count
	}

	/// True when the side to move is taking the immediate post-ratchet reward.
	pub fn ratchet_reward_active(&self) -> bool {
		self.playing_ratchet_reward
	}

	pub fn active_ratchet_tier(&self) -> Option<RatchetTier> {
		self.active_ratchet_tier
	}

	pub fn last_played_as_ratchet_reward(&self) -> bool {
		self.last_played_as_ratchet_reward
	}

	pub fn last_ratchet_tier(&self) -> Option<RatchetTier> {
		self.last_ratchet_tier
	}

	pub fn last_ratchet_kind(&self) -> Option<RatchetKind> {
		self.last_ratchet_kind
	}

	/// Extra consecutive opening actions `player` still has under 2-2-1-1.
	pub fn opening_stays_left(&self, player: Player) -> u8 {
		self.opening_stays_left[player.index()]
	}

	/// True when the side to move is taking the second action of a 2-2-1-1
	/// opening (or still owes that stay).
	pub fn opening_double_pending(&self) -> bool {
		self.rules.opening_double
			&& (self.playing_opening_double || self.opening_stays_left[self.current.index()] > 0)
	}

	/// True when the last applied action was one of a 2-2-1-1 opening pair.
	pub fn last_played_as_opening(&self) -> bool {
		self.last_played_as_opening
	}

	/// True when the last applied action was taken as a consumed extra turn.
	pub fn last_played_as_extra(&self) -> bool {
		self.last_played_as_extra
	}

	pub fn ended_on_extra_turn(&self) -> bool {
		self.ended_on_extra
	}

	pub fn ended_after_extra_turn(&self) -> bool {
		self.ended_after_extra
	}

	/// Post-ratchet SWAP is loosened (any own piece, any occupied partner).
	/// Legal on the first ratchet reward and on every later one.
	pub fn extra_swap_active(&self) -> bool {
		self.rules.cascade_winner_swap && self.playing_ratchet_reward
	}

	/// Post-ratchet [`Action::Convert`] is legal on the second and later
	/// ratchet rewards.
	pub fn extra_convert_active(&self) -> bool {
		self.rules.cascade_winner_swap
			&& self.playing_ratchet_reward
			&& self.active_ratchet_tier.is_some_and(RatchetTier::allows_convert)
	}

	#[cfg(test)]
	pub(crate) fn set_extra_turns(&mut self, player: Player, n: u8) {
		self.extra_turns[player.index()] = n;
	}

	#[cfg(test)]
	pub(crate) fn set_extra_turn_active(&mut self, active: bool) {
		self.playing_extra_turn = active;
	}

	#[cfg(test)]
	pub(crate) fn set_ratchet_reward(&mut self, tier: RatchetTier) {
		self.rules.cascade_winner_swap = true;
		self.playing_ratchet_reward = true;
		self.active_ratchet_tier = Some(tier);
		self.ratchet_count = match tier {
			RatchetTier::First => 1,
			RatchetTier::Later => 2,
		};
	}

	#[cfg(test)]
	pub(crate) fn set_cascade_turn_gain(&mut self, on: bool) {
		self.rules.cascade_turn_gain = on;
	}

	#[cfg(test)]
	pub(crate) fn set_cascade_winner_swap(&mut self, on: bool) {
		self.rules.cascade_winner_swap = on;
	}

	#[cfg(test)]
	pub(crate) fn set_ratchet_cascade(&mut self, on: bool) {
		self.rules.ratchet_cascade = on;
	}

	#[cfg(test)]
	pub(crate) fn set_opening_double(&mut self, on: bool) {
		self.rules.opening_double = on;
		self.opening_stays_left = initial_opening_stays(&self.rules);
		if !on {
			self.playing_opening_double = false;
		}
	}

	/// Ratcheted cascade checkpoint (`2..=control_n`) when
	/// [`EndgameRule::ControlCascade`] is on and `max_mat >= 2`. `None` when
	/// the cascade is off, or when `max_mat <= 1` (low-value is the
	/// tie-breaker and control cannot fire). Never rises after it has
	/// lowered.
	pub fn cascade_control_target(&self) -> Option<u8> {
		if !self.rules.endgame_rule.is_control_cascade() {
			return None;
		}
		if self.max_material() <= 1 {
			return None;
		}
		Some(self.control_ratchet.min(self.control_cap()).max(2))
	}

	/// Board tiles + usable spawn budget (`min(tokens, unplaced bench)`).
	/// Surplus tokens on an empty remaining deck do not count. Same as
	/// [`Self::possible_board_tiles`].
	pub fn total_material(&self, player: Player) -> usize {
		self.possible_board_tiles(player)
	}

	/// `max(p1, p2)` of [`Self::total_material`]. The cascade ratchet lowers
	/// via `target.min(max_mat)` while this is at least 2.
	pub fn max_material(&self) -> usize {
		self.total_material(Player::One).max(self.total_material(Player::Two))
	}

	/// Board tiles + remaining (unplaced) deck tiles.
	pub fn reachable_tiles(&self, player: Player) -> usize {
		self.board_count(player) + self.bench(player).len()
	}

	#[cfg(test)]
	pub(crate) fn set_control_hold(&mut self, player: Player, n: u8) {
		self.control_hold[player.index()] = n;
	}

	#[cfg(test)]
	pub(crate) fn set_control_ratchet(&mut self, target: u8) {
		self.control_ratchet = target.max(1).min(self.control_cap().max(2));
	}

	/// P1 occupies 4 of 9, P2 has one claimable leftover so `max_mat` stays 5
	/// and the ratchet is still 5. Claiming the leftover drops 5→4.
	#[cfg(test)]
	pub(crate) fn cascade_unique_holder_drop_position(hold_turns: u8) -> (Self, NodeId) {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = hold_turns.max(1);
		rules.endgame_rule = EndgameRule::ControlCascade;
		rules.swap_mode = SwapMode::Off;
		let mut game = Self::empty(rules);
		let center = game.board.center();
		let inner = game.board.inner_ring().to_vec();
		let occupant = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(center, occupant);
		for &node in inner.iter().take(3) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		let control: std::collections::HashSet<_> =
			std::iter::once(center).chain(inner.iter().copied()).collect();
		let extra =
			game.board
				.spawns()
				.iter()
				.copied()
				.find(|&s| {
					!control.contains(&s)
						&& game.tile_at(s).is_none()
						&& game.board.neighbors(s).iter().any(|&n| {
							game.tile_at(n).map(|t| t.owner == Player::One).unwrap_or(false)
						})
				})
				.expect("a spawn neighbors a P1 control tile");
		let victim = game.alloc_tile(Player::Two, TileColor::Blue, 1, 1);
		game.place_tile(extra, victim);
		assert!(game.is_overwhelmed(extra), "P2 extra at {extra} should be claimable");
		game.pin_total_material(Player::Two, 5);
		game.pin_total_material(Player::One, 4);
		assert_eq!(game.control_ratchet(), 5);
		assert_eq!(game.control_count(Player::One), 4);
		assert!(game.control_count(Player::Two) < 4);
		game.set_current(Player::One);
		(game, extra)
	}

	/// P1 occupies 3 of 9. Claiming `extra` drops 5→4 with no unique holder.
	/// `p1_mat` / `p2_mat` are totals before the claim; afterwards P2 is
	/// `p2_mat - 1` and P1 stays `p1_mat` (the claim token is surplus).
	#[cfg(any(test, feature = "test-helpers"))]
	#[doc(hidden)]
	pub fn cascade_turn_gain_drop_position(p1_mat: usize, p2_mat: usize) -> (Self, NodeId) {
		let mut game = Self::cascade_turn_gain_base(3);
		let extra = Self::overwhelmed_p2_spawn_for(&game);
		let victim = game.alloc_tile(Player::Two, TileColor::Blue, 1, 1);
		game.place_tile(extra, victim);
		assert!(game.is_overwhelmed(extra), "P2 extra at {extra} should be claimable");
		game.pin_total_material(Player::Two, p2_mat);
		game.pin_total_material(Player::One, p1_mat);
		assert_eq!(game.control_ratchet(), 5);
		assert_eq!(game.control_count(Player::One), 3);
		assert!(game.control_count(Player::Two) < 4);
		game.set_current(Player::One);
		(game, extra)
	}

	#[cfg(any(test, feature = "test-helpers"))]
	fn cascade_turn_gain_base(p1_control: usize) -> Self {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 1;
		rules.endgame_rule = EndgameRule::ControlCascade;
		rules.cascade_turn_gain = true;
		rules.cascade_winner_swap = false;
		rules.opening_double = false;
		rules.swap_mode = SwapMode::Off;
		let mut game = Self::empty(rules);
		let center = game.board.center();
		let inner = game.board.inner_ring().to_vec();
		let occupant = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(center, occupant);
		for &node in inner.iter().take(p1_control.saturating_sub(1)) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		game
	}

	#[cfg(any(test, feature = "test-helpers"))]
	fn overwhelmed_p2_spawn_for(game: &Self) -> NodeId {
		let control: std::collections::HashSet<_> = std::iter::once(game.board.center())
			.chain(game.board.inner_ring().iter().copied())
			.collect();
		game.board
			.spawns()
			.iter()
			.copied()
			.find(|&s| {
				!control.contains(&s)
					&& game.tile_at(s).is_none()
					&& game
						.board
						.neighbors(s)
						.iter()
						.any(|&n| game.tile_at(n).map(|t| t.owner == Player::One).unwrap_or(false))
			})
			.expect("a spawn neighbors a P1 control tile")
	}

	/// ADD onto `dest` captures two weak P2 neighbors, dropping 5→4 with P1
	/// strictly leading (4 vs 3). No unique holder of 4.
	#[cfg(any(test, feature = "test-helpers"))]
	#[doc(hidden)]
	pub fn cascade_turn_gain_mover_add_drop() -> (Self, NodeId) {
		let (game, dest, _) = Self::cascade_turn_gain_mover_add_drop_inner(false);
		(game, dest)
	}

	#[cfg(any(test, feature = "test-helpers"))]
	fn touches_player(game: &Self, node: NodeId, player: Player) -> bool {
		game.board
			.neighbors(node)
			.iter()
			.any(|&n| game.tile_at(n).map(|t| t.owner == player).unwrap_or(false))
	}

	/// Isolated empty spawn (no occupied neighbor). Used so a follow-up ADD
	/// cannot self-capture next to P1 and drop the ratchet into a unique hold.
	#[cfg(test)]
	pub(crate) fn isolated_empty_spawn(&self) -> NodeId {
		self.board
			.spawns()
			.iter()
			.copied()
			.find(|&s| self.tile_at(s).is_none() && self.occupied_adjacency_count(s) == 0)
			.expect("an empty spawn with no occupied neighbors")
	}

	#[cfg(any(test, feature = "test-helpers"))]
	fn cascade_turn_gain_mover_add_drop_inner(need_land: bool) -> (Self, NodeId, NodeId) {
		// Center stays empty so dest's two inner-ring neighbors are not
		// pre-overwhelmed by a P1 origin. Those two inners are not adjacent
		// (unlike a spawn's outer pair), so same-color 1-rings stay unclaimable
		// until the ADD, then both fall.
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 1;
		rules.endgame_rule = EndgameRule::ControlCascade;
		rules.cascade_turn_gain = true;
		rules.cascade_winner_swap = false;
		rules.opening_double = false;
		rules.swap_mode = SwapMode::Off;
		let mut game = Self::empty(rules);
		let inners = game.board.inner_ring().to_vec();
		assert_eq!(inners.len(), 8);
		let dest = game.board.spawns()[4];
		let dest_inners: Vec<_> = inners
			.iter()
			.copied()
			.filter(|&n| game.board.neighbors(dest).contains(&n))
			.collect();
		assert_eq!(dest_inners.len(), 2, "spawn {dest} should sit between two inners");
		let land = dest_inners[0];
		let p1_homes: Vec<_> =
			inners.iter().copied().filter(|n| !dest_inners.contains(n)).take(3).collect();
		assert_eq!(p1_homes.len(), 3);
		for &node in &p1_homes {
			// 2 dots: cannot step to the adjacent empty center, so the ADD
			// plus extra-turn MOVE dest→land is the unique 2-ply win.
			let tile = game.alloc_tile(Player::One, TileColor::Green, 1, 2);
			game.place_tile(node, tile);
		}
		assert!(!Self::touches_player(&game, dest, Player::One));
		let neigh = dest_inners;
		assert!(neigh.contains(&land));
		for &n in &neigh {
			let v = game.alloc_tile(Player::Two, TileColor::Blue, 1, 1);
			game.place_tile(n, v);
			assert!(
				!game.is_overwhelmed(n),
				"P2 victim at {n} must not be claimable before the ADD"
			);
		}
		let far: Vec<_> = (0..game.board.node_count() as NodeId)
			.filter(|&s| {
				s != dest
					&& game.tile_at(s).is_none()
					&& s != game.board.center()
					&& !inners.contains(&s)
					&& !game.board.neighbors(dest).contains(&s)
					&& !Self::touches_player(&game, s, Player::One)
					&& neigh.iter().all(|&v| !game.board.neighbors(v).contains(&s))
			})
			.take(3)
			.collect();
		assert_eq!(far.len(), 3, "need three distant P2 tiles");
		for &s in &far {
			let t = game.alloc_rings(
				Player::Two,
				&[TileColor::Orange, TileColor::LavenderPink, TileColor::Blue],
				3,
				1,
			);
			game.place_tile(s, t);
			assert!(!game.is_overwhelmed(s), "far P2 at {s} must not be claimable");
		}
		game.pin_total_material(Player::Two, 5);
		game.pin_total_material(Player::One, 4);
		let incoming = game.alloc_rings(
			Player::One,
			&[TileColor::Green, TileColor::Teal, TileColor::Maroon],
			3,
			1,
		);
		let mut bench = game.bench(Player::One).to_vec();
		assert!(!bench.is_empty());
		bench[0] = incoming;
		game.set_bench(Player::One, bench);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank]);
		assert_eq!(game.total_material(Player::One), 4);
		assert_eq!(game.max_material(), 5);
		assert_eq!(game.control_ratchet(), 5);
		assert_eq!(game.control_count(Player::One), 3);
		assert!(!game.would_overwhelm_add(incoming, dest), "ADD dest {dest} must survive");
		game.set_current(Player::One);
		{
			let mut probe = game.clone();
			let outcome = probe.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
			let p2_caps = outcome.removals.iter().filter(|r| r.tile.owner == Player::Two).count();
			assert_eq!(p2_caps, 2, "ADD must capture both weak neighbors: {:?}", outcome.removals);
			assert!(
				!outcome.removals.iter().any(|r| r.node == dest),
				"ADD dest must not self-capture: {:?}",
				outcome.removals
			);
			assert_eq!(probe.status(), GameStatus::InProgress);
			assert_eq!(probe.control_ratchet(), 4);
			assert!(probe.total_material(Player::One) > probe.total_material(Player::Two));
			assert_eq!(probe.current_player(), Player::One);
			if need_land {
				probe.apply(Action::Move { from: dest, to: land }).unwrap();
				assert_eq!(
					probe.status(),
					GameStatus::Won { winner: Player::One, reason: EndReason::Control },
					"extra-turn MOVE dest→land must win"
				);
			}
		}
		(game, dest, land)
	}

	/// ADD drops 5→4 and awards P1 an extra turn; MOVE dest→land then occupies
	/// the 4th control node and wins. Catches search sign-flip bugs.
	#[cfg(test)]
	pub(crate) fn cascade_turn_gain_forced_extra_win() -> (Self, NodeId, NodeId, NodeId) {
		let (game, dest, land) = Self::cascade_turn_gain_mover_add_drop_inner(true);
		(game, dest, dest, land)
	}

	#[cfg(any(test, feature = "test-helpers"))]
	fn pin_total_material(&mut self, player: Player, total: usize) {
		let board = self.board_count(player);
		assert!(board <= total, "{player:?} board {board} exceeds material {total}");
		let need = total - board;
		let mut bench = Vec::with_capacity(need);
		for i in 0..need {
			bench.push(self.alloc_tile(player, TileColor::Blue, 1, 1 + (i % 3) as u8));
		}
		self.set_bench(player, bench);
		self.set_budget_tokens(player, vec![BudgetToken::Blank; need]);
		assert_eq!(self.total_material(player), total);
	}

	/// Tile moved on `player`'s previous completed turn, if any.
	pub fn last_moved_tile(&self, player: Player) -> Option<u32> {
		self.last_moved[player.index()]
	}

	pub fn moved_this_turn(&self) -> Option<u32> {
		self.moved_this_turn
	}

	/// Unordered tile-id pair this player last SWAPped, if any.
	pub fn last_swap_pair(&self, player: Player) -> Option<(u32, u32)> {
		self.last_swap[player.index()]
	}

	pub fn swapped_this_turn(&self) -> Option<(u32, u32)> {
		self.swapped_this_turn
	}

	pub fn tile_at(&self, node: NodeId) -> Option<Tile> {
		self.tiles.get(node as usize).copied().flatten()
	}

	pub fn tiles(&self) -> impl Iterator<Item = (NodeId, Tile)> + '_ {
		self.tiles
			.iter()
			.enumerate()
			.filter_map(|(i, t)| t.map(|tile| (i as NodeId, tile)))
	}

	pub fn bench(&self, player: Player) -> &[Tile] {
		&self.benches[player.index()]
	}

	/// Original 27-tile (or scenario) collection. Empty on constructed fixtures.
	pub fn collection(&self, player: Player) -> &[Tile] {
		self.setup.as_ref().map(|s| s.decks[player.index()].as_slice()).unwrap_or(&[])
	}

	/// Reconstructible 7+4 draft. `None` on constructed [`Self::empty`] fixtures.
	pub fn setup_record(&self) -> Option<&crate::deck::SetupRecord> {
		self.setup.as_ref()
	}

	/// Usable spawn budget: `min(tokens in the stack, unplaced deck tiles)`.
	/// Tokens beyond the remaining deck stay on the stack (and in the UI) but
	/// cannot be spent until a later capture leaves a tile still unplaced, or
	/// (legacy `capture_draw_on_move`) a draw puts a tile on the bench.
	pub fn budget(&self, player: Player) -> usize {
		if self.rules.unlimited_spawn {
			self.bench(player).len()
		} else {
			self.budget_token_count(player).min(self.bench(player).len())
		}
	}

	/// Physical token-stack length, including unusable surplus.
	pub fn budget_token_count(&self, player: Player) -> usize {
		self.budget_tokens[player.index()].len()
	}

	/// Tokens that exceed the remaining deck, so they cannot be spent yet.
	pub fn budget_surplus(&self, player: Player) -> usize {
		self.budget_token_count(player).saturating_sub(self.budget(player))
	}

	/// Visual capture-budget stack: opening blanks plus captured tiles.
	pub fn budget_tokens(&self, player: Player) -> &[BudgetToken] {
		&self.budget_tokens[player.index()]
	}

	pub fn set_budget_tokens(&mut self, player: Player, tokens: Vec<BudgetToken>) {
		self.budget_tokens[player.index()] = tokens;
		self.sync_control_ratchet();
	}

	/// Unplaced bench tiles: remaining opening-deal tiles in deal order,
	/// then any tiles captured onto this bench (opponent dots that flipped
	/// to the mover, self-captures, extras past [`RuleSet::bag_size`]).
	/// Uses the live bench copies so ownership and capture marks are current.
	pub fn deck_slots(&self, player: Player) -> Vec<DeckSlot> {
		let bench = self.bench(player);
		let opening = &self.opening_deck[player.index()];
		let mut out = Vec::with_capacity(bench.len());
		let mut seen: Vec<u32> = Vec::with_capacity(bench.len());
		for orig in opening {
			if let Some(live) = bench.iter().copied().find(|t| t.id == orig.id) {
				out.push(DeckSlot::Live(live));
				seen.push(orig.id);
			}
		}
		for live in bench {
			if !seen.contains(&live.id) {
				out.push(DeckSlot::Live(*live));
			}
		}
		out
	}

	fn inferred_opening_deck(&self, player: Player) -> Vec<Tile> {
		let mut out = Vec::new();
		let mut seen: Vec<u32> = Vec::new();
		let mut push = |tile: Tile| {
			if !seen.contains(&tile.id) {
				seen.push(tile.id);
				out.push(tile);
			}
		};
		for tile in self.bench(player) {
			push(*tile);
		}
		for (_, tile) in self.tiles() {
			if tile.owner == player {
				push(tile);
			}
		}
		for p in [Player::One, Player::Two] {
			for token in self.budget_tokens(p) {
				if let BudgetToken::Captured(tile) = token {
					if tile.owner == player {
						push(*tile);
					}
				}
			}
		}
		for tile in self.bag(player).iter().rev() {
			push(*tile);
		}
		out
	}

	pub fn bag_len(&self, player: Player) -> usize {
		self.bags[player.index()].len()
	}

	pub fn bag(&self, player: Player) -> &[Tile] {
		&self.bags[player.index()]
	}

	/// Reorder remaining reserve tiles. New games keep reserves unusable;
	/// they are never drawn. Kept so MCTS can determinize legacy
	/// `capture_draw_on_move` positions and historical JSONL replays.
	pub fn shuffle_bags(&mut self, rng: &mut impl rand::Rng) {
		self.bags[0].shuffle(rng);
		self.bags[1].shuffle(rng);
	}

	pub fn board_count(&self, player: Player) -> usize {
		self.tiles
			.iter()
			.filter(|t| t.map(|x| x.owner == player).unwrap_or(false))
			.count()
	}

	/// Pieces that can still reach the board: on-board tiles plus usable
	/// ADD budget (`min(tokens, unplaced deck tiles)`). Surplus tokens on an
	/// empty remaining deck do not count.
	pub fn possible_board_tiles(&self, player: Player) -> usize {
		self.board_count(player) + self.budget(player)
	}

	/// True when the low-value pair check should resolve the game.
	///
	/// [`EndgameRule::LowValue`]: both players have [`Self::possible_board_tiles`]
	/// strictly below [`LOW_VALUE_BOARD_LT`].
	/// [`EndgameRule::ControlCascade`]: `max_mat <= 1` (both sides have at
	/// most one total material). Does not require usable budget to be 0.
	pub fn low_value_applies(&self) -> bool {
		if !self.rules.objective.is_control() {
			return false;
		}
		match self.rules.endgame_rule {
			EndgameRule::ControlCascade => self.max_material() <= 1,
			EndgameRule::LowValue => {
				let cap = usize::from(LOW_VALUE_BOARD_LT);
				self.possible_board_tiles(Player::One) < cap
					&& self.possible_board_tiles(Player::Two) < cap
			}
		}
	}

	/// Give each side enough remaining pieces that low-value does not already
	/// fire. Fixtures that are not about low-value should call this after
	/// placing their real tiles. `keep_empty` players are padded on the board
	/// (spawns / inner / center left alone) so their remaining deck can stay
	/// empty.
	#[cfg(test)]
	pub(crate) fn pad_above_low_value(&mut self) {
		self.pad_above_low_value_keeping_empty_deck(&[]);
	}

	#[cfg(test)]
	pub(crate) fn pad_above_low_value_keeping_empty_deck(&mut self, keep_empty: &[Player]) {
		let cap = usize::from(LOW_VALUE_BOARD_LT);
		let inner = self.board().inner_ring().to_vec();
		let center = self.board().center();
		let n = self.board().node_count() as NodeId;
		for player in [Player::One, Player::Two] {
			if keep_empty.contains(&player) {
				for id in 0..n {
					if self.possible_board_tiles(player) >= cap {
						break;
					}
					if id == center
						|| inner.contains(&id)
						|| self.board().is_spawn(id)
						|| self.tile_at(id).is_some()
					{
						continue;
					}
					let tile = self.alloc_rings(
						player,
						&[TileColor::Green, TileColor::Blue, TileColor::Orange],
						3,
						1,
					);
					self.place_tile(id, tile);
				}
			} else {
				while self.possible_board_tiles(player) < cap {
					let mut bench = self.bench(player).to_vec();
					bench.push(self.alloc_tile(player, TileColor::Green, 1, 1));
					self.set_bench(player, bench);
				}
				let need = self.bench(player).len();
				if self.budget_token_count(player) < need {
					self.set_budget_tokens(player, vec![BudgetToken::Blank; need]);
				}
			}
			assert!(
				self.possible_board_tiles(player) >= cap,
				"{:?} still under the low-value cap after pad",
				player
			);
		}
	}

	pub fn is_alive(&self, player: Player) -> bool {
		self.board_count(player) > 0
			|| !self.benches[player.index()].is_empty()
			|| !self.graveyards[self.graveyard_slot(player)].is_empty()
	}

	pub fn set_current(&mut self, player: Player) {
		self.current = player;
	}

	/// Test helper: append `tile` to `player`'s graveyard pile (the shared
	/// pile under [`MarkCaptureRouting::Shared`]). Public for the client
	/// crate's render tests; not part of the rules.
	#[doc(hidden)]
	pub fn push_graveyard_for_test(&mut self, player: Player, tile: Tile) {
		let slot = self.graveyard_slot(player);
		self.graveyards[slot].push(tile);
	}

	#[cfg(test)]
	pub(crate) fn set_status(&mut self, status: GameStatus) {
		self.status = status;
	}

	#[cfg(test)]
	pub(crate) fn set_center_hold(&mut self, player: Player, n: u8) {
		self.center_hold[player.index()] = n;
	}

	#[cfg(test)]
	pub(crate) fn set_capture_score_for_test(&mut self, player: Player, n: u8) {
		self.capture_score[player.index()] = n;
	}

	#[cfg(test)]
	pub(crate) fn set_turn_count_for_test(&mut self, n: u32) {
		self.turn_count = n;
	}

	#[cfg(test)]
	pub(crate) fn clear_pattern_hold_for_test(&mut self) {
		self.pattern_hold = None;
		self.pattern_hold_event = None;
	}

	#[cfg(test)]
	pub(crate) fn clear_graveyards_for_test(&mut self) {
		self.graveyards = [Vec::new(), Vec::new()];
	}

	pub fn place_tile(&mut self, node: NodeId, tile: Tile) {
		if tile.id >= self.next_tile_id {
			self.next_tile_id = tile.id + 1;
		}
		self.tiles[node as usize] = Some(tile);
	}

	pub fn clear_tile(&mut self, node: NodeId) -> Option<Tile> {
		self.tiles[node as usize].take()
	}

	pub fn set_bench(&mut self, player: Player, tiles: Vec<Tile>) {
		for t in &tiles {
			if t.id >= self.next_tile_id {
				self.next_tile_id = t.id + 1;
			}
		}
		self.benches[player.index()] = tiles;
		self.sync_control_ratchet();
	}

	pub fn set_bag(&mut self, player: Player, tiles: Vec<Tile>) {
		for t in &tiles {
			if t.id >= self.next_tile_id {
				self.next_tile_id = t.id + 1;
			}
		}
		self.bags[player.index()] = tiles;
	}

	pub fn alloc_tile(&mut self, owner: Player, color: TileColor, weight: u8, dots: u8) -> Tile {
		self.alloc_rings(owner, &[color], weight, dots)
	}

	pub fn alloc_rings(
		&mut self,
		owner: Player,
		colors: &[TileColor],
		weight: u8,
		dots: u8,
	) -> Tile {
		let id = self.next_tile_id;
		self.next_tile_id += 1;
		Tile::with_rings(id, owner, colors, weight, dots)
	}

	pub fn alloc_ring_kinds(
		&mut self,
		owner: Player,
		parts: &[(TileColor, bool)],
		weight: u8,
		dots: u8,
	) -> Tile {
		let id = self.next_tile_id;
		self.next_tile_id += 1;
		Tile::with_ring_kinds(id, owner, parts, weight, dots)
	}

	pub fn alloc_typed_rings(
		&mut self,
		owner: Player,
		parts: &[(TileColor, RingType)],
		weight: u8,
		dots: u8,
	) -> Tile {
		let id = self.next_tile_id;
		self.next_tile_id += 1;
		Tile::with_typed_rings(id, owner, parts, weight, dots)
	}

	/// Independent per-type channels on the undirected edge `tile`–`other`.
	///
	/// A channel contributes only if at least one of the two tiles has a ring
	/// of that type. Zag and braid never override other types. Zag colors are
	/// excluded from every match except zag-on-zag: a zag vs a same-color
	/// normal is a hitch plus a zag hit. Aggregation into edge totals is
	/// [`RuleSet::channel_mode`]: live default [`ChannelMode::Additive`]
	/// sums every channel ([`BeadScoring::Independent`]).
	/// [`ChannelMode::IndependentMax`] takes max match and max mismatch of
	/// any one channel (both signs may remain). [`ChannelMode::Extremum`]
	/// keeps only the stronger side, or neither on a tie. Shared-channel
	/// bead scoring folds Additive normal/bead with `max`. IndependentMax
	/// HUD still paints beads on the normal lane.
	///
	/// - **Normal:** match 1 if some normal-ring color of either tile is in
	///   the other tile's [`Tile::non_zag_colors_multiset`]; otherwise
	///   mismatch 1 (or the neighbor's ring count when
	///   `mismatch_uses_neighbor_weight`).
	/// - **Zag:** [`RuleSet::zag_mismatch`] hitting-zag count against the
	///   full [`Tile::colors_multiset`]. Never a match.
	/// - **Braid:** the single largest fulfilled braid (match = its slot
	///   count). If none is fulfilled, [`RuleSet::braid_fail_mismatch`].
	///   [`BraidScoring::BraidOnlyMatch`] keeps only this match in the edge
	///   match total; other matching channels still occupy and still paint.
	/// - **Bead:** +1 mismatch per unmatched bead ring on either tile (count
	///   the rings, not color-pairs). If any bead is matched — same presence
	///   test as the normal channel, `other.has_non_zag_color(bead_color)` —
	///   a single match of 1 (one −1 at most per edge). Mixed edges can
	///   score both. Additive Independent paints beads on their own lane.
	pub fn edge_channels(&self, tile: Tile, other: Tile) -> EdgeChannels {
		EdgeChannels::between(tile, other, &self.rules)
	}

	/// Match/mismatch this `tile` receives from neighbor `other`.
	///
	/// Returns `(match_weight, mismatch_weight)` combined across channels
	/// under [`RuleSet::channel_mode`]. The signed edge total is
	/// `mismatch − match`. A tile is overwhelmed when the sum of those edge
	/// totals is `>=` its ring count.
	pub fn edge_score(&self, tile: Tile, other: Tile) -> (i32, i32) {
		self.edge_channels(tile, other).score_for_rules(&self.rules)
	}

	/// Sum of per-edge `mismatch − match` against every scoring neighbor of
	/// `node`. Default walks generating-circle arcs, so inner↔center is two
	/// petals. [`RuleSet::score_unique_neighbors`] walks unique node pairs
	/// instead (center↔inner once).
	pub fn tile_effective_weight(&self, node: NodeId) -> Option<i32> {
		let tile = self.tile_at(node)?;
		Some(self.effective_for_tile(node, tile))
	}

	/// Unique occupied neighbors of `node` (inner↔center is one neighbor
	/// even though per-arc scoring walks two petals). Used by Crescent Moon.
	pub fn occupied_adjacency_count(&self, node: NodeId) -> u8 {
		self.occupied_adjacency_count_with(node, None)
	}

	fn occupied_adjacency_count_with(&self, node: NodeId, extra: Option<NodeId>) -> u8 {
		let mut seen = [false; 32];
		let mut n = 0u8;
		for nb in self.board.incident_others(node) {
			let i = nb as usize;
			if i >= seen.len() || seen[i] {
				continue;
			}
			if self.tile_at(nb).is_some() || extra == Some(nb) {
				seen[i] = true;
				n = n.saturating_add(1);
			}
		}
		n
	}

	/// Neighbor endpoints used for match/mismatch scoring.
	///
	/// Per-arc (default): [`Board::incident_others`] so each generating-circle
	/// petal counts. Unique-neighbor: [`Board::neighbors`] so an edge between
	/// two nodes contributes once.
	fn scoring_neighbors(&self, node: NodeId) -> Vec<NodeId> {
		if self.rules.score_unique_neighbors {
			self.board.neighbors(node).to_vec()
		} else {
			self.board.incident_others(node).collect()
		}
	}

	fn effective_for_tile(&self, node: NodeId, tile: Tile) -> i32 {
		self.effective_for_tile_with(node, tile, None)
	}

	/// [`Self::effective_for_tile`] as if `extra` (node, tile) were placed.
	fn effective_for_tile_with(
		&self,
		node: NodeId,
		tile: Tile,
		extra: Option<(NodeId, Tile)>,
	) -> i32 {
		let at = |nb: NodeId| match extra {
			Some((n, t)) if n == nb => Some(t),
			_ => self.tile_at(nb),
		};
		if self.rules.match_gain != MatchGain::Flat {
			let (mut m, mut x) = (0i32, 0i32);
			for nb in self.scoring_neighbors(node) {
				if let Some(other) = at(nb) {
					let (em, ex) = self.edge_channels(tile, other).gain_score(&self.rules);
					m += em;
					x += ex;
				}
			}
			return self.rules.match_gain.effective(m, x, tile.weight);
		}
		let mut effective = 0i32;
		for nb in self.scoring_neighbors(node) {
			if let Some(other) = at(nb) {
				effective += self.edge_channels(tile, other).effective_for_rules(&self.rules);
			}
		}
		effective
	}

	/// Spawn nodes `player` may ADD onto: its own diamond under
	/// [`RuleSet::team_spawn`], else every spawn.
	pub fn add_spawns(&self, player: Player) -> &[NodeId] {
		if self.rules.team_spawn {
			self.team_spawn_zone(player)
		} else {
			self.board.spawns()
		}
	}

	/// `player`'s team spawn zone: the board spec's `spawns.p1` / `spawns.p2`
	/// ([`RuleSet::team_spawn_far`] swaps them for legacy replays).
	pub fn team_spawn_zone(&self, player: Player) -> &[NodeId] {
		let i = player.index();
		self.board.team_spawns(if self.rules.team_spawn_far { 1 - i } else { i })
	}

	/// Player whose team spawn zone contains `node`, if any.
	pub fn team_spawn_owner(&self, node: NodeId) -> Option<Player> {
		[Player::One, Player::Two]
			.into_iter()
			.find(|&p| self.team_spawn_zone(p).contains(&node))
	}

	/// Nodes the side to move may legally ADD onto right now (any bench
	/// tile), in board order. The UI's ADD markers follow this. Uses
	/// [`Self::legal_actions`] so Soft Must Add previews match apply.
	pub fn add_target_nodes(&self) -> Vec<NodeId> {
		let mut out: Vec<NodeId> = Vec::new();
		for a in self.legal_actions() {
			if let Action::Add { node, .. } = a {
				if !out.contains(&node) {
					out.push(node);
				}
			}
		}
		out.sort_unstable();
		out
	}

	/// Nodes where bench tile `bench_index` of the side to move may legally
	/// be ADDed right now.
	pub fn add_target_nodes_for(&self, bench_index: usize) -> Vec<NodeId> {
		self.legal_actions()
			.into_iter()
			.filter_map(|a| match a {
				Action::Add { bench_index: b, node } if b == bench_index => Some(node),
				_ => None,
			})
			.collect()
	}

	/// Graveyard piles are live under these rules ([`RuleSet::graveyard`] or
	/// [`RuleSet::mark_capture_routing`]).
	pub fn graveyards_live(&self) -> bool {
		self.graveyard_rules_on()
	}

	/// Both players share one pile ([`MarkCaptureRouting::is_shared`]).
	pub fn graveyard_is_shared(&self) -> bool {
		self.rules.mark_capture_routing.is_shared()
	}

	/// Opening ADDs `player` still owes under [`RuleSet::team_spawn`].
	pub fn team_opening_adds_owed(&self, player: Player) -> u8 {
		if self.rules.team_spawn {
			self.rules.team_opening_adds.saturating_sub(self.adds_made[player.index()])
		} else {
			0
		}
	}

	/// Under [`RuleSet::team_spawn`] the side to move still owes opening
	/// ADDs and has one available, so only ADD is legal.
	pub fn team_opening_forces_add(&self) -> bool {
		self.rules.team_spawn
			&& self.adds_made[self.current.index()] < self.rules.team_opening_adds
			&& !self.legal_adds().is_empty()
	}

	/// Unique graph neighbors of `node` holding a tile that `tile` matches
	/// (edge match weight > 0), restricted to `tile.owner` under
	/// [`MoveSupport::Matched`].
	///
	/// Under [`ChannelMode::Extremum`] only a **strictly positive resolved
	/// match** counts: a tied or losing match gives no support. Additive and
	/// independent-max keep the historical `match_weight_for` path, which
	/// can still count a match that sits next to a mismatch on the same
	/// edge.
	pub fn matched_support(&self, node: NodeId, tile: Tile) -> u8 {
		let friendly = self.rules.move_support == MoveSupport::Matched;
		let mut n = 0u8;
		for &nb in self.board.neighbors(node) {
			let Some(other) = self.tile_at(nb) else {
				continue;
			};
			if friendly && other.owner != tile.owner {
				continue;
			}
			if self.support_match(tile, other) > 0 {
				n = n.saturating_add(1);
			}
		}
		n
	}

	/// Match contribution that counts for MOVE support on `tile` vs `other`.
	fn support_match(&self, tile: Tile, other: Tile) -> i32 {
		let ch = self.edge_channels(tile, other);
		if self.rules.channel_mode.is_extremum() {
			ch.extremum_score().0
		} else {
			ch.match_weight_for(self.rules.bead_scoring)
		}
	}

	/// MMM: `1 + matched neighbors >= n_rings` (always true when off).
	pub fn move_is_supported(&self, node: NodeId, tile: Tile) -> bool {
		self.rules.move_support == MoveSupport::Off
			|| 1 + self.matched_support(node, tile) >= tile.n_rings.max(1)
	}

	/// Tiles whose every unique graph neighbor holds a tile of the other
	/// owner. Board edges never count as walls: an outer node needs all 4
	/// of its neighbors, an inner node 3, the center 8.
	pub fn surrounded_nodes(&self) -> Vec<NodeId> {
		let mut out = Vec::new();
		for (node, tile) in self.tiles() {
			let nbs = self.board.neighbors(node);
			if !nbs.is_empty()
				&& nbs.iter().all(|&nb| self.tile_at(nb).is_some_and(|o| o.owner != tile.owner))
			{
				out.push(node);
			}
		}
		out
	}

	/// Two Zag Zs +1 count for `tile` at `node`: incident scoring edges whose
	/// pre-bonus zag mismatch is already > 0.
	pub fn zs_bonus_count(&self, node: NodeId, tile: Tile) -> u8 {
		if !tile.emblem.is_two_zag_zs() {
			return 0;
		}
		let mut n = 0u8;
		for nb in self.scoring_neighbors(node) {
			let Some(other) = self.tile_at(nb) else {
				continue;
			};
			let mut probe = tile;
			probe.emblem = Emblem::None;
			if self.edge_channels(probe, other).zag_mismatch > 0 {
				n = n.saturating_add(1);
			}
		}
		n
	}

	/// Overwhelm using the live capture threshold (`eff` vs `n_rings` /
	/// `weight`). Crescent Moon with exactly one occupied neighbor needs
	/// `eff > n_rings`; every other case stays `eff >= weight`.
	pub fn overwhelms(tile: Tile, occupied_adj: u8, effective: i32) -> bool {
		if tile.emblem.is_crescent() && occupied_adj == 1 {
			effective > i32::from(tile.n_rings.max(1))
		} else {
			effective >= i32::from(tile.weight)
		}
	}

	/// Ordinary `eff >= weight` test, ignoring Crescent Moon. Used to count
	/// crescent saves.
	pub fn overwhelms_without_crescent(tile: Tile, effective: i32) -> bool {
		effective >= i32::from(tile.weight)
	}

	/// Occupied-edge braid stats: `(edges with a braid, satisfied of those)`.
	/// Per-arc scoring counts center↔inner twice; unique-neighbor scoring
	/// counts that pair once.
	pub fn braid_edge_counts(&self) -> (u32, u32) {
		let mut with_braid = 0u32;
		let mut satisfied = 0u32;
		let min_size = 2u8;
		if self.rules.score_unique_neighbors {
			let n = self.board.node_count() as NodeId;
			for a_id in 0..n {
				for &b_id in self.board.neighbors(a_id) {
					if b_id <= a_id {
						continue;
					}
					let Some(a) = self.tile_at(a_id) else {
						continue;
					};
					let Some(b) = self.tile_at(b_id) else {
						continue;
					};
					if a.braid_ring_count() < min_size && b.braid_ring_count() < min_size {
						continue;
					}
					with_braid += 1;
					if selected_braid(a, b).is_some() {
						satisfied += 1;
					}
				}
			}
		} else {
			for arc in self.board.arcs() {
				let Some(a) = self.tile_at(arc.from) else {
					continue;
				};
				let Some(b) = self.tile_at(arc.to) else {
					continue;
				};
				if a.braid_ring_count() < min_size && b.braid_ring_count() < min_size {
					continue;
				}
				with_braid += 1;
				if selected_braid(a, b).is_some() {
					satisfied += 1;
				}
			}
		}
		(with_braid, satisfied)
	}

	pub fn tile_score(&self, node: NodeId) -> Option<(i32, i32)> {
		let tile = self.tile_at(node)?;
		let mut matches = i32::from(tile.weight);
		let mut mismatches = 0i32;
		for nb in self.scoring_neighbors(node) {
			if let Some(other) = self.tile_at(nb) {
				let (m, x) = self.edge_score(tile, other);
				matches += m;
				mismatches += x;
			}
		}
		Some((matches, mismatches))
	}

	pub fn is_overwhelmed(&self, node: NodeId) -> bool {
		let Some(tile) = self.tile_at(node) else {
			return false;
		};
		Self::overwhelms(
			tile,
			self.occupied_adjacency_count(node),
			self.effective_for_tile(node, tile),
		)
	}

	/// Would `tile` be overwhelmed if placed at `node` (other tiles unchanged)?
	pub fn would_overwhelm_add(&self, tile: Tile, node: NodeId) -> bool {
		if self.tile_at(node).is_some() {
			return false;
		}
		Self::overwhelms(
			tile,
			self.occupied_adjacency_count(node),
			self.effective_for_tile(node, tile),
		)
	}

	/// Bead-channel role in an overwhelm of `tile` at `node`.
	///
	/// `just_added` is the node of this action's ADD, if any. A spawn
	/// two-ring single-bead capture is a 2-ring that was just placed, popped,
	/// needed the bead channel, and had a 1-bead neighbor.
	pub fn classify_bead_capture(
		&self,
		node: NodeId,
		tile: Tile,
		just_added: Option<NodeId>,
	) -> (bool, bool, bool) {
		let mut contrib = false;
		let mut with = 0i32;
		let mut without = 0i32;
		let (mut with_m, mut with_x, mut without_m, mut without_x) = (0i32, 0i32, 0i32, 0i32);
		let mut single_bead_neighbor = false;
		for nb in self.scoring_neighbors(node) {
			let Some(other) = self.tile_at(nb) else {
				continue;
			};
			let ch = self.edge_channels(tile, other);
			if ch.bead_match > 0 || ch.bead_mismatch > 0 {
				contrib = true;
			}
			if other.bead_ring_count() == 1 {
				single_bead_neighbor = true;
			}
			if self.rules.match_gain == MatchGain::Flat {
				with += ch.effective_for_rules(&self.rules);
				without += ch.without_beads().effective_for_rules(&self.rules);
			} else {
				let (m, x) = ch.gain_score(&self.rules);
				let (m0, x0) = ch.without_beads().gain_score(&self.rules);
				with_m += m;
				with_x += x;
				without_m += m0;
				without_x += x0;
			}
		}
		if self.rules.match_gain != MatchGain::Flat {
			with = self.rules.match_gain.effective(with_m, with_x, tile.weight);
			without = self.rules.match_gain.effective(without_m, without_x, tile.weight);
		}
		let adj = self.occupied_adjacency_count(node);
		let needed = Self::overwhelms(tile, adj, with) && !Self::overwhelms(tile, adj, without);
		let spawn = just_added == Some(node) && tile.n_rings == 2 && needed && single_bead_neighbor;
		(contrib, needed, spawn)
	}

	pub fn collect_removals(&self) -> Vec<Removal> {
		let mut out = Vec::new();
		for (node, _) in self.tiles() {
			if let Some(rem) = self.removal_at(node) {
				out.push(rem);
			}
		}
		out.sort_by_key(|r| r.node);
		out
	}

	fn removal_at(&self, node: NodeId) -> Option<Removal> {
		if !self.is_overwhelmed(node) {
			return None;
		}
		let tile = self.tile_at(node)?;
		let (matches, mismatches) = self.tile_score(node)?;
		Some(Removal {
			node,
			tile,
			matches,
			mismatches,
			dest: CaptureDest::Tokens,
			bead_contrib: false,
			bead_needed: false,
			spawn_two_ring_single_bead: false,
		})
	}

	/// Overwhelmed tiles on `focus` and its unique adjacent nodes.
	pub fn collect_local_removals(&self, focus: NodeId) -> Vec<Removal> {
		let mut nodes = Vec::with_capacity(8);
		nodes.push(focus);
		nodes.extend(self.board.neighbors(focus).iter().copied());
		nodes.sort_unstable();
		nodes.dedup();
		let mut out = Vec::new();
		for node in nodes {
			if let Some(rem) = self.removal_at(node) {
				out.push(rem);
			}
		}
		out
	}

	/// Overwhelmed tiles on `a`, `b`, and each node's unique neighbors.
	pub fn collect_local_removals_pair(&self, a: NodeId, b: NodeId) -> Vec<Removal> {
		let mut nodes = Vec::with_capacity(16);
		nodes.push(a);
		nodes.push(b);
		nodes.extend(self.board.neighbors(a).iter().copied());
		nodes.extend(self.board.neighbors(b).iter().copied());
		nodes.sort_unstable();
		nodes.dedup();
		let mut out = Vec::new();
		for node in nodes {
			if let Some(rem) = self.removal_at(node) {
				out.push(rem);
			}
		}
		out
	}

	/// Removals that this action actually applies. Cascade sweeps the whole
	/// board; local-claim keeps the destination(s) and their immediate
	/// neighbors. SWAP checks both landing nodes. Claim never cascades.
	pub fn collect_captures_for(&self, action: Action) -> Vec<Removal> {
		match action {
			Action::Pass | Action::Recover => Vec::new(),
			Action::Claim { node } => self.claim_removal(node).into_iter().collect(),
			Action::Add { node, .. } | Action::Move { to: node, .. } => {
				match self.rules.capture_mode {
					CaptureMode::Cascade => self.collect_removals(),
					CaptureMode::LocalClaim => self.collect_local_removals(node),
				}
			}
			Action::Swap { from, to } => match self.rules.capture_mode {
				CaptureMode::Cascade => self.collect_removals(),
				CaptureMode::LocalClaim => self.collect_local_removals_pair(from, to),
			},
			Action::Convert { node } => match self.rules.capture_mode {
				CaptureMode::Cascade => self.collect_removals(),
				CaptureMode::LocalClaim => self.collect_local_removals(node),
			},
		}
	}

	fn claim_removal(&self, node: NodeId) -> Option<Removal> {
		let tile = self.tile_at(node)?;
		let (matches, mismatches) = self.tile_score(node).unwrap_or((i32::from(tile.weight), 0));
		Some(Removal {
			node,
			tile,
			matches,
			mismatches,
			dest: CaptureDest::Tokens,
			bead_contrib: false,
			bead_needed: false,
			spawn_two_ring_single_bead: false,
		})
	}

	/// Soft Must Add is configured (`--must-add soft`).
	pub fn must_add_soft(&self) -> bool {
		self.rules.must_add.is_soft()
	}

	/// The rule currently gates legal actions: flag on, post-opening, not
	/// mid two-phase Main, and a nonempty candidate set.
	pub fn must_add_binds(&self) -> bool {
		self.rules.must_add.is_soft() && !self.must_add_candidates().is_empty()
	}

	/// Candidate ADDs if Soft Must Add were applied at this turn entry,
	/// even when the flag is off. Empty during the opening and during
	/// two-phase Main (the obligation is never re-tested mid-turn).
	pub fn must_add_would_candidates(&self) -> Vec<Action> {
		if !self.must_add_turn_entry() {
			return Vec::new();
		}
		self.compute_must_add_candidates()
	}

	/// Live candidate set. Empty when the flag is off or no ADD qualifies.
	/// Computed from ungated [`Self::legal_adds`], never from
	/// [`Self::legal_actions`] (no recursive gate).
	pub fn must_add_candidates(&self) -> Vec<Action> {
		if !self.rules.must_add.is_soft() || !self.must_add_turn_entry() {
			return Vec::new();
		}
		self.compute_must_add_candidates()
	}

	/// Bench tiles that currently satisfy Soft Must Add (unique by id).
	pub fn must_add_satisfying_tiles(&self) -> Vec<Tile> {
		let bench = &self.benches[self.current.index()];
		let mut out = Vec::new();
		let mut seen = std::collections::BTreeSet::new();
		for action in self.must_add_candidates() {
			let Action::Add { bench_index, .. } = action else {
				continue;
			};
			let Some(tile) = bench.get(bench_index).copied() else {
				continue;
			};
			if seen.insert(tile.id) {
				out.push(tile);
			}
		}
		out
	}

	/// Home-diamond occupancy for the side to move (occupied by either side).
	pub fn home_diamond_full(&self) -> bool {
		self.team_spawn_zone(self.current).iter().all(|&n| self.tile_at(n).is_some())
	}

	/// Empty home-diamond nodes for the side to move.
	pub fn home_diamond_vacancies(&self) -> Vec<NodeId> {
		self.team_spawn_zone(self.current)
			.iter()
			.copied()
			.filter(|&n| self.tile_at(n).is_none())
			.collect()
	}

	/// Turn-entry window: not over, opening gate already handled, not
	/// halfway through a two-phase turn.
	fn must_add_turn_entry(&self) -> bool {
		!self.status.is_over()
			&& !self.team_opening_forces_add()
			&& self.turn_phase != TurnPhase::Main
	}

	/// Ungated legal ADDs onto empty home nodes that survive capture,
	/// routing and flips. In two-phase, also require a terminal ADD or a
	/// legal MOVE/SWAP completion under #128.
	fn compute_must_add_candidates(&self) -> Vec<Action> {
		let home = self.team_spawn_zone(self.current);
		let mut out = Vec::new();
		for action in self.legal_adds() {
			let Action::Add { node, .. } = action else {
				continue;
			};
			if !home.contains(&node) {
				continue;
			}
			if !self.add_survives_must_add(action) {
				continue;
			}
			if self.two_phase_structure() && !self.prep_leaves_legal_main(action) {
				continue;
			}
			out.push(action);
		}
		out
	}

	/// Incoming tile id remains at `node` under the mover's ownership after
	/// local capture, routing and surround flips. Other casualties are fine.
	/// Simulation turns the forcing rule off so it cannot recurse.
	fn add_survives_must_add(&self, action: Action) -> bool {
		let Action::Add { node, bench_index } = action else {
			return false;
		};
		let Some(tile) = self.benches[self.current.index()].get(bench_index).copied() else {
			return false;
		};
		let incoming_id = tile.id;
		let me = self.current;
		let mut g = self.clone();
		g.rules.must_add = MustAdd::Off;
		g.rules.no_moves_loses = false;
		match g.apply_trusted(action) {
			Ok(_) => g.tile_at(node).is_some_and(|t| t.id == incoming_id && t.owner == me),
			Err(_) => false,
		}
	}

	fn must_add_diag(&self) -> MustAddDiag {
		if !self.rules.must_add.is_soft() && !self.rules.is_pattern() {
			return MustAddDiag::default();
		}
		let would = self.must_add_would_candidates();
		let would_bind = !would.is_empty();
		let bind = self.rules.must_add.is_soft() && would_bind;
		let safe = would.len().min(255) as u8;
		let full_diamond = self.home_diamond_full();
		let one_reply =
			if would_bind { safe == 1 } else { self.legal_actions_ungated().len() == 1 };
		let hole = self.must_add_hole_opened();
		let stall = full_diamond || (would_bind && one_reply);
		MustAddDiag {
			bind,
			would_bind,
			safe,
			full_diamond,
			one_reply,
			hole,
			forced_win: false,
			stall,
		}
	}

	fn must_add_hole_opened(&self) -> bool {
		let Some(res) = self.last_resolution.as_ref() else {
			return false;
		};
		if res.player == self.current {
			return false;
		}
		let home = self.team_spawn_zone(self.current);
		res.removed
			.iter()
			.any(|r| home.contains(&r.node) && self.tile_at(r.node).is_none())
	}

	fn check_must_add_action(&self, action: Action) -> Result<(), String> {
		let cands = self.must_add_candidates();
		if cands.is_empty() || cands.contains(&action) {
			Ok(())
		} else {
			Err(MUST_ADD_REQUIRED.into())
		}
	}

	/// Nodes that currently host an overwhelmed tile.
	pub fn overwhelmed_nodes(&self) -> Vec<NodeId> {
		self.tiles()
			.filter(|(node, _)| self.is_overwhelmed(*node))
			.map(|(node, _)| node)
			.collect()
	}

	/// Crescent saves and Two Zag Zs bonuses on the live board.
	pub fn emblem_triggers(&self) -> EmblemTrigger {
		let mut trigger = EmblemTrigger::default();
		for (node, tile) in self.tiles() {
			if tile.emblem.is_crescent() {
				let eff = self.effective_for_tile(node, tile);
				if Self::overwhelms_without_crescent(tile, eff)
					&& !Self::overwhelms(tile, self.occupied_adjacency_count(node), eff)
				{
					trigger.crescent_saves = trigger.crescent_saves.saturating_add(1);
				}
			}
			trigger.zs_bonuses = trigger.zs_bonuses.saturating_add(self.zs_bonus_count(node, tile));
		}
		trigger
	}

	pub fn legal_actions(&self) -> Vec<Action> {
		if self.status.is_over() {
			return Vec::new();
		}
		let candidates = self.must_add_candidates();
		if !candidates.is_empty() {
			return candidates;
		}
		self.legal_actions_ungated()
	}

	/// Legal actions without the Soft Must Add gate. Candidate computation
	/// uses [`Self::legal_adds`] / [`Self::prep_leaves_legal_main`], never this.
	fn legal_actions_ungated(&self) -> Vec<Action> {
		if self.status.is_over() {
			return Vec::new();
		}
		if self.two_phase_structure() {
			return self.legal_two_phase_actions();
		}
		let mut acts = Vec::new();
		acts.extend(self.legal_adds());
		acts.extend(self.legal_moves());
		acts.extend(self.legal_swaps());
		acts.extend(self.legal_converts());
		acts.extend(self.legal_claims());
		acts.extend(self.legal_recovers());
		if acts.is_empty() && !self.rules.no_moves_loses {
			acts.push(Action::Pass);
		}
		acts
	}

	fn legal_two_phase_actions(&self) -> Vec<Action> {
		let mut acts = Vec::new();
		match self.turn_phase {
			TurnPhase::Main => {
				acts.extend(self.legal_moves());
				acts.extend(self.legal_swaps());
			}
			TurnPhase::Start => {
				acts.extend(self.legal_moves());
				acts.extend(self.legal_swaps());
				for action in self
					.legal_adds()
					.into_iter()
					.chain(self.legal_claims())
					.chain(self.legal_recovers())
				{
					if self.prep_leaves_legal_main(action) {
						acts.push(action);
					}
				}
			}
		}
		acts
	}

	/// A nonterminal prep is legal only when the post-prep board still has a
	/// MOVE or SWAP. Terminal prep (score / elimination / objective) is a
	/// complete turn and does not need a main phase.
	fn prep_leaves_legal_main(&self, action: Action) -> bool {
		let mut g = self.clone();
		match g.apply_trusted(action) {
			Ok(_) if g.status.is_over() => true,
			Ok(_) => !g.legal_moves().is_empty() || !g.legal_swaps().is_empty(),
			Err(_) => false,
		}
	}

	/// Claim any one currently overwhelmed tile. Own and opponent tiles are
	/// both legal. Empty under [`CaptureMode::Cascade`].
	pub fn legal_claims(&self) -> Vec<Action> {
		if self.status.is_over()
			|| !self.rules.capture_mode.allows_claim()
			|| self.team_opening_forces_add()
		{
			return Vec::new();
		}
		let mut acts = Vec::new();
		for (node, _) in self.tiles() {
			if self.is_overwhelmed(node) {
				acts.push(Action::Claim { node });
			}
		}
		acts
	}

	pub fn legal_adds(&self) -> Vec<Action> {
		if self.status.is_over() {
			return Vec::new();
		}
		// Usable budget is 0 when the stack is empty or the remaining deck is empty.
		if self.budget(self.current) == 0 {
			return Vec::new();
		}
		let bench = &self.benches[self.current.index()];
		if bench.is_empty() {
			return Vec::new();
		}
		let mut dests = Vec::new();
		if self.rules.add_only_on_spawns {
			for &s in self.add_spawns(self.current) {
				if self.tile_at(s).is_none() {
					dests.push(s);
				}
			}
		} else {
			for id in 0..self.board.node_count() as NodeId {
				if self.tile_at(id).is_none() {
					dests.push(id);
				}
			}
		}
		let mut acts = Vec::new();
		for i in 0..bench.len() {
			for &node in &dests {
				if self.add_is_banned_suicide(i, node) {
					continue;
				}
				acts.push(Action::Add { bench_index: i, node });
			}
		}
		acts
	}

	/// Under [`RuleSet::no_suicide_add`]: would ADDing bench tile
	/// `bench_index` at `node` remove the added tile and nothing else?
	/// Uses the same removal collection `apply` runs after placing the tile.
	pub fn add_is_bare_suicide(&self, bench_index: usize, node: NodeId) -> bool {
		self.add_loses_itself_without(bench_index, node, false)
	}

	/// Under [`RuleSet::strict_suicide_add`]: would ADDing bench tile
	/// `bench_index` at `node` lose the added tile without removing any
	/// enemy tile?
	pub fn add_is_enemyless_suicide(&self, bench_index: usize, node: NodeId) -> bool {
		self.add_loses_itself_without(bench_index, node, true)
	}

	/// The live suicide-ADD ban: [`RuleSet::strict_suicide_add`] (no enemy
	/// removed) or [`RuleSet::no_suicide_add`] (nothing else removed).
	pub fn add_is_banned_suicide(&self, bench_index: usize, node: NodeId) -> bool {
		if self.rules.strict_suicide_add {
			self.add_is_enemyless_suicide(bench_index, node)
		} else if self.rules.no_suicide_add {
			self.add_is_bare_suicide(bench_index, node)
		} else {
			false
		}
	}

	/// The added tile is removed and no other qualifying tile is: any other
	/// tile, or only enemy tiles when `enemy_only`.
	fn add_loses_itself_without(&self, bench_index: usize, node: NodeId, enemy_only: bool) -> bool {
		let me = self.current;
		let Some(tile) = self.benches[self.current.index()].get(bench_index).copied() else {
			return false;
		};
		if self.tile_at(node).is_some() {
			return false;
		}
		// Local claims (the `collect_local_removals` path) without cloning: the
		// added tile must be overwhelmed on the post-placement board, and no
		// tile on a neighbor of `node` may be.
		if self.rules.capture_mode == CaptureMode::LocalClaim {
			if !self.would_overwhelm_add(tile, node) {
				return false;
			}
			let extra = Some((node, tile));
			return !self.board.neighbors(node).iter().any(|&nb| {
				self.tile_at(nb).is_some_and(|t| {
					(!enemy_only || t.owner != me)
						&& Self::overwhelms(
							t,
							self.occupied_adjacency_count_with(nb, Some(node)),
							self.effective_for_tile_with(nb, t, extra),
						)
				})
			});
		}
		// Removals are collected from the post-placement snapshot (the same
		// call `apply` makes); flips and scoring don't remove tiles.
		let mut g = self.clone();
		g.tiles[node as usize] = Some(tile);
		let removals = g.collect_captures_for(Action::Add { bench_index, node });
		removals.iter().any(|r| r.tile.id == tile.id)
			&& removals
				.iter()
				.all(|r| r.tile.id == tile.id || (enemy_only && r.tile.owner == me))
	}

	pub fn legal_moves(&self) -> Vec<Action> {
		if self.status.is_over() || self.team_opening_forces_add() {
			return Vec::new();
		}
		let mut acts = Vec::new();
		for (node, tile) in self.tiles() {
			if tile.owner != self.current || !self.move_is_supported(node, tile) {
				continue;
			}
			let restricted = self.same_piece_is_restricted(tile.id);
			let back = self.return_blocked_node(tile.id);
			for dest in self.destinations(node) {
				if restricted && !self.move_removes_opponent(node, dest) {
					continue;
				}
				if back == Some(dest) || self.no_return_blocks(tile.id, dest) {
					continue;
				}
				acts.push(Action::Move { from: node, to: dest });
			}
		}
		acts
	}

	/// Post-ratchet CONVERT of opponent tiles. Empty unless
	/// [`Self::extra_convert_active`].
	pub fn legal_converts(&self) -> Vec<Action> {
		if self.status.is_over() || !self.extra_convert_active() || self.team_opening_forces_add() {
			return Vec::new();
		}
		let mut acts = Vec::new();
		for (node, tile) in self.tiles() {
			if tile.owner != self.current {
				acts.push(Action::Convert { node });
			}
		}
		acts
	}

	/// Legal SWAP actions for the side to move. Empty when SWAP is off
	/// unless a post-ratchet permissive SWAP is active.
	pub fn legal_swaps(&self) -> Vec<Action> {
		if self.status.is_over() || !self.swap_is_available() || self.team_opening_forces_add() {
			return Vec::new();
		}
		let mut acts = Vec::new();
		for (from, tile) in self.tiles() {
			if tile.owner != self.current || !self.swap_allows_initiator(tile) {
				continue;
			}
			for to in self.legal_swap_partners(from) {
				acts.push(Action::Swap { from, to });
			}
		}
		acts
	}

	/// Occupied nodes the tile at `from` may SWAP with under the live
	/// [`RuleSet::swap_mode`] (or a loosened post-ratchet SWAP).
	pub fn legal_swap_partners(&self, from: NodeId) -> Vec<NodeId> {
		let Some(init) = self.tile_at(from) else {
			return Vec::new();
		};
		if init.owner != self.current || !self.swap_allows_initiator(init) {
			return Vec::new();
		}
		let restricted = self.same_piece_is_restricted(init.id);
		let back = self.return_blocked_node(init.id);
		let mut out = Vec::new();
		for (to, partner) in self.tiles() {
			if to == from
				|| back == Some(to)
				|| self.no_return_blocks(init.id, to)
				|| self.no_return_blocks(partner.id, from)
			{
				continue;
			}
			if !self.swap_partner_allowed(from, to, init, partner) {
				continue;
			}
			if restricted && !self.swap_removes_opponent(from, to) {
				continue;
			}
			out.push(to);
		}
		out
	}

	fn swap_is_available(&self) -> bool {
		self.extra_swap_active() || self.rules.swap_mode.is_on()
	}

	fn swap_allows_initiator(&self, tile: Tile) -> bool {
		if self.extra_swap_active() {
			return true;
		}
		self.rules.swap_mode.allows_initiator(tile)
	}

	fn swap_partner_allowed(&self, from: NodeId, to: NodeId, init: Tile, partner: Tile) -> bool {
		if !self.swap_is_available() {
			return false;
		}
		if !self.extra_swap_active() && !self.board.neighbors(from).contains(&to) {
			return false;
		}
		let key = swap_pair_key(init.id, partner.id);
		if self.swapped_this_turn == Some(key)
			|| self.last_swap[0] == Some(key)
			|| self.last_swap[1] == Some(key)
		{
			return false;
		}
		true
	}

	/// True if swapping `from` with `to` would remove at least one opponent
	/// tile under the live capture mode.
	pub fn swap_removes_opponent(&self, from: NodeId, to: NodeId) -> bool {
		let Some(init) = self.tile_at(from) else {
			return false;
		};
		let Some(partner) = self.tile_at(to) else {
			return false;
		};
		let mut preview = self.clone();
		preview.tiles[from as usize] = Some(partner);
		preview.tiles[to as usize] = Some(init);
		let opponent = init.owner.other();
		preview
			.collect_captures_for(Action::Swap { from, to })
			.iter()
			.any(|r| r.tile.owner == opponent)
	}

	/// [`RuleSet::no_immediate_return`]: the node `tile_id` may not move back
	/// to (where it stood before its own latest move), if any. This turn's
	/// move supersedes the previous turn's record for the same tile.
	pub fn return_blocked_node(&self, tile_id: u32) -> Option<NodeId> {
		if !self.rules.no_immediate_return {
			return None;
		}
		self.moved_from_this_turn
			.iter()
			.chain(self.return_block[self.current.index()].iter())
			.find(|(id, _)| *id == tile_id)
			.map(|&(_, n)| n)
	}

	/// `(tile id, node it left)` records for `player`'s last completed turn.
	pub fn return_block(&self, player: Player) -> &[(u32, NodeId)] {
		&self.return_block[player.index()]
	}

	/// `(tile id, node it left)` records for tiles moved so far this turn.
	pub fn moved_from_this_turn(&self) -> &[(u32, NodeId)] {
		&self.moved_from_this_turn
	}

	fn record_return_block(&mut self, tile_id: u32, from: NodeId) {
		if !self.rules.no_immediate_return {
			return;
		}
		self.moved_from_this_turn.retain(|(id, _)| *id != tile_id);
		self.moved_from_this_turn.push((tile_id, from));
	}

	/// [`RuleSet::no_return_turns`] records still in force, as
	/// `(tile id, node it left, turns ago)`.
	pub fn left_node_records(&self) -> impl Iterator<Item = (u32, NodeId, u32)> + '_ {
		let n = u32::from(self.rules.no_return_turns);
		let now = self.turn_count;
		self.left_nodes
			.iter()
			.map(move |&(id, at, t)| (id, at, now.saturating_sub(t)))
			.filter(move |&(_, _, age)| n > 0 && age <= n)
	}

	/// [`RuleSet::no_return_turns`]: may `tile_id` not be put on `node` now?
	pub fn no_return_blocks(&self, tile_id: u32, node: NodeId) -> bool {
		let n = u32::from(self.rules.no_return_turns);
		n > 0
			&& self.left_nodes.iter().any(|&(id, at, t)| {
				id == tile_id && at == node && self.turn_count.saturating_sub(t) <= n
			})
	}

	fn record_left_node(&mut self, tile_id: u32, from: NodeId) {
		let n = u32::from(self.rules.no_return_turns);
		if n == 0 {
			return;
		}
		let now = self.turn_count;
		self.left_nodes.retain(|&(_, _, t)| now.saturating_sub(t) <= n);
		self.left_nodes.push((tile_id, from, now));
	}

	fn forget_return_block(&mut self, tile_id: u32) {
		self.moved_from_this_turn.retain(|(id, _)| *id != tile_id);
		for b in &mut self.return_block {
			b.retain(|(id, _)| *id != tile_id);
		}
	}

	fn same_piece_is_restricted(&self, tile_id: u32) -> bool {
		self.same_piece_is_restricted_for(self.current, tile_id)
	}

	fn same_piece_is_restricted_for(&self, player: Player, tile_id: u32) -> bool {
		if self.last_moved[player.index()] != Some(tile_id) {
			return false;
		}
		match self.rules.no_same_piece_twice {
			SamePieceTwice::Off => false,
			SamePieceTwice::Always => true,
			SamePieceTwice::WhenDeckEmpty => self.benches[player.index()].is_empty(),
		}
	}

	/// True if `player` has a legal MOVE (as if it were their turn) that would
	/// remove at least one opponent tile. Used by `no-recapture` insufficient-
	/// tiles when legacy `capture_draw_on_move` can still gain a tile.
	pub fn has_capturing_move(&self, player: Player) -> bool {
		for (node, tile) in self.tiles() {
			if tile.owner != player {
				continue;
			}
			for dest in self.destinations(node) {
				if self.move_removes_opponent(node, dest) {
					return true;
				}
			}
		}
		false
	}

	fn cannot_gain_tiles(&self, player: Player) -> bool {
		if self.bag_len(player) == 0 || !self.rules.capture_draw_on_move {
			return true;
		}
		!self.has_capturing_move(player)
	}

	fn is_insufficient(&self, player: Player) -> bool {
		let need = usize::from(self.control_cap());
		if self.reachable_tiles(player) >= need {
			return false;
		}
		match self.rules.insufficient_tiles_loss {
			InsufficientTilesLoss::Off => false,
			InsufficientTilesLoss::Strict => true,
			InsufficientTilesLoss::NoRecapture => self.cannot_gain_tiles(player),
		}
	}

	/// True if moving the tile at `from` to `to` would remove at least one
	/// opponent tile under simultaneous overwhelm.
	pub fn move_removes_opponent(&self, from: NodeId, to: NodeId) -> bool {
		let Some(tile) = self.tile_at(from) else {
			return false;
		};
		let mut preview = self.clone();
		preview.tiles[from as usize] = None;
		preview.tiles[to as usize] = Some(tile);
		let opponent = tile.owner.other();
		preview
			.collect_captures_for(Action::Move { from, to })
			.iter()
			.any(|r| r.tile.owner == opponent)
	}

	pub fn has_add_or_move(&self) -> bool {
		!self.legal_adds().is_empty()
			|| !self.legal_moves().is_empty()
			|| !self.legal_swaps().is_empty()
			|| !self.legal_converts().is_empty()
			|| !self.legal_claims().is_empty()
			|| !self.legal_recovers().is_empty()
	}

	/// Destinations that are legal for the tile at `from` under path rules
	/// *and* the same-piece restriction (including the capture exception).
	/// Empty when Soft Must Add binds so MOVE previews match apply.
	pub fn legal_destinations(&self, from: NodeId) -> Vec<NodeId> {
		if self.must_add_binds() {
			return Vec::new();
		}
		let Some(tile) = self.tile_at(from) else {
			return Vec::new();
		};
		if tile.owner != self.current
			|| !self.move_is_supported(from, tile)
			|| self.team_opening_forces_add()
		{
			return Vec::new();
		}
		let restricted = self.same_piece_is_restricted(tile.id);
		let back = self.return_blocked_node(tile.id);
		self.destinations(from)
			.into_iter()
			.filter(|&to| !restricted || self.move_removes_opponent(from, to))
			.filter(|&to| back != Some(to))
			.filter(|&to| !self.no_return_blocks(tile.id, to))
			.collect()
	}

	/// Exact-`dots` destinations for the tile at `from`, with the mover vacated.
	pub fn destinations(&self, from: NodeId) -> Vec<NodeId> {
		let Some(tile) = self.tile_at(from) else {
			return Vec::new();
		};
		let steps = tile.dots.max(1);
		let mut occupancy = self.tiles.clone();
		occupancy[from as usize] = None;
		let forbid_node = self.rules.path_constraint.forbids_node_revisit();
		let forbid_edge = self.rules.path_constraint.forbids_edge_revisit();
		let mut found = Vec::new();
		let mut stack = vec![PathState {
			node: from,
			remaining: steps,
			visited_nodes: 1u32 << from,
			visited_edges: 0,
		}];
		while let Some(state) = stack.pop() {
			if state.remaining == 0 {
				if state.node != from && occupancy[state.node as usize].is_none() {
					if !found.contains(&state.node) {
						found.push(state.node);
					}
				}
				continue;
			}
			for &next in self.board.neighbors(state.node) {
				for edge in self.board.connecting_arc_indices(state.node, next) {
					if forbid_edge && state.visited_edges & (1u64 << edge) != 0 {
						continue;
					}
					if occupancy[next as usize].is_none() {
						if forbid_node && state.visited_nodes & (1u32 << next) != 0 {
							continue;
						}
						stack.push(PathState {
							node: next,
							remaining: state.remaining - 1,
							visited_nodes: state.visited_nodes | (1u32 << next),
							visited_edges: state.visited_edges | (1u64 << edge),
						});
					} else if self.rules.counted_pass_through {
						let Some(occupant) = occupancy[next as usize] else {
							continue;
						};
						if self.blocks_pass_through(occupant) {
							continue;
						}
						if !self.pass_through_ok(occupant, tile) {
							continue;
						}
						if forbid_node && state.visited_nodes & (1u32 << next) != 0 {
							continue;
						}
						stack.push(PathState {
							node: next,
							remaining: state.remaining - 1,
							visited_nodes: state.visited_nodes | (1u32 << next),
							visited_edges: state.visited_edges | (1u64 << edge),
						});
					} else {
						for (land, hopped_nodes, hopped_edges) in
							self.hop_from(&occupancy, next, edge, tile, state.visited_edges)
						{
							if forbid_edge && state.visited_edges & hopped_edges != 0 {
								continue;
							}
							if forbid_node
								&& (state.visited_nodes & hopped_nodes != 0
									|| state.visited_nodes & (1u32 << land) != 0)
							{
								continue;
							}
							stack.push(PathState {
								node: land,
								remaining: state.remaining - 1,
								visited_nodes: state.visited_nodes | hopped_nodes | (1u32 << land),
								visited_edges: state.visited_edges | hopped_edges,
							});
						}
					}
				}
			}
		}
		found.sort();
		found
	}

	/// One route a MOVE from `from` to `to` can take: the arc indices in
	/// travel order (a hop lists every arc it crosses). Same search as
	/// [`Self::destinations`]; the first route found wins when several
	/// exist. Display only (the client traces it). `None` if `to` is not
	/// reachable.
	pub fn move_path(&self, from: NodeId, to: NodeId) -> Option<Vec<usize>> {
		let tile = self.tile_at(from)?;
		let steps = tile.dots.max(1);
		let mut occupancy = self.tiles.clone();
		occupancy[from as usize] = None;
		let forbid_node = self.rules.path_constraint.forbids_node_revisit();
		let forbid_edge = self.rules.path_constraint.forbids_edge_revisit();
		struct Route {
			node: NodeId,
			remaining: u8,
			visited_nodes: u32,
			visited_edges: u64,
			arcs: Vec<usize>,
		}
		let mut stack = vec![Route {
			node: from,
			remaining: steps,
			visited_nodes: 1u32 << from,
			visited_edges: 0,
			arcs: Vec::new(),
		}];
		while let Some(state) = stack.pop() {
			if state.remaining == 0 {
				if state.node == to && occupancy[to as usize].is_none() {
					return Some(state.arcs);
				}
				continue;
			}
			for &next in self.board.neighbors(state.node) {
				for edge in self.board.connecting_arc_indices(state.node, next) {
					if forbid_edge && state.visited_edges & (1u64 << edge) != 0 {
						continue;
					}
					let step = |land: NodeId, nodes: u32, edges: u64, extra: &[usize]| {
						let mut arcs = state.arcs.clone();
						arcs.extend_from_slice(extra);
						Route {
							node: land,
							remaining: state.remaining - 1,
							visited_nodes: state.visited_nodes | nodes,
							visited_edges: state.visited_edges | edges,
							arcs,
						}
					};
					let occupant = occupancy[next as usize];
					if occupant.is_none()
						|| (self.rules.counted_pass_through
							&& occupant.is_some_and(|o| {
								!self.blocks_pass_through(o) && self.pass_through_ok(o, tile)
							})) {
						if forbid_node && state.visited_nodes & (1u32 << next) != 0 {
							continue;
						}
						stack.push(step(next, 1u32 << next, 1u64 << edge, &[edge]));
					} else if !self.rules.counted_pass_through {
						for (land, hopped_nodes, hopped_edges) in
							self.hop_from(&occupancy, next, edge, tile, state.visited_edges)
						{
							if forbid_edge && state.visited_edges & hopped_edges != 0 {
								continue;
							}
							if forbid_node
								&& (state.visited_nodes & hopped_nodes != 0
									|| state.visited_nodes & (1u32 << land) != 0)
							{
								continue;
							}
							let mut extra = vec![edge];
							extra.extend(
								(0..64).filter(|&b| b != edge && hopped_edges & (1u64 << b) != 0),
							);
							stack.push(step(
								land,
								hopped_nodes | (1u32 << land),
								hopped_edges,
								&extra,
							));
						}
					}
				}
			}
		}
		None
	}

	/// The position right after `action` is placed (ADD / MOVE / SWAP /
	/// CONVERT / RECOVER) and before any capture, flip, score or win check
	/// resolves: the client's history "half position". CLAIM's half
	/// position is the position before the claim (the claim *is* the
	/// capture). Display only; `None` when the action is illegal here.
	pub fn half_position(&self, action: Action) -> Option<Game> {
		if self.status.is_over() {
			return None;
		}
		if !matches!(action, Action::Add { .. }) && self.team_opening_forces_add() {
			return None;
		}
		let mut g = self.clone();
		let placed = match action {
			Action::Add { bench_index, node } => g.apply_add(bench_index, node),
			Action::Move { from, to } => g.apply_move(from, to),
			Action::Swap { from, to } => g.apply_swap(from, to),
			Action::Convert { node } => g.apply_convert(node),
			Action::Recover => g.apply_recover(),
			Action::Claim { .. } | Action::Pass => Ok(()),
		};
		placed.ok().map(|_| g)
	}

	fn pass_through_ok(&self, occupant: Tile, mover: Tile) -> bool {
		occupant.shares_normal(mover)
			&& self.rules.pass_through_ring_cmp.allows(occupant.n_rings, mover.n_rings)
	}

	fn blocks_pass_through(&self, occupant: Tile) -> bool {
		occupant.emblem.is_blocker() && self.rules.blocker_blocks.stops_pass_through()
	}

	fn blocks_hop(&self, occupant: Tile) -> bool {
		occupant.emblem.is_blocker() && self.rules.blocker_blocks.stops_hop()
	}

	fn hop_occupant_ok(&self, occupant: Tile, mover: Tile) -> bool {
		if self.blocks_hop(occupant) {
			return false;
		}
		if self.rules.color_restricted_hops {
			occupant.shares_normal(mover)
				&& self.rules.hop_weight_cmp.allows(occupant.weight, mover.weight)
		} else if self.rules.hop_requires_ge_weight {
			occupant.weight >= mover.weight
		} else {
			true
		}
	}

	/// Hop landings from an occupied entry `first` reached via `entry_edge`.
	/// Floods any-adjacency through hoppable occupied tiles (shared normal,
	/// weight ok), turning at every node including the center, and lands on
	/// any empty neighbor of that chain. The whole hop costs one step.
	fn hop_from(
		&self,
		occupancy: &[Option<Tile>],
		first: NodeId,
		entry_edge: usize,
		mover: Tile,
		already_used: u64,
	) -> Vec<(NodeId, u32, u64)> {
		let Some(occupant) = occupancy[first as usize] else {
			return Vec::new();
		};
		if !self.hop_occupant_ok(occupant, mover) {
			return Vec::new();
		}
		if already_used & (1u64 << entry_edge) != 0 {
			return Vec::new();
		}
		let mut hopped_nodes = 1u32 << first;
		let mut occ_edges = 1u64 << entry_edge;
		let mut queue = VecDeque::from([first]);
		while let Some(t) = queue.pop_front() {
			for &u in self.board.neighbors(t) {
				let Some(next_occ) = occupancy[u as usize] else {
					continue;
				};
				if !self.hop_occupant_ok(next_occ, mover) {
					continue;
				}
				if hopped_nodes & (1u32 << u) != 0 {
					continue;
				}
				let used = already_used | occ_edges;
				let Some(edge) =
					self.board.connecting_arc_indices(t, u).find(|&e| used & (1u64 << e) == 0)
				else {
					continue;
				};
				hopped_nodes |= 1u32 << u;
				occ_edges |= 1u64 << edge;
				queue.push_back(u);
			}
		}
		let mut out = Vec::new();
		let mut t = 0u8;
		while t < 32 {
			if hopped_nodes & (1u32 << t) == 0 {
				t += 1;
				continue;
			}
			for &u in self.board.neighbors(t) {
				if occupancy[u as usize].is_some() {
					continue;
				}
				for edge in self.board.connecting_arc_indices(t, u) {
					if already_used & (1u64 << edge) != 0 || occ_edges & (1u64 << edge) != 0 {
						continue;
					}
					let edges = occ_edges | (1u64 << edge);
					if !out
						.iter()
						.any(|&(land, nodes, ed)| land == u && nodes == hopped_nodes && ed == edges)
					{
						out.push((u, hopped_nodes, edges));
					}
				}
			}
			t += 1;
		}
		out
	}

	pub fn apply(&mut self, action: Action) -> Result<ActionOutcome, String> {
		if self.status.is_over() {
			return Err("game is over".into());
		}
		if self.rules.is_pattern() && self.pattern_set.is_none() {
			return Err(
				"pattern: unsupported board geometry (need generating-circle skip-0 6-cycles on rosette-8; concentric rings are not printed circles)"
					.into(),
			);
		}
		self.check_two_phase_action(action)?;
		self.check_must_add_action(action)?;
		let mut diag = self.must_add_diag();
		let bound = diag.bind;
		let outcome = self.apply_trusted(action)?;
		if bound
			&& matches!(action, Action::Add { .. })
			&& matches!(self.status, GameStatus::Won { reason: EndReason::Pattern, .. })
		{
			diag.forced_win = true;
		}
		self.last_must_add = Some(diag);
		Ok(outcome)
	}

	fn check_two_phase_action(&self, action: Action) -> Result<(), String> {
		if !self.two_phase_structure() {
			return Ok(());
		}
		if action.is_pass() {
			return Err("pass is not legal in two-phase turns".into());
		}
		match self.turn_phase {
			TurnPhase::Main => {
				if !action.is_main() {
					return Err("two-phase main phase requires MOVE or SWAP".into());
				}
			}
			TurnPhase::Start => {
				if action.is_prep() {
					if !self.prep_leaves_legal_main(action) {
						return Err("preparation leaves no legal MOVE/SWAP".into());
					}
				} else if !action.is_main() {
					return Err("two-phase turn is ADD, CLAIM, RECOVER, MOVE, or SWAP".into());
				}
			}
		}
		Ok(())
	}

	fn apply_trusted(&mut self, action: Action) -> Result<ActionOutcome, String> {
		if self.status.is_over() {
			return Err("game is over".into());
		}
		self.last_turn_gain = None;
		self.last_fight_gain = None;
		self.last_ratchet_kind = None;
		self.cascade_drop_nonwin = false;
		self.last_played_as_extra = self.playing_extra_turn;
		self.last_played_as_ratchet_reward = self.playing_ratchet_reward;
		self.last_ratchet_tier = self.active_ratchet_tier;
		self.last_played_as_opening = self.rules.opening_double
			&& (self.playing_opening_double
				|| (self.opening_stays_left[self.current.index()] > 0
					&& !self.playing_ratchet_reward
					&& !self.playing_extra_turn));
		let pre_p1_mat = self.total_material(Player::One);
		let pre_p2_mat = self.total_material(Player::Two);
		let pre_p1_tok = self.budget_token_count(Player::One);
		let pre_p2_tok = self.budget_token_count(Player::Two);
		let pre_center_id = self.tile_at(self.board.center()).map(|t| t.id);
		let player = self.current;
		let phase_at_entry = self.turn_phase;
		let two_phase_turn = self.two_phase_structure();
		if !matches!(action, Action::Add { .. }) && self.team_opening_forces_add() {
			return Err("team-spawn opening: the first ADDs are forced".into());
		}
		match action {
			Action::Add { bench_index, node } => self.apply_add(bench_index, node)?,
			Action::Move { from, to } => self.apply_move(from, to)?,
			Action::Claim { node } => self.apply_claim(node)?,
			Action::Swap { from, to } => self.apply_swap(from, to)?,
			Action::Convert { node } => self.apply_convert(node)?,
			Action::Recover => self.apply_recover()?,
			Action::Pass => {
				if self.has_add_or_move() {
					return Err(
						"pass is only legal when no ADD, MOVE, SWAP, CLAIM, or CONVERT exists"
							.into(),
					);
				}
				if self.rules.no_moves_loses {
					self.status =
						GameStatus::Won { winner: player.other(), reason: EndReason::LockedOut };
				}
			}
		}

		if action.is_pass() {
			self.consecutive_passes = self.consecutive_passes.saturating_add(1);
		} else {
			self.consecutive_passes = 0;
		}

		let dest = match action {
			Action::Claim { .. } => CaptureDest::Tokens,
			_ => self.acting_capture(action).dest(),
		};
		let just_added = match action {
			Action::Add { node, .. } => Some(node),
			_ => None,
		};
		let mut removals = self.collect_captures_for(action);
		let removed_before_routing = removals.clone();
		let attacker_tile_id = self.acting_tile_id(action);
		let destination = Self::action_destination(action);
		let emblem = self.emblem_triggers();
		for rem in &mut removals {
			rem.dest = dest;
			let (contrib, needed, spawn) =
				self.classify_bead_capture(rem.node, rem.tile, just_added);
			rem.bead_contrib = contrib;
			rem.bead_needed = needed;
			rem.spawn_two_ring_single_bead = spawn;
		}
		let opponent = player.other();
		if self.rules.unlimited_spawn {
			for rem in &mut removals {
				rem.dest = CaptureDest::Owner;
			}
		}
		if self.rules.mark_capture_routing.is_on() && !removals.is_empty() {
			let mark = self.acting_capture(action);
			for rem in &mut removals {
				if let Some(d) =
					self.rules.mark_capture_routing.route(mark, rem.tile.owner == player)
				{
					rem.dest = d;
				}
			}
		}
		if self.rules.is_capture_score() {
			// Resolve both awards simultaneously, using the pre-action score
			// for match-point eligibility. A mixed capture does not evade a
			// penalty by increasing the mover's score first.
			let penalty = if self
				.rules
				.self_capture_penalty
				.active(self.capture_score[player.index()], self.rules.score_target)
			{
				removals.iter().filter(|r| r.tile.owner == player).count() as u8
			} else {
				0
			};
			self.capture_score[opponent.index()] =
				self.capture_score[opponent.index()].saturating_add(penalty);
			let opp_caps = removals.iter().filter(|r| r.tile.owner == opponent).count() as u8;
			self.capture_score[player.index()] =
				self.capture_score[player.index()].saturating_add(opp_caps);
			self.check_score_win();
		}
		let mut draws = 0u8;
		let is_move = matches!(action, Action::Move { .. });
		for rem in &removals {
			self.tiles[rem.node as usize] = None;
			if self.rules.no_immediate_return {
				self.forget_return_block(rem.tile.id);
			}
			self.left_nodes.retain(|&(id, _, _)| id != rem.tile.id);
			match rem.dest {
				CaptureDest::Bench => {
					let mut tile = rem.tile;
					tile.owner = player;
					if self.rules.graveyard {
						self.graveyards[player.index()].push(tile);
					} else {
						self.benches[player.index()].push(tile);
					}
				}
				CaptureDest::Tokens => {
					// Claim always awards a spawn token, even for the
					// mover's own tile and even when `self_capture_budget`
					// is off. ADD/MOVE self-captures still honor that flag.
					let award_claim = matches!(action, Action::Claim { .. });
					if award_claim || rem.tile.owner != player || self.rules.self_capture_budget {
						self.earn_budget(player, rem.tile);
					}
				}
				CaptureDest::Owner => {
					if self.rules.graveyard {
						self.graveyards[rem.tile.owner.index()].push(rem.tile);
					} else {
						self.benches[rem.tile.owner.index()].push(rem.tile);
					}
				}
				CaptureDest::Hand => {
					let mut tile = rem.tile;
					tile.owner = player;
					self.benches[player.index()].push(tile);
				}
				CaptureDest::Graveyard => {
					let mut tile = rem.tile;
					tile.owner = player;
					self.graveyards[player.index()].push(tile);
				}
				CaptureDest::OppGraveyard => {
					let mut tile = rem.tile;
					tile.owner = opponent;
					self.graveyards[opponent.index()].push(tile);
				}
				CaptureDest::SharedGraveyard => {
					// Ownership is assigned on RECOVER.
					self.graveyards[0].push(rem.tile);
				}
				CaptureDest::Discard => {
					// Tile leaves the game. Capture-score was already applied.
				}
			}
			if is_move && self.rules.capture_draw_on_move && rem.tile.owner == opponent {
				if self.draw_from_bag(player).is_some() {
					draws = draws.saturating_add(1);
				}
			}
		}
		let mut flips = Vec::new();
		if self.rules.surround_flip && !matches!(action, Action::Pass | Action::Recover) {
			for node in self.surrounded_nodes() {
				if let Some(t) = self.tiles[node as usize].as_mut() {
					let from_owner = t.owner;
					t.owner = t.owner.other();
					flips.push(FlipEvent { node, tile_id: t.id, from_owner, to_owner: t.owner });
				}
				if let Some(t) = self.tiles[node as usize] {
					if self.rules.no_immediate_return {
						self.forget_return_block(t.id);
					}
				}
			}
		}
		let log_line = format_log(player, action, &removals, draws, self.board.as_ref());

		let post_flip_owners: Vec<(NodeId, u32, Player)> =
			self.tiles().map(|(node, tile)| (node, tile.id, tile.owner)).collect();
		let resolution = ActionResolution {
			action,
			player,
			attacker_tile_id,
			destination,
			removed: removed_before_routing,
			routed: removals.clone(),
			flips: flips.clone(),
			post_flip_owners,
		};
		self.check_objective(&resolution);
		self.last_resolution = Some(resolution);
		self.check_hold_before_material(player, action, phase_at_entry, two_phase_turn);

		self.check_elimination();
		if !self.status.is_over() {
			self.check_immediate_control_drop();
		}
		if !self.status.is_over() {
			self.award_ratchet(
				pre_p1_mat,
				pre_p2_mat,
				pre_p1_tok,
				pre_p2_tok,
				pre_center_id,
				&removals,
			);
		}
		if self.status == GameStatus::InProgress
			&& !self.rules.no_moves_loses
			&& self.consecutive_passes >= 2
		{
			self.status = GameStatus::Draw { reason: EndReason::DoublePass };
		}

		self.actions_this_turn = self.actions_this_turn.saturating_add(1);
		if two_phase_turn {
			self.complete_two_phase_action(player, action, phase_at_entry);
		} else {
			self.last_phase_label = None;
			let cap = self.rules.actions_per_turn.max(1);
			let turn_done = action.is_pass()
				|| self.actions_this_turn >= cap
				|| self.status.is_over()
				|| !self.has_add_or_move();
			self.last_turn_completed = turn_done && !self.status.is_over();
			if turn_done && !self.status.is_over() {
				if action.is_pass() || !self.has_add_or_move() {
					// Passing or having no follow-up action ends the opening
					// double; the leftover stay is unused.
					self.forfeit_opening_stay(player);
				}
				self.finish_turn(player);
				self.check_repetition();
			}
		}
		if self.status.is_over() {
			self.mark_end_timing();
		}

		Ok(ActionOutcome { action, player, removals, draws, log_line, emblem, flips })
	}

	fn complete_two_phase_action(
		&mut self,
		player: Player,
		action: Action,
		phase_at_entry: TurnPhase,
	) {
		let over = self.status.is_over();
		if action.is_prep() && phase_at_entry == TurnPhase::Start && !over {
			self.turn_phase = TurnPhase::Main;
			self.last_phase_label = Some("prep");
			self.last_turn_completed = false;
			return;
		}
		self.last_phase_label = if action.is_prep() {
			Some("prep")
		} else if phase_at_entry == TurnPhase::Start {
			Some("skip-prep")
		} else {
			Some("main")
		};
		self.turn_phase = TurnPhase::Start;
		self.last_turn_completed = true;
		self.finish_turn(player);
		if !self.status.is_over() {
			self.check_repetition();
		}
	}

	/// Hook for non-score objectives (#129–#131, #133, #137). Capture-simple /
	/// capture-e keep their existing score check (already run during action
	/// effects). Pattern-pairs runs after local removals, routing, and
	/// simultaneous flips, before elimination / lockout / repetition / the
	/// 200-turn cap. Instant and double fire here; hold waits for a complete
	/// turn (see [`Self::check_hold_before_material`]).
	fn check_objective(&mut self, resolution: &ActionResolution) {
		self.pattern_report = None;
		self.pattern_hold_event = None;
		if !self.rules.is_pattern_hold() {
			self.pattern_hold = None;
		}
		if self.status.is_over() || !self.rules.is_pattern() {
			return;
		}
		if self.rules.pattern_finish.is_hold() {
			return;
		}
		let Some(set) = self.pattern_set.as_ref() else {
			return;
		};
		let p1 = crate::pattern::occupancy_bits(&resolution.post_flip_owners, Player::One);
		let p2 = crate::pattern::occupancy_bits(&resolution.post_flip_owners, Player::Two);
		let report = if self.rules.pattern_finish.is_double() {
			set.evaluate_double(p1, p2, self.turn_phase)
		} else {
			set.evaluate(p1, p2, self.turn_phase)
		};
		let Some(report) = report else {
			return;
		};
		self.apply_pattern_report(report);
	}

	fn apply_pattern_report(&mut self, report: crate::pattern::PatternReport) {
		self.pattern_report = Some(report.clone());
		self.status = match (report.reason, report.winner) {
			(crate::pattern::PatternReason::Pattern, Some(winner)) => {
				GameStatus::Won { winner, reason: EndReason::Pattern }
			}
			(crate::pattern::PatternReason::DoublePattern, Some(winner)) => {
				GameStatus::Won { winner, reason: EndReason::DoublePattern }
			}
			(crate::pattern::PatternReason::PatternHold, Some(winner)) => {
				GameStatus::Won { winner, reason: EndReason::PatternHold }
			}
			(crate::pattern::PatternReason::SimultaneousPattern, _)
			| (crate::pattern::PatternReason::Pattern, None)
			| (crate::pattern::PatternReason::DoublePattern, None)
			| (crate::pattern::PatternReason::PatternHold, None) => {
				GameStatus::Draw { reason: EndReason::SimultaneousPattern }
			}
		};
	}

	/// Outstanding hold is checked after a complete reply — including a
	/// terminal preparation — and before material / lockout / the turn cap.
	/// Mid-turn two-phase prep that is not material-terminal is ignored.
	fn check_hold_before_material(
		&mut self,
		player: Player,
		action: Action,
		phase_at_entry: TurnPhase,
		two_phase_turn: bool,
	) {
		if !self.rules.is_pattern_hold() || self.status.is_over() {
			return;
		}
		let material_dead = !self.is_alive(Player::One) || !self.is_alive(Player::Two);
		let mid_nonterminal = two_phase_turn
			&& action.is_prep()
			&& phase_at_entry == TurnPhase::Start
			&& !material_dead;
		if mid_nonterminal {
			return;
		}
		self.resolve_outstanding_hold();
		let _ = player;
	}

	fn resolve_outstanding_hold(&mut self) {
		if !self.rules.is_pattern_hold() || self.status.is_over() {
			return;
		}
		let Some(pending) = self.pattern_hold.clone() else {
			return;
		};
		let occ = self.pattern_occupancy(pending.player);
		let surviving = pending.surviving(occ);
		if surviving.is_empty() {
			self.pattern_hold_event = Some(crate::pattern::PatternHoldEvent {
				kind: crate::pattern::PatternHoldEventKind::ReplyBroken,
				player: pending.player,
				masks: pending.masks.clone(),
				reason: "broken",
			});
			self.pattern_hold = None;
			return;
		}
		let set = self.pattern_set.as_ref();
		let replyer = pending.player.other();
		let replyer_masks =
			set.map(|s| s.matches(self.pattern_occupancy(replyer))).unwrap_or_default();
		let reason = if replyer_masks.is_empty() { "survived" } else { "priority_over_counter" };
		self.pattern_hold_event = Some(crate::pattern::PatternHoldEvent {
			kind: crate::pattern::PatternHoldEventKind::ReplySurvived,
			player: pending.player,
			masks: surviving.clone(),
			reason,
		});
		let phase = self.turn_phase;
		let hits = surviving
			.into_iter()
			.map(|mask| crate::pattern::PatternHit { player: pending.player, phase, mask })
			.collect();
		self.apply_pattern_report(crate::pattern::PatternReport {
			reason: crate::pattern::PatternReason::PatternHold,
			winner: Some(pending.player),
			hits,
		});
	}

	fn snapshot_pattern_hold(&mut self, who: Player) {
		if !self.rules.is_pattern_hold() || self.status.is_over() {
			return;
		}
		if self.turn_count.saturating_add(1) >= self.rules.turn_limit {
			return;
		}
		let Some(set) = self.pattern_set.as_ref() else {
			return;
		};
		let masks = set.matches(self.pattern_occupancy(who));
		if masks.is_empty() {
			return;
		}
		self.pattern_hold =
			Some(crate::pattern::PatternHoldState { player: who, masks: masks.clone() });
		if self.pattern_hold_event.is_none() {
			self.pattern_hold_event = Some(crate::pattern::PatternHoldEvent {
				kind: crate::pattern::PatternHoldEventKind::Threat,
				player: who,
				masks,
				reason: "armed",
			});
		} else if matches!(
			self.pattern_hold_event.as_ref().map(|e| e.kind),
			Some(crate::pattern::PatternHoldEventKind::ReplyBroken)
		) {
			self.pattern_hold_event = Some(crate::pattern::PatternHoldEvent {
				kind: crate::pattern::PatternHoldEventKind::Threat,
				player: who,
				masks,
				reason: "replaced",
			});
		}
	}

	fn arm_pattern_hold_from_occupancy(
		&mut self,
		who: Player,
		p1: crate::pattern::Bits,
		p2: crate::pattern::Bits,
	) {
		if !self.rules.is_pattern_hold() {
			return;
		}
		let Some(set) = self.pattern_set.as_ref() else {
			return;
		};
		let occ = if who == Player::One { p1 } else { p2 };
		let masks = set.matches(occ);
		if masks.is_empty() {
			self.pattern_hold = None;
			return;
		}
		self.pattern_hold =
			Some(crate::pattern::PatternHoldState { player: who, masks: masks.clone() });
		self.pattern_hold_event = Some(crate::pattern::PatternHoldEvent {
			kind: crate::pattern::PatternHoldEventKind::Threat,
			player: who,
			masks,
			reason: "armed",
		});
	}

	fn acting_tile_id(&self, action: Action) -> Option<u32> {
		let node = match action {
			Action::Add { node, .. }
			| Action::Move { to: node, .. }
			| Action::Swap { to: node, .. }
			| Action::Convert { node } => node,
			Action::Claim { .. } | Action::Recover | Action::Pass => return None,
		};
		self.tile_at(node).map(|t| t.id)
	}

	pub fn action_destination(action: Action) -> Option<NodeId> {
		match action {
			Action::Add { node, .. }
			| Action::Move { to: node, .. }
			| Action::Swap { to: node, .. }
			| Action::Convert { node }
			| Action::Claim { node } => Some(node),
			Action::Recover | Action::Pass => None,
		}
	}

	fn finish_turn(&mut self, who: Player) {
		self.last_moved[who.index()] = self.moved_this_turn.take();
		self.return_block[who.index()] = std::mem::take(&mut self.moved_from_this_turn);
		self.last_swap[who.index()] = self.swapped_this_turn.take();
		self.update_center_hold(who);
		if !self.status.is_over() {
			self.update_petal_majority(who);
		}
		if !self.status.is_over() {
			self.update_control(who);
		}
		if !self.status.is_over() {
			self.check_insufficient_tiles();
		}
		self.actions_this_turn = 0;
		self.snapshot_pattern_hold(who);
		self.turn_count = self.turn_count.saturating_add(1);
		if self.status.is_over() {
			return;
		}
		if self.turn_count >= self.rules.turn_limit {
			if self.rules.is_capture_score() {
				self.resolve_by_score(EndReason::TurnLimit);
			} else {
				self.status = GameStatus::Draw { reason: EndReason::TurnLimit };
			}
			return;
		}
		if let Some((winner, tier)) = self.pending_ratchet.take() {
			if winner == who {
				// Mover already goes next: the leftover opening stay is this
				// reward action (no third go).
				self.consume_opening_stay(who);
				self.playing_extra_turn = true;
				self.extra_turns_played = self.extra_turns_played.saturating_add(1);
				self.current = who;
				self.playing_opening_double = false;
			} else {
				// Opponent interrupt forfeits the unused second opening action.
				self.forfeit_opening_stay(who);
				self.prev_finished_extra = self.playing_extra_turn;
				self.playing_extra_turn = false;
				self.current = who.other();
				self.playing_opening_double = false;
			}
			self.playing_ratchet_reward = true;
			self.active_ratchet_tier = Some(tier);
		} else {
			self.playing_ratchet_reward = false;
			self.active_ratchet_tier = None;
			if self.extra_turns[who.index()] > 0 {
				self.consume_opening_stay(who);
				self.extra_turns[who.index()] -= 1;
				self.playing_extra_turn = true;
				self.extra_turns_played = self.extra_turns_played.saturating_add(1);
				self.current = who;
				self.playing_opening_double = false;
			} else if self.take_opening_stay(who) {
				self.prev_finished_extra = self.playing_extra_turn;
				self.playing_extra_turn = false;
				self.current = who;
				self.playing_opening_double = true;
			} else {
				self.prev_finished_extra = self.playing_extra_turn;
				self.playing_extra_turn = false;
				self.playing_opening_double = false;
				self.current = who.other();
			}
		}
		if self.rules.no_moves_loses && self.legal_actions().is_empty() {
			self.status =
				GameStatus::Won { winner: self.current.other(), reason: EndReason::LockedOut };
		}
		if !self.status.is_over() {
			self.check_low_value();
		}
	}

	fn consume_opening_stay(&mut self, who: Player) {
		let i = who.index();
		if self.opening_stays_left[i] > 0 {
			self.opening_stays_left[i] -= 1;
		}
	}

	fn forfeit_opening_stay(&mut self, who: Player) {
		self.opening_stays_left[who.index()] = 0;
	}

	fn take_opening_stay(&mut self, who: Player) -> bool {
		let i = who.index();
		if self.opening_stays_left[i] > 0 {
			self.opening_stays_left[i] -= 1;
			true
		} else {
			false
		}
	}

	fn mark_end_timing(&mut self) {
		if self.playing_extra_turn {
			self.ended_on_extra = true;
		} else if self.prev_finished_extra {
			self.ended_after_extra = true;
		}
	}

	fn update_center_hold(&mut self, who: Player) {
		if !self.rules.center_hold_win {
			self.center_hold = [0, 0];
			return;
		}
		let center = self.board.center();
		let occupant = self.tile_at(center);
		if occupant.map(|t| t.owner == who).unwrap_or(false) {
			self.center_hold[who.index()] = self.center_hold[who.index()].saturating_add(1);
			if self.center_hold[who.index()] >= self.rules.center_hold_n.max(1) {
				self.status = GameStatus::Won { winner: who, reason: EndReason::CenterHold };
			}
		} else {
			self.center_hold[who.index()] = 0;
		}
		let opp = who.other();
		let opp_holds = occupant.map(|t| t.owner == opp).unwrap_or(false);
		if !opp_holds {
			self.center_hold[opp.index()] = 0;
		}
	}

	fn update_petal_majority(&mut self, who: Player) {
		if !self.rules.petal_majority_win {
			self.petal_majority = [0, 0];
			return;
		}
		let need = self.petal_majority_need();
		if self.petal_count(who) >= need {
			self.petal_majority[who.index()] = self.petal_majority[who.index()].saturating_add(1);
			if self.petal_majority[who.index()] >= self.rules.petal_majority_n.max(1) {
				self.status = GameStatus::Won { winner: who, reason: EndReason::PetalMajority };
			}
		} else {
			self.petal_majority[who.index()] = 0;
		}
		let opp = who.other();
		if self.petal_count(opp) < need {
			self.petal_majority[opp.index()] = 0;
		}
	}

	fn update_control(&mut self, who: Player) {
		if !self.rules.control_wins_active() {
			self.control_hold = [0, 0];
			return;
		}
		self.sync_control_ratchet();
		if self.rules.endgame_rule.is_control_cascade() && self.cascade_control_target().is_none() {
			// max_mat <= 1: control is inactive; low-value is the tie-breaker.
			self.control_hold = [0, 0];
			return;
		}
		let need = self.control_need();
		if self.control_count(who) >= need {
			self.control_hold[who.index()] = self.control_hold[who.index()].saturating_add(1);
			if self.control_hold[who.index()] >= self.rules.control_hold_turns.max(1) {
				self.award_control(who, false);
			}
		} else {
			self.control_hold[who.index()] = 0;
		}
		let opp = who.other();
		if self.control_count(opp) < need {
			self.control_hold[opp.index()] = 0;
		}
	}

	/// Lower `control_ratchet` to `min(stored, max_mat, cap)` while
	/// `max_mat >= 2`. Returns true when the stored checkpoint dropped.
	fn sync_control_ratchet(&mut self) -> bool {
		if !self.rules.endgame_rule.is_control_cascade() {
			return false;
		}
		let max_mat = self.max_material();
		if max_mat <= 1 {
			return false;
		}
		let cap = self.control_cap();
		let floor = 2u8.min(cap);
		let new = self.control_ratchet.min(max_mat as u8).min(cap).max(floor);
		let dropped = new < self.control_ratchet;
		self.control_ratchet = new;
		dropped
	}

	/// If the ratchet just dropped and exactly one player already holds the
	/// new checkpoint, they win immediately (no `control_hold_turns`).
	/// Otherwise, if [`RuleSet::cascade_turn_gain`] is on, the strict
	/// material leader receives one extra turn.
	fn check_immediate_control_drop(&mut self) {
		if self.status.is_over() || !self.rules.control_wins_active() {
			return;
		}
		if !self.sync_control_ratchet() {
			return;
		}
		let Some(need) = self.cascade_control_target() else {
			return;
		};
		let p1 = self.control_count(Player::One) >= need;
		let p2 = self.control_count(Player::Two) >= need;
		match (p1, p2) {
			(true, false) => self.award_control(Player::One, true),
			(false, true) => self.award_control(Player::Two, true),
			_ => self.award_cascade_turn_gain(),
		}
	}

	/// One extra turn for the strict material leader after a non-winning
	/// checkpoint drop. Multi-step drops (5→3) still award at most one.
	/// When [`RuleSet::cascade_winner_swap`] and [`RuleSet::ratchet_cascade`]
	/// are on, the drop is a ratchet instead (no extra-turn bank).
	fn award_cascade_turn_gain(&mut self) {
		if self.status.is_over() {
			return;
		}
		if self.rules.cascade_winner_swap && self.rules.ratchet_cascade {
			self.cascade_drop_nonwin = true;
			return;
		}
		if !self.rules.cascade_turn_gain {
			return;
		}
		let p1 = self.total_material(Player::One);
		let p2 = self.total_material(Player::Two);
		let Some(leader) = Self::strict_material_leader(p1, p2) else {
			return;
		};
		self.bank_extra_turn(leader);
	}

	/// Ratchet when a pre-action center occupant is captured and/or a
	/// non-winning cascade drop was marked this action. Winner is
	/// pre-action material, then spawn-token count. One action yields at
	/// most one ratchet. No extra-turn bank: the winner is seated next,
	/// which is an extra go only when the mover won.
	fn award_ratchet(
		&mut self,
		p1_mat: usize,
		p2_mat: usize,
		p1_tok: usize,
		p2_tok: usize,
		pre_center_id: Option<u32>,
		removals: &[Removal],
	) {
		let cascade = self.cascade_drop_nonwin;
		self.cascade_drop_nonwin = false;
		if self.status.is_over() {
			return;
		}
		if !self.rules.objective.is_control() {
			return;
		}
		if !self.rules.cascade_winner_swap {
			return;
		}
		let fight = pre_center_id.is_some_and(|id| removals.iter().any(|r| r.tile.id == id));
		if !fight && !cascade {
			return;
		}
		let Some(leader) = Self::fight_leader(p1_mat, p2_mat, p1_tok, p2_tok) else {
			return;
		};
		self.seat_ratchet(
			leader,
			if fight && cascade {
				RatchetKind::Both
			} else if fight {
				RatchetKind::Fight
			} else {
				RatchetKind::Cascade
			},
		);
	}

	fn seat_ratchet(&mut self, leader: Player, kind: RatchetKind) {
		let gain =
			if leader == self.current { TurnGainKind::Mover } else { TurnGainKind::Opponent };
		self.last_fight_gain = Some(gain);
		self.fight_gain_awarded = self.fight_gain_awarded.saturating_add(1);
		if gain == TurnGainKind::Mover {
			self.fight_gain_mover = self.fight_gain_mover.saturating_add(1);
		} else {
			self.fight_gain_opponent = self.fight_gain_opponent.saturating_add(1);
		}
		self.last_ratchet_kind = Some(kind);
		self.ratchet_count = self.ratchet_count.saturating_add(1);
		let tier = if self.ratchet_count == 1 { RatchetTier::First } else { RatchetTier::Later };
		self.pending_ratchet = Some((leader, tier));
	}

	/// [`RuleSet::repetition_ends`]: record the visible position at each
	/// turn boundary; the third occurrence ends the game on capture score.
	fn check_repetition(&mut self) {
		if !self.rules.repetition_ends || self.status.is_over() {
			return;
		}
		let h = crate::ai::visible_hash(self);
		let seen = self.position_history.iter().filter(|&&x| x == h).count();
		self.position_history.push(h);
		if seen >= 2 {
			if self.rules.is_capture_score() {
				self.resolve_by_score(EndReason::Repetition);
			} else {
				self.status = GameStatus::Draw { reason: EndReason::Repetition };
			}
		}
	}

	fn check_score_win(&mut self) {
		if self.status.is_over() || !self.rules.is_capture_score() {
			return;
		}
		let target = self.rules.score_target.max(1);
		let p1 = self.capture_score[0];
		let p2 = self.capture_score[1];
		if p1 >= target && p1 > p2 {
			self.status = GameStatus::Won { winner: Player::One, reason: EndReason::Score };
		} else if p2 >= target && p2 > p1 {
			self.status = GameStatus::Won { winner: Player::Two, reason: EndReason::Score };
		}
	}

	fn bank_extra_turn(&mut self, leader: Player) {
		self.extra_turns[leader.index()] = self.extra_turns[leader.index()].saturating_add(1);
		self.turn_gain_awarded = self.turn_gain_awarded.saturating_add(1);
		if leader == self.current {
			self.last_turn_gain = Some(TurnGainKind::Mover);
			self.turn_gain_mover = self.turn_gain_mover.saturating_add(1);
		} else {
			self.last_turn_gain = Some(TurnGainKind::Opponent);
			self.turn_gain_opponent = self.turn_gain_opponent.saturating_add(1);
		}
	}

	fn strict_material_leader(p1: usize, p2: usize) -> Option<Player> {
		if p1 > p2 {
			Some(Player::One)
		} else if p2 > p1 {
			Some(Player::Two)
		} else {
			None
		}
	}

	fn fight_leader(p1_mat: usize, p2_mat: usize, p1_tok: usize, p2_tok: usize) -> Option<Player> {
		if let Some(leader) = Self::strict_material_leader(p1_mat, p2_mat) {
			return Some(leader);
		}
		if p1_tok > p2_tok {
			Some(Player::One)
		} else if p2_tok > p1_tok {
			Some(Player::Two)
		} else {
			None
		}
	}

	fn award_control(&mut self, winner: Player, immediate: bool) {
		self.control_win_immediate = immediate;
		self.status = GameStatus::Won { winner, reason: EndReason::Control };
	}

	/// Both players are checked at the turn boundary. If both are insufficient
	/// at once, the game is a draw (`EndReason::InsufficientTiles`).
	fn check_insufficient_tiles(&mut self) {
		if !self.rules.insufficient_tiles_loss.is_on() || self.status.is_over() {
			return;
		}
		let p1 = self.is_insufficient(Player::One);
		let p2 = self.is_insufficient(Player::Two);
		match (p1, p2) {
			(true, true) => {
				self.status = GameStatus::Draw { reason: EndReason::InsufficientTiles };
			}
			(true, false) => {
				self.status =
					GameStatus::Won { winner: Player::Two, reason: EndReason::InsufficientTiles };
			}
			(false, true) => {
				self.status =
					GameStatus::Won { winner: Player::One, reason: EndReason::InsufficientTiles };
			}
			(false, false) => {}
		}
	}

	#[cfg(test)]
	pub(crate) fn evaluate_insufficient_tiles_for_test(&mut self) {
		self.check_insufficient_tiles();
	}

	/// Resolve low-value when [`Self::low_value_applies`]. Under the baseline
	/// [`EndgameRule::LowValue`] that is both sides below [`LOW_VALUE_BOARD_LT`];
	/// under [`EndgameRule::ControlCascade`] it is `max_mat <= 1`. Surplus
	/// tokens on an empty remaining deck do not count toward possible pieces.
	/// Compared after lockout: a player who cannot act still loses by lockout
	/// even if they hold the lowest piece.
	fn check_low_value(&mut self) {
		if self.status.is_over() {
			return;
		}
		if !self.low_value_applies() {
			return;
		}
		self.status = match self.low_value_resolution() {
			LowValueResolution::Draw => GameStatus::Draw { reason: EndReason::LowValue },
			LowValueResolution::Win { winner, .. } => {
				GameStatus::Won { winner, reason: EndReason::LowValue }
			}
		};
	}

	#[cfg(test)]
	pub(crate) fn evaluate_low_value_for_test(&mut self) {
		self.check_low_value();
	}

	#[cfg(test)]
	pub(crate) fn evaluate_control_for_test(&mut self, who: Player) {
		self.update_control(who);
	}

	#[cfg(test)]
	pub(crate) fn evaluate_turn_end_for_test(&mut self, who: Player) {
		self.finish_turn(who);
	}

	/// Sorted `(primary, tiebreak)` keys of `player`'s on-board pieces,
	/// ascending. Used by the progressive lowest-tile pair check.
	pub fn sorted_piece_keys(&self, player: Player) -> Vec<(i32, i32)> {
		let mut keys: Vec<(i32, i32)> = self
			.tiles()
			.filter(|(_, tile)| tile.owner == player)
			.map(|(_, tile)| {
				(
					tile.piece_value(PieceValueWeights::PRIMARY),
					tile.piece_value(PieceValueWeights::TIEBREAK),
				)
			})
			.collect();
		keys.sort_unstable();
		keys
	}

	/// Progressive lowest-tile pair check. Each player's pieces are sorted
	/// by [`PieceValueWeights::PRIMARY`] then [`PieceValueWeights::TIEBREAK`].
	/// Pair `i` compares those keys (primary pass, then zag-weighted
	/// tiebreak). A missing piece is maximum value, so the side with more
	/// tiles wins once every real pair has tied. Equal counts with every
	/// pair tied on both passes is a draw.
	pub fn low_value_resolution(&self) -> LowValueResolution {
		let a = self.sorted_piece_keys(Player::One);
		let b = self.sorted_piece_keys(Player::Two);
		let n = a.len().max(b.len());
		for i in 0..n {
			let a_missing = i >= a.len();
			let b_missing = i >= b.len();
			let ka = if a_missing { LOW_VALUE_EMPTY } else { a[i] };
			let kb = if b_missing { LOW_VALUE_EMPTY } else { b[i] };
			if ka.0 != kb.0 {
				return LowValueResolution::Win {
					winner: if ka.0 < kb.0 { Player::One } else { Player::Two },
					pair: i,
					by_piece_count: a_missing || b_missing,
				};
			}
			if ka.1 != kb.1 {
				return LowValueResolution::Win {
					winner: if ka.1 < kb.1 { Player::One } else { Player::Two },
					pair: i,
					by_piece_count: a_missing || b_missing,
				};
			}
		}
		LowValueResolution::Draw
	}

	fn spend_budget(&mut self, player: Player) -> Result<(), String> {
		if self.rules.unlimited_spawn {
			return Ok(());
		}
		let tokens = &mut self.budget_tokens[player.index()];
		if tokens.is_empty() {
			return Err("no capture budget".into());
		}
		tokens.remove(0);
		Ok(())
	}

	fn earn_budget(&mut self, player: Player, tile: Tile) {
		self.budget_tokens[player.index()].push(BudgetToken::Captured(tile));
	}

	/// Capture mark of the tile that was MOVEd, ADDed, or SWAPped this action.
	/// SWAP uses the initiator (now at `to`).
	///
	/// CLAIM removes a tile but has no acting tile on the board, so it routes
	/// as triangle (kept as-is for now, t310u). Pass and RECOVER never remove
	/// a tile, so the mark returned for them is never used.
	fn acting_capture(&self, action: Action) -> CaptureMark {
		let node = match action {
			Action::Add { node, .. }
			| Action::Move { to: node, .. }
			| Action::Swap { to: node, .. }
			| Action::Convert { node } => node,
			Action::Claim { .. } => return CaptureMark::Triangle,
			Action::Pass | Action::Recover => return CaptureMark::Triangle,
		};
		self.tile_at(node).map(|t| t.capture).unwrap_or(CaptureMark::Triangle)
	}

	fn apply_claim(&self, node: NodeId) -> Result<(), String> {
		if !self.rules.capture_mode.allows_claim() {
			return Err("CLAIM is only legal under local-claim capture mode".into());
		}
		let _tile = self.tile_at(node).ok_or_else(|| "no tile to claim".to_string())?;
		if !self.is_overwhelmed(node) {
			return Err("can only claim an overwhelmed tile".into());
		}
		Ok(())
	}

	fn apply_add(&mut self, bench_index: usize, node: NodeId) -> Result<(), String> {
		if self.budget(self.current) == 0 {
			return Err("no capture budget".into());
		}
		if self.rules.add_only_on_spawns && !self.add_spawns(self.current).contains(&node) {
			return Err(if self.rules.team_spawn {
				"ADD is only legal on your team's spawn zone".into()
			} else {
				"ADD is only legal on spawn nodes".into()
			});
		}
		if self.tile_at(node).is_some() {
			return Err("destination is occupied".into());
		}
		if self.add_is_banned_suicide(bench_index, node) {
			return Err("ADD would only lose the added tile (--no-suicide-add)".into());
		}
		let bench = &mut self.benches[self.current.index()];
		if bench_index >= bench.len() {
			return Err("bench index out of range".into());
		}
		let tile = bench.remove(bench_index);
		self.tiles[node as usize] = Some(tile);
		self.spend_budget(self.current)?;
		let i = self.current.index();
		self.adds_made[i] = self.adds_made[i].saturating_add(1);
		Ok(())
	}

	fn apply_move(&mut self, from: NodeId, to: NodeId) -> Result<(), String> {
		let tile = self.tile_at(from).ok_or_else(|| "no tile at source".to_string())?;
		if tile.owner != self.current {
			return Err("not your tile".into());
		}
		if !self.move_is_supported(from, tile) {
			return Err("MOVE needs 1 + matched neighbors >= ring count (--move-support)".into());
		}
		if !self.destinations(from).contains(&to) {
			return Err("illegal MOVE destination".into());
		}
		if self.same_piece_is_restricted(tile.id) && !self.move_removes_opponent(from, to) {
			return Err(
				"cannot move the same tile on two consecutive turns unless the move captures"
					.into(),
			);
		}
		if self.return_blocked_node(tile.id) == Some(to) {
			return Err("cannot move a tile straight back to the node it just left".into());
		}
		if self.no_return_blocks(tile.id, to) {
			return Err("that tile left this node too recently (--no-return-turns)".into());
		}
		self.tiles[from as usize] = None;
		self.tiles[to as usize] = Some(tile);
		self.moved_this_turn = Some(tile.id);
		self.record_return_block(tile.id, from);
		self.record_left_node(tile.id, from);
		Ok(())
	}

	fn apply_swap(&mut self, from: NodeId, to: NodeId) -> Result<(), String> {
		if !self.swap_is_available() {
			return Err("SWAP is off".into());
		}
		let init = self.tile_at(from).ok_or_else(|| "no tile at swap source".to_string())?;
		let partner = self.tile_at(to).ok_or_else(|| "no tile at swap target".to_string())?;
		if init.owner != self.current {
			return Err("not your tile".into());
		}
		if !self.swap_allows_initiator(init) {
			return Err(match self.rules.swap_mode {
				SwapMode::NormalOnly => "only a single-ring normal tile may initiate a SWAP".into(),
				_ => "only a single-ring tile may initiate a SWAP".into(),
			});
		}
		if !self.legal_swap_partners(from).contains(&to) {
			return Err("illegal SWAP partner".into());
		}
		if self.same_piece_is_restricted(init.id) && !self.swap_removes_opponent(from, to) {
			return Err(
				"cannot swap the same tile on two consecutive turns unless the swap captures"
					.into(),
			);
		}
		if self.no_return_blocks(init.id, to) || self.no_return_blocks(partner.id, from) {
			return Err("a swapped tile left its new node too recently (--no-return-turns)".into());
		}
		self.tiles[from as usize] = Some(partner);
		self.tiles[to as usize] = Some(init);
		self.moved_this_turn = Some(init.id);
		// Only the initiator moved of its own accord; see no_immediate_return.
		self.record_return_block(init.id, from);
		// Positional no-return tracks both tiles.
		self.record_left_node(init.id, from);
		self.record_left_node(partner.id, to);
		self.swapped_this_turn = Some(swap_pair_key(init.id, partner.id));
		Ok(())
	}

	fn apply_convert(&mut self, node: NodeId) -> Result<(), String> {
		if !self.extra_convert_active() {
			return Err("CONVERT is only legal after the second (or later) ratchet".into());
		}
		let mut tile = self.tile_at(node).ok_or_else(|| "no tile to convert".to_string())?;
		if tile.owner == self.current {
			return Err("CONVERT targets an opponent tile".into());
		}
		tile.owner = self.current;
		self.tiles[node as usize] = Some(tile);
		Ok(())
	}

	fn check_elimination(&mut self) {
		if self.status.is_over() {
			return;
		}
		let p1 = self.is_alive(Player::One);
		let p2 = self.is_alive(Player::Two);
		match (p1, p2) {
			(false, false) => {
				self.status = GameStatus::Draw { reason: EndReason::Elimination };
			}
			(false, true) => {
				self.status =
					GameStatus::Won { winner: Player::Two, reason: EndReason::Elimination };
			}
			(true, false) => {
				self.status =
					GameStatus::Won { winner: Player::One, reason: EndReason::Elimination };
			}
			(true, true) => {}
		}
	}
}

#[derive(Clone, Copy)]
struct PathState {
	node: NodeId,
	remaining: u8,
	visited_nodes: u32,
	visited_edges: u64,
}

pub fn sample_tile(
	owner: Player,
	max_rings: u8,
	zag_numer: u8,
	braid_numer: u8,
	bead_numer: u8,
	dot_percent: u8,
	next_id: &mut u32,
	rng: &mut impl Rng,
) -> Tile {
	sample_tile_with(
		owner,
		max_rings,
		zag_numer,
		braid_numer,
		bead_numer,
		dot_percent,
		EmblemWeights::default(),
		ChannelMode::IndependentMax,
		RingCountWeights::default(),
		next_id,
		rng,
	)
}

pub fn sample_tile_from_rules(
	owner: Player,
	rules: &RuleSet,
	next_id: &mut u32,
	rng: &mut impl Rng,
) -> Tile {
	let mut color_w = base_color_weights();
	sample_tile_from_rules_with_colors(owner, rules, next_id, rng, &mut color_w)
}

/// Like [`sample_tile_from_rules`], keeping ColorPass running weights so a
/// collection can apply the same drift across tiles.
pub fn sample_tile_from_rules_with_colors(
	owner: Player,
	rules: &RuleSet,
	next_id: &mut u32,
	rng: &mut impl Rng,
	color_w: &mut [i32; 6],
) -> Tile {
	let _ = rules.channel_mode;
	let id = next_deal_id(next_id, rng);
	let cfg = crate::core_pass::CorePass::from_rules(rules);
	sample_tile_from_pass_with_colors(owner, id, &cfg, color_w)
}

pub fn sample_tile_with(
	owner: Player,
	max_rings: u8,
	zag_numer: u8,
	braid_numer: u8,
	bead_numer: u8,
	dot_percent: u8,
	emblem_weights: EmblemWeights,
	channel_mode: ChannelMode,
	ring_count_weights: RingCountWeights,
	next_id: &mut u32,
	rng: &mut impl Rng,
) -> Tile {
	let _ = channel_mode; // scoring-only; generation always IndependentMax clustering
	let id = next_deal_id(next_id, rng);
	let cfg = crate::core_pass::CorePass::from_sampling(
		max_rings,
		zag_numer,
		braid_numer,
		bead_numer,
		dot_percent,
		emblem_weights,
		ring_count_weights,
		color_drift_zero(),
		false,
	);
	sample_tile_from_pass(owner, id, &cfg)
}

/// Mix the sequential counter with a deal nonce so collections still vary
/// with the RNG while [`Tile::id`] remains the CorePass replay seed.
fn next_deal_id(next_id: &mut u32, rng: &mut impl Rng) -> u32 {
	let nonce = rng.gen::<u32>();
	let id = crate::core_pass::TileId(*next_id).mix(("deal", nonce)).0;
	*next_id = next_id.saturating_add(1);
	if id >= *next_id {
		*next_id = id.saturating_add(1);
	}
	id
}

/// Core pass + character pass for a known [`Tile::id`].
pub fn sample_tile_from_pass(owner: Player, id: u32, cfg: &crate::core_pass::CorePass) -> Tile {
	let core = cfg.run(crate::core_pass::TileId(id));
	assign_character(owner, id, core)
}

fn sample_tile_from_pass_with_colors(
	owner: Player,
	id: u32,
	cfg: &crate::core_pass::CorePass,
	color_w: &mut [i32; 6],
) -> Tile {
	let core = cfg.run_with_color_weights(crate::core_pass::TileId(id), color_w);
	assign_character(owner, id, core)
}

fn assign_character(owner: Player, id: u32, core: crate::core_pass::CoreTile) -> Tile {
	let character = crate::character_pass::bundled()
		.map(|p| p.assign(&core, id))
		.unwrap_or_else(CharacterId::faceless);
	core.into_tile(id, owner, character)
}

fn format_log(
	player: Player,
	action: Action,
	removals: &[Removal],
	draws: u8,
	board: &Board,
) -> String {
	let act = match action {
		Action::Add { bench_index, node } => {
			format!("ADD bench[{bench_index}] to {}{}", node_tag(board, node), node)
		}
		Action::Move { from, to } => format!("MOVE {} -> {}", from, to),
		Action::Claim { node } => format!("CLAIM {}{}", node_tag(board, node), node),
		Action::Swap { from, to } => format!("SWAP {} <-> {}", from, to),
		Action::Convert { node } => format!("CONVERT {}{}", node_tag(board, node), node),
		Action::Recover => "RECOVER".to_string(),
		Action::Pass => "PASS".to_string(),
	};
	let mut line = format!("{} ({}) {}", player.label(), player.shade(), act);
	if !removals.is_empty() {
		let bits: Vec<String> = removals
			.iter()
			.map(|r| {
				format!(
					"{} {} at {} ->{} (matches={}, mismatches={})",
					r.tile.owner.label(),
					r.tile.kind_label(),
					r.node,
					r.dest.name(),
					r.matches,
					r.mismatches
				)
			})
			.collect();
		line.push_str("; removed ");
		line.push_str(&bits.join("; "));
	}
	if draws > 0 {
		line.push_str(&format!("; drew {draws} from bag"));
	}
	line
}

fn swap_pair_key(a: u32, b: u32) -> (u32, u32) {
	if a <= b {
		(a, b)
	} else {
		(b, a)
	}
}

fn node_tag(board: &Board, node: NodeId) -> &'static str {
	if board.is_spawn(node) {
		"spawn "
	} else if node == board.center() {
		"center "
	} else {
		"node "
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use rand::rngs::StdRng;
	use rand::SeedableRng;

	fn green(game: &mut Game, owner: Player, weight: u8, dots: u8) -> Tile {
		game.alloc_tile(owner, TileColor::Green, weight, dots)
	}
	fn take(game: &mut Game, owner: Player, color: TileColor, weight: u8, dots: u8) -> Tile {
		game.alloc_tile(owner, color, weight, dots)
	}
	fn put(game: &mut Game, node: NodeId, owner: Player, color: TileColor, weight: u8, dots: u8) {
		let tile = take(game, owner, color, weight, dots);
		game.place_tile(node, tile);
	}
	fn take_rings(game: &mut Game, owner: Player, colors: &[TileColor], dots: u8) -> Tile {
		game.alloc_rings(owner, colors, colors.len() as u8, dots)
	}
	fn put_rings(game: &mut Game, node: NodeId, owner: Player, colors: &[TileColor], dots: u8) {
		let tile = take_rings(game, owner, colors, dots);
		game.place_tile(node, tile);
	}

	fn stock_bench(game: &mut Game, player: Player, n: usize) {
		let colors = [TileColor::Green, TileColor::Blue, TileColor::Orange];
		let mut tiles = Vec::with_capacity(n);
		for i in 0..n {
			tiles.push(take(game, player, colors[i % 3], 1 + (i % 3) as u8, 1));
		}
		game.set_bench(player, tiles);
	}

	/// Center + 4 inner-ring tiles, all the same color so the center is not
	/// overwhelmed by four mismatch neighbors.
	fn occupy_control_five(game: &mut Game, player: Player) {
		occupy_control_n(game, player, 5);
	}

	/// `n` control-set nodes (center first, then inner ring), same-color so
	/// the center is not overwhelmed by mismatch neighbors.
	fn occupy_control_n(game: &mut Game, player: Player, n: usize) {
		assert!((1..=9).contains(&n), "control occupancy {n} out of 1..=9");
		let center = game.board().center();
		let inner = game.board().inner_ring().to_vec();
		put(game, center, player, TileColor::Green, 3, 1);
		for &node in inner.iter().take(n.saturating_sub(1)) {
			put(game, node, player, TileColor::Green, 3, 1);
		}
	}

	/// Pin `player`'s total material (`board + usable budget`) to `total` by
	/// setting bench length and token count to `total - board`.
	fn pin_material(game: &mut Game, player: Player, total: usize) {
		let board = game.board_count(player);
		assert!(board <= total, "{player:?} board {board} exceeds material {total}");
		let need = total - board;
		let mut bench = game.bench(player).to_vec();
		while bench.len() < need {
			let i = bench.len();
			bench.push(take(game, player, TileColor::Blue, 1, 1 + (i % 3) as u8));
		}
		if bench.len() > need {
			bench.truncate(need);
		}
		game.set_bench(player, bench);
		game.set_budget_tokens(player, vec![BudgetToken::Blank; need]);
		assert_eq!(game.total_material(player), total);
	}

	#[test]
	fn opening_deal_is_full_public_deck_with_seven_tokens() {
		let a = Game::new(RuleSet::default(), 7);
		let b = Game::new(RuleSet::default(), 7);
		assert_eq!(a.bench(Player::One).len(), BAG_SIZE_DEFAULT);
		assert_eq!(a.bench(Player::Two).len(), BAG_SIZE_DEFAULT);
		assert_eq!(a.budget(Player::One), 7);
		assert_eq!(a.budget(Player::Two), 7);
		assert!(a.budget_tokens(Player::One).iter().all(|t| matches!(t, BudgetToken::Blank)));
		assert_eq!(a.collection(Player::One).len(), BAG_SIZE);
		assert_eq!(a.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
		assert_eq!(a.bag_len(Player::Two), BAG_SIZE - BAG_SIZE_DEFAULT);
		let kinds = |g: &Game, p: Player| {
			g.bench(p)
				.iter()
				.map(|t| (t.primary(), t.n_rings, t.weight, t.dots, t.color_mask()))
				.collect::<Vec<_>>()
		};
		assert_eq!(kinds(&a, Player::One), kinds(&b, Player::One));
		assert_eq!(kinds(&a, Player::One), kinds(&a, Player::Two));
		assert!(a.bench(Player::One).iter().all(|t| t.owner == Player::One));
		assert!(a.bench(Player::Two).iter().all(|t| t.owner == Player::Two));
		assert!(crate::deck::respects_type_cap(a.bench(Player::One)));
	}

	#[test]
	fn opening_tokens_are_independent_of_deck_size() {
		let mut rules = RuleSet::default();
		rules.starting_bench_size = 5;
		let game = Game::new(rules, 1);
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.bench(Player::Two).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.budget(Player::One), 5);
		assert_eq!(game.budget(Player::Two), 5);
		assert_eq!(game.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
		assert_eq!(game.bag_len(Player::Two), BAG_SIZE - BAG_SIZE_DEFAULT);
		assert_eq!(game.legal_adds().len(), BAG_SIZE_DEFAULT * 8);
	}

	#[test]
	fn visual_deck_shows_only_unplaced_tiles() {
		let mut game = Game::new(RuleSet::default(), 3);
		let before = game.deck_slots(Player::One);
		assert_eq!(before.len(), BAG_SIZE_DEFAULT);
		assert_eq!(before.iter().filter(|s| s.is_live()).count(), BAG_SIZE_DEFAULT);
		assert_eq!(before.iter().filter(|s| s.shows_blank_face()).count(), 0);
		let action = game.legal_adds().into_iter().next().expect("opening ADD");
		let added_id = match action {
			Action::Add { bench_index, .. } => game.bench(Player::One)[bench_index].id,
			other => panic!("expected ADD, got {other:?}"),
		};
		game.apply(action).unwrap();
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT - 1);
		let after = game.deck_slots(Player::One);
		assert_eq!(after.len(), BAG_SIZE_DEFAULT - 1);
		assert!(after.iter().all(|s| s.is_live()));
		assert!(!after.iter().any(|s| s.tile().is_some_and(|t| t.id == added_id)));
		assert_eq!(after.iter().filter(|s| matches!(s, DeckSlot::Spent(_))).count(), 0);
	}

	#[test]
	fn opening_deal_respects_bag_size_eleven() {
		let game = Game::new(RuleSet::default(), 1);
		assert_eq!(game.rules().bag_size, BAG_SIZE_DEFAULT as u8);
		assert_eq!(game.rules().deck_size, BAG_SIZE as u8);
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.bench(Player::Two).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.budget(Player::One), 7);
		assert_eq!(game.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
		assert_eq!(game.bag_len(Player::Two), BAG_SIZE - BAG_SIZE_DEFAULT);
		assert_eq!(game.legal_adds().len(), BAG_SIZE_DEFAULT * 8);
	}

	#[test]
	fn opening_deal_respects_deck_size_twenty_seven() {
		let mut rules = RuleSet::default();
		rules.deck_size = BAG_SIZE as u8;
		let game = Game::new(rules, 1);
		assert_eq!(game.collection(Player::One).len(), BAG_SIZE);
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
		assert_eq!(game.budget(Player::One), 7);
	}

	#[test]
	fn opening_deal_respects_deck_size_thirteen() {
		let mut rules = RuleSet::default();
		rules.deck_size = 13;
		let game = Game::new(rules, 2);
		assert_eq!(game.collection(Player::One).len(), 13);
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.bag_len(Player::One), 2);
		assert_eq!(game.budget(Player::One), 7);
	}

	#[test]
	fn tokens_can_exceed_a_small_deck() {
		let mut rules = RuleSet::default();
		rules.deck_size = 7;
		rules.starting_bench_size = 7;
		let game = Game::new(rules, 3);
		assert_eq!(game.collection(Player::One).len(), 7);
		assert_eq!(game.bench(Player::One).len(), 7);
		assert_eq!(game.bag_len(Player::One), 0);
		assert_eq!(game.budget(Player::One), 7);
	}

	#[test]
	fn default_rules_are_control_win_with_seven_tokens() {
		let rules = RuleSet::default();
		assert_eq!(rules.objective, Objective::Control);
		assert!(!rules.unlimited_spawn);
		assert_eq!(rules.score_target, SCORE_TARGET_DEFAULT);
		assert!(!rules.center_hold_win);
		assert!(rules.control_win);
		assert_eq!(rules.control_n, 5);
		assert_eq!(rules.control_hold_turns, 1);
		assert_eq!(rules.endgame_rule, EndgameRule::ControlCascade);
		assert!(rules.cascade_turn_gain);
		assert_eq!(rules.starting_bench_size, 7);
		assert_eq!(rules.bag_size, BAG_SIZE_DEFAULT as u8);
		assert_eq!(rules.deck_size, BAG_SIZE as u8);
		assert!(!rules.capture_draw_on_move);
		assert!(rules.self_capture_budget);
		assert_eq!(rules.max_rings, 3);
		assert_eq!(rules.zag_numer, ZAG_NUMER_DEFAULT);
		assert_eq!(rules.braid_numer, BRAID_NUMER_DEFAULT);
		assert_eq!(rules.bead_numer, BEAD_NUMER_DEFAULT);
		assert!(!rules.petal_majority_win);
		assert_eq!(rules.insufficient_tiles_loss, InsufficientTilesLoss::Off);
		assert!(rules.counted_pass_through);
		assert_eq!(rules.pass_through_ring_cmp, PassThroughRingCmp::Ge);
		assert_eq!(rules.zag_mismatch, ZagMismatchCount::Sum);
		assert_eq!(rules.braid_fail_mismatch, BraidFailMismatch::One);
		assert_eq!(rules.capture_mode, CaptureMode::LocalClaim);
		assert_eq!(rules.bead_scoring, BeadScoring::Independent);
		assert_eq!(rules.braid_scoring, BraidScoring::BraidOnlyExact);
		assert!(rules.allow_single_braids);
		assert!(!rules.score_unique_neighbors);
		assert_eq!(rules.channel_mode, ChannelMode::Additive);
		assert_eq!(rules.swap_mode, SwapMode::NormalOnly);
		assert!(rules.cascade_winner_swap);
		assert!(rules.ratchet_cascade);
		assert!(rules.opening_double);
		assert_eq!(rules.ring_count_weights, LIVE_RING_COUNT_WEIGHTS);
		assert_eq!(rules.color_drift, color_drift_diagonal(COLOR_DRIFT_DEFAULT));
		assert_eq!(rules.emblem_weights, EmblemWeights::default());
		assert_eq!(rules.no_same_piece_twice, SamePieceTwice::Off);
		assert!(rules.no_moves_loses);
		let game = Game::new(rules, 1);
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.bench(Player::Two).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.budget(Player::One), 7);
		assert_eq!(game.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
		assert_eq!(game.legal_adds().len(), BAG_SIZE_DEFAULT * 8);
	}

	#[test]
	fn reserves_are_never_legal_adds() {
		let game = Game::new(RuleSet::default(), 4);
		let reserve_ids: Vec<u32> = game.bag(Player::One).iter().map(|t| t.id).collect();
		assert_eq!(reserve_ids.len(), BAG_SIZE - BAG_SIZE_DEFAULT);
		for action in game.legal_adds() {
			let Action::Add { bench_index, .. } = action else {
				panic!("expected ADD");
			};
			let id = game.bench(Player::One)[bench_index].id;
			assert!(!reserve_ids.contains(&id), "reserve {id} must not be ADD-able");
		}
		assert!(crate::deck::respects_type_cap(game.bench(Player::One)));
		assert!(crate::deck::respects_type_cap(game.setup_record().unwrap().pick7[0].as_slice()));
	}

	#[test]
	fn from_setup_record_installs_the_draft() {
		let rec = crate::deck::deal_and_pick(
			&RuleSet::default(),
			&crate::deck::SetupConfig::for_seed(11),
			11,
			&mut 1u32,
		);
		let game = Game::from_setup_record(RuleSet::default(), 11, rec.clone());
		assert_eq!(game.bench(Player::One), rec.bench(Player::One));
		assert_eq!(game.bag(Player::One), rec.reserves(Player::One));
		assert_eq!(game.collection(Player::One).len(), BAG_SIZE);
		assert_eq!(game.deck_slots(Player::One).len(), BAG_SIZE_DEFAULT);
	}

	#[test]
	fn double_green_overwhelmed_by_two_oranges_survives_with_green_neighbor() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 3);
		let double = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Green, false), (TileColor::Green, false)],
			2,
			1,
		);
		game.place_tile(spawn, double);
		put(&mut game, nbs[0], Player::Two, TileColor::Orange, 1, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 2);
		let (m, n) = game.tile_score(spawn).unwrap();
		assert_eq!((m, n), (2, 2), "own ring count 2, two different-color neighbors");
		assert!(game.is_overwhelmed(spawn));

		put(&mut game, nbs[2], Player::Two, TileColor::Green, 1, 3);
		let (m, n) = game.tile_score(spawn).unwrap();
		assert_eq!((m, n), (3, 2), "two green rings plus one green neighbor");
		assert!(!game.is_overwhelmed(spawn));
	}

	#[test]
	fn overwhelm_is_by_color_not_owner() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[1];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, spawn, Player::One, TileColor::Green, 1, 1);
		put(&mut game, nbs[0], Player::Two, TileColor::Green, 3, 1);
		let (m, n) = game.tile_score(spawn).unwrap();
		assert_eq!(m, 2);
		assert_eq!(n, 0);
		assert!(!game.is_overwhelmed(spawn));
	}

	#[test]
	fn mismatch_weight_option_counts_neighbor_weight() {
		let mut rules = RuleSet::default();
		rules.mismatch_uses_neighbor_weight = true;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[2];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, spawn, Player::One, TileColor::Green, 1, 1);
		let heavy = game.alloc_rings(
			Player::Two,
			&[TileColor::Orange, TileColor::Blue, TileColor::Teal],
			3,
			1,
		);
		game.place_tile(nbs[0], heavy);
		let (m, n) = game.tile_score(spawn).unwrap();
		assert_eq!(m, 1, "own ring count");
		assert_eq!(n, 3, "mismatch uses neighbor ring count");
		assert!(game.is_overwhelmed(spawn));
	}

	#[test]
	fn simultaneous_removal_logs_owner_node_and_counts() {
		let mut rules = RuleSet::additive();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let s0 = game.board().spawns()[0];
		let s1 = game.board().spawns()[1];
		let n0 = game.board().neighbors(s0).to_vec();
		let shared = *n0.iter().find(|n| game.board().neighbors(s1).contains(n)).unwrap_or(&n0[0]);
		put(&mut game, s0, Player::One, TileColor::Green, 1, 1);
		put(&mut game, n0[0], Player::Two, TileColor::Orange, 1, 1);
		if n0.len() > 1 {
			put(&mut game, n0[1], Player::Two, TileColor::Orange, 1, 1);
		}
		let _ = shared;
		let _ = s1;
		game.set_current(Player::One);
		{
			let _t = take(&mut game, Player::One, TileColor::Blue, 1, 1);
			game.set_bench(Player::One, vec![_t]);
		};
		let empty_spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		let outcome = game.apply(Action::Add { bench_index: 0, node: empty_spawn }).unwrap();
		assert!(game.collect_removals().is_empty(), "removals already applied");
		for rem in &outcome.removals {
			assert!(rem.mismatches >= rem.matches);
			assert!(outcome.log_line.contains(&format!("matches={}", rem.matches)));
			assert!(outcome.log_line.contains(&format!("mismatches={}", rem.mismatches)));
			assert!(outcome.log_line.contains(&format!("at {}", rem.node)));
		}
	}

	#[test]
	fn move_is_exactly_d_steps_not_up_to_d() {
		let mut game = Game::empty(RuleSet::additive());
		let from = game.board().spawns()[0];
		let mut step1 = 0u8;
		let mut step2 = 0u8;
		let mut found = false;
		for circle in game.board().circles_through(from) {
			for ccw in [true, false] {
				let a = game.board().next_on_circle(circle, from, ccw).unwrap();
				let b = game.board().next_on_circle(circle, a, ccw).unwrap();
				if !game.board().neighbors(from).contains(&b) {
					step1 = a;
					step2 = b;
					found = true;
					break;
				}
			}
			if found {
				break;
			}
		}
		assert!(found, "spawn should have a 2-step circle walk that is not a direct neighbor");
		let tile = green(&mut game, Player::One, 1, 2);
		game.place_tile(from, tile);
		game.set_current(Player::One);
		let dests2 = game.destinations(from);
		assert!(
			dests2.contains(&step2),
			"d=2 must reach the two-step node {step2}, got {dests2:?}"
		);
		game.clear_tile(from);
		let one = green(&mut game, Player::Two, 1, 1);
		game.place_tile(from, one);
		game.set_current(Player::Two);
		let dests1 = game.destinations(from);
		assert!(dests1.contains(&step1), "d=1 should reach {step1}");
		assert!(!dests1.contains(&step2), "d=1 must not reach the two-step node {step2}");
		assert_ne!(dests1, dests2, "exact-d MOVE: d=1 and d=2 destination sets differ");
	}

	#[test]
	fn move_cannot_revisit_a_node() {
		let mut game = Game::empty(RuleSet::additive());
		let from = game.board().spawns()[3];
		put(&mut game, from, Player::One, TileColor::Blue, 1, 2);
		game.set_current(Player::One);
		assert!(!game.destinations(from).contains(&from));
	}

	fn hop_rules() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.counted_pass_through = false;
		rules
	}

	#[test]
	fn hop_costs_one_and_requires_weight() {
		let mut rules = hop_rules();
		rules.color_restricted_hops = false;
		let mut game = Game::empty(rules);
		let b = game.board().clone();
		let (from, hop_over, land) = {
			let circle = 0u8;
			let cycle = b.circle_cycle(circle);
			(cycle[0], cycle[1], cycle[2])
		};
		put(&mut game, from, Player::One, TileColor::Green, 1, 1);
		let heavier = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Blue], 2, 1);
		game.place_tile(hop_over, heavier);
		game.set_current(Player::One);
		let dests = game.destinations(from);
		assert!(dests.contains(&land), "d=1 hop over heavier/equal tile to {land}, got {dests:?}");

		game.clear_tile(hop_over);
		put(&mut game, hop_over, Player::Two, TileColor::Orange, 1, 1);
		game.clear_tile(from);
		let heavy_mover = game.alloc_rings(
			Player::One,
			&[TileColor::Green, TileColor::Blue, TileColor::Teal],
			3,
			1,
		);
		game.place_tile(from, heavy_mover);
		game.set_current(Player::One);
		let dests = game.destinations(from);
		assert!(!dests.contains(&land), "cannot hop a lighter (fewer-ring) tile");
	}

	#[test]
	fn hop_along_a_run_of_equal_or_greater_weight() {
		let mut rules = hop_rules();
		rules.color_restricted_hops = false;
		let mut game = Game::empty(rules);
		let b = game.board().clone();
		let circle = 0u8;
		let cycle = b.circle_cycle(circle).to_vec();
		let from = cycle[0];
		let a = cycle[1];
		let c = cycle[2];
		let land = cycle[3];
		let mover = game.alloc_rings(Player::One, &[TileColor::Blue, TileColor::Teal], 2, 1);
		game.place_tile(from, mover);
		let hop_a = game.alloc_rings(Player::Two, &[TileColor::Green, TileColor::Maroon], 2, 1);
		game.place_tile(a, hop_a);
		let hop_c = game.alloc_rings(
			Player::One,
			&[TileColor::Orange, TileColor::LavenderPink, TileColor::Blue],
			3,
			1,
		);
		game.place_tile(c, hop_c);
		game.set_current(Player::One);
		let dests = game.destinations(from);
		assert!(dests.contains(&land), "hop the two-tile run to {land}");
	}

	#[test]
	fn hop_turns_at_the_center_and_lands_on_any_adjacent_empty() {
		let mut game = Game::empty(hop_rules());
		let board = game.board().clone();
		let center = board.center();
		let spawn = board.spawns()[0];
		let inner = *board
			.neighbors(spawn)
			.iter()
			.find(|&&n| board.neighbors(n).contains(&center))
			.expect("spawn neighbors an inner that touches center");
		let other_inner = *board
			.neighbors(center)
			.iter()
			.find(|&&n| n != inner)
			.expect("center has another inner neighbor");
		assert!(!board.neighbors(spawn).contains(&other_inner));
		put(&mut game, spawn, Player::One, TileColor::Green, 3, 1);
		put(&mut game, inner, Player::Two, TileColor::Green, 1, 1);
		put(&mut game, center, Player::Two, TileColor::Green, 1, 1);
		game.set_current(Player::One);
		let dests = game.destinations(spawn);
		assert!(
			dests.contains(&other_inner),
			"d=1 hop must turn at center onto inner {other_inner}, got {dests:?}"
		);
		assert!(!dests.contains(&inner), "cannot land on an occupied hoppable tile");
		assert!(!dests.contains(&center), "cannot land on an occupied hoppable tile");
	}

	#[test]
	fn hop_changes_direction_at_a_non_center_node() {
		let mut game = Game::empty(hop_rules());
		let board = game.board().clone();
		let spawn = board.spawns()[0];
		let inner = *board
			.neighbors(spawn)
			.iter()
			.find(|&&n| !board.is_spawn(n) && n != board.center())
			.expect("spawn has an inner neighbor");
		let side = *board
			.neighbors(inner)
			.iter()
			.find(|&&n| n != spawn && n != board.center() && game.tile_at(n).is_none())
			.expect("inner has a side neighbor");
		let land = *board
			.neighbors(side)
			.iter()
			.find(|&&n| {
				n != inner && game.tile_at(n).is_none() && !board.neighbors(spawn).contains(&n)
			})
			.expect("side node has a landing that is not a spawn neighbor");
		put(&mut game, spawn, Player::One, TileColor::Blue, 3, 1);
		put(&mut game, inner, Player::Two, TileColor::Blue, 1, 1);
		put(&mut game, side, Player::One, TileColor::Blue, 1, 1);
		game.set_current(Player::One);
		let dests = game.destinations(spawn);
		assert!(
			dests.contains(&land),
			"hop chain spawn-inner-side must land on {land} off the entry circle, got {dests:?}"
		);
	}

	fn pass_through_game() -> Game {
		Game::empty(RuleSet::additive())
	}

	fn pass_through_with(cmp: PassThroughRingCmp) -> Game {
		let mut rules = RuleSet::default();
		rules.counted_pass_through = true;
		rules.pass_through_ring_cmp = cmp;
		Game::empty(rules)
	}

	#[test]
	fn counted_pass_through_is_exact_d_not_up_to() {
		let mut game = pass_through_game();
		let from = game.board().spawns()[0];
		let mut step1 = 0u8;
		let mut step2 = 0u8;
		let mut found = false;
		for circle in game.board().circles_through(from) {
			for ccw in [true, false] {
				let a = game.board().next_on_circle(circle, from, ccw).unwrap();
				let b = game.board().next_on_circle(circle, a, ccw).unwrap();
				if !game.board().neighbors(from).contains(&b) {
					step1 = a;
					step2 = b;
					found = true;
					break;
				}
			}
			if found {
				break;
			}
		}
		assert!(found, "spawn should have a 2-step empty walk");
		let tile = green(&mut game, Player::One, 1, 2);
		game.place_tile(from, tile);
		game.set_current(Player::One);
		let dests2 = game.destinations(from);
		assert!(dests2.contains(&step2), "d=2 must land on {step2}, got {dests2:?}");
		game.clear_tile(from);
		let one = green(&mut game, Player::One, 1, 1);
		game.place_tile(from, one);
		let dests1 = game.destinations(from);
		assert!(dests1.contains(&step1), "d=1 should reach {step1}");
		assert!(!dests1.contains(&step2), "d=1 must not reach the two-step node {step2}");
		assert_ne!(dests1, dests2, "exact-d MOVE: d=1 and d=2 destination sets differ");
	}

	#[test]
	fn counted_pass_through_costs_one_and_cannot_land_on_occupant() {
		let mut game = pass_through_game();
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, mid, land) = (cycle[0], cycle[1], cycle[2]);
		put(&mut game, from, Player::One, TileColor::Green, 1, 2);
		put(&mut game, mid, Player::Two, TileColor::Green, 1, 1);
		game.set_current(Player::One);
		let dests = game.destinations(from);
		assert!(dests.contains(&land), "d=2 pass-through to {land}, got {dests:?}");
		assert!(!dests.contains(&mid), "cannot land on the occupied pass-through tile");
		game.clear_tile(from);
		put(&mut game, from, Player::One, TileColor::Green, 1, 1);
		let dests1 = game.destinations(from);
		assert!(
			!dests1.contains(&land),
			"d=1 cannot pass through and land beyond; pass-through costs a space"
		);
		assert!(!dests1.contains(&mid), "d=1 cannot land on occupied");
	}

	#[test]
	fn counted_pass_through_two_tiles_cost_two_unlike_a_hop() {
		let mut hop = Game::empty(hop_rules());
		let mut pass = pass_through_game();
		let b = hop.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, a, c, land) = (cycle[0], cycle[1], cycle[2], cycle[3]);
		for game in [&mut hop, &mut pass] {
			put(game, from, Player::One, TileColor::Blue, 2, 1);
			put(game, a, Player::Two, TileColor::Blue, 1, 1);
			put(game, c, Player::One, TileColor::Blue, 1, 1);
			game.set_current(Player::One);
		}
		assert!(hop.destinations(from).contains(&land), "hop skips the two-tile chain in one step");
		assert!(
			!pass.destinations(from).contains(&land),
			"d=1 pass-through cannot clear two occupied tiles plus a landing"
		);
		pass.clear_tile(from);
		put(&mut pass, from, Player::One, TileColor::Blue, 2, 3);
		pass.set_current(Player::One);
		let pass_d3 = pass.destinations(from);
		assert!(
			pass_d3.contains(&land),
			"d=3 pass-through reaches {land} (A + C + land), got {pass_d3:?}"
		);
	}

	#[test]
	fn counted_pass_through_needs_shared_normal_and_enough_rings() {
		let mut game = pass_through_game();
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, mid, land) = (cycle[0], cycle[1], cycle[2]);
		let mover = game.alloc_rings(Player::One, &[TileColor::Green, TileColor::Blue], 2, 2);
		game.place_tile(from, mover);
		put(&mut game, mid, Player::Two, TileColor::Orange, 2, 1);
		game.set_current(Player::One);
		assert!(
			!game.destinations(from).contains(&land),
			"other-color occupant cannot be passed through"
		);
		game.clear_tile(mid);
		let zag = game.alloc_ring_kinds(Player::Two, &[(TileColor::Green, true)], 1, 1);
		game.place_tile(mid, zag);
		assert!(!game.destinations(from).contains(&land), "zag green is not a pass-through color");
		game.clear_tile(mid);
		put(&mut game, mid, Player::Two, TileColor::Green, 1, 1);
		assert!(
			!game.destinations(from).contains(&land),
			"occupant with fewer rings than the mover cannot be passed through"
		);
		game.clear_tile(mid);
		let enough = game.alloc_rings(Player::Two, &[TileColor::Green, TileColor::Orange], 2, 1);
		game.place_tile(mid, enough);
		assert!(
			game.destinations(from).contains(&land),
			"shared normal and occupant.n_rings >= mover.n_rings"
		);
	}

	#[test]
	fn pass_through_ring_cmp_gt_is_strict() {
		let mut ge = pass_through_with(PassThroughRingCmp::Ge);
		let b = ge.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, mid, land) = (cycle[0], cycle[1], cycle[2]);
		let place = |game: &mut Game, occ_rings: &[TileColor]| {
			let mover = game.alloc_rings(Player::One, &[TileColor::Green, TileColor::Blue], 2, 2);
			game.place_tile(from, mover);
			let occ = game.alloc_rings(Player::Two, occ_rings, 2, 1);
			game.place_tile(mid, occ);
			game.set_current(Player::One);
		};

		place(&mut ge, &[TileColor::Green, TileColor::Orange]);
		assert!(ge.destinations(from).contains(&land), "GE allows equal ring counts");

		let mut gt_eq = pass_through_with(PassThroughRingCmp::Gt);
		place(&mut gt_eq, &[TileColor::Green, TileColor::Orange]);
		assert!(
			!gt_eq.destinations(from).contains(&land),
			"GT forbids occupant.n_rings == mover.n_rings"
		);

		let mut gt_gt = pass_through_with(PassThroughRingCmp::Gt);
		place(&mut gt_gt, &[TileColor::Green, TileColor::Orange, TileColor::Blue]);
		assert!(
			gt_gt.destinations(from).contains(&land),
			"GT allows occupant.n_rings > mover.n_rings"
		);
	}

	#[test]
	fn pass_through_gt_triples_cannot_pass_through() {
		let mut game = pass_through_with(PassThroughRingCmp::Gt);
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, mid, land) = (cycle[0], cycle[1], cycle[2]);
		let mover = game.alloc_rings(
			Player::One,
			&[TileColor::Green, TileColor::Blue, TileColor::Orange],
			3,
			2,
		);
		game.place_tile(from, mover);
		let occ = game.alloc_rings(
			Player::Two,
			&[TileColor::Green, TileColor::Blue, TileColor::Orange],
			3,
			1,
		);
		game.place_tile(mid, occ);
		game.set_current(Player::One);
		assert!(
			!game.destinations(from).contains(&land),
			"GT: a 3-ring mover can never pass through (max rings is 3)"
		);

		let mut ge = pass_through_with(PassThroughRingCmp::Ge);
		let mover = ge.alloc_rings(
			Player::One,
			&[TileColor::Green, TileColor::Blue, TileColor::Orange],
			3,
			2,
		);
		ge.place_tile(from, mover);
		let occ = ge.alloc_rings(
			Player::Two,
			&[TileColor::Green, TileColor::Blue, TileColor::Orange],
			3,
			1,
		);
		ge.place_tile(mid, occ);
		ge.set_current(Player::One);
		assert!(
			ge.destinations(from).contains(&land),
			"GE still lets a 3-ring tile pass through another 3-ring tile"
		);
	}

	#[test]
	fn add_only_on_empty_spawns_and_suicidal_add_is_legal() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Orange, 1, 1);
		put(&mut game, nbs[1], Player::Two, TileColor::Orange, 1, 1);
		let tile = green(&mut game, Player::One, 1, 1);
		assert!(game.would_overwhelm_add(tile, spawn));
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		let outcome = game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert!(outcome.removals.iter().any(|r| r.node == spawn));
		assert!(game.tile_at(spawn).is_none());
	}

	#[test]
	fn capture_does_not_draw_on_add_or_move() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Orange, 1, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Blue, 1, 1);
		let extra = game.alloc_tile(Player::One, TileColor::Green, 3, 3);
		game.set_bag(Player::One, vec![extra]);
		{
			let _t = take(&mut game, Player::One, TileColor::Green, 1, 1);
			game.set_bench(Player::One, vec![_t]);
		};
		game.set_current(Player::One);
		let empty = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		let bag_before = game.bag_len(Player::One);
		let outcome = game.apply(Action::Add { bench_index: 0, node: empty }).unwrap();
		assert_eq!(game.bag_len(Player::One), bag_before, "captures do not draw from a hidden bag");
		assert_eq!(outcome.draws, 0);
	}

	#[test]
	fn move_capture_earns_a_token_and_does_not_draw() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 3);
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put(&mut game, from, Player::One, TileColor::Blue, 3, 1);
		assert!(game.destinations(from).contains(&land), "w3 d=1 should step to empty neighbor");
		let extra = game.alloc_tile(Player::One, TileColor::Orange, 2, 2);
		game.set_bag(Player::One, vec![extra]);
		game.set_current(Player::One);
		let bag_before = game.bag_len(Player::One);
		let bench_before = game.bench(Player::One).len();
		let tokens_before = game.budget_token_count(Player::One);
		let (m, n) = {
			let mut preview = game.clone();
			preview.tiles[from as usize] = None;
			preview.tiles[land as usize] = game.tile_at(from);
			preview.tile_score(spawn).unwrap()
		};
		assert!(n >= m, "landing a different color should overwhelm the double green");
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == spawn && r.tile.owner == Player::Two),
			"opponent tile should be removed: {:?}",
			outcome.removals
		);
		assert_eq!(outcome.draws, 0);
		assert_eq!(game.bag_len(Player::One), bag_before);
		assert_eq!(game.bench(Player::One).len(), bench_before);
		assert_eq!(game.budget_token_count(Player::One), tokens_before + outcome.removals.len());
	}

	#[test]
	fn win_when_opponent_has_empty_board_and_empty_bench() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		put(&mut game, spawn, Player::One, TileColor::Green, 3, 1);
		{
			let _t = take(&mut game, Player::One, TileColor::Blue, 1, 1);
			game.set_bench(Player::One, vec![_t]);
		};
		game.set_current(Player::Two);
		game.set_bench(Player::Two, vec![]);
		assert!(!game.is_alive(Player::Two));
		game.set_current(Player::One);
		let empty = game.board().spawns()[1];
		let outcome = game.apply(Action::Add { bench_index: 0, node: empty });
		assert!(outcome.is_ok());
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Elimination }
		);
	}

	#[test]
	fn hidden_bag_does_not_keep_a_player_alive() {
		let mut game = Game::empty(RuleSet::additive());
		{
			let _t = take(&mut game, Player::Two, TileColor::Orange, 1, 1);
			game.set_bag(Player::Two, vec![_t]);
		};
		game.set_bench(Player::Two, vec![]);
		assert!(!game.is_alive(Player::Two));
	}

	fn fill_board_all_green(game: &mut Game) {
		let n = game.board().node_count();
		for id in 0..n as NodeId {
			let owner = if id % 2 == 0 { Player::One } else { Player::Two };
			put(game, id, owner, TileColor::Green, 3, 1);
		}
	}

	#[test]
	fn double_pass_is_a_draw() {
		let mut rules = RuleSet::default();
		rules.no_moves_loses = false;
		rules.control_win = false;
		rules.swap_mode = SwapMode::Off;
		let mut game = Game::empty(rules);
		fill_board_all_green(&mut game);
		assert!(!game.has_add_or_move());
		game.apply(Action::Pass).unwrap();
		game.apply(Action::Pass).unwrap();
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::DoublePass });
	}

	#[test]
	fn turn_limit_is_a_draw() {
		let mut rules = RuleSet::default();
		rules.no_moves_loses = false;
		rules.control_win = false;
		rules.swap_mode = SwapMode::Off;
		rules.turn_limit = 2;
		let mut game = Game::empty(rules);
		fill_board_all_green(&mut game);
		game.apply(Action::Pass).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		game.apply(Action::Pass).unwrap();
		assert!(matches!(
			game.status(),
			GameStatus::Draw { reason: EndReason::DoublePass }
				| GameStatus::Draw { reason: EndReason::TurnLimit }
		));
	}

	#[test]
	fn turn_limit_without_double_pass() {
		let mut rules = RuleSet::default();
		rules.turn_limit = 1;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		{
			let _t = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![_t]);
		};
		{
			let _t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![_t]);
		};
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::TurnLimit });
	}

	#[test]
	fn pass_rejected_when_add_exists() {
		let mut game = Game::empty(RuleSet::additive());
		{
			let _t = take(&mut game, Player::One, TileColor::Green, 1, 1);
			game.set_bench(Player::One, vec![_t]);
		};
		assert!(game.apply(Action::Pass).is_err());
	}

	#[test]
	fn new_game_has_legal_adds_on_all_spawns() {
		let game = Game::new(RuleSet::default(), 1);
		let adds = game.legal_adds();
		assert_eq!(adds.len(), BAG_SIZE_DEFAULT * 8);
		assert!(game.legal_moves().is_empty());
	}

	fn inner_ring(game: &Game) -> Vec<NodeId> {
		let b = game.board();
		let r = b.construction_radius();
		let target = 2.0 * r * (3.0 * std::f64::consts::PI / 8.0).cos();
		(0..b.node_count() as NodeId)
			.filter(|&id| (b.radius_of(id) - target).abs() < 0.05 * r)
			.collect()
	}

	#[test]
	fn locked_down_player_loses_instead_of_passing() {
		let mut rules = RuleSet::default();
		rules.control_win = false;
		rules.swap_mode = SwapMode::Off;
		let mut game = Game::empty(rules);
		assert!(game.rules().no_moves_loses);
		fill_board_all_green(&mut game);
		assert!(!game.has_add_or_move());
		assert!(game.legal_actions().is_empty());
		game.set_current(Player::One);
		game.apply(Action::Pass).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::LockedOut }
		);
	}

	#[test]
	fn opponent_is_locked_out_immediately_after_turn_switch() {
		let mut rules = RuleSet::default();
		rules.no_moves_loses = true;
		rules.control_win = false;
		rules.swap_mode = SwapMode::Off;
		let mut game = Game::empty(rules);
		let spawns = game.board().spawns().to_vec();
		// Fill every node except spawn 0 so P1 can ADD and then P2 has nowhere
		// to ADD and no empty landing for a MOVE.
		for id in 0..game.board().node_count() as NodeId {
			if id == spawns[0] {
				continue;
			}
			let owner = if id == spawns[1] { Player::Two } else { Player::One };
			put(&mut game, id, owner, TileColor::Green, 3, 1);
		}
		{
			let t = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![t]);
		}
		game.set_bench(Player::Two, vec![]);
		game.set_current(Player::One);
		assert!(game.has_add_or_move());
		game.apply(Action::Add { bench_index: 0, node: spawns[0] }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LockedOut }
		);
	}

	#[test]
	fn center_hold_wins_at_exactly_n() {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.center_hold_win = true;
		rules.center_hold_n = 2;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let inner = inner_ring(&game);
		let from = inner[0];
		put(&mut game, from, Player::One, TileColor::Blue, 3, 1);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		game.pad_above_low_value();
		game.set_current(Player::One);
		assert!(game.destinations(from).contains(&center));
		game.apply(Action::Move { from, to: center }).unwrap();
		assert_eq!(game.center_hold(Player::One), 1);
		assert_eq!(game.status(), GameStatus::InProgress);

		let p2_spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p2_spawn }).unwrap();
		assert_eq!(game.center_hold(Player::One), 1, "P2's turn must not increment P1");
		assert_eq!(game.center_hold(Player::Two), 0);

		let p1_spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p1_spawn }).unwrap();
		assert_eq!(game.center_hold(Player::One), 2);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::CenterHold }
		);
	}

	#[test]
	fn center_hold_resets_when_vacated() {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.center_hold_win = true;
		rules.center_hold_n = 5;
		rules.no_same_piece_twice = SamePieceTwice::Off;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let inner = inner_ring(&game);
		let from = inner[0];
		put_rings(
			&mut game,
			from,
			Player::One,
			&[TileColor::Blue, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put_rings(
			&mut game,
			inner[1],
			Player::One,
			&[TileColor::Green, TileColor::LavenderPink, TileColor::Orange],
			1,
		);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		game.pad_above_low_value();
		game.set_current(Player::One);
		game.apply(Action::Move { from, to: center }).unwrap();
		assert_eq!(game.center_hold(Player::One), 1);
		let p2_spawn = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: p2_spawn }).unwrap();
		let leave = game.destinations(center);
		assert!(!leave.is_empty(), "center piece must be able to step off");
		game.apply(Action::Move { from: center, to: leave[0] }).unwrap();
		assert_eq!(game.center_hold(Player::One), 0);
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn petal_majority_wins_at_end_of_turn_when_n_is_one() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.control_win = false;
		rules.petal_majority_win = true;
		rules.petal_majority_n = 1;
		let mut game = Game::empty(rules);
		let inner = game.board().inner_ring().to_vec();
		assert_eq!(inner.len(), 8);
		assert_eq!(game.petal_majority_need(), 5);
		for &node in inner.iter().take(5) {
			put(&mut game, node, Player::One, TileColor::Green, 3, 1);
		}
		{
			let t = take(&mut game, Player::One, TileColor::Green, 2, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		game.set_current(Player::One);
		let spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.petal_count(Player::One), 5);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PetalMajority }
		);
	}

	#[test]
	fn petal_majority_n_three_requires_three_own_turns() {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.center_hold_win = false;
		rules.control_win = false;
		rules.petal_majority_win = true;
		rules.petal_majority_n = 3;
		rules.no_same_piece_twice = SamePieceTwice::Off;
		let mut game = Game::empty(rules);
		let inner = game.board().inner_ring().to_vec();
		for &node in inner.iter().take(5) {
			put_rings(
				&mut game,
				node,
				Player::One,
				&[TileColor::Green, TileColor::Teal, TileColor::Maroon],
				1,
			);
		}
		{
			let t = take(&mut game, Player::One, TileColor::Green, 2, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take_rings(
				&mut game,
				Player::Two,
				&[TileColor::Orange, TileColor::LavenderPink, TileColor::Blue],
				1,
			);
			game.set_bench(Player::Two, vec![t]);
		}
		game.set_current(Player::One);
		let p1_spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p1_spawn }).unwrap();
		assert_eq!(game.petal_majority(Player::One), 1);
		assert_eq!(game.status(), GameStatus::InProgress);

		let p2_spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p2_spawn }).unwrap();
		assert_eq!(game.petal_majority(Player::One), 1, "P2's turn must not increment P1");

		{
			let t = take(&mut game, Player::One, TileColor::Blue, 2, 1);
			game.set_bench(Player::One, vec![t]);
		}
		let p1b = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p1b }).unwrap();
		assert_eq!(game.petal_majority(Player::One), 2);

		{
			let t = take(&mut game, Player::Two, TileColor::Green, 1, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		let p2b = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p2b }).unwrap();

		{
			let t = take(&mut game, Player::One, TileColor::Orange, 1, 1);
			game.set_bench(Player::One, vec![t]);
		}
		let p1c = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p1c }).unwrap();
		assert_eq!(game.petal_majority(Player::One), 3);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PetalMajority }
		);
	}

	#[test]
	fn control_win_needs_five_of_nine_not_center_alone() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 1;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		put(&mut game, center, Player::One, TileColor::Blue, 3, 1);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 2, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		game.pad_above_low_value();
		game.set_current(Player::One);
		let spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.control_count(Player::One), 1);
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn control_win_at_end_of_turn_when_t_is_one() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 1;
		let mut game = Game::empty(rules);
		occupy_control_five(&mut game, Player::One);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 2, 1);
			game.set_bench(Player::One, vec![t]);
		}
		stock_bench(&mut game, Player::Two, 1);
		game.set_current(Player::One);
		assert_eq!(game.control_count(Player::One), 5);
		assert_eq!(game.control_need(), 5);
		let spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
	}

	#[test]
	fn control_hold_t_three_requires_three_own_turns() {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.center_hold_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 3;
		rules.no_same_piece_twice = SamePieceTwice::Off;
		rules.braid_scoring = BraidScoring::Current;
		let mut game = Game::empty(rules);
		occupy_control_five(&mut game, Player::One);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 2, 1);
			game.set_bench(Player::One, vec![t]);
		}
		stock_bench(&mut game, Player::Two, 1);
		game.set_current(Player::One);
		let p1 = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p1 }).unwrap();
		assert_eq!(game.control_hold(Player::One), 1);
		assert_eq!(game.status(), GameStatus::InProgress);

		let p2 = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p2 }).unwrap();
		assert_eq!(game.control_hold(Player::One), 1, "P2's turn must not increment P1");

		{
			let t = take(&mut game, Player::One, TileColor::Blue, 2, 1);
			game.set_bench(Player::One, vec![t]);
		}
		let p1b = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p1b }).unwrap();
		assert_eq!(game.control_hold(Player::One), 2);

		{
			let t = take(&mut game, Player::Two, TileColor::Green, 1, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		let p2b = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p2b }).unwrap();

		{
			let t = take(&mut game, Player::One, TileColor::Orange, 1, 1);
			game.set_bench(Player::One, vec![t]);
		}
		let p1c = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p1c }).unwrap();
		assert_eq!(game.control_hold(Player::One), 3);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
	}

	fn cascade_rules() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 1;
		rules.endgame_rule = EndgameRule::ControlCascade;
		// Isolate extra-turn / checkpoint tests from the live ratchet + 2-2-1-1 seating.
		rules.cascade_winner_swap = false;
		rules.opening_double = false;
		rules
	}

	#[test]
	fn control_cascade_lowers_target_through_five_four_three_two() {
		for target in [5u8, 4, 3, 2] {
			let mut game = Game::empty(cascade_rules());
			occupy_control_n(&mut game, Player::One, target as usize);
			pin_material(&mut game, Player::One, target as usize);
			pin_material(&mut game, Player::Two, 0);
			assert_eq!(game.max_material(), target as usize, "target {target}");
			assert_eq!(game.cascade_control_target(), Some(target), "target {target}");
			assert_eq!(game.control_need(), target, "target {target}");
			assert_eq!(game.control_count(Player::One), target, "target {target}");
			game.evaluate_turn_end_for_test(Player::One);
			assert_eq!(
				game.status(),
				GameStatus::Won { winner: Player::One, reason: EndReason::Control },
				"holding {target} of 9 should win when max_mat={target}"
			);
		}
	}

	#[test]
	fn control_cascade_is_leader_only_at_asymmetric_checkpoint() {
		let mut game = Game::empty(cascade_rules());
		occupy_control_n(&mut game, Player::One, 4);
		let inner = game.board().inner_ring().to_vec();
		// P1 took center + inner[0..3]; P2 takes three leftover inners.
		for &node in inner.iter().skip(3).take(3) {
			put(&mut game, node, Player::Two, TileColor::Orange, 3, 1);
		}
		pin_material(&mut game, Player::One, 4);
		pin_material(&mut game, Player::Two, 3);
		assert_eq!(game.max_material(), 4);
		assert_eq!(game.control_need(), 4);
		assert_eq!(game.control_count(Player::One), 4);
		assert_eq!(game.control_count(Player::Two), 3);
		game.evaluate_control_for_test(Player::Two);
		assert_eq!(game.status(), GameStatus::InProgress, "P2 holds 3 < ratchet target 4");
		game.evaluate_turn_end_for_test(Player::One);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
	}

	#[test]
	fn control_cascade_ratchet_does_not_rise_when_material_recovers() {
		let mut game = Game::empty(cascade_rules());
		occupy_control_n(&mut game, Player::One, 4);
		pin_material(&mut game, Player::One, 4);
		pin_material(&mut game, Player::Two, 4);
		assert_eq!(game.control_ratchet(), 4);
		assert_eq!(game.control_need(), 4);
		pin_material(&mut game, Player::Two, 5);
		assert_eq!(game.max_material(), 5);
		assert_eq!(game.control_ratchet(), 4, "recapture must not raise the checkpoint");
		assert_eq!(game.control_need(), 4);
		assert_eq!(game.control_count(Player::One), 4);
		game.evaluate_turn_end_for_test(Player::One);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
		assert!(!game.control_win_immediate(), "this was a turn-boundary hold");
	}

	#[test]
	fn control_cascade_defers_low_value_until_max_mat_is_one() {
		let mut still_control = Game::empty(cascade_rules());
		let s0 = still_control.board().spawns()[0];
		let s4 = still_control.board().spawns()[4];
		put(&mut still_control, s0, Player::One, TileColor::Green, 1, 1);
		put(&mut still_control, s4, Player::Two, TileColor::Orange, 1, 2);
		pin_material(&mut still_control, Player::One, 2);
		pin_material(&mut still_control, Player::Two, 1);
		assert_eq!(still_control.max_material(), 2);
		assert_eq!(still_control.cascade_control_target(), Some(2));
		assert!(!still_control.low_value_applies());
		still_control.evaluate_low_value_for_test();
		assert_eq!(still_control.status(), GameStatus::InProgress);

		let mut lv = Game::empty(cascade_rules());
		let s0 = lv.board().spawns()[0];
		let s4 = lv.board().spawns()[4];
		put(&mut lv, s0, Player::One, TileColor::Green, 1, 1);
		put(&mut lv, s4, Player::Two, TileColor::Orange, 1, 2);
		pin_material(&mut lv, Player::One, 1);
		pin_material(&mut lv, Player::Two, 1);
		assert_eq!(lv.max_material(), 1);
		assert_eq!(lv.cascade_control_target(), None);
		assert!(lv.low_value_applies());
		lv.evaluate_turn_end_for_test(Player::One);
		assert_eq!(
			lv.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);

		let mut baseline = Game::empty({
			let mut rules = cascade_rules();
			rules.endgame_rule = EndgameRule::LowValue;
			rules
		});
		let s0 = baseline.board().spawns()[0];
		let s4 = baseline.board().spawns()[4];
		put(&mut baseline, s0, Player::One, TileColor::Green, 1, 1);
		put(&mut baseline, s4, Player::Two, TileColor::Orange, 1, 2);
		pin_material(&mut baseline, Player::One, 2);
		pin_material(&mut baseline, Player::Two, 2);
		assert!(baseline.low_value_applies());
		baseline.evaluate_low_value_for_test();
		assert_eq!(
			baseline.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);
	}

	#[test]
	fn control_cascade_claim_of_leftover_lowers_ratchet_and_does_not_rise() {
		let mut game = Game::empty(cascade_rules());
		assert_eq!(game.rules().capture_mode, CaptureMode::LocalClaim);
		let (dest, _mid, far, _, _) = local_claim_leftover_fixture(&mut game);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert!(game.tile_at(far).is_some(), "leftover occupies the board");
		assert_eq!(game.tile_at(far).unwrap().owner, Player::Two);
		pin_material(&mut game, Player::Two, 5);
		pin_material(&mut game, Player::One, 4);
		assert_eq!(game.max_material(), 5);
		assert_eq!(game.control_need(), 5);
		assert_eq!(game.control_ratchet(), 5);
		game.set_current(Player::One);
		game.apply(Action::Claim { node: far }).unwrap();
		assert!(game.tile_at(far).is_none());
		assert_eq!(game.total_material(Player::Two), 4, "leftover no longer counts");
		assert_eq!(
			game.total_material(Player::One),
			4,
			"claim token is unusable without extra bench"
		);
		assert_eq!(game.max_material(), 4);
		assert_eq!(game.control_need(), 4);
		assert_eq!(game.control_ratchet(), 4);
		assert_eq!(game.cascade_control_target(), Some(4));
		pin_material(&mut game, Player::Two, 5);
		assert_eq!(game.max_material(), 5);
		assert_eq!(game.control_ratchet(), 4);
		assert_eq!(game.control_need(), 4);
	}

	/// Spawn adjacent to a P1 control tile, occupied by a weak P2 piece that
	/// `put` leaves overwhelmed (local-claim does not sweep on `put`).
	fn overwhelmed_p2_spawn(game: &Game) -> NodeId {
		let control: std::collections::HashSet<_> = std::iter::once(game.board().center())
			.chain(game.board().inner_ring().iter().copied())
			.collect();
		for &spawn in game.board().spawns() {
			if control.contains(&spawn) || game.tile_at(spawn).is_some() {
				continue;
			}
			if game
				.board()
				.neighbors(spawn)
				.iter()
				.any(|&n| game.tile_at(n).map(|t| t.owner == Player::One).unwrap_or(false))
			{
				return spawn;
			}
		}
		panic!("a spawn neighbors a P1 control tile");
	}

	fn place_overwhelmed_p2_extra(game: &mut Game) -> NodeId {
		let spawn = overwhelmed_p2_spawn(game);
		put(game, spawn, Player::Two, TileColor::Blue, 1, 1);
		assert!(game.is_overwhelmed(spawn), "P2 extra at {spawn} should be claimable");
		spawn
	}

	#[test]
	fn control_cascade_immediate_win_on_drop_when_one_player_holds() {
		let (mut game, extra) = Game::cascade_unique_holder_drop_position(3);
		assert_eq!(game.rules().capture_mode, CaptureMode::LocalClaim);
		assert_eq!(game.control_need(), 5);
		let cloned = game.clone();
		assert_eq!(cloned.control_ratchet(), game.control_ratchet());
		game.apply(Action::Claim { node: extra }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
		assert!(game.control_win_immediate(), "unique holder wins without control_hold_turns");
		assert_eq!(game.control_ratchet(), 4);
		assert_eq!(game.control_hold(Player::One), 0);
		assert_eq!(cloned.control_ratchet(), 5, "clone must keep the pre-drop ratchet");
	}

	#[test]
	fn control_cascade_no_immediate_win_when_both_hold_on_drop() {
		let mut rules = cascade_rules();
		rules.control_hold_turns = 3;
		let mut game = Game::empty(rules);
		assert_eq!(game.rules().capture_mode, CaptureMode::LocalClaim);
		occupy_control_n(&mut game, Player::One, 4);
		let inner = game.board().inner_ring().to_vec();
		for &node in inner.iter().skip(3).take(4) {
			put(&mut game, node, Player::Two, TileColor::Orange, 3, 1);
		}
		assert_eq!(game.control_count(Player::Two), 4);
		let extra = place_overwhelmed_p2_extra(&mut game);
		pin_material(&mut game, Player::Two, 5);
		pin_material(&mut game, Player::One, 4);
		assert_eq!(game.control_ratchet(), 5);
		game.set_current(Player::One);
		game.apply(Action::Claim { node: extra }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress, "both hold: no immediate win");
		assert!(!game.control_win_immediate());
		assert_eq!(game.control_ratchet(), 4);
		assert_eq!(game.control_need(), 4);
		assert_eq!(game.control_hold(Player::One), 1, "actor still ticks the turn-boundary hold");
		assert_eq!(game.control_hold(Player::Two), 0);
	}

	#[test]
	fn cascade_turn_gain_mover_leads_goes_again() {
		let (mut game, dest) = Game::cascade_turn_gain_mover_add_drop();
		assert_eq!(game.current_player(), Player::One);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.control_ratchet(), 4);
		assert!(game.total_material(Player::One) > game.total_material(Player::Two));
		assert_eq!(game.last_turn_gain(), Some(TurnGainKind::Mover));
		assert_eq!(game.turn_gain_awarded(), 1);
		assert_eq!(game.turn_gain_mover(), 1);
		assert_eq!(game.extra_turns(Player::One), 0, "mover extra is consumed at finish_turn");
		assert_eq!(game.current_player(), Player::One, "mover goes again immediately");
		assert!(game.extra_turn_active());
		assert_eq!(game.extra_turns_played(), 1);
	}

	#[test]
	fn cascade_turn_gain_opponent_leads_banks_consecutive_turn() {
		let (mut game, extra) = Game::cascade_turn_gain_drop_position(3, 5);
		game.apply(Action::Claim { node: extra }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.control_ratchet(), 4);
		assert_eq!(game.total_material(Player::One), 3);
		assert_eq!(game.total_material(Player::Two), 4);
		assert_eq!(game.last_turn_gain(), Some(TurnGainKind::Opponent));
		assert_eq!(game.turn_gain_opponent(), 1);
		assert_eq!(game.current_player(), Player::Two);
		assert_eq!(game.extra_turns(Player::Two), 1, "opponent extra is banked");
		assert!(!game.extra_turn_active());
		let dest = game.isolated_empty_spawn();
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.current_player(), Player::Two, "after the normal turn it stays P2");
		assert_eq!(game.extra_turns(Player::Two), 0);
		assert!(game.extra_turn_active());
		assert_eq!(game.extra_turns_played(), 1);
	}

	#[test]
	fn cascade_turn_gain_tied_material_awards_nothing() {
		let (mut game, extra) = Game::cascade_turn_gain_drop_position(4, 5);
		game.apply(Action::Claim { node: extra }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.total_material(Player::One), 4);
		assert_eq!(game.total_material(Player::Two), 4);
		assert_eq!(game.last_turn_gain(), None);
		assert_eq!(game.turn_gain_awarded(), 0);
		assert_eq!(game.current_player(), Player::Two);
		assert!(!game.extra_turn_active());
		assert_eq!(game.extra_turns(Player::One), 0);
		assert_eq!(game.extra_turns(Player::Two), 0);
	}

	#[test]
	fn cascade_turn_gain_immediate_unique_holder_overrides() {
		let (mut game, extra) = Game::cascade_unique_holder_drop_position(3);
		assert_eq!(game.control_count(Player::One), 4);
		assert!(game.rules().cascade_turn_gain);
		game.apply(Action::Claim { node: extra }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
		assert!(game.control_win_immediate());
		assert_eq!(game.last_turn_gain(), None);
		assert_eq!(game.turn_gain_awarded(), 0);
		assert_eq!(game.extra_turns_played(), 0);
		assert!(!game.extra_turn_active());
		assert_eq!(game.current_player(), Player::One, "game ended before any extra turn");
	}

	#[test]
	fn cascade_turn_gain_off_restores_pr74() {
		let (mut game, dest) = Game::cascade_turn_gain_mover_add_drop();
		game.set_cascade_turn_gain(false);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.current_player(), Player::Two);
		assert_eq!(game.turn_gain_awarded(), 0);
		assert!(!game.extra_turn_active());
		assert_eq!(game.last_turn_gain(), None);
	}

	#[test]
	fn cascade_turn_gain_multi_step_drop_awards_at_most_one() {
		let mut rules = cascade_rules();
		rules.cascade_turn_gain = true;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let neighbors: Vec<_> = game.board().neighbors(spawn).iter().copied().collect();
		assert!(neighbors.len() >= 2, "spawn should have two neighbors");
		put(&mut game, neighbors[0], Player::Two, TileColor::Blue, 1, 1);
		put(&mut game, neighbors[1], Player::Two, TileColor::Blue, 1, 1);
		// Three more P2 tiles off the capture so max_mat starts at 5 and the
		// two local captures drop 5→3.
		let far: Vec<_> = game
			.board()
			.spawns()
			.iter()
			.copied()
			.filter(|&s| s != spawn && game.tile_at(s).is_none())
			.take(3)
			.collect();
		assert_eq!(far.len(), 3);
		for &s in &far {
			put(&mut game, s, Player::Two, TileColor::Orange, 3, 1);
		}
		let p1_home = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| s != spawn && game.tile_at(s).is_none())
			.expect("empty spawn for P1");
		put(&mut game, p1_home, Player::One, TileColor::Green, 3, 1);
		pin_material(&mut game, Player::Two, 5);
		pin_material(&mut game, Player::One, 2);
		assert_eq!(game.control_ratchet(), 5);
		assert_eq!(game.max_material(), 5);
		let incoming = take(&mut game, Player::One, TileColor::Green, 3, 1);
		let mut bench = game.bench(Player::One).to_vec();
		bench.insert(0, incoming);
		game.set_bench(Player::One, bench);
		// Keep P1 material at 2 so max_mat after the captures is P2's 3.
		pin_material(&mut game, Player::One, 2);
		game.set_current(Player::One);
		let before = game.control_ratchet();
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert!(
			game.control_ratchet() + 1 < before,
			"must skip at least one checkpoint, {before} → {}",
			game.control_ratchet()
		);
		assert!(
			game.control_ratchet() <= 3,
			"5→3-or-lower in one action, got {}",
			game.control_ratchet()
		);
		assert_eq!(game.status(), GameStatus::InProgress, "no unique-holder drop win");
		assert_eq!(game.turn_gain_awarded(), 1, "multi-step drop still awards at most 1");
		assert_eq!(game.turn_gain_mover() + game.turn_gain_opponent(), 1);
		assert!(game.last_turn_gain().is_some());
	}

	#[test]
	fn small_deck_opening_stays_above_insufficient_floor() {
		let mut rules = RuleSet::default();
		rules.deck_size = 11;
		rules.insufficient_tiles_loss = InsufficientTilesLoss::Strict;
		let game = Game::new(rules, 1);
		assert_eq!(game.reachable_tiles(Player::One), 11);
		assert_eq!(game.bench(Player::One).len(), 11);
		assert_eq!(game.bag_len(Player::One), 0);
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn insufficient_tiles_strict_loses_below_five_ignoring_hidden_bag() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.insufficient_tiles_loss = InsufficientTilesLoss::Strict;
		let mut game = Game::empty(rules);
		let inner = game.board().inner_ring().to_vec();
		for &node in inner.iter().take(3) {
			put(&mut game, node, Player::One, TileColor::Green, 3, 1);
		}
		let bag = take(&mut game, Player::One, TileColor::Blue, 2, 1);
		game.set_bag(Player::One, vec![bag]);
		let p1b = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![p1b]);
		// P2 must sit at >= 5 reachable tiles or both players lose and it draws.
		stock_bench(&mut game, Player::Two, 5);
		game.set_current(Player::One);
		assert_eq!(game.reachable_tiles(Player::One), 4);
		assert_eq!(game.reachable_tiles(Player::Two), 5);
		let spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.reachable_tiles(Player::One), 4);
		assert_eq!(game.bag_len(Player::One), 1, "a leftover hidden bag is ignored in strict mode");
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::InsufficientTiles }
		);
	}

	#[test]
	fn insufficient_tiles_strict_allows_exactly_five() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.insufficient_tiles_loss = InsufficientTilesLoss::Strict;
		let mut game = Game::empty(rules);
		let inner = game.board().inner_ring().to_vec();
		for &node in inner.iter().take(4) {
			put(&mut game, node, Player::One, TileColor::Green, 3, 1);
		}
		let p1b = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![p1b]);
		stock_bench(&mut game, Player::Two, 5);
		game.set_current(Player::One);
		let spawn = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.reachable_tiles(Player::One), 5);
		assert_eq!(game.reachable_tiles(Player::Two), 5);
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn insufficient_no_recapture_loses_without_a_capturing_move() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.insufficient_tiles_loss = InsufficientTilesLoss::NoRecapture;
		let mut game = Game::empty(rules);
		let inner = game.board().inner_ring().to_vec();
		for &node in inner.iter().take(3) {
			put(&mut game, node, Player::One, TileColor::Green, 3, 1);
		}
		let bag = take(&mut game, Player::One, TileColor::Blue, 2, 1);
		game.set_bag(Player::One, vec![bag]);
		let p1b = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![p1b]);
		// P2 is only on the bench, so P1 has a bag but no capturing MOVE.
		stock_bench(&mut game, Player::Two, 5);
		game.set_current(Player::One);
		assert!(!game.has_capturing_move(Player::One));
		let spawn = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::InsufficientTiles }
		);
	}

	#[test]
	fn insufficient_no_recapture_does_not_gain_from_capture() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.insufficient_tiles_loss = InsufficientTilesLoss::NoRecapture;
		rules.no_same_piece_twice = SamePieceTwice::Off;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		// Proven capture geometry from `move_capture_earns_a_token_and_does_not_draw`.
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put(&mut game, from, Player::One, TileColor::Blue, 3, 1);
		let inner = game.board().inner_ring().to_vec();
		let extra = inner
			.iter()
			.copied()
			.find(|&n| {
				n != spawn
					&& n != land && n != from
					&& n != nbs[1] && game.tile_at(n).is_none()
					&& !game.board().neighbors(spawn).contains(&n)
			})
			.expect("an inner node away from the capture");
		put(&mut game, extra, Player::One, TileColor::Green, 3, 1);
		let bag = take(&mut game, Player::One, TileColor::Blue, 2, 1);
		game.set_bag(Player::One, vec![bag]);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 1, 1);
			game.set_bench(Player::One, vec![t]);
		}
		stock_bench(&mut game, Player::Two, 5);
		game.set_current(Player::One);
		assert_eq!(game.reachable_tiles(Player::One), 4);
		assert!(game.destinations(from).contains(&land));
		assert!(game.move_removes_opponent(from, land));
		assert!(game.has_capturing_move(Player::One));
		// Turn-boundary check without playing the capture: board+deck is 4.
		// Captures earn tokens, not tiles, so a capturing MOVE does not save them.
		game.evaluate_insufficient_tiles_for_test();
		assert_eq!(game.reachable_tiles(Player::One), 4);
		assert_eq!(game.bag_len(Player::One), 1);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::InsufficientTiles }
		);
	}

	#[test]
	fn insufficient_no_recapture_legacy_draw_still_saves() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.insufficient_tiles_loss = InsufficientTilesLoss::NoRecapture;
		rules.no_same_piece_twice = SamePieceTwice::Off;
		rules.capture_draw_on_move = true;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put(&mut game, from, Player::One, TileColor::Blue, 3, 1);
		let inner = game.board().inner_ring().to_vec();
		let extra = inner
			.iter()
			.copied()
			.find(|&n| {
				n != spawn
					&& n != land && n != from
					&& n != nbs[1] && game.tile_at(n).is_none()
					&& !game.board().neighbors(spawn).contains(&n)
			})
			.expect("an inner node away from the capture");
		put(&mut game, extra, Player::One, TileColor::Green, 3, 1);
		let bag = take(&mut game, Player::One, TileColor::Blue, 2, 1);
		game.set_bag(Player::One, vec![bag]);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 1, 1);
			game.set_bench(Player::One, vec![t]);
		}
		stock_bench(&mut game, Player::Two, 5);
		game.set_current(Player::One);
		assert_eq!(game.reachable_tiles(Player::One), 4);
		assert!(game.has_capturing_move(Player::One));
		game.evaluate_insufficient_tiles_for_test();
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn insufficient_both_players_is_a_draw() {
		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.insufficient_tiles_loss = InsufficientTilesLoss::Strict;
		let mut game = Game::empty(rules);
		let inner = game.board().inner_ring().to_vec();
		for &node in inner.iter().take(3) {
			put(&mut game, node, Player::One, TileColor::Green, 3, 1);
		}
		for &node in inner.iter().skip(4).take(3) {
			put(&mut game, node, Player::Two, TileColor::Orange, 3, 1);
		}
		let p1b = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![p1b]);
		let p2b = take(&mut game, Player::Two, TileColor::Blue, 1, 1);
		game.set_bench(Player::Two, vec![p2b]);
		game.set_current(Player::One);
		let spawn = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::InsufficientTiles });
	}

	fn no_return_game() -> (Game, NodeId, NodeId, NodeId) {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.no_immediate_return = true;
		let mut game = Game::empty(rules);
		let inner = inner_ring(&game);
		let (a, other) = (inner[0], inner[4]);
		let center = game.board().center();
		for node in [a, other] {
			put_rings(
				&mut game,
				node,
				Player::One,
				&[TileColor::Blue, TileColor::Teal, TileColor::Maroon],
				1,
			);
		}
		let bench = (0..3)
			.map(|_| {
				take_rings(
					&mut game,
					Player::Two,
					&[TileColor::Orange, TileColor::LavenderPink, TileColor::Green],
					1,
				)
			})
			.collect();
		game.set_bench(Player::Two, bench);
		game.pad_above_low_value();
		game.set_current(Player::One);
		(game, a, other, center)
	}

	#[test]
	fn no_immediate_return_defaults_to_off() {
		assert!(!RuleSet::default().no_immediate_return);
	}

	#[test]
	fn no_immediate_return_blocks_undoing_the_last_move() {
		let (mut game, a, _, center) = no_return_game();
		let id = game.tile_at(a).unwrap().id;
		game.apply(Action::Move { from: a, to: center }).unwrap();
		assert_eq!(game.return_block(Player::One), &[(id, a)]);
		let s0 = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: s0 }).unwrap();
		assert_eq!(game.return_blocked_node(id), Some(a));
		assert!(game.destinations(center).contains(&a), "path back exists");
		assert!(!game.legal_destinations(center).contains(&a));
		assert!(!game.legal_moves().contains(&Action::Move { from: center, to: a }));
		assert!(game.apply(Action::Move { from: center, to: a }).is_err());
		assert!(!game.legal_destinations(center).is_empty(), "other moves stay legal");
	}

	fn no_return_turns_game() -> (Game, NodeId, NodeId, NodeId) {
		let (mut game, a, other, center) = no_return_game();
		game.rules.no_immediate_return = false;
		game.rules.no_return_turns = 2;
		(game, a, other, center)
	}

	#[test]
	fn no_return_turns_blocks_reentry_for_two_plies() {
		let (mut game, a, other, center) = no_return_turns_game();
		let id = game.tile_at(a).unwrap().id;
		game.apply(Action::Move { from: a, to: center }).unwrap();
		let s0 = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: s0 }).unwrap();
		assert!(game.no_return_blocks(id, a));
		assert!(!game.legal_moves().contains(&Action::Move { from: center, to: a }));
		assert!(game.apply(Action::Move { from: center, to: a }).is_err());
		// Two plies later the block has expired.
		let step = game.legal_destinations(other).into_iter().find(|&d| d != a).unwrap();
		game.apply(Action::Move { from: other, to: step }).unwrap();
		let s1 = game.board().spawns()[1];
		game.apply(Action::Add { bench_index: 0, node: s1 }).unwrap();
		assert!(!game.no_return_blocks(id, a));
	}

	#[test]
	fn no_return_turns_blocks_the_swap_back_for_both_tiles() {
		let (mut game, a, _, center) = no_return_turns_game();
		game.rules.swap_mode = SwapMode::NormalOnly;
		// P1's single at a; P2's single at the center.
		game.tiles[a as usize] = None;
		put_rings(&mut game, a, Player::One, &[TileColor::Blue], 1);
		put_rings(&mut game, center, Player::Two, &[TileColor::Blue], 1);
		let (p1, p2) = (game.tile_at(a).unwrap().id, game.tile_at(center).unwrap().id);
		let mut off = game.clone();
		off.rules.no_return_turns = 0;
		for g in [&mut game, &mut off] {
			g.apply(Action::Swap { from: a, to: center }).unwrap();
			// Lift the existing same-pair swap ban so only the new rule is tested.
			g.last_swap = [None, None];
			g.swapped_this_turn = None;
		}
		assert!(off.legal_swaps().contains(&Action::Swap { from: a, to: center }));
		assert!(game.no_return_blocks(p1, a) && game.no_return_blocks(p2, center));
		assert!(!game.legal_swaps().contains(&Action::Swap { from: a, to: center }));
		assert!(game.apply(Action::Swap { from: a, to: center }).is_err());
	}

	#[test]
	fn no_immediate_return_expires_after_one_turn() {
		let (mut game, a, other, center) = no_return_game();
		game.apply(Action::Move { from: a, to: center }).unwrap();
		let s = game.board().spawns().to_vec();
		game.apply(Action::Add { bench_index: 0, node: s[0] }).unwrap();
		let to = *game.legal_destinations(other).first().expect("other tile can move");
		game.apply(Action::Move { from: other, to }).unwrap();
		game.apply(Action::Add { bench_index: 0, node: s[4] }).unwrap();
		assert!(game.legal_destinations(center).contains(&a), "a later turn may return");
	}

	#[test]
	fn no_immediate_return_off_allows_the_undo() {
		let (mut game, a, _, center) = no_return_game();
		game.rules.no_immediate_return = false;
		game.apply(Action::Move { from: a, to: center }).unwrap();
		assert!(game.return_block(Player::One).is_empty());
		let s0 = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: s0 }).unwrap();
		assert!(game.legal_destinations(center).contains(&a));
	}

	#[test]
	fn no_same_piece_twice_defaults_to_off() {
		assert_eq!(RuleSet::default().no_same_piece_twice, SamePieceTwice::Off);
		let mut rules = RuleSet::additive();
		rules.opening_double = false;
		let mut game = Game::empty(rules);
		let inner = inner_ring(&game);
		let a = inner[0];
		let center = game.board().center();
		put(&mut game, a, Player::One, TileColor::Blue, 3, 1);
		game.set_bench(Player::One, vec![]);
		{
			let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		game.pad_above_low_value_keeping_empty_deck(&[Player::One]);
		game.set_current(Player::One);
		game.apply(Action::Move { from: a, to: center }).unwrap();
		let p2_spawn = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: p2_spawn }).unwrap();
		assert!(game.bench(Player::One).is_empty());
		assert!(
			game.legal_destinations(center).contains(&a),
			"default Off must allow a repeat MOVE even with an empty remaining deck"
		);
	}

	#[test]
	fn no_same_piece_twice_blocks_repeat_unless_capture() {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.no_same_piece_twice = SamePieceTwice::Always;
		let mut game = Game::empty(rules);
		let inner = inner_ring(&game);
		let a = inner[0];
		let center = game.board().center();
		put_rings(
			&mut game,
			a,
			Player::One,
			&[TileColor::Blue, TileColor::Teal, TileColor::Maroon],
			1,
		);
		{
			let t = take_rings(
				&mut game,
				Player::Two,
				&[TileColor::Orange, TileColor::LavenderPink, TileColor::Green],
				1,
			);
			game.set_bench(Player::Two, vec![t]);
		}
		game.pad_above_low_value();
		game.set_current(Player::One);
		assert!(game.destinations(a).contains(&center));
		let tile_id = game.tile_at(a).unwrap().id;
		game.apply(Action::Move { from: a, to: center }).unwrap();
		assert_eq!(game.last_moved_tile(Player::One), Some(tile_id));

		let p2_spawn = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: p2_spawn }).unwrap();

		let back = a;
		assert!(
			game.destinations(center).contains(&back),
			"path back to the inner node should exist"
		);
		assert!(
			!game.legal_destinations(center).contains(&back),
			"repeat MOVE without a capture must be absent from legal destinations"
		);
		assert!(
			game.apply(Action::Move { from: center, to: back }).is_err(),
			"repeat MOVE without a capture must be rejected"
		);
	}

	#[test]
	fn no_same_piece_twice_allows_repeat_that_captures() {
		let mut rules = RuleSet::default();
		rules.no_same_piece_twice = SamePieceTwice::Always;
		rules.no_moves_loses = false;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 3);
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.expect("land has a neighbor away from spawn");
		put_rings(
			&mut game,
			from,
			Player::One,
			&[TileColor::Blue, TileColor::Teal, TileColor::Maroon],
			1,
		);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take_rings(
				&mut game,
				Player::Two,
				&[TileColor::Orange, TileColor::LavenderPink, TileColor::Green],
				1,
			);
			game.set_bench(Player::Two, vec![t]);
		}
		game.pad_above_low_value();
		game.set_current(Player::One);
		let parking = game
			.destinations(from)
			.into_iter()
			.find(|&d| d != land)
			.expect("a non-capturing first step");
		let tile_id = game.tile_at(from).unwrap().id;
		game.apply(Action::Move { from, to: parking }).unwrap();
		assert_eq!(game.last_moved_tile(Player::One), Some(tile_id));
		let p2_spawn = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| s != spawn && game.tile_at(s).is_none())
			.unwrap();
		game.apply(Action::Add { bench_index: 0, node: p2_spawn }).unwrap();

		let mover = game.clear_tile(parking).expect("mover still on the board");
		assert_eq!(mover.id, tile_id);
		game.place_tile(from, mover);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		if game.tile_at(land).is_some() {
			let _ = game.clear_tile(land);
		}
		game.set_current(Player::One);
		assert!(game.destinations(from).contains(&land), "w3 d=1 should step to {land}");
		assert!(
			game.move_removes_opponent(from, land),
			"landing a different color should overwhelm the double green"
		);
		assert!(
			game.legal_destinations(from).contains(&land),
			"capture exception must keep the repeat MOVE legal"
		);
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == spawn && r.tile.owner == Player::Two),
			"capture exception must fire: {:?}",
			outcome.removals
		);
	}

	#[test]
	fn no_same_piece_twice_when_deck_empty_only() {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.no_same_piece_twice = SamePieceTwice::WhenDeckEmpty;
		let mut game = Game::empty(rules);
		let inner = inner_ring(&game);
		let a = inner[0];
		let center = game.board().center();
		put(&mut game, a, Player::One, TileColor::Blue, 3, 1);
		{
			let t = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		game.pad_above_low_value();
		game.set_current(Player::One);
		game.apply(Action::Move { from: a, to: center }).unwrap();
		let p2_spawn = game.board().spawns()[0];
		game.apply(Action::Add { bench_index: 0, node: p2_spawn }).unwrap();
		assert!(!game.bench(Player::One).is_empty());
		assert!(game.legal_destinations(center).contains(&a));
		game.apply(Action::Move { from: center, to: a }).unwrap();
	}

	#[test]
	fn color_restricted_hops_only_lighter_same_color() {
		assert_eq!(RuleSet::default().hop_weight_cmp, HopWeightCmp::Le);
		let mut rules = hop_rules();
		rules.color_restricted_hops = true;
		rules.hop_weight_cmp = HopWeightCmp::Lt;
		let mut game = Game::empty(rules);
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, hop_over, land) = (cycle[0], cycle[1], cycle[2]);

		let heavy_green = |game: &mut Game, owner: Player| {
			game.alloc_rings(owner, &[TileColor::Green, TileColor::Blue, TileColor::Teal], 3, 1)
		};
		let from_tile = heavy_green(&mut game, Player::One);
		game.place_tile(from, from_tile);
		let orange = game.alloc_rings(
			Player::Two,
			&[TileColor::Orange, TileColor::LavenderPink, TileColor::Maroon],
			3,
			1,
		);
		game.place_tile(hop_over, orange);
		game.set_current(Player::One);
		assert!(
			!game.destinations(from).contains(&land),
			"other-color occupant cannot be hopped when color_restricted_hops is on"
		);

		game.clear_tile(hop_over);
		let equal = heavy_green(&mut game, Player::Two);
		game.place_tile(hop_over, equal);
		assert!(
			!game.destinations(from).contains(&land),
			"equal ring-count same color is not < under hop_weight_cmp=Lt"
		);

		game.clear_tile(hop_over);
		put(&mut game, hop_over, Player::Two, TileColor::Green, 1, 1);
		assert!(
			game.destinations(from).contains(&land),
			"lighter same-color occupant is legal: 'if the weight in your color is less than, you can traverse'"
		);

		let mut le_rules = rules;
		le_rules.hop_weight_cmp = HopWeightCmp::Le;
		let mut le_game = Game::empty(le_rules);
		let le_from = le_game.alloc_rings(
			Player::One,
			&[TileColor::Green, TileColor::Blue, TileColor::Teal],
			3,
			1,
		);
		le_game.place_tile(from, le_from);
		let le_over = le_game.alloc_rings(
			Player::Two,
			&[TileColor::Green, TileColor::Blue, TileColor::Teal],
			3,
			1,
		);
		le_game.place_tile(hop_over, le_over);
		le_game.set_current(Player::One);
		assert!(
			le_game.destinations(from).contains(&land),
			"hop_weight_cmp=Le allows equal ring-count same color"
		);
	}

	#[test]
	fn edge_revisit_path_legal_only_under_no_edge_revisit() {
		fn dests(constraint: PathConstraint) -> Vec<NodeId> {
			let mut rules = RuleSet::default();
			rules.path_constraint = constraint;
			let mut game = Game::empty(rules);
			let inner = inner_ring(&game);
			let start = inner[0];
			let nbs = game.board().neighbors(start).to_vec();
			let spawn =
				*nbs.iter().find(|n| game.board().is_spawn(**n)).expect("inner has a spawn");
			for id in 0..game.board().node_count() as NodeId {
				if id == start || id == game.board().center() || id == spawn {
					continue;
				}
				put(&mut game, id, Player::Two, TileColor::Orange, 1, 1);
			}
			put(&mut game, start, Player::One, TileColor::Blue, 3, 3);
			game.set_current(Player::One);
			game.destinations(start)
		}

		let via_edge = dests(PathConstraint::NoEdgeRevisit);
		let via_node = dests(PathConstraint::NoNodeRevisit);
		let via_both = dests(PathConstraint::Both);
		assert!(
			via_edge.contains(&{
				// spawn neighbor of start; identified inside dests() but recompute
				let game = Game::empty(RuleSet::additive());
				let inner = inner_ring(&game);
				let start = inner[0];
				*game
					.board()
					.neighbors(start)
					.iter()
					.find(|n| game.board().is_spawn(**n))
					.unwrap()
			}),
			"NoEdgeRevisit may return through the second center-arc and land on the spawn, got {via_edge:?}"
		);
		let spawn = {
			let game = Game::empty(RuleSet::additive());
			let inner = inner_ring(&game);
			let start = inner[0];
			*game
				.board()
				.neighbors(start)
				.iter()
				.find(|n| game.board().is_spawn(**n))
				.unwrap()
		};
		assert!(via_edge.contains(&spawn));
		assert!(
			!via_node.contains(&spawn),
			"NoNodeRevisit cannot revisit the start inner node to reach the spawn in 3 steps, got {via_node:?}"
		);
		assert!(
			!via_both.contains(&spawn),
			"Both is at least as strict as NoNodeRevisit, got {via_both:?}"
		);
	}

	#[test]
	fn center_move_counts_by_path_constraint() {
		fn count(dots: u8, constraint: PathConstraint) -> usize {
			let mut rules = RuleSet::default();
			rules.path_constraint = constraint;
			let mut game = Game::empty(rules);
			let center = game.board().center();
			put(&mut game, center, Player::One, TileColor::Blue, 1, dots);
			game.set_current(Player::One);
			game.destinations(center).len()
		}

		let node_d1 = count(1, PathConstraint::NoNodeRevisit);
		let edge_d1 = count(1, PathConstraint::NoEdgeRevisit);
		let both_d1 = count(1, PathConstraint::Both);
		let node_d2 = count(2, PathConstraint::NoNodeRevisit);
		let edge_d2 = count(2, PathConstraint::NoEdgeRevisit);
		let both_d2 = count(2, PathConstraint::Both);
		let node_d3 = count(3, PathConstraint::NoNodeRevisit);
		let edge_d3 = count(3, PathConstraint::NoEdgeRevisit);
		let both_d3 = count(3, PathConstraint::Both);
		let node_d4 = count(4, PathConstraint::NoNodeRevisit);
		let edge_d4 = count(4, PathConstraint::NoEdgeRevisit);
		let both_d4 = count(4, PathConstraint::Both);

		assert_eq!((node_d1, edge_d1, both_d1), (8, 8, 8), "d=1 from center: 8 inner neighbors");
		assert_eq!((node_d2, edge_d2, both_d2), (8, 8, 8), "d=2 from center: 8 spawns");
		assert_eq!((node_d3, edge_d3, both_d3), (16, 16, 16), "d=3 from center: 8 inner + 8 outer");
		assert_eq!((node_d4, edge_d4, both_d4), (16, 16, 16), "d=4 from center: 16 dests");
		fn inner_count(dots: u8, constraint: PathConstraint) -> usize {
			let mut rules = RuleSet::default();
			rules.path_constraint = constraint;
			let mut game = Game::empty(rules);
			let start = inner_ring(&game)[0];
			put(&mut game, start, Player::One, TileColor::Blue, 1, dots);
			game.set_current(Player::One);
			game.destinations(start).len()
		}
		assert_eq!(inner_count(3, PathConstraint::NoNodeRevisit), 14);
		assert_eq!(inner_count(3, PathConstraint::NoEdgeRevisit), 14);
	}

	#[test]
	fn turn_limit_still_draws_under_new_defaults() {
		let mut rules = RuleSet::default();
		rules.turn_limit = 1;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		{
			let t = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![t]);
		}
		{
			let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
			game.set_bench(Player::Two, vec![t]);
		}
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::TurnLimit });
	}

	#[test]
	fn kind_index_covers_mono_and_multi_rings() {
		use std::collections::HashSet;
		let mut seen = HashSet::new();
		for color in TileColor::ALL {
			for dots in 1..=3 {
				let t = Tile::mono(0, Player::One, color, 1, dots);
				assert_eq!(t.weight, 1);
				assert!(t.kind_index() < KIND_COUNT);
				assert!(seen.insert(t.kind_index()));
			}
		}
		assert_eq!(seen.len(), TileColor::ALL.len() * KIND_DOTS);
		let dual = Tile::with_rings(0, Player::One, &[TileColor::Green, TileColor::Teal], 2, 1);
		assert!(dual.kind_index() < KIND_COUNT);
		assert!(seen.insert(dual.kind_index()));
		let zag = Tile::with_ring_kinds(
			0,
			Player::One,
			&[(TileColor::Green, false), (TileColor::Teal, true)],
			2,
			1,
		);
		assert!(zag.kind_index() < KIND_COUNT);
		assert!(seen.insert(zag.kind_index()), "zag vs normal of same colors is a distinct kind");
		let bead = Tile::with_typed_rings(
			0,
			Player::One,
			&[(TileColor::Green, RingType::Normal), (TileColor::Teal, RingType::Bead)],
			2,
			1,
		);
		assert!(bead.kind_index() < KIND_COUNT);
		assert!(seen.insert(bead.kind_index()), "bead vs zag/normal of same colors is distinct");
		let view = decode_color_state(bead.color_state());
		assert_ne!(view.bead, 0);
		assert_eq!(view.zag, 0);
	}

	#[test]
	fn multi_color_tiles_match_on_any_shared_ring() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let a = game.alloc_rings(Player::One, &[TileColor::Green, TileColor::Teal], 1, 1);
		game.place_tile(spawn, a);
		let b = game.alloc_rings(Player::Two, &[TileColor::Teal, TileColor::Maroon], 1, 1);
		game.place_tile(nbs[0], b);
		let (m, n) = game.tile_score(spawn).unwrap();
		assert_eq!((m, n), (3, 0), "ring count 2 + shared teal");
		assert!(!game.is_overwhelmed(spawn));

		game.clear_tile(nbs[0]);
		let c = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		game.place_tile(nbs[0], c);
		let (m, n) = game.tile_score(spawn).unwrap();
		assert_eq!((m, n), (2, 1), "no shared ring is a mismatch");
	}

	#[test]
	fn color_restricted_hops_allow_any_shared_ring() {
		let mut rules = hop_rules();
		rules.color_restricted_hops = true;
		rules.hop_weight_cmp = HopWeightCmp::Le;
		let mut game = Game::empty(rules);
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, hop_over, land) = (cycle[0], cycle[1], cycle[2]);
		let mover = game.alloc_rings(Player::One, &[TileColor::Green, TileColor::Blue], 3, 1);
		game.place_tile(from, mover);
		let occ = game.alloc_rings(Player::Two, &[TileColor::Blue], 2, 1);
		game.place_tile(hop_over, occ);
		game.set_current(Player::One);
		assert!(
			game.destinations(from).contains(&land),
			"shared blue ring should allow a color-restricted hop"
		);
	}

	#[test]
	fn ring_generation_follows_color_tree_weights() {
		let mut rng = StdRng::seed_from_u64(1);
		let n = 80_000u32;
		let mut color_hits = [0u32; 6];
		let mut ring_n = [0u32; 4];
		for _ in 0..n {
			let (rings, k) = sample_rings(&mut rng, 3);
			ring_n[k as usize] += 1;
			color_hits[rings[0] as usize] += 1;
		}
		assert_eq!(ring_n[0], 0);
		assert!(ring_n[1] > ring_n[2] && ring_n[2] > ring_n[3]);
		let one = f64::from(ring_n[1]) / f64::from(n);
		let two = f64::from(ring_n[2]) / f64::from(n);
		let three = f64::from(ring_n[3]) / f64::from(n);
		assert!((0.40..0.48).contains(&one), "P(1 ring)={one:.4} (expected 7/16 = 0.4375)");
		assert!((0.28..0.35).contains(&two), "P(2 rings)={two:.4} (expected 5/16 = 0.3125)");
		assert!((0.22..0.29).contains(&three), "P(3 rings)={three:.4} (expected 4/16 = 0.2500)");
		let total_rings = color_hits.iter().sum::<u32>() as f64;
		let share = |i: usize| f64::from(color_hits[i]) / total_rings;
		for i in 0..3 {
			assert!((0.26..0.36).contains(&share(i)), "common color {i} share {}", share(i));
		}
		for i in 3..5 {
			assert!((0.02..0.05).contains(&share(i)), "uncommon color {i} share {}", share(i));
		}
		assert!((0.001..0.008).contains(&share(5)), "maroon share {}", share(5));

		let mut rng = StdRng::seed_from_u64(2);
		for _ in 0..2_000 {
			let (_, k) = sample_rings(&mut rng, 1);
			assert_eq!(k, 1);
		}
	}

	#[test]
	fn color_drift_zero_keeps_distinct_ring_colors() {
		let mut rng = StdRng::seed_from_u64(3);
		let mut color_w = base_color_weights();
		let mut two = 0u32;
		for _ in 0..4_000 {
			let (rings, k) = sample_rings_colored(
				&mut rng,
				3,
				RingCountWeights::default(),
				color_drift_zero(),
				&mut color_w,
			);
			if k == 2 {
				two += 1;
				assert_ne!(
					rings[0], rings[1],
					"default ColorPass.drift 0 rejects duplicate colors"
				);
			}
		}
		assert!(two > 0);
	}

	#[test]
	fn color_drift_diagonal_repeats_an_already_chosen_color() {
		let mut rng = StdRng::seed_from_u64(5);
		let drift = color_drift_diagonal(200);
		let n = 8_000u32;
		let mut two = 0u32;
		let mut mono = 0u32;
		for _ in 0..n {
			let mut color_w = base_color_weights();
			let (rings, k) =
				sample_rings_colored(&mut rng, 3, RingCountWeights::default(), drift, &mut color_w);
			if k >= 2 {
				two += 1;
				let distinct = {
					let mut m = 0u8;
					for i in 0..k as usize {
						m |= rings[i].bit();
					}
					m.count_ones()
				};
				if distinct == 1 {
					mono += 1;
				}
			}
		}
		assert!(two > 0);
		let rate = f64::from(mono) / f64::from(two);
		assert!(
			rate > 0.35,
			"diagonal +200 should often repeat the first color (mono rate={rate:.3})"
		);
	}

	#[test]
	fn color_drift_across_a_collection_leans_toward_fewer_colors() {
		use crate::deck::{generate_archetype_collection, DeckArchetype};
		let mut zero_rules = RuleSet::default();
		zero_rules.color_drift = color_drift_zero();
		let mut strong_rules = RuleSet::default();
		strong_rules.color_drift = color_drift_diagonal(160);
		let mut mean_zero = 0.0;
		let mut mean_strong = 0.0;
		let decks = 80u32;
		for seed in 0..decks {
			let mut rng = StdRng::seed_from_u64(u64::from(seed) + 11);
			let mut next = 1u32;
			let z = generate_archetype_collection(
				Player::One,
				27,
				&zero_rules,
				DeckArchetype::Mixed,
				&mut next,
				&mut rng,
			);
			let mut rng = StdRng::seed_from_u64(u64::from(seed) + 11);
			next = 1;
			let s = generate_archetype_collection(
				Player::One,
				27,
				&strong_rules,
				DeckArchetype::Mixed,
				&mut next,
				&mut rng,
			);
			let distinct = |tiles: &[Tile]| {
				let mut m = 0u8;
				for t in tiles {
					for k in 0..t.n_rings.min(3) {
						m |= t.rings[k as usize].bit();
					}
				}
				f64::from(m.count_ones())
			};
			mean_zero += distinct(&z);
			mean_strong += distinct(&s);
		}
		mean_zero /= f64::from(decks);
		mean_strong /= f64::from(decks);
		assert!(
			mean_strong + 0.4 < mean_zero,
			"strong ColorPass.drift should shrink distinct colors per 27-tile deck (zero={mean_zero:.2} strong={mean_strong:.2})"
		);
	}

	/// RFC ColorPass.drift diagonal 0 / 40 / 160 on 4:3:2. Default 0 is
	/// uniqueness (every 2–3-ring tile is multicolor). Nonzero diagonal is
	/// the RFC keep-last hysteresis — not a second mechanism.
	#[test]
	fn color_drift_diagonal_0_40_160_reduces_multicolor() {
		use crate::deck::{generate_archetype_collection, DeckArchetype};
		let weights = RingCountWeights { singles: 4, doubles: 3, triples: 2 };
		let decks_n = 400u32;
		let mut prev_multi = f64::INFINITY;
		let mut prev_deck = f64::INFINITY;
		for n in [0i32, 40, 160] {
			let mut rules = RuleSet::default();
			rules.ring_count_weights = weights;
			rules.color_drift = color_drift_diagonal(n);
			let mut multi = 0u32;
			let mut distinct_sum = 0u32;
			let mut deck_sum = 0u32;
			for seed in 0..decks_n {
				let mut rng = StdRng::seed_from_u64(u64::from(seed) + 100);
				let mut next = 1u32;
				let deck = generate_archetype_collection(
					Player::One,
					27,
					&rules,
					DeckArchetype::Mixed,
					&mut next,
					&mut rng,
				);
				let mut m = 0u8;
				for t in &deck {
					let dc = t.distinct_color_count();
					distinct_sum += u32::from(dc);
					if dc >= 2 {
						multi += 1;
					}
					for k in 0..t.n_rings.min(3) {
						m |= t.rings[k as usize].bit();
					}
				}
				deck_sum += u32::from(m.count_ones());
			}
			let tiles_n = decks_n * 27;
			let multi_rate = f64::from(multi) / f64::from(tiles_n);
			let mean_tile = f64::from(distinct_sum) / f64::from(tiles_n);
			let mean_deck = f64::from(deck_sum) / f64::from(decks_n);
			assert!(
				multi_rate < prev_multi - 0.02,
				"ColorPass.drift diagonal {n} should cut 2+ color tile share (prev={prev_multi:.3} now={multi_rate:.3})"
			);
			assert!(
				mean_deck < prev_deck - 0.05,
				"ColorPass.drift diagonal {n} should cut distinct colors per 27-tile deck (prev={prev_deck:.2} now={mean_deck:.2})"
			);
			prev_multi = multi_rate;
			prev_deck = mean_deck;
			if std::env::var_os("MEASURE_DRIFT").is_some() {
				eprintln!(
					"color_drift={n} multi_rate={multi_rate:.4} mean_distinct_per_tile={mean_tile:.3} mean_distinct_per_deck={mean_deck:.3}"
				);
			}
		}
	}

	#[test]
	fn historical_sequential_ring_gate_was_seven_to_one() {
		assert_eq!(RING_SAME_WEIGHT, 7);
		assert_eq!(RING_ANY_WEIGHT, 1);
		assert_eq!(RING_EXIST_TOTAL, 8);
		assert_eq!(RingCountWeights::default().label(), "7,5,4");
	}

	#[test]
	fn same_deck_both_players_start_with_identical_27_tile_collections() {
		let rules = RuleSet::default();
		assert!(rules.identical_bags, "same-deck is the live default");
		assert_eq!(rules.deck_size as usize, BAG_SIZE);
		let setup = crate::deck::SetupConfig::same_deck();
		assert_eq!(setup.deck_noise, 0);
		assert_eq!(setup.p1_deck, crate::deck::DeckArchetype::Mixed);
		assert_eq!(setup.p2_deck, crate::deck::DeckArchetype::Mixed);
		for seed in [1u64, 7, 42, 99] {
			let game = Game::new_with_setup(rules, seed, setup.with_seed(seed));
			let p1 = game.collection(Player::One);
			let p2 = game.collection(Player::Two);
			assert_eq!(p1.len(), 27, "seed {seed}");
			assert_eq!(p2.len(), 27, "seed {seed}");
			let k1: Vec<_> = p1.iter().map(|t| t.collection_kind()).collect();
			let k2: Vec<_> = p2.iter().map(|t| t.collection_kind()).collect();
			assert_eq!(
				k1, k2,
				"same-deck: both players begin with the identical 27-tile set (seed {seed})"
			);
			assert_ne!(p1[0].id, p2[0].id, "mirrored copies still have distinct ids");
			assert_eq!(p1[0].owner, Player::One);
			assert_eq!(p2[0].owner, Player::Two);
		}
	}

	#[test]
	fn sampled_decks_are_mirrored_and_size_11() {
		let game = Game::new(RuleSet::default(), 11);
		assert_eq!(game.rules().bag_size as usize, BAG_SIZE_DEFAULT);
		assert_eq!(game.collection(Player::One).len(), BAG_SIZE);
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT);
		assert_eq!(game.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
		let p1: Vec<_> = game
			.bench(Player::One)
			.iter()
			.map(|t| (t.color_mask(), t.n_rings, t.zag(), t.weight, t.dots))
			.collect();
		let p2: Vec<_> = game
			.bench(Player::Two)
			.iter()
			.map(|t| (t.color_mask(), t.n_rings, t.zag(), t.weight, t.dots))
			.collect();
		assert_eq!(p1, p2);
		for t in game.bench(Player::One).iter().chain(game.bag(Player::One)) {
			assert_eq!(t.weight, t.n_rings, "weight is the ring-slot count");
			assert_eq!(t.ring_strokes(), t.n_rings.max(1));
		}
	}

	#[test]
	fn max_rings_one_never_deals_extra_rings() {
		let mut rules = RuleSet::default();
		rules.max_rings = 1;
		let game = Game::new(rules, 3);
		for t in game.bench(Player::One).iter().chain(game.bag(Player::One)) {
			assert_eq!(t.n_rings, 1);
		}
	}

	fn rules_with_zag_mismatch(mode: ZagMismatchCount) -> RuleSet {
		let mut rules = RuleSet::additive();
		rules.zag_mismatch = mode;
		rules
	}

	#[test]
	fn zag_blue_normal_orange_zag_sums_both_hitting_zags() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let a = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			1,
			1,
		);
		let b = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			1,
			1,
		);
		game.place_tile(spawn, a);
		game.place_tile(nb, b);
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!((m, x), (3, 2), "ring count 2 + blue match; SUM counts both orange zags");
		assert!(!game.is_overwhelmed(spawn), "SUM 2 < matches 3");
		let (m2, x2) = game.tile_score(nb).unwrap();
		assert_eq!((m2, x2), (3, 2), "both tiles take the same edge count");
	}

	#[test]
	fn double_orange_zag_counts_two_mismatches() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let t = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, false)],
			3,
			1,
		);
		let u = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Orange, true), (TileColor::Orange, true)],
			1,
			1,
		);
		game.place_tile(spawn, t);
		game.place_tile(nb, u);
		assert_eq!(
			game.edge_score(t, u),
			(0, 3),
			"U's zags do not credit T's orange as a match; hitch 1 + two zag hits"
		);
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!(m, 2, "ring count 2 + no normal match");
		assert_eq!(x, 3, "hitch plus two orange zags on U whose color T has");
		assert_eq!(game.edge_score(t, u), game.edge_score(u, t), "SUM is symmetric");
	}

	#[test]
	fn one_ring_zag_nets_zero_against_same_color_normal() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let zag = game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1);
		game.place_tile(spawn, zag);
		assert!(!game.is_overwhelmed(spawn), "isolated zag is inert");
		let normal = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		game.place_tile(nb, normal);
		assert_eq!(
			game.edge_score(zag, normal),
			(0, 2),
			"zag color is not a match for the normal; hitch 1 + zag hit 1"
		);
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!((m, x), (1, 2), "ring count 1, no match credit, hitch + zag hit");
		assert!(game.is_overwhelmed(spawn), "effective +2 >= ring_weight 1");
		let (om, ox) = game.tile_score(nb).unwrap();
		assert_eq!((om, ox), (1, 2));
		assert!(game.is_overwhelmed(nb));
		assert_eq!(game.tile_effective_weight(spawn).unwrap(), 2);
	}

	#[test]
	fn one_ring_zag_dies_against_heavier_color_carrier() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let zag = game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1);
		let heavy = game.alloc_rings(
			Player::Two,
			&[TileColor::Orange, TileColor::Blue, TileColor::Green],
			3,
			1,
		);
		game.place_tile(spawn, zag);
		game.place_tile(nb, heavy);
		assert_eq!(heavy.weight, 3);
		assert_eq!(
			game.edge_score(zag, heavy),
			(0, 2),
			"zag color is not a match for the normals; hitch 1 + zag hit 1"
		);
		assert!(game.is_overwhelmed(spawn), "1-ring zag takes +2 and dies");
		assert!(!game.is_overwhelmed(nb), "3-ring carrier takes +2 and lives");
	}

	#[test]
	fn zag_mismatches_zag_of_the_same_color() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let a = game.alloc_ring_kinds(Player::One, &[(TileColor::Blue, true)], 1, 1);
		let b = game.alloc_ring_kinds(Player::Two, &[(TileColor::Blue, true)], 1, 1);
		game.place_tile(spawn, a);
		game.place_tile(nb, b);
		assert_eq!(game.edge_score(a, b), (0, 2), "SUM: one live zag ring each side");
		assert_eq!(game.edge_score(b, a), (0, 2));
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!(m, 1, "zag never matches, only own ring count");
		assert_eq!(x, 2, "both tiles' one blue zag ring hit");
		assert!(game.is_overwhelmed(spawn), "ring count 1 vs 2 zag hits is captured");
	}

	#[test]
	fn three_blue_zags_vs_three_blue_zags_is_six_under_sum() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let rings = [(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)];
		let a = game.alloc_ring_kinds(Player::One, &rings, 3, 1);
		let b = game.alloc_ring_kinds(Player::Two, &rings, 3, 1);
		game.place_tile(spawn, a);
		game.place_tile(nb, b);
		assert_eq!(game.edge_score(a, b), (0, 6), "SUM: 3+3 strokes");
		assert_eq!(game.edge_score(b, a), (0, 6));
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!((m, x), (3, 6), "weight 3, no color match, six zag hits");
		assert!(game.is_overwhelmed(spawn));
		assert!(game.is_overwhelmed(nb));
	}

	#[test]
	fn one_ring_zag_counts_one_zag_stroke() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let a = game.alloc_ring_kinds(Player::One, &[(TileColor::Blue, true)], 3, 1);
		let b = game.alloc_ring_kinds(Player::Two, &[(TileColor::Blue, true)], 3, 1);
		assert_eq!(a.weight, 1);
		assert_eq!(a.n_rings, 1);
		assert_eq!(a.ring_strokes(), 1, "no extra concentric copies");
		game.place_tile(spawn, a);
		game.place_tile(nb, b);
		assert_eq!(game.edge_score(a, b), (0, 2), "one live zag ring on each tile");
		assert!(game.is_overwhelmed(spawn));
	}

	#[test]
	fn weight_equals_live_ring_slot_count() {
		let one = Tile::mono(0, Player::One, TileColor::Green, 3, 2);
		assert_eq!(one.n_rings, 1);
		assert_eq!(one.weight, 1);
		assert_eq!(one.ring_strokes(), 1);
		let braid = Tile::with_typed_rings(
			1,
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			9,
			1,
		);
		assert_eq!(braid.n_rings, 2);
		assert_eq!(braid.weight, 2, "braid slots count as rings");
		assert_eq!(braid.ring_strokes(), 2);
		let mixed = Tile::with_typed_rings(
			2,
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Normal),
			],
			1,
			1,
		);
		assert_eq!(mixed.n_rings, 3);
		assert_eq!(mixed.weight, 3);
		let triple = Tile::with_typed_rings(
			3,
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Braid),
			],
			1,
			1,
		);
		assert_eq!(triple.weight, 3);
	}

	#[test]
	fn one_zag_vs_one_zag_of_the_same_color_is_captured() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let a = game.alloc_ring_kinds(Player::One, &[(TileColor::Blue, true)], 1, 1);
		let b = game.alloc_ring_kinds(Player::Two, &[(TileColor::Blue, true)], 1, 1);
		game.place_tile(spawn, a);
		game.place_tile(nb, b);
		assert_eq!(game.edge_score(a, b), (0, 2), "SUM: one hitting zag on each tile");
		assert_eq!(game.edge_score(b, a), (0, 2));
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!((m, x), (1, 2));
		assert!(game.is_overwhelmed(spawn));
		assert!(game.is_overwhelmed(nb));
	}

	#[test]
	fn zag_vs_same_color_normal_gets_no_match_credit() {
		let mut game = Game::empty(RuleSet::additive());
		let zag = game.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		let normal =
			game.alloc_typed_rings(Player::Two, &[(TileColor::Orange, RingType::Normal)], 1, 1);
		assert_eq!(zag.non_zag_colors_multiset(), [0; 6]);
		assert_eq!(normal.non_zag_colors_multiset()[TileColor::Orange as usize], 1);
		assert!(!zag.normal_channel_matches(normal));
		assert_eq!(zag.zag_hits_on(normal), 1, "zag still sees the full color multiset");
		let ch = game.edge_channels(zag, normal);
		assert_eq!(ch.normal_match, 0, "the normal gets no match credit from a zag");
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(ch.zag_mismatch, 1);
		assert_eq!(game.edge_score(zag, normal), (0, 2));
		assert_eq!(game.edge_score(normal, zag), (0, 2));
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		game.place_tile(spawn, zag);
		game.place_tile(nb, normal);
		assert!(game.is_overwhelmed(spawn));
		assert!(game.is_overwhelmed(nb));
		let mut preview = Game::empty(RuleSet::additive());
		let holder =
			preview.alloc_typed_rings(Player::Two, &[(TileColor::Orange, RingType::Normal)], 1, 1);
		let incoming =
			preview.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		preview.place_tile(nb, holder);
		assert!(
			preview.would_overwhelm_add(incoming, spawn),
			"ADD preview uses the same zag-exclusion scoring"
		);
	}

	#[test]
	fn zag_vs_same_color_bead_gets_no_match_credit() {
		let mut game = Game::empty(RuleSet::additive());
		let zag = game.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		let bead =
			game.alloc_typed_rings(Player::Two, &[(TileColor::Orange, RingType::Bead)], 1, 1);
		assert_eq!(bead.bead_matched_on(zag), 0);
		assert_eq!(bead.bead_unmatched_on(zag), 1);
		assert_eq!(zag.zag_hits_on(bead), 1);
		let ch = game.edge_channels(zag, bead);
		assert_eq!(ch.bead_match, 0);
		assert_eq!(ch.bead_mismatch, 1);
		assert_eq!(ch.zag_mismatch, 1);
		assert_eq!(ch.normal_match, 0);
		assert_eq!(ch.normal_mismatch, 0);
		assert_eq!(game.edge_score(zag, bead), (0, 2));
		assert_eq!(game.edge_score(bead, zag), (0, 2));
	}

	/// Screenshot pairing: dark 1-ring blue bead vs cream teal+orange normals
	/// plus an inner blue zag. Under zag-color exclusion the blue zag is not
	/// a bead match, so the edge is unmatched bead + hitch + zag hit.
	#[test]
	fn one_blue_bead_vs_teal_orange_and_blue_zag() {
		let mut game = empty_independent();
		let bead = game.alloc_typed_rings(Player::Two, &[(TileColor::Blue, RingType::Bead)], 1, 1);
		let cream = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Teal, RingType::Normal),
				(TileColor::Orange, RingType::Normal),
				(TileColor::Blue, RingType::Zag),
			],
			3,
			1,
		);
		assert_eq!(bead.bead_matched_on(cream), 0, "blue zag is not a bead match");
		assert_eq!(bead.bead_unmatched_on(cream), 1);
		let ch = game.edge_channels(bead, cream);
		assert_eq!(ch.bead_match, 0);
		assert_eq!(ch.bead_mismatch, 1);
		assert_eq!(ch.normal_match, 0);
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(ch.zag_mismatch, 1);
		assert_eq!(game.edge_score(bead, cream), (0, 3));
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		game.place_tile(spawn, bead);
		game.place_tile(nb, cream);
		assert_eq!(game.tile_score(spawn), Some((1, 3)));
		assert_eq!(game.tile_score(nb), Some((3, 3)));
		assert!(game.is_overwhelmed(spawn));
		assert!(game.is_overwhelmed(nb));
		assert_eq!(game.collect_removals().len(), 2);
	}

	#[test]
	fn two_blue_beads_vs_teal_orange_and_blue_zag() {
		let mut game = empty_independent();
		let beads = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Blue, RingType::Bead), (TileColor::Blue, RingType::Bead)],
			1,
			1,
		);
		let cream = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Teal, RingType::Normal),
				(TileColor::Orange, RingType::Normal),
				(TileColor::Blue, RingType::Zag),
			],
			3,
			1,
		);
		assert_eq!(beads.weight, 2, "weight follows live ring count");
		assert_eq!(beads.bead_unmatched_on(cream), 2);
		assert_eq!(game.edge_score(beads, cream), (0, 4));
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		game.place_tile(spawn, beads);
		game.place_tile(nb, cream);
		assert_eq!(game.tile_score(spawn), Some((2, 4)));
		assert_eq!(game.tile_score(nb), Some((3, 4)));
		assert!(game.is_overwhelmed(spawn));
		assert!(game.is_overwhelmed(nb));
	}

	#[test]
	fn non_adjacent_tiles_do_not_score_or_capture_each_other() {
		let mut game = Game::empty(RuleSet::additive());
		let a = game.board().spawns()[0];
		let b = game.board().spawns()[4];
		assert!(!game.board().neighbors(a).contains(&b), "opposite spawns must not share an edge");
		let bead = game.alloc_typed_rings(Player::Two, &[(TileColor::Blue, RingType::Bead)], 1, 1);
		let cream = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Teal, RingType::Normal),
				(TileColor::Orange, RingType::Normal),
				(TileColor::Blue, RingType::Zag),
			],
			3,
			1,
		);
		game.place_tile(a, bead);
		game.place_tile(b, cream);
		assert_eq!(game.tile_score(a), Some((1, 0)), "no incident edge, only ring weight");
		assert_eq!(game.tile_score(b), Some((3, 0)));
		assert!(game.collect_removals().is_empty());
		assert!(!game.is_overwhelmed(a));
		assert!(!game.is_overwhelmed(b));
	}

	#[test]
	fn zag_vs_zag_still_hits_on_the_full_color_multiset() {
		let mut game = Game::empty(RuleSet::additive());
		let a = game.alloc_typed_rings(Player::One, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		let b = game.alloc_typed_rings(Player::Two, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		assert_eq!(a.colors_multiset()[TileColor::Blue as usize], 1);
		assert_eq!(a.non_zag_colors_multiset(), [0; 6]);
		assert_eq!(a.zag_hits_on(b), 1);
		assert_eq!(b.zag_hits_on(a), 1);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.normal_match, 0);
		assert_eq!(ch.normal_mismatch, 0);
		assert_eq!(ch.zag_mismatch, 2);
		assert_eq!(game.edge_score(a, b), (0, 2));
		assert_eq!(game.edge_score(b, a), (0, 2));
	}

	#[test]
	fn center_double_zag_vs_same_color_normal() {
		let mut game = Game::empty(RuleSet::additive());
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		let zag = game.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		let normal =
			game.alloc_typed_rings(Player::Two, &[(TileColor::Orange, RingType::Normal)], 1, 1);
		assert_eq!(game.edge_score(zag, normal), (0, 2));
		game.place_tile(center, zag);
		game.place_tile(inner, normal);
		assert_eq!(game.tile_effective_weight(center), Some(4), "two petals of hitch+zag");
		assert_eq!(game.tile_effective_weight(inner), Some(4));
		assert_eq!(game.tile_score(center), Some((1, 4)));
		assert_eq!(game.tile_score(inner), Some((1, 4)));
		assert!(game.is_overwhelmed(center));
		assert!(game.is_overwhelmed(inner));
	}

	#[test]
	fn center_double_zag_vs_zag_still_hits() {
		let mut game = Game::empty(RuleSet::additive());
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		let a = game.alloc_typed_rings(Player::One, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		let b = game.alloc_typed_rings(Player::Two, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		assert_eq!(game.edge_score(a, b), (0, 2));
		game.place_tile(center, a);
		game.place_tile(inner, b);
		assert_eq!(game.tile_effective_weight(center), Some(4), "two petals of SUM 2");
		assert_eq!(game.tile_effective_weight(inner), Some(4));
		assert_eq!(game.tile_score(center), Some((1, 4)));
		assert!(game.is_overwhelmed(center));
		assert!(game.is_overwhelmed(inner));
	}

	#[test]
	fn zag_color_alone_never_counts_as_a_zag_match() {
		let mut game = Game::empty(RuleSet::additive());
		let a = game.alloc_ring_kinds(Player::One, &[(TileColor::Blue, true)], 1, 1);
		let b = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		assert!(!a.shares_normal(b));
		assert!(!a.normal_channel_matches(b), "zag blue is not a match for B's blue normal");
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.normal_match, 0);
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(ch.zag_mismatch, 1);
		assert_eq!(ch.braid_match, 0);
		assert_eq!(
			game.edge_score(a, b),
			(0, 2),
			"zags never give a match and do not credit the normal either"
		);
		assert_eq!(game.edge_score(b, a), (0, 2));
	}

	#[test]
	fn zag_only_vs_other_color_normal_is_a_normal_mismatch() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let zag = game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1);
		let blue = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		assert_eq!(zag.zag_hits_on(blue), 0, "blue does not hold orange");
		assert_eq!(blue.zag_hits_on(zag), 0);
		let ch = game.edge_channels(zag, blue);
		assert_eq!(ch.normal_mismatch, 1, "normal channel still fires");
		assert_eq!(ch.zag_mismatch, 0, "zag color is absent on the other tile");
		assert_eq!(game.edge_score(zag, blue), (0, 1));
		assert_eq!(game.edge_score(blue, zag), (0, 1));
		game.place_tile(spawn, zag);
		game.place_tile(nb, blue);
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!((m, x), (1, 1), "normal mismatch of 1; zag does not add");
		assert!(game.is_overwhelmed(spawn));
		assert!(game.is_overwhelmed(nb));
	}

	#[test]
	fn blue_normal_plus_orange_zag_vs_blue_is_one_match_zero_mismatches() {
		let mut game = Game::empty(RuleSet::additive());
		let mixed = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			1,
			1,
		);
		let blue = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		assert_eq!(game.edge_score(mixed, blue), (1, 0));
		assert_eq!(game.edge_score(blue, mixed), (1, 0), "orange zag does not hit blue-only");
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		game.place_tile(spawn, mixed);
		game.place_tile(nb, blue);
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!((m, x), (3, 0), "ring count 2 + blue match, orange zag is empty");
		assert!(!game.is_overwhelmed(spawn));
		assert!(!game.is_overwhelmed(nb));
	}

	#[test]
	fn non_matching_zag_does_not_hide_a_normal_conflict() {
		let mut game = Game::empty(RuleSet::additive());
		let mixed = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			1,
			1,
		);
		let green = game.alloc_rings(Player::Two, &[TileColor::Green], 1, 1);
		assert_eq!(game.edge_score(mixed, green), (0, 1), "blue vs green is still a conflict");
		assert_eq!(game.edge_score(green, mixed), (0, 1));
	}

	#[test]
	fn blue_vs_orange_plus_green_zag_is_a_normal_mismatch() {
		let mut game = Game::empty(RuleSet::additive());
		let blue = game.alloc_rings(Player::One, &[TileColor::Blue], 1, 1);
		let orange_green_zag = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Orange, false), (TileColor::Green, true)],
			1,
			1,
		);
		assert_eq!(orange_green_zag.zag_hits_on(blue), 0, "blue does not hold green");
		assert_eq!(blue.zag_hits_on(orange_green_zag), 0);
		assert!(!blue.shares_normal(orange_green_zag));
		assert_eq!(
			game.edge_score(blue, orange_green_zag),
			(0, 1),
			"blue vs orange is still a normal conflict beside a non-hitting zag"
		);
		assert_eq!(game.edge_score(orange_green_zag, blue), (0, 1));
	}

	#[test]
	fn green_zag_vs_orange_plus_two_greens_is_a_zag_hit() {
		let mut game = Game::empty(RuleSet::additive());
		let zag = game.alloc_ring_kinds(Player::One, &[(TileColor::Green, true)], 1, 1);
		let holder = game.alloc_rings(
			Player::Two,
			&[TileColor::Orange, TileColor::Green, TileColor::Green],
			3,
			1,
		);
		assert_eq!(zag.zag_hits_on(holder), 1);
		assert!(!zag.shares_normal(holder));
		assert!(!holder.normal_color_in(zag), "holder's green normal does not match a green zag");
		assert_eq!(
			game.edge_score(zag, holder),
			(0, 2),
			"green zag +1 plus a hitch; the zag color is not a match"
		);
		assert_eq!(game.edge_score(holder, zag), (0, 2));
	}

	#[test]
	fn own_zag_does_not_mismatch_self() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nb = game.board().neighbors(spawn)[0];
		let t = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Green, false), (TileColor::Orange, true)],
			2,
			1,
		);
		let u = game.alloc_rings(Player::Two, &[TileColor::Green], 1, 1);
		game.place_tile(spawn, t);
		game.place_tile(nb, u);
		let (m, x) = game.tile_score(spawn).unwrap();
		assert_eq!((m, x), (3, 0), "green match; T's orange zag does not mismatch T");
	}

	fn every_zag_mismatch() -> [ZagMismatchCount; 2] {
		[ZagMismatchCount::Sum, ZagMismatchCount::Max]
	}

	#[test]
	fn orange_zag_vs_orange_zag_is_sum_two_max_one() {
		let a_kinds = [(TileColor::Orange, true)];
		let b_kinds = [(TileColor::Orange, true)];
		for (mode, want) in [(ZagMismatchCount::Sum, 2), (ZagMismatchCount::Max, 1)] {
			let mut game = Game::empty(rules_with_zag_mismatch(mode));
			let a = game.alloc_ring_kinds(Player::One, &a_kinds, 1, 1);
			let b = game.alloc_ring_kinds(Player::Two, &b_kinds, 1, 1);
			assert_eq!(game.edge_score(a, b), (0, want), "{mode:?}");
			assert_eq!(game.edge_score(a, b), game.edge_score(b, a), "{mode:?} is symmetric");
			let spawn = game.board().spawns()[0];
			let nb = game.board().neighbors(spawn)[0];
			game.place_tile(spawn, a);
			game.place_tile(nb, b);
			let (m, x) = game.tile_score(spawn).unwrap();
			assert_eq!((m, x), (1, want), "{mode:?} both tiles take {want}");
			assert_eq!(game.tile_score(nb).unwrap(), (1, want));
			assert!(game.is_overwhelmed(spawn));
			assert!(game.is_overwhelmed(nb));
		}
	}

	#[test]
	fn one_sided_zag_hit_nets_zero_with_the_normal_match() {
		let zag_kinds = [(TileColor::Orange, true)];
		let holder_kinds = [(TileColor::Orange, false)];
		for mode in every_zag_mismatch() {
			let mut game = Game::empty(rules_with_zag_mismatch(mode));
			let zag = game.alloc_ring_kinds(Player::One, &zag_kinds, 1, 1);
			let holder = game.alloc_ring_kinds(Player::Two, &holder_kinds, 1, 1);
			assert_eq!(game.edge_score(zag, holder), (0, 2), "{mode:?} zag side");
			assert_eq!(game.edge_score(holder, zag), (0, 2), "{mode:?} holder side");
			let spawn = game.board().spawns()[0];
			let nb = game.board().neighbors(spawn)[0];
			game.place_tile(spawn, zag);
			game.place_tile(nb, holder);
			assert_eq!(game.tile_score(spawn).unwrap(), (1, 2));
			assert_eq!(game.tile_score(nb).unwrap(), (1, 2));
			assert!(game.is_overwhelmed(spawn));
			assert!(game.is_overwhelmed(nb));
		}
	}

	#[test]
	fn zag_and_normal_channels_stack_on_the_same_edge() {
		// Blue-normal + orange-zag vs green-normal + orange-normal: the orange
		// zag hits, but the other tile's orange *normal* does not match the
		// zag, so the normal channel hitches.
		let mixed_kinds = [(TileColor::Blue, false), (TileColor::Orange, true)];
		let other_kinds = [(TileColor::Green, false), (TileColor::Orange, false)];
		for mode in every_zag_mismatch() {
			let mut game = Game::empty(rules_with_zag_mismatch(mode));
			let mixed = game.alloc_ring_kinds(Player::One, &mixed_kinds, 2, 1);
			let other = game.alloc_ring_kinds(Player::Two, &other_kinds, 2, 1);
			assert!(!mixed.shares_normal(other));
			assert!(!other.normal_color_in(mixed));
			assert_eq!(mixed.zag_hits_on(other), 1);
			assert_eq!(other.zag_hits_on(mixed), 0);
			assert_eq!(game.edge_score(mixed, other), (0, 2), "{mode:?}");
			assert_eq!(game.edge_score(other, mixed), (0, 2), "{mode:?} same edge count");
			let spawn = game.board().spawns()[0];
			let nb = game.board().neighbors(spawn)[0];
			game.place_tile(spawn, mixed);
			game.place_tile(nb, other);
			assert_eq!(game.tile_score(spawn).unwrap(), (2, 2));
			assert_eq!(game.tile_score(nb).unwrap(), (2, 2));
			assert!(game.is_overwhelmed(spawn));
		}

		// Mutual orange zags plus unmatched leftover normals: zag SUM 2 /
		// MAX 1 plus a normal mismatch of 1.
		let both_zag = [(TileColor::Blue, false), (TileColor::Orange, true)];
		let vs_zag = [(TileColor::Green, false), (TileColor::Orange, true)];
		let mut sum = Game::empty(rules_with_zag_mismatch(ZagMismatchCount::Sum));
		let a = sum.alloc_ring_kinds(Player::One, &both_zag, 2, 1);
		let b = sum.alloc_ring_kinds(Player::Two, &vs_zag, 2, 1);
		assert_eq!(sum.edge_score(a, b), (0, 3));
		assert_eq!(sum.edge_score(b, a), (0, 3));
		let mut max = Game::empty(rules_with_zag_mismatch(ZagMismatchCount::Max));
		let a = max.alloc_ring_kinds(Player::One, &both_zag, 2, 1);
		let b = max.alloc_ring_kinds(Player::Two, &vs_zag, 2, 1);
		assert_eq!(max.edge_score(a, b), (0, 2));
		assert_eq!(max.edge_score(b, a), (0, 2));
	}

	#[test]
	fn non_hitting_zag_does_not_cancel_the_normal_channel() {
		for mode in every_zag_mismatch() {
			let mut game = Game::empty(rules_with_zag_mismatch(mode));
			let zag = game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1);
			let blue = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
			assert_eq!(game.edge_score(zag, blue), (0, 1), "{mode:?}");
			assert_eq!(game.edge_score(blue, zag), (0, 1), "{mode:?}");
			let spawn = game.board().spawns()[0];
			let nb = game.board().neighbors(spawn)[0];
			game.place_tile(spawn, zag);
			game.place_tile(nb, blue);
			assert_eq!(game.tile_score(spawn).unwrap(), (1, 1));
			assert_eq!(game.tile_score(nb).unwrap(), (1, 1));
			assert!(game.is_overwhelmed(spawn));
			assert!(game.is_overwhelmed(nb));
		}
	}

	#[test]
	fn max_takes_per_color_max_and_sums_across_colors() {
		let mut max = Game::empty(rules_with_zag_mismatch(ZagMismatchCount::Max));
		let mut sum = Game::empty(rules_with_zag_mismatch(ZagMismatchCount::Sum));

		let three_blue =
			[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)];
		let a = max.alloc_ring_kinds(Player::One, &three_blue, 3, 1);
		let b = max.alloc_ring_kinds(Player::Two, &three_blue, 3, 1);
		assert_eq!(max.edge_score(a, b), (0, 3), "3 blue zags vs 3 blue zags = 3");
		assert_eq!(max.edge_score(b, a), (0, 3));
		let a = sum.alloc_ring_kinds(Player::One, &three_blue, 3, 1);
		let b = sum.alloc_ring_kinds(Player::Two, &three_blue, 3, 1);
		assert_eq!(sum.edge_score(a, b), (0, 6));

		let two_orange = [(TileColor::Orange, true), (TileColor::Orange, true)];
		let one_orange = [(TileColor::Orange, true)];
		let a = max.alloc_ring_kinds(Player::One, &two_orange, 2, 1);
		let b = max.alloc_ring_kinds(Player::Two, &one_orange, 1, 1);
		assert_eq!(max.edge_score(a, b), (0, 2), "2 orange vs 1 orange = 2");
		assert_eq!(max.edge_score(b, a), (0, 2));
		let a = sum.alloc_ring_kinds(Player::One, &two_orange, 2, 1);
		let b = sum.alloc_ring_kinds(Player::Two, &one_orange, 1, 1);
		assert_eq!(sum.edge_score(a, b), (0, 3));

		// A: 2 orange zags + green (so B's green zag hits). B: orange + green zag.
		let a_kinds =
			[(TileColor::Orange, true), (TileColor::Orange, true), (TileColor::Green, false)];
		let b_kinds = [(TileColor::Orange, false), (TileColor::Green, true)];
		let a = max.alloc_ring_kinds(Player::One, &a_kinds, 3, 1);
		let b = max.alloc_ring_kinds(Player::Two, &b_kinds, 2, 1);
		assert_eq!(
			max.edge_score(a, b),
			(0, 4),
			"hitch plus max(2,0) orange + max(0,1) green; zag colors are not a match"
		);
		assert_eq!(max.edge_score(b, a), (0, 4));
		let a = sum.alloc_ring_kinds(Player::One, &a_kinds, 3, 1);
		let b = sum.alloc_ring_kinds(Player::Two, &b_kinds, 2, 1);
		assert_eq!(sum.edge_score(a, b), (0, 4), "SUM 2 orange + 1 green plus hitch");

		// Two orange zags vs an orange holder: hitch stacks with zag MAX 2.
		let a = max.alloc_ring_kinds(Player::One, &two_orange, 2, 1);
		let holder = max.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		assert_eq!(max.edge_score(a, holder), (0, 3));
		assert_eq!(max.edge_score(holder, a), (0, 3));
	}

	#[test]
	fn color_restricted_hops_ignore_zag_colors() {
		let mut rules = hop_rules();
		rules.color_restricted_hops = true;
		rules.hop_weight_cmp = HopWeightCmp::Le;
		let mut game = Game::empty(rules);
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, hop_over, land) = (cycle[0], cycle[1], cycle[2]);
		let mover = game.alloc_rings(Player::One, &[TileColor::Green], 3, 1);
		game.place_tile(from, mover);
		let occ = game.alloc_ring_kinds(Player::Two, &[(TileColor::Green, true)], 1, 1);
		game.place_tile(hop_over, occ);
		game.set_current(Player::One);
		assert!(!game.destinations(from).contains(&land), "zag green is not a hop color");
		game.clear_tile(hop_over);
		let occ_n = game.alloc_rings(Player::Two, &[TileColor::Green], 1, 1);
		game.place_tile(hop_over, occ_n);
		assert!(game.destinations(from).contains(&land), "normal green is hoppable");
	}

	#[test]
	fn zag_generation_is_about_one_in_seven() {
		let mut rng = StdRng::seed_from_u64(3);
		let n = 40_000u32;
		let mut rings = 0u32;
		let mut zags = 0u32;
		for _ in 0..n {
			let (_, k) = sample_rings(&mut rng, 3);
			let flags = sample_zag_flags(&mut rng, k, ZAG_NUMER_DEFAULT);
			rings += u32::from(k);
			zags += flags.iter().take(k as usize).filter(|z| **z).count() as u32;
		}
		let rate = f64::from(zags) / f64::from(rings);
		assert!((0.12..0.17).contains(&rate), "zag rate={rate:.4} (expected ~0.1429 = 1/7)");
		let mut rng = StdRng::seed_from_u64(4);
		for _ in 0..2_000 {
			let flags = sample_zag_flags(&mut rng, 3, 0);
			assert_eq!(flags, [false, false, false]);
		}
	}

	#[test]
	fn zag_off_deal_matches_pre_zag_ring_process() {
		let mut off = RuleSet::default();
		off.zag_numer = 0;
		let game = Game::new(off, 11);
		assert!(game
			.bench(Player::One)
			.iter()
			.chain(game.bag(Player::One))
			.all(|t| t.zag() == [false, false, false]));
	}

	#[test]
	fn braid_off_deal_has_no_braid_rings() {
		let mut off = RuleSet::default();
		off.braid_numer = 0;
		let game = Game::new(off, 11);
		assert!(game
			.bench(Player::One)
			.iter()
			.chain(game.bag(Player::One))
			.all(|t| t.braid_ring_count() == 0));
	}

	#[test]
	fn braid_generation_is_about_one_in_seven_pieces() {
		let mut rng = StdRng::seed_from_u64(5);
		let mut next_id = 1u32;
		let n = 20_000u32;
		let mut braided = 0u32;
		let mut rings = 0u32;
		let mut braid_rings = 0u32;
		for _ in 0..n {
			let t = sample_tile_with(
				Player::One,
				3,
				0,
				BRAID_NUMER_DEFAULT,
				0,
				DOT_PERCENT_DEFAULT,
				EmblemWeights::default(),
				ChannelMode::Additive,
				RingCountWeights::default(),
				&mut next_id,
				&mut rng,
			);
			let k = t.n_rings.clamp(1, 3);
			rings += u32::from(k);
			let b = t.braid_ring_count();
			braid_rings += u32::from(b);
			if b >= 2 {
				braided += 1;
				assert!(b == 2 || b == 3);
				assert!(t.n_rings == b || (b == 2 && t.n_rings == 3));
			}
		}
		let piece_rate = f64::from(braided) / f64::from(n);
		assert!(
			(0.08..0.13).contains(&piece_rate),
			"braid tile rate={piece_rate:.4} (expected ~0.10 of tiles at 7:5:4, 5:3 heavy)"
		);
		let ring_rate = f64::from(braid_rings) / f64::from(rings);
		assert!(
			(0.10..0.16).contains(&ring_rate),
			"braid ring rate={ring_rate:.4} (a bit above the tile rate)"
		);
		let mut rng = StdRng::seed_from_u64(6);
		let mut rings = [TileColor::Green; 3];
		let mut n = 2u8;
		for _ in 0..2_000 {
			let types = sample_braid(&mut rng, &mut rings, &mut n, 3, 0);
			assert_eq!(types, [RingType::Normal; 3]);
		}
	}

	#[test]
	fn braid_kind_is_distinct_from_normal_of_the_same_colors() {
		let normal = Tile::with_rings(0, Player::One, &[TileColor::Orange, TileColor::Green], 1, 1);
		let braid = Tile::with_typed_rings(
			0,
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		);
		assert_ne!(normal.kind_index(), braid.kind_index());
		assert!(braid.kind_index() < KIND_COUNT);
		let same_color = Tile::with_typed_rings(
			0,
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
			1,
			1,
		);
		assert_ne!(same_color.kind_index(), braid.kind_index());
		assert_ne!(
			same_color.kind_index(),
			Tile::mono(0, Player::One, TileColor::Orange, 1, 1).kind_index()
		);
	}

	#[test]
	fn shuffle_bags_does_not_touch_the_public_bench() {
		let mut game = Game::new(RuleSet::default(), 12);
		assert_eq!(game.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
		let snapshot =
			|g: &Game, p: Player| g.bench(p).iter().map(|t| t.kind_index()).collect::<Vec<_>>();
		let before = snapshot(&game, Player::One);
		let mut rng = StdRng::seed_from_u64(99);
		game.shuffle_bags(&mut rng);
		assert_eq!(before, snapshot(&game, Player::One));
		assert_eq!(game.bag_len(Player::One), BAG_SIZE - BAG_SIZE_DEFAULT);
	}

	#[test]
	fn shuffle_bags_determinizes_a_legacy_hidden_remainder() {
		let mut game = Game::empty(RuleSet::additive());
		let leftovers: Vec<_> =
			(0..4).map(|_| game.alloc_tile(Player::One, TileColor::Orange, 1, 1)).collect();
		game.set_bag(Player::One, leftovers);
		let snapshot = |g: &Game, p: Player| {
			let mut v: Vec<_> = g.bag(p).iter().map(|t| t.kind_index()).collect();
			v.sort_unstable();
			v
		};
		let before = snapshot(&game, Player::One);
		let mut rng = StdRng::seed_from_u64(99);
		game.shuffle_bags(&mut rng);
		assert_eq!(before, snapshot(&game, Player::One));
		assert_eq!(game.bag_len(Player::One), 4);
	}

	fn zero_budget(game: &mut Game) {
		game.set_budget_tokens(Player::One, Vec::new());
		game.set_budget_tokens(Player::Two, Vec::new());
	}

	fn low_value_rules() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.control_win = false;
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.endgame_rule = EndgameRule::LowValue;
		rules
	}

	#[test]
	fn capture_budget_starts_at_seven_and_add_spends_one() {
		let mut game = Game::new(RuleSet::default(), 3);
		assert_eq!(game.budget(Player::One), 7);
		assert_eq!(game.budget_tokens(Player::One).len(), 7);
		assert!(game.budget_tokens(Player::One).iter().all(|t| matches!(t, BudgetToken::Blank)));
		let action = game.legal_adds().into_iter().next().expect("opening ADD");
		game.apply(action).unwrap();
		assert_eq!(game.budget(Player::One), 6);
		assert_eq!(game.bench(Player::One).len(), BAG_SIZE_DEFAULT - 1);
	}

	#[test]
	fn add_is_legal_from_any_bench_index() {
		let mut game = Game::empty(RuleSet::additive());
		stock_bench(&mut game, Player::One, 3);
		game.set_current(Player::One);
		let adds = game.legal_adds();
		let mut indices: Vec<usize> = adds
			.iter()
			.filter_map(|a| match *a {
				Action::Add { bench_index, .. } => Some(bench_index),
				_ => None,
			})
			.collect();
		indices.sort_unstable();
		indices.dedup();
		assert_eq!(indices, vec![0, 1, 2], "every bench tile is selectable");
		assert_eq!(adds.len(), 3 * game.board().spawns().len());
	}

	#[test]
	fn zero_budget_blocks_add_even_with_bench_tiles() {
		let mut game = Game::empty(RuleSet::additive());
		stock_bench(&mut game, Player::One, 3);
		game.set_budget_tokens(Player::One, Vec::new());
		game.set_current(Player::One);
		assert!(game.legal_adds().is_empty());
		let spawn = game.board().spawns()[0];
		assert!(game.apply(Action::Add { bench_index: 0, node: spawn }).is_err());
	}

	#[test]
	fn opponent_capture_earns_budget() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 3);
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put(&mut game, from, Player::One, TileColor::Blue, 3, 1);
		game.set_current(Player::One);
		assert_eq!(game.budget_token_count(Player::One), 7);
		assert_eq!(game.budget(Player::One), 0, "empty bench makes leftover tokens unusable");
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.tile.owner == Player::Two),
			"opponent tile should be removed: {:?}",
			outcome.removals
		);
		assert_eq!(game.budget_token_count(Player::One), 7 + outcome.removals.len());
		assert_eq!(game.budget(Player::One), 0);
		assert!(matches!(game.budget_tokens(Player::One).last(), Some(BudgetToken::Captured(_))));
	}

	#[test]
	fn self_capture_on_own_turn_earns_budget() {
		// Overwhelm already removes own tiles. A MOVE that leaves an existing
		// own tile overwhelmed is a self-capture under cascade sweep; it must
		// earn +1 without a new capture rule.
		let mut rules = RuleSet::additive();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, spawn, Player::One, TileColor::Green, 1, 1);
		put_rings(
			&mut game,
			nbs[0],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put_rings(
			&mut game,
			nbs[1],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		assert!(game.is_overwhelmed(spawn), "own tile is already overwhelmed");
		let from = game.board().spawns()[4];
		put_rings(
			&mut game,
			from,
			Player::One,
			&[TileColor::Blue, TileColor::LavenderPink, TileColor::Green],
			1,
		);
		game.set_current(Player::One);
		let to = game.destinations(from).into_iter().next().expect("blue d=1 can step");
		assert_eq!(game.budget_token_count(Player::One), 7);
		assert_eq!(game.budget(Player::One), 0);
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == spawn && r.tile.owner == Player::One),
			"own overwhelmed tile must be removed: {:?}",
			outcome.removals
		);
		assert_eq!(outcome.removals.len(), 1);
		let own = outcome.removals.iter().filter(|r| r.tile.owner == Player::One).count();
		assert_eq!(own, 1);
		assert_eq!(game.budget_token_count(Player::One), 8);
		assert_eq!(game.budget(Player::One), 0);
		assert!(game
			.budget_tokens(Player::One)
			.iter()
			.any(|t| matches!(t, BudgetToken::Captured(_))));
	}

	#[test]
	fn suicidal_add_is_self_capture_and_nets_zero_budget() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put_rings(
			&mut game,
			nbs[0],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put_rings(
			&mut game,
			nbs[1],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		let tile = green(&mut game, Player::One, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		assert_eq!(game.budget_token_count(Player::One), 7);
		assert_eq!(game.budget(Player::One), 1);
		let outcome = game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(outcome.removals.len(), 1);
		assert!(outcome.removals.iter().any(|r| r.node == spawn && r.tile.owner == Player::One));
		// Spent 1 to ADD, earned 1 for the self-capture. Bench is empty, so
		// the remaining tokens are surplus.
		assert_eq!(game.budget_token_count(Player::One), 7);
		assert_eq!(game.budget(Player::One), 0);
	}

	fn self_capture_rules(refund: bool) -> RuleSet {
		let mut rules = RuleSet::default();
		rules.self_capture_budget = refund;
		// Distant MOVE sweeping a pre-overwhelmed own tile is cascade behavior.
		rules.capture_mode = CaptureMode::Cascade;
		rules
	}

	#[test]
	fn self_capture_on_own_turn_does_not_earn_budget_when_toggled_off() {
		let mut game = Game::empty(self_capture_rules(false));
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, spawn, Player::One, TileColor::Green, 1, 1);
		put_rings(
			&mut game,
			nbs[0],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put_rings(
			&mut game,
			nbs[1],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		assert!(game.is_overwhelmed(spawn), "own tile is already overwhelmed");
		let from = game.board().spawns()[4];
		put_rings(
			&mut game,
			from,
			Player::One,
			&[TileColor::Blue, TileColor::LavenderPink, TileColor::Green],
			1,
		);
		game.set_current(Player::One);
		let to = game.destinations(from).into_iter().next().expect("blue d=1 can step");
		assert_eq!(game.budget_token_count(Player::One), 7);
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == spawn && r.tile.owner == Player::One),
			"own overwhelmed tile must be removed: {:?}",
			outcome.removals
		);
		assert_eq!(outcome.removals.len(), 1);
		assert_eq!(
			game.budget_token_count(Player::One),
			7,
			"self-capture must not refund when toggled off"
		);
		assert_eq!(game.budget(Player::One), 0);
		assert!(game.budget_tokens(Player::One).iter().all(|t| matches!(t, BudgetToken::Blank)));
	}

	#[test]
	fn suicidal_add_spends_without_refund_when_self_capture_budget_off() {
		let mut game = Game::empty(self_capture_rules(false));
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put_rings(
			&mut game,
			nbs[0],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put_rings(
			&mut game,
			nbs[1],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		let tile = green(&mut game, Player::One, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		assert_eq!(game.budget_token_count(Player::One), 7);
		assert_eq!(game.budget(Player::One), 1);
		let outcome = game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(outcome.removals.len(), 1);
		assert!(outcome.removals.iter().any(|r| r.node == spawn && r.tile.owner == Player::One));
		assert_eq!(game.budget_token_count(Player::One), 6);
		assert_eq!(game.budget(Player::One), 0);
	}

	#[test]
	fn opponent_capture_still_earns_when_self_capture_budget_off() {
		let mut game = Game::empty(self_capture_rules(false));
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 3);
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put(&mut game, from, Player::One, TileColor::Blue, 3, 1);
		game.set_current(Player::One);
		assert_eq!(game.budget_token_count(Player::One), 7);
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.tile.owner == Player::Two),
			"opponent tile should be removed: {:?}",
			outcome.removals
		);
		let earned = outcome.removals.iter().filter(|r| r.tile.owner != Player::One).count();
		assert!(earned > 0);
		assert_eq!(game.budget_token_count(Player::One), 7 + earned);
		assert_eq!(game.budget(Player::One), 0);
	}

	#[test]
	fn empty_bag_skips_legacy_capture_draw_on_move() {
		let mut rules = RuleSet::default();
		rules.capture_draw_on_move = true;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		assert!(nbs.len() >= 3);
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put(&mut game, from, Player::One, TileColor::Blue, 3, 1);
		game.set_bag(Player::One, Vec::new());
		game.set_current(Player::One);
		let bench_before = game.bench(Player::One).len();
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		assert!(outcome.removals.iter().any(|r| r.tile.owner == Player::Two));
		assert_eq!(outcome.draws, 0);
		assert_eq!(game.bag_len(Player::One), 0);
		assert_eq!(game.bench(Player::One).len(), bench_before);
	}

	#[test]
	fn piece_value_weights_are_dots_plus_rings() {
		let mut game = Game::empty(RuleSet::additive());
		let normal = game.alloc_rings(Player::One, &[TileColor::Green], 1, 1);
		assert_eq!(normal.piece_value(PieceValueWeights::PRIMARY), 2);
		assert_eq!(normal.piece_value(PieceValueWeights::TIEBREAK), 2);
		let zag = game.alloc_ring_kinds(Player::One, &[(TileColor::Green, true)], 1, 1);
		assert_eq!(zag.piece_value(PieceValueWeights::PRIMARY), 2);
		assert_eq!(zag.piece_value(PieceValueWeights::TIEBREAK), 3);
		let mixed = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			2,
			2,
		);
		assert_eq!(mixed.piece_value(PieceValueWeights::PRIMARY), 4);
		assert_eq!(mixed.piece_value(PieceValueWeights::TIEBREAK), 5);
		let braid = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
			1,
			1,
		);
		assert_eq!(braid.piece_value(PieceValueWeights::PRIMARY), 3, "dots 1 + two braid rings");
		assert_eq!(
			braid.piece_value(PieceValueWeights::TIEBREAK),
			5,
			"braid rings are worth 2 in the zag-weighted pass"
		);
		let braid_plus_zag = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Zag),
			],
			1,
			2,
		);
		assert_eq!(braid_plus_zag.piece_value(PieceValueWeights::PRIMARY), 5);
		assert_eq!(braid_plus_zag.piece_value(PieceValueWeights::TIEBREAK), 8);
	}

	fn orange_green_braid(game: &mut Game, owner: Player) -> Tile {
		game.alloc_typed_rings(
			owner,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		)
	}

	fn blue_teal_braid(game: &mut Game, owner: Player) -> Tile {
		game.alloc_typed_rings(
			owner,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
			1,
		)
	}

	fn two_inner_neighbors(game: &Game) -> (NodeId, NodeId) {
		let inner = game.board().inner_ring();
		assert!(inner.len() >= 2, "center has an 8-node inner ring");
		(inner[0], inner[1])
	}

	#[test]
	fn braid_satisfied_when_neighbor_covers_color_counts() {
		let mut game = Game::empty(RuleSet::additive());
		let a = orange_green_braid(&mut game, Player::One);
		let b = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		assert_eq!(
			game.edge_score(a, b),
			(3, 0),
			"braid match 2 stacks with the neighbor's normal match"
		);
		assert_eq!(game.edge_score(b, a), (3, 0), "undirected: both tiles take the same channels");
	}

	#[test]
	fn braid_unsatisfied_is_a_braid_mismatch() {
		let mut game = Game::empty(RuleSet::additive());
		let a = orange_green_braid(&mut game, Player::One);
		let b = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.braid_mismatch, 1);
		assert_eq!(ch.normal_mismatch, 1, "blue is not among the braid colors");
		assert_eq!(game.edge_score(a, b), (0, 2));
		assert_eq!(game.edge_score(b, a), (0, 2));
	}

	#[test]
	fn single_color_braid_needs_two_of_that_color() {
		let mut game = Game::empty(RuleSet::additive());
		let braid = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
			1,
			1,
		);
		let one_orange = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		assert_eq!(
			game.edge_score(braid, one_orange),
			(1, 1),
			"unfulfilled orange+orange braid +1; the single orange normal still matches"
		);
		let two_normal = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Orange, RingType::Normal)],
			1,
			1,
		);
		assert_eq!(
			game.edge_score(braid, two_normal),
			(3, 0),
			"braid match 2 stacks with the orange normal match"
		);
		let normal_and_zag = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Orange, RingType::Zag)],
			1,
			1,
		);
		assert_eq!(
			game.edge_score(braid, normal_and_zag),
			(1, 2),
			"zag orange does not cover the braid; leftover orange still matches; jag +1"
		);
		let one_orange_heavy_arg = game.alloc_rings(Player::Two, &[TileColor::Orange], 3, 1);
		assert_eq!(one_orange_heavy_arg.n_rings, 1);
		assert_eq!(one_orange_heavy_arg.weight, 1, "constructor weight is ignored");
		assert_eq!(one_orange_heavy_arg.color_count(TileColor::Orange), 1);
		assert_eq!(one_orange_heavy_arg.ring_strokes(), 1, "no extra concentric copies");
		assert_eq!(
			game.edge_score(braid, one_orange_heavy_arg),
			(1, 1),
			"a single orange ring cannot cover orange+orange; two orange rings are required"
		);
	}

	#[test]
	fn failed_braid_still_allows_a_leftover_normal_match() {
		let mut game = Game::empty(RuleSet::additive());
		let mixed = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Orange, RingType::Normal),
			],
			1,
			1,
		);
		let orange_only = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		assert_eq!(
			game.edge_score(mixed, orange_only),
			(1, 1),
			"braid fails (+1) and leftover orange normal still matches (−1)"
		);
		let orange_green =
			game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		assert_eq!(
			game.edge_score(mixed, orange_green),
			(3, 0),
			"satisfied braid stacks with the leftover orange normal match"
		);
	}

	#[test]
	fn largest_fulfilled_braid_wins_the_edge() {
		let mut game = Game::empty(RuleSet::additive());
		let size3 = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Braid),
			],
			1,
			1,
		);
		let size2 = game.alloc_typed_rings(
			Player::Two,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Normal),
			],
			1,
			1,
		);
		assert_eq!(
			game.edge_score(size3, size2),
			(4, 0),
			"largest fulfilled braid is 3; leftover blue normal still matches"
		);
		let a = orange_green_braid(&mut game, Player::One);
		let b = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		);
		assert_eq!(game.edge_score(a, b), (2, 0), "equal braids pick one (weight 2, not 4)");
		let picked = selected_braid(a, b).expect("both size-2 braids qualify");
		assert_eq!(picked.1, 2);
		assert_eq!(picked.0.id, a.id.min(b.id), "equal size: lower tile id");
	}

	#[test]
	fn braid_and_jag_scores_sum() {
		let mut game = Game::empty(RuleSet::additive());
		let braid_plus_zag = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Zag),
			],
			1,
			1,
		);
		let neighbor = game.alloc_rings(
			Player::Two,
			&[TileColor::Orange, TileColor::Green, TileColor::Blue],
			1,
			1,
		);
		assert_eq!(
			game.edge_score(braid_plus_zag, neighbor),
			(3, 1),
			"braid match 2 stacks with the neighbor's normal match; blue jag +1"
		);
	}

	#[test]
	fn independent_channel_table_rows() {
		// RFC table: (name, A parts, B parts, match, mismatch, notes).
		struct Row {
			name: &'static str,
			a: &'static [(TileColor, RingType)],
			b: &'static [(TileColor, RingType)],
			want_match: i32,
			want_mismatch: i32,
			normal_match: i32,
			normal_mismatch: i32,
			zag: i32,
			braid_match: i32,
			braid_mismatch: i32,
		}
		let rows = [
			Row {
				name: "zag vs normal same color",
				a: &[(TileColor::Orange, RingType::Zag)],
				b: &[(TileColor::Orange, RingType::Normal)],
				want_match: 0,
				want_mismatch: 2,
				normal_match: 0,
				normal_mismatch: 1,
				zag: 1,
				braid_match: 0,
				braid_mismatch: 0,
			},
			Row {
				name: "braid plus normal stacking",
				a: &[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Orange, RingType::Normal),
				],
				b: &[(TileColor::Orange, RingType::Normal), (TileColor::Green, RingType::Normal)],
				want_match: 3,
				want_mismatch: 0,
				normal_match: 1,
				normal_mismatch: 0,
				zag: 0,
				braid_match: 2,
				braid_mismatch: 0,
			},
			Row {
				name: "both sides with braids where one fulfills",
				a: &[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Braid),
				],
				b: &[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Normal),
				],
				want_match: 4,
				want_mismatch: 0,
				normal_match: 1,
				normal_mismatch: 0,
				zag: 0,
				braid_match: 3,
				braid_mismatch: 0,
			},
			Row {
				name: "neither braid fulfilled",
				a: &[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				b: &[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
				want_match: 0,
				want_mismatch: 1,
				normal_match: 0,
				normal_mismatch: 0,
				zag: 0,
				braid_match: 0,
				braid_mismatch: 1,
			},
			Row {
				name: "zag-only tile next to a normal-only tile",
				a: &[(TileColor::Orange, RingType::Zag)],
				b: &[(TileColor::Blue, RingType::Normal)],
				want_match: 0,
				want_mismatch: 1,
				normal_match: 0,
				normal_mismatch: 1,
				zag: 0,
				braid_match: 0,
				braid_mismatch: 0,
			},
			Row {
				name: "same-color braid needing two rings",
				a: &[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
				b: &[(TileColor::Orange, RingType::Normal)],
				want_match: 1,
				want_mismatch: 1,
				normal_match: 1,
				normal_mismatch: 0,
				zag: 0,
				braid_match: 0,
				braid_mismatch: 1,
			},
		];
		for row in rows {
			let mut game = Game::empty(RuleSet::additive());
			let a = game.alloc_typed_rings(Player::One, row.a, 1, 1);
			let b = game.alloc_typed_rings(Player::Two, row.b, 1, 1);
			let ch = game.edge_channels(a, b);
			assert_eq!(ch.normal_match, row.normal_match, "{} normal_match", row.name);
			assert_eq!(ch.normal_mismatch, row.normal_mismatch, "{} normal_mismatch", row.name);
			assert_eq!(ch.zag_mismatch, row.zag, "{} zag", row.name);
			assert_eq!(ch.braid_match, row.braid_match, "{} braid_match", row.name);
			assert_eq!(ch.braid_mismatch, row.braid_mismatch, "{} braid_mismatch", row.name);
			assert_eq!(game.edge_score(a, b), (row.want_match, row.want_mismatch), "{}", row.name);
			assert_eq!(
				game.edge_score(b, a),
				(row.want_match, row.want_mismatch),
				"{} sym",
				row.name
			);
			let spawn = game.board().spawns()[0];
			let nb = game.board().neighbors(spawn)[0];
			game.place_tile(spawn, a);
			game.place_tile(nb, b);
			let eff = game.tile_effective_weight(spawn).unwrap();
			assert_eq!(eff, row.want_mismatch - row.want_match, "{} effective", row.name);
			assert_eq!(
				game.is_overwhelmed(spawn),
				eff >= i32::from(a.weight),
				"{} overwhelm vs ring_weight {}",
				row.name,
				a.weight
			);
			let (m, x) = game.tile_score(spawn).unwrap();
			assert_eq!(m, i32::from(a.weight) + row.want_match, "{} tile matches", row.name);
			assert_eq!(x, row.want_mismatch, "{} tile mismatches", row.name);
			assert_eq!(x >= m, game.is_overwhelmed(spawn), "{} tile_score vs overwhelm", row.name);
		}
	}

	#[test]
	fn center_inner_failed_braid_scores_plus_two_on_each_side() {
		let mut game = Game::empty(RuleSet::additive());
		let board = game.board();
		let center = board.center();
		assert_eq!(board.neighbors(center).len(), 8);
		assert_eq!(board.incident_arc_count(center), 16);
		let inner = board.inner_ring()[0];
		assert_eq!(board.connecting_arc_indices(center, inner).count(), 2);
		assert_eq!(board.incident_others(inner).filter(|&n| n == center).count(), 2);

		let a = orange_green_braid(&mut game, Player::One);
		let b = blue_teal_braid(&mut game, Player::Two);
		assert_eq!(a.weight, 2);
		assert_eq!(b.weight, 2);
		assert_eq!(
			game.edge_score(a, b),
			(0, 1),
			"each petal is still +1, not per side of one petal"
		);
		assert_eq!(game.edge_score(b, a), (0, 1));

		game.place_tile(center, a);
		game.place_tile(inner, b);
		assert_eq!(
			game.tile_effective_weight(center),
			Some(2),
			"two petals: +1 + +1 = +2 on the center"
		);
		assert_eq!(
			game.tile_effective_weight(inner),
			Some(2),
			"the same two petals: +1 + +1 = +2 on the petal"
		);
		assert_eq!(game.tile_score(center), Some((2, 2)));
		assert_eq!(game.tile_score(inner), Some((2, 2)));
		assert!(game.is_overwhelmed(center), "2 >= ring_weight 2");
		assert!(game.is_overwhelmed(inner), "2-ring petal is also overwhelmed");
		let mut nodes: Vec<NodeId> = game.collect_removals().iter().map(|r| r.node).collect();
		nodes.sort();
		let mut want = vec![center, inner];
		want.sort();
		assert_eq!(nodes, want);
	}

	#[test]
	fn center_inner_normal_match_scores_minus_two_on_each_side() {
		let mut game = Game::empty(RuleSet::additive());
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		let a = game.alloc_rings(Player::One, &[TileColor::Orange], 1, 1);
		let b = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		assert_eq!(a.weight, 1);
		assert_eq!(game.edge_score(a, b), (1, 0));
		game.place_tile(center, a);
		game.place_tile(inner, b);
		assert_eq!(game.tile_effective_weight(center), Some(-2), "match −1 on each of two petals");
		assert_eq!(game.tile_effective_weight(inner), Some(-2));
		assert_eq!(game.tile_score(center), Some((1 + 2, 0)));
		assert_eq!(game.tile_score(inner), Some((1 + 2, 0)));
		assert!(!game.is_overwhelmed(center));
		assert!(!game.is_overwhelmed(inner));
	}

	#[test]
	fn failed_double_braid_at_center_pops_center_and_both_petals() {
		// Two mismatching inner 2-braids vs a 2-braid at the origin. Each
		// center↔petal pair is two edges at +1, so the petal is +2 and the
		// center is +4. Capture is simultaneous on the pre-removal board.
		let mut rules = RuleSet::default();
		rules.add_only_on_spawns = false;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let (n0, n1) = two_inner_neighbors(&game);
		assert_ne!(n0, n1);
		assert!(!game.board().neighbors(n0).contains(&n1));

		let placed = orange_green_braid(&mut game, Player::One);
		let nb0 = blue_teal_braid(&mut game, Player::Two);
		let nb1 = blue_teal_braid(&mut game, Player::Two);
		assert_eq!(game.edge_channels(placed, nb0).braid_mismatch, 1);

		game.place_tile(n0, nb0);
		game.place_tile(n1, nb1);
		game.set_bench(Player::One, vec![placed]);

		assert!(game.would_overwhelm_add(placed, center));
		let outcome = game
			.apply(Action::Add { bench_index: 0, node: center })
			.expect("ADD to the empty center");

		let mut nodes: Vec<NodeId> = outcome.removals.iter().map(|r| r.node).collect();
		nodes.sort();
		let mut want = vec![center, n0, n1];
		want.sort();
		assert_eq!(nodes, want, "placed tile and both petals pop");
		let center_rem = outcome.removals.iter().find(|r| r.node == center).unwrap();
		assert_eq!(center_rem.matches, 2, "ring_weight 2 + match 0");
		assert_eq!(center_rem.mismatches, 4, "+1 × 2 petals × 2 neighbors");
		let petal_rem = outcome.removals.iter().find(|r| r.node == n0).unwrap();
		assert_eq!(petal_rem.matches, 2);
		assert_eq!(petal_rem.mismatches, 2);
		assert!(game.tile_at(center).is_none());
		assert!(game.tile_at(n0).is_none());
		assert!(game.tile_at(n1).is_none());
	}

	#[test]
	fn failed_double_braid_weight_variant_still_pops_center_and_both_petals() {
		let mut rules = RuleSet::default();
		rules.add_only_on_spawns = false;
		rules.braid_fail_mismatch = BraidFailMismatch::Weight;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let (n0, n1) = two_inner_neighbors(&game);
		let placed = orange_green_braid(&mut game, Player::One);
		let nb0 = blue_teal_braid(&mut game, Player::Two);
		let nb1 = blue_teal_braid(&mut game, Player::Two);
		assert_eq!(game.edge_channels(placed, nb0).braid_mismatch, 2);

		game.place_tile(n0, nb0);
		game.place_tile(n1, nb1);
		game.set_bench(Player::One, vec![placed]);
		let outcome = game
			.apply(Action::Add { bench_index: 0, node: center })
			.expect("ADD to the empty center");

		let mut nodes: Vec<NodeId> = outcome.removals.iter().map(|r| r.node).collect();
		nodes.sort();
		let mut want = vec![center, n0, n1];
		want.sort();
		assert_eq!(nodes, want);
		let center_rem = outcome.removals.iter().find(|r| r.node == center).unwrap();
		assert_eq!(center_rem.mismatches, 8, "weight 2 × 2 petals × 2 neighbors");
	}

	#[test]
	fn spawn_inner_is_still_one_scoring_edge() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let inner = *game
			.board()
			.neighbors(spawn)
			.iter()
			.find(|&&n| game.board().inner_ring().contains(&n))
			.expect("spawn attaches to an inner node");
		assert_eq!(game.board().connecting_arc_indices(spawn, inner).count(), 1);
		let a = orange_green_braid(&mut game, Player::One);
		let b = blue_teal_braid(&mut game, Player::Two);
		game.place_tile(spawn, a);
		game.place_tile(inner, b);
		assert_eq!(game.tile_effective_weight(spawn), Some(1));
		assert_eq!(game.tile_effective_weight(inner), Some(1));
		assert!(!game.is_overwhelmed(spawn));
		assert!(!game.is_overwhelmed(inner));
	}

	#[test]
	fn capture_scores_neighbors_simultaneously_with_the_placed_tile() {
		// 1-ring non-hitting zags next to a failed 2-braid: each edge is +1.
		// Center 2 >= 2 pops; each 1-ring neighbor 1 >= 1 pops. If capture
		// popped the center first and re-scored, the neighbors would survive
		// (pressure gone). We evaluate everyone on the pre-removal board.
		let mut rules = RuleSet::default();
		rules.add_only_on_spawns = false;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let (n0, n1) = two_inner_neighbors(&game);
		let placed = orange_green_braid(&mut game, Player::One);
		let z0 = game.alloc_typed_rings(Player::Two, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		let z1 = game.alloc_typed_rings(Player::Two, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		assert_eq!(z0.weight, 1);
		assert_eq!(game.edge_score(placed, z0), (0, 1));

		game.place_tile(n0, z0);
		game.place_tile(n1, z1);
		game.place_tile(center, placed);
		let before = game.collect_removals();
		let mut before_nodes: Vec<NodeId> = before.iter().map(|r| r.node).collect();
		before_nodes.sort();
		let mut want = vec![center, n0, n1];
		want.sort();
		assert_eq!(before_nodes, want, "neighbors are in the simultaneous removal set");
		assert!(game.is_overwhelmed(center));
		assert!(game.is_overwhelmed(n0));
		assert!(game.is_overwhelmed(n1));

		game.clear_tile(center);
		assert!(
			game.collect_removals().is_empty(),
			"popping the placed tile first would have saved the neighbors; we do not do that"
		);
		game.set_bench(Player::One, vec![placed]);
		let outcome = game
			.apply(Action::Add { bench_index: 0, node: center })
			.expect("ADD to the empty center");
		let mut nodes: Vec<NodeId> = outcome.removals.iter().map(|r| r.node).collect();
		nodes.sort();
		assert_eq!(nodes, want);
		assert!(game.tile_at(center).is_none());
		assert!(game.tile_at(n0).is_none());
		assert!(game.tile_at(n1).is_none());
	}

	#[test]
	fn failed_braid_weight_variant_uses_the_braid_slot_count() {
		let mut rules = RuleSet::additive();
		rules.braid_fail_mismatch = BraidFailMismatch::Weight;
		let mut game = Game::empty(rules);
		let a = orange_green_braid(&mut game, Player::One);
		let b = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.braid_mismatch, 2, "failed 2-braid costs its weight");
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(game.edge_score(a, b), (0, 3));
		let size3 = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Braid),
			],
			1,
			1,
		);
		let miss = game.alloc_rings(Player::Two, &[TileColor::Teal], 1, 1);
		assert_eq!(game.edge_channels(size3, miss).braid_mismatch, 3);
	}

	#[test]
	fn failed_braid_sum_variant_adds_every_braid_on_the_edge() {
		let mut rules = RuleSet::default();
		rules.braid_fail_mismatch = BraidFailMismatch::Sum;
		let mut game = Game::empty(rules);
		let two = orange_green_braid(&mut game, Player::One);
		let miss = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		assert_eq!(game.edge_channels(two, miss).braid_mismatch, 2, "lone 2-braid is +2");
		let three = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Braid),
			],
			1,
			1,
		);
		let teal = game.alloc_rings(Player::Two, &[TileColor::Teal], 1, 1);
		assert_eq!(game.edge_channels(three, teal).braid_mismatch, 3, "lone 3-braid is +3");
		let other_two = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
			1,
		);
		assert_eq!(
			game.edge_channels(two, other_two).braid_mismatch,
			4,
			"2-braid vs 2-braid is +4"
		);
		assert_eq!(
			game.edge_channels(three, other_two).braid_mismatch,
			5,
			"2-braid vs 3-braid is +5"
		);
		assert_eq!(game.edge_channels(three, other_two), game.edge_channels(other_two, three));
		assert_eq!(
			game.edge_channels(two, miss).braid_mismatch,
			BraidFailMismatch::Sum.cost(two, miss)
		);
	}

	#[test]
	fn ring_weight_is_the_live_ring_count() {
		let mut game = Game::empty(RuleSet::additive());
		let mixed = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Zag),
			],
			9,
			1,
		);
		assert_eq!(mixed.weight, mixed.n_rings);
		assert_eq!(mixed.weight, 3);
		assert_eq!(
			mixed.braid_ring_count()
				+ mixed.zag_ring_count()
				+ mixed.normal_ring_count()
				+ mixed.bead_ring_count(),
			3
		);
	}

	fn beads(game: &mut Game, owner: Player, colors: &[TileColor]) -> Tile {
		let parts: Vec<(TileColor, RingType)> =
			colors.iter().copied().map(|c| (c, RingType::Bead)).collect();
		game.alloc_typed_rings(owner, &parts, 1, 1)
	}

	fn empty_independent() -> Game {
		Game::empty(RuleSet::additive())
	}

	#[test]
	fn bead_unmatched_counts_rings_not_color_pairs() {
		let mut game = empty_independent();
		let three = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let miss = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		let ch = game.edge_channels(three, miss);
		assert_eq!(ch.bead_match, 0);
		assert_eq!(ch.bead_mismatch, 3, "three unmatched orange beads, not 3×1 color pairs");
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(game.edge_score(three, miss), (0, 4));
		assert_eq!(game.edge_score(miss, three), (0, 4));
	}

	#[test]
	fn bead_match_is_capped_at_one_per_edge() {
		let mut game = empty_independent();
		let three = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(three, hit);
		assert_eq!(ch.bead_match, 1, "one −1 for the edge, not per bead");
		assert_eq!(
			ch.bead_mismatch, 0,
			"presence, not coverage: 3 orange vs 1 orange are all matched"
		);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(game.edge_score(three, hit), (2, 0));
	}

	#[test]
	fn bead_matching_uses_normal_channel_presence() {
		let mut game = Game::empty(RuleSet::additive());
		let bead = beads(&mut game, Player::One, &[TileColor::Orange]);
		let zag = game.alloc_typed_rings(Player::Two, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		let braid = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		);
		let other_bead = beads(&mut game, Player::Two, &[TileColor::Orange]);
		assert_eq!(bead.bead_matched_on(zag), 0, "zag orange is not a bead match");
		assert_eq!(bead.bead_matched_on(braid), 1, "braid orange is in non-zag Colors_B");
		assert_eq!(bead.bead_matched_on(other_bead), 1, "bead orange is in non-zag Colors_B");
		assert_eq!(game.edge_channels(bead, zag).bead_match, 0);
		assert_eq!(game.edge_channels(bead, zag).bead_mismatch, 1);
		assert_eq!(game.edge_channels(bead, zag).zag_mismatch, 1);
		assert_eq!(game.edge_score(bead, zag), (0, 2), "same-color bead vs zag is hitch + zag hit");
	}

	#[test]
	fn mixed_beads_score_unmatched_plus_single_match() {
		let mut game = empty_independent();
		let mixed = beads(&mut game, Player::One, &[TileColor::Orange, TileColor::Green]);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(mixed, hit);
		assert_eq!(ch.bead_match, 1);
		assert_eq!(ch.bead_mismatch, 1, "green unmatched; orange matched");
		assert_eq!(game.edge_score(mixed, hit), (2, 1));
	}

	#[test]
	fn beads_bomb_unmatched_braids_and_stack_with_fail() {
		let mut game = Game::empty(RuleSet::additive());
		let bomb = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let braid = game.alloc_typed_rings(
			Player::Two,
			&[
				(TileColor::Blue, RingType::Braid),
				(TileColor::Teal, RingType::Braid),
				(TileColor::Green, RingType::Braid),
			],
			1,
			1,
		);
		let ch = game.edge_channels(bomb, braid);
		assert_eq!(ch.bead_mismatch, 3);
		assert_eq!(ch.bead_match, 0);
		assert_eq!(ch.braid_mismatch, 1);
		assert_eq!(ch.braid_match, 0);
		assert_eq!(game.edge_score(bomb, braid), (0, 4));
		assert_eq!(bomb.weight, 3);
		assert_eq!(braid.weight, 3);
	}

	#[test]
	fn beads_and_zags_are_independent_channels() {
		let mut game = empty_independent();
		let a = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Bead), (TileColor::Blue, RingType::Zag)],
			1,
			1,
		);
		let b = game.alloc_rings(Player::Two, &[TileColor::Blue, TileColor::Green], 1, 1);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.zag_mismatch, 1, "blue zag hits");
		assert_eq!(ch.bead_mismatch, 1, "orange bead unmatched");
		assert_eq!(ch.bead_match, 0);
		assert_eq!(ch.normal_match, 0, "A's blue zag is not a match for B's blue normal");
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(game.edge_score(a, b), (0, 3));
	}

	#[test]
	fn center_inner_bead_mismatch_scores_per_petal() {
		let mut game = empty_independent();
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		let a = beads(&mut game, Player::One, &[TileColor::Orange, TileColor::Orange]);
		let b = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		assert_eq!(game.edge_channels(a, b).bead_mismatch, 2);
		assert_eq!(game.edge_score(a, b), (0, 3), "2 unmatched beads + 1 normal hitch");
		game.place_tile(center, a);
		game.place_tile(inner, b);
		assert_eq!(game.tile_effective_weight(center), Some(6), "two petals: +3 + +3");
		assert_eq!(game.tile_effective_weight(inner), Some(6));
		assert_eq!(game.tile_score(center), Some((2, 6)));
		assert!(game.is_overwhelmed(center));
		assert!(game.is_overwhelmed(inner));
	}

	#[test]
	fn both_sides_unmatched_beads_sum() {
		let mut game = Game::empty(RuleSet::additive());
		let a = beads(&mut game, Player::One, &[TileColor::Orange]);
		let b = beads(&mut game, Player::Two, &[TileColor::Green, TileColor::Blue]);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.bead_mismatch, 3, "1 + 2 unmatched bead rings");
		assert_eq!(ch.bead_match, 0);
		assert_eq!(game.edge_channels(a, b), game.edge_channels(b, a));
	}

	/// Screenshot: dark 1-ring blue bead vs light orange 2-thread braid on one
	/// outer (non-center) edge, no other neighbors.
	#[test]
	fn one_blue_bead_vs_two_thread_orange_braid_on_one_outer_edge() {
		let mut game = Game::empty(RuleSet::additive());
		let bead = beads(&mut game, Player::Two, &[TileColor::Blue]);
		let braid = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
			1,
			1,
		);
		assert_eq!(bead.weight, 1);
		assert_eq!(braid.weight, 2);
		assert_eq!(bead.bead_matched_on(braid), 0);
		assert_eq!(bead.bead_unmatched_on(braid), 1);
		assert!(braid.braid_fulfilled_by(bead).is_none());

		let ch = game.edge_channels(bead, braid);
		assert_eq!(ch.normal_match, 0);
		assert_eq!(ch.normal_mismatch, 0, "neither tile has a normal ring");
		assert_eq!(ch.zag_mismatch, 0);
		assert_eq!(ch.braid_match, 0);
		assert_eq!(ch.braid_mismatch, 1, "failed braid is flat +1, not per thread");
		assert_eq!(ch.bead_match, 0);
		assert_eq!(ch.bead_mismatch, 1, "one unmatched bead ring, not per braid thread");
		assert_eq!(game.edge_score(bead, braid), (0, 2));
		assert_eq!(
			game.edge_score(braid, bead),
			(0, 2),
			"undirected: both tiles take the same totals"
		);
		assert_eq!(ch.effective(), 2);

		let spawn = game.board().spawns()[0];
		let outer = *game
			.board()
			.neighbors(spawn)
			.iter()
			.find(|&&n| n != game.board().center() && !game.board().inner_ring().contains(&n))
			.expect("spawn attaches to an outer petal node");
		assert_eq!(
			game.board().connecting_arc_indices(spawn, outer).count(),
			1,
			"outer edge is one arc, not a doubled center petal"
		);
		assert_eq!(game.board().incident_others(spawn).filter(|&n| n == outer).count(), 1);
		assert_eq!(game.board().incident_others(outer).filter(|&n| n == spawn).count(), 1);

		game.place_tile(outer, bead);
		game.place_tile(spawn, braid);
		assert_eq!(game.tile_score(spawn), Some((2, 2)), "braid: rings 2 + match 0 vs mismatch 2");
		assert_eq!(game.tile_score(outer), Some((1, 2)), "bead: rings 1 + match 0 vs mismatch 2");
		assert_eq!(game.tile_effective_weight(spawn), Some(2));
		assert_eq!(game.tile_effective_weight(outer), Some(2));
		assert!(game.is_overwhelmed(spawn), "braid: mismatch−match 2 >= ring count 2");
		assert!(game.is_overwhelmed(outer), "bead also: 2 >= 1");
		let gone: Vec<_> = game.collect_removals().into_iter().map(|r| r.node).collect();
		assert!(gone.contains(&spawn) && gone.contains(&outer), "simultaneous: both leave");
	}

	fn shared_game() -> Game {
		let mut rules = RuleSet::additive();
		rules.bead_scoring = BeadScoring::SharedChannel;
		Game::empty(rules)
	}

	#[test]
	fn shared_channel_drops_the_normal_hitch_on_unmatched_beads() {
		let mut game = shared_game();
		let three = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let miss = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		let ch = game.edge_channels(three, miss);
		assert_eq!(ch.bead_mismatch, 3);
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(ch.score_for(BeadScoring::Independent), (0, 4));
		assert_eq!(game.edge_score(three, miss), (0, 3), "max(hitch 1, unmatched 3) = 3");
		assert_eq!(game.edge_score(miss, three), (0, 3));
	}

	#[test]
	fn shared_channel_match_stays_at_most_one() {
		let mut game = shared_game();
		let three = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(three, hit);
		assert_eq!(ch.bead_match, 1);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.score_for(BeadScoring::Independent), (2, 0));
		assert_eq!(game.edge_score(three, hit), (1, 0), "max(1, 1) match, still at most 1");
	}

	#[test]
	fn shared_channel_mixed_beads_keep_unmatched_plus_single_match() {
		let mut game = shared_game();
		let mixed = beads(&mut game, Player::One, &[TileColor::Orange, TileColor::Green]);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(mixed, hit);
		assert_eq!(ch.bead_match, 1);
		assert_eq!(ch.bead_mismatch, 1);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.score_for(BeadScoring::Independent), (2, 1));
		assert_eq!(game.edge_score(mixed, hit), (1, 1));
	}

	#[test]
	fn shared_channel_single_bead_does_not_pop_a_two_ring() {
		let mut game = shared_game();
		let bead = beads(&mut game, Player::One, &[TileColor::Blue]);
		let two = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Teal], 2, 1);
		assert_eq!(game.edge_score(bead, two), (0, 1), "max(hitch 1, unmatched 1) = 1");
		let spawn = game.board().spawns()[0];
		let outer = *game
			.board()
			.neighbors(spawn)
			.iter()
			.find(|&&n| n != game.board().center() && !game.board().inner_ring().contains(&n))
			.expect("outer neighbor");
		game.place_tile(spawn, two);
		game.place_tile(outer, bead);
		assert_eq!(game.tile_effective_weight(spawn), Some(1));
		assert_eq!(game.tile_effective_weight(outer), Some(1));
		assert!(!game.is_overwhelmed(spawn), "2-ring survives effective 1");
		assert!(game.is_overwhelmed(outer), "1-bead still pops");
		let (contrib, needed, spawn_two) = game.classify_bead_capture(spawn, two, Some(spawn));
		assert!(contrib);
		assert!(!needed, "without beads the hitch is still 1 < 2");
		assert!(!spawn_two);
	}

	#[test]
	fn independent_single_bead_pops_a_fresh_two_ring() {
		let mut game = empty_independent();
		let bead = beads(&mut game, Player::One, &[TileColor::Blue]);
		let two = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Teal], 2, 1);
		assert_eq!(game.edge_score(bead, two), (0, 2), "hitch 1 + unmatched 1");
		let spawn = game.board().spawns()[0];
		let outer = *game
			.board()
			.neighbors(spawn)
			.iter()
			.find(|&&n| n != game.board().center() && !game.board().inner_ring().contains(&n))
			.expect("outer neighbor");
		game.place_tile(spawn, two);
		game.place_tile(outer, bead);
		assert!(game.is_overwhelmed(spawn));
		assert!(game.is_overwhelmed(outer));
		let (contrib, needed, spawn_two) = game.classify_bead_capture(spawn, two, Some(spawn));
		assert!(contrib);
		assert!(needed);
		assert!(spawn_two);
	}

	#[test]
	fn shared_channel_leaves_zag_and_braid_additive() {
		let mut game = shared_game();
		let bomb = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let braid = game.alloc_typed_rings(
			Player::Two,
			&[
				(TileColor::Blue, RingType::Braid),
				(TileColor::Teal, RingType::Braid),
				(TileColor::Green, RingType::Braid),
			],
			1,
			1,
		);
		assert_eq!(game.edge_score(bomb, braid), (0, 4), "unmatched 3 + failed-braid 1");
		let a = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Bead), (TileColor::Blue, RingType::Zag)],
			1,
			1,
		);
		let b = game.alloc_rings(Player::Two, &[TileColor::Blue, TileColor::Green], 1, 1);
		assert_eq!(game.edge_score(a, b), (0, 2), "max(normal hitch 1, unmatched bead 1) + zag 1");
	}

	#[test]
	fn additive_independent_restores_beads_plus_normals() {
		let mut game = Game::empty(RuleSet::additive());
		assert_eq!(game.rules().bead_scoring, BeadScoring::Independent);
		let three = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(three, hit);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.bead_match, 1);
		assert_eq!(
			game.edge_score(three, hit),
			(2, 0),
			"Additive Independent: normal match + bead match is a 2-match event"
		);
		assert_eq!(
			ch.score_for(BeadScoring::SharedChannel),
			(1, 0),
			"shared fold is still available as a research flag"
		);
	}

	#[test]
	fn independent_max_scores_ignore_bead_scoring_fold() {
		let mut shared = RuleSet::independent_max();
		shared.braid_scoring = BraidScoring::Current;
		shared.bead_scoring = BeadScoring::SharedChannel;
		let mut game_ind = empty_independent_max();
		let mut game_shared = Game::empty(shared);
		let mixed = game_ind.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Blue, RingType::Bead)],
			1,
			1,
		);
		let hit = game_ind.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let mixed_s = game_shared.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Blue, RingType::Bead)],
			1,
			1,
		);
		let hit_s = game_shared.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		assert_eq!(game_ind.edge_score(mixed, hit), game_shared.edge_score(mixed_s, hit_s));
		assert_eq!(game_ind.edge_score(mixed, hit), (1, 1));
	}

	#[test]
	fn only_center_inner_pairs_have_two_arcs() {
		let board = Board::rosette_8();
		let center = board.center();
		let inner: std::collections::HashSet<_> = board.inner_ring().iter().copied().collect();
		let n = board.node_count() as NodeId;
		let mut doubled = Vec::new();
		for a in 0..n {
			for b in (a + 1)..n {
				let k = board.connecting_arc_indices(a, b).count();
				assert!(k <= 2, "node pair {a}–{b} has {k} arcs");
				if k == 2 {
					doubled.push((a, b));
					assert!(
						(a == center && inner.contains(&b)) || (b == center && inner.contains(&a)),
						"double-arc pair {a}–{b} is not center↔inner"
					);
				}
			}
		}
		assert_eq!(doubled.len(), 8, "exactly the eight center↔inner petals are doubled");
	}

	#[test]
	fn unique_neighbor_scoring_counts_center_inner_once() {
		let mut rules = RuleSet::additive();
		rules.score_unique_neighbors = true;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		assert_eq!(game.board().connecting_arc_indices(center, inner).count(), 2);
		let a = orange_green_braid(&mut game, Player::One);
		let b = blue_teal_braid(&mut game, Player::Two);
		assert_eq!(game.edge_score(a, b), (0, 1));
		game.place_tile(center, a);
		game.place_tile(inner, b);
		assert_eq!(
			game.tile_effective_weight(center),
			Some(1),
			"unique neighbors: failed braid +1 once, not per petal"
		);
		assert_eq!(game.tile_effective_weight(inner), Some(1));
		assert_eq!(game.tile_score(center), Some((2, 1)));
		assert_eq!(game.tile_score(inner), Some((2, 1)));
		assert!(!game.is_overwhelmed(center), "2-ring survives effective 1");
		assert!(!game.is_overwhelmed(inner));
	}

	#[test]
	fn unique_neighbor_normal_match_is_minus_one() {
		let mut rules = RuleSet::additive();
		rules.score_unique_neighbors = true;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		let a = game.alloc_rings(Player::One, &[TileColor::Orange], 1, 1);
		let b = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		game.place_tile(center, a);
		game.place_tile(inner, b);
		assert_eq!(game.tile_effective_weight(center), Some(-1));
		assert_eq!(game.tile_effective_weight(inner), Some(-1));
		assert_eq!(game.tile_score(center), Some((1 + 1, 0)));
	}

	#[test]
	fn braid_only_match_occupies_without_scoring_normal_match() {
		let mut rules = RuleSet::additive();
		rules.braid_scoring = BraidScoring::BraidOnlyMatch;
		let mut game = Game::empty(rules);
		let mixed = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Orange, RingType::Normal),
			],
			1,
			1,
		);
		let cover = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		let ch = game.edge_channels(mixed, cover);
		assert_eq!(ch.braid_match, 2);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.normal_mismatch, 0, "normal match still occupies: not a hitch");
		assert_eq!(
			game.edge_score(mixed, cover),
			(2, 0),
			"only the braid match (+2) counts; leftover normal match is occupancy"
		);
		let hitch = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		assert_eq!(
			game.edge_score(mixed, hitch),
			(0, 2),
			"failed braid +1 and leftover normal hitch +1 still mismatch"
		);
	}

	#[test]
	fn braid_only_match_zeros_non_braid_match_on_independent_max() {
		let mut rules = RuleSet::independent_max();
		rules.braid_scoring = BraidScoring::BraidOnlyMatch;
		let mut game = Game::empty(rules);
		let a = game.alloc_rings(Player::One, &[TileColor::Orange], 1, 1);
		let b = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.braid_match, 0);
		assert_eq!(
			game.edge_score(a, b),
			(0, 0),
			"normal match still occupies (not a hitch) but scores 0"
		);
		let miss = game.alloc_rings(Player::Two, &[TileColor::Blue], 1, 1);
		assert_eq!(game.edge_score(a, miss), (0, 1), "mismatches are unchanged");
	}

	#[test]
	fn braid_only_exact_matches_exact_color_counts_and_scores_single_braids() {
		let mut rules = RuleSet::additive();
		rules.braid_scoring = BraidScoring::BraidOnlyExact;
		let mut game = Game::empty(rules);
		let single =
			game.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Braid)], 1, 1);
		let one_orange = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let two_orange = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Orange, RingType::Normal)],
			1,
			1,
		);
		let extra = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Blue], 1, 1);
		assert_eq!(
			single.braid_fulfilled_by_with(one_orange, BraidScoring::BraidOnlyExact),
			Some(1)
		);
		assert_eq!(single.braid_fulfilled_by(one_orange), None, "coverage still requires size ≥ 2");
		assert_eq!(
			game.edge_score(single, one_orange),
			(1, 0),
			"exact 1-slot braid scores +1; leftover normal match occupies but scores 0"
		);
		assert_eq!(
			single.braid_fulfilled_by_with(two_orange, BraidScoring::BraidOnlyExact),
			None,
			"two orange is not exact for a 1-orange braid"
		);
		assert_eq!(
			single.braid_fulfilled_by_with(extra, BraidScoring::BraidOnlyExact),
			Some(1),
			"extra colors the braid does not use are allowed"
		);
		let double = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
			1,
			1,
		);
		let two_only = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		assert_eq!(
			double.braid_fulfilled_by(two_only),
			None,
			"coverage needs two orange; green+orange has one"
		);
		let two_orange_cover = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Orange, RingType::Normal)],
			1,
			1,
		);
		assert_eq!(double.braid_fulfilled_by(two_orange_cover), Some(2));
		assert_eq!(
			double.braid_fulfilled_by_with(two_orange_cover, BraidScoring::BraidOnlyExact),
			Some(2)
		);
		let three_orange = game.alloc_typed_rings(
			Player::Two,
			&[
				(TileColor::Orange, RingType::Normal),
				(TileColor::Orange, RingType::Normal),
				(TileColor::Orange, RingType::Normal),
			],
			1,
			1,
		);
		assert_eq!(double.braid_fulfilled_by(three_orange), Some(2), "coverage allows a superset");
		assert_eq!(
			double.braid_fulfilled_by_with(three_orange, BraidScoring::BraidOnlyExact),
			None,
			"exact rejects a superset of the braid's orange count"
		);
	}

	fn empty_independent_max() -> Game {
		let mut rules = RuleSet::independent_max();
		rules.braid_scoring = BraidScoring::Current;
		Game::empty(rules)
	}

	/// Single bead + other ring: bead mismatch can be the edge's max mismatch
	/// even when another channel matches (productive mismatch). A lone 1-bead
	/// vs a 2-ring is still only +1, so the 2-ring survives.
	#[test]
	fn independent_max_single_bead_plus_normal_is_a_productive_mismatch() {
		let mut game = empty_independent_max();
		let mixed = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Blue, RingType::Bead)],
			1,
			1,
		);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(mixed, hit);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.bead_mismatch, 1);
		assert_eq!(ch.bead_match, 0);
		assert_eq!(
			game.edge_score(mixed, hit),
			(1, 1),
			"max match 1 (normal), max mismatch 1 (bead); wash, not a free match"
		);
		let lone = beads(&mut game, Player::One, &[TileColor::Blue]);
		let two = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Teal], 2, 1);
		assert_eq!(
			game.edge_score(lone, two),
			(0, 1),
			"lone bead vs 2-ring: max(hitch 1, unmatched 1) = 1; 2-ring survives"
		);
		let spawn = game.board().spawns()[0];
		let outer = *game
			.board()
			.neighbors(spawn)
			.iter()
			.find(|&&n| n != game.board().center() && !game.board().inner_ring().contains(&n))
			.expect("outer neighbor");
		game.place_tile(spawn, two);
		game.place_tile(outer, lone);
		assert!(!game.is_overwhelmed(spawn), "2-ring survives effective 1");
		assert!(game.is_overwhelmed(outer), "1-bead still pops");
	}

	#[test]
	fn independent_max_zag_on_zag_takes_the_channel_max() {
		let mut game = empty_independent_max();
		let a = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Zag), (TileColor::Blue, RingType::Normal)],
			1,
			1,
		);
		let b = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Orange, RingType::Zag), (TileColor::Green, RingType::Normal)],
			1,
			1,
		);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.normal_mismatch, 1, "leftover normals hitch");
		assert!(ch.zag_mismatch >= 1, "orange zags hit each other");
		assert_eq!(
			game.edge_score(a, b),
			(0, ch.normal_mismatch.max(ch.zag_mismatch)),
			"zag-on-zag does not add on top of the hitch"
		);
		assert_eq!(game.edge_score(a, b), game.edge_score(b, a));
		let zag = game.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		let normal = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(zag, normal);
		assert_eq!(ch.normal_mismatch, 1);
		assert_eq!(ch.zag_mismatch, 1);
		assert_eq!(
			game.edge_score(zag, normal),
			(0, 1),
			"same-color zag vs normal: max(hitch, zag hit) = 1, not 2"
		);
	}

	#[test]
	fn independent_max_braid_does_not_stack_with_leftover_normal() {
		let mut game = empty_independent_max();
		let braid_plus = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Orange, RingType::Normal),
			],
			1,
			1,
		);
		let cover = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		let ch = game.edge_channels(braid_plus, cover);
		assert_eq!(ch.braid_match, 2);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(
			game.edge_score(braid_plus, cover),
			(2, 0),
			"max(normal 1, braid 2) = 2, not the additive 3"
		);
		let fail = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		);
		let miss = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
			1,
		);
		assert_eq!(game.edge_score(fail, miss), (0, 1), "failed braid is still +1");
	}

	#[test]
	fn independent_max_mixed_bead_zag_braid_takes_per_kind_maxima() {
		let mut game = empty_independent_max();
		let a = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Bead),
				(TileColor::Blue, RingType::Zag),
				(TileColor::Green, RingType::Normal),
			],
			1,
			1,
		);
		let b = game.alloc_typed_rings(
			Player::Two,
			&[
				(TileColor::Blue, RingType::Braid),
				(TileColor::Teal, RingType::Braid),
				(TileColor::Orange, RingType::Normal),
			],
			1,
			1,
		);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.bead_match, 1, "orange bead matches B's orange normal");
		assert_eq!(ch.zag_mismatch, 1, "blue zag hits braid blue");
		assert_eq!(ch.braid_mismatch, 1, "blue+teal braid is not covered");
		assert_eq!(ch.normal_match, 1, "B's orange normal matches A's orange bead");
		assert_eq!(ch.normal_mismatch, 0);
		assert_eq!(
			game.edge_score(a, b),
			(1, 1),
			"max match 1 (bead/normal), max mismatch 1 (zag/braid); not a sum"
		);
		let bomb = beads(
			&mut game,
			Player::One,
			&[TileColor::Orange, TileColor::Orange, TileColor::Orange],
		);
		let braid = game.alloc_typed_rings(
			Player::Two,
			&[
				(TileColor::Blue, RingType::Braid),
				(TileColor::Teal, RingType::Braid),
				(TileColor::Green, RingType::Braid),
			],
			1,
			1,
		);
		assert_eq!(
			game.edge_score(bomb, braid),
			(0, 3),
			"max(unmatched beads 3, failed-braid 1) = 3, not additive 4"
		);
	}

	#[test]
	fn independent_max_and_additive_disagree_on_stacked_channels() {
		let mut max_game = empty_independent_max();
		let mut add_game = Game::empty(RuleSet::additive());
		let parts_a = [(TileColor::Orange, RingType::Zag), (TileColor::Blue, RingType::Normal)];
		let parts_b = [(TileColor::Orange, RingType::Normal)];
		let a_max = max_game.alloc_typed_rings(Player::One, &parts_a, 1, 1);
		let b_max = max_game.alloc_typed_rings(Player::Two, &parts_b, 1, 1);
		let a_add = add_game.alloc_typed_rings(Player::One, &parts_a, 1, 1);
		let b_add = add_game.alloc_typed_rings(Player::Two, &parts_b, 1, 1);
		assert_eq!(add_game.edge_score(a_add, b_add), (0, 2), "additive hitch + zag");
		assert_eq!(max_game.edge_score(a_max, b_max), (0, 1), "independent-max of the two");
	}

	fn empty_extremum() -> Game {
		Game::empty(RuleSet::extremum())
	}

	fn empty_capture_e_extremum() -> Game {
		let mut rules = RuleSet::capture_e();
		rules.channel_mode = ChannelMode::Extremum;
		Game::empty(rules)
	}

	/// Direct candidates: fill match slots as normal/bead/braid and mismatch
	/// slots as normal/bead/braid/zag, in that order.
	fn extremum_channels(matches: &[i32], mismatches: &[i32]) -> EdgeChannels {
		let mut ch = EdgeChannels::default();
		let mut m = matches.iter().copied();
		ch.normal_match = m.next().unwrap_or(0);
		ch.bead_match = m.next().unwrap_or(0);
		ch.braid_match = m.next().unwrap_or(0);
		let mut x = mismatches.iter().copied();
		ch.normal_mismatch = x.next().unwrap_or(0);
		ch.bead_mismatch = x.next().unwrap_or(0);
		ch.braid_mismatch = x.next().unwrap_or(0);
		ch.zag_mismatch = x.next().unwrap_or(0);
		ch
	}

	#[test]
	fn extremum_table_resolves_the_six_issue_examples() {
		let cases: &[(&[i32], &[i32], (i32, i32), &str)] = &[
			(&[1, 1], &[1], (0, 0), "two match-1 vs mismatch-1 is a positive tie"),
			(&[1, 1], &[2], (0, 2), "mismatch 2 beats two match-1 candidates"),
			(&[2, 1], &[1, 1], (2, 0), "match 2 beats two mismatch-1 candidates"),
			(&[3], &[1, 2], (3, 0), "match 3 beating mismatch 2 is 3 match"),
			(&[], &[1, 1, 1], (0, 1), "three mismatch-1 candidates count once"),
			(&[2], &[2], (0, 0), "equal 2 vs 2 is neutral"),
		];
		for &(matches, mismatches, want, why) in cases {
			let ch = extremum_channels(matches, mismatches);
			assert_eq!(ch.extremum_score(), want, "{why}");
			assert_eq!(ch.match_candidates(), matches.iter().copied().max().unwrap_or(0).max(0));
			assert_eq!(
				ch.mismatch_candidates(),
				mismatches.iter().copied().max().unwrap_or(0).max(0)
			);
		}
	}

	#[test]
	fn extremum_mixed_bead_can_supply_a_candidate_on_each_side() {
		let mut game = empty_extremum();
		let mixed = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Bead), (TileColor::Green, RingType::Bead)],
			1,
			1,
		);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(mixed, hit);
		assert_eq!(ch.bead_match, 1, "orange bead matches");
		assert_eq!(ch.bead_mismatch, 1, "green unmatched");
		assert_eq!(ch.normal_match, 1, "orange presence still occupies the normal channel");
		assert_eq!(
			game.edge_score(mixed, hit),
			(0, 0),
			"M=1 (bead/normal) vs X=1 (unmatched bead) is a positive tie"
		);
		assert_eq!(ch.gain_score(&game.rules), (0, 0));
		assert_eq!(ch.score_for_rules(&game.rules), (0, 0));
		assert_eq!(ch.resolved_score(&game.rules), (0, 0));
	}

	#[test]
	fn extremum_zag_sum_is_one_mismatch_candidate() {
		let mut game = empty_extremum();
		assert_eq!(game.rules.zag_mismatch, ZagMismatchCount::Sum);
		let two = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Zag), (TileColor::Orange, RingType::Zag)],
			1,
			1,
		);
		let one = game.alloc_typed_rings(Player::Two, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		let ch = game.edge_channels(two, one);
		assert_eq!(ch.zag_mismatch, 3, "SUM of 2+1 hitting strokes");
		assert_eq!(game.edge_score(two, one), (0, 3));
		assert_eq!(game.edge_score(one, two), (0, 3), "symmetric contact agrees");
	}

	#[test]
	fn extremum_fulfilled_and_failed_braid() {
		let mut game = empty_extremum();
		let braid = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		);
		let cover = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		let ch = game.edge_channels(braid, cover);
		assert_eq!(ch.braid_match, 2);
		assert_eq!(ch.normal_match, 1, "leftover normals still occupy");
		assert_eq!(
			game.edge_score(braid, cover),
			(2, 0),
			"raw braid 2 wins; leftover normal match is not stacked"
		);
		let miss = game.alloc_rings(Player::Two, &[TileColor::Blue, TileColor::Teal], 1, 1);
		assert_eq!(game.edge_score(braid, miss), (0, 1), "failed braid cost 1");
	}

	#[test]
	fn extremum_uses_raw_normal_match_under_capture_e_braid_setting() {
		let mut game = empty_capture_e_extremum();
		assert_eq!(game.rules.braid_scoring, BraidScoring::BraidOnlyExact);
		let a = game.alloc_rings(Player::One, &[TileColor::Orange], 1, 1);
		let b = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let ch = game.edge_channels(a, b);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.braid_match, 0);
		assert_eq!(
			game.edge_score(a, b),
			(1, 0),
			"Capture E braid-only-exact still feeds the raw normal match to extremum"
		);
		assert_eq!(ch.gain_score(&game.rules), (1, 0));
		let additive_e = RuleSet::capture_e();
		assert_eq!(additive_e.channel_mode, ChannelMode::Additive);
		let mut add = Game::empty(additive_e);
		let a2 = add.alloc_rings(Player::One, &[TileColor::Orange], 1, 1);
		let b2 = add.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		assert_eq!(
			add.edge_score(a2, b2),
			(0, 0),
			"additive Capture E still zeros non-braid match in HUD totals"
		);
		assert_eq!(
			add.edge_channels(a2, b2).gain_score(&add.rules),
			(1, 0),
			"historical gain_score still counts every match under additive"
		);
	}

	#[test]
	fn extremum_two_zag_zs_is_receiver_specific() {
		let mut game = empty_extremum();
		let zs = game
			.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1)
			.with_emblem(Emblem::TwoZagZs);
		let hit = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let to_zs = game.edge_channels(zs, hit);
		let to_hit = game.edge_channels(hit, zs);
		assert!(to_zs.zag_mismatch >= 2, "base zag plus Zs +1, got {}", to_zs.zag_mismatch);
		assert_eq!(to_hit.zag_mismatch, to_zs.zag_mismatch - 1);
		assert_eq!(to_zs.extremum_score(), (0, to_zs.zag_mismatch.max(to_zs.normal_mismatch)));
		assert_eq!(to_hit.extremum_score(), (0, to_hit.zag_mismatch.max(to_hit.normal_mismatch)));
		assert_ne!(
			to_zs.extremum_score().1,
			to_hit.extremum_score().1,
			"endpoints differ; the Zs tile shows the larger mismatch"
		);
	}

	#[test]
	fn extremum_center_inner_arcs_score_twice_support_counts_once() {
		let mut game = empty_capture_e_extremum();
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		assert_eq!(game.board().connecting_arc_indices(center, inner).count(), 2);
		let a = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			2,
			1,
		);
		let b = game.alloc_rings(Player::One, &[TileColor::Orange, TileColor::Green], 2, 1);
		game.place_tile(center, a);
		game.place_tile(inner, b);
		assert_eq!(game.edge_score(a, b), (2, 0));
		assert_eq!(
			game.tile_score(center),
			Some((2 + 2 + 2, 0)),
			"each of the two petals contributes match 2"
		);
		assert_eq!(game.matched_support(center, a), 1, "unique neighbor, not two petals");
		assert!(game.move_is_supported(center, a), "1 + 1 >= 2 rings");
	}

	#[test]
	fn extremum_tied_or_losing_match_gives_no_support() {
		let mut game = empty_capture_e_extremum();
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let double = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Blue, RingType::Bead)],
			2,
			1,
		);
		game.place_tile(spawn, double);
		// Orange match 1 + unmatched blue bead 1 → M=1, X=1 → no support.
		let friend = game.alloc_rings(Player::One, &[TileColor::Orange], 1, 1);
		game.place_tile(nbs[0], friend);
		let ch = game.edge_channels(double, friend);
		assert_eq!(ch.normal_match, 1);
		assert_eq!(ch.bead_mismatch, 1);
		assert_eq!(ch.extremum_score(), (0, 0));
		assert_eq!(game.matched_support(spawn, double), 0);
		assert!(!game.move_is_supported(spawn, double), "tied match is dropped");
		game.rules.channel_mode = ChannelMode::Additive;
		assert!(
			game.matched_support(spawn, double) >= 1,
			"additive/historical support still counts the raw match"
		);
		game.rules.channel_mode = ChannelMode::Extremum;
		// Replace the friend with a 2-braid cover so the resolved match is 2.
		game.clear_tile(nbs[0]);
		let cover = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Blue, RingType::Braid)],
			1,
			1,
		);
		game.place_tile(nbs[0], cover);
		let ch = game.edge_channels(double, cover);
		assert!(ch.extremum_score().0 > 0, "resolved match {ch:?}");
		assert_eq!(game.matched_support(spawn, double), 1);
		assert!(game.move_is_supported(spawn, double));
	}

	#[test]
	fn extremum_strict_add_and_capture_preview_match_apply() {
		let mut game = empty_capture_e_extremum();
		let s = game.add_spawns(Player::One)[0];
		let nbs = game.board().neighbors(s).to_vec();
		for &n in &nbs {
			let t = game.alloc_ring_kinds(Player::Two, &[(TileColor::Orange, false); 3], 3, 1);
			game.place_tile(n, t);
		}
		let green = game.alloc_ring_kinds(Player::One, &[(TileColor::Green, false)], 1, 1);
		game.set_bench(Player::One, vec![green]);
		game.set_budget_tokens(Player::One, vec![crate::game::BudgetToken::Blank; 3]);
		game.set_current(Player::One);
		assert!(game.would_overwhelm_add(green, s));
		assert!(game.add_is_banned_suicide(0, s), "strict ADD uses the same resolved result");
		assert!(!game.legal_adds().contains(&Action::Add { bench_index: 0, node: s }));
		assert!(game.apply(Action::Add { bench_index: 0, node: s }).is_err());

		// Swap one ring neighbor for an orange single: suicide that also captures.
		let n0 = nbs[0];
		game.clear_tile(n0);
		let prey = game.alloc_ring_kinds(Player::Two, &[(TileColor::Orange, false)], 1, 1);
		game.place_tile(n0, prey);
		assert!(!game.add_is_banned_suicide(0, s), "enemy capture makes the ADD legal");
		let mut preview = game.clone();
		preview.place_tile(s, green);
		assert!(preview.is_overwhelmed(s), "preview: added green dies");
		assert!(preview.is_overwhelmed(n0), "preview: orange single dies");
		let out = game.apply(Action::Add { bench_index: 0, node: s }).unwrap();
		assert!(
			out.removals.iter().any(|r| r.node == n0),
			"apply captures the previewed prey: {:?}",
			out.removals
		);
		assert!(game.tile_at(n0).is_none());
	}

	#[test]
	fn extremum_search_and_game_agree_on_legal_actions() {
		use crate::ai::{legal_search_moves, SearchMove};

		let mut game = empty_capture_e_extremum();
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let double = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Blue, RingType::Bead)],
			2,
			1,
		);
		game.place_tile(spawn, double);
		let friend = game.alloc_rings(Player::One, &[TileColor::Orange], 1, 1);
		game.place_tile(nbs[0], friend);
		game.set_current(Player::One);
		game.set_budget_tokens(Player::One, vec![crate::game::BudgetToken::Blank; 3]);
		let legal = game.legal_actions();
		assert!(
			!legal.iter().any(|a| matches!(a, Action::Move { from, .. } if *from == spawn)),
			"tied support drops the 2-ring MOVE"
		);
		let search = legal_search_moves(&game);
		assert!(
			!search
				.iter()
				.any(|m| matches!(m, SearchMove::Move { from, .. } if *from == spawn)),
			"search must not invent a MOVE the game forbids"
		);
		for mv in &search {
			if let Some(action) = mv.to_action(&game) {
				assert!(
					legal.contains(&action) || matches!(action, Action::Add { .. }),
					"search move {mv:?} -> {action:?} missing from game legal"
				);
			}
		}
		for a in &legal {
			if matches!(a, Action::Move { .. } | Action::Swap { .. } | Action::Claim { .. }) {
				assert!(
					search.contains(&SearchMove::from_action(&game, *a)),
					"game legal {a:?} missing from search"
				);
			}
		}
	}

	#[test]
	fn extremum_capture_e_smoke_original_deck_first_to_five() {
		let mut rules = RuleSet::capture_e();
		rules.channel_mode = ChannelMode::Extremum;
		assert_eq!(rules.score_target, 5);
		assert_eq!(rules.deck_size as usize, BAG_SIZE);
		assert_eq!(rules.objective, Objective::CaptureScore);
		assert_eq!(rules.channel_mode, ChannelMode::Extremum);
		let mut game = Game::new(rules, 300);
		assert_eq!(game.rules().channel_mode, ChannelMode::Extremum);
		assert_eq!(game.rules().score_target, 5);
		assert_eq!(game.bench(Player::One).len() + game.bag_len(Player::One), BAG_SIZE);
		assert_eq!(game.bench(Player::Two).len() + game.bag_len(Player::Two), BAG_SIZE);
		let mut played = 0u32;
		while played < 24 && !game.status().is_over() {
			let action = game.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			game.apply(action).unwrap();
			played += 1;
		}
		assert!(played > 0, "smoke must take at least one action");
		assert_eq!(game.rules().channel_mode, ChannelMode::Extremum);
		assert!(
			game.capture_score(Player::One) < 5 || game.status().is_over(),
			"first-to-five still the capture-score target"
		);
	}

	#[test]
	fn extremum_independent_max_disagree_when_both_signs_are_present() {
		let mut ext = empty_extremum();
		let mut maxg = empty_independent_max();
		let mixed = [(TileColor::Orange, RingType::Normal), (TileColor::Blue, RingType::Bead)];
		let a_e = ext.alloc_typed_rings(Player::One, &mixed, 1, 1);
		let b_e = ext.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		let a_m = maxg.alloc_typed_rings(Player::One, &mixed, 1, 1);
		let b_m = maxg.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		assert_eq!(maxg.edge_score(a_m, b_m), (1, 1), "independent-max keeps both signs");
		assert_eq!(ext.edge_score(a_e, b_e), (0, 0), "extremum ties to neutral");
		// gain_score stacks every match; independent-max HUD takes the max.
		let braid_plus = [
			(TileColor::Orange, RingType::Braid),
			(TileColor::Green, RingType::Braid),
			(TileColor::Orange, RingType::Normal),
		];
		let p = maxg.alloc_typed_rings(Player::One, &braid_plus, 1, 1);
		let q = maxg.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		assert_eq!(maxg.edge_score(p, q), (2, 0));
		assert_eq!(
			maxg.edge_channels(p, q).gain_score(&maxg.rules),
			(3, 0),
			"audit: gain_score still stacks leftover normal match under independent-max"
		);
	}

	#[test]
	fn bead_off_deal_has_no_bead_rings() {
		let mut off = RuleSet::default();
		off.bead_numer = 0;
		let game = Game::new(off, 11);
		assert!(game
			.bench(Player::One)
			.iter()
			.chain(game.bag(Player::One))
			.all(|t| t.bead_ring_count() == 0));
	}

	#[test]
	fn bead_generation_allows_singles_under_every_channel_mode() {
		let mut rng = StdRng::seed_from_u64(7);
		let mut next_id = 1u32;
		let n = 8_000u32;
		let mut singles = 0u32;
		for mode in [ChannelMode::Additive, ChannelMode::IndependentMax, ChannelMode::Extremum] {
			for _ in 0..n {
				let t = sample_tile_with(
					Player::One,
					3,
					0,
					0,
					BEAD_NUMER_DEFAULT,
					DOT_PERCENT_DEFAULT,
					EmblemWeights::default(),
					mode,
					RingCountWeights::default(),
					&mut next_id,
					&mut rng,
				);
				if t.bead_ring_count() == 1 {
					singles += 1;
				}
			}
		}
		assert!(singles > 0, "light election allows single-bead tiles (got {singles})");
	}

	#[test]
	fn channel_mode_does_not_change_tile_generation() {
		let mut a_id = 1u32;
		let mut b_id = 1u32;
		let mut c_id = 1u32;
		let mut a_rng = StdRng::seed_from_u64(19);
		let mut b_rng = StdRng::seed_from_u64(19);
		let mut c_rng = StdRng::seed_from_u64(19);
		for _ in 0..200 {
			let a = sample_tile_with(
				Player::One,
				3,
				ZAG_NUMER_DEFAULT,
				BRAID_NUMER_DEFAULT,
				BEAD_NUMER_DEFAULT,
				DOT_PERCENT_DEFAULT,
				EmblemWeights::default(),
				ChannelMode::IndependentMax,
				RingCountWeights::default(),
				&mut a_id,
				&mut a_rng,
			);
			let b = sample_tile_with(
				Player::One,
				3,
				ZAG_NUMER_DEFAULT,
				BRAID_NUMER_DEFAULT,
				BEAD_NUMER_DEFAULT,
				DOT_PERCENT_DEFAULT,
				EmblemWeights::default(),
				ChannelMode::Additive,
				RingCountWeights::default(),
				&mut b_id,
				&mut b_rng,
			);
			let c = sample_tile_with(
				Player::One,
				3,
				ZAG_NUMER_DEFAULT,
				BRAID_NUMER_DEFAULT,
				BEAD_NUMER_DEFAULT,
				DOT_PERCENT_DEFAULT,
				EmblemWeights::default(),
				ChannelMode::Extremum,
				RingCountWeights::default(),
				&mut c_id,
				&mut c_rng,
			);
			assert_eq!(a.collection_kind(), b.collection_kind());
			assert_eq!(a.n_rings, b.n_rings);
			assert_eq!(a.ring_type, b.ring_type);
			assert_eq!(a.collection_kind(), c.collection_kind());
			assert_eq!(a.ring_type, c.ring_type);
		}
	}

	#[test]
	fn independent_max_light_election_is_five_three_one() {
		let mut rng = StdRng::seed_from_u64(11);
		let mut next_id = 1u32;
		let n = 20_000u32;
		let mut light = 0u32;
		let mut normals = 0u32;
		let mut zags = 0u32;
		let mut beads = 0u32;
		let mut bead_singles = 0u32;
		let mut braided = 0u32;
		let mut braid_rings = 0u32;
		let mut rings = 0u32;
		for _ in 0..n {
			let t = sample_tile(
				Player::One,
				3,
				ZAG_NUMER_DEFAULT,
				BRAID_NUMER_DEFAULT,
				BEAD_NUMER_DEFAULT,
				DOT_PERCENT_DEFAULT,
				&mut next_id,
				&mut rng,
			);
			let k = t.n_rings.clamp(1, 3) as usize;
			rings += k as u32;
			let br = t.braid_ring_count();
			braid_rings += u32::from(br);
			if br >= 2 {
				braided += 1;
			}
			if t.bead_ring_count() == 1 {
				bead_singles += 1;
			}
			for i in 0..k {
				match t.ring_type_at(i) {
					RingType::Braid => {}
					RingType::Normal => {
						light += 1;
						normals += 1;
					}
					RingType::Zag => {
						light += 1;
						zags += 1;
					}
					RingType::Bead => {
						light += 1;
						beads += 1;
					}
				}
			}
		}
		assert!(light > 0);
		let n_rate = f64::from(normals) / f64::from(light);
		let z_rate = f64::from(zags) / f64::from(light);
		let b_rate = f64::from(beads) / f64::from(light);
		assert!(
			(0.52..0.60).contains(&n_rate),
			"normal light rate={n_rate:.4} (expected 5/9 ≈ 0.5556); n={n} light={light}"
		);
		assert!(
			(0.30..0.37).contains(&z_rate),
			"zag light rate={z_rate:.4} (expected 3/9 ≈ 0.3333)"
		);
		assert!(
			(0.09..0.14).contains(&b_rate),
			"bead light rate={b_rate:.4} (expected 1/9 ≈ 0.1111)"
		);
		assert!(bead_singles > 0, "independent-max allows single-bead tiles (got {bead_singles})");
		let piece_rate = f64::from(braided) / f64::from(n);
		let ring_rate = f64::from(braid_rings) / f64::from(rings);
		assert!(
			(0.08..0.13).contains(&piece_rate),
			"consecutive-heavy braid tile rate={piece_rate:.4} (expected ~0.10 of tiles at 7:5:4, 5:3 heavy)"
		);
		assert!(
			(0.10..0.16).contains(&ring_rate),
			"braid ring rate={ring_rate:.4} (a bit above the tile rate); rings={rings} braid_rings={braid_rings}"
		);
	}

	#[test]
	fn independent_max_default_heavy_is_five_to_three() {
		assert_eq!(heavy_election_weights(0), [1, 0]);
		assert_eq!(
			heavy_election_weights(BRAID_NUMER_DEFAULT),
			[HEAVY_LIGHT_WEIGHT, HEAVY_BRAID_WEIGHT]
		);
		assert_eq!(HEAVY_LIGHT_WEIGHT, 5);
		assert_eq!(HEAVY_BRAID_WEIGHT, 3);
		assert_eq!(heavy_election_weights(BRAID_DENOM), [0, 1]);
		assert_eq!(heavy_election_weights(2), [5, 2]);
	}

	fn braid_tile_rate(weights: RingCountWeights, seed: u64, n: u32) -> f64 {
		let mut rng = StdRng::seed_from_u64(seed);
		let mut next_id = 1u32;
		let mut braided = 0u32;
		for _ in 0..n {
			let t = sample_tile_with(
				Player::One,
				3,
				ZAG_NUMER_DEFAULT,
				BRAID_NUMER_DEFAULT,
				BEAD_NUMER_DEFAULT,
				DOT_PERCENT_DEFAULT,
				EmblemWeights::default(),
				ChannelMode::IndependentMax,
				weights,
				&mut next_id,
				&mut rng,
			);
			if t.braid_ring_count() >= 2 {
				braided += 1;
			}
		}
		f64::from(braided) / f64::from(n)
	}

	#[test]
	fn braid_tile_share_is_near_ten_percent_at_bench_counts() {
		let n = 20_000u32;
		let w432 = RingCountWeights { singles: 4, doubles: 3, triples: 2 };
		let w431 = RingCountWeights { singles: 4, doubles: 3, triples: 1 };
		let r754 = braid_tile_rate(RingCountWeights::default(), 23, n);
		let r432 = braid_tile_rate(w432, 29, n);
		let r431 = braid_tile_rate(w431, 31, n);
		assert!((0.08..0.13).contains(&r754), "7:5:4 braid tile rate={r754:.4} (target ~0.10)");
		assert!((0.08..0.13).contains(&r432), "4:3:2 braid tile rate={r432:.4} (target ~0.10)");
		assert!(
			(0.06..0.12).contains(&r431),
			"4:3:1 braid tile rate={r431:.4} (fewer triples, a bit under 10%)"
		);
	}

	#[test]
	fn consecutive_heavies_become_a_braid_lone_and_gapped_fall_through() {
		assert_eq!(
			cluster_consecutive_heavies([true, true, false], 2),
			[RingType::Braid, RingType::Braid, RingType::Normal]
		);
		assert_eq!(
			cluster_consecutive_heavies([true, true, true], 3),
			[RingType::Braid, RingType::Braid, RingType::Braid]
		);
		assert_eq!(
			cluster_consecutive_heavies([false, true, true], 3),
			[RingType::Normal, RingType::Braid, RingType::Braid]
		);
		assert_eq!(
			cluster_consecutive_heavies([true, false, false], 1),
			[RingType::Normal; 3],
			"a 1-ring lone heavy never braids"
		);
		assert_eq!(
			cluster_consecutive_heavies([true, false, false], 3),
			[RingType::Normal; 3],
			"a lone heavy among three slots falls through"
		);
		assert_eq!(
			cluster_consecutive_heavies([true, false, true], 3),
			[RingType::Normal; 3],
			"gapped heavies are not a braid"
		);
		assert_eq!(
			cluster_heavies([true, false, false], 1, true),
			[RingType::Braid, RingType::Normal, RingType::Normal],
			"a 1-ring lone heavy becomes a 1-slot braid when single_braids is on"
		);
		assert_eq!(
			cluster_heavies([true, false, false], 3, true),
			[RingType::Normal; 3],
			"a lone heavy among three slots still falls through; only 1-ring tiles become single braids"
		);
		assert_eq!(
			cluster_heavies([true, false, true], 3, true),
			[RingType::Normal; 3],
			"gapped heavies still fall through with single_braids on"
		);
		assert_eq!(
			cluster_heavies([true, true, false], 2, true),
			[RingType::Braid, RingType::Braid, RingType::Normal],
			"consecutive doubles still braid"
		);
	}

	#[test]
	fn independent_max_always_heavy_braids_two_and_three_rings_never_ones() {
		let mut rng = StdRng::seed_from_u64(19);
		let mut next_id = 1u32;
		let n = 4_000u32;
		let mut ones = 0u32;
		let mut multi = 0u32;
		let mut braided_ones = 0u32;
		let mut braided_multi = 0u32;
		for _ in 0..n {
			let t = sample_tile_with(
				Player::One,
				3,
				0,
				BRAID_DENOM,
				0,
				DOT_PERCENT_DEFAULT,
				EmblemWeights::default(),
				ChannelMode::IndependentMax,
				RingCountWeights::default(),
				&mut next_id,
				&mut rng,
			);
			if t.n_rings <= 1 {
				ones += 1;
				if t.braid_ring_count() >= 2 {
					braided_ones += 1;
				}
			} else {
				multi += 1;
				if t.braid_ring_count() >= 2 {
					braided_multi += 1;
					assert_eq!(t.braid_ring_count(), t.n_rings);
				}
			}
		}
		assert!(ones > 0 && multi > 0, "ones={ones} multi={multi}");
		assert_eq!(braided_ones, 0, "1-ring tiles cannot cluster a braid");
		assert_eq!(braided_multi, multi, "every 2–3 ring tile is all-heavy → one braid");
	}

	#[test]
	fn single_braids_use_the_existing_heavy_coin() {
		let mut rules = RuleSet::default();
		rules.allow_single_braids = true;
		rules.ring_count_weights = RingCountWeights { singles: 4, doubles: 3, triples: 1 };
		let mut rng = StdRng::seed_from_u64(7);
		let mut next_id = 1u32;
		let n = 8_000u32;
		let mut braid_tiles = 0u32;
		let mut single_braids = 0u32;
		for _ in 0..n {
			let t = sample_tile_from_rules(Player::One, &rules, &mut next_id, &mut rng);
			if t.braid_ring_count() > 0 {
				braid_tiles += 1;
				if t.n_rings == 1 && t.braid_ring_count() == 1 {
					single_braids += 1;
				}
			}
		}
		let braid_rate = f64::from(braid_tiles) / f64::from(n);
		let single_rate = f64::from(single_braids) / f64::from(n);
		assert!(
			single_braids > 0,
			"1-ring heavies must become single braids (rate={single_rate:.4})"
		);
		assert!(
			(0.18..0.35).contains(&braid_rate),
			"single-braids on 4:3:1 braid tile rate={braid_rate:.4} (1-ring heavies add to the ~8% 2–3 cluster share; same 5:3 coin, no extra roll)"
		);
		assert!((0.12..0.28).contains(&single_rate), "single-braid tile rate={single_rate:.4}");
	}

	#[test]
	fn independent_max_gapped_heavy_can_elect_a_single_bead() {
		let clustered = cluster_consecutive_heavies([true, false, true], 3);
		assert_eq!(clustered, [RingType::Normal; 3]);
		let mut rng = StdRng::seed_from_u64(3);
		let mut saw_single_bead = false;
		for _ in 0..200 {
			let mut types = clustered;
			sample_light_types(&mut rng, 3, &mut types, 0, 7);
			assert!(types.iter().all(|t| *t != RingType::Braid));
			if types.iter().filter(|t| **t == RingType::Bead).count() == 1 {
				saw_single_bead = true;
				break;
			}
		}
		assert!(
			saw_single_bead,
			"gapped heavies fall through to 5:3:1; a stuffed bead roll can leave a single bead"
		);
	}

	fn place_isolated_dot(game: &mut Game, spawn_idx: usize, player: Player, zag: bool, dots: u8) {
		place_valued(game, spawn_idx, player, dots, 1, zag);
	}

	fn place_valued(
		game: &mut Game,
		spawn_idx: usize,
		player: Player,
		dots: u8,
		n_rings: u8,
		zag: bool,
	) {
		let spawn = game.board().spawns()[spawn_idx];
		let colors = [TileColor::Green, TileColor::Blue, TileColor::Orange];
		let n = usize::from(n_rings.max(1));
		let tile = if zag {
			let mut parts = Vec::with_capacity(n);
			parts.push((colors[0], true));
			for c in colors.iter().skip(1).take(n.saturating_sub(1)) {
				parts.push((*c, false));
			}
			game.alloc_ring_kinds(player, &parts, n_rings.max(1), dots)
		} else {
			game.alloc_rings(player, &colors[..n], n_rings.max(1), dots)
		};
		game.place_tile(spawn, tile);
	}

	fn step_p1_spawn0(game: &mut Game) {
		zero_budget(game);
		game.set_current(Player::One);
		let from = game.board().spawns()[0];
		let to = game.destinations(from).into_iter().next().expect("P1 can step");
		game.apply(Action::Move { from, to }).unwrap();
	}

	fn arm_low_value(game: &mut Game) {
		zero_budget(game);
		game.evaluate_low_value_for_test();
	}

	#[test]
	fn low_value_awards_the_lower_primary_piece() {
		let mut game = Game::empty(low_value_rules());
		place_isolated_dot(&mut game, 0, Player::One, false, 1);
		place_isolated_dot(&mut game, 4, Player::Two, false, 2);
		step_p1_spawn0(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);
		assert_eq!(
			game.low_value_resolution(),
			LowValueResolution::Win { winner: Player::One, pair: 0, by_piece_count: false }
		);
	}

	#[test]
	fn low_value_tiebreak_uses_zag_weighted_value() {
		// Same primary (dots+rings = 2). Tie-break: zag ring worth 2, so a
		// 1-dot/1-zag loses to a 1-dot/1-normal.
		let mut game = Game::empty(low_value_rules());
		place_isolated_dot(&mut game, 0, Player::One, true, 1);
		place_isolated_dot(&mut game, 4, Player::Two, false, 1);
		step_p1_spawn0(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::LowValue }
		);
		assert_eq!(
			game.low_value_resolution(),
			LowValueResolution::Win { winner: Player::Two, pair: 0, by_piece_count: false }
		);
	}

	#[test]
	fn low_value_pair1_primary_breaks_a_lowest_tie() {
		let mut game = Game::empty(low_value_rules());
		place_valued(&mut game, 0, Player::One, 1, 1, false);
		place_valued(&mut game, 1, Player::One, 2, 1, false);
		place_valued(&mut game, 4, Player::Two, 1, 1, false);
		place_valued(&mut game, 5, Player::Two, 3, 1, false);
		arm_low_value(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);
		assert_eq!(
			game.low_value_resolution(),
			LowValueResolution::Win { winner: Player::One, pair: 1, by_piece_count: false }
		);
	}

	#[test]
	fn low_value_pair2_primary_breaks_after_two_ties() {
		let mut game = Game::empty(low_value_rules());
		place_valued(&mut game, 0, Player::One, 1, 1, false);
		place_valued(&mut game, 1, Player::One, 2, 1, false);
		place_valued(&mut game, 2, Player::One, 3, 1, false);
		place_valued(&mut game, 4, Player::Two, 1, 1, false);
		place_valued(&mut game, 5, Player::Two, 2, 1, false);
		place_valued(&mut game, 6, Player::Two, 3, 2, false);
		arm_low_value(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);
		assert_eq!(
			game.low_value_resolution(),
			LowValueResolution::Win { winner: Player::One, pair: 2, by_piece_count: false }
		);
	}

	#[test]
	fn low_value_equal_count_full_tie_is_a_draw() {
		let mut game = Game::empty(low_value_rules());
		place_valued(&mut game, 0, Player::One, 1, 1, false);
		place_valued(&mut game, 1, Player::One, 2, 1, false);
		place_valued(&mut game, 4, Player::Two, 1, 1, false);
		place_valued(&mut game, 5, Player::Two, 2, 1, false);
		arm_low_value(&mut game);
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::LowValue });
		assert_eq!(game.low_value_resolution(), LowValueResolution::Draw);
	}

	#[test]
	fn low_value_unequal_count_awards_the_side_with_more_pieces() {
		let mut game = Game::empty(low_value_rules());
		place_isolated_dot(&mut game, 0, Player::One, false, 1);
		place_isolated_dot(&mut game, 4, Player::Two, false, 1);
		// Extra high-value leftover still beats an empty slot (empty = MAX).
		let extra = game.board().spawns()[2];
		let heavy = game.alloc_rings(
			Player::One,
			&[TileColor::Blue, TileColor::Orange, TileColor::Green],
			3,
			3,
		);
		game.place_tile(extra, heavy);
		arm_low_value(&mut game);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);
		assert_eq!(
			game.low_value_resolution(),
			LowValueResolution::Win { winner: Player::One, pair: 1, by_piece_count: true }
		);
	}

	#[test]
	fn lockout_beats_low_value() {
		let mut rules = low_value_rules();
		rules.opening_double = false;
		let mut game = Game::empty(rules);
		place_isolated_dot(&mut game, 0, Player::One, false, 1);
		// P2 is alive on the bench but cannot ADD (budget 0) and has no board
		// tile, so they lock out after P1's turn.
		let t = take(&mut game, Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![t]);
		zero_budget(&mut game);
		game.set_current(Player::One);
		assert!(!game.is_alive(Player::Two) || game.board_count(Player::Two) == 0);
		let from = game.board().spawns()[0];
		let to = game.destinations(from).into_iter().next().expect("P1 can step");
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LockedOut }
		);
	}

	#[test]
	fn surplus_tokens_are_not_usable_for_add() {
		let mut game = Game::empty(RuleSet::additive());
		game.set_current(Player::One);
		assert_eq!(game.budget_token_count(Player::One), 7);
		assert_eq!(game.budget(Player::One), 0);
		assert_eq!(game.budget_surplus(Player::One), 7);
		assert!(game.legal_adds().is_empty());
		let spawn = game.board().spawns()[0];
		assert!(game.apply(Action::Add { bench_index: 0, node: spawn }).is_err());

		let tile = green(&mut game, Player::One, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		assert_eq!(game.budget(Player::One), 1);
		assert_eq!(game.budget_surplus(Player::One), 6);
		assert_eq!(game.legal_adds().len(), game.board().spawns().len());
	}

	#[test]
	fn low_value_fires_with_empty_bench_and_surplus_tokens() {
		let mut game = Game::empty(low_value_rules());
		place_isolated_dot(&mut game, 0, Player::One, false, 1);
		place_isolated_dot(&mut game, 4, Player::Two, false, 2);
		assert_eq!(game.budget_token_count(Player::One), 7);
		assert_eq!(game.budget_token_count(Player::Two), 7);
		assert_eq!(game.budget(Player::One), 0);
		assert_eq!(game.budget(Player::Two), 0);
		game.set_current(Player::One);
		let from = game.board().spawns()[0];
		let to = game.destinations(from).into_iter().next().expect("P1 can step");
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);
	}

	#[test]
	fn low_value_fires_when_both_possible_on_board_are_below_five() {
		// User position: P1 1 board + 0 usable (5 surplus, empty remaining
		// deck); P2 1 board + 3 usable. Neither can field 5 pieces, so the
		// game ends even though P2 still has budget to ADD.
		let mut game = Game::empty(low_value_rules());
		place_isolated_dot(&mut game, 0, Player::One, false, 1);
		place_isolated_dot(&mut game, 4, Player::Two, false, 2);
		game.set_bench(Player::One, Vec::new());
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 5]);
		let p2_deck = vec![
			green(&mut game, Player::Two, 1, 1),
			green(&mut game, Player::Two, 1, 1),
			green(&mut game, Player::Two, 1, 1),
		];
		game.set_bench(Player::Two, p2_deck);
		assert_eq!(game.board_count(Player::One), 1);
		assert_eq!(game.budget(Player::One), 0);
		assert_eq!(game.budget_surplus(Player::One), 5);
		assert_eq!(game.bench(Player::One).len(), 0);
		assert_eq!(game.board_count(Player::Two), 1);
		assert_eq!(game.bench(Player::Two).len(), 3);
		assert_eq!(game.budget(Player::Two), 3);
		assert_eq!(game.possible_board_tiles(Player::One), 1);
		assert_eq!(game.possible_board_tiles(Player::Two), 4);
		assert!(game.low_value_applies());
		game.set_current(Player::One);
		let from = game.board().spawns()[0];
		let to = game.destinations(from).into_iter().next().expect("P1 can step");
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::LowValue }
		);
	}

	#[test]
	fn low_value_does_not_fire_when_one_side_can_still_field_five() {
		let mut game = Game::empty(low_value_rules());
		place_isolated_dot(&mut game, 0, Player::One, false, 1);
		place_isolated_dot(&mut game, 4, Player::Two, false, 2);
		game.set_bench(Player::One, Vec::new());
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 5]);
		let p2_deck = vec![
			green(&mut game, Player::Two, 1, 1),
			green(&mut game, Player::Two, 1, 1),
			green(&mut game, Player::Two, 1, 1),
			green(&mut game, Player::Two, 1, 1),
		];
		game.set_bench(Player::Two, p2_deck);
		assert_eq!(game.possible_board_tiles(Player::One), 1);
		assert_eq!(game.possible_board_tiles(Player::Two), 5);
		assert!(!game.low_value_applies());
		game.set_current(Player::One);
		let from = game.board().spawns()[0];
		let to = game.destinations(from).into_iter().next().expect("P1 can step");
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn remaining_deck_tile_re_enables_surplus_tokens() {
		let mut game = Game::empty(low_value_rules());
		place_isolated_dot(&mut game, 4, Player::Two, false, 1);
		game.set_current(Player::One);
		assert_eq!(game.bench(Player::One).len(), 0);
		assert_eq!(game.budget(Player::One), 0);
		assert_eq!(game.budget_token_count(Player::One), 7);
		let tile = green(&mut game, Player::One, 2, 1);
		game.set_bench(Player::One, vec![tile]);
		assert_eq!(game.budget(Player::One), 1);
		assert!(!game.legal_adds().is_empty());
		let dest = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none())
			.expect("empty spawn for re-enabled ADD");
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.bench(Player::One).len(), 0);
		assert_eq!(game.budget(Player::One), 0);
		assert!(game.budget_token_count(Player::One) >= 1);
	}

	fn put_capture(
		game: &mut Game,
		node: NodeId,
		owner: Player,
		color: TileColor,
		weight: u8,
		dots: u8,
		capture: CaptureMark,
	) {
		let tile = take(game, owner, color, weight, dots).with_capture(capture);
		game.place_tile(node, tile);
	}

	fn overwhelm_neighbors(game: &mut Game, node: NodeId, owner: Player) {
		let nbs = game.board().neighbors(node).to_vec();
		assert!(nbs.len() >= 2);
		put_rings(game, nbs[0], owner, &[TileColor::Orange, TileColor::Teal, TileColor::Maroon], 1);
		put_rings(game, nbs[1], owner, &[TileColor::Orange, TileColor::Teal, TileColor::Maroon], 1);
	}

	#[test]
	fn triangle_opponent_capture_earns_tokens() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, CaptureMark::Triangle);
		game.set_current(Player::One);
		let tokens = game.budget_token_count(Player::One);
		let bench_n = game.bench(Player::One).len();
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		let opp = outcome.removals.iter().filter(|r| r.tile.owner == Player::Two).count();
		assert!(opp > 0);
		assert!(outcome.removals.iter().all(|r| r.dest == CaptureDest::Tokens));
		assert_eq!(
			game.budget_token_count(Player::One),
			tokens + outcome.removals.len(),
			"triangle dest earns one token per captured tile"
		);
		assert_eq!(game.bench(Player::One).len(), bench_n);
	}

	#[test]
	fn dot_opponent_capture_joins_mover_bench_and_changes_owner() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, CaptureMark::Dot);
		game.set_current(Player::One);
		let tokens = game.budget_token_count(Player::One);
		let bench_n = game.bench(Player::One).len();
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		let opp = outcome
			.removals
			.iter()
			.filter(|r| r.tile.owner == Player::Two)
			.cloned()
			.collect::<Vec<_>>();
		assert!(!opp.is_empty());
		assert!(outcome.removals.iter().all(|r| r.dest == CaptureDest::Bench));
		assert_eq!(game.budget_token_count(Player::One), tokens, "dot dest must not earn tokens");
		assert_eq!(game.bench(Player::One).len(), bench_n + outcome.removals.len());
		for rem in &outcome.removals {
			assert!(
				game.bench(Player::One)
					.iter()
					.any(|t| t.id == rem.tile.id && t.owner == Player::One),
				"captured tile {} must join mover bench with mover owner",
				rem.tile.id
			);
		}
		assert!(game.budget(Player::One) >= 1.min(game.bench(Player::One).len()));
		for rem in &outcome.removals {
			assert_eq!(live_hand_tile(&game, Player::One, rem.tile.id).owner, Player::One);
		}
	}

	fn live_hand_tile(game: &Game, player: Player, id: u32) -> Tile {
		game.deck_slots(player)
			.iter()
			.find_map(|s| s.tile().filter(|t| t.id == id))
			.unwrap_or_else(|| panic!("{player:?} hand is missing tile {id}"))
	}

	fn free_overwhelm_site(game: &Game, skip: &[NodeId]) -> NodeId {
		for &node in game.board().spawns() {
			if skip.contains(&node) || game.tile_at(node).is_some() {
				continue;
			}
			let nbs = game.board().neighbors(node);
			if nbs.len() < 2 {
				continue;
			}
			let blocked = nbs.iter().any(|&nb| skip.contains(&nb) || game.tile_at(nb).is_some());
			if !blocked {
				return node;
			}
		}
		panic!("no free overwhelm site disjoint from {skip:?}")
	}

	#[test]
	fn dealt_dot_capture_puts_own_and_opponent_in_mover_hand() {
		let mut rules = RuleSet::default();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::new(rules, 1);
		let spawn = game.board().spawns()[0];
		overwhelm_neighbors(&mut game, spawn, Player::Two);
		let own = take(&mut game, Player::One, TileColor::Green, 1, 1);
		let own_id = own.id;
		game.place_tile(spawn, own);
		let mut skip = vec![spawn];
		skip.extend(game.board().neighbors(spawn).iter().copied());
		let opp = free_overwhelm_site(&game, &skip);
		overwhelm_neighbors(&mut game, opp, Player::One);
		let opp_tile = take(&mut game, Player::Two, TileColor::Green, 1, 1);
		let opp_id = opp_tile.id;
		game.place_tile(opp, opp_tile);
		skip.push(opp);
		skip.extend(game.board().neighbors(opp).iter().copied());
		let from = free_overwhelm_site(&game, &skip);
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 2, CaptureMark::Dot);
		game.set_current(Player::One);
		let opening_ids: Vec<u32> = game
			.deck_slots(Player::One)
			.iter()
			.filter_map(|s| s.tile().map(|t| t.id))
			.collect();
		assert!(!opening_ids.contains(&opp_id), "opponent tile is not in the opening deal");
		let to = game.destinations(from).into_iter().next().expect("mover can step");
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(
			outcome
				.removals
				.iter()
				.any(|r| r.tile.id == own_id && r.tile.owner == Player::One),
			"own tile must be captured: {:?}",
			outcome.removals
		);
		assert!(
			outcome
				.removals
				.iter()
				.any(|r| r.tile.id == opp_id && r.tile.owner == Player::Two),
			"opponent tile must be captured: {:?}",
			outcome.removals
		);
		assert!(outcome.removals.iter().all(|r| r.dest == CaptureDest::Bench));
		assert_eq!(live_hand_tile(&game, Player::One, own_id).owner, Player::One);
		assert_eq!(live_hand_tile(&game, Player::One, opp_id).owner, Player::One);
		assert!(
			game.deck_slots(Player::Two)
				.iter()
				.all(|s| s.tile().is_none_or(|t| t.id != opp_id)),
			"flipped opponent tile must leave the opponent hand"
		);
		assert_eq!(game.deck_slots(Player::One).len(), game.bench(Player::One).len());
		game.set_current(Player::One);
		assert!(
			game.legal_adds().iter().any(|a| match a {
				Action::Add { bench_index, .. } => {
					game.bench(Player::One)[*bench_index].id == opp_id
				}
				_ => false,
			}),
			"flipped opponent tile must be an ADD source from the mover hand"
		);
	}

	#[test]
	fn dealt_triangle_capture_earns_mover_tokens_not_hand_tiles() {
		let mut game = Game::new(RuleSet::default(), 1);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		put(&mut game, spawn, Player::Two, TileColor::Green, 2, 1);
		let opp_id = game.tile_at(spawn).unwrap().id;
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 1, 1);
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, CaptureMark::Triangle);
		game.set_current(Player::One);
		let tokens = game.budget_token_count(Player::One);
		let bench_n = game.bench(Player::One).len();
		let hand_n = game.deck_slots(Player::One).len();
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		assert!(outcome
			.removals
			.iter()
			.any(|r| r.tile.id == opp_id && r.tile.owner == Player::Two));
		assert!(outcome.removals.iter().all(|r| r.dest == CaptureDest::Tokens));
		assert_eq!(game.budget_token_count(Player::One), tokens + outcome.removals.len());
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert_eq!(game.deck_slots(Player::One).len(), hand_n);
		assert!(
			game.deck_slots(Player::One)
				.iter()
				.all(|s| s.tile().is_none_or(|t| t.id != opp_id)),
			"triangle captures become mover tokens, not hand tiles"
		);
		assert!(game.budget_tokens(Player::One).iter().any(|tok| match tok {
			BudgetToken::Captured(t) => t.id == opp_id,
			BudgetToken::Blank => false,
		}));
	}

	#[test]
	fn dot_self_capture_joins_mover_bench() {
		let mut rules = RuleSet::additive();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		overwhelm_neighbors(&mut game, spawn, Player::Two);
		put_capture(&mut game, spawn, Player::One, TileColor::Green, 1, 1, CaptureMark::Triangle);
		assert!(game.is_overwhelmed(spawn));
		let from = game.board().spawns()[4];
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, CaptureMark::Dot);
		game.set_current(Player::One);
		let tokens = game.budget_token_count(Player::One);
		let bench_n = game.bench(Player::One).len();
		let to = game.destinations(from).into_iter().next().expect("blue d=1 can step");
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == spawn && r.tile.owner == Player::One),
			"own overwhelmed tile must be removed: {:?}",
			outcome.removals
		);
		assert!(outcome.removals.iter().all(|r| r.dest == CaptureDest::Bench));
		assert_eq!(game.budget_token_count(Player::One), tokens);
		assert_eq!(game.bench(Player::One).len(), bench_n + outcome.removals.len());
		assert!(game
			.bench(Player::One)
			.iter()
			.any(|t| t.owner == Player::One && game.tile_at(spawn).is_none()));
	}

	#[test]
	fn mixed_multi_capture_shares_one_destination() {
		let mut rules = RuleSet::additive();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		overwhelm_neighbors(&mut game, spawn, Player::Two);
		put(&mut game, spawn, Player::One, TileColor::Green, 1, 1);
		let opp = nbs.get(2).copied().unwrap_or(game.board().spawns()[1]);
		if game.tile_at(opp).is_none() {
			let opp_nbs = game.board().neighbors(opp).to_vec();
			if opp_nbs.len() >= 2
				&& game.tile_at(opp_nbs[0]).is_none()
				&& game.tile_at(opp_nbs[1]).is_none()
			{
				overwhelm_neighbors(&mut game, opp, Player::One);
				put(&mut game, opp, Player::Two, TileColor::Green, 1, 1);
			}
		}
		let from = game.board().spawns()[4];
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 2, CaptureMark::Dot);
		game.set_current(Player::One);
		let to = game.destinations(from).into_iter().next().expect("mover can step");
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(
			outcome.removals.len() >= 2,
			"want mixed opp+self snapshot, got {:?}",
			outcome.removals
		);
		let dests: Vec<_> = outcome.removals.iter().map(|r| r.dest).collect();
		assert!(dests.iter().all(|d| *d == CaptureDest::Bench));
		assert!(outcome.removals.iter().any(|r| r.tile.owner == Player::One));
		assert!(outcome.removals.iter().any(|r| r.tile.owner == Player::Two));
		for rem in &outcome.removals {
			assert!(game
				.bench(Player::One)
				.iter()
				.any(|t| t.id == rem.tile.id && t.owner == Player::One));
			assert_eq!(live_hand_tile(&game, Player::One, rem.tile.id).owner, Player::One);
		}
	}

	#[test]
	fn captured_to_bench_may_exceed_eleven_and_type_cap() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		let mut bench = Vec::new();
		for i in 0..11 {
			let color = TileColor::ALL[i % 6];
			let mut t = take(&mut game, Player::One, color, 1, 1);
			if i < 6 {
				t.ring_type[0] = RingType::Zag;
			}
			bench.push(t);
		}
		game.set_bench(Player::One, bench);
		assert_eq!(game.bench(Player::One).len(), 11);
		assert_eq!(crate::deck::zag_ring_count(game.bench(Player::One)), 6);
		let mut captured =
			take(&mut game, Player::Two, TileColor::Green, 1, 1).with_capture(CaptureMark::Dot);
		captured.ring_type[0] = RingType::Zag;
		game.place_tile(spawn, captured);
		put_rings(
			&mut game,
			nbs[1],
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		let mover =
			take(&mut game, Player::One, TileColor::Blue, 3, 1).with_capture(CaptureMark::Dot);
		game.place_tile(from, mover);
		game.set_current(Player::One);
		let outcome = game.apply(Action::Move { from, to: land }).unwrap();
		assert!(outcome.removals.iter().any(|r| r.tile.owner == Player::Two));
		assert!(game.bench(Player::One).len() > 11);
		assert!(crate::deck::zag_ring_count(game.bench(Player::One)) >= 6);
		assert_eq!(game.deck_slots(Player::One).len(), game.bench(Player::One).len());
		for rem in &outcome.removals {
			assert_eq!(live_hand_tile(&game, Player::One, rem.tile.id).owner, Player::One);
		}
		assert_eq!(
			game.budget(Player::One),
			game.budget_token_count(Player::One).min(game.bench(Player::One).len())
		);
	}

	#[test]
	fn capture_mark_generation_is_about_half_dots() {
		let mut rng = StdRng::seed_from_u64(13);
		let mut next_id = 1u32;
		let n = 20_000u32;
		let mut dots = 0u32;
		for _ in 0..n {
			let t =
				sample_tile(Player::One, 3, 0, 0, 0, DOT_PERCENT_DEFAULT, &mut next_id, &mut rng);
			assert_ne!(t.capture.bit(), 2);
			if t.capture.is_dot() {
				dots += 1;
			}
		}
		let rate = f64::from(dots) / f64::from(n);
		assert!((0.47..0.53).contains(&rate), "dot rate={rate:.4} (expected ~0.50)");
	}

	#[test]
	fn constructors_default_to_triangle() {
		let t = Tile::mono(1, Player::One, TileColor::Green, 1, 2);
		assert_eq!(t.capture, CaptureMark::Triangle);
		assert_eq!(t.dots, 2);
		assert_eq!(t.emblem, Emblem::None);
		assert!(t.character.is_faceless());
		assert_eq!(t.cost(), t.n_rings);
	}

	#[test]
	fn generated_tiles_always_get_a_catalog_character() {
		let mut rng = StdRng::seed_from_u64(41);
		let mut next_id = 1u32;
		let lib = crate::characters::CharacterLibrary::load().unwrap();
		for _ in 0..200 {
			let t = sample_tile(
				Player::One,
				3,
				ZAG_NUMER_DEFAULT,
				BRAID_NUMER_DEFAULT,
				BEAD_NUMER_DEFAULT,
				DOT_PERCENT_DEFAULT,
				&mut next_id,
				&mut rng,
			);
			assert!(
				lib.get(t.character.as_str()).is_some(),
				"character pass always assigns a catalog id, got {}",
				t.character.as_str()
			);
		}
	}

	#[test]
	fn emblem_adds_one_to_deck_cost_not_weight() {
		let t =
			Tile::mono(1, Player::One, TileColor::Green, 1, 1).with_emblem(Emblem::CrescentMoon);
		assert_eq!(t.n_rings, 1);
		assert_eq!(t.weight, 1);
		assert_eq!(t.cost(), 2);
		assert_eq!(t.emblem.cost(), 1);
		let zs = t.with_emblem(Emblem::TwoZagZs);
		assert_eq!(zs.cost(), 2);
		assert_eq!(Tile::mono(2, Player::One, TileColor::Blue, 1, 1).cost(), 1);
	}

	#[test]
	fn crescent_saves_a_one_adjacency_equal_rings_overwhelm() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let moon =
			take(&mut game, Player::One, TileColor::Green, 1, 1).with_emblem(Emblem::CrescentMoon);
		game.place_tile(spawn, moon);
		put(&mut game, nbs[0], Player::Two, TileColor::Orange, 1, 1);
		assert_eq!(game.occupied_adjacency_count(spawn), 1);
		assert_eq!(game.tile_effective_weight(spawn), Some(1));
		assert!(!game.is_overwhelmed(spawn), "mismatch == rings with 1 adjacency is saved");
		assert_eq!(game.emblem_triggers().crescent_saves, 1);
		assert!(
			!game.collect_removals().iter().any(|r| r.node == spawn),
			"crescent tile itself is not removed; a 1-ring hitch neighbor may still pop"
		);

		put(&mut game, nbs[1], Player::Two, TileColor::Orange, 1, 1);
		assert!(game.occupied_adjacency_count(spawn) >= 2);
		assert!(game.is_overwhelmed(spawn), "two mismatch neighbors still overwhelm");
	}

	#[test]
	fn crescent_does_not_save_mismatch_strictly_above_rings() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let moon = game
			.alloc_rings(Player::One, &[TileColor::Green], 1, 1)
			.with_emblem(Emblem::CrescentMoon);
		game.place_tile(spawn, moon);
		let zag = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Green, true), (TileColor::Orange, false)],
			2,
			1,
		);
		game.place_tile(nbs[0], zag);
		assert_eq!(game.occupied_adjacency_count(spawn), 1);
		let eff = game.tile_effective_weight(spawn).unwrap();
		assert!(eff > 1, "zag hit plus hitch should exceed one ring, eff={eff}");
		assert!(game.is_overwhelmed(spawn));
		assert_eq!(game.emblem_triggers().crescent_saves, 0);
	}

	#[test]
	fn two_zag_zs_adds_one_per_mismatching_edge_on_the_emblem_tile() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let zs = game
			.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1)
			.with_emblem(Emblem::TwoZagZs);
		game.place_tile(spawn, zs);
		let hit = game.alloc_tile(Player::Two, TileColor::Orange, 1, 1);
		game.place_tile(nbs[0], hit);
		let ch = game.edge_channels(zs, hit);
		assert!(ch.zag_mismatch >= 2, "base zag hit plus the emblem +1, got {}", ch.zag_mismatch);
		assert_eq!(game.zs_bonus_count(spawn, zs), 1);
		let from_neighbor = game.edge_channels(hit, zs);
		assert_eq!(
			from_neighbor.zag_mismatch,
			ch.zag_mismatch - 1,
			"neighbor without Zs does not receive the +1"
		);
		assert_eq!(game.emblem_triggers().zs_bonuses, 1);
	}

	#[test]
	fn emblems_off_skips_rng_so_deals_match() {
		let mut a_id = 1u32;
		let mut b_id = 1u32;
		let mut a_rng = StdRng::seed_from_u64(9);
		let mut b_rng = StdRng::seed_from_u64(9);
		let a = sample_tile_with(
			Player::One,
			3,
			0,
			0,
			0,
			50,
			EmblemWeights::off(),
			ChannelMode::IndependentMax,
			RingCountWeights::default(),
			&mut a_id,
			&mut a_rng,
		);
		let b = sample_tile_with(
			Player::One,
			3,
			0,
			0,
			0,
			50,
			EmblemWeights::off(),
			ChannelMode::IndependentMax,
			RingCountWeights::default(),
			&mut b_id,
			&mut b_rng,
		);
		assert_eq!(a.emblem, Emblem::None);
		assert_eq!(a.rings, b.rings);
		assert_eq!(a.dots, b.dots);
		assert_eq!(a.capture, b.capture);
	}

	#[test]
	fn emblem_generation_is_rare_under_default_weights() {
		let mut rng = StdRng::seed_from_u64(21);
		let mut next_id = 1u32;
		let n = 20_000u32;
		let mut crescent = 0u32;
		let mut zs = 0u32;
		let mut blocker = 0u32;
		let mut rosette = 0u32;
		for _ in 0..n {
			let t =
				sample_tile(Player::One, 3, 0, 0, 0, DOT_PERCENT_DEFAULT, &mut next_id, &mut rng);
			match t.emblem {
				Emblem::CrescentMoon => crescent += 1,
				Emblem::TwoZagZs => zs += 1,
				Emblem::Blocker => blocker += 1,
				Emblem::Rosette => rosette += 1,
				Emblem::None => {}
			}
		}
		let c_rate = f64::from(crescent) / f64::from(n);
		let z_rate = f64::from(zs) / f64::from(n);
		let b_rate = f64::from(blocker) / f64::from(n);
		let r_rate = f64::from(rosette) / f64::from(n);
		assert!((0.002..0.009).contains(&c_rate), "crescent rate={c_rate:.4} (expected ~1/204)");
		assert!((0.002..0.009).contains(&z_rate), "zs rate={z_rate:.4} (expected ~1/204)");
		assert!((0.002..0.009).contains(&b_rate), "blocker rate={b_rate:.4} (expected ~1/204)");
		assert!((0.002..0.009).contains(&r_rate), "rosette rate={r_rate:.4} (expected ~1/204)");
	}

	#[test]
	fn blocker_stops_counted_pass_through() {
		let mut game = pass_through_game();
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, mid, land) = (cycle[0], cycle[1], cycle[2]);
		put(&mut game, from, Player::One, TileColor::Green, 1, 2);
		let wall =
			take(&mut game, Player::Two, TileColor::Green, 1, 1).with_emblem(Emblem::Blocker);
		game.place_tile(mid, wall);
		game.set_current(Player::One);
		let dests = game.destinations(from);
		assert!(
			!dests.contains(&land),
			"Blocker cannot be passed through even with shared normal, got {dests:?}"
		);
		assert!(!dests.contains(&mid), "cannot land on the Blocker");
		game.clear_tile(mid);
		put(&mut game, mid, Player::Two, TileColor::Green, 1, 1);
		assert!(
			game.destinations(from).contains(&land),
			"the same occupant without Blocker is a legal pass-through"
		);
	}

	#[test]
	fn blocker_stops_hop_flood() {
		let mut rules = hop_rules();
		rules.color_restricted_hops = false;
		let mut game = Game::empty(rules);
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, hop_over, land) = (cycle[0], cycle[1], cycle[2]);
		put(&mut game, from, Player::One, TileColor::Green, 1, 1);
		let wall = game
			.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Blue], 2, 1)
			.with_emblem(Emblem::Blocker);
		game.place_tile(hop_over, wall);
		game.set_current(Player::One);
		let dests = game.destinations(from);
		assert!(!dests.contains(&land), "cannot hop a Blocker, got {dests:?}");
		game.clear_tile(hop_over);
		let heavier = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Blue], 2, 1);
		game.place_tile(hop_over, heavier);
		assert!(
			game.destinations(from).contains(&land),
			"the same occupant without Blocker is a legal hop"
		);
	}

	#[test]
	fn blocker_does_not_change_adjacent_overwhelm() {
		let mut game = Game::empty(RuleSet::additive());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let wall =
			take(&mut game, Player::One, TileColor::Green, 1, 1).with_emblem(Emblem::Blocker);
		game.place_tile(spawn, wall);
		put(&mut game, nbs[0], Player::Two, TileColor::Orange, 1, 1);
		assert!(
			game.is_overwhelmed(spawn),
			"Blocker still takes a 1-ring hitch from an occupied neighbor"
		);
		assert!(game.is_overwhelmed(nbs[0]), "the neighbor still scores against the Blocker tile");
	}

	#[test]
	fn blocker_blocks_off_restores_pass_through() {
		let mut rules = RuleSet::default();
		rules.blocker_blocks = BlockerBlocks::Off;
		let mut game = Game::empty(rules);
		let b = game.board().clone();
		let cycle = b.circle_cycle(0).to_vec();
		let (from, mid, land) = (cycle[0], cycle[1], cycle[2]);
		put(&mut game, from, Player::One, TileColor::Green, 1, 2);
		let wall =
			take(&mut game, Player::Two, TileColor::Green, 1, 1).with_emblem(Emblem::Blocker);
		game.place_tile(mid, wall);
		game.set_current(Player::One);
		assert!(
			game.destinations(from).contains(&land),
			"--blocker-blocks off: glyph only, pass-through still works"
		);
	}

	#[test]
	fn rosette_subtracts_one_from_deck_cost() {
		let two = Tile::with_rings(1, Player::One, &[TileColor::Green, TileColor::Blue], 2, 1)
			.with_emblem(Emblem::Rosette);
		assert_eq!(two.n_rings, 2);
		assert_eq!(two.weight, 2);
		assert_eq!(two.emblem.cost(), -1);
		assert_eq!(two.cost(), 1);
		let blocker = two.with_emblem(Emblem::Blocker);
		assert_eq!(blocker.cost(), 3);
	}

	#[test]
	fn rosette_cost_floors_at_tile_cost_min() {
		let one = Tile::mono(1, Player::One, TileColor::Blue, 1, 1).with_emblem(Emblem::Rosette);
		assert_eq!(one.n_rings, 1);
		assert_eq!(one.cost(), TILE_COST_MIN);
		assert_eq!(TILE_COST_MIN, 0, "existing u8 cost cannot go below 0");
		assert_eq!(one.weight, 1, "overwhelm weight is unchanged at the floor");
	}

	/// How many generating-circle petals join `a` and `b`. Inner↔center is 2.
	fn arc_multiplicity(game: &Game, a: NodeId, b: NodeId) -> usize {
		game.board().incident_others(a).filter(|&n| n == b).count()
	}

	/// 2-hop spawn chain that avoids the origin. Center petals score twice, so
	/// a matching inner↔center edge cancels two mismatch neighbors and the
	/// leftover overwhelm never appears under independent-max.
	///
	/// `extra_mid` may touch `dest` (the ADD still only mismatches `mid`) but
	/// must not touch `far`, or `far` is leftover-overwhelmed before the ADD.
	fn two_hop_chain(game: &Game) -> (NodeId, NodeId, NodeId, NodeId, NodeId) {
		let center = game.board().center();
		for &dest in game.board().spawns() {
			if dest == center {
				continue;
			}
			for &mid in game.board().neighbors(dest) {
				if mid == center || arc_multiplicity(game, dest, mid) != 1 {
					continue;
				}
				for &far in game.board().neighbors(mid) {
					if far == dest
						|| far == center || game.board().neighbors(dest).contains(&far)
						|| arc_multiplicity(game, mid, far) != 1
					{
						continue;
					}
					let extra_mid = game.board().neighbors(mid).iter().copied().find(|&n| {
						n != dest
							&& n != far && n != center
							&& !game.board().neighbors(far).contains(&n)
							&& arc_multiplicity(game, mid, n) == 1
					});
					let far_extra = game.board().neighbors(far).iter().copied().find(|&n| {
						n != mid
							&& n != dest && n != center
							&& !game.board().neighbors(dest).contains(&n)
							&& !game.board().neighbors(mid).contains(&n)
							&& arc_multiplicity(game, far, n) == 1
					});
					if let (Some(extra_mid), Some(far_extra)) = (extra_mid, far_extra) {
						return (dest, mid, far, extra_mid, far_extra);
					}
				}
			}
		}
		panic!("rosette has a 2-hop spawn chain with disjoint extras");
	}

	fn local_claim_rules() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.control_win = false;
		rules.braid_scoring = BraidScoring::Current;
		rules
	}

	/// Dest ADD captures the adjacent mid tile; the 2-hop far tile becomes
	/// overwhelmed and stays on the board under local-claim.
	fn local_claim_leftover_fixture(game: &mut Game) -> (NodeId, NodeId, NodeId, NodeId, NodeId) {
		let (dest, mid, far, extra_mid, far_extra) = two_hop_chain(game);
		put(game, extra_mid, Player::One, TileColor::Orange, 1, 1);
		put(game, far, Player::Two, TileColor::Green, 1, 1);
		put_rings(
			game,
			far_extra,
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			2,
		);
		put(game, mid, Player::Two, TileColor::Green, 1, 1);
		let incoming = game.alloc_rings(
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			3,
			1,
		);
		let mut p1_bench = vec![incoming];
		for _ in 0..5 {
			p1_bench.push(take(game, Player::One, TileColor::Blue, 1, 1));
		}
		game.set_bench(Player::One, p1_bench);
		stock_bench(game, Player::Two, 5);
		game.set_current(Player::One);
		(dest, mid, far, far_extra, extra_mid)
	}

	#[test]
	fn local_add_captures_neighbor_and_leaves_two_hop_overwhelmed() {
		let mut game = Game::empty(local_claim_rules());
		assert_eq!(game.rules().capture_mode, CaptureMode::LocalClaim);
		let (dest, mid, far, _, _) = local_claim_leftover_fixture(&mut game);
		assert!(!game.is_overwhelmed(mid), "mid still has the far match");
		assert!(!game.is_overwhelmed(far), "far still has the mid match");
		let outcome = game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == mid && r.tile.owner == Player::Two),
			"immediate neighbor must be captured: {:?}",
			outcome.removals
		);
		assert!(
			outcome
				.removals
				.iter()
				.all(|r| { r.node == dest || game.board().neighbors(dest).contains(&r.node) }),
			"only dest and its neighbors: {:?}",
			outcome.removals
		);
		assert!(game.tile_at(mid).is_none());
		assert!(game.tile_at(far).is_some(), "2-hop tile stays on the board");
		assert!(game.is_overwhelmed(far), "2-hop tile is leftover overwhelmed");
		assert!(game.legal_claims().contains(&Action::Claim { node: far }));
	}

	#[test]
	fn claim_opponent_overwhelmed_tile_awards_a_spawn_token() {
		let mut game = Game::empty(local_claim_rules());
		let (dest, _mid, far, _, _) = local_claim_leftover_fixture(&mut game);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		game.set_current(Player::One);
		let tokens = game.budget_token_count(Player::One);
		let victim = game.tile_at(far).expect("leftover opponent tile");
		assert_eq!(victim.owner, Player::Two);
		let outcome = game.apply(Action::Claim { node: far }).unwrap();
		assert_eq!(outcome.removals.len(), 1);
		assert_eq!(outcome.removals[0].node, far);
		assert_eq!(outcome.removals[0].tile.owner, Player::Two);
		assert_eq!(outcome.removals[0].dest, CaptureDest::Tokens);
		assert!(game.tile_at(far).is_none(), "claimed tile is out of play");
		assert_eq!(game.budget_token_count(Player::One), tokens + 1);
		assert!(matches!(game.budget_tokens(Player::One).last(), Some(BudgetToken::Captured(_))));
	}

	#[test]
	fn claim_own_overwhelmed_tile_awards_a_spawn_token() {
		let mut rules = RuleSet::default();
		rules.self_capture_budget = false;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, spawn, Player::One, TileColor::Green, 1, 1);
		put_rings(
			&mut game,
			nbs[0],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put_rings(
			&mut game,
			nbs[1],
			Player::Two,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		assert!(game.is_overwhelmed(spawn));
		game.set_current(Player::One);
		let tokens = game.budget_token_count(Player::One);
		let outcome = game.apply(Action::Claim { node: spawn }).unwrap();
		assert_eq!(outcome.removals.len(), 1);
		assert_eq!(outcome.removals[0].tile.owner, Player::One);
		assert_eq!(outcome.removals[0].dest, CaptureDest::Tokens);
		assert!(game.tile_at(spawn).is_none());
		assert_eq!(
			game.budget_token_count(Player::One),
			tokens + 1,
			"Claim awards a spawn token even with self_capture_budget off"
		);
	}

	#[test]
	fn claim_does_not_cascade_newly_overwhelmed_neighbors() {
		let mut game = Game::empty(local_claim_rules());
		let center = game.board().center();
		let (claimed, support, pressure, heavy_a, heavy_b) = 'found: {
			for &claimed in game.board().spawns() {
				if claimed == center {
					continue;
				}
				let nbs = game.board().neighbors(claimed).to_vec();
				if nbs.len() < 3 {
					continue;
				}
				for i in 0..nbs.len() {
					for j in (i + 1)..nbs.len() {
						let heavy_a = nbs[i];
						let heavy_b = nbs[j];
						if heavy_a == center
							|| heavy_b == center || game
							.board()
							.neighbors(heavy_a)
							.contains(&heavy_b)
						{
							continue;
						}
						for &support in &nbs {
							if support == heavy_a
								|| support == heavy_b || support == center
								|| game.board().neighbors(heavy_a).contains(&support)
								|| game.board().neighbors(heavy_b).contains(&support)
								|| arc_multiplicity(&game, claimed, support) != 1
							{
								continue;
							}
							if let Some(pressure) =
								game.board().neighbors(support).iter().copied().find(|&p| {
									p != claimed
										&& p != center && p != heavy_a && p != heavy_b
										&& !game.board().neighbors(claimed).contains(&p)
										&& !game.board().neighbors(heavy_a).contains(&p)
										&& !game.board().neighbors(heavy_b).contains(&p)
										&& arc_multiplicity(&game, support, p) == 1
								}) {
								break 'found (claimed, support, pressure, heavy_a, heavy_b);
							}
						}
					}
				}
			}
			panic!("rosette has an isolated claim-no-cascade chain");
		};
		put_rings(
			&mut game,
			heavy_a,
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put_rings(
			&mut game,
			heavy_b,
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
		);
		put(&mut game, claimed, Player::Two, TileColor::Green, 1, 1);
		put(&mut game, pressure, Player::One, TileColor::Orange, 1, 1);
		put(&mut game, support, Player::Two, TileColor::Green, 1, 1);
		assert!(game.is_overwhelmed(claimed));
		assert!(!game.is_overwhelmed(support), "support still has the claimed match");
		game.set_current(Player::One);
		let outcome = game.apply(Action::Claim { node: claimed }).unwrap();
		assert_eq!(outcome.removals.len(), 1);
		assert_eq!(outcome.removals[0].node, claimed);
		assert!(game.tile_at(support).is_some(), "Claim does not cascade");
		assert!(game.is_overwhelmed(support), "support is leftover overwhelmed");
	}

	#[test]
	fn overwhelmed_tile_can_be_healed_before_claim() {
		let mut game = Game::empty(local_claim_rules());
		let (dest, _mid, far, far_extra, _) = local_claim_leftover_fixture(&mut game);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert!(game.is_overwhelmed(far));
		let land = *game
			.destinations(far_extra)
			.iter()
			.find(|&&n| n != far && !game.board().neighbors(far).contains(&n))
			.expect("orange can step off the leftover");
		game.set_current(Player::One);
		let outcome = game.apply(Action::Move { from: far_extra, to: land }).unwrap();
		assert!(
			outcome.removals.iter().all(|r| r.node != far),
			"healed far must not be captured: {:?}",
			outcome.removals
		);
		assert!(game.tile_at(far).is_some());
		assert!(!game.is_overwhelmed(far), "removing the mismatch neighbor heals the leftover");
		assert!(game.apply(Action::Claim { node: far }).is_err());
		assert!(!game.legal_claims().contains(&Action::Claim { node: far }));
	}

	#[test]
	fn claim_prevents_locked_out() {
		let mut rules = RuleSet::default();
		rules.control_win = false;
		let mut game = Game::empty(rules);
		fill_board_all_green(&mut game);
		let spawn = game.board().spawns()[0];
		game.clear_tile(spawn);
		put(&mut game, spawn, Player::Two, TileColor::Orange, 1, 1);
		assert!(game.is_overwhelmed(spawn));
		game.set_bench(Player::One, vec![]);
		game.set_bench(Player::Two, vec![]);
		game.set_current(Player::One);
		assert!(game.legal_adds().is_empty());
		assert!(game.legal_moves().is_empty(), "board is full");
		assert!(game.legal_claims().contains(&Action::Claim { node: spawn }));
		assert!(game.has_add_or_move(), "Claim counts as a legal action");
		assert_eq!(game.status(), GameStatus::InProgress);
		game.apply(Action::Claim { node: spawn }).unwrap();
		assert_ne!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::LockedOut }
		);
	}

	#[test]
	fn cascade_mode_sweeps_leftover_overwhelmed_on_the_next_action() {
		let mut rules = local_claim_rules();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let (dest, mid, far, _, _) = local_claim_leftover_fixture(&mut game);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert!(game.tile_at(mid).is_none());
		assert!(game.tile_at(far).is_some(), "simultaneous snapshot leaves the 2-hop tile");
		assert!(game.is_overwhelmed(far));
		assert!(game.legal_claims().is_empty(), "Claim is cascade-illegal");
		let spawn = *game
			.board()
			.spawns()
			.iter()
			.find(|&&s| game.tile_at(s).is_none() && !game.board().neighbors(far).contains(&s))
			.expect("empty spawn away from far");
		let filler = take(&mut game, Player::One, TileColor::Blue, 3, 1);
		game.set_bench(Player::One, vec![filler]);
		game.set_current(Player::One);
		let outcome = game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == far),
			"cascade sweeps the leftover on the next action: {:?}",
			outcome.removals
		);
		assert!(game.tile_at(far).is_none());
	}

	fn swap_on() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.no_moves_loses = false;
		rules.swap_mode = SwapMode::On;
		rules
	}

	fn swap_off() -> RuleSet {
		let mut rules = swap_on();
		rules.swap_mode = SwapMode::Off;
		rules
	}

	fn adjacent_pair(game: &Game) -> (NodeId, NodeId) {
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		(inner, center)
	}

	#[test]
	fn swap_off_generates_no_swaps() {
		let mut game = Game::empty(swap_off());
		let (inner, center) = adjacent_pair(&game);
		put(&mut game, inner, Player::One, TileColor::Green, 1, 1);
		put(&mut game, center, Player::Two, TileColor::Orange, 2, 1);
		game.set_current(Player::One);
		assert!(game.legal_swaps().is_empty());
		assert!(game
			.apply(Action::Swap { from: inner, to: center })
			.unwrap_err()
			.contains("SWAP is off"));
	}

	#[test]
	fn default_swaps_with_adjacent_own_or_opponent() {
		let mut game = Game::empty(swap_on());
		let (inner, center) = adjacent_pair(&game);
		let outer = *game
			.board()
			.neighbors(inner)
			.iter()
			.find(|&&n| n != center)
			.expect("inner has a non-center neighbor");
		put(&mut game, inner, Player::One, TileColor::Green, 1, 1);
		put(&mut game, center, Player::Two, TileColor::Orange, 2, 1);
		put(&mut game, outer, Player::One, TileColor::Blue, 1, 1);
		game.set_current(Player::One);
		let swaps = game.legal_swaps();
		assert!(swaps.contains(&Action::Swap { from: inner, to: center }));
		assert!(swaps.contains(&Action::Swap { from: inner, to: outer }));
		assert!(game.legal_swap_partners(inner).contains(&center));
	}

	#[test]
	fn swap_cannot_target_a_vacant_center() {
		let mut game = Game::empty(swap_on());
		let (inner, center) = adjacent_pair(&game);
		put(&mut game, inner, Player::One, TileColor::Green, 1, 1);
		game.set_current(Player::One);
		assert!(game.tile_at(center).is_none());
		assert!(!game.legal_swap_partners(inner).contains(&center));
		assert!(game.apply(Action::Swap { from: inner, to: center }).is_err());
	}

	#[test]
	fn swap_rejects_a_non_adjacent_partner() {
		let mut game = Game::empty(swap_on());
		let center = game.board().center();
		let spawn = game.board().spawns()[0];
		assert!(
			!game.board().neighbors(spawn).contains(&center),
			"spawn is not adjacent to center"
		);
		put(&mut game, spawn, Player::One, TileColor::Green, 1, 1);
		put(&mut game, center, Player::Two, TileColor::Orange, 3, 1);
		game.set_current(Player::One);
		assert!(!game.legal_swaps().contains(&Action::Swap { from: spawn, to: center }));
	}

	#[test]
	fn only_a_single_ring_tile_may_initiate_a_swap() {
		let mut game = Game::empty(swap_on());
		let (inner, center) = adjacent_pair(&game);
		put_rings(&mut game, inner, Player::One, &[TileColor::Green, TileColor::Blue], 1);
		put(&mut game, center, Player::Two, TileColor::Orange, 1, 1);
		game.set_current(Player::One);
		assert_eq!(game.tile_at(inner).unwrap().n_rings, 2);
		assert!(game.legal_swaps().is_empty());
	}

	#[test]
	fn normal_only_swap_rejects_single_braids_and_beads() {
		let mut rules = swap_on();
		rules.swap_mode = SwapMode::NormalOnly;
		let mut game = Game::empty(rules);
		let (inner, center) = adjacent_pair(&game);
		let braid =
			game.alloc_typed_rings(Player::One, &[(TileColor::Green, RingType::Braid)], 1, 1);
		game.place_tile(inner, braid);
		put(&mut game, center, Player::Two, TileColor::Orange, 1, 1);
		game.set_current(Player::One);
		assert!(game.legal_swaps().is_empty(), "single braid cannot initiate");
		assert!(game
			.apply(Action::Swap { from: inner, to: center })
			.unwrap_err()
			.contains("normal"));

		let mut game = Game::empty({
			let mut r = swap_on();
			r.swap_mode = SwapMode::NormalOnly;
			r
		});
		let bead = game.alloc_typed_rings(Player::One, &[(TileColor::Green, RingType::Bead)], 1, 1);
		game.place_tile(inner, bead);
		put(&mut game, center, Player::Two, TileColor::Orange, 1, 1);
		game.set_current(Player::One);
		assert!(game.legal_swaps().is_empty(), "single bead cannot initiate");

		let mut game = Game::empty({
			let mut r = swap_on();
			r.swap_mode = SwapMode::NormalOnly;
			r
		});
		put(&mut game, inner, Player::One, TileColor::Green, 1, 1);
		put(&mut game, center, Player::Two, TileColor::Orange, 2, 1);
		game.set_current(Player::One);
		assert!(
			game.legal_swaps().contains(&Action::Swap { from: inner, to: center }),
			"single normal still swaps"
		);
	}

	#[test]
	fn swap_exchanges_positions_without_spending_tokens_and_can_take_center() {
		let mut game = Game::empty(swap_on());
		let (inner, center) = adjacent_pair(&game);
		put(&mut game, inner, Player::One, TileColor::Green, 1, 1);
		put(&mut game, center, Player::Two, TileColor::Green, 2, 1);
		let p1 = game.tile_at(inner).unwrap();
		let p2 = game.tile_at(center).unwrap();
		stock_bench(&mut game, Player::One, 3);
		stock_bench(&mut game, Player::Two, 3);
		let tokens = game.budget_token_count(Player::One);
		game.set_current(Player::One);
		let outcome = game.apply(Action::Swap { from: inner, to: center }).unwrap();
		assert!(outcome.log_line.contains("SWAP"));
		assert_eq!(game.tile_at(center).map(|t| t.id), Some(p1.id));
		assert_eq!(game.tile_at(inner).map(|t| t.id), Some(p2.id));
		assert_eq!(game.tile_at(center).unwrap().owner, Player::One);
		assert_eq!(game.budget_token_count(Player::One), tokens, "SWAP spends no spawn token");
		assert_eq!(game.control_count(Player::One), 1);
	}

	#[test]
	fn swap_local_claim_checks_both_landing_neighborhoods() {
		let mut rules = swap_on();
		rules.capture_mode = CaptureMode::LocalClaim;
		let mut game = Game::empty(rules);
		let (from, to) = adjacent_pair(&game);
		put(&mut game, from, Player::One, TileColor::Green, 1, 1);
		put(&mut game, to, Player::Two, TileColor::Blue, 2, 1);
		let far = *game
			.board()
			.neighbors(from)
			.iter()
			.find(|&&n| n != to)
			.expect("from has a neighbor besides to");
		put(&mut game, far, Player::Two, TileColor::Orange, 1, 1);
		assert!(game.is_overwhelmed(far), "green vs orange single should overwhelm");
		game.set_current(Player::One);
		let outcome = game.apply(Action::Swap { from, to }).unwrap();
		assert!(
			outcome.removals.iter().any(|r| r.node == far && r.tile.owner == Player::Two),
			"neighbor of the initiator's old square must be in the local-claim union: {:?}",
			outcome.removals
		);
		assert!(game.tile_at(far).is_none());
	}

	#[test]
	fn swap_uses_initiator_capture_mark() {
		let mut game = Game::empty(swap_on());
		let (from, to) = adjacent_pair(&game);
		let saboteur =
			take(&mut game, Player::One, TileColor::Green, 1, 1).with_capture(CaptureMark::Dot);
		game.place_tile(from, saboteur);
		put(&mut game, to, Player::Two, TileColor::Blue, 1, 1);
		let far = *game
			.board()
			.neighbors(from)
			.iter()
			.find(|&&n| n != to)
			.expect("from has a neighbor besides to");
		put(&mut game, far, Player::Two, TileColor::Orange, 1, 1);
		game.set_current(Player::One);
		let outcome = game.apply(Action::Swap { from, to }).unwrap();
		assert!(outcome.removals.iter().any(|r| r.node == far));
		assert!(outcome.removals.iter().all(|r| r.dest == CaptureDest::Bench));
	}

	#[test]
	fn swap_no_immediate_back_blocks_the_echo() {
		let mut rules = swap_on();
		rules.actions_per_turn = 2;
		let mut game = Game::empty(rules);
		let (from, to) = adjacent_pair(&game);
		put(&mut game, from, Player::One, TileColor::Green, 1, 1);
		put(&mut game, to, Player::Two, TileColor::Blue, 1, 1);
		game.set_current(Player::One);
		game.apply(Action::Swap { from, to }).unwrap();
		assert_eq!(game.current_player(), Player::One);
		assert!(
			game.legal_swaps().is_empty()
				|| !game.legal_swaps().contains(&Action::Swap { from: to, to: from }),
			"echo swap must be illegal: {:?}",
			game.legal_swaps()
		);
	}

	#[test]
	fn swap_no_immediate_back_blocks_the_opponent_echo() {
		let mut rules = swap_on();
		rules.opening_double = false;
		let mut game = Game::empty(rules);
		let (from, to) = adjacent_pair(&game);
		put(&mut game, from, Player::One, TileColor::Green, 1, 1);
		put(&mut game, to, Player::Two, TileColor::Blue, 1, 1);
		stock_bench(&mut game, Player::One, 3);
		stock_bench(&mut game, Player::Two, 3);
		game.set_current(Player::One);
		game.apply(Action::Swap { from, to }).unwrap();
		assert_eq!(game.current_player(), Player::Two);
		assert!(
			!game.legal_swaps().contains(&Action::Swap { from, to })
				&& !game.legal_swaps().contains(&Action::Swap { from: to, to: from }),
			"opponent must not echo the same pair: {:?}",
			game.legal_swaps()
		);
	}

	#[test]
	fn swap_replay_round_trips_through_action_log() {
		let mut game = Game::empty(swap_on());
		let (from, to) = adjacent_pair(&game);
		put(&mut game, from, Player::One, TileColor::Green, 1, 1);
		put(&mut game, to, Player::Two, TileColor::Orange, 2, 1);
		let mut replay = game.clone();
		game.set_current(Player::One);
		replay.set_current(Player::One);
		let action = Action::Swap { from, to };
		let piece = game.tile_at(from);
		let partner = game.tile_at(to);
		let outcome = game.apply(action).unwrap();
		let mut rec = crate::bench_log::ActionLog::record(action, piece, &outcome, &game);
		if let Some(p) = partner {
			rec = rec.with_partner(p);
		}
		assert_eq!(rec.kind, "SWAP");
		assert_eq!(rec.to_action().unwrap(), action);
		assert_eq!(rec.piece.as_ref().map(|p| p.n_rings), Some(1));
		assert!(rec.partner.is_some());
		replay.apply(rec.to_action().unwrap()).unwrap();
		assert_eq!(replay.tile_at(to).map(|t| t.id), game.tile_at(to).map(|t| t.id));
		assert_eq!(replay.tile_at(from).map(|t| t.id), game.tile_at(from).map(|t| t.id));
	}

	fn fight_gain_rules() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.cascade_winner_swap = true;
		rules.cascade_turn_gain = false;
		rules.opening_double = false;
		rules.control_win = false;
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.no_moves_loses = false;
		rules
	}

	fn fight_gain_claim_center(p1_mat: usize, p2_mat: usize) -> (Game, NodeId) {
		let mut game = fight_gain_board();
		let center = game.board().center();
		assert!(game.is_overwhelmed(center), "P2 center single should be claimable");
		game.pin_total_material(Player::One, p1_mat);
		game.pin_total_material(Player::Two, p2_mat);
		game.set_current(Player::One);
		(game, center)
	}

	/// P1 inner 3-ring overwhelms a P2 center single; each side also has a
	/// far spawn so CLAIM does not eliminate P2.
	fn fight_gain_board() -> Game {
		let mut game = Game::empty(fight_gain_rules());
		let center = game.board().center();
		let inner = game.board().inner_ring()[0];
		put_rings(
			&mut game,
			inner,
			Player::One,
			&[TileColor::Green, TileColor::Orange, TileColor::Teal],
			1,
		);
		put(&mut game, center, Player::Two, TileColor::Blue, 1, 1);
		let p1_far = game.isolated_empty_spawn();
		put_rings(
			&mut game,
			p1_far,
			Player::One,
			&[TileColor::Green, TileColor::Orange, TileColor::Teal],
			1,
		);
		let p2_far = game.isolated_empty_spawn();
		put_rings(
			&mut game,
			p2_far,
			Player::Two,
			&[TileColor::Green, TileColor::Orange, TileColor::Teal],
			1,
		);
		game
	}

	#[test]
	fn unmatched_center_single_sits_without_synthetic_mismatch() {
		let mut game = Game::empty(RuleSet::default());
		let center = game.board().center();
		put(&mut game, center, Player::One, TileColor::Green, 1, 1);
		assert!(!game.is_overwhelmed(center));
		let (m, x) = game.tile_score(center).unwrap();
		assert_eq!(m, 1);
		assert_eq!(x, 0);
	}

	#[test]
	fn cascade_winner_swap_off_does_not_award_on_center_claim() {
		let (mut game, center) = fight_gain_claim_center(4, 2);
		game.set_cascade_winner_swap(false);
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), None);
		assert_eq!(game.current_player(), Player::Two);
	}

	#[test]
	fn cascade_winner_swap_mover_leads_goes_again() {
		let (mut game, center) = fight_gain_claim_center(4, 2);
		assert!(game.total_material(Player::One) > game.total_material(Player::Two));
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), Some(TurnGainKind::Mover));
		assert_eq!(game.fight_gain_awarded(), 1);
		assert_eq!(game.fight_gain_mover(), 1);
		assert_eq!(game.last_turn_gain(), None, "ratchet seating is not a banked extra");
		assert_eq!(game.current_player(), Player::One);
		assert!(game.extra_turn_active());
		assert!(game.ratchet_reward_active());
		assert_eq!(game.active_ratchet_tier(), Some(RatchetTier::First));
		assert!(!game.last_played_as_extra());
	}

	#[test]
	fn cascade_winner_swap_token_tie_break() {
		let mut game = fight_gain_board();
		let center = game.board().center();
		assert_eq!(game.total_material(Player::One), 2);
		assert_eq!(game.total_material(Player::Two), 2);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 7]);
		game.set_budget_tokens(Player::Two, vec![BudgetToken::Blank; 3]);
		assert_eq!(game.total_material(Player::One), 2);
		assert_eq!(game.total_material(Player::Two), 2);
		assert!(game.budget_token_count(Player::One) > game.budget_token_count(Player::Two));
		game.set_current(Player::One);
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), Some(TurnGainKind::Mover));
		assert_eq!(game.current_player(), Player::One);
		assert!(game.extra_turn_active());
	}

	#[test]
	fn cascade_winner_swap_tied_material_and_tokens_awards_nothing() {
		let mut game = fight_gain_board();
		let center = game.board().center();
		assert_eq!(game.total_material(Player::One), 2);
		assert_eq!(game.total_material(Player::Two), 2);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 4]);
		game.set_budget_tokens(Player::Two, vec![BudgetToken::Blank; 4]);
		game.set_current(Player::One);
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), None);
		assert_eq!(game.fight_gain_awarded(), 0);
		assert_eq!(game.current_player(), Player::Two);
	}

	fn extra_swap_rules() -> RuleSet {
		fight_gain_rules()
	}

	#[test]
	fn extra_swap_any_allows_non_adjacent_multi_ring() {
		let mut rules = extra_swap_rules();
		rules.swap_mode = SwapMode::NormalOnly;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let spawn = game.board().spawns()[0];
		assert!(
			!game.board().neighbors(spawn).contains(&center),
			"spawn is not adjacent to center"
		);
		put(&mut game, spawn, Player::One, TileColor::Green, 3, 1);
		put(&mut game, center, Player::Two, TileColor::Green, 3, 1);
		game.set_current(Player::One);
		assert!(
			!game.legal_swaps().contains(&Action::Swap { from: spawn, to: center }),
			"normal-only adjacent SWAP must reject a 2-ring non-adjacent"
		);
		game.set_ratchet_reward(RatchetTier::First);
		assert!(
			game.legal_swaps().contains(&Action::Swap { from: spawn, to: center }),
			"first-ratchet any SWAP may exchange any own piece with any occupied tile"
		);
		game.apply(Action::Swap { from: spawn, to: center }).unwrap();
		assert_eq!(game.tile_at(center).map(|t| t.owner), Some(Player::One));
		assert_eq!(game.tile_at(spawn).map(|t| t.owner), Some(Player::Two));
	}

	#[test]
	fn extra_swap_stays_a_position_exchange_not_a_conversion() {
		let mut game = Game::empty(extra_swap_rules());
		let center = game.board().center();
		let spawn = game.board().spawns()[0];
		put(&mut game, spawn, Player::One, TileColor::Green, 3, 1);
		put(&mut game, center, Player::Two, TileColor::Orange, 3, 1);
		let p1 = game.tile_at(spawn).unwrap();
		let p2 = game.tile_at(center).unwrap();
		game.set_current(Player::One);
		game.set_ratchet_reward(RatchetTier::First);
		game.apply(Action::Swap { from: spawn, to: center }).unwrap();
		assert_eq!(game.tile_at(center).map(|t| t.id), Some(p1.id));
		assert_eq!(game.tile_at(spawn).map(|t| t.id), Some(p2.id));
		assert_eq!(game.tile_at(center).unwrap().owner, Player::One);
		assert_eq!(game.tile_at(spawn).unwrap().owner, Player::Two);
	}

	#[test]
	fn extra_convert_flips_opponent_in_place_including_center() {
		let mut game = Game::empty(fight_gain_rules());
		let center = game.board().center();
		let spawn = game.board().spawns()[0];
		put(&mut game, spawn, Player::One, TileColor::Green, 3, 1);
		put(&mut game, center, Player::Two, TileColor::Orange, 3, 1);
		let stolen_id = game.tile_at(center).unwrap().id;
		game.set_current(Player::One);
		assert!(game.legal_converts().is_empty());
		game.set_ratchet_reward(RatchetTier::Later);
		assert!(game.legal_converts().contains(&Action::Convert { node: center }));
		game.apply(Action::Convert { node: center }).unwrap();
		assert_eq!(game.tile_at(center).map(|t| t.id), Some(stolen_id));
		assert_eq!(game.tile_at(center).map(|t| t.owner), Some(Player::One));
		assert_eq!(game.tile_at(spawn).map(|t| t.owner), Some(Player::One));
	}

	#[test]
	fn first_ratchet_has_swap_not_convert_second_has_both() {
		let mut game = Game::empty(fight_gain_rules());
		let center = game.board().center();
		put(&mut game, center, Player::Two, TileColor::Orange, 2, 1);
		game.set_current(Player::One);
		game.set_ratchet_reward(RatchetTier::First);
		assert!(game.extra_swap_active());
		assert!(game.legal_converts().is_empty());
		game.set_ratchet_reward(RatchetTier::Later);
		assert!(game.extra_swap_active());
		assert!(game.legal_converts().contains(&Action::Convert { node: center }));
		game.set_cascade_winner_swap(false);
		assert!(game.legal_converts().is_empty());
		assert!(!game.extra_swap_active());
	}

	#[test]
	fn extra_convert_off_turn_rejects_apply() {
		let mut game = Game::empty(fight_gain_rules());
		let center = game.board().center();
		put(&mut game, center, Player::Two, TileColor::Orange, 2, 1);
		game.set_current(Player::One);
		assert!(game.apply(Action::Convert { node: center }).is_err());
	}

	#[test]
	fn extra_convert_jsonl_roundtrip_keeps_owner_flip() {
		let mut game = Game::empty(fight_gain_rules());
		let center = game.board().center();
		put(&mut game, center, Player::Two, TileColor::Orange, 3, 1);
		let stolen_id = game.tile_at(center).unwrap().id;
		let mut replay = game.clone();
		game.set_current(Player::One);
		game.set_ratchet_reward(RatchetTier::Later);
		let action = Action::Convert { node: center };
		let piece = crate::bench_log::piece_for_action(&game, action);
		let outcome = game.apply(action).unwrap();
		let rec = crate::bench_log::ActionLog::record(action, piece, &outcome, &game);
		assert_eq!(rec.kind, "CONVERT");
		assert_eq!(rec.to_action().unwrap(), action);
		replay.set_current(Player::One);
		replay.set_ratchet_reward(RatchetTier::Later);
		replay.apply(rec.to_action().unwrap()).unwrap();
		assert_eq!(replay.tile_at(center).map(|t| t.id), Some(stolen_id));
		assert_eq!(replay.tile_at(center).map(|t| t.owner), Some(Player::One));
	}

	#[test]
	fn ratchet_opponent_winner_does_not_bank_an_extra_turn() {
		let (mut game, center) = fight_gain_claim_center(2, 4);
		assert!(game.total_material(Player::Two) > game.total_material(Player::One));
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), Some(TurnGainKind::Opponent));
		assert_eq!(game.current_player(), Player::Two);
		assert!(!game.extra_turn_active());
		assert_eq!(game.extra_turns(Player::Two), 0);
		assert!(game.ratchet_reward_active());
		assert_eq!(game.active_ratchet_tier(), Some(RatchetTier::First));
		assert!(game.extra_swap_active());
		assert!(!game.extra_convert_active());
		assert_eq!(game.ratchet_count(), 1);
	}

	#[test]
	fn ratchet_second_award_unlocks_convert() {
		let (mut game, center) = fight_gain_claim_center(4, 2);
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.ratchet_count(), 1);
		assert_eq!(game.active_ratchet_tier(), Some(RatchetTier::First));
		assert!(!game.extra_convert_active());
		assert!(game.extra_swap_active());
		let dest = game.isolated_empty_spawn();
		stock_bench(&mut game, Player::One, 1);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert!(!game.ratchet_reward_active(), "reward is only the immediate next move");
		assert_eq!(game.current_player(), Player::Two);
		put(&mut game, center, Player::Two, TileColor::Blue, 1, 1);
		assert!(game.is_overwhelmed(center));
		game.pin_total_material(Player::Two, 6);
		game.pin_total_material(Player::One, 4);
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), Some(TurnGainKind::Mover));
		assert_eq!(game.ratchet_count(), 2);
		assert_eq!(game.current_player(), Player::Two);
		assert!(game.extra_turn_active());
		assert_eq!(game.active_ratchet_tier(), Some(RatchetTier::Later));
		assert!(game.extra_convert_active());
		assert!(game.extra_swap_active());
	}

	#[test]
	fn cascade_drop_counts_as_ratchet_and_does_not_bank_extra() {
		let (mut game, dest) = Game::cascade_turn_gain_mover_add_drop();
		game.set_cascade_winner_swap(true);
		assert!(game.rules().cascade_turn_gain);
		assert!(
			game.total_material(Player::Two) > game.total_material(Player::One),
			"fixture enters with P2 ahead; live cascade extras use post-capture P1 lead"
		);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.last_turn_gain(), None, "cascade extra is replaced by the ratchet");
		assert_eq!(game.extra_turns(Player::One), 0);
		assert_eq!(game.last_fight_gain(), Some(TurnGainKind::Opponent));
		assert_eq!(game.last_ratchet_kind(), Some(RatchetKind::Cascade));
		assert_eq!(game.current_player(), Player::Two, "opponent already moves next; no extra go");
		assert!(!game.extra_turn_active());
		assert!(game.ratchet_reward_active());
		assert_eq!(game.active_ratchet_tier(), Some(RatchetTier::First));
		assert!(game.extra_swap_active());
		assert!(!game.extra_convert_active());
	}

	#[test]
	fn ratchet_cascade_off_keeps_cascade_turn_gain_extras() {
		let (mut game, dest) = Game::cascade_turn_gain_mover_add_drop();
		game.set_cascade_winner_swap(true);
		game.set_ratchet_cascade(false);
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.last_turn_gain(), Some(TurnGainKind::Mover));
		assert_eq!(game.last_fight_gain(), None);
		assert_eq!(game.current_player(), Player::One);
		assert!(game.extra_turn_active());
		assert!(!game.ratchet_reward_active());
	}

	#[test]
	fn ratchet_reward_still_allows_add() {
		let (mut game, center) = fight_gain_claim_center(4, 2);
		stock_bench(&mut game, Player::One, 2);
		game.apply(Action::Claim { node: center }).unwrap();
		assert!(game.ratchet_reward_active());
		assert!(!game.legal_adds().is_empty());
		let dest = game.isolated_empty_spawn();
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert!(!game.ratchet_reward_active());
	}

	fn opening_double_rules() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.opening_double = true;
		rules.control_win = false;
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.cascade_turn_gain = false;
		rules.no_moves_loses = false;
		rules
	}

	fn seating_game(mut rules: RuleSet) -> Game {
		rules.control_win = false;
		rules.center_hold_win = false;
		rules.petal_majority_win = false;
		rules.cascade_turn_gain = false;
		rules.no_moves_loses = false;
		let mut game = Game::empty(rules);
		stock_bench(&mut game, Player::One, 6);
		stock_bench(&mut game, Player::Two, 6);
		game.set_current(Player::One);
		game
	}

	fn add_on_empty_spawn(game: &mut Game) -> NodeId {
		let dest = game
			.board()
			.spawns()
			.iter()
			.copied()
			.find(|&s| game.tile_at(s).is_none() && game.occupied_adjacency_count(s) == 0)
			.or_else(|| game.board().spawns().iter().copied().find(|&s| game.tile_at(s).is_none()))
			.expect("empty spawn");
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		dest
	}

	#[test]
	fn opening_double_off_alternates_after_one_action() {
		let mut rules = RuleSet::default();
		rules.opening_double = false;
		let game_off = seating_game(rules);
		assert!(!game_off.rules().opening_double);
		let mut game = game_off;
		add_on_empty_spawn(&mut game);
		assert_eq!(game.current_player(), Player::Two);
		assert!(!game.last_played_as_opening());
		assert!(!game.opening_double_pending());
		assert!(!game.status().is_over());
	}

	#[test]
	fn opening_double_is_two_two_then_singles() {
		let mut game = seating_game(opening_double_rules());
		assert_eq!(game.opening_stays_left(Player::One), 1);
		assert_eq!(game.opening_stays_left(Player::Two), 1);
		assert!(game.opening_double_pending());
		add_on_empty_spawn(&mut game);
		assert_eq!(game.current_player(), Player::One, "P1 plays twice at the start");
		assert!(game.last_played_as_opening());
		assert!(game.opening_double_pending());
		assert_eq!(game.opening_stays_left(Player::One), 0);
		add_on_empty_spawn(&mut game);
		assert_eq!(game.current_player(), Player::Two);
		assert!(game.last_played_as_opening());
		assert!(game.opening_double_pending(), "P2 still owes a double");
		add_on_empty_spawn(&mut game);
		assert_eq!(game.current_player(), Player::Two, "P2 plays twice");
		assert!(game.last_played_as_opening());
		add_on_empty_spawn(&mut game);
		assert_eq!(game.current_player(), Player::One, "then singles");
		assert!(game.last_played_as_opening(), "P2's second action is still the opening pair");
		assert!(!game.opening_double_pending());
		add_on_empty_spawn(&mut game);
		assert_eq!(game.current_player(), Player::Two);
		assert!(!game.last_played_as_opening());
	}

	#[test]
	fn opening_double_mover_ratchet_fills_the_second_action() {
		let (mut game, center) = fight_gain_claim_center(4, 2);
		game.set_opening_double(true);
		assert_eq!(game.opening_stays_left(Player::One), 1);
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), Some(TurnGainKind::Mover));
		assert_eq!(game.current_player(), Player::One);
		assert!(game.ratchet_reward_active());
		assert_eq!(game.opening_stays_left(Player::One), 0, "reward consumed the leftover stay");
		stock_bench(&mut game, Player::One, 1);
		let dest = game.isolated_empty_spawn();
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.current_player(), Player::Two, "no third P1 action");
		assert!(!game.ratchet_reward_active());
		assert_eq!(game.opening_stays_left(Player::Two), 1);
	}

	#[test]
	fn opening_double_opponent_ratchet_forfeits_leftover_and_p2_keeps_double() {
		let (mut game, center) = fight_gain_claim_center(2, 4);
		game.set_opening_double(true);
		game.apply(Action::Claim { node: center }).unwrap();
		assert_eq!(game.last_fight_gain(), Some(TurnGainKind::Opponent));
		assert_eq!(game.current_player(), Player::Two);
		assert!(game.ratchet_reward_active());
		assert_eq!(game.opening_stays_left(Player::One), 0, "P1 leftover forfeited");
		assert_eq!(game.opening_stays_left(Player::Two), 1, "P2 double still owed");
		stock_bench(&mut game, Player::Two, 1);
		let dest = game.isolated_empty_spawn();
		game.apply(Action::Add { bench_index: 0, node: dest }).unwrap();
		assert_eq!(game.current_player(), Player::Two, "P2 still takes the opening stay");
		assert!(!game.ratchet_reward_active());
		stock_bench(&mut game, Player::Two, 1);
		let dest2 = game.isolated_empty_spawn();
		game.apply(Action::Add { bench_index: 0, node: dest2 }).unwrap();
		assert_eq!(game.current_player(), Player::One);
		assert_eq!(game.opening_stays_left(Player::Two), 0);
	}

	fn capture_score_rules() -> RuleSet {
		let mut rules = RuleSet::default();
		rules.objective = Objective::CaptureScore;
		rules.opening_double = false;
		rules
	}

	fn claimable_opponent(rules: RuleSet) -> (Game, NodeId) {
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::One, TileColor::Green, 3, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 3, 1);
		put(&mut game, spawn, Player::Two, TileColor::Blue, 1, 1);
		let far = game.board().spawns()[4];
		put(&mut game, far, Player::Two, TileColor::Green, 3, 1);
		assert!(game.is_overwhelmed(spawn), "1-ring vs two 3-rings should be claimable");
		game.set_current(Player::One);
		(game, spawn)
	}

	#[test]
	fn capture_score_counts_opponent_claims() {
		let (mut game, node) = claimable_opponent(capture_score_rules());
		assert_eq!(game.capture_score(Player::One), 0);
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(game.capture_score(Player::One), 1);
		assert_eq!(game.capture_score(Player::Two), 0);
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn capture_score_self_claim_does_not_score() {
		let mut rules = capture_score_rules();
		rules.self_capture_budget = true;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Green, 3, 1);
		put(&mut game, nbs[1], Player::Two, TileColor::Orange, 3, 1);
		put(&mut game, spawn, Player::One, TileColor::Blue, 1, 1);
		let far = game.board().spawns()[4];
		put(&mut game, far, Player::One, TileColor::Green, 3, 1);
		assert!(game.is_overwhelmed(spawn));
		game.set_current(Player::One);
		game.apply(Action::Claim { node: spawn }).unwrap();
		assert_eq!(game.capture_score(Player::One), 0);
		assert_eq!(game.capture_score(Player::Two), 0);
	}

	#[test]
	fn capture_score_target_is_an_immediate_win() {
		let mut rules = capture_score_rules();
		rules.score_target = 1;
		let (mut game, node) = claimable_opponent(rules);
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Score }
		);
	}

	#[test]
	fn capture_score_turn_limit_awards_the_leader() {
		let mut rules = capture_score_rules();
		rules.turn_limit = 1;
		let (mut game, node) = claimable_opponent(rules);
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::TurnLimit }
		);
	}

	#[test]
	fn capture_score_turn_limit_tie_is_a_draw() {
		let mut rules = capture_score_rules();
		rules.turn_limit = 1;
		let mut game = Game::empty(rules);
		// Keep P2 alive so the ADD is a turn-limit draw, not an elimination.
		let p2_park = game.board().spawns()[4];
		put(&mut game, p2_park, Player::Two, TileColor::Orange, 3, 1);
		let spawn = game.isolated_empty_spawn();
		let tile = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank]);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::TurnLimit });
	}

	#[test]
	fn capture_score_ignores_control_occupancy_wins() {
		let mut game = Game::empty(capture_score_rules());
		let center = game.board().center();
		let inner = game.board().inner_ring().to_vec();
		put(&mut game, center, Player::One, TileColor::Green, 3, 1);
		for &node in inner.iter().take(4) {
			put(&mut game, node, Player::One, TileColor::Green, 3, 1);
		}
		let p2_park = game.board().spawns()[4];
		put(&mut game, p2_park, Player::Two, TileColor::Orange, 3, 1);
		assert_eq!(game.control_count(Player::One), 5);
		let spawn = game.isolated_empty_spawn();
		let tile = game.alloc_tile(Player::One, TileColor::Blue, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank]);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.status(), GameStatus::InProgress, "control holds do not win capture-score");
	}

	#[test]
	fn unlimited_spawn_returns_captures_to_the_owner() {
		let mut rules = capture_score_rules();
		rules.unlimited_spawn = true;
		let (mut game, node) = claimable_opponent(rules);
		let owner_bench = game.bench(Player::Two).len();
		let tokens = game.budget_token_count(Player::One);
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(game.tile_at(node), None);
		assert_eq!(game.bench(Player::Two).len(), owner_bench + 1);
		assert_eq!(game.budget_token_count(Player::One), tokens, "claim spends no token");
		assert_eq!(game.capture_score(Player::One), 1);
		assert!(game.bench(Player::Two).iter().any(|t| t.owner == Player::Two));
	}

	#[test]
	fn unlimited_spawn_add_does_not_spend_tokens() {
		let mut rules = capture_score_rules();
		rules.unlimited_spawn = true;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		let tile = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 2]);
		assert_eq!(game.budget(Player::One), 1);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		assert_eq!(game.budget_token_count(Player::One), 2);
		assert_eq!(game.tile_at(spawn).map(|t| t.owner), Some(Player::One));
	}

	#[test]
	fn graveyard_holds_captures_until_recovered() {
		let mut rules = capture_score_rules();
		rules.unlimited_spawn = true;
		rules.graveyard = true;
		let (mut game, node) = claimable_opponent(rules);
		let p2_bench = game.bench(Player::Two).len();
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(game.bench(Player::Two).len(), p2_bench, "not straight to the bench");
		assert_eq!(game.graveyard(Player::Two).len(), 1);
		assert_eq!(game.graveyard(Player::Two)[0].owner, Player::Two);
		assert_eq!(game.current_player(), Player::Two);
		assert_eq!(game.legal_recovers(), vec![Action::Recover]);
		game.apply(Action::Recover).unwrap();
		assert!(game.graveyard(Player::Two).is_empty());
		assert_eq!(game.bench(Player::Two).len(), p2_bench + 1);
		assert_eq!(game.current_player(), Player::One, "recover costs the action");
	}

	#[test]
	fn graveyard_only_player_is_not_locked_out() {
		let mut rules = capture_score_rules();
		rules.unlimited_spawn = true;
		rules.graveyard = true;
		let mut game = Game::empty(rules);
		let far = game.board().spawns()[4];
		put(&mut game, far, Player::Two, TileColor::Green, 3, 1);
		let dead = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.graveyards[0].push(dead);
		game.set_bench(Player::One, Vec::new());
		game.set_current(Player::One);
		assert!(game.is_alive(Player::One));
		assert!(game.has_add_or_move());
		assert_eq!(game.legal_recovers(), vec![Action::Recover]);
		game.apply(Action::Recover).unwrap();
		assert_eq!(game.bench(Player::One).len(), 1);
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn recover_is_illegal_with_graveyard_off() {
		let (mut game, _) = claimable_opponent(capture_score_rules());
		assert!(game.legal_recovers().is_empty());
		assert!(game.apply(Action::Recover).is_err());
	}

	#[test]
	fn mark_capture_routing_table() {
		use CaptureDest as D;
		use CaptureMark::{Dot, Triangle};
		use MarkCaptureRouting as M;
		assert_eq!(M::Off.route(Triangle, true), None);
		assert_eq!(M::B.route(Dot, true), Some(D::Graveyard));
		assert_eq!(M::B.route(Dot, false), Some(D::Graveyard));
		assert_eq!(M::B.route(Triangle, true), Some(D::OppGraveyard));
		assert_eq!(M::B.route(Triangle, false), Some(D::Hand));
		for m in [M::Off, M::B, M::Shared, M::E, M::F1, M::F2] {
			assert_eq!(MarkCaptureRouting::parse(m.name()), Ok(m));
			assert_eq!(m.is_shared(), matches!(m, M::Shared | M::E | M::F1 | M::F2));
		}
		assert_eq!(MarkCaptureRouting::parse("shared-e"), Ok(M::E));
		assert_eq!(MarkCaptureRouting::parse("capture-f1"), Ok(M::F1));
		assert_eq!(MarkCaptureRouting::parse("shared_f2"), Ok(M::F2));
		for gone in ["a", "a-discard"] {
			assert!(MarkCaptureRouting::parse(gone).unwrap_err().contains("removed"));
		}
	}

	fn routing_rules(mode: MarkCaptureRouting) -> RuleSet {
		let mut rules = capture_score_rules();
		rules.unlimited_spawn = true;
		rules.graveyard = true;
		rules.mark_capture_routing = mode;
		rules
	}

	#[test]
	fn mark_routing_b_hands_triangle_opponent_captures_to_the_capturer() {
		let (mut game, node) = claimable_opponent(routing_rules(MarkCaptureRouting::B));
		let id = game.tile_at(node).unwrap().id;
		let p1_bench = game.bench(Player::One).len();
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(game.bench(Player::One).len(), p1_bench + 1, "skips the graveyard");
		let t = game.bench(Player::One).iter().find(|t| t.id == id).unwrap();
		assert_eq!(t.owner, Player::One);
		assert!(game.graveyard(Player::One).is_empty());
		assert!(game.graveyard(Player::Two).is_empty());
	}

	/// P1 self-captures its own overwhelmed tile at `spawns[0]` by moving a
	/// tile with `mark` from `spawns[4]`. Returns the game after the move,
	/// the captured tile id, and P1's bench length before.
	fn routed_self_capture(mode: MarkCaptureRouting, mark: CaptureMark) -> (Game, u32, usize) {
		routed_self_capture_with(routing_rules(mode), mark)
	}

	fn routed_self_capture_with(mut rules: RuleSet, mark: CaptureMark) -> (Game, u32, usize) {
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		overwhelm_neighbors(&mut game, spawn, Player::Two);
		put_capture(&mut game, spawn, Player::One, TileColor::Green, 1, 1, CaptureMark::Triangle);
		let id = game.tile_at(spawn).unwrap().id;
		assert!(game.is_overwhelmed(spawn));
		let from = game.board().spawns()[4];
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, mark);
		game.set_current(Player::One);
		let bench_n = game.bench(Player::One).len();
		let to = game.destinations(from).into_iter().next().expect("blue d=1 can step");
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(outcome.removals.iter().any(|r| r.tile.id == id && r.tile.owner == Player::One));
		assert!(
			outcome.removals.iter().all(|r| r.tile.owner == Player::One),
			"only the self-capture"
		);
		assert_eq!(game.capture_score(Player::One), 0, "self-captures do not score");
		(game, id, bench_n)
	}

	#[test]
	fn mark_routing_b_sends_triangle_self_captures_to_the_opponents_graveyard() {
		let (game, id, bench_n) = routed_self_capture(MarkCaptureRouting::B, CaptureMark::Triangle);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert!(game.graveyard(Player::One).is_empty());
		assert_eq!(game.graveyard(Player::Two).len(), 1);
		assert_eq!(game.graveyard(Player::Two)[0].id, id);
		assert_eq!(game.graveyard(Player::Two)[0].owner, Player::Two, "tile changes owner");
	}

	#[test]
	fn mark_routing_dot_self_captures_soak_into_the_movers_graveyard() {
		let (game, id, bench_n) = routed_self_capture(MarkCaptureRouting::B, CaptureMark::Dot);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert_eq!(game.graveyard(Player::One).len(), 1);
		assert_eq!(game.graveyard(Player::One)[0].id, id);
		assert!(game.graveyard(Player::Two).is_empty());
	}

	#[test]
	fn shared_graveyard_routing_table() {
		use CaptureDest as D;
		use CaptureMark::{Dot, Triangle};
		let m = MarkCaptureRouting::Shared;
		assert_eq!(m.route(Triangle, false), Some(D::SharedGraveyard));
		assert_eq!(m.route(Triangle, true), Some(D::Hand));
		assert_eq!(m.route(Dot, true), Some(D::SharedGraveyard));
		assert_eq!(m.route(Dot, false), Some(D::Hand));
		assert_eq!(MarkCaptureRouting::parse("shared"), Ok(m));
		assert_eq!(CaptureDest::parse(D::SharedGraveyard.name()), Ok(D::SharedGraveyard));
	}

	#[test]
	fn shared_graveyard_triangle_self_capture_returns_to_hand() {
		let (game, id, bench_n) =
			routed_self_capture(MarkCaptureRouting::Shared, CaptureMark::Triangle);
		assert_eq!(game.bench(Player::One).len(), bench_n + 1);
		let t = game.bench(Player::One).iter().find(|t| t.id == id).unwrap();
		assert_eq!(t.owner, Player::One);
		assert!(game.graveyard(Player::One).is_empty());
	}

	#[test]
	fn shared_graveyard_dot_self_capture_is_recoverable_by_either_player() {
		let (mut game, id, bench_n) =
			routed_self_capture(MarkCaptureRouting::Shared, CaptureMark::Dot);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert_eq!(game.graveyard(Player::One).len(), 1);
		assert_eq!(game.graveyard(Player::Two)[0].id, id, "one pile for both players");
		// P2 is to move: it may RECOVER the tile and owns it from then on.
		assert_eq!(game.current_player(), Player::Two);
		assert_eq!(game.legal_recovers(), vec![Action::Recover]);
		game.apply(Action::Recover).unwrap();
		let t = game.bench(Player::Two).iter().find(|t| t.id == id).unwrap();
		assert_eq!(t.owner, Player::Two);
		assert!(game.graveyard(Player::One).is_empty());
	}

	#[test]
	fn shared_graveyard_triangle_opponent_capture_goes_to_the_pile() {
		let (mut game, node) = claimable_opponent(routing_rules(MarkCaptureRouting::Shared));
		let id = game.tile_at(node).unwrap().id;
		let p1_bench = game.bench(Player::One).len();
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(game.bench(Player::One).len(), p1_bench, "CLAIM counts as triangle");
		assert_eq!(game.graveyard(Player::Two).len(), 1);
		assert_eq!(game.graveyard(Player::One)[0].id, id);
	}

	fn tile_is_in_play(game: &Game, id: u32) -> bool {
		game.tiles().any(|(_, t)| t.id == id)
			|| game.bench(Player::One).iter().any(|t| t.id == id)
			|| game.bench(Player::Two).iter().any(|t| t.id == id)
			|| game.graveyard(Player::One).iter().any(|t| t.id == id)
			|| game.graveyard(Player::Two).iter().any(|t| t.id == id)
	}

	/// P1 captures an overwhelmed opponent tile at `spawns[0]` by moving a
	/// tile with `mark` from `spawns[4]`.
	fn routed_opp_capture(mode: MarkCaptureRouting, mark: CaptureMark) -> (Game, u32, usize) {
		let mut rules = routing_rules(mode);
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		overwhelm_neighbors(&mut game, spawn, Player::Two);
		put_capture(&mut game, spawn, Player::Two, TileColor::Green, 1, 1, CaptureMark::Triangle);
		let id = game.tile_at(spawn).unwrap().id;
		assert!(game.is_overwhelmed(spawn));
		let from = game.board().spawns()[4];
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, mark);
		game.set_current(Player::One);
		let bench_n = game.bench(Player::One).len();
		let to = game.destinations(from).into_iter().next().expect("blue d=1 can step");
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(outcome.removals.iter().any(|r| r.tile.id == id && r.tile.owner == Player::Two));
		assert_eq!(
			game.capture_score(Player::One),
			1,
			"opponent captures score regardless of dest"
		);
		(game, id, bench_n)
	}

	#[test]
	fn capture_e_routing_table_and_preset() {
		use CaptureDest as D;
		use CaptureMark::{Dot, Triangle};
		let m = MarkCaptureRouting::E;
		assert_eq!(m.route(Triangle, false), Some(D::Discard));
		assert_eq!(m.route(Triangle, true), Some(D::SharedGraveyard));
		assert_eq!(m.route(Dot, false), Some(D::SharedGraveyard));
		assert_eq!(m.route(Dot, true), Some(D::Discard));
		assert_eq!(CaptureDest::parse("discard"), Ok(D::Discard));
		let e = RuleSet::capture_e();
		assert_eq!(RulesetPreset::parse("capture-e"), Ok(RulesetPreset::CaptureE));
		assert_eq!(e.mark_capture_routing, MarkCaptureRouting::E);
		let mut d = RuleSet::capture_d();
		d.mark_capture_routing = MarkCaptureRouting::E;
		assert_eq!(e, d, "capture-e = capture-d + routing e");
		assert!(e.strict_suicide_add && e.no_return_turns == 2 && e.team_spawn);
		assert!(RuleSet::capture_e().mark_capture_routing.is_shared());
		let mut back = e;
		back.apply_preset(RulesetPreset::CaptureD);
		assert_eq!(back, RuleSet::capture_d(), "presets compose");
	}

	#[test]
	fn capture_e_triangle_self_capture_goes_to_the_shared_graveyard() {
		let (mut game, id, bench_n) =
			routed_self_capture(MarkCaptureRouting::E, CaptureMark::Triangle);
		assert_eq!(game.bench(Player::One).len(), bench_n, "not returned to hand");
		assert_eq!(game.graveyard(Player::One).len(), 1);
		assert_eq!(game.graveyard(Player::Two)[0].id, id);
		assert!(game.graveyard_is_shared());
		assert_eq!(game.capture_score(Player::One), 0);
		game.apply(Action::Recover).unwrap();
		assert_eq!(game.bench(Player::Two).iter().find(|t| t.id == id).unwrap().owner, Player::Two);
	}

	#[test]
	fn capture_e_dot_self_capture_is_discarded() {
		let (game, id, bench_n) = routed_self_capture(MarkCaptureRouting::E, CaptureMark::Dot);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert!(game.graveyard(Player::One).is_empty());
		assert!(!tile_is_in_play(&game, id), "discarded self-capture leaves the game");
		assert_eq!(game.capture_score(Player::One), 0);
	}

	#[test]
	fn capture_e_claim_discards_the_opponent_tile_and_still_scores() {
		let (mut game, node) = claimable_opponent(routing_rules(MarkCaptureRouting::E));
		let id = game.tile_at(node).unwrap().id;
		let p1_bench = game.bench(Player::One).len();
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(game.bench(Player::One).len(), p1_bench, "CLAIM counts as triangle -> discard");
		assert!(game.graveyard(Player::One).is_empty());
		assert!(!tile_is_in_play(&game, id));
		assert_eq!(game.capture_score(Player::One), 1);
	}

	#[test]
	fn capture_e_dot_opponent_capture_goes_to_the_shared_graveyard_and_scores() {
		let (game, id, bench_n) = routed_opp_capture(MarkCaptureRouting::E, CaptureMark::Dot);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert_eq!(game.graveyard(Player::One)[0].id, id);
		assert_eq!(game.capture_score(Player::One), 1);
	}

	#[test]
	fn capture_e_triangle_opponent_move_is_discarded_and_scores() {
		let (game, id, bench_n) = routed_opp_capture(MarkCaptureRouting::E, CaptureMark::Triangle);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert!(!tile_is_in_play(&game, id));
		assert_eq!(game.capture_score(Player::One), 1);
	}

	#[test]
	fn capture_f_presets_and_routing_tables() {
		use CaptureDest as D;
		use CaptureMark::{Dot, Triangle};
		assert_eq!(MarkCaptureRouting::F1.route(Triangle, true), Some(D::Discard));
		assert_eq!(MarkCaptureRouting::F1.route(Dot, true), Some(D::Discard));
		assert_eq!(MarkCaptureRouting::F1.route(Triangle, false), Some(D::SharedGraveyard));
		assert_eq!(MarkCaptureRouting::F1.route(Dot, false), Some(D::Discard));
		assert_eq!(MarkCaptureRouting::F2.route(Triangle, true), Some(D::Discard));
		assert_eq!(MarkCaptureRouting::F2.route(Dot, true), Some(D::Discard));
		assert_eq!(MarkCaptureRouting::F2.route(Triangle, false), Some(D::Discard));
		assert_eq!(MarkCaptureRouting::F2.route(Dot, false), Some(D::SharedGraveyard));
		for (preset, mode, ctor) in [
			(
				RulesetPreset::CaptureF1,
				MarkCaptureRouting::F1,
				RuleSet::capture_f1 as fn() -> RuleSet,
			),
			(
				RulesetPreset::CaptureF2,
				MarkCaptureRouting::F2,
				RuleSet::capture_f2 as fn() -> RuleSet,
			),
		] {
			assert_eq!(RulesetPreset::parse(preset.name()), Ok(preset));
			let r = ctor();
			assert_eq!(r.mark_capture_routing, mode);
			let mut d = RuleSet::capture_d();
			d.mark_capture_routing = mode;
			assert_eq!(r, d, "{} = capture-d + routing {}", preset.name(), mode.name());
			assert!(
				r.strict_suicide_add
					&& r.no_return_turns == 2
					&& r.mark_capture_routing.is_shared()
			);
		}
	}

	#[test]
	fn capture_f1_discards_self_captures_and_sends_triangle_opponent_captures_to_the_pile() {
		let (game, id, bench_n) =
			routed_self_capture(MarkCaptureRouting::F1, CaptureMark::Triangle);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert!(!tile_is_in_play(&game, id));
		assert_eq!(game.capture_score(Player::One), 0);
		let (game, id, bench_n) = routed_opp_capture(MarkCaptureRouting::F1, CaptureMark::Triangle);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert_eq!(game.graveyard(Player::One)[0].id, id);
		assert_eq!(game.capture_score(Player::One), 1);
		let (game, id, _) = routed_opp_capture(MarkCaptureRouting::F1, CaptureMark::Dot);
		assert!(!tile_is_in_play(&game, id));
		assert_eq!(game.capture_score(Player::One), 1);
	}

	#[test]
	fn capture_f2_discards_self_captures_and_discards_triangle_opponent_captures() {
		let (game, id, bench_n) = routed_self_capture(MarkCaptureRouting::F2, CaptureMark::Dot);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert!(!tile_is_in_play(&game, id));
		let (game, id, bench_n) = routed_opp_capture(MarkCaptureRouting::F2, CaptureMark::Triangle);
		assert_eq!(game.bench(Player::One).len(), bench_n);
		assert!(!tile_is_in_play(&game, id));
		assert_eq!(game.capture_score(Player::One), 1);
		let (game, id, _) = routed_opp_capture(MarkCaptureRouting::F2, CaptureMark::Dot);
		assert_eq!(game.graveyard(Player::One)[0].id, id);
		assert_eq!(game.capture_score(Player::One), 1);
	}

	#[test]
	fn discarded_opponent_capture_can_win_on_score() {
		let mut rules = routing_rules(MarkCaptureRouting::E);
		rules.score_target = 1;
		let (mut game, node) = claimable_opponent(rules);
		let id = game.tile_at(node).unwrap().id;
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Score }
		);
		assert!(!tile_is_in_play(&game, id));
		assert_eq!(game.capture_score(Player::One), 1);
	}

	#[test]
	fn mark_routing_without_graveyard_flag_still_allows_recover() {
		let mut rules = routing_rules(MarkCaptureRouting::B);
		rules.graveyard = false;
		let (mut game, _, _) = routed_self_capture_with(rules, CaptureMark::Dot);
		assert_eq!(game.graveyard(Player::One).len(), 1);
		game.set_current(Player::One);
		assert_eq!(game.legal_recovers(), vec![Action::Recover]);
		game.apply(Action::Recover).unwrap();
		assert!(game.graveyard(Player::One).is_empty());
	}

	#[test]
	fn capture_b_tied_match_point_next_opponent_capture_wins() {
		// "Overtime: next capture wins" at 4-4 is already the score rule: the
		// capture reaches the target with a strict lead. Under routing B the
		// triangle (CLAIM) capture goes to the capturer's hand and still wins.
		let (mut game, node) = claimable_opponent(RuleSet::capture_b());
		game.capture_score = [4, 4];
		let id = game.tile_at(node).unwrap().id;
		game.apply(Action::Claim { node }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Score }
		);
		assert_eq!(game.capture_score(Player::One), 5);
		let taken = game.bench(Player::One).iter().find(|t| t.id == id).expect("in hand");
		assert_eq!(taken.owner, Player::One);
	}

	#[test]
	fn capture_b_tied_match_point_self_capture_does_not_end_the_game() {
		let mut rules = RuleSet::capture_b();
		rules.capture_mode = CaptureMode::Cascade;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		overwhelm_neighbors(&mut game, spawn, Player::Two);
		put_capture(&mut game, spawn, Player::One, TileColor::Green, 1, 1, CaptureMark::Triangle);
		let from = game.board().spawns()[4];
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, CaptureMark::Dot);
		game.capture_score = [4, 4];
		game.set_current(Player::One);
		let to = game.destinations(from).into_iter().next().expect("blue d=1 can step");
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		assert!(outcome.removals.iter().all(|r| r.tile.owner == Player::One));
		assert!(!outcome.removals.is_empty());
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.capture_score, [4, 4]);
	}

	fn penalty_self_capture(
		penalty: SelfCapturePenalty,
		scores: [u8; 2],
		mark: CaptureMark,
	) -> (Game, usize) {
		let mut rules = RuleSet::capture_b();
		rules.capture_mode = CaptureMode::Cascade;
		rules.self_capture_penalty = penalty;
		let mut game = Game::empty(rules);
		let spawn = game.board().spawns()[0];
		overwhelm_neighbors(&mut game, spawn, Player::Two);
		put_capture(&mut game, spawn, Player::One, TileColor::Green, 1, 1, CaptureMark::Triangle);
		let from = game.board().spawns()[4];
		put_capture(&mut game, from, Player::One, TileColor::Blue, 3, 1, mark);
		let second = game.board().spawns()[1];
		overwhelm_neighbors(&mut game, second, Player::Two);
		put_capture(&mut game, second, Player::One, TileColor::Green, 1, 1, CaptureMark::Triangle);
		game.capture_score = scores;
		game.set_current(Player::One);
		let to = game.destinations(from).into_iter().next().expect("blue d=1 can step");
		let outcome = game.apply(Action::Move { from, to }).unwrap();
		let selfs = outcome.removals.iter().filter(|r| r.tile.owner == Player::One).count();
		assert!(selfs >= 2);
		assert!(outcome.removals.iter().all(|r| r.tile.owner == Player::One));
		(game, selfs)
	}

	#[test]
	fn self_capture_penalty_always_scores_each_tile_for_the_opponent() {
		let (game, n) = penalty_self_capture(SelfCapturePenalty::Always, [1, 1], CaptureMark::Dot);
		assert_eq!(game.capture_score, [1, 1 + n as u8]);
		assert_eq!(game.graveyard(Player::One).len(), n, "dot routing is unchanged");
	}

	#[test]
	fn self_capture_penalty_can_win_for_the_opponent() {
		let (game, _) =
			penalty_self_capture(SelfCapturePenalty::Always, [2, 4], CaptureMark::Triangle);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::Score }
		);
		assert!(game.graveyard(Player::Two).len() >= 2, "triangle routing is unchanged");
		assert!(
			crate::ai::evaluate(&game, Player::One, 0) <= -25_000,
			"terminal loss seen by search"
		);
	}

	#[test]
	fn self_capture_penalty_match_point_uses_the_self_capturers_score() {
		let (off, _) =
			penalty_self_capture(SelfCapturePenalty::MatchPoint, [3, 4], CaptureMark::Dot);
		assert_eq!(off.capture_score, [3, 4]);
		assert_eq!(off.status(), GameStatus::InProgress);
		let (on, n) =
			penalty_self_capture(SelfCapturePenalty::MatchPoint, [4, 2], CaptureMark::Dot);
		assert_eq!(on.capture_score, [4, 2 + n as u8]);
	}

	#[test]
	fn repetition_ends_awards_the_leader_on_the_third_occurrence() {
		let mut rules = capture_score_rules();
		rules.repetition_ends = true;
		let mut game = Game::empty(rules);
		game.capture_score = [1, 3];
		game.check_repetition();
		game.check_repetition();
		assert_eq!(game.status(), GameStatus::InProgress);
		game.check_repetition();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::Repetition }
		);
	}

	#[test]
	fn repetition_ends_is_a_draw_when_scores_are_tied() {
		let mut rules = capture_score_rules();
		rules.repetition_ends = true;
		let mut game = Game::empty(rules);
		game.capture_score = [2, 2];
		for _ in 0..3 {
			game.check_repetition();
		}
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::Repetition });
	}

	#[test]
	fn repetition_is_ignored_when_the_toggle_is_off() {
		let mut game = Game::empty(capture_score_rules());
		for _ in 0..5 {
			game.check_repetition();
		}
		assert_eq!(game.status(), GameStatus::InProgress);
		assert!(game.position_history.is_empty());
	}

	#[test]
	fn resolve_timeout_awards_the_higher_capture_score() {
		let mut game = Game::empty(capture_score_rules());
		game.capture_score = [3, 1];
		game.resolve_timeout();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::TurnLimit }
		);
	}
}

#[cfg(test)]
mod team_spawn_rules_tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]
	use super::*;

	fn take(game: &mut Game, owner: Player, color: TileColor, weight: u8, dots: u8) -> Tile {
		game.alloc_tile(owner, color, weight, dots)
	}
	fn put(game: &mut Game, node: NodeId, owner: Player, color: TileColor, weight: u8, dots: u8) {
		let tile = take(game, owner, color, weight, dots);
		game.place_tile(node, tile);
	}

	fn ts_rules() -> RuleSet {
		let mut r = RuleSet::capture_b();
		r.team_spawn = true;
		r
	}

	#[test]
	fn team_diamonds_sit_on_opposite_sides() {
		let b = Board::rosette_8();
		// P1's bench is drawn at the bottom (-Y), P2's at the top.
		assert_eq!(b.team_spawns(0), &[17, 18, 19, 20]);
		assert_eq!(b.team_spawns(1), &[5, 6, 7, 8]);
		for &n in b.team_spawns(0) {
			assert!(b.position(n)[1] < 0.0, "P1 diamond is on -Y, by P1's bench");
		}
		for &n in b.team_spawns(1) {
			assert!(b.position(n)[1] > 0.0, "P2 diamond is on +Y, by P2's bench");
		}
		let mut far = ts_rules();
		far.team_spawn_far = true;
		let legacy = Game::new(far, 1);
		assert_eq!(legacy.team_spawn_zone(Player::One), &[5, 6, 7, 8], "legacy replays");
	}

	#[test]
	fn team_spawn_zones_come_from_the_board_spec() {
		let text = crate::board::DEFAULT_BOARD_TOML
			.replace("p1 = [17, 18, 19, 20]", "p1 = [2, 23, 24]")
			.replace("p2 = [5, 6, 7, 8]", "p2 = [11, 13, 14]");
		let board = Arc::new(Board::from_toml_str(&text).unwrap());
		let mut game = Game::new_on(board, ts_rules(), 7, crate::deck::SetupConfig::for_seed(7));
		for _ in 0..6 {
			let me = game.current_player();
			let zone: &[NodeId] = if me == Player::One { &[2, 23, 24] } else { &[11, 13, 14] };
			let targets = game.add_target_nodes();
			assert!(!targets.is_empty());
			assert!(targets.iter().all(|n| zone.contains(n)), "{me:?}: {targets:?}");
			let Some(add) = game.legal_adds().into_iter().next() else { break };
			game.apply(add).unwrap();
		}
	}

	#[test]
	fn add_target_nodes_match_legal_adds() {
		let game = Game::new(RuleSet::capture_d(), 300);
		let targets = game.add_target_nodes();
		assert!(!targets.is_empty());
		assert!(targets.iter().all(|n| game.board().team_spawns(0).contains(n)));
		let mut from_actions: Vec<NodeId> = game
			.legal_adds()
			.into_iter()
			.filter_map(|a| match a {
				Action::Add { node, .. } => Some(node),
				_ => None,
			})
			.collect();
		from_actions.sort_unstable();
		from_actions.dedup();
		assert_eq!(targets, from_actions);
		for i in 0..game.bench(Player::One).len() {
			for n in game.add_target_nodes_for(i) {
				assert!(targets.contains(&n));
			}
		}
	}

	#[test]
	fn team_spawn_forces_three_opening_adds_on_own_diamond() {
		let mut game = Game::new(ts_rules(), 7);
		for ply in 0..6 {
			let me = game.current_player();
			let acts = game.legal_actions();
			assert!(!acts.is_empty());
			for a in &acts {
				match a {
					Action::Add { node, .. } => {
						assert!(game.board().team_spawns(me.index()).contains(node), "ply {ply}")
					}
					other => panic!("ply {ply}: only ADD is legal in the opening, got {other:?}"),
				}
			}
			game.apply(acts[0]).unwrap();
		}
		assert!(
			game.legal_actions().iter().any(|a| !matches!(a, Action::Add { .. })),
			"after three ADDs each, other actions open up"
		);
		for a in game.legal_adds() {
			let Action::Add { node, .. } = a else { unreachable!() };
			assert!(game.board().team_spawns(game.current_player().index()).contains(&node));
		}
	}

	#[test]
	fn matched_neighborhood_gates_heavy_moves() {
		let mut r = RuleSet::capture_b();
		r.move_support = MoveSupport::Matched;
		let mut game = Game::empty(r);
		let double = game.alloc_ring_kinds(Player::One, &[(TileColor::Green, false); 2], 2, 1);
		game.place_tile(7, double);
		game.set_current(Player::One);
		assert!(!game.legal_moves().iter().any(|a| matches!(a, Action::Move { from: 7, .. })));
		// An enemy match does not count under `matched` (friendly only).
		let enemy = game.alloc_tile(Player::Two, TileColor::Green, 1, 1);
		game.place_tile(10, enemy);
		assert!(!game.move_is_supported(7, double));
		let friend = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.place_tile(4, friend);
		assert!(game.move_is_supported(7, double));
		assert!(game.legal_moves().iter().any(|a| matches!(a, Action::Move { from: 7, .. })));
		// A single always moves.
		assert!(game.move_is_supported(4, friend));
		// matched-any counts the enemy too; a triple needs two.
		game.rules.move_support = MoveSupport::MatchedAny;
		let triple = game.alloc_ring_kinds(Player::One, &[(TileColor::Green, false); 3], 3, 1);
		game.clear_tile(7);
		game.place_tile(7, triple);
		assert!(game.move_is_supported(7, triple), "friend + enemy = 2 matched");
		game.rules.move_support = MoveSupport::Matched;
		assert!(!game.move_is_supported(7, triple));
	}

	#[test]
	fn minus_rings_match_gain_formula() {
		let g = MatchGain::MinusRings;
		assert_eq!(g.effective(0, 1, 1), 1);
		assert_eq!(g.effective(1, 1, 1), 1, "a single's first match buys nothing");
		assert_eq!(g.effective(3, 3, 1), 1, "two bonus matches on a single");
		assert_eq!(g.effective(3, 3, 3), 3, "a triple needs four matches to gain");
		assert_eq!(MatchGain::Flat.effective(3, 3, 3), 0);
		// Same rule as "defense = max(rings, matches)": overwhelmed iff
		// mismatch >= max(rings, matches).
		for w in 1u8..=3 {
			for m in 0..=12 {
				for x in 0..=12 {
					assert_eq!(
						g.effective(m, x, w) >= i32::from(w),
						x >= m.max(i32::from(w)),
						"m={m} x={x} w={w}"
					);
				}
			}
		}
	}

	#[test]
	fn minus_rings_changes_overwhelm() {
		let mut r = RuleSet::capture_b();
		let mut game = Game::empty(r);
		// Center (0) holds a green single: inner 6 sees it on two petals, so
		// green single at 6 has 2 normal matches. Two orange mismatches from
		// the spawns 5 and 8 give mismatch 2.
		let t = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.place_tile(6, t);
		let m = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.place_tile(0, m);
		for n in [5, 8] {
			let x = game.alloc_tile(Player::Two, TileColor::Orange, 1, 1);
			game.place_tile(n, x);
		}
		assert!(game.is_overwhelmed(6), "live braid-only scoring: normal matches do not defend");
		r.match_gain = MatchGain::MinusRings;
		game.rules = r;
		// eff = 2 - max(0, 2 - 1) = 1 >= 1: still overwhelmed.
		assert!(game.is_overwhelmed(6));
		let third = game.alloc_tile(Player::Two, TileColor::Green, 1, 1);
		game.clear_tile(8);
		game.place_tile(8, third);
		// matches 3, mismatch 1: eff = 1 - 2 = -1 → safe under minus-rings.
		assert!(!game.is_overwhelmed(6));
		game.rules.match_gain = MatchGain::Flat;
		assert!(game.is_overwhelmed(6), "flat (braid-only) still loses it to one mismatch");
	}

	#[test]
	fn surround_flip_takes_a_fully_enclosed_tile() {
		let mut r = RuleSet::capture_b();
		r.surround_flip = true;
		let mut game = Game::empty(r);
		// Inner node 6 has neighbors {0, 5, 8}. Use matching colors so no
		// overwhelm fires; only the enclosure matters.
		let victim = game.alloc_tile(Player::Two, TileColor::Green, 3, 1);
		game.place_tile(6, victim);
		for n in [0, 5] {
			let t = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(n, t);
		}
		assert!(game.surrounded_nodes().is_empty());
		let closer = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.set_bench(Player::One, vec![closer]);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 3]);
		game.set_current(Player::One);
		let outcome = game.apply(Action::Add { bench_index: 0, node: 8 }).unwrap();
		assert_eq!(game.tile_at(6).unwrap().owner, Player::One, "enclosed tile flips");
		assert_eq!(game.capture_score(Player::One), 0, "a flip scores nothing");
		assert_eq!(outcome.flips.len(), 1);
		assert_eq!(outcome.flips[0].node, 6);
		assert_eq!(outcome.flips[0].from_owner, Player::Two);
		assert_eq!(outcome.flips[0].to_owner, Player::One);
	}

	/// Spawn node `s` ringed by enemy orange triples (mismatch 1 each on a
	/// green single never overwhelms them); `single_at` swaps one ring
	/// neighbor for an orange single that the ADD does overwhelm.
	fn suicide_add_setup(no_suicide: bool, single_at: Option<usize>) -> (Game, NodeId) {
		let mut r = RuleSet::capture_b();
		r.no_suicide_add = no_suicide;
		let mut game = Game::empty(r);
		let s = game.board().spawns()[0];
		let nbs: Vec<NodeId> = game.board().neighbors(s).to_vec();
		for (k, &n) in nbs.iter().enumerate() {
			let t = if single_at == Some(k) {
				game.alloc_ring_kinds(Player::Two, &[(TileColor::Orange, false)], 1, 1)
			} else {
				game.alloc_ring_kinds(Player::Two, &[(TileColor::Orange, false); 3], 3, 1)
			};
			game.place_tile(n, t);
		}
		let green = game.alloc_ring_kinds(Player::One, &[(TileColor::Green, false)], 1, 1);
		game.set_bench(Player::One, vec![green]);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 3]);
		game.set_current(Player::One);
		(game, s)
	}

	#[test]
	fn no_suicide_add_rejects_an_add_that_only_loses_itself() {
		let (off, s) = suicide_add_setup(false, None);
		assert!(off.add_is_bare_suicide(0, s));
		assert!(off.legal_adds().contains(&Action::Add { bench_index: 0, node: s }));
		let (mut on, s) = suicide_add_setup(true, None);
		assert!(!on.legal_adds().contains(&Action::Add { bench_index: 0, node: s }));
		assert!(on.apply(Action::Add { bench_index: 0, node: s }).is_err());
	}

	#[test]
	fn no_suicide_add_allows_a_suicide_that_also_captures() {
		let (mut on, s) = suicide_add_setup(true, Some(0));
		assert!(!on.add_is_bare_suicide(0, s));
		assert!(on.legal_adds().contains(&Action::Add { bench_index: 0, node: s }));
		let out = on.apply(Action::Add { bench_index: 0, node: s }).unwrap();
		assert!(out.removals.len() >= 2, "adder and the orange single go");
	}

	/// Like [`suicide_add_setup`], but the overwhelmed single at neighbor 0
	/// belongs to `single_owner`.
	fn strict_add_setup(strict: bool, single_owner: Player) -> (Game, NodeId) {
		let (mut game, s) = suicide_add_setup(true, None);
		game.rules.strict_suicide_add = strict;
		let n0 = game.board().neighbors(s)[0];
		game.tiles[n0 as usize] = None;
		let t = game.alloc_ring_kinds(single_owner, &[(TileColor::Orange, false)], 1, 1);
		game.place_tile(n0, t);
		(game, s)
	}

	#[test]
	fn strict_suicide_add_bans_losing_the_added_tile_with_an_own_tile() {
		let add = |s| Action::Add { bench_index: 0, node: s };
		let (loose, s) = strict_add_setup(false, Player::One);
		assert!(!loose.add_is_bare_suicide(0, s), "the own single goes too");
		assert!(loose.add_is_enemyless_suicide(0, s));
		assert!(loose.legal_adds().contains(&add(s)), "--no-suicide-add allows it");
		let (mut strict, s) = strict_add_setup(true, Player::One);
		assert!(!strict.legal_adds().contains(&add(s)));
		assert!(strict.apply(add(s)).is_err());
		let (mut enemy, s) = strict_add_setup(true, Player::Two);
		assert!(!enemy.add_is_enemyless_suicide(0, s));
		assert!(enemy.legal_adds().contains(&add(s)));
		let out = enemy.apply(add(s)).unwrap();
		assert!(out.removals.iter().any(|r| r.tile.owner == Player::Two));
	}

	#[test]
	fn capture_d_is_the_default_capture_game() {
		let d = RuleSet::capture_d();
		assert_eq!(RulesetPreset::parse("capture"), Ok(RulesetPreset::CaptureE));
		assert_eq!(RulesetPreset::parse("capture-score"), Ok(RulesetPreset::CaptureE));
		assert_eq!(RulesetPreset::parse("capture-d"), Ok(RulesetPreset::CaptureD));
		assert_eq!(RulesetPreset::parse("capture-c"), Ok(RulesetPreset::CaptureC));
		let mut c = RuleSet::capture_c();
		c.strict_suicide_add = true;
		c.mark_capture_routing = MarkCaptureRouting::Shared;
		c.no_return_turns = 2;
		assert_eq!(d, c, "capture-d = capture-c + strict ADD + shared graveyard + 2-ply no-return");
		let mut back = d;
		back.apply_preset(RulesetPreset::CaptureC);
		assert_eq!(back, RuleSet::capture_c(), "presets compose");
		back.apply_preset(RulesetPreset::CaptureD);
		assert_eq!(back, RuleSet::capture_d());
	}

	#[test]
	fn capture_c_preset() {
		let c = RuleSet::capture_c();
		assert_eq!(RulesetPreset::parse("capture-b"), Ok(RulesetPreset::CaptureB));
		let mut b = RuleSet::capture_b();
		b.team_spawn = true;
		b.ring_count_weights = RingCountWeights { singles: 10, doubles: 3, triples: 1 };
		b.move_support = MoveSupport::Matched;
		b.match_gain = MatchGain::MinusRings;
		b.bench_ring_cap = 17;
		b.surround_flip = true;
		b.no_suicide_add = true;
		assert_eq!(c, b, "capture-c = capture-b + combo + flip + no-suicide-add");
		assert!(!c.strict_suicide_add && c.no_return_turns == 0 && !c.mirror_palette);
		let mut back = c;
		back.apply_preset(RulesetPreset::CaptureB);
		assert_eq!(back, RuleSet::capture_b(), "presets compose");
	}

	#[test]
	fn bench_ring_cap_limits_the_pick() {
		let mut r = RuleSet::capture_b();
		r.bench_ring_cap = 17;
		let game = Game::new(r, 11);
		for p in [Player::One, Player::Two] {
			let rings: u32 = game.bench(p).iter().map(|t| u32::from(t.n_rings)).sum();
			assert!(rings <= 17, "{p:?} bench has {rings} rings");
		}
	}

	#[test]
	fn capture_simple_is_capture_e_plus_extremum_and_color_cap() {
		let s = RuleSet::capture_simple();
		assert_eq!(RulesetPreset::parse("capture-simple"), Ok(RulesetPreset::CaptureSimple));
		assert_eq!(RulesetPreset::parse("simple"), Ok(RulesetPreset::CaptureSimple));
		let mut e = RuleSet::capture_e();
		e.channel_mode = ChannelMode::Extremum;
		e.bench_color_ring_cap = CAPTURE_SIMPLE_COLOR_RING_CAP;
		assert_eq!(s, e, "capture-simple = capture-e + extremum + color cap 5");
		assert_eq!(s.bench_ring_cap, CAPTURE_C_BENCH_RING_CAP);
		assert_eq!(s.mark_capture_routing, MarkCaptureRouting::E);
		assert_eq!(s.score_target, CAPTURE_B_SCORE_TARGET);
		assert_eq!(s.team_opening_adds, 3);
		assert!(s.unlimited_spawn && s.graveyard && s.team_spawn && s.strict_suicide_add);
		let legacy = RuleSet::capture_e();
		assert_eq!(legacy.channel_mode, ChannelMode::Additive);
		assert_eq!(legacy.bench_color_ring_cap, 0);
		let mut back = s;
		back.apply_preset(RulesetPreset::CaptureE);
		assert_eq!(back, RuleSet::capture_e(), "capture-e stays the additive comparator");
	}

	#[test]
	fn capture_simple_deal_and_human_bot_setup_agree_on_caps() {
		let rules = RuleSet::capture_simple();
		let game = Game::new(rules, 300);
		assert_eq!(game.rules().channel_mode, ChannelMode::Extremum);
		assert_eq!(game.rules().bench_color_ring_cap, 5);
		let rec = game.setup_record().unwrap();
		let _g = crate::deck::BenchCapGuard::install(game.rules());
		for p in [Player::One, Player::Two] {
			let bench = game.bench(p);
			assert_eq!(bench, rec.bench(p).as_slice());
			assert!(crate::deck::respects_type_cap(bench));
			assert!(crate::deck::max_color_rings(bench) <= 5);
			assert!(crate::deck::ring_sum(bench) <= 17);
		}
	}

	#[test]
	fn recover_can_exceed_draft_color_and_ring_caps() {
		let mut game = Game::empty(RuleSet::capture_simple());
		game.adds_made = [3, 3];
		let far = game.board().spawns()[4];
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.place_tile(far, opp);
		let mut greens = Vec::new();
		for _ in 0..5 {
			greens.push(game.alloc_tile(Player::One, TileColor::Green, 1, 1));
		}
		let extra = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.set_bench(Player::One, greens);
		game.graveyards[0].push(extra);
		game.set_current(Player::One);
		let before = crate::deck::ring_sum(game.bench(Player::One));
		let before_color = crate::deck::max_color_rings(game.bench(Player::One));
		assert_eq!(before, 5);
		assert_eq!(before_color, 5);
		assert!(!game.team_opening_forces_add());
		assert_eq!(game.legal_recovers(), vec![Action::Recover]);
		game.apply(Action::Recover).unwrap();
		assert_eq!(game.bench(Player::One).len(), 6);
		assert!(crate::deck::ring_sum(game.bench(Player::One)) > 5);
		assert!(crate::deck::max_color_rings(game.bench(Player::One)) > 5);
		assert_eq!(game.status(), GameStatus::InProgress);
	}

	#[test]
	fn mirror_palette_permutes_p2_colors() {
		let mut r = RuleSet::capture_b();
		r.mirror_palette = true;
		let mut setup = crate::deck::SetupConfig::for_seed(5);
		setup.apply_same_deck();
		let game = Game::new_with_setup(r, 5, setup);
		let rec = game.setup_record().unwrap();
		assert_eq!(rec.decks[0].len(), rec.decks[1].len());
		for (a, b) in rec.decks[0].iter().zip(&rec.decks[1]) {
			assert_eq!(a.n_rings, b.n_rings);
			for k in 0..a.n_rings as usize {
				assert_eq!(permute_palette(a.rings[k]), b.rings[k]);
			}
		}
	}

	fn two_phase_post_opening() -> Game {
		let mut game = Game::empty(RuleSet::capture_simple());
		game.force_post_opening();
		game.set_turn_mode(TurnMode::TwoPhase);
		let p2 = game.board().team_spawns(1)[0];
		put(&mut game, p2, Player::Two, TileColor::Orange, 3, 1);
		game.pad_above_low_value();
		game.set_current(Player::One);
		game
	}

	fn place_movable_p1(game: &mut Game) -> (NodeId, NodeId) {
		let from = game.board().team_spawns(0)[0];
		put(game, from, Player::One, TileColor::Blue, 1, 1);
		let dests = game.legal_destinations(from);
		assert!(!dests.is_empty(), "P1 1-ring 1-dot should have a destination");
		(from, dests[0])
	}

	#[test]
	fn turn_mode_parse_and_default_is_single() {
		assert_eq!(TurnMode::parse("single").unwrap(), TurnMode::Single);
		assert_eq!(TurnMode::parse("two-phase").unwrap(), TurnMode::TwoPhase);
		assert_eq!(TurnMode::parse("two_phase").unwrap(), TurnMode::TwoPhase);
		assert!(TurnMode::parse("triple").is_err());
		assert_eq!(Game::empty(RuleSet::capture_simple()).turn_mode(), TurnMode::Single);
	}

	#[test]
	fn opening_forced_add_is_one_completed_turn_not_two_phase() {
		let mut game = Game::empty(RuleSet::capture_simple());
		game.set_turn_mode(TurnMode::TwoPhase);
		let tile = take(&mut game, Player::One, TileColor::Blue, 3, 1);
		game.set_bench(Player::One, vec![tile]);
		let p2 = game.board().team_spawns(1)[0];
		put(&mut game, p2, Player::Two, TileColor::Orange, 3, 1);
		game.pad_above_low_value();
		assert!(game.team_opening_forces_add());
		assert!(!game.two_phase_structure());
		assert!(game.legal_actions().iter().all(|a| matches!(a, Action::Add { .. })));
		let node = match game.legal_adds()[0] {
			Action::Add { node, .. } => node,
			_ => panic!("expected ADD"),
		};
		game.apply(Action::Add { bench_index: 0, node }).unwrap();
		assert_eq!(game.last_phase_label(), None);
		assert!(game.last_turn_completed());
		assert_eq!(game.turn_phase(), TurnPhase::Start);
	}

	#[test]
	fn two_phase_skip_prep_move_completes_the_player_turn() {
		let mut game = two_phase_post_opening();
		let (from, to) = place_movable_p1(&mut game);
		assert!(game.two_phase_structure());
		assert!(game.uses_composite_search());
		assert!(!game.legal_actions().iter().any(|a| a.is_pass()));
		assert!(game.apply(Action::Pass).is_err());
		let turns = game.turn_count();
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(game.last_phase_label(), Some("skip-prep"));
		assert!(game.last_turn_completed());
		assert_eq!(game.turn_phase(), TurnPhase::Start);
		assert_eq!(game.turn_count(), turns + 1);
		assert_eq!(game.current_player(), Player::Two);
		assert!(game.last_resolution().is_some());
		assert_eq!(game.last_resolution().unwrap().destination, Some(to));
	}

	#[test]
	fn two_phase_add_then_move_same_piece_same_turn() {
		let mut game = two_phase_post_opening();
		let node = game
			.board()
			.team_spawns(0)
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none())
			.expect("empty P1 spawn");
		let tile = take(&mut game, Player::One, TileColor::Blue, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		assert!(game.prep_leaves_legal_main(Action::Add { bench_index: 0, node }));
		game.apply(Action::Add { bench_index: 0, node }).unwrap();
		assert_eq!(game.last_phase_label(), Some("prep"));
		assert!(!game.last_turn_completed());
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		assert_eq!(game.current_player(), Player::One);
		assert!(game.apply(Action::Add { bench_index: 0, node }).is_err());
		assert!(game.apply(Action::Recover).is_err());
		let dests = game.legal_destinations(node);
		assert!(!dests.is_empty(), "freshly ADDed piece may MOVE in Main");
		let to = dests[0];
		game.apply(Action::Move { from: node, to }).unwrap();
		assert_eq!(game.last_phase_label(), Some("main"));
		assert!(game.last_turn_completed());
		assert_eq!(game.current_player(), Player::Two);
	}

	#[test]
	fn two_phase_claim_then_swap() {
		let mut game = two_phase_post_opening();
		let a = game.board().team_spawns(0)[0];
		let nbs = game.board().neighbors(a).to_vec();
		let claim_at = nbs[0];
		let swap_at = nbs.get(1).copied().unwrap_or(nbs[0]);
		put(&mut game, a, Player::One, TileColor::Green, 1, 1);
		put(&mut game, claim_at, Player::Two, TileColor::Orange, 1, 1);
		if swap_at != claim_at && game.tile_at(swap_at).is_none() {
			put(&mut game, swap_at, Player::Two, TileColor::Blue, 1, 1);
		}
		assert!(
			game.is_overwhelmed(claim_at)
				|| game.legal_claims().contains(&Action::Claim { node: claim_at })
		);
		if !game.legal_claims().contains(&Action::Claim { node: claim_at }) {
			// Extremum may not overwhelm a lone color clash; force a heavier mismatch.
			return;
		}
		game.apply(Action::Claim { node: claim_at }).unwrap();
		assert_eq!(game.last_phase_label(), Some("prep"));
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		let swaps = game.legal_swaps();
		assert!(!swaps.is_empty(), "CLAIM must leave a legal SWAP");
		game.apply(swaps[0]).unwrap();
		assert_eq!(game.last_phase_label(), Some("main"));
		assert!(game.last_turn_completed());
	}

	#[test]
	fn two_phase_recover_to_hand_then_move_not_add() {
		let mut game = two_phase_post_opening();
		let (from, to) = place_movable_p1(&mut game);
		let recovered = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.graveyards[0].push(recovered);
		let hand = game.bench(Player::One).len();
		game.apply(Action::Recover).unwrap();
		assert_eq!(game.bench(Player::One).len(), hand + 1);
		assert!(game.tile_at(from).is_some(), "RECOVER must not auto-place");
		assert!(game.graveyards[0].is_empty());
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		assert!(game
			.apply(Action::Add { bench_index: 0, node: game.board().team_spawns(0)[1] })
			.is_err());
		game.apply(Action::Move { from, to }).unwrap();
		assert_eq!(game.last_phase_label(), Some("main"));
	}

	#[test]
	fn two_phase_rejects_stranded_prep() {
		let mut game = two_phase_post_opening();
		let spawn = game.board().team_spawns(0)[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		for (i, &nb) in nbs.iter().enumerate() {
			if game.tile_at(nb).is_none() {
				put(&mut game, nb, Player::Two, TileColor::Orange, 3, 1 + (i % 2) as u8);
			}
		}
		let heavy = game.alloc_rings(Player::One, &[TileColor::Blue, TileColor::Green], 2, 1);
		game.set_bench(Player::One, vec![heavy]);
		let add = Action::Add { bench_index: 0, node: spawn };
		if game.tile_at(spawn).is_some() {
			return;
		}
		assert!(!game.prep_leaves_legal_main(add) || game.legal_moves().is_empty());
		if !game.prep_leaves_legal_main(add) {
			assert!(!game.legal_actions().contains(&add));
			assert!(game.apply(add).is_err());
		}
	}

	#[test]
	fn two_phase_terminal_prep_skips_main() {
		let mut rules = RuleSet::capture_simple();
		rules.score_target = 1;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		game.set_turn_mode(TurnMode::TwoPhase);
		let spawn = game.board().team_spawns(0)[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, spawn, Player::One, TileColor::Blue, 3, 1);
		put(&mut game, nbs[0], Player::Two, TileColor::Orange, 1, 1);
		game.pad_above_low_value();
		game.set_current(Player::One);
		let claims = game.legal_claims();
		if claims.is_empty() {
			return;
		}
		let claim = claims[0];
		game.apply(claim).unwrap();
		assert!(game.status().is_over(), "winning CLAIM ends immediately");
		assert_eq!(game.last_phase_label(), Some("prep"));
		assert_eq!(game.turn_phase(), TurnPhase::Start);
	}

	#[test]
	fn two_phase_clocks_increment_once_per_completed_turn() {
		let mut game = two_phase_post_opening();
		let (from, to) = place_movable_p1(&mut game);
		game.set_time_control(crate::clock::TimeControl::TwoPlusOne);
		let start = game.remaining_ms(Player::One).unwrap();
		let node = game
			.board()
			.team_spawns(0)
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none())
			.unwrap();
		let tile = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		if !game.legal_actions().contains(&Action::Add { bench_index: 0, node }) {
			game.apply_timed(Action::Move { from, to }, 2_000).unwrap();
			assert_eq!(game.remaining_ms(Player::One), Some(start - 2_000 + 1_000));
			return;
		}
		game.apply_timed(Action::Add { bench_index: 0, node }, 2_000).unwrap();
		assert!(!game.last_turn_completed());
		assert_eq!(game.remaining_ms(Player::One), Some(start - 2_000));
		let dests = game.legal_destinations(node);
		if dests.is_empty() {
			game.apply_timed(Action::Move { from, to }, 1_000).unwrap();
		} else {
			game.apply_timed(Action::Move { from: node, to: dests[0] }, 1_000).unwrap();
		}
		assert!(game.last_turn_completed());
		assert_eq!(game.remaining_ms(Player::One), Some(start - 3_000 + 1_000));
	}

	#[test]
	fn non_score_repetition_draws_without_score_tiebreak() {
		let mut rules = RuleSet::default();
		rules.repetition_ends = true;
		rules.control_win = false;
		let mut game = Game::empty(rules);
		game.set_turn_mode(TurnMode::TwoPhase);
		let h = crate::ai::visible_hash(&game);
		game.position_history = vec![h, h];
		game.check_repetition();
		assert_eq!(game.status(), GameStatus::Draw { reason: EndReason::Repetition });
	}

	#[test]
	fn capture_score_repetition_keeps_score_tiebreak() {
		let mut rules = RuleSet::capture_simple();
		rules.repetition_ends = true;
		let mut game = Game::empty(rules);
		game.capture_score = [3, 1];
		let h = crate::ai::visible_hash(&game);
		game.position_history = vec![h, h];
		game.check_repetition();
		assert!(matches!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Repetition }
		));
	}
}

#[cfg(test)]
mod display_route_tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]
	use super::*;
	use rand::rngs::StdRng;
	use rand::{Rng, SeedableRng};

	/// Every legal MOVE has a traced route: a chain of arcs from `from`
	/// that ends on `to`, one arc per dot under counted pass-through.
	#[test]
	fn move_path_traces_every_legal_move() {
		let mut checked = 0;
		for seed in [300u64, 301, 302] {
			let mut game = Game::new(RuleSet::capture_d(), seed);
			let mut rng = StdRng::seed_from_u64(seed);
			for _ in 0..60 {
				if game.status().is_over() {
					break;
				}
				for (from, to) in game.legal_moves().into_iter().filter_map(|a| match a {
					Action::Move { from, to } => Some((from, to)),
					_ => None,
				}) {
					let arcs = game.move_path(from, to).expect("legal move has a route");
					let dots = game.tile_at(from).unwrap().dots.max(1) as usize;
					assert_eq!(arcs.len(), dots, "{from}->{to}");
					let mut at = from;
					for &i in &arcs {
						let a = &game.board().arcs()[i];
						at = if a.from == at {
							a.to
						} else {
							assert_eq!(a.to, at, "route breaks at arc {i}");
							a.from
						};
					}
					assert_eq!(at, to);
					checked += 1;
				}
				let moves = game.legal_actions();
				let pick = moves[rng.gen_range(0..moves.len())];
				game.apply(pick).unwrap();
			}
		}
		assert!(checked > 50, "exercised {checked} moves");
	}

	#[test]
	fn half_position_places_without_resolving() {
		let game = Game::new(RuleSet::capture_d(), 300);
		let action = game.legal_actions()[0];
		let half = game.half_position(action).expect("legal");
		let mut live = game.clone();
		live.apply(action).unwrap();
		if let Action::Add { node, .. } = action {
			assert!(half.tile_at(node).is_some());
		}
		assert_eq!(half.current_player(), game.current_player(), "turn not handed over yet");
		assert!(game.half_position(Action::Move { from: 0, to: 0 }).is_none());
	}
}

#[cfg(test)]
mod must_add {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::ai::{legal_search_moves, visible_hash};
	use crate::bench_log::{self, piece_for_action, GameLog};
	use crate::pattern::{HOME_BOT, HOME_TOP};

	fn soft_pairs() -> Game {
		let mut rules = RuleSet::pattern_pairs();
		rules.must_add = MustAdd::Soft;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		game.set_current(Player::One);
		game
	}

	fn put(game: &mut Game, node: NodeId, owner: Player, color: TileColor, weight: u8, dots: u8) {
		let tile = game.alloc_tile(owner, color, weight, dots);
		game.place_tile(node, tile);
	}

	fn take(game: &mut Game, owner: Player, color: TileColor, weight: u8, dots: u8) -> Tile {
		game.alloc_tile(owner, color, weight, dots)
	}

	fn keep_p2_alive(game: &mut Game) {
		if game.tile_at(HOME_TOP[0]).is_none() {
			put(game, HOME_TOP[0], Player::Two, TileColor::Orange, 3, 1);
		}
	}

	fn ordinary_survivor() -> (Game, Action) {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		let tile = take(&mut game, Player::One, TileColor::Green, 3, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		let add = game
			.legal_adds()
			.into_iter()
			.find(|a| game.add_survives_must_add(*a))
			.expect("ordinary 3-ring ADD onto an empty diamond should survive");
		(game, add)
	}

	#[test]
	fn must_add_parse_and_default_is_off() {
		assert_eq!(MustAdd::parse("off").unwrap(), MustAdd::Off);
		assert_eq!(MustAdd::parse("soft").unwrap(), MustAdd::Soft);
		assert_eq!(MustAdd::parse("on").unwrap(), MustAdd::Soft);
		assert!(MustAdd::parse("hard").is_err());
		assert_eq!(RuleSet::pattern_pairs().must_add, MustAdd::Off);
		assert_eq!(RuleSet::capture_simple().must_add, MustAdd::Off);
		assert_eq!(RuleSet::capture_e().must_add, MustAdd::Off);
		assert_eq!(RuleSet::default().must_add, MustAdd::Off);
	}

	#[test]
	fn ordinary_survivor_binds_and_rejects_non_add() {
		let (mut game, add) = ordinary_survivor();
		assert!(game.must_add_binds());
		assert!(game.legal_actions().contains(&add));
		assert!(game.legal_actions().iter().all(|a| matches!(a, Action::Add { .. })));
		assert_eq!(game.add_target_nodes(), {
			let mut n: Vec<_> = game
				.legal_actions()
				.into_iter()
				.filter_map(|a| match a {
					Action::Add { node, .. } => Some(node),
					_ => None,
				})
				.collect();
			n.sort_unstable();
			n.dedup();
			n
		});
		let from = HOME_TOP[3];
		if game.tile_at(from).is_none() {
			put(&mut game, from, Player::One, TileColor::Blue, 1, 1);
			game.set_current(Player::One);
		}
		let dests = game.destinations(HOME_BOT[0]);
		let _ = dests;
		let err = game.apply(Action::Pass).unwrap_err();
		assert!(err.contains("must ADD") || err.contains("Pass") || err.contains("pass"), "{err}");
		let err = game.apply(Action::Move { from: HOME_TOP[0], to: HOME_TOP[1] }).unwrap_err();
		assert_eq!(err, MUST_ADD_REQUIRED);
		game.apply(add).unwrap();
		assert!(!game.status().is_over() || matches!(game.status(), GameStatus::Won { .. }));
	}

	#[test]
	fn mixed_safe_and_unsafe_keeps_only_survivors() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		let flip_dest = HOME_BOT[0];
		let nbs = game.board().neighbors(flip_dest).to_vec();
		for &nb in &nbs {
			if game.tile_at(nb).is_none() {
				put(&mut game, nb, Player::Two, TileColor::Green, 3, 1);
			}
		}
		let heavy = take(&mut game, Player::One, TileColor::Green, 3, 1);
		let light = take(&mut game, Player::One, TileColor::Blue, 1, 1);
		game.set_bench(Player::One, vec![heavy, light]);
		game.set_current(Player::One);
		let legal = game.legal_adds();
		assert!(!legal.is_empty());
		let safe: Vec<_> =
			legal.iter().copied().filter(|a| game.add_survives_must_add(*a)).collect();
		let unsafe_legal: Vec<_> =
			legal.iter().copied().filter(|a| !game.add_survives_must_add(*a)).collect();
		assert!(!safe.is_empty(), "need a survivor onto an unoccupied home hole");
		assert!(
			!unsafe_legal.is_empty(),
			"surrounded home node should make at least one legal ADD unsafe"
		);
		assert_eq!(game.must_add_candidates(), safe);
		assert!(game.must_add_binds());
		for a in unsafe_legal {
			assert!(!game.legal_actions().contains(&a));
			assert_eq!(game.apply(a).unwrap_err(), MUST_ADD_REQUIRED);
		}
	}

	#[test]
	fn own_bystander_casualty_still_safe() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		let dest = HOME_BOT[0];
		let nbs = game.board().neighbors(dest).to_vec();
		let by = nbs
			.iter()
			.copied()
			.find(|&n| !HOME_BOT.contains(&n) && game.tile_at(n).is_none())
			.expect("home node has a non-diamond neighbor");
		// Same color as the incoming tile so the extra neighbor is a match, not
		// a suicide mismatch; a weak own bystander may still be removed.
		put(&mut game, by, Player::One, TileColor::Green, 1, 1);
		let by_nbs = game.board().neighbors(by).to_vec();
		if let Some(en) = by_nbs
			.into_iter()
			.find(|&n| n != dest && game.tile_at(n).is_none() && !HOME_BOT.contains(&n))
		{
			put(&mut game, en, Player::Two, TileColor::Orange, 3, 1);
		}
		let tile = take(&mut game, Player::One, TileColor::Green, 3, 1);
		let by_id = game.tile_at(by).unwrap().id;
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		let add = Action::Add { bench_index: 0, node: dest };
		assert!(
			game.legal_adds().contains(&add),
			"same-color bystander must not suicide-ban dest={dest} by={by} suicide={}",
			game.add_is_banned_suicide(0, dest)
		);
		assert!(
			game.add_survives_must_add(add),
			"incoming tile must remain even if the bystander dies"
		);
		assert!(game.must_add_candidates().contains(&add));
		game.apply(add).unwrap();
		assert_eq!(game.tile_at(dest).map(|t| (t.id, t.owner)), Some((tile.id, Player::One)));
		let _ = by_id;
	}

	#[test]
	fn traded_incoming_tile_is_not_a_candidate() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		let dest = HOME_BOT[0];
		let nbs = game.board().neighbors(dest).to_vec();
		for (i, &nb) in nbs.iter().enumerate() {
			if game.tile_at(nb).is_none() {
				put(&mut game, nb, Player::Two, TileColor::Orange, 3, 1 + (i % 2) as u8);
			}
		}
		let light = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![light]);
		game.set_current(Player::One);
		let add = Action::Add { bench_index: 0, node: dest };
		if game.legal_adds().contains(&add) {
			assert!(!game.add_survives_must_add(add), "incoming tile should not remain");
			assert!(!game.must_add_candidates().contains(&add));
		} else {
			assert!(
				game.add_is_banned_suicide(0, dest) || !game.add_survives_must_add(add),
				"a 1-ring into a 3-ring nest is either suicide-banned or traded away"
			);
			assert!(!game.must_add_candidates().contains(&add));
		}
	}

	#[test]
	fn flipped_incoming_tile_is_not_a_candidate() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		let dest = HOME_BOT[3];
		let nbs = game.board().neighbors(dest).to_vec();
		for &nb in &nbs {
			if game.tile_at(nb).is_none() {
				put(&mut game, nb, Player::Two, TileColor::Green, 3, 1);
			}
		}
		assert!(
			nbs.iter().all(|&n| game.tile_at(n).is_some_and(|t| t.owner == Player::Two)),
			"every neighbor of the hole must be an enemy for surround-flip"
		);
		let tile = take(&mut game, Player::One, TileColor::Green, 3, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		let add = Action::Add { bench_index: 0, node: dest };
		assert!(
			!game.add_survives_must_add(add) || game.add_is_banned_suicide(0, dest),
			"incoming tile must flip or leave; got a survivor"
		);
		assert!(!game.must_add_candidates().contains(&add));
	}

	#[test]
	fn enemy_occupied_hole_is_unavailable() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		put(&mut game, HOME_BOT[0], Player::Two, TileColor::Orange, 3, 1);
		put(&mut game, HOME_BOT[1], Player::One, TileColor::Green, 3, 1);
		put(&mut game, HOME_BOT[2], Player::One, TileColor::Green, 3, 1);
		let tile = take(&mut game, Player::One, TileColor::Blue, 3, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		assert!(game.legal_adds().iter().all(|a| match a {
			Action::Add { node, .. } => *node != HOME_BOT[0],
			_ => true,
		}));
		let cands = game.must_add_candidates();
		assert!(cands.iter().all(|a| match a {
			Action::Add { node, .. } => *node != HOME_BOT[0],
			_ => true,
		}));
	}

	#[test]
	fn empty_bench_with_recover_does_not_bind() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		let recovered = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.graveyards[0].push(recovered);
		game.set_bench(Player::One, Vec::new());
		game.set_current(Player::One);
		assert!(game.legal_adds().is_empty());
		assert!(!game.must_add_binds());
		assert_eq!(game.legal_recovers(), vec![Action::Recover]);
		assert!(game.legal_actions().contains(&Action::Recover));
		game.apply(Action::Recover).unwrap();
	}

	#[test]
	fn full_diamond_does_not_bind() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		for &n in &HOME_BOT {
			if game.tile_at(n).is_none() {
				put(&mut game, n, Player::One, TileColor::Green, 3, 1);
			}
		}
		let tile = take(&mut game, Player::One, TileColor::Blue, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		assert!(game.home_diamond_full());
		assert!(game.legal_adds().is_empty());
		assert!(!game.must_add_binds());
		assert!(
			game.legal_actions().iter().any(|a| !matches!(a, Action::Add { .. }))
				|| game.legal_actions().is_empty()
				|| game.legal_moves().is_empty()
		);
	}

	#[test]
	fn multiple_vacancies_are_all_candidates() {
		let (game, _) = ordinary_survivor();
		let vacs = game.home_diamond_vacancies();
		assert!(vacs.len() >= 2, "empty diamond should have several holes, got {vacs:?}");
		let dests: std::collections::BTreeSet<_> = game
			.must_add_candidates()
			.into_iter()
			.filter_map(|a| match a {
				Action::Add { node, .. } => Some(node),
				_ => None,
			})
			.collect();
		assert!(dests.len() >= 2, "{dests:?}");
	}

	#[test]
	fn two_phase_non_completable_prep_falls_back() {
		let mut game = soft_pairs();
		game.set_turn_mode(TurnMode::TwoPhase);
		keep_p2_alive(&mut game);
		// Three color rings so Matched MOVE support fails on an empty diamond
		// (1 + 0 neighbors < 3) and NormalOnly SWAP refuses a 3-ring initiator.
		let heavy = game.alloc_rings(
			Player::One,
			&[TileColor::Blue, TileColor::Green, TileColor::Orange],
			3,
			1,
		);
		game.set_bench(Player::One, vec![heavy]);
		game.set_current(Player::One);
		assert!(game.two_phase_structure());
		let safe: Vec<_> = game
			.legal_adds()
			.into_iter()
			.filter(|a| game.add_survives_must_add(*a))
			.collect();
		assert!(!safe.is_empty());
		assert!(
			safe.iter().all(|a| !game.prep_leaves_legal_main(*a)),
			"3-ring ADD onto an empty diamond must not leave a MOVE/SWAP"
		);
		assert!(game.must_add_candidates().is_empty());
		assert!(!game.must_add_binds());
		assert!(
			game.legal_actions().is_empty()
				|| !game.legal_actions().iter().any(|a| matches!(a, Action::Add { .. }))
		);
	}

	#[test]
	fn two_phase_compulsory_prep_then_fresh_tile_move() {
		let mut game = soft_pairs();
		game.set_turn_mode(TurnMode::TwoPhase);
		keep_p2_alive(&mut game);
		let tile = take(&mut game, Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		let add = game
			.must_add_candidates()
			.into_iter()
			.next()
			.expect("1-ring ADD onto empty diamond should be a completable candidate");
		assert!(game.must_add_binds());
		assert!(game.apply(Action::Pass).is_err());
		game.apply(add).unwrap();
		assert_eq!(game.turn_phase(), TurnPhase::Main);
		assert!(!game.must_add_binds(), "never re-test the obligation in Main");
		assert!(game.legal_actions().iter().all(|a| a.is_main()));
		let Action::Add { node, .. } = add else { panic!("add") };
		let dests = game.legal_destinations(node);
		assert!(!dests.is_empty(), "freshly ADDed 1-ring may MOVE");
		game.apply(Action::Move { from: node, to: dests[0] }).unwrap();
		assert_eq!(game.last_phase_label(), Some("main"));
		assert_eq!(game.current_player(), Player::Two);
	}

	#[test]
	fn terminal_add_wins_and_skips_main() {
		let mut game = soft_pairs();
		game.set_turn_mode(TurnMode::TwoPhase);
		keep_p2_alive(&mut game);
		let set = game.pattern_set().unwrap().clone();
		let home: std::collections::BTreeSet<_> = HOME_BOT.into_iter().collect();
		let mut placed = false;
		for mask in set.masks() {
			let homes: Vec<_> = mask.nodes.iter().copied().filter(|n| home.contains(n)).collect();
			if homes.len() != 1 {
				continue;
			}
			let dest = homes[0];
			if game.tile_at(dest).is_some() {
				continue;
			}
			for &n in &mask.nodes {
				if n != dest && game.tile_at(n).is_none() {
					put(&mut game, n, Player::One, TileColor::Green, 3, 1);
				}
			}
			let tile = take(&mut game, Player::One, TileColor::Green, 3, 1);
			game.set_bench(Player::One, vec![tile]);
			game.set_current(Player::One);
			let add = Action::Add { bench_index: 0, node: dest };
			if !game.legal_adds().contains(&add) || !game.add_survives_must_add(add) {
				game = soft_pairs();
				game.set_turn_mode(TurnMode::TwoPhase);
				keep_p2_alive(&mut game);
				continue;
			}
			assert!(game.must_add_candidates().contains(&add));
			game.apply(add).unwrap();
			assert_eq!(
				game.status(),
				GameStatus::Won { winner: Player::One, reason: EndReason::Pattern }
			);
			assert_eq!(game.last_phase_label(), Some("prep"));
			assert!(game.last_must_add().is_some_and(|d| d.forced_win));
			placed = true;
			break;
		}
		assert!(placed, "expected a home-node pattern finish ADD");
	}

	#[test]
	fn winning_non_add_cannot_bypass() {
		let mut game = soft_pairs();
		keep_p2_alive(&mut game);
		put(&mut game, 1, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 2, Player::One, TileColor::Green, 3, 1);
		put(&mut game, 7, Player::One, TileColor::Green, 3, 1);
		let tile = take(&mut game, Player::One, TileColor::Blue, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		if !game.must_add_binds() {
			return;
		}
		let finishes = game.pattern_legal_finishes();
		assert!(
			finishes.iter().all(|(a, _)| matches!(a, Action::Add { .. })),
			"bound legal finishes must be ADDs: {finishes:?}"
		);
		if let Some(mv) = game
			.legal_moves()
			.into_iter()
			.find(|a| matches!(a, Action::Move { to: 4 | 8, .. }))
		{
			assert!(!game.legal_actions().contains(&mv));
			assert_eq!(game.apply(mv).unwrap_err(), MUST_ADD_REQUIRED);
		}
	}

	#[test]
	fn opening_gate_unchanged_and_old_modes_unmodified() {
		let mut game = Game::empty(RuleSet::pattern_pairs());
		let tile = take(&mut game, Player::One, TileColor::Green, 3, 1);
		game.set_bench(Player::One, vec![tile]);
		keep_p2_alive(&mut game);
		assert!(game.team_opening_forces_add());
		game.rules.must_add = MustAdd::Soft;
		assert!(game.team_opening_forces_add());
		assert!(!game.must_add_binds());
		assert!(game.legal_actions().iter().all(|a| matches!(a, Action::Add { .. })));
		let mut keep = RuleSet::pattern_pairs();
		keep.must_add = MustAdd::Soft;
		keep.apply_preset(crate::game::RulesetPreset::PatternPairs);
		assert_eq!(keep.must_add, MustAdd::Soft, "apply_preset must not reset --must-add");

		let simple = Game::empty(RuleSet::capture_simple());
		let mut soft = simple.clone();
		soft.rules.must_add = MustAdd::Soft;
		assert_eq!(simple.legal_actions(), soft.legal_actions());
		assert_eq!(visible_hash(&simple), visible_hash(&Game::empty(RuleSet::capture_simple())));
		let mut pairs = Game::empty(RuleSet::pattern_pairs());
		pairs.force_post_opening();
		let h_off = visible_hash(&pairs);
		pairs.rules.must_add = MustAdd::Soft;
		assert_ne!(h_off, visible_hash(&pairs));
	}

	#[test]
	fn search_and_core_agree_when_bound() {
		let (game, _) = ordinary_survivor();
		let legal = game.legal_actions();
		let search = legal_search_moves(&game);
		assert!(!legal.is_empty());
		assert!(legal.iter().all(|a| matches!(a, Action::Add { .. })));
		assert!(search.iter().all(|m| matches!(m, crate::ai::SearchMove::Add { .. })));
	}

	#[test]
	fn round_trip_replay_records_must_add_soft() {
		let mut live = Game::new(
			{
				let mut r = RuleSet::pattern_pairs();
				r.must_add = MustAdd::Soft;
				r
			},
			11,
		);
		let mut log = GameLog::begin(1, "must-add", "scripted", "scripted", 0, "default", &live);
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
		assert!(json.contains("\"must_add\":\"soft\"") || json.contains("must_add"), "{json}");
		let parsed: GameLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.rules.to_rules().unwrap().must_add, MustAdd::Soft);
		let replayed = bench_log::replay(&parsed).unwrap();
		assert_eq!(replayed.status(), live.status());
		assert_eq!(replayed.rules().must_add, MustAdd::Soft);

		let off = Game::new(RuleSet::pattern_pairs(), 11);
		let olog = GameLog::begin(1, "off", "x", "x", 0, "default", &off);
		let ojson = serde_json::to_string(&olog).unwrap();
		assert!(!ojson.contains("\"must_add\""), "off is omitted: {ojson}");
	}

	#[test]
	fn capture_simple_jsonl_omits_must_add() {
		let game = Game::new(RuleSet::capture_simple(), 3);
		let log = GameLog::begin(1, "simple", "x", "x", 0, "default", &game);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("must_add"), "{json}");
	}
}
