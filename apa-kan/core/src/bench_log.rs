//! Compact per-game benchmark logs: JSONL records that replay a game exactly.

use serde::{Deserialize, Serialize};

use crate::clock::{ClockTick, TimeControl};
use crate::deck::{DraftDiagnostics, PickStrategy};
use crate::game::{
	Action, ActionOutcome, CaptureMark, Emblem, EndReason, Game, GameStatus, LowValueResolution,
	Player, RatchetKind, RatchetTier, RingType, RuleSet, Tile, TileColor, TurnGainKind,
};
/// XOR mixed into the game seed for the searcher's `StdRng` in `apa-kan-bench`.
pub const SEARCH_RNG_XOR: u64 = 0x51ed;

/// JSONL schema version written by this module.
pub const SCHEMA_VERSION: u32 = 3;

pub fn search_rng_seed(game_seed: u64) -> u64 {
	game_seed ^ SEARCH_RNG_XOR
}

fn skip_zero_u8(v: &u8) -> bool {
	*v == 0
}

fn skip_zero_u16(v: &u16) -> bool {
	*v == 0
}

fn skip_zero_usize(v: &usize) -> bool {
	*v == 0
}

fn skip_zero_u32(v: &u32) -> bool {
	*v == 0
}

fn skip_zero_f32(v: &f32) -> bool {
	*v == 0.0
}

fn skip_zero_f64(v: &f64) -> bool {
	*v == 0.0
}

fn skip_zero_u64(v: &u64) -> bool {
	*v == 0
}

fn default_mixed() -> String {
	"mixed".to_string()
}

fn is_mixed(v: &str) -> bool {
	v == "mixed"
}

fn default_triangle() -> String {
	CaptureMark::Triangle.name().to_string()
}

fn skip_triangle(v: &String) -> bool {
	v == "triangle"
}

fn default_none() -> String {
	Emblem::None.name().to_string()
}

fn skip_none(v: &String) -> bool {
	v == "none"
}

fn default_faceless() -> String {
	crate::characters::FACELESS_ID.to_string()
}

fn skip_faceless(v: &String) -> bool {
	v == crate::characters::FACELESS_ID
}

fn player_num(p: Player) -> u8 {
	match p {
		Player::One => 1,
		Player::Two => 2,
	}
}

fn player_from_num(n: u8) -> Result<Player, String> {
	match n {
		1 => Ok(Player::One),
		2 => Ok(Player::Two),
		other => Err(format!("unknown player {other}")),
	}
}

fn end_reason_name(reason: EndReason) -> &'static str {
	match reason {
		EndReason::Elimination => "elimination",
		EndReason::TurnLimit => "turn_limit",
		EndReason::DoublePass => "double_pass",
		EndReason::LockedOut => "locked_out",
		EndReason::CenterHold => "center_hold",
		EndReason::PetalMajority => "petal_majority",
		EndReason::Control => "control",
		EndReason::InsufficientTiles => "insufficient_tiles",
		EndReason::LowValue => "low_value",
		EndReason::Repetition => "repetition",
		EndReason::Flag => "flag",
		EndReason::FlagDraw => "flag_draw",
		EndReason::Pattern => "pattern",
		EndReason::Crown => "crown",
		EndReason::PuzzleFail => "puzzle_fail",
		EndReason::PatternHold => "pattern_hold",
	}
}

fn end_reason_parse(s: &str) -> Result<EndReason, String> {
	match s {
		"elimination" => Ok(EndReason::Elimination),
		"turn_limit" => Ok(EndReason::TurnLimit),
		"double_pass" => Ok(EndReason::DoublePass),
		"locked_out" => Ok(EndReason::LockedOut),
		"center_hold" => Ok(EndReason::CenterHold),
		"petal_majority" => Ok(EndReason::PetalMajority),
		"control" => Ok(EndReason::Control),
		"insufficient_tiles" => Ok(EndReason::InsufficientTiles),
		"low_value" => Ok(EndReason::LowValue),
		"repetition" => Ok(EndReason::Repetition),
		"flag" => Ok(EndReason::Flag),
		"flag_draw" => Ok(EndReason::FlagDraw),
		"pattern" | "Pattern" => Ok(EndReason::Pattern),
		"crown" => Ok(EndReason::Crown),
		"puzzle_fail" => Ok(EndReason::PuzzleFail),
		"pattern_hold" => Ok(EndReason::PatternHold),
		other => Err(format!("unknown end reason '{other}'")),
	}
}

/// One ring on a logged tile: color tag (`g`/`b`/`o`/`p`/`t`/`m`) and type flags.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RingLog {
	pub c: String,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub z: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub b: bool,
	/// Bead ring. Absent/false on logs from before beads.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub e: bool,
}

/// Full tile identity: ids, owner, dots, weight (= ring-slot count), rings.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TileLog {
	pub id: u32,
	pub owner: u8,
	pub dots: u8,
	pub weight: u8,
	pub n_rings: u8,
	pub normal_rings: u8,
	pub zag_rings: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub braid_rings: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub bead_rings: u8,
	/// Capture mark. Absent on logs from before capture modifiers; those
	/// replay as triangle (spawn-token dest).
	#[serde(default = "default_triangle")]
	pub capture: String,
	/// Emblem slot. Absent on logs from before emblems; those replay as none.
	#[serde(default = "default_none", skip_serializing_if = "skip_none")]
	pub emblem: String,
	/// Cosmetic character id. Absent on logs from before the character pass;
	/// those replay as [`crate::characters::FACELESS_ID`].
	#[serde(default = "default_faceless", skip_serializing_if = "skip_faceless")]
	pub character: String,
	pub rings: Vec<RingLog>,
}

impl TileLog {
	pub fn from_tile(tile: Tile) -> Self {
		let rings = tile
			.ring_colors()
			.iter()
			.enumerate()
			.map(|(i, c)| RingLog {
				c: c.tag().to_string(),
				z: tile.ring_is_zag(i),
				b: tile.ring_is_braid(i),
				e: tile.ring_is_bead(i),
			})
			.collect();
		Self {
			id: tile.id,
			owner: player_num(tile.owner),
			dots: tile.dots,
			weight: tile.weight,
			n_rings: tile.n_rings,
			normal_rings: tile.normal_ring_count(),
			zag_rings: tile.zag_ring_count(),
			braid_rings: tile.braid_ring_count(),
			bead_rings: tile.bead_ring_count(),
			capture: tile.capture.name().to_string(),
			emblem: tile.emblem.name().to_string(),
			character: tile.character.as_str().to_string(),
			rings,
		}
	}

	pub fn to_tile(&self) -> Result<Tile, String> {
		let owner = player_from_num(self.owner)?;
		let parts: Result<Vec<(TileColor, RingType)>, String> = self
			.rings
			.iter()
			.map(|r| {
				let typ = if r.b {
					RingType::Braid
				} else if r.z {
					RingType::Zag
				} else if r.e {
					RingType::Bead
				} else {
					RingType::Normal
				};
				Ok((TileColor::parse(&r.c)?, typ))
			})
			.collect();
		let character = crate::characters::CharacterId::parse(&self.character)
			.unwrap_or_else(crate::characters::CharacterId::faceless);
		let mut tile = Tile::with_typed_rings(self.id, owner, &parts?, self.n_rings, self.dots)
			.with_capture(CaptureMark::parse(&self.capture).unwrap_or(CaptureMark::Triangle))
			.with_emblem(Emblem::parse(&self.emblem).unwrap_or(Emblem::None))
			.with_character(character);
		tile.id = self.id;
		debug_assert_eq!(tile.weight, tile.n_rings);
		Ok(tile)
	}
}

fn tiles_from_log(tiles: &[TileLog]) -> Result<Vec<Tile>, String> {
	tiles.iter().map(TileLog::to_tile).collect()
}

fn tiles_to_log(tiles: &[Tile]) -> Vec<TileLog> {
	tiles.iter().copied().map(TileLog::from_tile).collect()
}

/// Piece identity on an action: dots plus normal/zag/braid/bead ring counts.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PieceRef {
	pub id: u32,
	pub dots: u8,
	pub n_rings: u8,
	pub normal_rings: u8,
	pub zag_rings: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub braid_rings: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub bead_rings: u8,
	#[serde(default = "default_triangle", skip_serializing_if = "skip_triangle")]
	pub capture: String,
	#[serde(default = "default_none", skip_serializing_if = "skip_none")]
	pub emblem: String,
}

impl PieceRef {
	pub fn from_tile(tile: Tile) -> Self {
		Self {
			id: tile.id,
			dots: tile.dots,
			n_rings: tile.n_rings,
			normal_rings: tile.normal_ring_count(),
			zag_rings: tile.zag_ring_count(),
			braid_rings: tile.braid_ring_count(),
			bead_rings: tile.bead_ring_count(),
			capture: tile.capture.name().to_string(),
			emblem: tile.emblem.name().to_string(),
		}
	}
}

/// The only accepted v1 rule document is the one emitted by Ododo 0.2.0
/// (329b205). Retain its wire shape in both directions for existing sessions.
/// A v3 record identifies the entire frozen ruleset, with no rule overrides.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct RulesLog(serde_json::Value);

impl RulesLog {
	pub fn from_rules(rules: RuleSet) -> Self {
		if rules == RuleSet::legacy_control() {
			return Self(
				serde_json::from_str(include_str!("legacy_control.json")).expect("v1 rules"),
			);
		}
		let mut expected =
			if rules.j7() { RuleSet::pattern_maker() } else { RuleSet::developed_c() };
		expected.mirror_palette = rules.mirror_palette;
		if rules != expected {
			return Self(serde_json::Value::Null);
		}
		Self(serde_json::json!({
			"rules_version": SCHEMA_VERSION,
			"game": if rules.j7() { "j7" } else { "developed-c" },
			"mirror_palette": rules.mirror_palette,
		}))
	}

