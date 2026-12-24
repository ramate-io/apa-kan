//! Deck-building: 27-tile collections, 7+4 public bench, ring-type cap, picks.

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use serde::{Deserialize, Serialize};

use crate::ai::{evaluate_with, SearchConfig, SearchLimit};
use crate::game::{
	base_color_weights, color_drift_zero, sample_tile_from_rules,
	sample_tile_from_rules_with_colors, BraidScoring, EmblemWeights, Game, Player, RingType,
	RuleSet, Tile, TileColor, BAG_SIZE, MAX_COLOR_RINGS,
};

/// Maximum collection size (historical 27 unique 3-color kinds).
pub const DECK_SIZE_MAX: usize = BAG_SIZE;
/// Default collection size. CLI `--deck-size` / `--bag-size`.
pub const DECK_SIZE_DEFAULT: usize = BAG_SIZE;
/// First simultaneous pick from the collection. Revealed to the opponent.
pub const BENCH_OPENING: usize = 7;
/// Second pick from reserves, made with knowledge of the opponent's 7.
pub const BENCH_EXTEND: usize = 4;
/// Public in-game bench. Replaces the old 11-tile public deck.
pub const BENCH_SIZE: usize = BENCH_OPENING + BENCH_EXTEND;
/// Max rings of each **non-normal** type (zag, braid, bead) on the
/// full 11-tile bench. Counted by **ring slots** (confirmed rule, not an
/// assumption): a 3-braid uses 3 of the 6. Normal rings are uncapped.
/// Enforced at the 7-pick and the +4 extension.
pub const RING_TYPE_CAP: u8 = 6;

/// How the 7-pick and +4 extension are chosen. Never uniform-random.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PickStrategy {
	/// Rank tiles, take a legal greedy set, then hill-climb under the work budget.
	#[default]
	Heuristic,
	/// [`Self::Heuristic`] plus short seeded rollouts on the top candidates.
	Search,
	/// Rank tiles and take the first legal set. No hill-climb, no rollouts.
	Greedy,
}

/// Collection-generation bias. Picking (7+4) still uses [`PickStrategy`].
///
/// Generation uses the same ring/color/zag/braid/bead process as the default
/// deal, with the numerators below, then retries until a quota is met so the
/// intelligent picker actually sees the intended opportunities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DeckArchetype {
	/// Default noisy mix: `braid_numer=1`, `bead_numer=1`, `zag_numer` from
	/// the live rules (zags on).
	#[default]
	Mixed,
	/// Strong braid opportunities: `braid_numer=5`, `bead_numer=0`, zags on.
	/// Multi-braid tiles (2–3 slots) and leftover braid+normal packing.
	BraidHeavy,
	/// Strong bead opportunities: `bead_numer=5`, `braid_numer=0`, zags on.
	/// Collector: many bead tiles. Light election stuffed (`bead_numer=5`);
	/// singles are allowed.
	BeadHeavy,
	/// Collector: many Crescent Moon tiles. Default ring mix, emblem weights
	/// stuffed toward crescent (`none=1,crescent=20`, others 0).
	Crescent,
	/// Collector: many Two Zag Zs tiles. Emblem weights `none=1,zs=20`.
	Zs,
	/// Collector: emblem-heavy braid/bead mix. Crescent and Zs stuffed, plus
	/// a modest braid/bead light-election bump.
	EmblemMix,
	/// Collector: many Blocker tiles. Emblem weights `none=1,blocker=20`.
	Blocker,
	/// Collector: many Rosette tiles. Emblem weights `none=1,rosette=20`.
	Rosette,
}

/// Braid roll used for [`DeckArchetype::BraidHeavy`]. Per-slot heavy chance
/// 7/7 so every 2–3 ring tile clusters into a braid (1-ring tiles never
/// braid under consecutive-heavy clustering).
pub const ARCHETYPE_BRAID_NUMER: u8 = 7;
/// Bead roll used for [`DeckArchetype::BeadHeavy`]. Bead weight 5 in the
/// light election.
pub const ARCHETYPE_BEAD_NUMER: u8 = 5;
/// Minimum braid rings in a 27-tile braid-heavy collection.
pub const BRAID_HEAVY_MIN_RINGS: u8 = 10;
/// Minimum bead rings in a 27-tile bead-heavy collection.
pub const BEAD_HEAVY_MIN_RINGS: u8 = 10;
/// At least this many 2+ bead tiles in a bead-heavy collection.
pub const BEAD_HEAVY_MIN_STACKED: usize = 2;
/// At least this many tiles whose braid occupies 2–3 slots.
pub const BRAID_HEAVY_MIN_MULTI: usize = 2;
/// Minimum Crescent Moon tiles in a crescent collector collection.
pub const CRESCENT_MIN_TILES: usize = 8;
/// Minimum Two Zag Zs tiles in a zs collector collection.
pub const ZS_MIN_TILES: usize = 8;
/// Minimum of each emblem in an emblem-mix collection.
pub const EMBLEM_MIX_MIN_EACH: usize = 4;
/// Stuffed crescent generation weight (paired with `none=1`).
pub const ARCHETYPE_CRESCENT_WEIGHT: u16 = 20;
/// Stuffed Two Zag Zs generation weight.
pub const ARCHETYPE_ZS_WEIGHT: u16 = 20;
/// Minimum Blocker tiles in a blocker collector collection.
pub const BLOCKER_MIN_TILES: usize = 8;
/// Minimum Rosette tiles in a rosette collector collection.
pub const ROSETTE_MIN_TILES: usize = 8;
/// Stuffed Blocker generation weight.
pub const ARCHETYPE_BLOCKER_WEIGHT: u16 = 20;
/// Stuffed Rosette generation weight.
pub const ARCHETYPE_ROSETTE_WEIGHT: u16 = 20;

impl DeckArchetype {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"mixed" | "noise" | "noisy" | "default" => Ok(Self::Mixed),
			"braid" | "braid-heavy" | "braid_heavy" | "braids" => Ok(Self::BraidHeavy),
			"bead" | "bead-heavy" | "bead_heavy" | "beads" => Ok(Self::BeadHeavy),
			"crescent" | "moon" | "crescent-moon" => Ok(Self::Crescent),
			"zs" | "zz" | "two-zs" | "two-zag-zs" => Ok(Self::Zs),
			"emblem" | "emblems" | "emblem-mix" | "emblem_mix" => Ok(Self::EmblemMix),
			"blocker" | "block" | "blockers" => Ok(Self::Blocker),
			"rosette" | "rose" | "rosettes" => Ok(Self::Rosette),
			other => Err(format!(
				"unknown deck archetype '{other}' (expected mixed|braid|bead|crescent|zs|emblem|blocker|rosette)"
			)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Mixed => "mixed",
			Self::BraidHeavy => "braid",
			Self::BeadHeavy => "bead",
			Self::Crescent => "crescent",
			Self::Zs => "zs",
			Self::EmblemMix => "emblem",
			Self::Blocker => "blocker",
			Self::Rosette => "rosette",
		}
	}

	pub fn label(self) -> &'static str {
		match self {
			Self::Mixed => "mixed",
			Self::BraidHeavy => "braid-heavy",
			Self::BeadHeavy => "bead-heavy",
			Self::Crescent => "crescent",
			Self::Zs => "zs",
			Self::EmblemMix => "emblem-mix",
			Self::Blocker => "blocker",
			Self::Rosette => "rosette",
		}
	}

	/// Sampling numerators overlaid on `base`. Zag chance is never changed
	/// (standing rule: zags on).
	pub fn sampling_rules(self, base: &RuleSet) -> RuleSet {
		let mut rules = *base;
		match self {
			Self::Mixed => {}
			Self::BraidHeavy => {
				rules.braid_numer = ARCHETYPE_BRAID_NUMER;
				rules.bead_numer = 0;
				// Stuffed heavy coin is for 2–3 slot groups. 1-ring fall-through
				// keeps a legal 11-tile bench under the 6-braid-ring cap.
				rules.allow_single_braids = false;
			}
			Self::BeadHeavy => {
				rules.bead_numer = ARCHETYPE_BEAD_NUMER;
				rules.braid_numer = 0;
			}
			Self::Crescent => {
				rules.emblem_weights = EmblemWeights {
					none: 1,
					crescent: ARCHETYPE_CRESCENT_WEIGHT,
					zs: 0,
					blocker: 0,
					rosette: 0,
				};
			}
			Self::Zs => {
				rules.emblem_weights = EmblemWeights {
					none: 1,
					crescent: 0,
					zs: ARCHETYPE_ZS_WEIGHT,
					blocker: 0,
					rosette: 0,
				};
			}
			Self::EmblemMix => {
				rules.emblem_weights = EmblemWeights {
					none: 1,
					crescent: ARCHETYPE_CRESCENT_WEIGHT,
					zs: ARCHETYPE_ZS_WEIGHT,
					blocker: 0,
					rosette: 0,
				};
				rules.braid_numer = 2;
				rules.bead_numer = 2;
			}
			Self::Blocker => {
				rules.emblem_weights = EmblemWeights {
					none: 1,
					crescent: 0,
					zs: 0,
					blocker: ARCHETYPE_BLOCKER_WEIGHT,
					rosette: 0,
				};
			}
			Self::Rosette => {
				rules.emblem_weights = EmblemWeights {
					none: 1,
					crescent: 0,
					zs: 0,
					blocker: 0,
					rosette: ARCHETYPE_ROSETTE_WEIGHT,
				};
			}
		}
		rules
	}

	pub fn meets_quota(self, tiles: &[Tile]) -> bool {
		match self {
			Self::Mixed => true,
			Self::BraidHeavy => {
				let rings = braid_ring_count(tiles);
				let multi = tiles.iter().filter(|t| t.braid_ring_count() >= 2).count();
				rings >= BRAID_HEAVY_MIN_RINGS && multi >= BRAID_HEAVY_MIN_MULTI
			}
			Self::BeadHeavy => {
				let rings = bead_ring_count(tiles);
				let stacked = tiles.iter().filter(|t| t.bead_ring_count() >= 2).count();
				rings >= BEAD_HEAVY_MIN_RINGS && stacked >= BEAD_HEAVY_MIN_STACKED
			}
			Self::Crescent => {
				tiles.iter().filter(|t| t.emblem.is_crescent()).count() >= CRESCENT_MIN_TILES
			}
			Self::Zs => tiles.iter().filter(|t| t.emblem.is_two_zag_zs()).count() >= ZS_MIN_TILES,
			Self::EmblemMix => {
				let moons = tiles.iter().filter(|t| t.emblem.is_crescent()).count();
				let zs = tiles.iter().filter(|t| t.emblem.is_two_zag_zs()).count();
				moons >= EMBLEM_MIX_MIN_EACH && zs >= EMBLEM_MIX_MIN_EACH
			}
			Self::Blocker => {
				tiles.iter().filter(|t| t.emblem.is_blocker()).count() >= BLOCKER_MIN_TILES
			}
			Self::Rosette => {
				tiles.iter().filter(|t| t.emblem.is_rosette()).count() >= ROSETTE_MIN_TILES
			}
		}
	}
}

impl PickStrategy {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"heuristic" | "heur" => Ok(Self::Heuristic),
			"search" | "rollout" | "rollouts" => Ok(Self::Search),
			"greedy" => Ok(Self::Greedy),
			other => Err(format!("unknown --pick '{other}' (expected heuristic|search|greedy)")),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Heuristic => "heuristic",
			Self::Search => "search",
			Self::Greedy => "greedy",
		}
	}
}

/// Match-level deck generation and picking (not in-game RuleSet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetupConfig {
	/// RNG seed for collection sampling. `None` uses the game seed.
	pub deck_seed: Option<u64>,
	/// 0 = mirrored copy when `identical_bags`; 100 = every mirrored tile is
	/// independently resampled. Ignored when bags are already independent.
	pub deck_noise: u8,
	pub pick: PickStrategy,
	/// Caps hill-climb steps (`nodes`) and rollout count (`iters`).
	pub limit: SearchLimit,
	/// P1 collection bias. Default mixed (the usual noisy deal).
	pub p1_deck: DeckArchetype,
	/// P2 collection bias. When this differs from [`Self::p1_deck`], the
	/// collections are generated independently even if `identical_bags`.
	pub p2_deck: DeckArchetype,
	/// Per-seat leaf eval used by search-pick rollouts. Defaults to
	/// [`SearchConfig::exactplay`]. Heuristic/greedy pick ignore this
	/// (no pick-phase bonuses).
	pub p1_search: SearchConfig,
	pub p2_search: SearchConfig,
}

