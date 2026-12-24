//! Compact per-game benchmark logs: JSONL records that replay a game exactly.

use serde::{Deserialize, Serialize};

use crate::clock::{ClockTick, TimeControl};
use crate::deck::{DeckArchetype, DraftDiagnostics, PickStrategy};
use crate::game::{
	color_drift_diagonal, color_drift_diagonal_value, color_drift_zero, Action, ActionOutcome,
	BeadScoring, BlockerBlocks, BraidFailMismatch, BraidScoring, BudgetToken, CaptureMark,
	CaptureMode, ChannelMode, ColorDrift, Emblem, EmblemWeights, EndReason, EndgameRule, Game,
	GameStatus, HopWeightCmp, InsufficientTilesLoss, LowValueResolution, MustAdd, Objective,
	PassThroughRingCmp, PathConstraint, Player, RatchetKind, RatchetTier, RingCountWeights,
	RingType, RuleSet, SamePieceTwice, SwapMode, Tile, TileColor, TurnGainKind, TurnMode,
	ZagMismatchCount, DOT_PERCENT_DEFAULT, SCORE_TARGET_DEFAULT,
};

/// XOR mixed into the game seed for the searcher's `StdRng` in `apa-kan-bench`.
pub const SEARCH_RNG_XOR: u64 = 0x51ed;

/// JSONL schema version written by this module.
pub const SCHEMA_VERSION: u32 = 1;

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

fn default_independent() -> String {
	BeadScoring::Independent.name().to_string()
}

fn skip_independent(v: &String) -> bool {
	v == BeadScoring::Independent.name()
}

fn default_current_braid() -> String {
	BraidScoring::Current.name().to_string()
}

fn skip_current_braid(v: &String) -> bool {
	v == BraidScoring::Current.name()
}

fn default_additive_channel_mode() -> String {
	ChannelMode::Additive.name().to_string()
}

fn skip_additive_channel_mode(v: &String) -> bool {
	v == ChannelMode::Additive.name()
}

fn default_cascade_capture_mode() -> String {
	CaptureMode::Cascade.name().to_string()
}

fn skip_cascade_capture_mode(v: &String) -> bool {
	v == CaptureMode::Cascade.name()
}

fn default_ring_count_weights() -> String {
	RingCountWeights::default().label()
}

fn skip_default_ring_count_weights(v: &String) -> bool {
	*v == RingCountWeights::default().label()
}

fn default_zero_color_drift() -> String {
	"0".into()
}

fn skip_zero_str(v: &String) -> bool {
	v.is_empty() || v == "0"
}

fn color_drift_label(drift: ColorDrift) -> String {
	color_drift_diagonal_value(drift).unwrap_or(0).to_string()
}

fn parse_color_drift(s: &str) -> ColorDrift {
	if s.is_empty() || s == "0" {
		return color_drift_zero();
	}
	s.parse::<i32>()
		.map(color_drift_diagonal)
		.unwrap_or_else(|_| color_drift_zero())
}

fn default_mixed() -> String {
	DeckArchetype::Mixed.name().to_string()
}

fn skip_mixed(v: &String) -> bool {
	v == DeckArchetype::Mixed.name()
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

fn default_emblem_weights() -> String {
	EmblemWeights::default().label()
}

fn skip_default_emblem_weights(v: &String) -> bool {
	*v == EmblemWeights::default().label()
}

fn default_dot_percent() -> u8 {
	DOT_PERCENT_DEFAULT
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
		EndReason::Score => "score",
		EndReason::Repetition => "repetition",
		EndReason::Flag => "flag",
		EndReason::FlagDraw => "flag_draw",
		EndReason::Pattern => "pattern",
		EndReason::SimultaneousPattern => "simultaneous_pattern",
		EndReason::PatternHold => "pattern_hold",
		EndReason::DoublePattern => "double_pattern",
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
		"score" => Ok(EndReason::Score),
		"repetition" => Ok(EndReason::Repetition),
		"flag" => Ok(EndReason::Flag),
		"flag_draw" => Ok(EndReason::FlagDraw),
		"pattern" | "Pattern" => Ok(EndReason::Pattern),
		"simultaneous_pattern" | "SimultaneousPattern" | "simultaneous-pattern" => {
			Ok(EndReason::SimultaneousPattern)
		}
		"pattern_hold" | "PatternHold" | "pattern-hold" => Ok(EndReason::PatternHold),
		"double_pattern" | "DoublePattern" | "double-pattern" => Ok(EndReason::DoublePattern),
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

/// All [`RuleSet`] flags, using the same names as the summary log / CLI.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RulesLog {
	pub starting_bench: u8,
	pub bag_size: u8,
	/// Full collection size. Absent/0 on logs from before deck-building;
	/// replay then uses `bag_size`.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub deck_size: u8,
	pub self_capture_budget: bool,
	pub identical_bags: bool,
	pub bag_one_of_each_kind: bool,
	pub max_rings: u8,
	pub zag_numer: u8,
	/// `singles,doubles,triples` generation weights. Absent on older logs;
	/// replay uses historical 7:5:4 (tiles themselves are stored). Live
	/// [`RuleSet`] default is 4:3:1.
	#[serde(
		default = "default_ring_count_weights",
		skip_serializing_if = "skip_default_ring_count_weights"
	)]
	pub ring_count_weights: String,
	/// RFC ColorPass.drift diagonal (or `0`). Absent on older logs; replay uses 0.
	#[serde(default = "default_zero_color_drift", skip_serializing_if = "skip_zero_str")]
	pub color_drift: String,
	#[serde(default)]
	pub braid_numer: u8,
	/// Absent/0 on logs from before beads; replay then uses 0 (beads off).
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub bead_numer: u8,
	/// Absent on logs from before capture modifiers; replay uses 50.
	#[serde(default = "default_dot_percent")]
	pub dot_percent: u8,
	pub capture_draw_on_move: bool,
	pub mismatch_uses_neighbor_weight: bool,
	pub actions_per_turn: u8,
	pub turn_limit: u32,
	pub add_only_on_spawns: bool,
	pub move_exact_steps: bool,
	pub hop_requires_ge_weight: bool,
	pub no_moves_loses: bool,
	pub center_hold_win: bool,
	pub center_hold_n: u8,
	pub no_same_piece_twice: String,
	pub color_restricted_hops: bool,
	pub hop_weight_cmp: String,
	pub petal_majority_win: bool,
	pub petal_majority_n: u8,
	pub control_win: bool,
	pub control_n: u8,
	pub control_hold_turns: u8,
	/// `control-cascade` (live default) or `low-value` (baseline fixed-5).
	/// Absent on older logs; replay uses `low-value`, which matches those ends.
	#[serde(default = "default_low_value_endgame")]
	pub endgame_rule: String,
	/// Extra turn for the material leader on a non-winning cascade drop.
	/// Absent on older logs; replay uses off (PR #74).
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub cascade_turn_gain: bool,
	/// Next-move ratchet reward when a center occupant is captured (and,
	/// by default, on a non-winning cascade drop). Absent/false on older logs
	/// so historical JSONL still replays without the reward. Live `RuleSet`
	/// default is on; new logs write the field.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub cascade_winner_swap: bool,
	/// Count non-winning control-cascade drops as ratchets. Absent on older
	/// logs; replay uses on.
	#[serde(default = "default_true", skip_serializing_if = "skip_true")]
	pub ratchet_cascade: bool,
	/// Historical extra-turn CONVERT vs SWAP. Ignored on replay (the
	/// ratchet tiers always use SWAP then CONVERT). Absent; not written.
	#[serde(default, skip_serializing)]
	pub extra_turn_action: String,
	/// Historical CONVERT target filter. Ignored on replay (flips are always
	/// any opponent piece, including the origin). Absent; not written.
	#[serde(default, skip_serializing)]
	pub extra_convert_mode: String,
	/// Historical post-ratchet SWAP partner filter. Ignored on replay
	/// (reward SWAP is always any occupied partner). Absent; not written.
	#[serde(default, skip_serializing)]
	pub extra_swap_mode: String,
	/// Historical unmatched-center +1 mismatch. Ignored on replay (always
	/// off). Absent; not written.
	#[serde(default, skip_serializing)]
	pub center_mismatch: bool,
	/// 2-2-1-1 opening. Absent/false on older logs so historical JSONL still
	/// replays as 1-1-1-1. Live `RuleSet` default is on; new logs write the field.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub opening_double: bool,
	pub insufficient_tiles_loss: String,
	pub path_constraint: String,
	pub counted_pass_through: bool,
	pub pass_through_ring_cmp: String,
	pub zag_mismatch: String,
	/// Absent on logs from before independent channels. Replay of those
	/// logs is skipped because capture outcomes used the old overrides.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub braid_fail_mismatch: Option<String>,
	/// Present (`true`) once scoring walks generating-circle arcs, so the
	/// two inner↔center petals each count. Older independent-channel logs
	/// omit it (unique-neighbor scoring); full replay of those is skipped.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub score_incident_arcs: Option<bool>,
	/// Present (`true`) once normal/bead/braid matches ignore zag colors.
	/// Older logs omit it (zag colors counted as matches); full replay of
	/// those is skipped because capture outcomes differ.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub zag_match_non_zag: Option<bool>,
	/// `independent` (rule A, live Additive default) or `shared` (rule B fold).
	/// Absent on older logs; replay uses independent, which matches those captures.
	#[serde(default = "default_independent", skip_serializing_if = "skip_independent")]
	pub bead_scoring: String,
	/// Live RuleSet default is `braid-only-exact`. Absent on older logs;
	/// replay uses `current` (coverage) so pre-exact captures still match.
	#[serde(default = "default_current_braid", skip_serializing_if = "skip_current_braid")]
	pub braid_scoring: String,
	/// Lone-heavy 1-slot braids (`--single-braids`). Absent/false on older logs.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub allow_single_braids: bool,
	/// Unique node-pair scoring (`--link-once`). Absent/false on older logs
	/// that scored each generating-circle petal. When `score_incident_arcs`
	/// is `Some(false)`, replay also treats this as on.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub score_unique_neighbors: bool,
	/// Live RuleSet default is `additive`. Absent on older logs; replay uses
	/// additive, which matches those captures. Independent-max logs write
	/// the field (skip only serializes additive).
	#[serde(
		default = "default_additive_channel_mode",
		skip_serializing_if = "skip_additive_channel_mode"
	)]
	pub channel_mode: String,
	/// `local-claim` (live default) or `cascade` (PR #70 full-board sweep).
	/// Absent on older logs; replay uses cascade, matching those captures.
	#[serde(
		default = "default_cascade_capture_mode",
		skip_serializing_if = "skip_cascade_capture_mode"
	)]
	pub capture_mode: String,
	/// `none,crescent,zs[,blocker,rosette]` generation weights. Absent on
	/// older logs; replay uses the live default only for new deals, not
	/// historical tiles (those already store `emblem` per tile).
	#[serde(
		default = "default_emblem_weights",
		skip_serializing_if = "skip_default_emblem_weights"
	)]
	pub emblem_weights: String,
	/// What Blocker stops as a MOVE intermediate. Absent on older logs;
	/// replay uses `traversal`.
	#[serde(
		default = "default_blocker_blocks",
		skip_serializing_if = "skip_default_blocker_blocks"
	)]
	pub blocker_blocks: String,
	/// Live RuleSet default is `normal-only`. Absent on older logs; replay
	/// uses off. Historical comparison-mode names fold to on.
	#[serde(default = "default_swap_off", skip_serializing_if = "skip_swap_off")]
	pub swap_mode: String,
	/// Historical. Live swaps always ban echoing the last pair.
	#[serde(default, skip_serializing)]
	pub swap_no_immediate_back: bool,
	/// Historical flag; ignored.
	#[serde(default, skip_serializing)]
	pub swap_no_just_moved: bool,
	/// Live default `control`. Absent on older logs; replay uses control.
	#[serde(default = "default_control_objective", skip_serializing_if = "skip_control_objective")]
	pub objective: String,
	/// First-to-N under capture-score. Absent: [`SCORE_TARGET_DEFAULT`].
	#[serde(default = "default_score_target", skip_serializing_if = "skip_score_target")]
	pub score_target: u8,
	/// Removed rule (majority-spawn bonus, #94 sweep). Read only so a log
	/// that used it fails [`Self::to_rules`] instead of replaying wrong.
	#[serde(default, skip_serializing)]
	pub majority_spawn_bonus: bool,
	/// Removed with [`Self::majority_spawn_bonus`]; ignored.
	#[serde(default, skip_serializing)]
	pub majority_spawn_set: String,
	/// Removed rule (sparse-board capture cascade, #94 sweep). Read only.
	#[serde(default, skip_serializing)]
	pub capture_cascade: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub unlimited_spawn: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub graveyard: bool,
	/// Removed rule (capture-to-capturer, #103). Read only. Mark routing
	/// always overrode it, so a routed log that also set it still replays.
	#[serde(default, skip_serializing)]
	pub capture_to_capturer: bool,
	/// `off` is omitted. Absent: off.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub mark_capture_routing: String,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub repetition_ends: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub no_immediate_return: bool,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub self_capture_penalty: String,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub team_spawn: bool,
	/// Forced opening ADDs under team spawn. Absent: 3.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub team_opening_adds: Option<u8>,
	/// [`RuleSet::team_spawn_far`], written whenever team spawn is on.
	/// Absent on a team-spawn log: `true` (logs before the near-side fix
	/// spawned each team on the far diamond).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub team_spawn_far: Option<bool>,
	/// `off` is omitted.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub move_support: String,
	/// `flat` is omitted.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub match_gain: String,
	/// 0 (off) is omitted.
	#[serde(default, skip_serializing_if = "is_zero_u8")]
	pub bench_ring_cap: u8,
	/// 0 (off / unlimited per color) is omitted. Absent: 0.
	#[serde(default, skip_serializing_if = "is_zero_u8")]
	pub bench_color_ring_cap: u8,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub mirror_palette: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub surround_flip: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub no_suicide_add: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub strict_suicide_add: bool,
	/// 0 (off) is omitted.
	#[serde(default, skip_serializing_if = "is_zero_u8")]
	pub no_return_turns: u8,
	/// Canonical sorted card ids (`constellation,crescent,twins`). Absent on
	/// older logs and on `--ruleset pattern-pairs`.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub pattern_book: String,
	/// Frozen catalog id. Absent when [`Self::pattern_book`] is empty.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub pattern_catalog: String,
	/// Hex identity of the compiled mask set. Replay reconstructs from the
	/// catalog and checks this when present.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub pattern_set_identity: String,
	/// `instant` is omitted so historical pattern-pairs JSONL stays identical.
	#[serde(default, skip_serializing_if = "skip_instant_finish")]
	pub pattern_finish: String,
	/// Soft Must Add (#138). `off` / empty is omitted. Absent: off.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub must_add: String,
}