	pub fn to_rules(&self) -> Result<RuleSet, String> {
		let mut rules = if self.0["game"] == "developed-c" {
			RuleSet::developed_c()
		} else {
			RuleSet::pattern_maker()
		};
		rules.mirror_palette = self.0["mirror_palette"].as_bool().unwrap_or(false);
		if *self == Self::from_rules(rules) {
			Ok(rules)
		} else if *self == Self::from_rules(RuleSet::legacy_control()) {
			Ok(RuleSet::legacy_control())
		} else {
			Err("incompatible or noncanonical game rules".into())
		}
	}
}
fn default_control_ratchet() -> u8 {
	5
}

/// Opening deal: the public 11-tile bench (`p*_bench`), leftover **reserves**
/// (`p*_bag`; never usable in play), and spawn tokens.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpeningLog {
	pub p1_bench: Vec<TileLog>,
	pub p2_bench: Vec<TileLog>,
	pub p1_bag: Vec<TileLog>,
	pub p2_bag: Vec<TileLog>,
	pub p1_tokens: usize,
	pub p2_tokens: usize,
	/// One-way control-cascade checkpoint at the opening deal.
	#[serde(default = "default_control_ratchet")]
	pub control_ratchet: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub extra_turns_p1: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub extra_turns_p2: u8,
}

/// Full collection, revealed 7-picks, and +4 extensions. Absent on logs from
/// before deck-building; those games already stored the public bench in
/// [`OpeningLog`].
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SetupLog {
	pub deck_seed: u64,
	/// Per-account starter v1. Keeping this absent preserves old log bytes.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub starter_seeds: Option<[u64; 2]>,
	/// Signed setup logs always include this zero, but omit both mixed archetypes.
	pub deck_noise: u8,
	pub pick: String,
	pub p1_deck: Vec<TileLog>,
	pub p2_deck: Vec<TileLog>,
	pub p1_pick7: Vec<TileLog>,
	pub p2_pick7: Vec<TileLog>,
	pub p1_extend: Vec<TileLog>,
	pub p2_extend: Vec<TileLog>,
	#[serde(default = "default_mixed", skip_serializing_if = "is_mixed")]
	pub p1_arch: String,
	#[serde(default = "default_mixed", skip_serializing_if = "is_mixed")]
	pub p2_arch: String,
	/// Draft counters and per-bench cap stats. Absent on older logs.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub draft: Option<DraftDiagnostics>,
}

impl SetupLog {
	pub fn from_record(rec: &crate::deck::SetupRecord) -> Self {
		Self {
			deck_seed: rec.deck_seed,
			starter_seeds: rec.starter_seeds,
			deck_noise: 0,
			pick: rec.strategy.name().into(),
			p1_deck: tiles_to_log(&rec.decks[0]),
			p2_deck: tiles_to_log(&rec.decks[1]),
			p1_pick7: tiles_to_log(&rec.pick7[0]),
			p2_pick7: tiles_to_log(&rec.pick7[1]),
			p1_extend: tiles_to_log(&rec.extend[0]),
			p2_extend: tiles_to_log(&rec.extend[1]),
			p1_arch: default_mixed(),
			p2_arch: default_mixed(),
			draft: (rec.diagnostics != DraftDiagnostics::default()).then_some(rec.diagnostics),
		}
	}

	pub fn from_game(game: &Game) -> Option<Self> {
		game.setup_record().map(Self::from_record)
	}

	pub fn to_validated_record(&self, rules: &RuleSet) -> Result<crate::deck::SetupRecord, String> {
		self.to_validated_record_with_owned(rules, None)
	}

	pub fn to_validated_record_with_owned(
		&self,
		rules: &RuleSet,
		owned: Option<&[Vec<crate::owned::OwnedSlot>; 2]>,
	) -> Result<crate::deck::SetupRecord, String> {
		use crate::deck::{collections_for_setup, validate_draft};
		let mut record = self.to_record()?;
		if rules.is_pattern() {
			let decks = if let Some(owned) = owned {
				crate::owned::owned_decks(
					rules,
					record.starter_seeds.ok_or("owned draft missing starter seeds")?,
					owned,
				)?
			} else {
				collections_for_setup(rules, record.starter_seeds, record.deck_seed, &mut 1)
			};
			if record.decks != decks {
				return Err("setup does not match the seeded mixed collections".into());
			}
			for (i, deck) in decks.iter().enumerate() {
				if record.pick7[i].len() != 7 || record.extend[i].len() != 4 {
					return Err("expected seven picks and four extensions".into());
				}
				let mut bench = record.pick7[i].clone();
				bench.extend_from_slice(&record.extend[i]);
				let mut ids = std::collections::HashSet::new();
				if !bench.iter().all(|t| deck.contains(t) && ids.insert(t.id)) {
					return Err("foreign or duplicate tile in draft".into());
				}
				validate_draft(rules, &bench, &[])?;
			}
			record.refresh_bench_stats(rules);
			if Self::from_record(&record) != *self {
				return Err("draft tile data or totals do not match".into());
			}
		}
		Ok(record)
	}

	pub fn to_record(&self) -> Result<crate::deck::SetupRecord, String> {
		if self.deck_noise != 0 || !is_mixed(&self.p1_arch) || !is_mixed(&self.p2_arch) {
			return Err("expected mixed collections with zero noise".into());
		}
		Ok(crate::deck::SetupRecord {
			decks: [tiles_from_log(&self.p1_deck)?, tiles_from_log(&self.p2_deck)?],
			pick7: [tiles_from_log(&self.p1_pick7)?, tiles_from_log(&self.p2_pick7)?],
			extend: [tiles_from_log(&self.p1_extend)?, tiles_from_log(&self.p2_extend)?],
			strategy: PickStrategy::parse(&self.pick)?,
			deck_seed: self.deck_seed,
			starter_seeds: self.starter_seeds,
			diagnostics: self.draft.unwrap_or_default(),
		})
	}
}

impl OpeningLog {
	pub fn from_game(game: &Game) -> Self {
		Self {
			p1_bench: tiles_to_log(game.bench(Player::One)),
			p2_bench: tiles_to_log(game.bench(Player::Two)),
			p1_bag: tiles_to_log(game.bag(Player::One)),
			p2_bag: tiles_to_log(game.bag(Player::Two)),
			p1_tokens: game.budget_token_count(Player::One),
			p2_tokens: game.budget_token_count(Player::Two),
			control_ratchet: game.control_ratchet(),
			extra_turns_p1: game.extra_turns(Player::One),
			extra_turns_p2: game.extra_turns(Player::Two),
		}
	}
}

/// One applied action. `kind` is ADD/MOVE/SWAP/RECOVER; capture flags are outcomes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ActionLog {
	pub turn: u32,
	pub player: u8,
	pub kind: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub from: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub to: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub bench_index: Option<usize>,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub capture: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub self_capture: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub draws: u8,
	/// `bench` or `tokens`. Absent when the action captured nothing.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub capture_dest: Option<String>,
	/// One entry per simultaneous removal. Same dest on every entry.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub captures: Vec<CaptureEventLog>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub piece: Option<PieceRef>,
	/// Partner tile on a SWAP (the occupant of `to` before the exchange).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub partner: Option<PieceRef>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub partner_owner: Option<u8>,
	pub tokens: usize,
	pub budget: usize,
	#[serde(default, skip_serializing_if = "skip_zero_usize")]
	pub surplus: usize,
	/// Wall-time consumed on this ply. Absent on unclocked (historical) logs.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub elapsed_ms: Option<u64>,
	/// Minimax completed iterative-deepening depth this move. Absent for MCTS.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub mm_depth: u8,
	/// MCTS tree max depth this move (root = 0). Absent for minimax.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub mcts_max_depth: u8,
	/// Visit-weighted mean MCTS node depth this move, excluding the root.
	#[serde(default, skip_serializing_if = "skip_zero_f32")]
	pub mcts_avg_depth: f32,
	#[serde(default, skip_serializing_if = "skip_zero_f32")]
	pub root_entropy: f32,
	#[serde(default, skip_serializing_if = "skip_zero_f32")]
	pub root_eff_branch: f32,
	#[serde(default, skip_serializing_if = "skip_zero_f32")]
	pub root_top1_share: f32,
	#[serde(default, skip_serializing_if = "skip_zero_u16")]
	pub root_near_best_q: u16,
	#[serde(default, skip_serializing_if = "skip_zero_f32")]
	pub root_q_spread_top10: f32,
	#[serde(default, skip_serializing_if = "skip_zero_f32")]
	pub root_best_stability: f32,
	#[serde(default, skip_serializing_if = "skip_zero_u16")]
	pub root_legal: u16,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub crescent_saves: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub zs_bonuses: u8,
	/// Triggered arcs that changed the resolved extremum, counted once per printed arc.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub zs_score_changes: u8,
	/// Tiles that were overwhelmed before this action and are still on the
	/// board, no longer overwhelmed, afterwards.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub healed: u8,
	/// Overwhelmed tiles remaining on the board after this action.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub leftover_overwhelmed: u8,
	/// One-way control-cascade checkpoint after this action.
	#[serde(default = "default_control_ratchet")]
	pub control_ratchet: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub extra_turns_p1: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub extra_turns_p2: u8,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub extra_turn_active: bool,
	/// `mover` or `opponent` when this action awarded cascade turn gain.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub turn_gain: Option<String>,
	/// `mover` or `opponent` when this action awarded a ratchet.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub fight_gain: Option<String>,
	/// `fight`, `cascade`, or `both`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub ratchet_kind: Option<String>,
	/// Awarded ratchets after this action.
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub ratchet_count: u32,
	/// `first` or `later` when this action was the immediate post-ratchet reward.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub ratchet_tier: Option<String>,
	/// True when this action was taken as a consumed extra turn.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub played_as_extra: bool,
	/// True when this action was the immediate post-ratchet reward move.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub played_as_ratchet: bool,
	/// True when this action was one of a 2-2-1-1 opening pair.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub played_as_opening: bool,
	/// Graveyard sizes after the action (`--graveyard`). Omitted when both are empty.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p1_graveyard: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p2_graveyard: u8,
	/// Surround-flips this action. Absent/empty on older logs and when none flipped.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub flips: Vec<FlipLog>,
	/// Minimax/MCTS nodes consumed this ply. Absent on older logs.
	#[serde(default, skip_serializing_if = "skip_zero_u64")]
	pub search_nodes: u64,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub search_iters: u32,
	/// Wall-clock ms of this search ply. Never written to JSONL so `--jobs 1`
	/// and `--jobs 4` stay byte-identical; CLI/runtime stay in `run_meta.txt`.
	#[serde(default, skip_serializing)]
	pub search_ms: u64,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub search_truncated: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub search_fallback: bool,
	/// Pending hold owner (`1`/`2`) after this action.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_hold_player: Option<u8>,
	/// Threatened four- or five-site masks after this action.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub pattern_hold_masks: Vec<PatternHitLog>,
}