impl Default for SetupConfig {
	fn default() -> Self {
		Self {
			deck_seed: None,
			deck_noise: 0,
			pick: PickStrategy::Heuristic,
			limit: SearchLimit::calibrated(),
			p1_deck: DeckArchetype::Mixed,
			p2_deck: DeckArchetype::Mixed,
			p1_search: SearchConfig::default(),
			p2_search: SearchConfig::default(),
		}
	}
}

impl SetupConfig {
	pub fn for_seed(seed: u64) -> Self {
		Self { deck_seed: Some(seed), ..Self::default() }
	}

	/// Both players begin with the identical 27-tile collection (mixed
	/// archetype, zero noise). Draft 7+4 may still differ by picker.
	pub fn same_deck() -> Self {
		Self {
			deck_noise: 0,
			p1_deck: DeckArchetype::Mixed,
			p2_deck: DeckArchetype::Mixed,
			..Self::default()
		}
	}

	pub fn with_seed(mut self, seed: u64) -> Self {
		self.deck_seed = Some(seed);
		self
	}

	pub fn apply_same_deck(&mut self) {
		self.deck_noise = 0;
		self.p1_deck = DeckArchetype::Mixed;
		self.p2_deck = DeckArchetype::Mixed;
	}

	pub fn deck_seed(self, game_seed: u64) -> u64 {
		self.deck_seed.unwrap_or(game_seed)
	}

	pub fn search_for(self, player: Player) -> SearchConfig {
		match player {
			Player::One => self.p1_search,
			Player::Two => self.p2_search,
		}
	}
}

/// Per-bench snapshot for the #127 runner: saturation, ring-count mix, colors.
/// JSON field names are stable (`snake_case` on [`DraftDiagnostics`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchDraftStats {
	pub ring_sum: u32,
	pub max_color_rings: u32,
	pub colors_used: u32,
	/// Shannon entropy of the ring-color histogram, millibits (`1000 * bits`).
	pub color_entropy_mbit: u32,
	pub singles: u32,
	pub doubles: u32,
	pub triples: u32,
	pub zag_rings: u8,
	pub braid_rings: u8,
	pub bead_rings: u8,
	pub color_tight: bool,
	pub ring_tight: bool,
	pub zag_tight: bool,
	pub braid_tight: bool,
	pub bead_tight: bool,
}

/// Draft-time counters and per-bench stats. Emitted on [`SetupRecord`] and
/// JSONL [`crate::bench_log::SetupLog`] so the #127 runner can record them
/// without re-deriving the picker.
///
/// Field names (JSON): `pick_failures`, `collection_resamples`,
/// `collection_repairs`, `extend_repairs`, `color_cap_skips`,
/// `ring_cap_skips`, `type_cap_skips`, `p1`, `p2`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftDiagnostics {
	/// Times the picker could not produce a legal set and had to fall back.
	pub pick_failures: u32,
	/// Extra collection samples after the first (generation retries).
	pub collection_resamples: u32,
	/// Times generation fell through to [`repair_collection`].
	pub collection_repairs: u32,
	/// Times the +4 was repaired by swapping unused tiles. Never the revealed 7.
	pub extend_repairs: u32,
	/// Greedy candidates rejected because they overflowed the color cap.
	pub color_cap_skips: u32,
	/// Greedy candidates rejected because they overflowed the total ring cap.
	pub ring_cap_skips: u32,
	/// Greedy candidates rejected because they overflowed zag/braid/bead 6.
	pub type_cap_skips: u32,
	pub p1: BenchDraftStats,
	pub p2: BenchDraftStats,
}

/// Reconstructible draft: full collections, the revealed 7s, and the +4s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupRecord {
	pub decks: [Vec<Tile>; 2],
	pub pick7: [Vec<Tile>; 2],
	pub extend: [Vec<Tile>; 2],
	pub strategy: PickStrategy,
	pub deck_seed: u64,
	pub deck_noise: u8,
	pub p1_deck: DeckArchetype,
	pub p2_deck: DeckArchetype,
	pub diagnostics: DraftDiagnostics,
}

impl SetupRecord {
	pub fn bench(&self, player: Player) -> Vec<Tile> {
		let mut out = self.pick7[player.index()].clone();
		out.extend_from_slice(&self.extend[player.index()]);
		out
	}

	pub fn reserves(&self, player: Player) -> Vec<Tile> {
		let used = self.bench(player);
		self.decks[player.index()]
			.iter()
			.copied()
			.filter(|t| !used.iter().any(|u| u.id == t.id))
			.collect()
	}
}

/// Opening 7 and +4 sizes for a collection of `deck_len` tiles.
pub fn pick_plan(deck_len: usize) -> (usize, usize) {
	let target = BENCH_SIZE.min(deck_len);
	let opening = BENCH_OPENING.min(target);
	(opening, target.saturating_sub(opening))
}

/// How many live ring slots of `typ` are on `tiles`. Braids count by slot
/// toward the cap (confirmed: a 3-braid is 3 of 6). Normal is counted too
/// but is not capped.
pub fn type_ring_count(tiles: &[Tile], typ: RingType) -> u8 {
	tiles
		.iter()
		.map(|t| {
			(0..t.n_rings.min(MAX_COLOR_RINGS))
				.filter(|&i| t.ring_type[i as usize] == typ)
				.count() as u8
		})
		.fold(0u8, |a, b| a.saturating_add(b))
}

pub fn zag_ring_count(tiles: &[Tile]) -> u8 {
	type_ring_count(tiles, RingType::Zag)
}

pub fn braid_ring_count(tiles: &[Tile]) -> u8 {
	type_ring_count(tiles, RingType::Braid)
}

pub fn bead_ring_count(tiles: &[Tile]) -> u8 {
	type_ring_count(tiles, RingType::Bead)
}

/// Non-normal types capped on the 11-tile bench: zag, braid, and bead.
/// Normal rings are never capped.
pub fn capped_ring_types() -> &'static [RingType] {
	&[RingType::Zag, RingType::Braid, RingType::Bead]
}

pub fn respects_type_cap(tiles: &[Tile]) -> bool {
	capped_overflow(tiles).is_none() && within_ring_cap(tiles) && within_color_cap(tiles)
}