fn is_zero_u8(v: &u8) -> bool {
	*v == 0
}

fn skip_instant_finish(v: &String) -> bool {
	v.is_empty() || v == crate::game::PatternFinish::Instant.name()
}

fn default_control_objective() -> String {
	Objective::Control.name().to_string()
}

fn skip_control_objective(v: &String) -> bool {
	v == Objective::Control.name()
}

fn default_score_target() -> u8 {
	SCORE_TARGET_DEFAULT
}

fn skip_score_target(v: &u8) -> bool {
	*v == SCORE_TARGET_DEFAULT
}

fn default_low_value_endgame() -> String {
	EndgameRule::LowValue.name().to_string()
}

fn default_control_ratchet() -> u8 {
	5
}

fn default_blocker_blocks() -> String {
	BlockerBlocks::default().name().to_string()
}

fn skip_default_blocker_blocks(v: &String) -> bool {
	*v == BlockerBlocks::default().name()
}

fn default_swap_off() -> String {
	SwapMode::Off.name().to_string()
}

fn skip_swap_off(v: &String) -> bool {
	*v == SwapMode::Off.name()
}

fn default_true() -> bool {
	true
}

fn skip_true(v: &bool) -> bool {
	*v
}

impl RulesLog {
	pub fn from_rules(r: RuleSet) -> Self {
		Self {
			starting_bench: r.starting_bench_size,
			bag_size: r.bag_size,
			deck_size: r.deck_size,
			self_capture_budget: r.self_capture_budget,
			identical_bags: r.identical_bags,
			bag_one_of_each_kind: r.bag_one_of_each_kind,
			max_rings: r.max_rings,
			zag_numer: r.zag_numer,
			ring_count_weights: r.ring_count_weights.label(),
			color_drift: color_drift_label(r.color_drift),
			braid_numer: r.braid_numer,
			bead_numer: r.bead_numer,
			dot_percent: r.dot_percent,
			capture_draw_on_move: r.capture_draw_on_move,
			mismatch_uses_neighbor_weight: r.mismatch_uses_neighbor_weight,
			actions_per_turn: r.actions_per_turn,
			turn_limit: r.turn_limit,
			add_only_on_spawns: r.add_only_on_spawns,
			move_exact_steps: r.move_exact_steps,
			hop_requires_ge_weight: r.hop_requires_ge_weight,
			no_moves_loses: r.no_moves_loses,
			center_hold_win: r.center_hold_win,
			center_hold_n: r.center_hold_n,
			no_same_piece_twice: r.no_same_piece_twice.name().into(),
			color_restricted_hops: r.color_restricted_hops,
			hop_weight_cmp: r.hop_weight_cmp.name().into(),
			petal_majority_win: r.petal_majority_win,
			petal_majority_n: r.petal_majority_n,
			control_win: r.control_win,
			control_n: r.control_n,
			control_hold_turns: r.control_hold_turns,
			endgame_rule: r.endgame_rule.name().into(),
			cascade_turn_gain: r.cascade_turn_gain,
			cascade_winner_swap: r.cascade_winner_swap,
			ratchet_cascade: r.ratchet_cascade,
			extra_turn_action: String::new(),
			extra_convert_mode: String::new(),
			extra_swap_mode: String::new(),
			center_mismatch: false,
			opening_double: r.opening_double,
			insufficient_tiles_loss: r.insufficient_tiles_loss.name().into(),
			path_constraint: r.path_constraint.name().into(),
			counted_pass_through: r.counted_pass_through,
			pass_through_ring_cmp: r.pass_through_ring_cmp.name().into(),
			zag_mismatch: r.zag_mismatch.name().into(),
			braid_fail_mismatch: Some(r.braid_fail_mismatch.name().into()),
			score_incident_arcs: Some(!r.score_unique_neighbors),
			zag_match_non_zag: Some(true),
			bead_scoring: r.bead_scoring.name().into(),
			braid_scoring: r.braid_scoring.name().into(),
			allow_single_braids: r.allow_single_braids,
			score_unique_neighbors: r.score_unique_neighbors,
			channel_mode: r.channel_mode.name().into(),
			capture_mode: r.capture_mode.name().into(),
			emblem_weights: r.emblem_weights.label(),
			blocker_blocks: r.blocker_blocks.name().into(),
			swap_mode: r.swap_mode.name().into(),
			swap_no_immediate_back: false,
			swap_no_just_moved: false,
			objective: r.objective.name().into(),
			score_target: r.score_target,
			majority_spawn_bonus: false,
			majority_spawn_set: String::new(),
			capture_cascade: false,
			unlimited_spawn: r.unlimited_spawn,
			graveyard: r.graveyard,
			capture_to_capturer: false,
			mark_capture_routing: if r.mark_capture_routing.is_on() {
				r.mark_capture_routing.name().into()
			} else {
				String::new()
			},
			repetition_ends: r.repetition_ends,
			no_immediate_return: r.no_immediate_return,
			self_capture_penalty: if r.self_capture_penalty == crate::game::SelfCapturePenalty::Off
			{
				String::new()
			} else {
				r.self_capture_penalty.name().into()
			},
			team_spawn: r.team_spawn,
			team_opening_adds: (r.team_spawn && r.team_opening_adds != 3)
				.then_some(r.team_opening_adds),
			team_spawn_far: (r.team_spawn || r.team_spawn_far).then_some(r.team_spawn_far),
			move_support: if r.move_support == crate::game::MoveSupport::Off {
				String::new()
			} else {
				r.move_support.name().into()
			},
			match_gain: if r.match_gain == crate::game::MatchGain::Flat {
				String::new()
			} else {
				r.match_gain.name().into()
			},
			bench_ring_cap: r.bench_ring_cap,
			bench_color_ring_cap: r.bench_color_ring_cap,
			mirror_palette: r.mirror_palette,
			surround_flip: r.surround_flip,
			no_suicide_add: r.no_suicide_add,
			strict_suicide_add: r.strict_suicide_add,
			no_return_turns: r.no_return_turns,
			pattern_book: r.pattern_book.map(|b| b.id()).unwrap_or_default(),
			pattern_catalog: if r.pattern_book.is_some() {
				crate::pattern_catalog::CATALOG_VERSION.to_string()
			} else {
				String::new()
			},
			pattern_set_identity: String::new(),
			pattern_finish: if r.pattern_finish.is_instant() {
				String::new()
			} else {
				r.pattern_finish.name().into()
			},
			must_add: if r.must_add.is_off() { String::new() } else { r.must_add.name().into() },
		}
	}