/// One surround-flip recorded after removals.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FlipLog {
	pub node: u8,
	pub tile_id: u32,
	pub from_owner: u8,
	pub to_owner: u8,
}

/// One captured tile: original owner and where it went.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CaptureEventLog {
	pub node: u8,
	pub tile_id: u32,
	pub owner: u8,
	pub dest: String,
	/// Some incident edge had a non-zero bead match or bead mismatch.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub bead_contrib: bool,
	/// Would not have been overwhelmed with the bead channel zeroed.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub bead_needed: bool,
	/// Fresh 2-ring ADD popped; a 1-bead neighbor was decisive.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub spawn_two_ring_single_bead: bool,
}

impl ActionLog {
	pub fn record(
		action: Action,
		piece: Option<Tile>,
		outcome: &ActionOutcome,
		game_after: &Game,
	) -> Self {
		let player = outcome.player;
		let (kind, from, to, bench_index) = match action {
			Action::Add { bench_index, node } => {
				("ADD".to_string(), None, Some(node), Some(bench_index))
			}
			Action::Move { from, to } => ("MOVE".to_string(), Some(from), Some(to), None),
			Action::Claim { node } => ("CLAIM".to_string(), None, Some(node), None),
			Action::Swap { from, to } => ("SWAP".to_string(), Some(from), Some(to), None),
			Action::Convert { node } => ("CONVERT".to_string(), None, Some(node), None),
			Action::Recover => ("RECOVER".to_string(), None, None, None),
			Action::Pass => ("PASS".to_string(), None, None, None),
		};
		let capture = outcome.removals.iter().filter(|r| r.tile.owner != player).count() as u8;
		let self_capture = outcome.removals.iter().filter(|r| r.tile.owner == player).count() as u8;
		let captures: Vec<CaptureEventLog> = outcome
			.removals
			.iter()
			.map(|r| CaptureEventLog {
				node: r.node,
				tile_id: r.tile.id,
				owner: player_num(r.tile.owner),
				dest: r.dest.name().to_string(),
				bead_contrib: r.bead_contrib,
				bead_needed: r.bead_needed,
				spawn_two_ring_single_bead: r.spawn_two_ring_single_bead,
			})
			.collect();
		let capture_dest = captures.first().map(|c| c.dest.clone());
		Self {
			turn: game_after.turn_count(),
			player: player_num(player),
			kind,
			from,
			to,
			bench_index,
			capture,
			self_capture,
			draws: outcome.draws,
			capture_dest,
			captures,
			piece: piece.map(PieceRef::from_tile),
			partner: None,
			partner_owner: None,
			tokens: game_after.budget_token_count(player),
			budget: game_after.budget(player),
			surplus: game_after.budget_surplus(player),
			elapsed_ms: None,
			mm_depth: 0,
			mcts_max_depth: 0,
			mcts_avg_depth: 0.0,
			root_entropy: 0.0,
			root_eff_branch: 0.0,
			root_top1_share: 0.0,
			root_near_best_q: 0,
			root_q_spread_top10: 0.0,
			root_best_stability: 0.0,
			root_legal: 0,
			crescent_saves: outcome.emblem.crescent_saves,
			zs_bonuses: outcome.emblem.zs_bonuses,
			zs_score_changes: outcome.emblem.zs_score_changes,
			healed: 0,
			leftover_overwhelmed: game_after.overwhelmed_nodes().len() as u8,
			control_ratchet: game_after.control_ratchet(),
			extra_turns_p1: game_after.extra_turns(Player::One),
			extra_turns_p2: game_after.extra_turns(Player::Two),
			extra_turn_active: game_after.extra_turn_active(),
			turn_gain: game_after.last_turn_gain().map(TurnGainKind::name).map(str::to_string),
			fight_gain: game_after.last_fight_gain().map(TurnGainKind::name).map(str::to_string),
			ratchet_kind: game_after.last_ratchet_kind().map(RatchetKind::name).map(str::to_string),
			ratchet_count: game_after.ratchet_count(),
			ratchet_tier: game_after
				.last_ratchet_tier()
				.filter(|_| game_after.last_played_as_ratchet_reward())
				.map(RatchetTier::name)
				.map(str::to_string),
			played_as_extra: game_after.last_played_as_extra(),
			played_as_ratchet: game_after.last_played_as_ratchet_reward(),
			played_as_opening: game_after.last_played_as_opening(),
			p1_graveyard: game_after.graveyard(Player::One).len().min(255) as u8,
			p2_graveyard: game_after.graveyard(Player::Two).len().min(255) as u8,
			flips: outcome
				.flips
				.iter()
				.map(|f| FlipLog {
					node: f.node,
					tile_id: f.tile_id,
					from_owner: player_num(f.from_owner),
					to_owner: player_num(f.to_owner),
				})
				.collect(),

			search_nodes: 0,
			search_iters: 0,
			search_ms: 0,
			search_truncated: false,
			search_fallback: false,
			pattern_hold_player: game_after.pattern_hold().map(|h| player_num(h.player)),
			pattern_hold_masks: game_after
				.pattern_hold()
				.map(|h| {
					h.masks
						.iter()
						.map(|m| PatternHitLog {
							player: player_num(h.player),
							family: m.family.id().to_string(),
							nodes: m.nodes(),
							provenance: m.provenance,
						})
						.collect()
				})
				.unwrap_or_default(),
		}
	}

	pub fn with_overwhelm_delta(mut self, healed: u8) -> Self {
		self.healed = healed;
		self
	}

	pub fn with_partner(mut self, tile: Tile) -> Self {
		self.partner_owner = Some(player_num(tile.owner));
		self.partner = Some(PieceRef::from_tile(tile));
		self
	}

	pub fn with_search(mut self, stats: crate::ai::SearchStats) -> Self {
		self.mm_depth = stats.depth;
		self.mcts_max_depth = stats.mcts_max_depth;
		self.mcts_avg_depth = stats.mcts_avg_depth;
		self.root_entropy = stats.root_entropy;
		self.root_eff_branch = stats.root_eff_branch;
		self.root_top1_share = stats.root_top1_share;
		self.root_near_best_q = stats.root_near_best_q;
		self.root_q_spread_top10 = stats.root_q_spread_top10;
		self.root_best_stability = stats.root_best_stability;
		self.root_legal = stats.root_legal;
		self.search_nodes = stats.nodes;
		self.search_iters = stats.iterations;
		self
	}

	pub fn with_search_meta(mut self, _search_ms: u64, truncated: bool, fallback: bool) -> Self {
		// Wall-clock search_ms is never stored: `--jobs 1` vs `--jobs 4` must match.
		self.search_ms = 0;
		self.search_truncated = truncated;
		self.search_fallback = fallback;
		self
	}

	pub fn to_action(&self) -> Result<Action, String> {
		match self.kind.as_str() {
			"ADD" => {
				let bench_index = self.bench_index.ok_or("ADD missing bench_index")?;
				let node = self.to.ok_or("ADD missing to")?;
				Ok(Action::Add { bench_index, node })
			}
			"MOVE" => {
				let from = self.from.ok_or("MOVE missing from")?;
				let to = self.to.ok_or("MOVE missing to")?;
				Ok(Action::Move { from, to })
			}
			"SWAP" => {
				let from = self.from.ok_or("SWAP missing from")?;
				let to = self.to.ok_or("SWAP missing to")?;
				Ok(Action::Swap { from, to })
			}
			"RECOVER" => Ok(Action::Recover),
			other => Err(format!("unknown action kind '{other}'")),
		}
	}

	pub fn tags(&self) -> Vec<&'static str> {
		let mut tags = Vec::new();
		match self.kind.as_str() {
			"ADD" => tags.push("ADD"),
			"MOVE" => tags.push("MOVE"),
			"SWAP" => tags.push("SWAP"),
			"RECOVER" => tags.push("RECOVER"),
			_ => {}
		}
		if self.capture > 0 {
			tags.push("capture");
		}
		if self.self_capture > 0 {
			tags.push("self-capture");
		}
		tags
	}
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LowValueLog {
	pub kind: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub winner: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub pair: Option<usize>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub by_piece_count: Option<bool>,
}