thread_local! {
	/// Live bench caps while [`pick_setup`] / [`pick_from_pool`] run on this
	/// thread (0 = off). Nested guards restore the previous values.
	static BENCH_RING_CAP: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
	static BENCH_COLOR_RING_CAP: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
	static EXTINCTION_OPENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
	static COLOR_CAP_SKIPS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
	static RING_CAP_SKIPS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
	static TYPE_CAP_SKIPS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
	static PICK_FAILURES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
	static COLLECTION_RESAMPLES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
	static COLLECTION_REPAIRS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
	static EXTEND_REPAIRS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn color_cap_active() -> bool {
	BENCH_COLOR_RING_CAP.with(|c| c.get()) > 0
}

fn extinction_opening_active() -> bool {
	EXTINCTION_OPENING.with(|c| c.get())
}

fn extinction_leaf_ok(tiles: &[Tile]) -> bool {
	if !extinction_opening_active() {
		return true;
	}
	crate::extinction::extinction_set_ok(tiles)
}

/// Same completeness check as [`has_legal_prefixed`], including Extinction
/// opening feasibility when the cap guard is installed for that ruleset.
pub fn extinction_prefix_completes(prefix: &[Tile], rest: &[Tile], k: usize) -> bool {
	has_legal_prefixed(prefix, rest, k)
}

/// Total rings stay within the active bench ring cap (always true when off).
pub fn within_ring_cap(tiles: &[Tile]) -> bool {
	let cap = BENCH_RING_CAP.with(|c| c.get());
	cap == 0 || ring_sum(tiles) <= u32::from(cap)
}

/// No color exceeds the active per-color ring cap (always true when off).
/// Emblem cost is ignored: only ring colors count. Duplicate rings on the
/// same tile count individually.
pub fn within_color_cap(tiles: &[Tile]) -> bool {
	let cap = BENCH_COLOR_RING_CAP.with(|c| c.get());
	cap == 0 || color_ring_counts(tiles).iter().all(|&n| n <= u32::from(cap))
}

pub fn ring_sum(tiles: &[Tile]) -> u32 {
	tiles.iter().map(|t| u32::from(t.n_rings)).sum()
}

pub fn color_ring_counts(tiles: &[Tile]) -> [u32; 6] {
	let mut n = [0u32; 6];
	for t in tiles {
		for &c in t.ring_colors() {
			n[c as usize] += 1;
		}
	}
	n
}

pub fn max_color_rings(tiles: &[Tile]) -> u32 {
	color_ring_counts(tiles).into_iter().max().unwrap_or(0)
}

pub fn colors_used(tiles: &[Tile]) -> u32 {
	color_ring_counts(tiles).iter().filter(|&&n| n > 0).count() as u32
}

/// Shannon entropy of the bench's ring-color histogram, in bits.
pub fn color_entropy(tiles: &[Tile]) -> f64 {
	let counts = color_ring_counts(tiles);
	let total = f64::from(counts.iter().sum::<u32>());
	if total <= 0.0 {
		return 0.0;
	}
	counts
		.iter()
		.filter(|&&n| n > 0)
		.map(|&n| {
			let p = f64::from(n) / total;
			-p * p.log2()
		})
		.sum()
}

fn ring_count_shares(tiles: &[Tile]) -> (u32, u32, u32) {
	let mut singles = 0u32;
	let mut doubles = 0u32;
	let mut triples = 0u32;
	for t in tiles {
		match t.n_rings {
			1 => singles += 1,
			2 => doubles += 1,
			_ => triples += 1,
		}
	}
	(singles, doubles, triples)
}

/// Running totals vs active caps, for the draft HUD.
pub fn format_active_caps(tiles: &[Tile]) -> String {
	let mut parts = Vec::new();
	let ring_cap = BENCH_RING_CAP.with(|c| c.get());
	if ring_cap > 0 {
		parts.push(format!("rings {}/{ring_cap}", ring_sum(tiles)));
	}
	let color_cap = BENCH_COLOR_RING_CAP.with(|c| c.get());
	if color_cap > 0 {
		parts.push(format!("max-color {}/{color_cap}", max_color_rings(tiles)));
	}
	parts.join(" ")
}

/// Which active cap `tiles` currently exceeds, for UI errors.
pub fn bench_cap_reason(tiles: &[Tile]) -> String {
	if let Some((typ, n)) = capped_overflow(tiles) {
		return format!("{} {n}/{RING_TYPE_CAP}", typ.name());
	}
	let ring_cap = BENCH_RING_CAP.with(|c| c.get());
	let rings = ring_sum(tiles);
	if ring_cap > 0 && rings > u32::from(ring_cap) {
		return format!("rings {rings}/{ring_cap}");
	}
	let color_cap = BENCH_COLOR_RING_CAP.with(|c| c.get());
	let max_c = max_color_rings(tiles);
	if color_cap > 0 && max_c > u32::from(color_cap) {
		return format!("max-color {max_c}/{color_cap}");
	}
	String::new()
}

/// `prefix` plus the `k` lightest of `rest` fit the active ring cap.
fn ring_cap_completable(prefix: &[Tile], rest: &[Tile], k: usize) -> bool {
	let cap = BENCH_RING_CAP.with(|c| c.get());
	if cap == 0 {
		return true;
	}
	if rest.len() < k {
		return false;
	}
	let mut r: Vec<u32> = rest.iter().map(|t| u32::from(t.n_rings)).collect();
	r.sort_unstable();
	ring_sum(prefix) + r.iter().take(k).sum::<u32>() <= u32::from(cap)
}

/// Sound rejection: if any color overflows even when taking the `k` tiles
/// from `rest` with the fewest rings of that color, no extension exists.
fn color_cap_completable(prefix: &[Tile], rest: &[Tile], k: usize) -> bool {
	let cap = BENCH_COLOR_RING_CAP.with(|c| c.get());
	if cap == 0 {
		return true;
	}
	let pref = color_ring_counts(prefix);
	if pref.iter().any(|&n| n > u32::from(cap)) {
		return false;
	}
	if rest.len() < k {
		return false;
	}
	for ci in 0..TileColor::ALL.len() {
		let mut adds: Vec<u32> = rest
			.iter()
			.map(|t| t.ring_colors().iter().filter(|&&c| c as usize == ci).count() as u32)
			.collect();
		adds.sort_unstable();
		if pref[ci] + adds.iter().take(k).sum::<u32>() > u32::from(cap) {
			return false;
		}
	}
	true
}

fn note_cap_skip(tiles: &[Tile]) {
	if !within_color_cap(tiles) {
		COLOR_CAP_SKIPS.with(|c| c.set(c.get().saturating_add(1)));
	}
	if !within_ring_cap(tiles) {
		RING_CAP_SKIPS.with(|c| c.set(c.get().saturating_add(1)));
	}
	if capped_overflow(tiles).is_some() {
		TYPE_CAP_SKIPS.with(|c| c.set(c.get().saturating_add(1)));
	}
}

fn note_pick_failure() {
	PICK_FAILURES.with(|c| c.set(c.get().saturating_add(1)));
}

/// Nested: restores the previous caps on drop.
pub struct BenchCapGuard {
	prev_ring: u8,
	prev_color: u8,
	prev_extinction: bool,
}

impl BenchCapGuard {
	pub fn install(rules: &RuleSet) -> Self {
		let prev_ring = BENCH_RING_CAP.with(|c| {
			let p = c.get();
			c.set(rules.bench_ring_cap);
			p
		});
		let prev_color = BENCH_COLOR_RING_CAP.with(|c| {
			let p = c.get();
			c.set(rules.bench_color_ring_cap);
			p
		});
		let prev_extinction = EXTINCTION_OPENING.with(|c| {
			let p = c.get();
			c.set(rules.is_extinction());
			p
		});
		Self { prev_ring, prev_color, prev_extinction }
	}
}

impl Drop for BenchCapGuard {
	fn drop(&mut self) {
		BENCH_RING_CAP.with(|c| c.set(self.prev_ring));
		BENCH_COLOR_RING_CAP.with(|c| c.set(self.prev_color));
		EXTINCTION_OPENING.with(|c| c.set(self.prev_extinction));
	}
}

/// Run `f` with `rules`' bench caps installed on this thread.
pub fn with_bench_caps<R>(rules: &RuleSet, f: impl FnOnce() -> R) -> R {
	let _g = BenchCapGuard::install(rules);
	f()
}

fn snapshot_counters() -> (u32, u32, u32, u32, u32, u32, u32) {
	(
		PICK_FAILURES.with(|c| c.get()),
		COLLECTION_RESAMPLES.with(|c| c.get()),
		COLLECTION_REPAIRS.with(|c| c.get()),
		EXTEND_REPAIRS.with(|c| c.get()),
		COLOR_CAP_SKIPS.with(|c| c.get()),
		RING_CAP_SKIPS.with(|c| c.get()),
		TYPE_CAP_SKIPS.with(|c| c.get()),
	)
}

fn reset_draft_counters() {
	PICK_FAILURES.with(|c| c.set(0));
	COLLECTION_RESAMPLES.with(|c| c.set(0));
	COLLECTION_REPAIRS.with(|c| c.set(0));
	EXTEND_REPAIRS.with(|c| c.set(0));
	COLOR_CAP_SKIPS.with(|c| c.set(0));
	RING_CAP_SKIPS.with(|c| c.set(0));
	TYPE_CAP_SKIPS.with(|c| c.set(0));
}

fn bench_stats(tiles: &[Tile], rules: &RuleSet) -> BenchDraftStats {
	let (singles, doubles, triples) = ring_count_shares(tiles);
	let zag = zag_ring_count(tiles);
	let braid = braid_ring_count(tiles);
	let bead = bead_ring_count(tiles);
	let rings = ring_sum(tiles);
	let max_c = max_color_rings(tiles);
	let entropy = color_entropy(tiles);
	BenchDraftStats {
		ring_sum: rings,
		max_color_rings: max_c,
		colors_used: colors_used(tiles),
		color_entropy_mbit: (entropy * 1000.0).round() as u32,
		singles,
		doubles,
		triples,
		zag_rings: zag,
		braid_rings: braid,
		bead_rings: bead,
		color_tight: rules.bench_color_ring_cap > 0
			&& max_c == u32::from(rules.bench_color_ring_cap),
		ring_tight: rules.bench_ring_cap > 0 && rings == u32::from(rules.bench_ring_cap),
		zag_tight: zag == RING_TYPE_CAP,
		braid_tight: braid == RING_TYPE_CAP,
		bead_tight: bead == RING_TYPE_CAP,
	}
}

fn collect_diagnostics(rec: &SetupRecord, rules: &RuleSet) -> DraftDiagnostics {
	let (
		pick_failures,
		collection_resamples,
		collection_repairs,
		extend_repairs,
		color_cap_skips,
		ring_cap_skips,
		type_cap_skips,
	) = snapshot_counters();
	DraftDiagnostics {
		pick_failures,
		collection_resamples,
		collection_repairs,
		extend_repairs,
		color_cap_skips,
		ring_cap_skips,
		type_cap_skips,
		p1: bench_stats(&rec.bench(Player::One), rules),
		p2: bench_stats(&rec.bench(Player::Two), rules),
	}
}

fn violation_score(tiles: &[Tile]) -> u32 {
	let mut s = 0u32;
	for &typ in capped_ring_types() {
		let n = u32::from(type_ring_count(tiles, typ));
		let cap = u32::from(RING_TYPE_CAP);
		if n > cap {
			s += (n - cap) * 100;
		}
	}
	let ring_cap = u32::from(BENCH_RING_CAP.with(|c| c.get()));
	let rings = ring_sum(tiles);
	if ring_cap > 0 && rings > ring_cap {
		s += rings - ring_cap;
	}
	let color_cap = u32::from(BENCH_COLOR_RING_CAP.with(|c| c.get()));
	if color_cap > 0 {
		for n in color_ring_counts(tiles) {
			if n > color_cap {
				s += n - color_cap;
			}
		}
	}
	s
}

/// Last-resort repair when the color cap is off: swap the heaviest bench
/// tile for the lightest reserve until the bench fits `cap`. Legacy
/// capture-e path; may touch the 7-pick.
fn enforce_ring_cap(deck: &[Tile], pick7: &mut [Tile], extend: &mut [Tile], cap: u8) {
	if cap == 0 {
		return;
	}
	for _ in 0..32 {
		let total = ring_sum(pick7) + ring_sum(extend);
		if total <= u32::from(cap) {
			return;
		}
		let used: Vec<u32> = pick7.iter().chain(extend.iter()).map(|t| t.id).collect();
		let Some(light) = deck
			.iter()
			.copied()
			.filter(|t| !used.contains(&t.id))
			.min_by_key(|t| (t.n_rings, t.id))
		else {
			return;
		};
		let heavy = pick7
			.iter_mut()
			.chain(extend.iter_mut())
			.max_by_key(|t| (t.n_rings, std::cmp::Reverse(t.id)));
		match heavy {
			Some(h) if h.n_rings > light.n_rings => *h = light,
			_ => return,
		}
	}
}

/// Repair the +4 only. Never swaps a revealed 7-pick.
fn repair_extend_only(deck: &[Tile], pick7: &[Tile], extend: &mut [Tile]) -> u32 {
	let mut repairs = 0u32;
	for _ in 0..48 {
		let mut all: Vec<Tile> = pick7.iter().chain(extend.iter()).copied().collect();
		if respects_type_cap(&all) {
			return repairs;
		}
		if extend.is_empty() {
			return repairs;
		}
		let used: Vec<u32> = all.iter().map(|t| t.id).collect();
		let unused: Vec<Tile> = deck.iter().copied().filter(|t| !used.contains(&t.id)).collect();
		if unused.is_empty() {
			return repairs;
		}
		let cur = violation_score(&all);
		let offset = pick7.len();
		let mut best: Option<(usize, Tile, u32)> = None;
		for i in 0..extend.len() {
			for &cand in &unused {
				let old = all[offset + i];
				all[offset + i] = cand;
				let v = violation_score(&all);
				all[offset + i] = old;
				if v < cur && best.is_none_or(|(_, _, bv)| v < bv) {
					best = Some((i, cand, v));
				}
			}
		}
		let Some((i, cand, _)) = best else {
			return repairs;
		};
		extend[i] = cand;
		repairs += 1;
	}
	repairs
}

/// First capped type that exceeds [`RING_TYPE_CAP`], if any.
pub fn capped_overflow(tiles: &[Tile]) -> Option<(RingType, u8)> {
	for &typ in capped_ring_types() {
		let n = type_ring_count(tiles, typ);
		if n > RING_TYPE_CAP {
			return Some((typ, n));
		}
	}
	None
}

pub fn would_respect_cap(current: &[Tile], extra: Tile) -> bool {
	let mut v = Vec::with_capacity(current.len() + 1);
	v.extend_from_slice(current);
	v.push(extra);
	respects_type_cap(&v)
}

/// True if some `k`-subset of `tiles` stays under the per-type cap.
pub fn has_legal_subset(tiles: &[Tile], k: usize) -> bool {
	find_legal_subset(tiles, k).is_some()
}

/// Indices of a `k`-subset under the cap, preferring fewer special rings.
pub fn find_legal_subset(tiles: &[Tile], k: usize) -> Option<Vec<usize>> {
	let n = tiles.len();
	if k == 0 {
		return Some(Vec::new());
	}
	if k > n {
		return None;
	}
	if k == n {
		return respects_type_cap(tiles).then(|| (0..n).collect());
	}
	if color_cap_active() {
		return find_legal_extension(&[], tiles, k);
	}
	let cap = RING_TYPE_CAP as usize;
	let cap1 = cap + 1;
	let mut parent: Vec<Option<(usize, usize, usize, usize, usize)>> =
		vec![None; (n + 1) * (k + 1) * cap1 * cap1 * cap1];
	let idx = |i: usize, taken: usize, z: usize, b: usize, e: usize| {
		((((i * (k + 1) + taken) * cap1 + z) * cap1 + b) * cap1) + e
	};
	let mut reach = vec![false; parent.len()];
	reach[idx(0, 0, 0, 0, 0)] = true;
	for i in 0..n {
		let z_add = tiles[i].zag_ring_count() as usize;
		let b_add = tiles[i].braid_ring_count() as usize;
		let e_add = tiles[i].bead_ring_count() as usize;
		for taken in (0..=k.min(i)).rev() {
			for z in 0..=cap {
				for b in 0..=cap {
					for e in 0..=cap {
						if !reach[idx(i, taken, z, b, e)] {
							continue;
						}
						let skip = idx(i + 1, taken, z, b, e);
						if !reach[skip] {
							reach[skip] = true;
							parent[skip] = Some((i, taken, z, b, e));
						}
						if taken < k && z + z_add <= cap && b + b_add <= cap && e + e_add <= cap {
							let take = idx(i + 1, taken + 1, z + z_add, b + b_add, e + e_add);
							if !reach[take] {
								reach[take] = true;
								parent[take] = Some((i, taken, z, b, e));
							}
						}
					}
				}
			}
		}
	}
	let mut end = None;
	'find: for z in 0..=cap {
		for b in 0..=cap {
			for e in 0..=cap {
				if reach[idx(n, k, z, b, e)] {
					end = Some((k, z, b, e));
					break 'find;
				}
			}
		}
	}
	let (mut taken, mut z, mut b, mut e) = end?;
	let mut i = n;
	let mut out = Vec::with_capacity(k);
	while i > 0 {
		let Some((pi, pt, pz, pb, pe)) = parent[idx(i, taken, z, b, e)] else {
			break;
		};
		if pt < taken {
			out.push(pi);
		}
		i -= 1;
		taken = pt;
		z = pz;
		b = pb;
		e = pe;
	}
	out.reverse();
	(out.len() == k).then_some(out)
}

/// Sample a viable `size`-tile collection from the ring/color/zag/braid/bead process.
pub fn generate_collection(
	owner: Player,
	size: usize,
	rules: &RuleSet,
	next_id: &mut u32,
	rng: &mut impl Rng,
) -> Vec<Tile> {
	generate_archetype_collection(owner, size, rules, DeckArchetype::Mixed, next_id, rng)
}