	pub fn to_rules(&self) -> Result<RuleSet, String> {
		let routed = !self.mark_capture_routing.is_empty() && self.mark_capture_routing != "off";
		for (on, name) in [
			(self.majority_spawn_bonus, "majority_spawn_bonus"),
			(self.capture_cascade, "capture_cascade"),
			(self.capture_to_capturer && !routed, "capture_to_capturer"),
		] {
			if on {
				return Err(format!("log uses removed rule {name}; replay it on an older commit"));
			}
		}
		Ok(RuleSet {
			starting_bench_size: self.starting_bench,
			bag_size: self.bag_size,
			deck_size: if self.deck_size == 0 { self.bag_size } else { self.deck_size },
			self_capture_budget: self.self_capture_budget,
			identical_bags: self.identical_bags,
			bag_one_of_each_kind: self.bag_one_of_each_kind,
			max_rings: self.max_rings,
			zag_numer: self.zag_numer,
			ring_count_weights: RingCountWeights::parse(&self.ring_count_weights)
				.unwrap_or_default(),
			color_drift: parse_color_drift(&self.color_drift),
			braid_numer: self.braid_numer,
			bead_numer: self.bead_numer,
			dot_percent: self.dot_percent,
			capture_draw_on_move: self.capture_draw_on_move,
			mismatch_uses_neighbor_weight: self.mismatch_uses_neighbor_weight,
			actions_per_turn: self.actions_per_turn,
			turn_limit: self.turn_limit,
			add_only_on_spawns: self.add_only_on_spawns,
			move_exact_steps: self.move_exact_steps,
			hop_requires_ge_weight: self.hop_requires_ge_weight,
			no_moves_loses: self.no_moves_loses,
			center_hold_win: self.center_hold_win,
			center_hold_n: self.center_hold_n,
			no_same_piece_twice: SamePieceTwice::parse(&self.no_same_piece_twice)?,
			color_restricted_hops: self.color_restricted_hops,
			hop_weight_cmp: HopWeightCmp::parse(&self.hop_weight_cmp)?,
			petal_majority_win: self.petal_majority_win,
			petal_majority_n: self.petal_majority_n,
			control_win: self.control_win,
			control_n: self.control_n,
			control_hold_turns: self.control_hold_turns,
			endgame_rule: EndgameRule::parse(&self.endgame_rule)?,
			cascade_turn_gain: self.cascade_turn_gain,
			cascade_winner_swap: self.cascade_winner_swap,
			ratchet_cascade: self.ratchet_cascade,
			opening_double: self.opening_double,
			insufficient_tiles_loss: InsufficientTilesLoss::parse(&self.insufficient_tiles_loss)?,
			path_constraint: PathConstraint::parse(&self.path_constraint)?,
			counted_pass_through: self.counted_pass_through,
			pass_through_ring_cmp: PassThroughRingCmp::parse(&self.pass_through_ring_cmp)?,
			zag_mismatch: ZagMismatchCount::parse(&self.zag_mismatch)?,
			braid_fail_mismatch: match &self.braid_fail_mismatch {
				Some(s) => BraidFailMismatch::parse(s)?,
				None => BraidFailMismatch::One,
			},
			braid_scoring: BraidScoring::parse(&self.braid_scoring)
				.unwrap_or(BraidScoring::Current),
			allow_single_braids: self.allow_single_braids,
			bead_scoring: BeadScoring::parse(&self.bead_scoring)?,
			score_unique_neighbors: self.score_unique_neighbors
				|| self.score_incident_arcs == Some(false),
			channel_mode: ChannelMode::parse(&self.channel_mode)?,
			capture_mode: CaptureMode::parse(&self.capture_mode)?,
			emblem_weights: EmblemWeights::parse(&self.emblem_weights)
				.unwrap_or_else(|_| EmblemWeights::default()),
			blocker_blocks: BlockerBlocks::parse(&self.blocker_blocks).unwrap_or_default(),
			swap_mode: SwapMode::parse_log(&self.swap_mode).unwrap_or(SwapMode::Off),
			objective: Objective::parse(&self.objective).unwrap_or(Objective::Control),
			score_target: if self.score_target == 0 {
				SCORE_TARGET_DEFAULT
			} else {
				self.score_target
			},
			unlimited_spawn: self.unlimited_spawn,
			graveyard: self.graveyard,
			mark_capture_routing: if self.mark_capture_routing.is_empty() {
				crate::game::MarkCaptureRouting::Off
			} else {
				crate::game::MarkCaptureRouting::parse(&self.mark_capture_routing)?
			},
			repetition_ends: self.repetition_ends,
			no_immediate_return: self.no_immediate_return,
			self_capture_penalty: if self.self_capture_penalty.is_empty() {
				crate::game::SelfCapturePenalty::Off
			} else {
				crate::game::SelfCapturePenalty::parse(&self.self_capture_penalty)?
			},
			team_spawn: self.team_spawn,
			team_opening_adds: self.team_opening_adds.unwrap_or(3),
			team_spawn_far: self.team_spawn_far.unwrap_or(self.team_spawn),
			move_support: if self.move_support.is_empty() {
				crate::game::MoveSupport::Off
			} else {
				crate::game::MoveSupport::parse(&self.move_support)?
			},
			match_gain: if self.match_gain.is_empty() {
				crate::game::MatchGain::Flat
			} else {
				crate::game::MatchGain::parse(&self.match_gain)?
			},
			bench_ring_cap: self.bench_ring_cap,
			bench_color_ring_cap: self.bench_color_ring_cap,
			mirror_palette: self.mirror_palette,
			surround_flip: self.surround_flip,
			no_suicide_add: self.no_suicide_add,
			strict_suicide_add: self.strict_suicide_add,
			no_return_turns: self.no_return_turns,
			pattern_book: if self.pattern_book.is_empty() {
				None
			} else {
				Some(crate::pattern_catalog::PatternBook::parse(&self.pattern_book)?)
			},
			pattern_book_random: false,
			pattern_finish: if self.pattern_finish.is_empty() {
				crate::game::PatternFinish::Instant
			} else {
				crate::game::PatternFinish::parse(&self.pattern_finish)?
			},
			must_add: if self.must_add.is_empty() {
				MustAdd::Off
			} else {
				MustAdd::parse(&self.must_add)?
			},
		})
	}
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
	pub deck_noise: u8,
	pub pick: String,
	pub p1_deck: Vec<TileLog>,
	pub p2_deck: Vec<TileLog>,
	pub p1_pick7: Vec<TileLog>,
	pub p2_pick7: Vec<TileLog>,
	pub p1_extend: Vec<TileLog>,
	pub p2_extend: Vec<TileLog>,
	#[serde(default = "default_mixed", skip_serializing_if = "skip_mixed")]
	pub p1_arch: String,
	#[serde(default = "default_mixed", skip_serializing_if = "skip_mixed")]
	pub p2_arch: String,
	/// Draft counters and per-bench cap stats. Absent on older logs.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub draft: Option<DraftDiagnostics>,
}

impl SetupLog {
	pub fn from_record(rec: &crate::deck::SetupRecord) -> Self {
		Self {
			deck_seed: rec.deck_seed,
			deck_noise: rec.deck_noise,
			pick: rec.strategy.name().into(),
			p1_deck: tiles_to_log(&rec.decks[0]),
			p2_deck: tiles_to_log(&rec.decks[1]),
			p1_pick7: tiles_to_log(&rec.pick7[0]),
			p2_pick7: tiles_to_log(&rec.pick7[1]),
			p1_extend: tiles_to_log(&rec.extend[0]),
			p2_extend: tiles_to_log(&rec.extend[1]),
			p1_arch: rec.p1_deck.name().into(),
			p2_arch: rec.p2_deck.name().into(),
			draft: (rec.diagnostics != DraftDiagnostics::default()).then_some(rec.diagnostics),
		}
	}

	pub fn from_game(game: &Game) -> Option<Self> {
		game.setup_record().map(Self::from_record)
	}

	pub fn to_record(&self) -> Result<crate::deck::SetupRecord, String> {
		Ok(crate::deck::SetupRecord {
			decks: [tiles_from_log(&self.p1_deck)?, tiles_from_log(&self.p2_deck)?],
			pick7: [tiles_from_log(&self.p1_pick7)?, tiles_from_log(&self.p2_pick7)?],
			extend: [tiles_from_log(&self.p1_extend)?, tiles_from_log(&self.p2_extend)?],
			strategy: PickStrategy::parse(&self.pick).unwrap_or(PickStrategy::Heuristic),
			deck_seed: self.deck_seed,
			deck_noise: self.deck_noise,
			p1_deck: DeckArchetype::parse(&self.p1_arch).unwrap_or(DeckArchetype::Mixed),
			p2_deck: DeckArchetype::parse(&self.p2_arch).unwrap_or(DeckArchetype::Mixed),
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

/// One applied action. `kind` is ADD/MOVE/CLAIM/PASS; capture flags are outcomes.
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
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p1_score: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p2_score: u8,
	/// Graveyard sizes after the action (`--graveyard`). Omitted when both are empty.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p1_graveyard: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p2_graveyard: u8,
	/// Surround-flips this action. Absent/empty on older logs and when none flipped.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub flips: Vec<FlipLog>,
	/// Explicit graveyard/pile events (RECOVER, tiles entering a pile).
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub graveyard_events: Vec<GraveyardEventLog>,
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
	/// Two-phase phase label (`prep` / `move` / `skip-prep`). Absent on single-action logs.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub phase: Option<String>,
	/// Completed-player-turn id when it differs from [`Self::turn`] (two-phase).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub turn_id: Option<u32>,
	/// Extinction: missing marks at turn entry. Absent on Stage 1.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub missing_marks: Option<String>,
	/// Extinction restoration method (`add` / `flip` / `none` / …). Absent on Stage 1.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub restoration: Option<String>,
	/// Clean-capture predicate on this action. Absent on Stage 1.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub clean: Option<bool>,
	/// Friendly neighbors whose additive match would have counted as MOVE
	/// support but [`crate::game::EdgeChannels::extremum_score`] drops
	/// (tied or losing). Read-only; does not feed scoring or hashes.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub dropped_support: u8,
	/// Occupied–occupied scoring contacts whose extremum resolution is
	/// `(0, 0)` (including positive ties and empty channels).
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub neutral_edges: u8,
	/// Occupied–occupied scoring contacts where `M == X` and `M > 0`.
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub positive_ties: u8,
	/// Pending hold owner (`1`/`2`). Absent unless `--pattern-finish hold`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_hold_player: Option<u8>,
	/// Threatened four-node masks after this action.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub pattern_hold_masks: Vec<PatternHitLog>,
	/// `threat` / `reply_survived` / `reply_broken`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_hold_event: Option<String>,
	/// `armed` / `survived` / `broken` / `replaced` / `priority_over_counter`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_hold_reason: Option<String>,
	/// Soft Must Add (#138 / #139). Omitted when false / zero so capture-e
	/// and capture-simple JSONL stay byte-identical.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub must_add_bind: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub must_add_would_bind: bool,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub must_add_safe: u8,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub must_add_full_diamond: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub must_add_one_reply: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub must_add_hole: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub must_add_forced_win: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub must_add_stall: bool,
	/// Geometric 1-away (3-of-4) threat count after this action. `#133`/`#139`.
	/// Optional; `apa-kan-h2h pattern` reconstructs when absent.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_threats: Option<u32>,
	/// Distinct 2-of-4 masks after this action (two geometric gaps).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_two_gaps: Option<u32>,
	/// Distinct legal completions for the side that just moved.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_legal_completions: Option<u32>,
	/// Defender complete-turn replies that leave the attacker with 0 legal finishes.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_saving_replies: Option<u32>,
	/// Every complete legal reply still loses. `#135` forced-fork.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_forced_loss: Option<bool>,
	/// This reply cleared the opponent's 1-away set. `#137` hold-break analogue.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_threat_broken: Option<bool>,
	/// This reply created the mover's own 1-away or finish. `#137` counter.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_counter_created: Option<bool>,
}

/// One surround-flip recorded after removals.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FlipLog {
	pub node: u8,
	pub tile_id: u32,
	pub from_owner: u8,
	pub to_owner: u8,
}

/// One graveyard / shared-pile event on an action.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GraveyardEventLog {
	pub kind: String,
	pub player: u8,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub tile_id: Option<u32>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub dest: Option<String>,
}

/// One captured tile: original owner and where it went.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CaptureEventLog {
	pub node: u8,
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

fn graveyard_events_for(
	action: Action,
	player: Player,
	captures: &[CaptureEventLog],
) -> Vec<GraveyardEventLog> {
	let mut out = Vec::new();
	if matches!(action, Action::Recover) {
		out.push(GraveyardEventLog {
			kind: "recover".into(),
			player: player_num(player),
			tile_id: None,
			dest: Some("bench".into()),
		});
	}
	for cap in captures {
		if matches!(cap.dest.as_str(), "graveyard" | "opp_graveyard" | "shared_graveyard" | "owner")
		{
			out.push(GraveyardEventLog {
				kind: "capture_in".into(),
				player: cap.owner,
				tile_id: None,
				dest: Some(cap.dest.clone()),
			});
		}
	}
	out
}

/// Read-only #125 edge telemetry. Does not feed scoring, legality, or hashes.
fn action_edge_telemetry(game: &Game, action: Action, piece: Option<Tile>) -> (u8, u8, u8) {
	let (positive_ties, neutral_edges) = board_edge_telemetry(game);
	let dropped_support = match (action, piece) {
		(Action::Move { from, .. }, Some(tile)) => dropped_support_at(game, from, tile),
		_ => 0,
	};
	(positive_ties, neutral_edges, dropped_support)
}

fn board_edge_telemetry(game: &Game) -> (u8, u8) {
	let mut ties = 0u8;
	let mut neutrals = 0u8;
	for (node, tile) in game.tiles() {
		for nb in game.board().incident_others(node) {
			let Some(other) = game.tile_at(nb) else {
				continue;
			};
			let ch = game.edge_channels(tile, other);
			let m = ch.match_candidates();
			let x = ch.mismatch_candidates();
			if ch.extremum_score() == (0, 0) {
				neutrals = neutrals.saturating_add(1);
			}
			if m > 0 && m == x {
				ties = ties.saturating_add(1);
			}
		}
	}
	(ties, neutrals)
}

fn dropped_support_at(game: &Game, node: crate::board::NodeId, tile: Tile) -> u8 {
	let mut n = 0u8;
	for &nb in game.board().neighbors(node) {
		let Some(other) = game.tile_at(nb) else {
			continue;
		};
		if other.owner != tile.owner {
			continue;
		}
		let ch = game.edge_channels(tile, other);
		let additive = ch.match_weight_for(game.rules().bead_scoring) > 0;
		let extremum = ch.extremum_score().0 > 0;
		if additive && !extremum {
			n = n.saturating_add(1);
		}
	}
	n
}

/// Shared completed-player-turn id for a two-phase action pair. Omitted
/// in single-action mode so historical JSONL stays byte-identical.
fn two_phase_turn_id(game: &Game) -> Option<u32> {
	game.last_phase_label()?;
	Some(if game.last_turn_completed() {
		game.turn_count()
	} else {
		game.turn_count().saturating_add(1)
	})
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
				owner: player_num(r.tile.owner),
				dest: r.dest.name().to_string(),
				bead_contrib: r.bead_contrib,
				bead_needed: r.bead_needed,
				spawn_two_ring_single_bead: r.spawn_two_ring_single_bead,
			})
			.collect();
		let capture_dest = captures.first().map(|c| c.dest.clone());
		let graveyard_events = graveyard_events_for(action, player, &captures);
		let (positive_ties, neutral_edges, dropped_support) =
			action_edge_telemetry(game_after, action, piece);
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
			p1_score: game_after.capture_score(Player::One),
			p2_score: game_after.capture_score(Player::Two),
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
			graveyard_events,
			search_nodes: 0,
			search_iters: 0,
			search_ms: 0,
			search_truncated: false,
			search_fallback: false,
			phase: game_after.last_phase_label().map(str::to_string),
			turn_id: two_phase_turn_id(game_after),
			missing_marks: None,
			restoration: None,
			clean: None,
			dropped_support,
			neutral_edges,
			positive_ties,
			pattern_hold_player: game_after.pattern_hold().map(|h| player_num(h.player)),
			pattern_hold_masks: game_after
				.pattern_hold()
				.map(|h| {
					h.masks
						.iter()
						.map(|m| PatternHitLog {
							player: player_num(h.player),
							family: m.family.id().to_string(),
							nodes: m.nodes,
							provenance: m.provenance,
							phase: String::new(),
						})
						.collect()
				})
				.unwrap_or_default(),
			pattern_hold_event: game_after.pattern_hold_event().map(|e| e.kind.id().to_string()),
			pattern_hold_reason: game_after.pattern_hold_event().map(|e| e.reason.to_string()),
			must_add_bind: game_after.last_must_add().is_some_and(|d| d.bind),
			must_add_would_bind: game_after.last_must_add().is_some_and(|d| d.would_bind),
			must_add_safe: game_after.last_must_add().map(|d| d.safe).unwrap_or(0),
			must_add_full_diamond: game_after.last_must_add().is_some_and(|d| d.full_diamond),
			must_add_one_reply: game_after.last_must_add().is_some_and(|d| d.one_reply),
			must_add_hole: game_after.last_must_add().is_some_and(|d| d.hole),
			must_add_forced_win: game_after.last_must_add().is_some_and(|d| d.forced_win),
			must_add_stall: game_after.last_must_add().is_some_and(|d| d.stall),
			pattern_threats: None,
			pattern_two_gaps: None,
			pattern_legal_completions: None,
			pattern_saving_replies: None,
			pattern_forced_loss: None,
			pattern_threat_broken: None,
			pattern_counter_created: None,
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
			"CLAIM" => {
				let node = self.to.ok_or("CLAIM missing to")?;
				Ok(Action::Claim { node })
			}
			"SWAP" => {
				let from = self.from.ok_or("SWAP missing from")?;
				let to = self.to.ok_or("SWAP missing to")?;
				Ok(Action::Swap { from, to })
			}
			"CONVERT" => {
				let node = self.to.ok_or("CONVERT missing to")?;
				Ok(Action::Convert { node })
			}
			"RECOVER" => Ok(Action::Recover),
			"PASS" => Ok(Action::Pass),
			other => Err(format!("unknown action kind '{other}'")),
		}
	}

	pub fn tags(&self) -> Vec<&'static str> {
		let mut tags = Vec::new();
		match self.kind.as_str() {
			"ADD" => tags.push("ADD"),
			"MOVE" => tags.push("MOVE"),
			"CLAIM" => tags.push("CLAIM"),
			"SWAP" => tags.push("SWAP"),
			"CONVERT" => tags.push("CONVERT"),
			"RECOVER" => tags.push("RECOVER"),
			"PASS" => tags.push("PASS"),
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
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
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p1_score: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub p2_score: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub score_target: u8,
	/// Winning / simultaneous pattern masks (#133). Absent on older logs.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub pattern_hits: Vec<PatternHitLog>,
	/// `single-circle` or `multi-circle` for a double-pattern win (#137).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_double_kind: Option<String>,
	/// Hold success/failure reason (`survived`, `priority_over_counter`, …).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_hold_reason: Option<String>,
	/// Completing action's two-phase label (`prep` / `move` / `skip-prep`)
	/// when it differs from `pattern_hits[].phase` (TurnPhase). `#128`/`#139`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_phase: Option<String>,
}