impl LowValueLog {
	pub fn from_resolution(res: LowValueResolution) -> Self {
		match res {
			LowValueResolution::Draw => {
				Self { kind: "draw".into(), winner: None, pair: None, by_piece_count: None }
			}
			LowValueResolution::Win { winner, pair, by_piece_count } => Self {
				kind: "win".into(),
				winner: Some(player_num(winner)),
				pair: Some(pair),
				by_piece_count: Some(by_piece_count),
			},
		}
	}
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct EndLog {
	pub status: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub reason: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub winner: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub low_value: Option<LowValueLog>,
	/// Ratcheted control target at game end (`2..=control_n` under cascade).
	/// Recorded so control wins are reconstructible by checkpoint.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub control_target: Option<u8>,
	/// `max(p1, p2)` of board + usable spawn budget at game end.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub max_mat: Option<u8>,
	/// Stored one-way ratchet at game end (stays put even if `max_mat <= 1`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub control_ratchet: Option<u8>,
	/// `immediate` for a unique-holder drop win, `hold` for `control_hold_turns`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub control_win_kind: Option<String>,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub turn_gain_awarded: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub turn_gain_mover: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub turn_gain_opponent: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub extra_turns_played: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub fight_gain_awarded: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub fight_gain_mover: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub fight_gain_opponent: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub ratchet_count: u32,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub ended_on_extra: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub ended_after_extra: bool,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub pattern_hits: Vec<PatternHitLog>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatternHitLog {
	pub player: u8,
	pub family: String,
	pub nodes: Vec<u8>,
	pub provenance: u8,
}

impl EndLog {
	pub fn from_status(status: GameStatus, low_value: Option<LowValueResolution>) -> Self {
		let (status, winner, reason) = match status {
			GameStatus::InProgress => ("in_progress", None, None),
			GameStatus::Won { winner, reason } => ("won", Some(player_num(winner)), Some(reason)),
			GameStatus::Draw { reason } => ("draw", None, Some(reason)),
		};
		Self {
			status: status.into(),
			winner,
			reason: reason.map(|r| end_reason_name(r).to_string()),
			low_value: low_value.map(LowValueLog::from_resolution),
			..Self::default()
		}
	}
	pub fn to_status(&self) -> Result<GameStatus, String> {
		match self.status.as_str() {
			"in_progress" => Ok(GameStatus::InProgress),
			"won" => {
				let winner = player_from_num(self.winner.ok_or("won missing winner")?)?;
				let reason = end_reason_parse(self.reason.as_deref().ok_or("won missing reason")?)?;
				Ok(GameStatus::Won { winner, reason })
			}
			"draw" => {
				let reason =
					end_reason_parse(self.reason.as_deref().ok_or("draw missing reason")?)?;
				Ok(GameStatus::Draw { reason })
			}
			other => Err(format!("unknown status '{other}'")),
		}
	}
}

/// Optional extra snapshot: board / bench / token stack at the end.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BoardPieceLog {
	pub node: u8,
	pub id: u32,
	pub dots: u8,
	pub n_rings: u8,
	pub normal_rings: u8,
	pub zag_rings: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub braid_rings: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub bead_rings: u8,
}

impl BoardPieceLog {
	fn from_placed(node: u8, tile: Tile) -> Self {
		Self {
			node,
			id: tile.id,
			dots: tile.dots,
			n_rings: tile.n_rings,
			normal_rings: tile.normal_ring_count(),
			zag_rings: tile.zag_ring_count(),
			braid_rings: tile.braid_ring_count(),
			bead_rings: tile.bead_ring_count(),
		}
	}
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TokenStackLog {
	pub tokens: usize,
	pub budget: usize,
	pub surplus: usize,
}

impl TokenStackLog {
	fn from_game(game: &Game, player: Player) -> Self {
		Self {
			tokens: game.budget_token_count(player),
			budget: game.budget(player),
			surplus: game.budget_surplus(player),
		}
	}
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FinalLog {
	pub p1_board: Vec<BoardPieceLog>,
	pub p2_board: Vec<BoardPieceLog>,
	pub p1_bench: Vec<TileLog>,
	pub p2_bench: Vec<TileLog>,
	pub p1_tokens: TokenStackLog,
	pub p2_tokens: TokenStackLog,
	#[serde(default = "default_control_ratchet")]
	pub control_ratchet: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub extra_turns_p1: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub extra_turns_p2: u8,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub extra_turn_active: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub ratchet_reward_active: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub ratchet_tier: Option<String>,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub ratchet_count: u32,
	/// Graveyard piles at game end (oldest first). Empty/absent on older logs
	/// and when both piles are empty. `#139` replay compares ids + owners.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub p1_graveyard: Vec<TileLog>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub p2_graveyard: Vec<TileLog>,
}

impl FinalLog {
	pub fn from_game(game: &Game) -> Self {
		let mut p1_board = Vec::new();
		let mut p2_board = Vec::new();
		for (node, tile) in game.tiles() {
			let piece = BoardPieceLog::from_placed(node, tile);
			if tile.owner == Player::One {
				p1_board.push(piece);
			} else {
				p2_board.push(piece);
			}
		}
		Self {
			p1_board,
			p2_board,
			p1_bench: tiles_to_log(game.bench(Player::One)),
			p2_bench: tiles_to_log(game.bench(Player::Two)),
			p1_tokens: TokenStackLog::from_game(game, Player::One),
			p2_tokens: TokenStackLog::from_game(game, Player::Two),
			control_ratchet: game.control_ratchet(),
			extra_turns_p1: game.extra_turns(Player::One),
			extra_turns_p2: game.extra_turns(Player::Two),
			extra_turn_active: game.extra_turn_active(),
			ratchet_reward_active: game.ratchet_reward_active(),
			ratchet_tier: game.active_ratchet_tier().map(RatchetTier::name).map(str::to_string),
			ratchet_count: game.ratchet_count(),
			p1_graveyard: tiles_to_log(game.graveyard(Player::One)),
			p2_graveyard: tiles_to_log(game.graveyard(Player::Two)),
		}
	}
}

/// One JSONL record: everything needed to reconstruct a game from the log alone.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GameLog {
	pub v: u32,
	pub game: u32,
	pub pairing: String,
	pub p1: String,
	pub p2: String,
	pub seed: u64,
	pub search_rng_seed: u64,
	pub think_ms: u64,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub budget_nodes: Option<u64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub budget_iters: Option<u32>,
	/// In-game work budget for P1 when it differs from search-pick (`budget_*`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub p1_budget_nodes: Option<u64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub p1_budget_iters: Option<u32>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub p2_budget_nodes: Option<u64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub p2_budget_iters: Option<u32>,
	pub scenario: String,
	pub rules: RulesLog,
	pub opening: OpeningLog,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub setup: Option<SetupLog>,
	pub turns: u32,
	pub end: EndLog,
	pub actions: Vec<ActionLog>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub final_state: Option<FinalLog>,
	/// `"5+0"` / `"2+1"`. Absent on unclocked (historical) logs.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub time_control: Option<String>,
	/// Final elapsed time if the side to move flagged before making a move.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub flag_elapsed_ms: Option<u64>,
	/// Historical matchup label for logs with a draft.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub deck_matchup: Option<String>,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub bead_contrib_captures: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub bead_needed_captures: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub spawn_two_ring_single_bead: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub crescent_saves: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub zs_bonuses: u32,
	/// Triggered arcs that changed the resolved extremum, counted once per printed arc.
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub zs_score_changes: u32,
	/// Mean minimax completed-ID depth over minimax moves in this game.
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub mm_depth_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub mm_depth_max: u8,
	/// Mean visit-weighted MCTS tree depth over MCTS moves in this game.
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub mcts_depth_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub mcts_depth_max: u8,
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub root_entropy_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub root_eff_branch_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub root_top1_share_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub root_near_best_q_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub root_q_spread_top10_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub root_best_stability_avg: f64,
	#[serde(default, skip_serializing_if = "skip_zero_f64")]
	pub root_legal_avg: f64,
	/// Search-lever label for P1 (empty on logs from before search profiles).
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub p1_search: String,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub p2_search: String,
	/// Exact CLI argv. Left empty on `apa-kan-bench` JSONL so `--jobs`
	/// cannot break jobs=1 vs jobs=4 identity; the runner writes argv to
	/// `run_meta.txt` and the text summary `# argv` line instead.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub argv: Vec<String>,
	/// Hex FNV-1a of P1's 27-tile collection (id-sorted). Absent on older logs.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub p1_collection_fp: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub p2_collection_fp: Option<String>,
	pub search_nodes_sum: u64,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub search_truncated: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub search_fallback: u32,
	/// Always 0 / omitted: wall-clock averages would break jobs identity.
	#[serde(default, skip_serializing)]
	pub search_ms_avg: f64,
	pub pattern_masks_fp: Option<String>,
}
impl GameLog {
	pub fn begin(
		game: u32,
		pairing: impl Into<String>,
		p1: impl Into<String>,
		p2: impl Into<String>,
		think_ms: u64,
		scenario: impl Into<String>,
		live: &Game,
	) -> Self {
		Self {
			v: SCHEMA_VERSION,
			game,
			pairing: pairing.into(),
			p1: p1.into(),
			p2: p2.into(),
			seed: live.seed(),
			search_rng_seed: search_rng_seed(live.seed()),
			think_ms,
			budget_nodes: None,
			budget_iters: None,
			p1_budget_nodes: None,
			p1_budget_iters: None,
			p2_budget_nodes: None,
			p2_budget_iters: None,
			scenario: scenario.into(),
			rules: RulesLog::from_rules(*live.rules()),
			opening: OpeningLog::from_game(live),
			setup: SetupLog::from_game(live),
			turns: 0,
			end: EndLog::from_status(GameStatus::InProgress, None),
			actions: Vec::new(),
			final_state: None,
			flag_elapsed_ms: None,
			time_control: live.clock().map(|c| c.time_control().name().to_string()),
			deck_matchup: live.setup_record().map(|_| "mixed vs mixed".into()),
			bead_contrib_captures: 0,
			bead_needed_captures: 0,
			spawn_two_ring_single_bead: 0,
			crescent_saves: 0,
			zs_bonuses: 0,
			zs_score_changes: 0,
			mm_depth_avg: 0.0,
			mm_depth_max: 0,
			mcts_depth_avg: 0.0,
			mcts_depth_max: 0,
			root_entropy_avg: 0.0,
			root_eff_branch_avg: 0.0,
			root_top1_share_avg: 0.0,
			root_near_best_q_avg: 0.0,
			root_q_spread_top10_avg: 0.0,
			root_best_stability_avg: 0.0,
			root_legal_avg: 0.0,
			p1_search: String::new(),
			p2_search: String::new(),
			argv: Vec::new(),
			p1_collection_fp: None,
			p2_collection_fp: None,
			search_nodes_sum: 0,
			search_truncated: 0,
			search_fallback: 0,
			search_ms_avg: 0.0,
			pattern_masks_fp: live.pattern_set().map(|set| format!("{:016x}", set.identity())),
		}
	}