/// Sample a collection biased toward `archetype`, then pick as usual.
pub fn generate_archetype_collection(
	owner: Player,
	size: usize,
	base: &RuleSet,
	archetype: DeckArchetype,
	next_id: &mut u32,
	rng: &mut impl Rng,
) -> Vec<Tile> {
	let mut rules = archetype.sampling_rules(base);
	if base.bench_color_ring_cap > 0 {
		// Diagonal color-drift (default 160) collapses a 27-tile collection
		// onto one color, so a max-5-per-color 11-bench cannot exist.
		rules.color_drift = color_drift_zero();
	}
	let size = size.clamp(1, DECK_SIZE_MAX);
	let (_, target) = pick_plan(size);
	let want = BENCH_SIZE.min(size).max(target);
	let _caps = BenchCapGuard::install(base);
	let mut best: Option<Vec<Tile>> = None;
	let mut best_score = -1i32;
	for attempt in 0..128 {
		if attempt > 0 {
			COLLECTION_RESAMPLES.with(|c| c.set(c.get().saturating_add(1)));
		}
		let mut deck = Vec::with_capacity(size);
		let mut color_w = base_color_weights();
		for _ in 0..size {
			deck.push(sample_tile_from_rules_with_colors(
				owner,
				&rules,
				next_id,
				rng,
				&mut color_w,
			));
		}
		if !collection_fits_caps(&deck, want) {
			continue;
		}
		if archetype.meets_quota(&deck) {
			return deck;
		}
		let score = i32::from(braid_ring_count(&deck)) + i32::from(bead_ring_count(&deck));
		if score > best_score {
			best_score = score;
			best = Some(deck);
		}
	}
	COLLECTION_REPAIRS.with(|c| c.set(c.get().saturating_add(1)));
	best.unwrap_or_else(|| repair_collection(owner, size, &rules, next_id, rng, want))
}

fn collection_fits_caps(deck: &[Tile], want: usize) -> bool {
	has_legal_subset(deck, want)
		&& color_cap_completable(&[], deck, want)
		&& ring_cap_completable(&[], deck, want)
}

fn repair_collection(
	owner: Player,
	size: usize,
	rules: &RuleSet,
	next_id: &mut u32,
	rng: &mut impl Rng,
	want: usize,
) -> Vec<Tile> {
	for _ in 0..64 {
		let mut deck = Vec::with_capacity(size);
		let mut color_w = base_color_weights();
		for _ in 0..size {
			deck.push(sample_tile_from_rules_with_colors(owner, rules, next_id, rng, &mut color_w));
		}
		if collection_fits_caps(&deck, want) {
			return deck;
		}
	}
	let mut deck = Vec::with_capacity(size);
	let mut color_w = base_color_weights();
	for _ in 0..size {
		deck.push(sample_tile_from_rules_with_colors(owner, rules, next_id, rng, &mut color_w));
	}
	let mut guard = 0u32;
	while !collection_fits_caps(&deck, want) && guard < 64 {
		guard += 1;
		let Some(i) = deck
			.iter()
			.enumerate()
			.max_by_key(|(_, t)| {
				let color_load = if color_cap_active() {
					t.ring_colors()
						.iter()
						.map(|c| {
							deck.iter().flat_map(|u| u.ring_colors()).filter(|x| *x == c).count()
						})
						.max()
						.unwrap_or(0)
				} else {
					0
				};
				(color_load, t.zag_ring_count() + t.braid_ring_count() + t.bead_ring_count(), t.id)
			})
			.map(|(i, _)| i)
		else {
			break;
		};
		let mut changed = false;
		for slot in deck[i].ring_type.iter_mut() {
			if !slot.is_normal() {
				*slot = RingType::Normal;
				changed = true;
				break;
			}
		}
		if !changed && color_cap_active() {
			// Recolor the heaviest color on this tile to a rarer one. Never drop the tile.
			let hist = color_ring_counts(&deck);
			let n = deck[i].n_rings.clamp(1, MAX_COLOR_RINGS) as usize;
			if let Some(slot) = (0..n).max_by_key(|&s| hist[deck[i].rings[s] as usize]) {
				let rarest =
					(0..TileColor::ALL.len()).min_by_key(|&ci| (hist[ci], ci)).unwrap_or(0);
				deck[i].rings[slot] = TileColor::ALL[rarest];
			}
		}
	}
	deck
}

fn mirror_tile(src: Tile, owner: Player, next_id: &mut u32) -> Tile {
	let id = *next_id;
	*next_id += 1;
	Tile { id, owner, ..src }
}

/// Apply `--deck-noise`: independently resample that many percent of tiles.
pub fn apply_deck_noise(
	base: &[Tile],
	owner: Player,
	noise: u8,
	rules: &RuleSet,
	next_id: &mut u32,
	rng: &mut impl Rng,
) -> Vec<Tile> {
	let noise = noise.min(100);
	if noise == 0 {
		return base.iter().copied().map(|t| mirror_tile(t, owner, next_id)).collect();
	}
	let mut out = Vec::with_capacity(base.len());
	for &src in base {
		if rng.gen_range(0..100u8) < noise {
			out.push(sample_tile_from_rules(owner, rules, next_id, rng));
		} else {
			out.push(mirror_tile(src, owner, next_id));
		}
	}
	let want = BENCH_SIZE.min(out.len());
	if !has_legal_subset(&out, want) {
		if let Some(idx) = find_legal_subset(base, want) {
			for i in idx {
				if i < out.len() {
					out[i] = mirror_tile(base[i], owner, next_id);
				}
			}
		}
	}
	out
}

pub fn generate_both_collections(
	rules: &RuleSet,
	setup: &SetupConfig,
	game_seed: u64,
	next_id: &mut u32,
) -> [Vec<Tile>; 2] {
	let _caps = BenchCapGuard::install(rules);
	let size = (rules.deck_size as usize).clamp(1, DECK_SIZE_MAX);
	let mut rng = StdRng::seed_from_u64(setup.deck_seed(game_seed) ^ 0xDEC0);
	let p1 =
		generate_archetype_collection(Player::One, size, rules, setup.p1_deck, next_id, &mut rng);
	let same_arch = setup.p1_deck == setup.p2_deck;
	let p2 = if rules.identical_bags && same_arch {
		let sample = setup.p2_deck.sampling_rules(rules);
		let mut p2 =
			apply_deck_noise(&p1, Player::Two, setup.deck_noise, &sample, next_id, &mut rng);
		if rules.mirror_palette {
			for t in p2.iter_mut() {
				let n = t.n_rings.clamp(1, MAX_COLOR_RINGS) as usize;
				for c in t.rings.iter_mut().take(n) {
					*c = crate::game::permute_palette(*c);
				}
			}
		}
		p2
	} else {
		generate_archetype_collection(Player::Two, size, rules, setup.p2_deck, next_id, &mut rng)
	};
	[p1, p2]
}

fn kind_key(t: Tile) -> (u8, u8, [u8; 3], [u8; 3], u8, u8) {
	t.collection_kind()
}

fn tile_score(tile: Tile) -> i32 {
	let mut s = 24 * i32::from(tile.weight) + 8 * i32::from(tile.dots);
	s += 6 * i32::from(tile.normal_ring_count());
	s += 4 * i32::from(tile.zag_ring_count());
	s += 5 * i32::from(tile.braid_ring_count());
	s += 6 * i32::from(tile.bead_ring_count());
	s += 9 * i32::from(tile.emblem.cost());
	if tile.emblem.is_crescent() {
		s += 4;
	}
	if tile.emblem.is_two_zag_zs() {
		s += 4;
	}
	if tile.emblem.is_blocker() {
		s += 4;
	}
	if tile.emblem.is_rosette() {
		// Cost is −1 (−9 here). Offset so stuffed collectors still draft
		// them at the same net +13 as Crescent/Zs/Blocker.
		s += 22;
	}
	for &c in tile.ring_colors() {
		s += match c as u8 {
			5 => 18,
			3 | 4 => 8,
			_ => 2,
		};
	}
	s
}

fn set_score(tiles: &[Tile], opponent: &[Tile], braid_scoring: BraidScoring) -> i32 {
	let mut s: i32 = tiles.iter().map(|t| tile_score(*t)).sum();
	let mut colors = [false; 6];
	let mut dots = [false; 4];
	for t in tiles {
		dots[t.dots.clamp(1, 3) as usize] = true;
		for &c in t.ring_colors() {
			colors[c as usize] = true;
		}
	}
	s += 18 * colors.iter().filter(|c| **c).count() as i32;
	s += 10 * dots.iter().skip(1).filter(|d| **d).count() as i32;
	let zag = i32::from(zag_ring_count(tiles));
	let braid = i32::from(braid_ring_count(tiles));
	let bead = i32::from(bead_ring_count(tiles));
	let cap = i32::from(RING_TYPE_CAP);
	s += 8 * (cap - zag).max(0);
	s += 8 * (cap - braid).max(0);
	s += 8 * (cap - bead).max(0);
	let n = tiles.len() as i32;
	if n > 0 {
		let dots = tiles.iter().filter(|t| t.capture.is_dot()).count() as i32;
		let pct = dots * 100 / n;
		// Slightly triangle-heavy keeps spawn tokens flowing; all-dot starves ADD.
		s -= (pct - 45).abs() * 3;
		if dots == n {
			s -= 90;
		}
		if dots == 0 {
			s -= 50;
		}
	}
	if !opponent.is_empty() {
		for &mine in tiles {
			for &opp in opponent {
				s += 12 * mine.zag_hits_on(opp);
				s += 10 * opp.zag_hits_on(mine);
				s += 11 * i32::from(mine.bead_unmatched_on(opp));
				s += 9 * i32::from(opp.bead_unmatched_on(mine));
				if mine.bead_matched_on(opp) > 0 || opp.bead_matched_on(mine) > 0 {
					s += 5;
				}
				if mine.shares_normal(opp) {
					s += 6;
				}
				if mine.braid_fulfilled_by_with(opp, braid_scoring).is_some()
					|| opp.braid_fulfilled_by_with(mine, braid_scoring).is_some()
				{
					s += 14;
				}
				if !mine.shares_color(opp) {
					s += 3;
				}
			}
		}
	}
	s
}

fn combo_tiles(pool: &[Tile], idx: &[usize]) -> Vec<Tile> {
	idx.iter().map(|&i| pool[i]).collect()
}

fn work_nodes(limit: SearchLimit) -> u64 {
	match limit {
		SearchLimit::Work { nodes, .. } => nodes.max(1),
		SearchLimit::Time(d) => ((d.as_millis() as u64) / 4).clamp(32, 8_000),
	}
}

fn work_iters(limit: SearchLimit) -> u32 {
	match limit {
		SearchLimit::Work { iters, .. } => iters.max(1),
		SearchLimit::Time(d) => ((d.as_millis() as u32) / 80).clamp(2, 24),
	}
}

fn greedy_indices(
	pool: &[Tile],
	k: usize,
	prefix: &[Tile],
	need_extend: usize,
) -> Option<Vec<usize>> {
	if k == 0 {
		return Some(Vec::new());
	}
	let mut order: Vec<usize> = (0..pool.len()).collect();
	order.sort_by(|a, b| {
		tile_score(pool[*b])
			.cmp(&tile_score(pool[*a]))
			.then_with(|| kind_key(pool[*a]).cmp(&kind_key(pool[*b])))
			.then_with(|| a.cmp(b))
	});
	let mut chosen = Vec::new();
	for &i in &order {
		if chosen.len() >= k {
			break;
		}
		let mut trial = prefix.to_vec();
		trial.extend(combo_tiles(pool, &chosen));
		trial.push(pool[i]);
		if !respects_type_cap(&trial) {
			note_cap_skip(&trial);
			continue;
		}
		let mut rest: Vec<Tile> = Vec::new();
		for (j, t) in pool.iter().enumerate() {
			if j == i || chosen.contains(&j) {
				continue;
			}
			rest.push(*t);
		}
		if need_extend > 0 && !has_legal_prefixed(&trial, &rest, need_extend) {
			continue;
		}
		if need_extend == 0 && !extinction_leaf_ok(&trial) {
			continue;
		}
		chosen.push(i);
	}
	(chosen.len() == k).then_some(chosen)
}

/// True if some `k`-subset of `rest` can be added to `prefix` without
/// violating any active draft cap. Public so interactive draft and the
/// search picker share the same completeness check.
pub fn has_legal_prefixed(prefix: &[Tile], rest: &[Tile], k: usize) -> bool {
	if !ring_cap_completable(prefix, rest, k) || !color_cap_completable(prefix, rest, k) {
		return false;
	}
	if k == 0 {
		return respects_type_cap(prefix) && extinction_leaf_ok(prefix);
	}
	if k > rest.len() {
		let mut all = prefix.to_vec();
		all.extend_from_slice(rest);
		return respects_type_cap(&all) && extinction_leaf_ok(&all);
	}
	if color_cap_active() || extinction_opening_active() {
		return find_legal_extension(prefix, rest, k).is_some();
	}
	has_legal_prefixed_type_dp(prefix, rest, k)
}