/// One matched four-node mask recorded at game end.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatternHitLog {
	pub player: u8,
	pub family: String,
	pub nodes: [u8; 4],
	pub provenance: u8,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub phase: String,
}

impl EndLog {
	pub fn from_status(status: GameStatus, low_value: Option<LowValueResolution>) -> Self {
		let low_value = low_value.map(LowValueLog::from_resolution);
		match status {
			GameStatus::InProgress => Self {
				status: "in_progress".into(),
				reason: None,
				winner: None,
				low_value,
				control_target: None,
				max_mat: None,
				control_ratchet: None,
				control_win_kind: None,
				turn_gain_awarded: 0,
				turn_gain_mover: 0,
				turn_gain_opponent: 0,
				extra_turns_played: 0,
				fight_gain_awarded: 0,
				fight_gain_mover: 0,
				fight_gain_opponent: 0,
				ratchet_count: 0,
				ended_on_extra: false,
				ended_after_extra: false,
				p1_score: 0,
				p2_score: 0,
				score_target: 0,
				pattern_hits: Vec::new(),
				pattern_double_kind: None,
				pattern_hold_reason: None,
				pattern_phase: None,
			},
			GameStatus::Won { winner, reason } => Self {
				status: "won".into(),
				reason: Some(end_reason_name(reason).into()),
				winner: Some(player_num(winner)),
				low_value,
				control_target: None,
				max_mat: None,
				control_ratchet: None,
				control_win_kind: None,
				turn_gain_awarded: 0,
				turn_gain_mover: 0,
				turn_gain_opponent: 0,
				extra_turns_played: 0,
				fight_gain_awarded: 0,
				fight_gain_mover: 0,
				fight_gain_opponent: 0,
				ratchet_count: 0,
				ended_on_extra: false,
				ended_after_extra: false,
				p1_score: 0,
				p2_score: 0,
				score_target: 0,
				pattern_hits: Vec::new(),
				pattern_double_kind: None,
				pattern_hold_reason: None,
				pattern_phase: None,
			},
			GameStatus::Draw { reason } => Self {
				status: "draw".into(),
				reason: Some(end_reason_name(reason).into()),
				winner: None,
				low_value,
				control_target: None,
				max_mat: None,
				control_ratchet: None,
				control_win_kind: None,
				turn_gain_awarded: 0,
				turn_gain_mover: 0,
				turn_gain_opponent: 0,
				extra_turns_played: 0,
				fight_gain_awarded: 0,
				fight_gain_mover: 0,
				fight_gain_opponent: 0,
				ratchet_count: 0,
				ended_on_extra: false,
				ended_after_extra: false,
				p1_score: 0,
				p2_score: 0,
				score_target: 0,
				pattern_hits: Vec::new(),
				pattern_double_kind: None,
				pattern_hold_reason: None,
				pattern_phase: None,
			},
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
	/// `braid vs bead`, `mixed vs mixed`, …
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
	/// Pairing index in `--pairings` (0 = first, 1 = +10_000 seed block).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pairing_index: Option<u32>,
	/// Bench-share snapshot derived at finish from the opening benches.
	/// Pick-failure / resample / repair counters live on [`SetupLog::draft`]
	/// (`DraftDiagnostics`) so they are not duplicated here.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub draft: Option<DraftLog>,
	/// Sum of search nodes over completed player actions.
	#[serde(default, skip_serializing_if = "skip_zero_u64")]
	pub search_nodes_sum: u64,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub search_truncated: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub search_fallback: u32,
	/// Always 0 / omitted: wall-clock averages would break jobs identity.
	#[serde(default, skip_serializing)]
	pub search_ms_avg: f64,
	/// `two-phase` when live. Omitted for `--turn-mode single` so historical
	/// and Stage 1 JSONL stay byte-identical (missing defaults to `single`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub turn_mode: Option<String>,
	/// Canonical `#134` triple, sorted (`bridge,constellation,wheel`). Absent
	/// on Stage 1 and on the fixed `--ruleset pattern-pairs` matcher.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_book: Option<String>,
	/// Catalog pin (`pattern-book-134-v1`). Absent when the book is implicit.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_catalog: Option<String>,
	/// Hex identity of the compiled mask union (`PatternSet::identity`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_masks_fp: Option<String>,
	/// `instant` / `hold` / `double`. Absent = instant (`#137`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pattern_finish: Option<String>,
	/// `off` / `soft`. Absent = off (`#138`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub must_add: Option<String>,
}

/// Draft / bench composition counters for #126 and Stage 1 reporting.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DraftLog {
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub pick_failures: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub resamples: u32,
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub repairs: u32,
	/// Benches sitting exactly on a live ring/color cap (0, 1, or 2).
	#[serde(default, skip_serializing_if = "skip_zero_u32")]
	pub cap_saturation: u32,
	pub p1: BenchShareLog,
	pub p2: BenchShareLog,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BenchShareLog {
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub singles: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub doubles: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub triples: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub colors: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub rings: u8,
	#[serde(default, skip_serializing_if = "skip_zero_u8")]
	pub max_color_rings: u8,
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
			rules: {
				let mut rules = RulesLog::from_rules(*live.rules());
				if let Some(set) = live.pattern_set() {
					rules.pattern_set_identity = format!("{:016x}", set.identity());
				}
				rules
			},
			opening: OpeningLog::from_game(live),
			setup: SetupLog::from_game(live),
			turns: 0,
			end: EndLog::from_status(GameStatus::InProgress, None),
			actions: Vec::new(),
			final_state: None,
			time_control: live.clock().map(|c| c.time_control().name().to_string()),
			deck_matchup: live
				.setup_record()
				.map(|r| format!("{} vs {}", r.p1_deck.name(), r.p2_deck.name())),
			bead_contrib_captures: 0,
			bead_needed_captures: 0,
			spawn_two_ring_single_bead: 0,
			crescent_saves: 0,
			zs_bonuses: 0,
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
			pairing_index: None,
			draft: None,
			search_nodes_sum: 0,
			search_truncated: 0,
			search_fallback: 0,
			search_ms_avg: 0.0,
			turn_mode: None,
			pattern_book: live.rules().pattern_book.map(|b| b.id()),
			pattern_catalog: live
				.rules()
				.pattern_book
				.map(|_| crate::pattern_catalog::CATALOG_VERSION.to_string()),
			pattern_masks_fp: live.pattern_set().map(|set| format!("{:016x}", set.identity())),
			pattern_finish: (!live.rules().pattern_finish.is_instant())
				.then(|| live.rules().pattern_finish.name().to_string()),
			must_add: (!live.rules().must_add.is_off())
				.then(|| live.rules().must_add.name().to_string()),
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
		self.end.control_target = live.cascade_control_target().or(Some(live.control_need()));
		let max_mat = live.max_material().min(u8::MAX as usize) as u8;
		self.end.max_mat = Some(max_mat);
		self.end.control_ratchet = Some(live.control_ratchet());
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
		self.end.p1_score = live.capture_score(Player::One);
		self.end.p2_score = live.capture_score(Player::Two);
		self.end.score_target = live.rules().score_target;
		if let Some(report) = live.pattern_report() {
			self.end.pattern_hits = report
				.hits
				.iter()
				.map(|h| PatternHitLog {
					player: player_num(h.player),
					family: h.mask.family.id().to_string(),
					nodes: h.mask.nodes,
					provenance: h.mask.provenance,
					phase: h.phase.name().to_string(),
				})
				.collect();
			self.end.pattern_double_kind = report.double_kind().map(|k| k.id().to_string());
			self.end.pattern_phase = live.last_phase_label().map(str::to_string);
		}
		if self.pattern_masks_fp.is_none() {
			if let Some(set) = live.pattern_set() {
				self.pattern_masks_fp = Some(format!("{:016x}", set.identity()));
			}
		}
		self.end.pattern_hold_reason = live.pattern_hold_event().and_then(|e| {
			matches!(
				e.kind,
				crate::pattern::PatternHoldEventKind::ReplySurvived
					| crate::pattern::PatternHoldEventKind::ReplyBroken
			)
			.then_some(e.reason.to_string())
		});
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
		self.turn_mode = match live.turn_mode() {
			TurnMode::Single => None,
			TurnMode::TwoPhase => Some(TurnMode::TwoPhase.name().to_string()),
		};
		if let Some(setup) = &self.setup {
			self.p1_collection_fp = Some(collection_fingerprint(&setup.p1_deck));
			self.p2_collection_fp = Some(collection_fingerprint(&setup.p2_deck));
			self.draft = Some(draft_from_benches(
				&self.opening.p1_bench,
				&self.opening.p2_bench,
				self.rules.bench_ring_cap,
			));
		} else {
			self.p1_collection_fp = Some(collection_fingerprint(&self.opening.p1_bench));
			self.p2_collection_fp = Some(collection_fingerprint(&self.opening.p2_bench));
			self.draft = Some(draft_from_benches(
				&self.opening.p1_bench,
				&self.opening.p2_bench,
				self.rules.bench_ring_cap,
			));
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

fn bench_share(tiles: &[TileLog]) -> BenchShareLog {
	let mut singles = 0u8;
	let mut doubles = 0u8;
	let mut triples = 0u8;
	let mut rings = 0u8;
	let mut color_rings = [0u8; 8];
	let mut colors = std::collections::BTreeSet::new();
	for t in tiles {
		match t.n_rings {
			1 => singles = singles.saturating_add(1),
			2 => doubles = doubles.saturating_add(1),
			3 => triples = triples.saturating_add(1),
			_ => {}
		}
		rings = rings.saturating_add(t.n_rings);
		for r in &t.rings {
			colors.insert(r.c.as_str());
			let idx = color_index(&r.c);
			if let Some(slot) = color_rings.get_mut(idx) {
				*slot = slot.saturating_add(1);
			}
		}
	}
	BenchShareLog {
		singles,
		doubles,
		triples,
		colors: colors.len() as u8,
		rings,
		max_color_rings: color_rings.into_iter().max().unwrap_or(0),
	}
}

fn color_index(tag: &str) -> usize {
	match tag {
		"g" => 0,
		"b" => 1,
		"o" => 2,
		"p" => 3,
		"t" => 4,
		"m" => 5,
		_ => 6,
	}
}

fn draft_from_benches(p1: &[TileLog], p2: &[TileLog], ring_cap: u8) -> DraftLog {
	let p1s = bench_share(p1);
	let p2s = bench_share(p2);
	let mut cap_saturation = 0u32;
	if ring_cap > 0 {
		if p1s.rings >= ring_cap {
			cap_saturation += 1;
		}
		if p2s.rings >= ring_cap {
			cap_saturation += 1;
		}
	}
	DraftLog { pick_failures: 0, resamples: 0, repairs: 0, cap_saturation, p1: p1s, p2: p2s }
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
pub fn start_from_log(log: &GameLog) -> Result<Game, String> {
	if log.v != SCHEMA_VERSION {
		return Err(format!("unsupported log schema v={}", log.v));
	}
	let rules = log.rules.to_rules()?;
	let mut game = if let Some(setup) = &log.setup {
		Game::from_setup_record(rules, log.seed, setup.to_record()?)
	} else {
		let mut game = Game::empty(rules);
		game.set_bag(Player::One, tiles_from_log(&log.opening.p1_bag)?);
		game.set_bag(Player::Two, tiles_from_log(&log.opening.p2_bag)?);
		game.set_bench(Player::One, tiles_from_log(&log.opening.p1_bench)?);
		game.set_bench(Player::Two, tiles_from_log(&log.opening.p2_bench)?);
		game
	};
	game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; log.opening.p1_tokens]);
	game.set_budget_tokens(Player::Two, vec![BudgetToken::Blank; log.opening.p2_tokens]);
	game.set_current(Player::One);
	if let Some(name) = &log.time_control {
		game.set_time_control(TimeControl::parse(name)?);
	}
	if let Some(mode) = &log.turn_mode {
		game.set_turn_mode(TurnMode::parse(mode)?);
	}
	if !log.rules.pattern_set_identity.is_empty() {
		let Some(set) = game.pattern_set() else {
			return Err("log records a pattern set identity but replay compiled none".into());
		};
		let got = format!("{:016x}", set.identity());
		if got != log.rules.pattern_set_identity {
			return Err(format!(
				"pattern set identity mismatch: log {} vs catalog {}",
				log.rules.pattern_set_identity, got
			));
		}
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
				break;
			}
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
	let want = log.end.to_status().map_err(|e| format!("end status: {e}"))?;
	if replayed.status() != want {
		return Err(format!("status {:?} vs logged {:?}", replayed.status(), want));
	}
	if replayed.turn_count() != log.turns {
		return Err(format!("turns {} vs logged {}", replayed.turn_count(), log.turns));
	}
	if replayed.capture_score(Player::One) != log.end.p1_score
		|| replayed.capture_score(Player::Two) != log.end.p2_score
	{
		return Err(format!(
			"scores {}-{} vs logged {}-{}",
			replayed.capture_score(Player::One),
			replayed.capture_score(Player::Two),
			log.end.p1_score,
			log.end.p2_score
		));
	}
	if let Some(fin) = &log.final_state {
		let mut logged: Vec<(u8, u32)> =
			fin.p1_board.iter().chain(fin.p2_board.iter()).map(|p| (p.node, p.id)).collect();
		logged.sort_unstable();
		let mut got: Vec<(u8, u32)> = replayed.tiles().map(|(n, t)| (n, t.id)).collect();
		got.sort_unstable();
		if logged != got {
			return Err(format!("board {got:?} vs logged {logged:?}"));
		}
		let mut p1_logged: Vec<(u8, u32)> = fin.p1_board.iter().map(|p| (p.node, p.id)).collect();
		p1_logged.sort_unstable();
		let mut p1_got: Vec<(u8, u32)> = replayed
			.tiles()
			.filter(|(_, t)| t.owner == Player::One)
			.map(|(n, t)| (n, t.id))
			.collect();
		p1_got.sort_unstable();
		if p1_logged != p1_got {
			return Err(format!("P1 ownership {p1_got:?} vs logged {p1_logged:?}"));
		}
		let mut p2_logged: Vec<(u8, u32)> = fin.p2_board.iter().map(|p| (p.node, p.id)).collect();
		p2_logged.sort_unstable();
		let mut p2_got: Vec<(u8, u32)> = replayed
			.tiles()
			.filter(|(_, t)| t.owner == Player::Two)
			.map(|(n, t)| (n, t.id))
			.collect();
		p2_got.sort_unstable();
		if p2_logged != p2_got {
			return Err(format!("P2 ownership {p2_got:?} vs logged {p2_logged:?}"));
		}
		if tiles_to_log(replayed.bench(Player::One)) != fin.p1_bench {
			return Err("P1 bench mismatch vs final_state".into());
		}
		if tiles_to_log(replayed.bench(Player::Two)) != fin.p2_bench {
			return Err("P2 bench mismatch vs final_state".into());
		}
		if !fin.p1_graveyard.is_empty() || !fin.p2_graveyard.is_empty() {
			if tiles_to_log(replayed.graveyard(Player::One)) != fin.p1_graveyard {
				return Err("P1 graveyard mismatch vs final_state".into());
			}
			if tiles_to_log(replayed.graveyard(Player::Two)) != fin.p2_graveyard {
				return Err("P2 graveyard mismatch vs final_state".into());
			}
		}
	}
	if let Some(last) = log.actions.last() {
		let p1_gy = replayed.graveyard(Player::One).len().min(255) as u8;
		let p2_gy = replayed.graveyard(Player::Two).len().min(255) as u8;
		if (last.p1_graveyard != 0 || last.p2_graveyard != 0)
			&& (last.p1_graveyard != p1_gy || last.p2_graveyard != p2_gy)
		{
			return Err(format!(
				"graveyard lens {p1_gy}/{p2_gy} vs logged {}/{}",
				last.p1_graveyard, last.p2_graveyard
			));
		}
		if let Some(phase) = last.phase.as_deref() {
			if let Some(got) = replayed.last_phase_label() {
				if got != phase {
					return Err(format!("phase {got} vs logged {phase}"));
				}
			}
		}
	}
	if !log.end.pattern_hits.is_empty() {
		let Some(report) = replayed.pattern_report() else {
			return Err("logged pattern_hits but replay has no pattern_report".into());
		};
		if report.hits.len() != log.end.pattern_hits.len() {
			return Err(format!(
				"pattern mask count {} vs logged {}",
				report.hits.len(),
				log.end.pattern_hits.len()
			));
		}
		for (i, (hit, logged)) in report.hits.iter().zip(log.end.pattern_hits.iter()).enumerate() {
			if player_num(hit.player) != logged.player
				|| hit.mask.family.id() != logged.family
				|| hit.mask.nodes != logged.nodes
				|| hit.mask.provenance != logged.provenance
			{
				return Err(format!(
					"pattern_hits[{i}] replay {} {} {:?} p{} vs logged {} {:?} p{}",
					hit.mask.family.id(),
					hit.mask.provenance,
					hit.mask.nodes,
					player_num(hit.player),
					logged.family,
					logged.nodes,
					logged.player
				));
			}
		}
		if let Some(fp) = log.pattern_masks_fp.as_deref() {
			if let Some(set) = replayed.pattern_set() {
				let got = format!("{:016x}", set.identity());
				if got != fp {
					return Err(format!("pattern_masks_fp {got} vs logged {fp}"));
				}
			}
		}
	}
	Ok(())
}

pub fn encode_jsonl(logs: &[GameLog]) -> Result<String, String> {
	let mut out = String::new();
	for log in logs {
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
		let log: GameLog =
			serde_json::from_str(line).map_err(|e| format!("jsonl line {}: {e}", i + 1))?;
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
		let mut rules = RuleSet::default();
		rules.bag_size = 11;
		rules.turn_limit = 24;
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
		assert_eq!(parsed[0].rules.bag_size, 11);
		assert_eq!(parsed[0].rules.deck_size, crate::game::BAG_SIZE as u8);
		assert!(!parsed[0].rules.capture_draw_on_move);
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
	fn action_kinds_are_add_move_pass_with_capture_flags() {
		let mut rules = RuleSet::default();
		rules.turn_limit = 80;
		let (_live, log) =
			play_to_log(rules, 3, Actor::Greedy, Actor::Greedy, Duration::from_millis(1), 80);
		assert!(!log.actions.is_empty());
		for act in &log.actions {
			assert!(
				matches!(act.kind.as_str(), "ADD" | "MOVE" | "CLAIM" | "SWAP" | "CONVERT" | "PASS"),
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
				"CLAIM" | "CONVERT" => {
					assert!(act.to.is_some());
				}
				"PASS" => {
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
		let mut rules = RuleSet::default();
		rules.bag_size = 11;
		rules.turn_limit = 60;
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
		let mut rules = RuleSet::default();
		rules.bag_size = 11;
		rules.self_capture_budget = true;
		rules.turn_limit = 80;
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
		let mut rules = RuleSet::default();
		rules.turn_limit = 16;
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
	fn replay_scripted_capture_e_extremum_round_trips() {
		let mut rules = RuleSet::capture_e();
		rules.channel_mode = ChannelMode::Extremum;
		rules.turn_limit = 24;
		let mut live = Game::new(rules, 300);
		assert_eq!(live.rules().score_target, 5);
		assert_eq!(live.rules().channel_mode, ChannelMode::Extremum);
		let mut log =
			GameLog::begin(3, "scripted vs scripted", "scripted", "scripted", 0, "default", &live);
		for _ in 0..16 {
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
		assert!(json.contains("extremum"), "{json}");
		let parsed: GameLog = serde_json::from_str(&json).unwrap();
		let replayed = replay(&parsed).unwrap();
		assert_same_terminal(&live, &replayed).unwrap();
		assert_eq!(parsed.rules.to_rules().unwrap().channel_mode, ChannelMode::Extremum);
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
	fn rules_log_roundtrips_every_flag() {
		let mut r = RuleSet::default();
		r.bag_size = 11;
		r.self_capture_budget = false;
		r.center_hold_win = true;
		r.petal_majority_win = true;
		r.zag_numer = 0;
		r.zag_mismatch = ZagMismatchCount::Max;
		r.pass_through_ring_cmp = PassThroughRingCmp::Gt;
		r.turn_limit = 50;
		r.braid_fail_mismatch = BraidFailMismatch::Sum;
		r.bead_scoring = BeadScoring::SharedChannel;
		r.braid_scoring = BraidScoring::BraidOnlyMatch;
		r.score_unique_neighbors = true;
		let log = RulesLog::from_rules(r);
		assert_eq!(log.to_rules().unwrap(), r);
		assert_eq!(log.dot_percent, DOT_PERCENT_DEFAULT);
		assert_eq!(log.bead_scoring, "shared");
		assert_eq!(log.braid_scoring, "braid-only-match");
		assert!(log.allow_single_braids);
		assert!(log.score_unique_neighbors);
		assert_eq!(log.score_incident_arcs, Some(false));
	}

	#[test]
	fn missing_braid_scoring_replays_as_current() {
		let mut r = RuleSet::default();
		r.braid_scoring = BraidScoring::Current;
		r.allow_single_braids = false;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("braid_scoring"), "{json}");
		assert!(!json.contains("score_unique_neighbors"), "{json}");
		assert!(!json.contains("allow_single_braids"), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.braid_scoring, "current");
		assert!(!parsed.score_unique_neighbors);
		assert!(!parsed.allow_single_braids);
		assert_eq!(parsed.to_rules().unwrap().braid_scoring, BraidScoring::Current);
		assert!(!parsed.to_rules().unwrap().score_unique_neighbors);
	}

	#[test]
	fn live_defaults_write_exact_single_braids_and_normal_only_swap() {
		let log = RulesLog::from_rules(RuleSet::default());
		let json = serde_json::to_string(&log).unwrap();
		assert!(json.contains("braid-only-exact"), "{json}");
		assert!(json.contains("allow_single_braids"), "{json}");
		assert!(json.contains("normal-only"), "{json}");
		assert!(json.contains("4,3,1"), "{json}");
		assert!(json.contains("\"160\""), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.to_rules().unwrap(), RuleSet::default());
	}

	#[test]
	fn missing_bead_scoring_replays_as_independent() {
		let mut r = RuleSet::default();
		r.bead_scoring = BeadScoring::Independent;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("bead_scoring"), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.bead_scoring, "independent");
		assert_eq!(parsed.to_rules().unwrap().bead_scoring, BeadScoring::Independent);
	}

	#[test]
	fn missing_channel_mode_replays_as_additive() {
		let mut r = RuleSet::additive();
		r.bead_scoring = BeadScoring::Independent;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("channel_mode"), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.channel_mode, "additive");
		assert_eq!(parsed.to_rules().unwrap().channel_mode, ChannelMode::Additive);
	}

	#[test]
	fn extremum_channel_mode_round_trips_in_jsonl() {
		let mut r = RuleSet::capture_e();
		r.channel_mode = ChannelMode::Extremum;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(json.contains("\"channel_mode\":\"extremum\""), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.channel_mode, "extremum");
		assert_eq!(parsed.to_rules().unwrap().channel_mode, ChannelMode::Extremum);
		assert_eq!(parsed.to_rules().unwrap(), r);
	}

	#[test]
	fn bench_color_ring_cap_round_trips_and_missing_defaults_to_zero() {
		let e = RuleSet::capture_e();
		let json = serde_json::to_string(&RulesLog::from_rules(e)).unwrap();
		assert!(!json.contains("bench_color_ring_cap"), "{json}");
		assert_eq!(RulesLog::from_rules(e).to_rules().unwrap().bench_color_ring_cap, 0);
		let missing: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(missing.to_rules().unwrap().bench_color_ring_cap, 0);
		let s = RuleSet::capture_simple();
		let slog = RulesLog::from_rules(s);
		let sjson = serde_json::to_string(&slog).unwrap();
		assert!(sjson.contains("\"bench_color_ring_cap\":5"), "{sjson}");
		assert!(sjson.contains("\"channel_mode\":\"extremum\""), "{sjson}");
		assert_eq!(slog.to_rules().unwrap(), s);
		assert_eq!(slog.to_rules().unwrap().bench_color_ring_cap, 5);
	}

	#[test]
	fn missing_objective_replays_as_control() {
		let log = RulesLog::from_rules(RuleSet::default());
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("objective"), "{json}");
		assert!(!json.contains("majority_spawn_bonus"), "{json}");
		assert!(!json.contains("majority_spawn_set"), "{json}");
		assert!(!json.contains("capture_cascade"), "{json}");
		assert!(!json.contains("unlimited_spawn"), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.to_rules().unwrap().objective, Objective::Control);
		let mut r = RuleSet::default();
		r.objective = Objective::CaptureScore;
		r.unlimited_spawn = true;
		r.score_target = 8;
		let on = RulesLog::from_rules(r);
		let json = serde_json::to_string(&on).unwrap();
		assert!(json.contains("capture-score"), "{json}");
		assert!(!json.contains("majority_spawn_bonus"), "{json}");
		assert!(json.contains("unlimited_spawn"), "{json}");
		assert_eq!(on.to_rules().unwrap().score_target, 8);
	}

	#[test]
	fn missing_cascade_winner_swap_and_opening_replay_as_off() {
		let mut r = RuleSet::default();
		r.cascade_winner_swap = false;
		r.opening_double = false;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("cascade_winner_swap"), "{json}");
		assert!(!json.contains("center_mismatch"), "{json}");
		assert!(!json.contains("extra_swap_mode"), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert!(!parsed.cascade_winner_swap);
		assert!(!parsed.center_mismatch);
		assert!(!parsed.opening_double);
		assert!(!json.contains("opening_double"), "{json}");
		assert!(!parsed.to_rules().unwrap().cascade_winner_swap);
		assert!(!parsed.to_rules().unwrap().opening_double);
		assert!(parsed.to_rules().unwrap().ratchet_cascade);
		assert!(!json.contains("extra_turn_action"), "{json}");
		assert!(!json.contains("extra_convert_mode"), "{json}");
		assert!(!json.contains("ratchet_cascade"), "{json}");
		let live = RulesLog::from_rules(RuleSet::default());
		let json = serde_json::to_string(&live).unwrap();
		assert!(json.contains("cascade_winner_swap"), "{json}");
		assert!(json.contains("opening_double"), "{json}");
		let mut off_cas = RuleSet::default();
		off_cas.ratchet_cascade = false;
		let written = RulesLog::from_rules(off_cas);
		let json = serde_json::to_string(&written).unwrap();
		assert!(json.contains("ratchet_cascade"), "{json}");
	}

	#[test]
	fn missing_cascade_turn_gain_replays_as_off() {
		let mut r = RuleSet::default();
		r.cascade_turn_gain = false;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("cascade_turn_gain"), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert!(!parsed.cascade_turn_gain);
		assert!(!parsed.to_rules().unwrap().cascade_turn_gain);
		let on = RulesLog::from_rules(RuleSet::default());
		assert!(on.cascade_turn_gain);
		assert!(serde_json::to_string(&on).unwrap().contains("cascade_turn_gain"));
	}

	#[test]
	fn finish_records_cascade_turn_gain() {
		use crate::game::{Action, Game};

		let (mut game, dest) = Game::cascade_turn_gain_mover_add_drop();
		let mut log = GameLog::begin(1, "t", "a", "b", 0, "default", &game);
		assert!(log.rules.cascade_turn_gain);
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
	fn missing_endgame_rule_replays_as_low_value() {
		let mut r = RuleSet::default();
		r.endgame_rule = EndgameRule::LowValue;
		let log = RulesLog::from_rules(r);
		let mut value: serde_json::Value =
			serde_json::from_str(&serde_json::to_string(&log).unwrap()).unwrap();
		value.as_object_mut().unwrap().remove("endgame_rule");
		let parsed: RulesLog = serde_json::from_value(value).unwrap();
		assert_eq!(parsed.endgame_rule, "low-value");
		assert_eq!(parsed.to_rules().unwrap().endgame_rule, EndgameRule::LowValue);
		let cascade = RulesLog::from_rules(RuleSet::default());
		assert_eq!(cascade.endgame_rule, "control-cascade");
		assert!(serde_json::to_string(&cascade).unwrap().contains("control-cascade"));
	}

	#[test]
	fn finish_records_control_target_and_max_mat() {
		use crate::game::{Game, Player, TileColor};

		let mut game = Game::empty(RuleSet::default());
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
	fn missing_capture_mode_replays_as_cascade() {
		let mut r = RuleSet::default();
		r.capture_mode = CaptureMode::Cascade;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("capture_mode"), "{json}");
		let parsed: RulesLog = serde_json::from_str(&json).unwrap();
		assert_eq!(parsed.capture_mode, "cascade");
		assert_eq!(parsed.to_rules().unwrap().capture_mode, CaptureMode::Cascade);
	}

	#[test]
	fn jsonl_records_capture_dest_per_removal() {
		use crate::game::{Action, CaptureDest, CaptureMark, Game, Player, TileColor};

		let mut game = Game::empty(RuleSet::default());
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
	fn jsonl_records_and_replays_a_claim() {
		use crate::game::{Action, CaptureDest, Game, Player, TileColor};

		let mut game = Game::empty(RuleSet::default());
		assert_eq!(game.rules().capture_mode, CaptureMode::LocalClaim);
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		let victim = game.alloc_tile(Player::Two, TileColor::Green, 1, 1);
		game.place_tile(spawn, victim);
		let heavy = game.alloc_rings(
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
			1,
		);
		game.place_tile(nbs[0], heavy);
		let heavy2 = game.alloc_rings(
			Player::One,
			&[TileColor::Orange, TileColor::Teal, TileColor::Maroon],
			1,
			1,
		);
		game.place_tile(nbs[1], heavy2);
		assert!(game.is_overwhelmed(spawn));
		game.set_current(Player::One);
		let tokens = game.budget_token_count(Player::One);
		let mut log = GameLog::begin(1, "t", "g", "g", 0, "default", &game);
		let action = Action::Claim { node: spawn };
		let piece = piece_for_action(&game, action);
		let outcome = game.apply(action).unwrap();
		log.push_action(action, piece, &outcome, &game);
		log.finish(&game, None);
		let act = log.actions.last().unwrap();
		assert_eq!(act.kind, "CLAIM");
		assert_eq!(act.to, Some(spawn));
		assert_eq!(act.capture_dest.as_deref(), Some("tokens"));
		assert_eq!(act.captures.len(), 1);
		assert_eq!(act.captures[0].dest, "tokens");
		assert_eq!(outcome.removals[0].dest, CaptureDest::Tokens);
		assert_eq!(game.budget_token_count(Player::One), tokens + 1);
		assert_eq!(log.rules.capture_mode, "local-claim");
		let json = encode_jsonl(std::slice::from_ref(&log)).unwrap();
		assert!(json.contains("\"kind\":\"CLAIM\""), "{json}");
		assert!(json.contains("\"capture_mode\":\"local-claim\""), "{json}");
		let parsed = decode_jsonl(&json).unwrap();
		assert_eq!(parsed.len(), 1);
		assert_eq!(parsed[0].actions[0].kind, "CLAIM");
		assert_eq!(parsed[0].actions[0].to_action().unwrap(), Action::Claim { node: spawn });
		assert_eq!(parsed[0].rules.to_rules().unwrap().capture_mode, CaptureMode::LocalClaim);
	}

	fn opening_weight_equals_rings(log: &GameLog) -> bool {
		log.opening
			.p1_bench
			.iter()
			.chain(log.opening.p2_bench.iter())
			.chain(log.opening.p1_bag.iter())
			.chain(log.opening.p2_bag.iter())
			.all(|t| t.weight == t.n_rings)
	}

	fn game_crate_dir() -> std::path::PathBuf {
		std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game")
	}

	fn committed_jsonl_path(rel: &str) -> std::path::PathBuf {
		game_crate_dir().join(rel)
	}

	fn assert_committed_jsonl_gz_replays(rel: &str) {
		assert_committed_jsonl_gz_replays_n(rel, 108);
	}

	fn assert_committed_jsonl_gz_replays_n(rel: &str, expected: usize) {
		let path = committed_jsonl_path(rel);
		if !path.exists() {
			return;
		}
		let bytes = std::fs::read(&path).unwrap();
		let logs = decode_jsonl_gz(&bytes).expect("decode gzip jsonl");
		assert_eq!(logs.len(), expected, "{rel} expected {expected} games");
		let derived_weight = logs.iter().all(opening_weight_equals_rings);
		let independent_channels = logs.iter().all(|log| log.rules.braid_fail_mismatch.is_some());
		let incident_arc_scoring = logs.iter().all(|log| log.rules.score_incident_arcs.is_some());
		let zag_match_non_zag = logs.iter().all(|log| log.rules.zag_match_non_zag == Some(true));
		for (i, log) in logs.iter().enumerate() {
			assert_eq!(log.v, SCHEMA_VERSION);
			assert_eq!(log.rules.bag_size, 11, "{rel}");
			assert!(log.rules.self_capture_budget, "{rel}");
			assert_eq!(log.search_rng_seed, search_rng_seed(log.seed));
			assert!(!log.opening.p1_bench.is_empty());
			assert!(!log.actions.is_empty() || log.turns == 0);
			if !derived_weight
				|| !independent_channels
				|| !incident_arc_scoring
				|| !zag_match_non_zag
			{
				continue;
			}
			let replayed =
				replay(log).unwrap_or_else(|e| panic!("replay {rel} game {}: {e}", i + 1));
			assert_eq!(
				replayed.status(),
				log.end.to_status().unwrap(),
				"game {} {} g{}",
				i + 1,
				log.pairing,
				log.game
			);
			assert_eq!(replayed.turn_count(), log.turns);
			if let Some(final_state) = &log.final_state {
				assert_eq!(final_state.p1_tokens.budget, replayed.budget(Player::One));
				assert_eq!(final_state.p2_tokens.budget, replayed.budget(Player::Two));
				assert_eq!(final_state.p1_tokens.surplus, replayed.budget_surplus(Player::One));
				assert_eq!(final_state.p2_tokens.surplus, replayed.budget_surplus(Player::Two));
				let p1_n = replayed.tiles().filter(|(_, t)| t.owner == Player::One).count();
				let p2_n = replayed.tiles().filter(|(_, t)| t.owner == Player::Two).count();
				assert_eq!(final_state.p1_board.len(), p1_n);
				assert_eq!(final_state.p2_board.len(), p2_n);
			}
		}
	}

	#[test]
	fn committed_deck11_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/low_value_pairs_deck11_on.jsonl.gz");
	}

	#[test]
	fn committed_defaults_bag11_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/defaults_bag11.jsonl.gz");
	}

	#[test]
	fn committed_braid_rings_deck11_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/braid_rings_deck11.jsonl.gz");
	}

	#[test]
	fn committed_weight_from_rings_deck11_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/weight_from_rings_deck11.jsonl.gz");
	}

	#[test]
	fn committed_public_deck_tokens_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/public_deck_tokens.jsonl.gz");
	}

	#[test]
	fn committed_independent_channels_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/independent_channels.jsonl.gz");
	}

	#[test]
	fn committed_braid_fail_sum_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/braid_fail_sum.jsonl.gz");
	}

	#[test]
	fn committed_braid_fail_weight_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/braid_fail_weight.jsonl.gz");
	}