	pub fn push_action(
		&mut self,
		action: Action,
		piece: Option<Tile>,
		outcome: &ActionOutcome,
		game_after: &Game,
	) {
		self.push_action_partner(action, piece, None, outcome, game_after);
	}

	pub fn push_action_partner(
		&mut self,
		action: Action,
		piece: Option<Tile>,
		partner: Option<Tile>,
		outcome: &ActionOutcome,
		game_after: &Game,
	) {
		let mut rec = ActionLog::record(action, piece, outcome, game_after);
		if let Some(p) = partner {
			rec = rec.with_partner(p);
		}
		self.actions.push(rec);
	}

	pub fn push_action_with_search(
		&mut self,
		action: Action,
		piece: Option<Tile>,
		outcome: &ActionOutcome,
		game_after: &Game,
		stats: crate::ai::SearchStats,
	) {
		self.push_action_with_search_partner(action, piece, None, outcome, game_after, stats);
	}

	pub fn push_action_with_search_partner(
		&mut self,
		action: Action,
		piece: Option<Tile>,
		partner: Option<Tile>,
		outcome: &ActionOutcome,
		game_after: &Game,
		stats: crate::ai::SearchStats,
	) {
		let mut rec = ActionLog::record(action, piece, outcome, game_after).with_search(stats);
		if let Some(p) = partner {
			rec = rec.with_partner(p);
		}
		self.actions.push(rec);
	}