fn has_legal_prefixed_type_dp(prefix: &[Tile], rest: &[Tile], k: usize) -> bool {
	let cap = RING_TYPE_CAP as usize;
	let pz = zag_ring_count(prefix) as usize;
	let pb = braid_ring_count(prefix) as usize;
	let pe = bead_ring_count(prefix) as usize;
	if pz > cap || pb > cap || pe > cap {
		return false;
	}
	let n = rest.len();
	let cap1 = cap + 1;
	let mut reach = vec![false; (k + 1) * cap1 * cap1 * cap1];
	let idx =
		|taken: usize, z: usize, b: usize, e: usize| ((taken * cap1 + z) * cap1 + b) * cap1 + e;
	reach[idx(0, pz, pb, pe)] = true;
	for tile in rest {
		let za = tile.zag_ring_count() as usize;
		let ba = tile.braid_ring_count() as usize;
		let ea = tile.bead_ring_count() as usize;
		for taken in (0..k).rev() {
			for z in 0..=cap {
				for b in 0..=cap {
					for e in 0..=cap {
						if !reach[idx(taken, z, b, e)] {
							continue;
						}
						if z + za <= cap && b + ba <= cap && e + ea <= cap {
							reach[idx(taken + 1, z + za, b + ba, e + ea)] = true;
						}
					}
				}
			}
		}
	}
	for z in 0..=cap {
		for b in 0..=cap {
			for e in 0..=cap {
				if reach[idx(k.min(n), z, b, e)] {
					return true;
				}
			}
		}
	}
	false
}

/// Exact `k`-subset of `rest` that keeps `prefix` plus those tiles under
/// every active cap. Used when the color cap is on, because the per-color
/// necessary check is not sufficient (min-green tiles may be max-blue).
fn find_legal_extension(prefix: &[Tile], rest: &[Tile], k: usize) -> Option<Vec<usize>> {
	if k == 0 {
		return (respects_type_cap(prefix) && extinction_leaf_ok(prefix)).then_some(Vec::new());
	}
	let mut chosen = Vec::with_capacity(k);
	if dfs_extension(prefix, rest, k, 0, &mut chosen) {
		Some(chosen)
	} else {
		None
	}
}

fn dfs_extension(
	prefix: &[Tile],
	rest: &[Tile],
	k: usize,
	start: usize,
	chosen: &mut Vec<usize>,
) -> bool {
	let mut trial = prefix.to_vec();
	trial.extend(chosen.iter().map(|&i| rest[i]));
	if chosen.len() == k {
		return respects_type_cap(&trial) && extinction_leaf_ok(&trial);
	}
	let need = k - chosen.len();
	if rest.len().saturating_sub(start) < need {
		return false;
	}
	let leftover: Vec<Tile> = rest[start..].to_vec();
	if !ring_cap_completable(&trial, &leftover, need)
		|| !color_cap_completable(&trial, &leftover, need)
	{
		return false;
	}
	for i in start..rest.len() {
		if rest.len() - i < need {
			break;
		}
		trial.push(rest[i]);
		// Every cap is a running maximum: overflow on a partial is fatal.
		let legal_partial = capped_overflow(&trial).is_none()
			&& within_color_cap(&trial)
			&& within_ring_cap(&trial);
		if legal_partial {
			chosen.push(i);
			if dfs_extension(prefix, rest, k, i + 1, chosen) {
				return true;
			}
			chosen.pop();
		}
		trial.pop();
	}
	false
}

fn enumerate_limit(n: usize, k: usize) -> u64 {
	if k > n {
		return 0;
	}
	let k = k.min(n - k);
	let mut c = 1u64;
	for i in 0..k {
		c = c.saturating_mul((n - i) as u64) / (i as u64 + 1);
	}
	c
}

fn for_each_combination(n: usize, k: usize, mut f: impl FnMut(&[usize]) -> bool) {
	if k == 0 {
		let _ = f(&[]);
		return;
	}
	if k > n {
		return;
	}
	let mut idx: Vec<usize> = (0..k).collect();
	loop {
		if !f(&idx) {
			return;
		}
		let mut i = k;
		while i > 0 {
			i -= 1;
			if idx[i] != i + n - k {
				idx[i] += 1;
				for j in i + 1..k {
					idx[j] = idx[j - 1] + 1;
				}
				break;
			}
			if i == 0 {
				return;
			}
		}
	}
}

fn best_enumerated(
	pool: &[Tile],
	k: usize,
	prefix: &[Tile],
	opponent: &[Tile],
	need_extend: usize,
	max_combos: u64,
	braid_scoring: BraidScoring,
) -> Option<Vec<usize>> {
	let n = pool.len();
	if enumerate_limit(n, k) > max_combos {
		return None;
	}
	let mut best: Option<(i32, Vec<usize>)> = None;
	for_each_combination(n, k, |idx| {
		let mut trial = prefix.to_vec();
		trial.extend(combo_tiles(pool, idx));
		if !respects_type_cap(&trial) {
			return true;
		}
		if need_extend == 0 && !extinction_leaf_ok(&trial) {
			return true;
		}
		if need_extend > 0 {
			let chosen: Vec<usize> = idx.to_vec();
			let rest: Vec<Tile> = pool
				.iter()
				.enumerate()
				.filter(|(j, _)| !chosen.contains(j))
				.map(|(_, t)| *t)
				.collect();
			if !has_legal_prefixed(&trial, &rest, need_extend) {
				return true;
			}
		}
		let score = set_score(&trial, opponent, braid_scoring);
		let cand = idx.to_vec();
		match &best {
			None => best = Some((score, cand)),
			Some((s, prev)) if score > *s || (score == *s && cand < *prev) => {
				best = Some((score, cand));
			}
			_ => {}
		}
		true
	});
	best.map(|(_, idx)| idx)
}

fn hill_climb(
	pool: &[Tile],
	start: Vec<usize>,
	k: usize,
	prefix: &[Tile],
	opponent: &[Tile],
	need_extend: usize,
	nodes: u64,
	braid_scoring: BraidScoring,
) -> Vec<usize> {
	let n = pool.len();
	let mut best = start;
	best.sort_unstable();
	let score_of = |idx: &[usize]| {
		let mut trial = prefix.to_vec();
		trial.extend(combo_tiles(pool, idx));
		set_score(&trial, opponent, braid_scoring)
	};
	let legal = |idx: &[usize]| {
		let mut trial = prefix.to_vec();
		trial.extend(combo_tiles(pool, idx));
		if !respects_type_cap(&trial) {
			return false;
		}
		if need_extend == 0 {
			return extinction_leaf_ok(&trial);
		}
		let rest: Vec<Tile> = pool
			.iter()
			.enumerate()
			.filter(|(j, _)| !idx.contains(j))
			.map(|(_, t)| *t)
			.collect();
		has_legal_prefixed(&trial, &rest, need_extend)
	};
	let mut best_score = score_of(&best);
	let mut steps = 0u64;
	loop {
		let mut improved = false;
		for s in 0..k {
			for cand in 0..n {
				if steps >= nodes {
					return best;
				}
				if best.contains(&cand) {
					continue;
				}
				steps += 1;
				let mut trial = best.clone();
				trial[s] = cand;
				trial.sort_unstable();
				if !legal(&trial) {
					continue;
				}
				let sc = score_of(&trial);
				if sc > best_score || (sc == best_score && trial < best) {
					best = trial;
					best_score = sc;
					improved = true;
				}
			}
		}
		if !improved {
			break;
		}
	}
	best
}

fn pick_indices(
	pool: &[Tile],
	k: usize,
	prefix: &[Tile],
	opponent: &[Tile],
	need_extend: usize,
	strategy: PickStrategy,
	limit: SearchLimit,
	braid_scoring: BraidScoring,
) -> Vec<usize> {
	if k == 0 || pool.is_empty() {
		return Vec::new();
	}
	let k = k.min(pool.len());
	let nodes = work_nodes(limit);
	if let Some(idx) =
		best_enumerated(pool, k, prefix, opponent, need_extend, nodes.max(8_000), braid_scoring)
	{
		return idx;
	}
	let greedy = greedy_indices(pool, k, prefix, need_extend).or_else(|| {
		if need_extend == 0 {
			find_legal_subset(pool, k)
		} else {
			find_legal_subset(pool, k + need_extend).map(|idx| idx[..k].to_vec())
		}
	});
	let greedy = match greedy {
		Some(idx) => idx,
		None if color_cap_active() => {
			note_pick_failure();
			return Vec::new();
		}
		None => (0..k).collect(),
	};
	if strategy == PickStrategy::Greedy {
		return greedy;
	}
	hill_climb(pool, greedy, k, prefix, opponent, need_extend, nodes, braid_scoring)
}

fn rollout_bonus(
	own: &[Tile],
	opp: &[Tile],
	me: Player,
	rules: RuleSet,
	seed: u64,
	iters: u32,
	config: SearchConfig,
) -> i32 {
	if iters == 0 {
		return 0;
	}
	let mut sum = 0i32;
	let _ = me;
	for i in 0..iters {
		let mut game = Game::empty(rules);
		let mut mine = own.to_vec();
		let mut theirs = opp.to_vec();
		for t in mine.iter_mut() {
			t.owner = Player::One;
		}
		for t in theirs.iter_mut() {
			t.owner = Player::Two;
		}
		game.set_bench(Player::One, mine);
		game.set_bench(Player::Two, theirs);
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(seed ^ (u64::from(i) + 1).wrapping_mul(0x9E37));
		for _ in 0..4 {
			if game.status().is_over() {
				break;
			}
			let legal = game.legal_actions();
			if legal.is_empty() {
				break;
			}
			let action = legal[rng.gen_range(0..legal.len())];
			if game.apply(action).is_err() {
				break;
			}
		}
		sum += evaluate_with(&game, Player::One, 0, config);
	}
	sum / (iters.max(1) as i32)
}

/// Pick `k` tiles from `pool` as `player`, given already-committed `prefix`
/// (empty on the 7-pick; the revealed 7 on the extension) and the opponent's
/// revealed 7 (`opponent`, empty during the simultaneous 7-pick).
pub fn pick_from_pool(
	pool: &[Tile],
	k: usize,
	prefix: &[Tile],
	opponent: &[Tile],
	need_extend: usize,
	player: Player,
	rules: &RuleSet,
	strategy: PickStrategy,
	limit: SearchLimit,
	seed: u64,
	config: SearchConfig,
) -> Vec<Tile> {
	let _caps = BenchCapGuard::install(rules);
	let braid_scoring = rules.braid_scoring;
	let mut idx =
		pick_indices(pool, k, prefix, opponent, need_extend, strategy, limit, braid_scoring);
	if strategy == PickStrategy::Search && k > 0 && !idx.is_empty() {
		let iters = work_iters(limit);
		let mut best = idx.clone();
		let mut best_s = {
			let mut trial = prefix.to_vec();
			trial.extend(combo_tiles(pool, &best));
			set_score(&trial, opponent, braid_scoring)
				+ rollout_bonus(&trial, opponent, player, *rules, seed, iters, config)
		};
		let n = pool.len();
		let k = idx.len();
		let mut steps = 0u64;
		let cap_steps = work_nodes(limit).min(256);
		for s in 0..k {
			for cand in 0..n {
				if steps >= cap_steps {
					break;
				}
				if best.contains(&cand) {
					continue;
				}
				steps += 1;
				let mut trial_idx = best.clone();
				trial_idx[s] = cand;
				trial_idx.sort_unstable();
				let mut trial = prefix.to_vec();
				trial.extend(combo_tiles(pool, &trial_idx));
				if !respects_type_cap(&trial) {
					continue;
				}
				if need_extend == 0 && !extinction_leaf_ok(&trial) {
					continue;
				}
				if need_extend > 0 {
					let rest: Vec<Tile> = pool
						.iter()
						.enumerate()
						.filter(|(j, _)| !trial_idx.contains(j))
						.map(|(_, t)| *t)
						.collect();
					if !has_legal_prefixed(&trial, &rest, need_extend) {
						continue;
					}
				}
				let sc = set_score(&trial, opponent, braid_scoring)
					+ rollout_bonus(
						&trial,
						opponent,
						player,
						*rules,
						seed ^ cand as u64,
						iters,
						config,
					);
				if sc > best_s || (sc == best_s && trial_idx < best) {
					best = trial_idx;
					best_s = sc;
				}
			}
		}
		idx = best;
	}
	combo_tiles(pool, &idx)
}