	#[test]
	fn committed_doubles_disallowed_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/doubles_disallowed.jsonl.gz");
	}

	#[test]
	fn committed_doubles_allowed_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/doubles_allowed.jsonl.gz");
	}

	#[test]
	fn committed_center_double_edge_doubles_allowed_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays(
			"benchmark_results/center_double_edge_doubles_allowed/h2h.jsonl.gz",
		);
	}

	#[test]
	fn committed_center_double_edge_doubles_disallowed_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays(
			"benchmark_results/center_double_edge_doubles_disallowed/h2h.jsonl.gz",
		);
	}

	#[test]
	fn committed_work_budget_doubles_allowed_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays(
			"benchmark_results/work_budget_doubles_allowed/h2h.jsonl.gz",
		);
	}

	#[test]
	fn committed_capture_modifiers_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/capture_modifiers/h2h.jsonl.gz");
	}

	#[test]
	fn committed_zag_color_exclusion_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays("benchmark_results/zag_color_exclusion/h2h.jsonl.gz");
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
	fn committed_work_budget_doubles_disallowed_jsonl_gz_replays_all_games() {
		assert_committed_jsonl_gz_replays(
			"benchmark_results/work_budget_doubles_disallowed/h2h.jsonl.gz",
		);
	}

	#[test]
	fn committed_bead_shared_channel_independent_shallow_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/bead_shared_channel/independent_shallow.jsonl.gz",
			50,
		);
	}

	#[test]
	fn committed_bead_shared_channel_independent_deep_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/bead_shared_channel/independent_deep.jsonl.gz",
			10,
		);
	}

	#[test]
	fn committed_bead_shared_channel_shared_shallow_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/bead_shared_channel/shared_shallow.jsonl.gz",
			50,
		);
	}

	#[test]
	fn committed_bead_shared_channel_shared_deep_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/bead_shared_channel/shared_deep.jsonl.gz",
			10,
		);
	}

	#[test]
	fn committed_bead_shared_channel_groups_shallow_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/bead_shared_channel/groups/groups_shallow.jsonl.gz",
			50,
		);
	}

	#[test]
	fn committed_bead_shared_channel_groups_deep_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/bead_shared_channel/groups/groups_deep.jsonl.gz",
			10,
		);
	}

	#[test]
	fn committed_local_claim_shallow_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/local_claim/h2h_shallow.jsonl.gz",
			100,
		);
	}

	#[test]
	fn committed_control_cascade_shallow_replays() {
		// Pre-ratchet live-target log: decode only (ends would diverge).
		let path = committed_jsonl_path("benchmark_results/control_cascade/h2h_shallow.jsonl.gz");
		if !path.exists() {
			return;
		}
		let bytes = std::fs::read(&path).unwrap();
		let logs = decode_jsonl_gz(&bytes).expect("decode gzip jsonl");
		assert_eq!(logs.len(), 100);
	}

	#[test]
	fn committed_control_cascade_ratchet_shallow_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/control_cascade/h2h_shallow_ratchet.jsonl.gz",
			100,
		);
	}

	#[test]
	fn committed_control_cascade_turn_gain_shallow_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/control_cascade_turn_gain/h2h_shallow.jsonl.gz",
			100,
		);
	}

	#[test]
	fn committed_ring_dist_channels_shallow_replays() {
		for rel in [
			"benchmark_results/ring_dist_channels/h2h_a_additive_enhanced.jsonl.gz",
			"benchmark_results/ring_dist_channels/h2h_b_imax_enhanced.jsonl.gz",
			"benchmark_results/ring_dist_channels/h2h_a_additive_counterplay.jsonl.gz",
			"benchmark_results/ring_dist_channels/h2h_b_imax_counterplay.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 100);
		}
	}

	#[test]
	fn committed_singles_swap_shallow_replays() {
		for rel in [
			"benchmark_results/singles_swap/h2h_b_adj_any_counterplay_noback.jsonl.gz",
			"benchmark_results/singles_swap/h2h_b_locked_counterplay.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 100);
		}
	}

	#[test]
	fn committed_single_braid_exact_swap_shallow_replays() {
		for rel in [
			"benchmark_results/single_braid_exact_swap/h2h_full_link_once.jsonl.gz",
			"benchmark_results/single_braid_exact_swap/h2h_full_double.jsonl.gz",
			"benchmark_results/single_braid_exact_swap/h2h_full_double_noswap.jsonl.gz",
			"benchmark_results/single_braid_exact_swap/h2h_full_double_nobraid.jsonl.gz",
			"benchmark_results/single_braid_exact_swap/h2h_defaults.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 100);
		}
	}

	#[test]
	fn committed_exactplay_shallow_replays() {
		for rel in [
			"benchmark_results/exactplay/h2h_self.jsonl.gz",
			"benchmark_results/exactplay/h2h_exact_as_p1.jsonl.gz",
			"benchmark_results/exactplay/h2h_exact_as_p2.jsonl.gz",
			"benchmark_results/exactplay/h2h_exact_vs_enh_p1.jsonl.gz",
			"benchmark_results/exactplay/h2h_exact_vs_enh_p2.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 100);
		}
		for rel in [
			"benchmark_results/exactplay/h2h_counter_vs_enh_p1.jsonl.gz",
			"benchmark_results/exactplay/h2h_counter_vs_enh_p2.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 50);
		}
	}

	#[test]
	fn committed_exactplay_deep_replays() {
		for rel in [
			"benchmark_results/exactplay/h2h_deep4x_self.jsonl.gz",
			"benchmark_results/exactplay/h2h_deep4x_vs_light_p1.jsonl.gz",
			"benchmark_results/exactplay/h2h_deep4x_vs_light_p2.jsonl.gz",
			"benchmark_results/exactplay/h2h_deep8x_self.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 10);
		}
	}

	#[test]
	fn committed_capture_score_graveyard_replays() {
		// Combo and capturer cells used the removed capture-to-capturer rule;
		// they stay committed as history (see `removed_rule_logs_refuse_to_replay`).
		for rel in [
			"benchmark_results/capture_score/h2h_unl_graveyard_mm.jsonl.gz",
			"benchmark_results/capture_score/h2h_unl_t5_mm.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 150);
		}
	}

	#[test]
	fn graveyard_rules_round_trip_through_the_log() {
		let mut r = RuleSet::default();
		let json = serde_json::to_string(&RulesLog::from_rules(r)).unwrap();
		assert!(!json.contains("graveyard"), "{json}");
		r.graveyard = true;
		let log = RulesLog::from_rules(r);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("capture_to_capturer"), "{json}");
		assert!(log.to_rules().unwrap().graveyard);
	}

	#[test]
	fn committed_capture_score_mark_routing_replays() {
		// Mode A / A-discard and capture-to-capturer cells are history only.
		// B + no-return set capture_to_capturer, which routing overrode.
		for rel in [
			"benchmark_results/capture_score/h2h_unl_mark_b_mm.jsonl.gz",
			"benchmark_results/capture_score/h2h_unl_mark_b_rep_mm.jsonl.gz",
			"benchmark_results/capture_score/h2h_unl_mark_b_noreturn_mm.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 150);
		}
	}

	#[test]
	fn committed_capture_b_replays() {
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/capture_score/smoke_capture_b.jsonl.gz",
			4,
		);
		assert_committed_jsonl_gz_replays_n(
			"benchmark_results/capture_score/h2h_capture_b_mm.jsonl.gz",
			150,
		);
	}

	#[test]
	fn self_capture_penalty_round_trips_through_the_log() {
		let mut r = RuleSet::capture_b();
		let json = serde_json::to_string(&RulesLog::from_rules(r)).unwrap();
		assert!(!json.contains("self_capture_penalty"), "{json}");
		for p in
			[crate::game::SelfCapturePenalty::Always, crate::game::SelfCapturePenalty::MatchPoint]
		{
			r.self_capture_penalty = p;
			assert_eq!(RulesLog::from_rules(r).to_rules().unwrap(), r);
		}
	}

	#[test]
	fn committed_team_spawn_replays() {
		assert_committed_jsonl_gz_replays_n("benchmark_results/team_spawn/smoke_ts.jsonl.gz", 4);
		// `--ruleset capture-c` reproduces the committed combo_flip_nosuicide
		// games exactly (seeds 300 and 10300).
		assert_committed_jsonl_gz_replays_n("benchmark_results/team_spawn/smoke_cc.jsonl.gz", 2);
		// `--ruleset capture-d` (the default capture game) reproduces the
		// committed cc_all games exactly (seeds 300 and 10300).
		assert_committed_jsonl_gz_replays_n("benchmark_results/team_spawn/smoke_cd.jsonl.gz", 2);
		for cell in [
			"ts_base",
			"ts_l1",
			"ts_l3",
			"ts_l1_l3_cap17",
			"ts_base_perm",
			"ts_l1_perm",
			"ts_l3_perm",
			"ts_l1_l3_cap17_perm",
			"ts_l1_l3_cap17_flip",
			"ts_l1_l3_cap17_flip_perm",
			"ts_l1_l3_cap17_flip_nosuicide",
			"ts_l1_l3_cap17_flip_nosuicide_perm",
			"cc_strict",
			"cc_strict_perm",
			"cc_noreturn",
			"cc_noreturn_perm",
			"cc_all_perm",
			"cc_shared_perm",
			"cc_all",
			"cc_shared",
			// t300u: each team spawns on its own side.
			"cd_near",
			"cd_near_perm",
		] {
			assert_committed_jsonl_gz_replays_n(
				&format!("benchmark_results/team_spawn/h2h_{cell}_mm.jsonl.gz"),
				150,
			);
		}
	}

	/// `Game::add_is_bare_suicide` and `Game::add_is_enemyless_suicide` agree
	/// with actually applying each ADD, at
	/// every ply of committed combo + surround-flip games (where bots made
	/// thousands of suicide ADDs).
	#[test]
	fn bare_suicide_check_matches_apply_on_committed_games() {
		let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("benchmark_results/team_spawn/h2h_ts_l1_l3_cap17_flip_mm.jsonl.gz");
		if !path.exists() {
			return;
		}
		let logs = decode_jsonl_gz(&std::fs::read(&path).unwrap()).unwrap();
		let mut seen_bare = 0usize;
		let mut seen_enemyless = 0usize;
		for log in logs.iter().take(12) {
			let rules = log.rules.to_rules().unwrap();
			let mut game = Game::from_setup_record(
				rules,
				log.seed,
				log.setup.as_ref().unwrap().to_record().unwrap(),
			);
			game.set_budget_tokens(Player::One, vec![BudgetToken::Blank; log.opening.p1_tokens]);
			game.set_budget_tokens(Player::Two, vec![BudgetToken::Blank; log.opening.p2_tokens]);
			game.set_current(Player::One);
			for act in &log.actions {
				let me = game.current_player();
				for i in 0..game.bench(me).len() {
					for node in game.add_spawns(me).to_vec() {
						let id = game.bench(me)[i].id;
						let mut g = game.clone();
						let Ok(out) = g.apply(Action::Add { bench_index: i, node }) else {
							continue;
						};
						let bare = out.removals.iter().any(|x| x.tile.id == id)
							&& out.removals.iter().all(|x| x.tile.id == id);
						seen_bare += usize::from(bare);
						assert_eq!(
							game.add_is_bare_suicide(i, node),
							bare,
							"seed {} node {node}",
							log.seed
						);
						let enemyless = out.removals.iter().any(|x| x.tile.id == id)
							&& out.removals.iter().all(|x| x.tile.owner == me);
						seen_enemyless += usize::from(enemyless && !bare);
						assert_eq!(
							game.add_is_enemyless_suicide(i, node),
							enemyless,
							"strict: seed {} node {node}",
							log.seed
						);
					}
				}
				game.apply(act.to_action().unwrap()).unwrap();
			}
		}
		assert!(seen_bare > 0);
		assert!(seen_enemyless > 0, "some ADDs lose the added tile plus an own tile");
	}

	#[test]
	fn team_spawn_rule_toggles_round_trip_through_the_log() {
		let mut r = RuleSet::capture_b();
		let json = serde_json::to_string(&RulesLog::from_rules(r)).unwrap();
		for k in [
			"team_spawn",
			"move_support",
			"match_gain",
			"bench_ring_cap",
			"bench_color_ring_cap",
			"mirror_palette",
			"surround_flip",
			"no_suicide_add",
			"strict_suicide_add",
			"no_return_turns",
		] {
			assert!(!json.contains(&format!("\"{k}\"")), "{k} omitted when off: {json}");
		}
		r.team_spawn = true;
		r.move_support = crate::game::MoveSupport::Matched;
		r.match_gain = crate::game::MatchGain::MinusRings;
		r.bench_ring_cap = 17;
		r.mirror_palette = true;
		r.surround_flip = true;
		r.no_suicide_add = true;
		r.strict_suicide_add = true;
		r.no_return_turns = 2;
		r.mark_capture_routing = crate::game::MarkCaptureRouting::Shared;
		assert_eq!(RulesLog::from_rules(r).to_rules().unwrap(), r);
		r.team_opening_adds = 2;
		assert_eq!(RulesLog::from_rules(r).to_rules().unwrap(), r);
		r.team_spawn_far = true;
		assert_eq!(RulesLog::from_rules(r).to_rules().unwrap(), r);
	}

	#[test]
	fn team_spawn_logs_without_the_side_key_replay_on_the_far_diamond() {
		let mut r = RuleSet::capture_d();
		let json = serde_json::to_string(&RulesLog::from_rules(r)).unwrap();
		assert!(json.contains("\"team_spawn_far\":false"), "{json}");
		let legacy: RulesLog =
			serde_json::from_str(&json.replace("\"team_spawn_far\":false,", "")).unwrap();
		assert!(legacy.to_rules().unwrap().team_spawn_far, "pre-fix logs are far-side");
		r.team_spawn = false;
		let ctl = serde_json::to_string(&RulesLog::from_rules(r)).unwrap();
		assert!(!ctl.contains("team_spawn_far"));
		assert!(!RulesLog::from_rules(r).to_rules().unwrap().team_spawn_far);
	}

	#[test]
	fn committed_capture_b_penalty_replays() {
		for rel in [
			"benchmark_results/capture_score/h2h_capture_b_penalty_always_mm.jsonl.gz",
			"benchmark_results/capture_score/h2h_capture_b_penalty_matchpoint_mm.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 150);
		}
	}

	#[test]
	fn removed_rule_logs_refuse_to_replay() {
		for (rel, needle) in [
			("benchmark_results/capture_score/h2h_majority_mm.jsonl.gz", "majority_spawn_bonus"),
			("benchmark_results/capture_score/h2h_cascade_mm.jsonl.gz", "capture_cascade"),
			(
				"benchmark_results/capture_score/h2h_unl_capturer_rep_mm.jsonl.gz",
				"capture_to_capturer",
			),
			("benchmark_results/capture_score/h2h_unl_mark_a_mm.jsonl.gz", "removed"),
			("benchmark_results/capture_score/h2h_unl_mark_adiscard_mm.jsonl.gz", "removed"),
		] {
			let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
			if !path.exists() {
				continue;
			}
			let logs = decode_jsonl_gz(&std::fs::read(&path).unwrap()).expect("decode gzip jsonl");
			let err = logs[0].rules.to_rules().unwrap_err();
			assert!(err.contains(needle), "{rel}: {err}");
		}
	}

	#[test]
	fn capture_b_preset_round_trips_through_the_log() {
		let r = RuleSet::capture_b();
		let back = RulesLog::from_rules(r).to_rules().unwrap();
		assert_eq!(back, r);
	}

	#[test]
	fn mark_routing_rules_round_trip_through_the_log() {
		let mut r = RuleSet::default();
		let json = serde_json::to_string(&RulesLog::from_rules(r)).unwrap();
		assert!(!json.contains("mark_capture_routing"), "{json}");
		assert!(!json.contains("repetition_ends"), "{json}");
		r.mark_capture_routing = crate::game::MarkCaptureRouting::B;
		r.repetition_ends = true;
		let back = RulesLog::from_rules(r).to_rules().unwrap();
		assert_eq!(back.mark_capture_routing, crate::game::MarkCaptureRouting::B);
		assert!(back.repetition_ends);
	}

	#[test]
	fn no_immediate_return_round_trips_through_the_log() {
		let mut r = RuleSet::default();
		let json = serde_json::to_string(&RulesLog::from_rules(r)).unwrap();
		assert!(!json.contains("no_immediate_return"), "{json}");
		r.no_immediate_return = true;
		assert!(RulesLog::from_rules(r).to_rules().unwrap().no_immediate_return);
	}

	#[test]
	fn committed_center_link_once_shallow_replays() {
		for rel in [
			"benchmark_results/center_link_once/h2h_431_add_bom.jsonl.gz",
			"benchmark_results/center_link_once/h2h_431_add.jsonl.gz",
			"benchmark_results/center_link_once/h2h_431_imax.jsonl.gz",
			"benchmark_results/center_link_once/h2h_431_imax_bom.jsonl.gz",
			"benchmark_results/center_link_once/h2h_754_add.jsonl.gz",
			"benchmark_results/center_link_once/h2h_754_add_bom.jsonl.gz",
			"benchmark_results/center_link_once/h2h_754_imax.jsonl.gz",
			"benchmark_results/center_link_once/h2h_754_imax_bom.jsonl.gz",
		] {
			assert_committed_jsonl_gz_replays_n(rel, 100);
		}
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