	pub fn finish(&mut self, live: &Game, low_value: Option<LowValueResolution>) {
		self.turns = live.turn_count();
		self.end = EndLog::from_status(live.status(), low_value);
		if live.rules().control_wins_active() {
			self.end.control_target = live.cascade_control_target().or(Some(live.control_need()));
			self.end.control_ratchet = Some(live.control_ratchet());
		}
		let max_mat = live.max_material().min(u8::MAX as usize) as u8;
		self.end.max_mat = Some(max_mat);
		if matches!(live.status(), GameStatus::Won { reason: EndReason::Control, .. }) {
			self.end.control_win_kind =
				Some(if live.control_win_immediate() { "immediate".into() } else { "hold".into() });
		}
		self.end.turn_gain_awarded = live.turn_gain_awarded();
		self.end.turn_gain_mover = live.turn_gain_mover();
		self.end.turn_gain_opponent = live.turn_gain_opponent();
		self.end.extra_turns_played = live.extra_turns_played();
		self.end.fight_gain_awarded = live.fight_gain_awarded();
		self.end.fight_gain_mover = live.fight_gain_mover();
		self.end.fight_gain_opponent = live.fight_gain_opponent();
		self.end.ratchet_count = live.ratchet_count();
		self.end.ended_on_extra = live.ended_on_extra_turn();
		self.end.ended_after_extra = live.ended_after_extra_turn();
		if let Some(report) = live.pattern_report() {
			self.end.pattern_hits = report
				.hits
				.iter()
				.map(|h| PatternHitLog {
					player: player_num(h.player),
					family: h.mask.family.id().to_string(),
					nodes: h.mask.nodes(),
					provenance: h.mask.provenance,
				})
				.collect();
		}
		self.final_state = Some(FinalLog::from_game(live));
		let mut contrib = 0u32;
		let mut needed = 0u32;
		let mut spawn = 0u32;
		for act in &self.actions {
			for cap in &act.captures {
				if cap.bead_contrib {
					contrib += 1;
				}
				if cap.bead_needed {
					needed += 1;
				}
				if cap.spawn_two_ring_single_bead {
					spawn += 1;
				}
			}
		}
		self.bead_contrib_captures = contrib;
		self.bead_needed_captures = needed;
		self.spawn_two_ring_single_bead = spawn;
		self.crescent_saves = self.actions.iter().map(|a| u32::from(a.crescent_saves)).sum();
		self.zs_score_changes = self.actions.iter().map(|a| u32::from(a.zs_score_changes)).sum();
		self.zs_bonuses = self.actions.iter().map(|a| u32::from(a.zs_bonuses)).sum();
		let mut mm_sum = 0.0f64;
		let mut mm_n = 0u32;
		let mut mm_max = 0u8;
		let mut mcts_sum = 0.0f64;
		let mut mcts_n = 0u32;
		let mut mcts_max = 0u8;
		let mut ent = 0.0f64;
		let mut eff = 0.0f64;
		let mut top1 = 0.0f64;
		let mut near = 0.0f64;
		let mut qspread = 0.0f64;
		let mut stab = 0.0f64;
		let mut legal = 0.0f64;
		let mut spread_n = 0u32;
		for act in &self.actions {
			if act.mm_depth > 0 {
				mm_sum += f64::from(act.mm_depth);
				mm_n += 1;
				mm_max = mm_max.max(act.mm_depth);
			}
			if act.mcts_max_depth > 0 || act.mcts_avg_depth > 0.0 {
				mcts_sum += f64::from(act.mcts_avg_depth);
				mcts_n += 1;
				mcts_max = mcts_max.max(act.mcts_max_depth);
			}
			if act.root_legal > 0 || act.root_eff_branch > 0.0 {
				ent += f64::from(act.root_entropy);
				eff += f64::from(act.root_eff_branch);
				top1 += f64::from(act.root_top1_share);
				near += f64::from(act.root_near_best_q);
				qspread += f64::from(act.root_q_spread_top10);
				stab += f64::from(act.root_best_stability);
				legal += f64::from(act.root_legal);
				spread_n += 1;
			}
		}
		self.mm_depth_avg = if mm_n == 0 { 0.0 } else { mm_sum / f64::from(mm_n) };
		self.mm_depth_max = mm_max;
		self.mcts_depth_avg = if mcts_n == 0 { 0.0 } else { mcts_sum / f64::from(mcts_n) };
		self.mcts_depth_max = mcts_max;
		if spread_n == 0 {
			self.root_entropy_avg = 0.0;
			self.root_eff_branch_avg = 0.0;
			self.root_top1_share_avg = 0.0;
			self.root_near_best_q_avg = 0.0;
			self.root_q_spread_top10_avg = 0.0;
			self.root_best_stability_avg = 0.0;
			self.root_legal_avg = 0.0;
		} else {
			let n = f64::from(spread_n);
			self.root_entropy_avg = ent / n;
			self.root_eff_branch_avg = eff / n;
			self.root_top1_share_avg = top1 / n;
			self.root_near_best_q_avg = near / n;
			self.root_q_spread_top10_avg = qspread / n;
			self.root_best_stability_avg = stab / n;
			self.root_legal_avg = legal / n;
		}
		self.search_nodes_sum = self.actions.iter().map(|a| a.search_nodes).sum();
		self.search_truncated = self.actions.iter().filter(|a| a.search_truncated).count() as u32;
		self.search_fallback = self.actions.iter().filter(|a| a.search_fallback).count() as u32;
		let ms_n = self.actions.iter().filter(|a| a.search_ms > 0).count() as u32;
		self.search_ms_avg = if ms_n == 0 {
			0.0
		} else {
			self.actions.iter().map(|a| a.search_ms as f64).sum::<f64>() / f64::from(ms_n)
		};
		if let Some(setup) = &self.setup {
			self.p1_collection_fp = Some(collection_fingerprint(&setup.p1_deck));
			self.p2_collection_fp = Some(collection_fingerprint(&setup.p2_deck));
		} else {
			self.p1_collection_fp = Some(collection_fingerprint(&self.opening.p1_bench));
			self.p2_collection_fp = Some(collection_fingerprint(&self.opening.p2_bench));
		}
	}
}

/// Stable hex FNV-1a of a collection. Tiles are sorted by id so order in the
/// bag does not change the fingerprint. Color-capped sampling (#126) zeros
/// drift and therefore changes this value relative to the uncapped deal.
pub fn collection_fingerprint(tiles: &[TileLog]) -> String {
	let mut tiles: Vec<&TileLog> = tiles.iter().collect();
	tiles.sort_by_key(|t| t.id);
	let mut h: u64 = 0xcbf2_9ce4_8422_2325;
	for t in tiles {
		h = fnv1a64(h, u64::from(t.id));
		h = fnv1a64(h, u64::from(t.owner));
		h = fnv1a64(h, u64::from(t.dots));
		h = fnv1a64(h, u64::from(t.n_rings));
		h = fnv1a64(h, u64::from(t.weight));
		h = fnv1a64(h, fnv_str(&t.capture));
		h = fnv1a64(h, fnv_str(&t.emblem));
		for r in &t.rings {
			h = fnv1a64(h, fnv_str(&r.c));
			h = fnv1a64(h, u64::from(r.z));
			h = fnv1a64(h, u64::from(r.b));
			h = fnv1a64(h, u64::from(r.e));
		}
	}
	format!("{h:016x}")
}

fn fnv1a64(mut h: u64, v: u64) -> u64 {
	h ^= v;
	h = h.wrapping_mul(0x100_0000_01b3);
	h
}

fn fnv_str(s: &str) -> u64 {
	let mut h: u64 = 0xcbf2_9ce4_8422_2325;
	for b in s.as_bytes() {
		h = fnv1a64(h, u64::from(*b));
	}
	h
}

pub fn low_value_of(game: &Game) -> Option<LowValueResolution> {
	match game.status() {
		GameStatus::Won { reason: EndReason::LowValue, .. }
		| GameStatus::Draw { reason: EndReason::LowValue } => Some(game.low_value_resolution()),
		_ => None,
	}
}

/// Rebuild a game from a log's opening deal, bags, rules, and action list.
pub fn replay(log: &GameLog) -> Result<Game, String> {
	Ok(replay_center_captures(log)?.0)
}

/// Opening position of `log` (deal, bags, tokens) before any action.
fn recording_rules(log: &GameLog) -> Result<RuleSet, String> {
	if log.v != SCHEMA_VERSION {
		return Err(format!("unsupported log schema v={}", log.v));
	}
	let rules = log.rules.to_rules()?;
	if !rules.is_pattern() {
		return Err("v3 recordings require Developed rules".into());
	}
	for action in &log.actions {
		action.to_action()?;
	}
	Ok(rules)
}

pub fn start_from_log(log: &GameLog) -> Result<Game, String> {
	let rules = recording_rules(log)?;
	let setup = log.setup.as_ref().ok_or("missing Developed setup")?;
	let mut game = Game::from_setup_record(rules, log.seed, setup.to_validated_record(&rules)?);
	if OpeningLog::from_game(&game) != log.opening {
		return Err("opening does not match validated draft".into());
	}
	if let Some(name) = &log.time_control {
		game.set_time_control(TimeControl::parse(name)?);
	}
	if game.pattern_set().map(|set| format!("{:016x}", set.identity())) != log.pattern_masks_fp {
		return Err("pattern set identity mismatch".into());
	}
	Ok(game)
}

/// Replay `log`, counting opponent and self-captures at the origin.
///
/// Returns `(replayed game, opponent tiles popped at center, own tiles popped
/// at center)`.
pub fn replay_center_captures(log: &GameLog) -> Result<(Game, u32, u32), String> {
	let mut game = start_from_log(log)?;
	let center = game.board().center();
	let mut opp = 0u32;
	let mut slf = 0u32;
	for (i, act) in log.actions.iter().enumerate() {
		let action = act.to_action().map_err(|e| format!("action {i}: {e}"))?;
		let player = game.current_player();
		if log.time_control.is_some() {
			let elapsed = act
				.elapsed_ms
				.ok_or_else(|| format!("action {i}: clocked log missing elapsed_ms"))?;
			if game
				.apply_elapsed(player, elapsed)
				.map_err(|e| format!("action {i} clock: {e}"))?
				== ClockTick::Flagged
			{
				return Err(format!("action {i}: recorded move after flag fall"));
			}
		} else if act.elapsed_ms.is_some() {
			return Err(format!("action {i}: elapsed time in unclocked game"));
		}
		let outcome = game.apply(action).map_err(|e| format!("action {i} apply: {e}"))?;
		if log.time_control.is_some() && game.last_turn_completed() {
			game.credit_increment(player);
		}
		for rem in &outcome.removals {
			if rem.node != center {
				continue;
			}
			if rem.tile.owner != player {
				opp += 1;
			} else {
				slf += 1;
			}
		}
	}
	if let Some(elapsed) = log.flag_elapsed_ms {
		if game.apply_elapsed(game.current_player(), elapsed)? != ClockTick::Flagged {
			return Err("flag event did not exhaust the clock".into());
		}
	}
	Ok((game, opp, slf))
}

/// Compare terminal physics: status, turns, board, benches, bags, token stacks.
pub fn assert_same_terminal(live: &Game, replayed: &Game) -> Result<(), String> {
	if live.status() != replayed.status() {
		return Err(format!("status {:?} vs {:?}", live.status(), replayed.status()));
	}
	if live.turn_count() != replayed.turn_count() {
		return Err(format!("turns {} vs {}", live.turn_count(), replayed.turn_count()));
	}
	let live_tiles: Vec<_> = live.tiles().collect();
	let replay_tiles: Vec<_> = replayed.tiles().collect();
	if live_tiles != replay_tiles {
		return Err(format!("board {live_tiles:?} vs {replay_tiles:?}"));
	}
	for p in [Player::One, Player::Two] {
		if live.remaining_ms(p) != replayed.remaining_ms(p) {
			return Err("replayed clock mismatch".into());
		}
		if live.graveyard(p) != replayed.graveyard(p)
			|| live.pattern_hold() != replayed.pattern_hold()
			|| live.pattern_report() != replayed.pattern_report()
		{
			return Err("FIFO or pattern state mismatch".into());
		}
		if live.bench(p) != replayed.bench(p) {
			return Err(format!("{} bench mismatch", p.label()));
		}
		if live.bag(p) != replayed.bag(p) {
			return Err(format!("{} bag mismatch", p.label()));
		}
		if live.budget(p) != replayed.budget(p)
			|| live.budget_token_count(p) != replayed.budget_token_count(p)
			|| live.budget_surplus(p) != replayed.budget_surplus(p)
		{
			return Err(format!(
				"{} tokens live={{n={} budget={} surplus={}}} replay={{n={} budget={} surplus={}}}",
				p.label(),
				live.budget_token_count(p),
				live.budget(p),
				live.budget_surplus(p),
				replayed.budget_token_count(p),
				replayed.budget(p),
				replayed.budget_surplus(p)
			));
		}
		if live.budget_tokens(p) != replayed.budget_tokens(p) {
			return Err(format!("{} token-stack identity mismatch", p.label()));
		}
	}
	Ok(())
}

/// Compare a replayed game to the log's recorded end status, turns, board,
/// and benches. Used when the original live `Game` is gone.
pub fn assert_same_terminal_status_and_board(log: &GameLog, replayed: &Game) -> Result<(), String> {
	let mut check = log.clone();
	check.finish(replayed, low_value_of(replayed));
	if check.end != log.end || check.turns != log.turns {
		return Err(format!(
			"outcome mismatch at turn {} vs logged {}: {:?} vs {:?}",
			check.turns, log.turns, check.end, log.end
		));
	}
	if check.final_state != log.final_state {
		return Err("final board, bench, tokens or FIFO mismatch".into());
	}
	Ok(())
}
pub fn encode_jsonl(logs: &[GameLog]) -> Result<String, String> {
	let mut out = String::new();
	for log in logs {
		recording_rules(log)?;
		let line = serde_json::to_string(log).map_err(|e| e.to_string())?;
		out.push_str(&line);
		out.push('\n');
	}
	Ok(out)
}

/// Gzip the JSONL. Default compression; byte-for-byte gzip is not a
/// replay input — decode and compare `GameLog`s instead.
pub fn encode_jsonl_gz(logs: &[GameLog]) -> Result<Vec<u8>, String> {
	use std::io::Write;
	let body = encode_jsonl(logs)?;
	let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
	enc.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
	enc.finish().map_err(|e| e.to_string())
}

pub fn decode_jsonl(text: &str) -> Result<Vec<GameLog>, String> {
	let mut out = Vec::new();
	for (i, line) in text.lines().enumerate() {
		let line = line.trim();
		if line.is_empty() {
			continue;
		}
		#[derive(Deserialize)]
		struct Version {
			v: u32,
		}
		let version: Version =
			serde_json::from_str(line).map_err(|e| format!("jsonl line {}: {e}", i + 1))?;
		if version.v != SCHEMA_VERSION {
			return Err(format!(
				"unsupported JSONL schema v{}; use its original revision",
				version.v
			));
		}
		let log: GameLog =
			serde_json::from_str(line).map_err(|e| format!("jsonl line {}: {e}", i + 1))?;
		recording_rules(&log).map_err(|e| format!("jsonl line {}: {e}", i + 1))?;
		out.push(log);
	}
	Ok(out)
}

pub fn decode_jsonl_gz(bytes: &[u8]) -> Result<Vec<GameLog>, String> {
	use std::io::Read;
	let mut dec = flate2::read::GzDecoder::new(bytes);
	let mut text = String::new();
	dec.read_to_string(&mut text).map_err(|e| e.to_string())?;
	decode_jsonl(&text)
}

/// True when `path` should be gzip-compressed (`.gz` / `.jsonl.gz`).
pub fn path_is_gzip(path: &std::path::Path) -> bool {
	path.extension().is_some_and(|ext| ext == "gz")
}

/// Sibling of a summary `.txt`: `foo.txt` → `foo.jsonl.gz`.
pub fn default_games_log_path(summary: &std::path::Path) -> std::path::PathBuf {
	summary.with_extension("jsonl.gz")
}

/// Piece looked up *before* `apply`, so ADD still sees the bench slot.
pub fn piece_for_action(game: &Game, action: Action) -> Option<Tile> {
	match action {
		Action::Add { bench_index, .. } => {
			game.bench(game.current_player()).get(bench_index).copied()
		}
		Action::Move { from, .. } => game.tile_at(from),
		Action::Claim { node } => game.tile_at(node),
		Action::Swap { from, .. } => game.tile_at(from),
		Action::Convert { node } => game.tile_at(node),
		Action::Recover => game.graveyard(game.current_player()).first().copied(),
		Action::Pass => None,
	}
}

/// Partner tile looked up *before* `apply` (occupant of SWAP `to`).
pub fn partner_for_action(game: &Game, action: Action) -> Option<Tile> {
	match action {
		Action::Swap { to, .. } => game.tile_at(to),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::ai::{Actor, Searcher};
	use rand::rngs::StdRng;
	use rand::SeedableRng;
	use std::time::Duration;

	fn play_to_log(
		rules: RuleSet,
		seed: u64,
		p1: Actor,
		p2: Actor,
		think: Duration,
		max_turns: u32,
	) -> (Game, GameLog) {
		let mut game = Game::new(rules, seed);
		let mut log = GameLog::begin(
			1,
			format!("{} vs {}", p1.name(), p2.name()),
			p1.name(),
			p2.name(),
			think.as_millis() as u64,
			"default",
			&game,
		);
		let mut rng = StdRng::seed_from_u64(search_rng_seed(seed));
		let mut s1 = Searcher::new();
		let mut s2 = Searcher::new();
		let mut guard = 0u32;
		loop {
			if game.status().is_over() {
				break;
			}
			guard += 1;
			if guard > max_turns {
				break;
			}
			let actor = match game.current_player() {
				Player::One => p1,
				Player::Two => p2,
			};
			let searcher = match game.current_player() {
				Player::One => &mut s1,
				Player::Two => &mut s2,
			};
			let action = searcher.choose(&game, actor, &mut rng, think);
			let piece = piece_for_action(&game, action);
			let partner = partner_for_action(&game, action);
			match game.apply(action) {
				Ok(outcome) => {
					log.push_action_partner(action, piece, partner, &outcome, &game);
				}
				Err(_) => {
					let fallback = game.legal_actions().into_iter().next().unwrap_or(Action::Pass);
					let piece = piece_for_action(&game, fallback);
					let partner = partner_for_action(&game, fallback);
					if let Ok(outcome) = game.apply(fallback) {
						log.push_action_partner(fallback, piece, partner, &outcome, &game);
					}
					break;
				}
			}
			s1.advance(&game);
			s2.advance(&game);
		}
		log.finish(&game, low_value_of(&game));
		(game, log)
	}

	fn required_keys() -> &'static [&'static str] {
		&[
			"v",
			"game",
			"pairing",
			"p1",
			"p2",
			"seed",
			"search_rng_seed",
			"think_ms",
			"scenario",
			"rules",
			"opening",
			"setup",
			"turns",
			"end",
			"actions",
		]
	}

	#[test]
	fn jsonl_roundtrip_keeps_required_fields() {
		let rules = RuleSet::default();
		let (_live, log) =
			play_to_log(rules, 7, Actor::Random, Actor::Greedy, Duration::from_millis(1), 24);
		let jsonl = encode_jsonl(std::slice::from_ref(&log)).unwrap();
		assert_eq!(jsonl.lines().count(), 1);
		for key in required_keys() {
			assert!(jsonl.contains(&format!("\"{key}\"")), "missing {key} in {jsonl}");
		}
		let parsed = decode_jsonl(&jsonl).unwrap();
		assert_eq!(parsed.len(), 1);
		assert_eq!(parsed[0], log);
		assert_eq!(parsed[0].v, SCHEMA_VERSION);
		assert_eq!(parsed[0].rules.to_rules().unwrap().bag_size, 11);
		assert_eq!(parsed[0].rules.to_rules().unwrap().deck_size, crate::game::BAG_SIZE as u8);
		assert!(!parsed[0].rules.to_rules().unwrap().capture_draw_on_move);
		assert_eq!(parsed[0].opening.p1_bench.len(), 11);
		assert_eq!(parsed[0].opening.p1_bench.len(), parsed[0].opening.p2_bench.len());
		assert_eq!(parsed[0].opening.p1_bag.len(), 16);
		assert_eq!(parsed[0].opening.p2_bag.len(), 16);
		let setup = parsed[0].setup.as_ref().expect("setup log");
		assert_eq!(setup.p1_deck.len(), 27);
		assert_eq!(setup.p1_pick7.len(), 7);
		assert_eq!(setup.p1_extend.len(), 4);
		assert!(!parsed[0].actions.is_empty() || parsed[0].turns == 0);
	}

	#[test]
	fn action_kinds_are_the_four_live_actions_with_capture_flags() {
		let rules = RuleSet::default();
		let (_live, log) =
			play_to_log(rules, 3, Actor::Greedy, Actor::Greedy, Duration::from_millis(1), 80);
		assert!(!log.actions.is_empty());
		for act in &log.actions {
			assert!(
				matches!(act.kind.as_str(), "ADD" | "MOVE" | "SWAP" | "RECOVER"),
				"unexpected kind {}",
				act.kind
			);
			match act.kind.as_str() {
				"ADD" => {
					assert!(act.bench_index.is_some());
					assert!(act.to.is_some());
					assert!(act.piece.is_some());
				}
				"MOVE" | "SWAP" => {
					assert!(act.from.is_some());
					assert!(act.to.is_some());
					assert!(act.piece.is_some());
					let piece = act.piece.as_ref().unwrap();
					assert_eq!(
						piece.n_rings,
						piece.normal_rings + piece.zag_rings + piece.braid_rings + piece.bead_rings
					);
					if act.kind == "SWAP" {
						assert_eq!(piece.n_rings, 1);
						assert!(act.partner.is_some());
						assert!(act.partner_owner.is_some());
					}
				}
				"RECOVER" => {
					assert!(act.from.is_none());
					assert!(act.to.is_none());
				}
				_ => unreachable!(),
			}
			let tags = act.tags();
			if act.capture > 0 {
				assert!(tags.contains(&"capture"));
			}
			if act.self_capture > 0 {
				assert!(tags.contains(&"self-capture"));
			}
		}
	}

	#[test]
	fn replay_from_log_matches_live_random_game() {
		let rules = RuleSet::default();
		let (live, log) =
			play_to_log(rules, 11, Actor::Random, Actor::Random, Duration::from_millis(1), 60);
		let jsonl = encode_jsonl(std::slice::from_ref(&log)).unwrap();
		let parsed = decode_jsonl(&jsonl).unwrap();
		let replayed = replay(&parsed[0]).expect("replay");
		assert_same_terminal(&live, &replayed).unwrap();
		assert_eq!(replayed.status(), parsed[0].end.to_status().unwrap());
		assert_eq!(replayed.turn_count(), parsed[0].turns);
	}

	#[test]
	fn replay_from_log_matches_live_greedy_game() {
		let rules = RuleSet::default();
		let (live, log) =
			play_to_log(rules, 1, Actor::Greedy, Actor::Greedy, Duration::from_millis(1), 80);
		let replayed = replay(&log).expect("replay");
		assert_same_terminal(&live, &replayed).unwrap();
		if let Some(final_state) = &log.final_state {
			assert_eq!(final_state.p1_tokens.budget, live.budget(Player::One));
			assert_eq!(final_state.p2_tokens.surplus, live.budget_surplus(Player::Two));
			let p1_n = live.tiles().filter(|(_, t)| t.owner == Player::One).count();
			assert_eq!(final_state.p1_board.len(), p1_n);
		}
	}

	#[test]
	fn replay_scripted_first_legal_actions() {
		let rules = RuleSet::default();
		let mut live = Game::new(rules, 42);
		let mut log =
			GameLog::begin(3, "scripted vs scripted", "scripted", "scripted", 0, "default", &live);
		for _ in 0..12 {
			if live.status().is_over() {
				break;
			}
			let action = live.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			let piece = piece_for_action(&live, action);
			let outcome = live.apply(action).unwrap();
			log.push_action(action, piece, &outcome, &live);
		}
		log.finish(&live, low_value_of(&live));
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains('\n'));
		let parsed: GameLog = serde_json::from_str(&json).unwrap();
		let replayed = replay(&parsed).unwrap();
		assert_same_terminal(&live, &replayed).unwrap();
		assert_eq!(parsed.seed, 42);
		assert_eq!(parsed.search_rng_seed, search_rng_seed(42));
		assert_eq!(parsed.rules.to_rules().unwrap(), rules);
	}