fn empty_setup_record(
	decks: [Vec<Tile>; 2],
	pick7: [Vec<Tile>; 2],
	extend: [Vec<Tile>; 2],
	setup: &SetupConfig,
	seed: u64,
) -> SetupRecord {
	SetupRecord {
		decks,
		pick7,
		extend,
		strategy: setup.pick,
		deck_seed: seed,
		deck_noise: setup.deck_noise,
		p1_deck: setup.p1_deck,
		p2_deck: setup.p2_deck,
		diagnostics: DraftDiagnostics::default(),
	}
}

/// Simultaneous 7-picks (no opponent knowledge), then +4 with the revealed 7s.
pub fn pick_setup(decks: &[Vec<Tile>; 2], rules: &RuleSet, setup: &SetupConfig) -> SetupRecord {
	reset_draft_counters();
	let _caps = BenchCapGuard::install(rules);
	let mut rec = pick_setup_inner(decks, rules, setup);
	if color_cap_active() {
		for p in 0..2 {
			let n = repair_extend_only(&decks[p], &rec.pick7[p], &mut rec.extend[p]);
			EXTEND_REPAIRS.with(|c| c.set(c.get().saturating_add(n)));
		}
	} else {
		for p in 0..2 {
			let (a, b) = (&mut rec.pick7, &mut rec.extend);
			enforce_ring_cap(&decks[p], &mut a[p], &mut b[p], rules.bench_ring_cap);
		}
	}
	rec.diagnostics = collect_diagnostics(&rec, rules);
	rec
}

fn pick_setup_inner(decks: &[Vec<Tile>; 2], rules: &RuleSet, setup: &SetupConfig) -> SetupRecord {
	let seed = setup.deck_seed.unwrap_or(0);
	let short_ok = decks[0].len() <= BENCH_SIZE
		&& decks[1].len() <= BENCH_SIZE
		&& (!color_cap_active() || (respects_type_cap(&decks[0]) && respects_type_cap(&decks[1])));
	if short_ok {
		let mut pick7 = [Vec::new(), Vec::new()];
		let mut extend_picks = [Vec::new(), Vec::new()];
		for p in [Player::One, Player::Two] {
			let deck = &decks[p.index()];
			let (opening, ext) = pick_plan(deck.len());
			pick7[p.index()] = deck.iter().copied().take(opening).collect();
			extend_picks[p.index()] = deck.iter().copied().skip(opening).take(ext).collect();
		}
		return empty_setup_record(decks.clone(), pick7, extend_picks, setup, seed);
	}
	let mut pick7 = [Vec::new(), Vec::new()];
	for p in [Player::One, Player::Two] {
		let deck = &decks[p.index()];
		let (opening, need_ext) = pick_plan(deck.len());
		pick7[p.index()] = pick_from_pool(
			deck,
			opening,
			&[],
			&[],
			need_ext,
			p,
			rules,
			setup.pick,
			setup.limit,
			seed ^ 0x0707,
			setup.search_for(p),
		);
		// Still pre-reveal: an empty or incompletable 7 is not a committed
		// pick. Take a feasible 7 so the opponent never sees a dead opening.
		if color_cap_active() {
			let rest: Vec<Tile> = deck
				.iter()
				.copied()
				.filter(|t| !pick7[p.index()].iter().any(|u| u.id == t.id))
				.collect();
			if pick7[p.index()].len() != opening
				|| !has_legal_prefixed(&pick7[p.index()], &rest, need_ext)
			{
				note_pick_failure();
				if let Some(idx) = find_legal_subset(deck, opening + need_ext) {
					pick7[p.index()] = idx.iter().take(opening).map(|&j| deck[j]).collect();
				}
			}
		}
	}
	let mut extend_picks = [Vec::new(), Vec::new()];
	for p in [Player::One, Player::Two] {
		let deck = &decks[p.index()];
		let mine7 = &pick7[p.index()];
		let opp7 = &pick7[p.other().index()];
		let reserves: Vec<Tile> =
			deck.iter().copied().filter(|t| !mine7.iter().any(|u| u.id == t.id)).collect();
		let k = pick_plan(deck.len()).1;
		extend_picks[p.index()] = pick_from_pool(
			&reserves,
			k,
			mine7,
			opp7,
			0,
			p,
			rules,
			setup.pick,
			setup.limit,
			seed ^ 0xE4E4,
			setup.search_for(p),
		);
	}
	if color_cap_active() {
		for p in [Player::One, Player::Two] {
			let i = p.index();
			let (opening, ext) = pick_plan(decks[i].len());
			let mut bench = pick7[i].clone();
			bench.extend_from_slice(&extend_picks[i]);
			if pick7[i].len() == opening
				&& extend_picks[i].len() == ext
				&& respects_type_cap(&bench)
			{
				continue;
			}
			note_pick_failure();
			// Revealed 7 stays. The +4 is repaired in `pick_setup`.
		}
	}
	empty_setup_record(decks.clone(), pick7, extend_picks, setup, seed)
}

/// Run generation + picking. Returns the record; caller installs benches/reserves.
pub fn deal_and_pick(
	rules: &RuleSet,
	setup: &SetupConfig,
	game_seed: u64,
	next_id: &mut u32,
) -> SetupRecord {
	let decks = generate_both_collections(rules, setup, game_seed, next_id);
	let mut cfg = *setup;
	if cfg.deck_seed.is_none() {
		cfg.deck_seed = Some(game_seed);
	}
	pick_setup(&decks, rules, &cfg)
}

/// Draft from already-materialized collections (scenario files).
pub fn pick_from_collections(
	decks: [Vec<Tile>; 2],
	rules: &RuleSet,
	setup: &SetupConfig,
	game_seed: u64,
) -> SetupRecord {
	let mut cfg = *setup;
	if cfg.deck_seed.is_none() {
		cfg.deck_seed = Some(game_seed);
	}
	pick_setup(&decks, rules, &cfg)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{CaptureMark, Emblem, TileColor, STARTING_TOKENS_DEFAULT};

	fn zag_tile(id: u32, n_zag: u8) -> Tile {
		let n = n_zag.clamp(1, 3);
		let parts: Vec<(TileColor, RingType)> = (0..n)
			.map(|i| {
				let c = TileColor::ALL[i as usize];
				(c, RingType::Zag)
			})
			.collect();
		Tile::with_typed_rings(id, Player::One, &parts, n, 1)
	}

	fn braid_tile(id: u32, n_braid: u8) -> Tile {
		let n = n_braid.clamp(2, 3);
		let parts: Vec<(TileColor, RingType)> = (0..n)
			.map(|i| {
				let c = TileColor::ALL[i as usize];
				(c, RingType::Braid)
			})
			.collect();
		Tile::with_typed_rings(id, Player::One, &parts, n, 1)
	}

	fn bead_tile(id: u32, n_bead: u8) -> Tile {
		let n = n_bead.clamp(1, 3);
		let parts: Vec<(TileColor, RingType)> = (0..n)
			.map(|i| {
				let c = TileColor::ALL[i as usize];
				(c, RingType::Bead)
			})
			.collect();
		Tile::with_typed_rings(id, Player::One, &parts, n, 1)
	}

	fn normal_tile(id: u32, color: TileColor) -> Tile {
		Tile::with_typed_rings(id, Player::One, &[(color, RingType::Normal)], 1, 1)
	}

	#[test]
	fn braid_slots_count_toward_the_cap() {
		let seven: Vec<Tile> = (0..7).map(|i| braid_tile(i + 1, 3)).collect();
		assert_eq!(braid_ring_count(&seven), 21);
		assert!(capped_overflow(&seven).is_some());
		let two = vec![braid_tile(1, 3), braid_tile(2, 3)];
		assert_eq!(braid_ring_count(&two), 6);
		assert!(respects_type_cap(&two));
		let over = vec![braid_tile(1, 3), braid_tile(2, 3), braid_tile(3, 2)];
		assert_eq!(braid_ring_count(&over), 8);
		assert_eq!(capped_overflow(&over), Some((RingType::Braid, 8)));
	}

	#[test]
	fn zag_cap_is_six_rings_not_six_tiles() {
		let six_zags: Vec<Tile> = (0..6).map(|i| zag_tile(i + 1, 1)).collect();
		assert!(respects_type_cap(&six_zags));
		let seven_zags: Vec<Tile> = (0..7).map(|i| zag_tile(i + 1, 1)).collect();
		assert_eq!(capped_overflow(&seven_zags), Some((RingType::Zag, 7)));
		let two_triples = vec![zag_tile(1, 3), zag_tile(2, 3)];
		assert!(respects_type_cap(&two_triples));
		let three_triples = vec![zag_tile(1, 3), zag_tile(2, 3), zag_tile(3, 3)];
		assert_eq!(capped_overflow(&three_triples), Some((RingType::Zag, 9)));
	}

	#[test]
	fn normals_are_uncapped_and_caps_are_independent() {
		let normals: Vec<Tile> =
			(0..11).map(|i| normal_tile(i + 1, TileColor::ALL[i as usize % 6])).collect();
		assert!(respects_type_cap(&normals));
		assert_eq!(zag_ring_count(&normals), 0);
		assert_eq!(braid_ring_count(&normals), 0);
		let mixed = vec![
			zag_tile(1, 3),
			zag_tile(2, 3),
			braid_tile(3, 3),
			braid_tile(4, 3),
			normal_tile(5, TileColor::Green),
		];
		assert_eq!(zag_ring_count(&mixed), 6);
		assert_eq!(braid_ring_count(&mixed), 6);
		assert!(respects_type_cap(&mixed));
	}

	#[test]
	fn bead_cap_is_six_rings_not_six_tiles() {
		let six: Vec<Tile> = (0..6).map(|i| bead_tile(i + 1, 1)).collect();
		assert!(respects_type_cap(&six));
		assert_eq!(bead_ring_count(&six), 6);
		let seven: Vec<Tile> = (0..7).map(|i| bead_tile(i + 1, 1)).collect();
		assert_eq!(capped_overflow(&seven), Some((RingType::Bead, 7)));
		let two_triples = vec![bead_tile(1, 3), bead_tile(2, 3)];
		assert!(respects_type_cap(&two_triples));
		let three_triples = vec![bead_tile(1, 3), bead_tile(2, 3), bead_tile(3, 3)];
		assert_eq!(capped_overflow(&three_triples), Some((RingType::Bead, 9)));
		let mixed = vec![
			zag_tile(1, 3),
			zag_tile(2, 3),
			braid_tile(3, 3),
			braid_tile(4, 3),
			bead_tile(5, 3),
			bead_tile(6, 3),
		];
		assert_eq!(zag_ring_count(&mixed), 6);
		assert_eq!(braid_ring_count(&mixed), 6);
		assert_eq!(bead_ring_count(&mixed), 6);
		assert!(respects_type_cap(&mixed));
		assert!(!would_respect_cap(&mixed, bead_tile(7, 1)));
		assert!(would_respect_cap(&six, zag_tile(7, 2)));
	}

	#[test]
	fn picker_scores_mixed_capture_marks_above_all_dots() {
		let mixed: Vec<Tile> = (0..11)
			.map(|i| {
				normal_tile(i + 1, TileColor::ALL[i as usize % 6]).with_capture(if i < 5 {
					CaptureMark::Dot
				} else {
					CaptureMark::Triangle
				})
			})
			.collect();
		let all_dot: Vec<Tile> = (0..11)
			.map(|i| {
				normal_tile(i + 21, TileColor::ALL[i as usize % 6]).with_capture(CaptureMark::Dot)
			})
			.collect();
		let all_tri: Vec<Tile> =
			(0..11).map(|i| normal_tile(i + 41, TileColor::ALL[i as usize % 6])).collect();
		assert!(
			set_score(&mixed, &[], BraidScoring::Current)
				> set_score(&all_dot, &[], BraidScoring::Current)
		);
		assert!(
			set_score(&mixed, &[], BraidScoring::Current)
				> set_score(&all_tri, &[], BraidScoring::Current)
		);
	}

	#[test]
	fn extension_that_would_exceed_cap_is_illegal() {
		let seven: Vec<Tile> = (0..6)
			.map(|i| zag_tile(i + 1, 1))
			.chain(std::iter::once(normal_tile(7, TileColor::Green)))
			.collect();
		assert!(respects_type_cap(&seven));
		assert!(!would_respect_cap(&seven, zag_tile(8, 1)));
		assert!(would_respect_cap(&seven, normal_tile(8, TileColor::Blue)));
		assert!(would_respect_cap(&seven, braid_tile(8, 2)));
	}

	#[test]
	fn pick_plan_is_seven_then_four() {
		assert_eq!(pick_plan(27), (7, 4));
		assert_eq!(pick_plan(11), (7, 4));
		assert_eq!(pick_plan(8), (7, 1));
		assert_eq!(pick_plan(5), (5, 0));
		assert_eq!(pick_plan(1), (1, 0));
	}

	#[test]
	fn default_deal_is_27_then_11_bench() {
		let rules = RuleSet::default();
		assert_eq!(rules.deck_size as usize, DECK_SIZE_DEFAULT);
		assert_eq!(rules.starting_bench_size, STARTING_TOKENS_DEFAULT);
		let mut next = 1u32;
		let setup = SetupConfig::for_seed(1);
		let rec = deal_and_pick(&rules, &setup, 1, &mut next);
		assert_eq!(rec.decks[0].len(), 27);
		assert_eq!(rec.decks[1].len(), 27);
		assert_eq!(rec.pick7[0].len(), 7);
		assert_eq!(rec.pick7[1].len(), 7);
		assert_eq!(rec.extend[0].len(), 4);
		assert_eq!(rec.extend[1].len(), 4);
		let b1 = rec.bench(Player::One);
		let b2 = rec.bench(Player::Two);
		assert_eq!(b1.len(), 11);
		assert_eq!(b2.len(), 11);
		assert!(respects_type_cap(&b1));
		assert!(respects_type_cap(&rec.pick7[0]));
		assert_eq!(rec.reserves(Player::One).len(), 16);
		let kinds = |tiles: &[Tile]| tiles.iter().map(|t| kind_key(*t)).collect::<Vec<_>>();
		assert_eq!(kinds(&rec.decks[0]), kinds(&rec.decks[1]));
		assert_eq!(kinds(&b1), kinds(&b2));
	}

	#[test]
	fn same_deck_mode_mirrors_the_full_27_tile_start() {
		let mut rules = RuleSet::default();
		rules.identical_bags = true;
		rules.deck_size = DECK_SIZE_DEFAULT as u8;
		let setup = SetupConfig::same_deck().with_seed(17);
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 17, &mut next);
		assert_eq!(rec.decks[0].len(), 27);
		assert_eq!(rec.decks[1].len(), 27);
		let k1: Vec<_> = rec.decks[0].iter().map(|t| t.collection_kind()).collect();
		let k2: Vec<_> = rec.decks[1].iter().map(|t| t.collection_kind()).collect();
		assert_eq!(k1, k2, "same-deck: identical 27-tile collections");
		assert_eq!(setup.deck_noise, 0);
		assert_eq!(setup.p1_deck, DeckArchetype::Mixed);
		assert_eq!(setup.p2_deck, DeckArchetype::Mixed);
	}

	#[test]
	fn picking_is_deterministic_per_seed() {
		let rules = RuleSet::default();
		let setup = SetupConfig::for_seed(42);
		let mut a_id = 1u32;
		let mut b_id = 1u32;
		let a = deal_and_pick(&rules, &setup, 42, &mut a_id);
		let b = deal_and_pick(&rules, &setup, 42, &mut b_id);
		assert_eq!(a, b);
	}

	#[test]
	fn noise_makes_independent_collections() {
		let mut rules = RuleSet::default();
		rules.identical_bags = true;
		let mut setup = SetupConfig::for_seed(9);
		setup.deck_noise = 100;
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 9, &mut next);
		let k1: Vec<_> = rec.decks[0].iter().map(|t| kind_key(*t)).collect();
		let k2: Vec<_> = rec.decks[1].iter().map(|t| kind_key(*t)).collect();
		assert_ne!(k1, k2, "100% noise should resample the mirrored copy");
	}

	#[test]
	fn greedy_and_heuristic_never_break_the_cap() {
		let rules = RuleSet::default();
		for (pick, seed) in
			[(PickStrategy::Greedy, 3u64), (PickStrategy::Heuristic, 5), (PickStrategy::Search, 7)]
		{
			let mut setup = SetupConfig::for_seed(seed);
			setup.pick = pick;
			setup.limit = SearchLimit::work(48, 2);
			let mut next = 1u32;
			let rec = deal_and_pick(&rules, &setup, seed, &mut next);
			assert!(respects_type_cap(&rec.pick7[0]), "{pick:?} 7-pick");
			assert!(respects_type_cap(&rec.bench(Player::One)), "{pick:?} 11-bench");
			assert!(respects_type_cap(&rec.bench(Player::Two)), "{pick:?} P2 11-bench");
		}
	}

	#[test]
	fn parse_pick_strategy() {
		assert_eq!(PickStrategy::parse("heuristic").unwrap(), PickStrategy::Heuristic);
		assert_eq!(PickStrategy::parse("search").unwrap(), PickStrategy::Search);
		assert_eq!(PickStrategy::parse("greedy").unwrap(), PickStrategy::Greedy);
		assert!(PickStrategy::parse("random").is_err());
	}

	#[test]
	fn parse_deck_archetype() {
		assert_eq!(DeckArchetype::parse("mixed").unwrap(), DeckArchetype::Mixed);
		assert_eq!(DeckArchetype::parse("braid-heavy").unwrap(), DeckArchetype::BraidHeavy);
		assert_eq!(DeckArchetype::parse("bead").unwrap(), DeckArchetype::BeadHeavy);
		assert_eq!(DeckArchetype::parse("crescent").unwrap(), DeckArchetype::Crescent);
		assert_eq!(DeckArchetype::parse("zs").unwrap(), DeckArchetype::Zs);
		assert_eq!(DeckArchetype::parse("emblem").unwrap(), DeckArchetype::EmblemMix);
		assert_eq!(DeckArchetype::parse("blocker").unwrap(), DeckArchetype::Blocker);
		assert_eq!(DeckArchetype::parse("rosette").unwrap(), DeckArchetype::Rosette);
		assert!(DeckArchetype::parse("zag").is_err());
	}

	#[test]
	fn braid_heavy_collection_meets_quota_and_picker_stays_under_cap() {
		let rules = RuleSet::default();
		let mut setup = SetupConfig::for_seed(13);
		setup.p1_deck = DeckArchetype::BraidHeavy;
		setup.p2_deck = DeckArchetype::BraidHeavy;
		setup.pick = PickStrategy::Search;
		setup.limit = SearchLimit::work(48, 2);
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 13, &mut next);
		assert!(DeckArchetype::BraidHeavy.meets_quota(&rec.decks[0]));
		assert!(braid_ring_count(&rec.decks[0]) >= BRAID_HEAVY_MIN_RINGS);
		assert_eq!(bead_ring_count(&rec.decks[0]), 0, "braid-heavy rolls beads off");
		assert!(respects_type_cap(&rec.bench(Player::One)));
		assert!(braid_ring_count(&rec.bench(Player::One)) > 0);
	}

	#[test]
	fn bead_heavy_collection_has_stacked_groups() {
		let rules = RuleSet::default();
		let mut setup = SetupConfig::for_seed(21);
		setup.p1_deck = DeckArchetype::BeadHeavy;
		setup.p2_deck = DeckArchetype::BeadHeavy;
		setup.pick = PickStrategy::Search;
		setup.limit = SearchLimit::work(48, 2);
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 21, &mut next);
		assert!(DeckArchetype::BeadHeavy.meets_quota(&rec.decks[0]));
		assert_eq!(braid_ring_count(&rec.decks[0]), 0, "bead-heavy rolls braids off");
		assert!(rec.decks[0].iter().filter(|t| t.bead_ring_count() >= 2).count() >= 2);
		assert!(respects_type_cap(&rec.bench(Player::One)));
		assert!(bead_ring_count(&rec.bench(Player::One)) > 0);
	}

	#[test]
	fn differing_archetypes_are_independent_even_when_bags_would_mirror() {
		let mut rules = RuleSet::default();
		rules.identical_bags = true;
		let mut setup = SetupConfig::for_seed(8);
		setup.p1_deck = DeckArchetype::BraidHeavy;
		setup.p2_deck = DeckArchetype::BeadHeavy;
		setup.pick = PickStrategy::Greedy;
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 8, &mut next);
		assert!(DeckArchetype::BraidHeavy.meets_quota(&rec.decks[0]));
		assert!(DeckArchetype::BeadHeavy.meets_quota(&rec.decks[1]));
		assert!(braid_ring_count(&rec.decks[0]) > bead_ring_count(&rec.decks[0]));
		assert!(bead_ring_count(&rec.decks[1]) > braid_ring_count(&rec.decks[1]));
	}

	#[test]
	fn crescent_collection_is_stuffed_with_moons() {
		let rules = RuleSet::default();
		let mut setup = SetupConfig::for_seed(11);
		setup.p1_deck = DeckArchetype::Crescent;
		setup.p2_deck = DeckArchetype::Zs;
		setup.pick = PickStrategy::Greedy;
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 11, &mut next);
		assert!(DeckArchetype::Crescent.meets_quota(&rec.decks[0]));
		assert!(DeckArchetype::Zs.meets_quota(&rec.decks[1]));
		assert!(
			rec.decks[0].iter().filter(|t| t.emblem.is_crescent()).count() >= CRESCENT_MIN_TILES
		);
		assert!(rec.decks[1].iter().filter(|t| t.emblem.is_two_zag_zs()).count() >= ZS_MIN_TILES);
		assert_eq!(
			rec.decks[0].iter().filter(|t| t.emblem.is_crescent()).next().unwrap().cost(),
			rec.decks[0].iter().filter(|t| t.emblem.is_crescent()).next().unwrap().n_rings + 1
		);
	}

	#[test]
	fn emblem_mix_has_both_glyphs_and_braid_bead() {
		let rules = RuleSet::default();
		let mut setup = SetupConfig::for_seed(17);
		setup.p1_deck = DeckArchetype::EmblemMix;
		setup.p2_deck = DeckArchetype::EmblemMix;
		setup.pick = PickStrategy::Greedy;
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 17, &mut next);
		assert!(DeckArchetype::EmblemMix.meets_quota(&rec.decks[0]));
		assert!(rec.decks[0]
			.iter()
			.any(|t| t.braid_ring_count() >= 2 || t.bead_ring_count() >= 2));
	}

	#[test]
	fn blocker_and_rosette_collections_are_stuffed() {
		let rules = RuleSet::default();
		let mut setup = SetupConfig::for_seed(19);
		setup.p1_deck = DeckArchetype::Blocker;
		setup.p2_deck = DeckArchetype::Rosette;
		setup.pick = PickStrategy::Greedy;
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 19, &mut next);
		assert!(DeckArchetype::Blocker.meets_quota(&rec.decks[0]));
		assert!(DeckArchetype::Rosette.meets_quota(&rec.decks[1]));
		let rose = rec.decks[1].iter().find(|t| t.emblem.is_rosette()).unwrap();
		assert_eq!(rose.cost(), rose.n_rings.saturating_sub(1));
		let wall = rec.decks[0].iter().find(|t| t.emblem.is_blocker()).unwrap();
		assert_eq!(wall.cost(), wall.n_rings + 1);
	}

	fn green(id: u32) -> Tile {
		normal_tile(id, TileColor::Green)
	}

	fn green_n(id: u32, n: u8) -> Tile {
		let parts: Vec<(TileColor, RingType)> =
			(0..n).map(|_| (TileColor::Green, RingType::Normal)).collect();
		Tile::with_typed_rings(id, Player::One, &parts, n, 1)
	}

	fn color_n(id: u32, c: TileColor, n: u8) -> Tile {
		let parts: Vec<(TileColor, RingType)> = (0..n).map(|_| (c, RingType::Normal)).collect();
		Tile::with_typed_rings(id, Player::One, &parts, n, 1)
	}

	#[test]
	fn color_cap_counts_rings_not_emblems_and_duplicates_individually() {
		let mut rules = RuleSet::default();
		rules.bench_color_ring_cap = 5;
		let five: Vec<Tile> = (1..=5).map(green).collect();
		let six: Vec<Tile> = (1..=6).map(green).collect();
		let triple_plus_two = vec![green_n(1, 3), green(2), green(3)];
		let with_emblem = {
			let mut v = five.clone();
			v[0] = v[0].with_emblem(Emblem::CrescentMoon);
			v
		};
		let _g = BenchCapGuard::install(&rules);
		assert!(within_color_cap(&five));
		assert!(respects_type_cap(&five));
		assert!(!within_color_cap(&six));
		assert!(!respects_type_cap(&six));
		assert_eq!(max_color_rings(&triple_plus_two), 5, "duplicate greens on one tile count");
		assert!(within_color_cap(&triple_plus_two));
		assert!(!within_color_cap(&[green_n(1, 3), green_n(2, 3)]));
		assert_eq!(max_color_rings(&with_emblem), 5);
		assert!(
			within_color_cap(&with_emblem),
			"emblem cost must not count toward the per-color ring cap"
		);
	}

	#[test]
	fn color_cap_is_across_all_ring_types() {
		let mut rules = RuleSet::default();
		rules.bench_color_ring_cap = 5;
		let _g = BenchCapGuard::install(&rules);
		let all_green_types = vec![
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Green, RingType::Zag)], 1, 1),
			Tile::with_typed_rings(2, Player::One, &[(TileColor::Green, RingType::Braid)], 1, 1),
			Tile::with_typed_rings(3, Player::One, &[(TileColor::Green, RingType::Bead)], 1, 1),
			Tile::with_typed_rings(4, Player::One, &[(TileColor::Green, RingType::Normal)], 1, 1),
			Tile::with_typed_rings(5, Player::One, &[(TileColor::Green, RingType::Normal)], 1, 1),
		];
		assert_eq!(max_color_rings(&all_green_types), 5);
		assert!(within_color_cap(&all_green_types));
		let over = {
			let mut v = all_green_types.clone();
			v.push(Tile::with_typed_rings(
				6,
				Player::One,
				&[(TileColor::Green, RingType::Zag)],
				1,
				1,
			));
			v
		};
		assert_eq!(max_color_rings(&over), 6);
		assert!(!within_color_cap(&over));
		assert!(!respects_type_cap(&over));
	}

	#[test]
	fn color_cap_does_not_relax_ring_type_or_total_ring_cap() {
		let mut rules = RuleSet::default();
		rules.bench_color_ring_cap = 5;
		rules.bench_ring_cap = 17;
		let over_braid = vec![braid_tile(1, 3), braid_tile(2, 3), braid_tile(3, 2)];
		let _g = BenchCapGuard::install(&rules);
		assert_eq!(capped_overflow(&over_braid), Some((RingType::Braid, 8)));
		assert!(!respects_type_cap(&over_braid));
		let heavy: Vec<Tile> = (1..=11).map(|i| green_n(i, 2)).collect();
		assert_eq!(ring_sum(&heavy), 22);
		assert!(!within_ring_cap(&heavy));
	}

	#[test]
	fn no_cost_cap_on_the_color_cap_path() {
		let mut rules = RuleSet::default();
		rules.bench_color_ring_cap = 5;
		rules.bench_ring_cap = 17;
		let emblems: Vec<Tile> = (1..=5)
			.map(|i| {
				normal_tile(i, TileColor::ALL[(i as usize - 1) % 6])
					.with_emblem(Emblem::CrescentMoon)
			})
			.collect();
		let _g = BenchCapGuard::install(&rules);
		assert!(respects_type_cap(&emblems), "emblem surcharge is not a bench cap");
		assert_eq!(emblems.iter().map(|t| u32::from(t.cost())).sum::<u32>(), 10);
	}

	#[test]
	fn tempting_legal_looking_prefix_has_no_completion() {
		let mut rules = RuleSet::default();
		rules.bench_color_ring_cap = 5;
		// Prefix already holds 3 green. Rest is one 3-green and two 3-blues.
		// Per-color mins look fine (drop the green extra, or drop one blue) but
		// every actual 2-subset is 6 green or 6 blue.
		let prefix = vec![green_n(10, 3)];
		let rest =
			vec![green_n(1, 3), color_n(2, TileColor::Blue, 3), color_n(3, TileColor::Blue, 3)];
		let _g = BenchCapGuard::install(&rules);
		assert!(
			color_cap_completable(&prefix, &rest, 2),
			"min-2 green adds 0+0; min-2 blue adds 0+3"
		);
		assert!(
			!has_legal_prefixed(&prefix, &rest, 2),
			"no 2-subset stays at or under 5 of every color"
		);
	}

	#[test]
	fn partial_draft_at_color_cap_cannot_extend() {
		let mut rules = RuleSet::default();
		rules.bench_color_ring_cap = 5;
		let prefix: Vec<Tile> = (1..=5).map(green).collect();
		let rest: Vec<Tile> = (6..=25).map(green).collect();
		let _g = BenchCapGuard::install(&rules);
		assert!(respects_type_cap(&prefix));
		assert!(!has_legal_prefixed(&prefix, &rest, 4));
	}

	#[test]
	fn deterministic_feasible_completion_does_not_replace_the_revealed_seven() {
		let mut rules = RuleSet::capture_e();
		rules.bench_color_ring_cap = 5;
		let _g = BenchCapGuard::install(&rules);
		let pick7 = vec![
			green(1),
			green(2),
			green(3),
			green(4),
			green(5),
			color_n(6, TileColor::Blue, 1),
			color_n(7, TileColor::Orange, 1),
		];
		let mut extend = vec![green(8), green(9), green(10), green(11)];
		let extras: Vec<Tile> =
			(12..=20).map(|i| color_n(i, TileColor::ALL[(i as usize) % 6], 1)).collect();
		let mut deck = pick7.clone();
		deck.extend_from_slice(&extend);
		deck.extend_from_slice(&extras);
		let pick7_ids: Vec<u32> = pick7.iter().map(|t| t.id).collect();
		assert!(!respects_type_cap(
			&pick7.iter().chain(extend.iter()).copied().collect::<Vec<_>>()
		));
		let n = repair_extend_only(&deck, &pick7, &mut extend);
		assert!(n > 0, "extend-only repair should swap unused off-color tiles");
		assert_eq!(
			pick7.iter().map(|t| t.id).collect::<Vec<_>>(),
			pick7_ids,
			"repair must not replace a revealed 7"
		);
		let bench: Vec<Tile> = pick7.iter().chain(extend.iter()).copied().collect();
		assert!(respects_type_cap(&bench));
		assert_eq!(extend.len(), 4);
		let setup = SetupConfig::for_seed(300);
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 300, &mut next);
		let rec7: Vec<u32> = rec.pick7[0].iter().map(|t| t.id).collect();
		assert_eq!(rec.pick7[0].len(), 7);
		assert_eq!(rec.extend[0].len(), 4);
		assert!(respects_type_cap(&rec.bench(Player::One)));
		assert_eq!(
			rec.pick7[0].iter().map(|t| t.id).collect::<Vec<_>>(),
			rec7,
			"deal_and_pick must keep the 7 it revealed"
		);
	}

	#[test]
	fn color_cap_generation_zeros_drift_and_picker_respects_caps() {
		let mut rules = RuleSet::capture_e();
		rules.bench_color_ring_cap = 5;
		for (pick, seed) in
			[(PickStrategy::Greedy, 3u64), (PickStrategy::Heuristic, 5), (PickStrategy::Search, 7)]
		{
			let mut setup = SetupConfig::for_seed(seed);
			setup.pick = pick;
			setup.limit = SearchLimit::work(48, 2);
			let mut next = 1u32;
			let rec = deal_and_pick(&rules, &setup, seed, &mut next);
			let _g = BenchCapGuard::install(&rules);
			assert!(
				colors_used(&rec.decks[0]) >= 4,
				"{pick:?} collection should not collapse under zero drift, used={}",
				colors_used(&rec.decks[0])
			);
			for p in [Player::One, Player::Two] {
				let bench = rec.bench(p);
				assert!(
					respects_type_cap(&bench),
					"{pick:?} overflow={:?} rings={} max_color={} hist={:?}",
					capped_overflow(&bench),
					ring_sum(&bench),
					max_color_rings(&bench),
					color_ring_counts(&bench)
				);
				assert!(max_color_rings(&bench) <= 5);
				assert!(ring_sum(&bench) <= 17);
				assert!(zag_ring_count(&bench) <= RING_TYPE_CAP);
				assert!(braid_ring_count(&bench) <= RING_TYPE_CAP);
				assert!(bead_ring_count(&bench) <= RING_TYPE_CAP);
			}
		}
	}

	#[test]
	fn color_cap_zero_preserves_legacy_drift_and_unlimited_color() {
		let mut capped = RuleSet::capture_e();
		capped.bench_color_ring_cap = 5;
		let mut legacy = RuleSet::capture_e();
		legacy.bench_color_ring_cap = 0;
		let setup = SetupConfig::for_seed(11);
		let mut a = 1u32;
		let mut b = 1u32;
		let cap_rec = deal_and_pick(&capped, &setup, 11, &mut a);
		let leg_rec = deal_and_pick(&legacy, &setup, 11, &mut b);
		assert_ne!(
			cap_rec.decks[0].iter().map(|t| t.collection_kind()).collect::<Vec<_>>(),
			leg_rec.decks[0].iter().map(|t| t.collection_kind()).collect::<Vec<_>>(),
			"zero drift under the color cap must change the deal"
		);
		let _g = BenchCapGuard::install(&legacy);
		assert!(
			max_color_rings(&leg_rec.bench(Player::One)) > 5
				|| colors_used(&leg_rec.decks[0]) <= colors_used(&cap_rec.decks[0])
		);
	}

	#[test]
	fn draft_diagnostics_json_field_names_are_stable() {
		let rules = RuleSet::capture_simple();
		let setup = SetupConfig::for_seed(300);
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 300, &mut next);
		let json = serde_json::to_string(&rec.diagnostics).unwrap();
		for key in [
			"pick_failures",
			"collection_resamples",
			"collection_repairs",
			"extend_repairs",
			"color_cap_skips",
			"ring_cap_skips",
			"type_cap_skips",
			"p1",
			"p2",
			"ring_sum",
			"max_color_rings",
			"colors_used",
			"color_entropy_mbit",
			"singles",
			"doubles",
			"triples",
			"zag_rings",
			"braid_rings",
			"bead_rings",
			"color_tight",
			"ring_tight",
			"zag_tight",
			"braid_tight",
			"bead_tight",
		] {
			assert!(json.contains(&format!("\"{key}\"")), "missing {key} in {json}");
		}
		let log = crate::bench_log::SetupLog::from_record(&rec);
		assert!(log.draft.is_some(), "non-zero bench stats must emit setup.draft");
		assert_eq!(log.to_record().unwrap().diagnostics, rec.diagnostics);
	}

	#[test]
	fn capture_simple_deal_respects_combined_caps() {
		let rules = RuleSet::capture_simple();
		for seed in [300u64, 301, 302, 17, 42] {
			let setup = SetupConfig::for_seed(seed);
			let mut next = 1u32;
			let rec = deal_and_pick(&rules, &setup, seed, &mut next);
			let _g = BenchCapGuard::install(&rules);
			for p in [Player::One, Player::Two] {
				let bench = rec.bench(p);
				assert_eq!(bench.len(), 11);
				assert!(ring_sum(&bench) <= 17, "seed {seed} rings {}", ring_sum(&bench));
				assert!(
					max_color_rings(&bench) <= 5,
					"seed {seed} max color {}",
					max_color_rings(&bench)
				);
				assert!(zag_ring_count(&bench) <= 6);
				assert!(braid_ring_count(&bench) <= 6);
				assert!(bead_ring_count(&bench) <= 6);
			}
			assert_eq!(
				rec.diagnostics.p1.singles
					+ rec.diagnostics.p1.doubles
					+ rec.diagnostics.p1.triples,
				11
			);
		}
	}

	#[test]
	fn mirror_palette_permute_stays_legal_under_color_cap() {
		let mut rules = RuleSet::capture_simple();
		rules.mirror_palette = true;
		let mut setup = SetupConfig::same_deck().with_seed(5);
		setup.apply_same_deck();
		let mut next = 1u32;
		let rec = deal_and_pick(&rules, &setup, 5, &mut next);
		let _g = BenchCapGuard::install(&rules);
		assert!(respects_type_cap(&rec.bench(Player::One)));
		assert!(respects_type_cap(&rec.bench(Player::Two)));
		for (a, b) in rec.decks[0].iter().zip(&rec.decks[1]) {
			assert_eq!(a.n_rings, b.n_rings);
			for k in 0..a.n_rings as usize {
				assert_eq!(crate::game::permute_palette(a.rings[k]), b.rings[k]);
			}
		}
	}
}