	#[test]
	fn low_value_end_fields_roundtrip() {
		let res = LowValueResolution::Win { winner: Player::Two, pair: 1, by_piece_count: true };
		let end = EndLog::from_status(
			GameStatus::Won { winner: Player::Two, reason: EndReason::LowValue },
			Some(res),
		);
		let json = serde_json::to_string(&end).unwrap();
		assert!(json.contains("\"low_value\""));
		assert!(json.contains("\"pair\":1"));
		assert!(json.contains("\"by_piece_count\":true"));
		let parsed: EndLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed, end);
		assert_eq!(
			parsed.to_status().unwrap(),
			GameStatus::Won { winner: Player::Two, reason: EndReason::LowValue }
		);
		let lv = parsed.low_value.unwrap();
		assert_eq!(lv.kind, "win");
		assert_eq!(lv.winner, Some(2));
		assert_eq!(lv.pair, Some(1));
		assert_eq!(lv.by_piece_count, Some(true));
	}

	#[test]
	fn only_recognized_rules_roundtrip() {
		for r in [RuleSet::legacy_control(), RuleSet::developed_c(), RuleSet::default()] {
			let mut doc = serde_json::to_value(RulesLog::from_rules(r)).unwrap();
			assert_eq!(RulesLog(doc.clone()).to_rules().unwrap(), r);
			doc["turn_limit"] = 100.into();
			assert!(RulesLog(doc).to_rules().is_err());
		}
	}

	#[test]
	fn mixed_setup_metadata_is_canonical_for_both_rulesets() {
		for rules in [RuleSet::legacy_control(), RuleSet::developed_c(), RuleSet::default()] {
			let setup = SetupLog::from_game(&Game::new(rules, 42)).unwrap();
			let json = serde_json::to_value(setup).unwrap();
			assert_eq!(json["deck_noise"], 0);
			assert!(json.get("p1_arch").is_none() && json.get("p2_arch").is_none());
			for (field, value) in [
				("deck_noise", 1.into()),
				("p1_arch", "braid".into()),
				("p2_arch", "default".into()),
			] {
				let mut altered = json.clone();
				altered[field] = value;
				let log: SetupLog = serde_json::from_value(altered).unwrap();
				assert!(log.to_validated_record(&rules).is_err());
			}
		}
	}

	#[test]
	fn reject_foreign_and_duplicate_draft_tiles() {
		let rules = RuleSet::default();
		let mut setup = SetupLog::from_game(&Game::new(rules, 42)).unwrap();
		setup.to_validated_record(&rules).unwrap();
		setup.p1_extend[0] = setup.p1_pick7[0].clone();
		assert!(setup.to_validated_record(&rules).is_err());
		setup.p1_extend[0] = setup.p2_extend[0].clone();
		assert!(setup.to_validated_record(&rules).is_err());
	}

	#[test]
	fn finish_records_cascade_turn_gain() {
		use crate::game::{Action, Game};

		let (mut game, dest) = Game::cascade_turn_gain_mover_add_drop();
		let mut log = GameLog::begin(1, "t", "a", "b", 0, "default", &game);
		assert!(game.rules().cascade_turn_gain);
		assert!(log.rules.to_rules().is_err(), "a modified fixture cannot be replayed as v1");
		let action = Action::Add { bench_index: 0, node: dest };
		let outcome = game.apply(action).unwrap();
		log.push_action(action, None, &outcome, &game);
		log.finish(&game, None);
		assert_eq!(log.actions[0].turn_gain.as_deref(), Some("mover"));
		assert!(log.actions[0].extra_turn_active);
		assert_eq!(log.end.turn_gain_awarded, 1);
		assert_eq!(log.end.turn_gain_mover, 1);
		assert_eq!(log.end.turn_gain_opponent, 0);
		assert_eq!(log.end.extra_turns_played, 1);
		assert_eq!(log.final_state.as_ref().map(|s| s.extra_turn_active), Some(true));
	}

	#[test]
	fn finish_records_control_target_and_max_mat() {
		use crate::game::{Game, Player, TileColor};

		let mut game = Game::empty(RuleSet::legacy_control());
		let center = game.board().center();
		let inner = game.board().inner_ring().to_vec();
		let occupant = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(center, occupant);
		for &node in inner.iter().take(3) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		game.set_budget_tokens(Player::One, Vec::new());
		game.set_budget_tokens(Player::Two, Vec::new());
		game.evaluate_turn_end_for_test(Player::One);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
		let mut log = GameLog::begin(1, "t", "a", "b", 0, "default", &game);
		log.finish(&game, None);
		assert_eq!(log.end.control_target, Some(4));
		assert_eq!(log.end.max_mat, Some(4));
		assert_eq!(log.end.control_ratchet, Some(4));
		assert_eq!(log.end.control_win_kind.as_deref(), Some("hold"));
		assert_eq!(log.end.reason.as_deref(), Some("control"));
	}

	#[test]
	fn finish_records_immediate_control_drop_win() {
		use crate::game::{Action, Game};

		let (mut game, extra) = Game::cascade_unique_holder_drop_position(3);
		assert_eq!(game.control_ratchet(), 5);
		let mut log = GameLog::begin(1, "t", "a", "b", 0, "default", &game);
		assert_eq!(log.opening.control_ratchet, 5);
		game.apply(Action::Claim { node: extra }).unwrap();
		log.finish(&game, None);
		assert!(game.control_win_immediate());
		assert_eq!(log.end.control_target, Some(4));
		assert_eq!(log.end.control_ratchet, Some(4));
		assert_eq!(log.end.control_win_kind.as_deref(), Some("immediate"));
		assert_eq!(log.end.reason.as_deref(), Some("control"));
		assert_eq!(log.end.winner, Some(1));
		assert_eq!(log.final_state.as_ref().map(|s| s.control_ratchet), Some(4));
	}

	#[test]
	fn jsonl_records_capture_dest_per_removal() {
		use crate::game::{Action, CaptureDest, CaptureMark, Game, Player, TileColor};

		let mut game = Game::empty(RuleSet::legacy_control());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let land = nbs[0];
		let from = *game
			.board()
			.neighbors(land)
			.iter()
			.find(|n| **n != spawn && !nbs.contains(n))
			.unwrap_or(&nbs[2]);
		let victim = game.alloc_tile(Player::Two, TileColor::Green, 1, 1);
		game.place_tile(spawn, victim);
		let helper = game.alloc_rings(
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			3,
			1,
		);
		game.place_tile(nbs[1], helper);
		let mover = game
			.alloc_tile(Player::One, TileColor::Blue, 3, 1)
			.with_capture(CaptureMark::Dot);
		game.place_tile(from, mover);
		game.set_current(Player::One);
		let mut log = GameLog::begin(1, "t", "g", "g", 0, "default", &game);
		let action = Action::Move { from, to: land };
		let piece = piece_for_action(&game, action);
		let outcome = game.apply(action).unwrap();
		log.push_action(action, piece, &outcome, &game);
		log.finish(&game, None);
		let act = log.actions.last().unwrap();
		assert_eq!(act.capture_dest.as_deref(), Some("bench"));
		assert!(!act.captures.is_empty());
		assert!(act.captures.iter().all(|c| c.dest == "bench"));
		assert!(outcome.removals.iter().all(|r| r.dest == CaptureDest::Bench));
	}

	#[test]
	fn v3_rejects_legacy_overrides_and_claims() {
		let (_, mut log) = play_to_log(
			RuleSet::default(),
			1,
			Actor::Random,
			Actor::Random,
			Duration::from_millis(1),
			1,
		);
		let check = |g: &GameLog| {
			assert!(encode_jsonl(std::slice::from_ref(g)).is_err());
			assert!(decode_jsonl(&serde_json::to_string(g).unwrap()).is_err());
			assert!(start_from_log(g).is_err());
		};
		let mut other = log.clone();
		other.rules = RulesLog::from_rules(RuleSet::legacy_control());
		other.pattern_masks_fp = None;
		check(&other);
		for kind in ["CLAIM", "CONVERT", "PASS"] {
			log.actions[0].kind = kind.into();
			check(&log);
		}
	}

	#[test]
	fn clocked_jsonl_replay_matches_live_remaining_and_status() {
		let mut live = Game::new(RuleSet::default(), 1).with_time_control(TimeControl::TwoPlusOne);
		let mut log = GameLog::begin(1, "t", "g", "g", 0, "default", &live);
		assert_eq!(log.time_control.as_deref(), Some("2+1"));
		let action = live.legal_actions().into_iter().next().expect("opening action");
		let piece = piece_for_action(&live, action);
		let outcome = live.apply_timed(action, 2_500).unwrap();
		log.push_action(action, piece, &outcome, &live);
		log.actions.last_mut().unwrap().elapsed_ms = Some(2_500);
		log.finish(&live, None);
		let replayed = replay(&log).expect("clocked replay");
		assert_eq!(replayed.status(), live.status());
		assert_eq!(replayed.remaining_ms(Player::One), live.remaining_ms(Player::One));
		assert_eq!(replayed.remaining_ms(Player::One), Some(120_000 - 2_500 + 1_000));
		assert_eq!(replayed.remaining_ms(Player::Two), Some(120_000));
	}

	#[test]
	fn clocked_flag_replay_does_not_invent_an_action() {
		let mut live = Game::new(RuleSet::default(), 1).with_time_control(TimeControl::TwoPlusOne);
		let mut log = GameLog::begin(1, "t", "g", "g", 0, "default", &live);
		assert_eq!(live.apply_elapsed(Player::One, 120_001).unwrap(), ClockTick::Flagged);
		log.flag_elapsed_ms = Some(120_001);
		log.finish(&live, None);
		assert!(log.actions.is_empty());
		assert_same_terminal(&live, &replay(&log).unwrap()).unwrap();
		log.flag_elapsed_ms = Some(120_000);
		assert!(replay(&log).is_err());
	}

	#[test]
	fn reject_pre_consolidation_logs() {
		assert!(decode_jsonl(r#"{"v":1}"#).unwrap_err().contains("original revision"));
	}
	#[test]
	fn default_games_log_path_is_jsonl_gz_sibling() {
		let p =
			std::path::Path::new("apa-kan/game/benchmark_results/low_value_pairs_deck11_on.txt");
		assert_eq!(
			default_games_log_path(p),
			std::path::PathBuf::from(
				"apa-kan/game/benchmark_results/low_value_pairs_deck11_on.jsonl.gz"
			)
		);
		assert!(path_is_gzip(&default_games_log_path(p)));
		assert!(!path_is_gzip(std::path::Path::new("out.jsonl")));
	}
}

#[cfg(test)]
mod pattern_replay {
	use super::*;
	use crate::bench_log;
	use crate::RuleSet;
	use rand::{rngs::StdRng, Rng, SeedableRng};

	#[test]
	fn search_and_jsonl_restore_identical_pending_masks_and_history() {
		let mut rng = StdRng::seed_from_u64(157);
		let rules = RuleSet::default();
		let mut seen = false;
		for seed in 0..30 {
			let mut game = Game::new(rules, seed);
			let mut log = GameLog::begin(1, "fixture", "random", "random", 0, "default", &game);
			while !game.status().is_over() {
				let legal = game.legal_actions();
				// Prefer developing a formation over wandering inside home.
				let player = game.current_player();
				let action = legal
					.into_iter()
					.max_by_key(|&a| {
						let mut next = game.clone();
						next.apply(a).unwrap();
						let occupied = next.pattern_occupancy(player);
						let progress = next
							.pattern_set()
							.unwrap()
							.masks(player)
							.iter()
							.map(|m| m.owned_count(occupied))
							.max()
							.unwrap();
						(
							next.pattern_hold().is_some(),
							progress,
							occupied.count_ones(),
							rng.gen_range(0..1000000),
						)
					})
					.unwrap();
				let mut child = game.clone();
				child.apply_search(action).unwrap();
				let piece = bench_log::piece_for_action(&game, action);
				let partner = bench_log::partner_for_action(&game, action);
				let outcome = game.apply(action).unwrap();
				log.push_action_partner(action, piece, partner, &outcome, &game);
				assert_eq!(child.status(), game.status());
				assert_eq!(child.pattern_hold(), game.pattern_hold());
				assert_eq!(child.pattern_report(), game.pattern_report());
				assert_eq!(child.repetition_hash(), game.repetition_hash());
				assert_eq!(child.position_history(), game.position_history());
				if game.pattern_hold().is_some() && !game.status().is_over() {
					log.finish(&game, None);
					let json = bench_log::encode_jsonl(&[log]).unwrap();
					let saved = bench_log::decode_jsonl(&json).unwrap();
					let mut prefix = saved[0].clone();
					prefix.actions.pop();
					let mut restored = replay(&prefix).unwrap();
					restored.apply(action).unwrap();
					let reopened = replay(&saved[0]).unwrap();
					for copy in [restored, reopened] {
						assert_eq!(copy.pattern_hold(), game.pattern_hold());
						assert_eq!(copy.position_history(), game.position_history());
						assert_eq!(
							copy.pattern_hold_break_actions(),
							game.pattern_hold_break_actions()
						);
					}
					seen = true;
					break;
				}
			}
			if seen {
				break;
			}
		}
		assert!(seen);
	}
}
