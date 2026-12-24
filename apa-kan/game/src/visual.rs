//! Shared board layout, palette, and arc styling for the desktop UI and PNG renderer.
//!
//! Game rules and bots do not belong here. This module only decides how the
//! already-computed position is drawn: z-order, tile size, window layout, and
//! the color of each circular-arc edge.

use std::f64::consts::PI;

use crate::board::{ArcEdge, Board, NodeId};
use crate::game::{
	selected_braid_with, Action, ActionOutcome, BraidScoring, BudgetToken, CaptureDest,
	CaptureMark, ChannelKind, ChannelMode, EdgeChannels, Emblem, Game, GameStatus, Objective,
	Player, RingType, RuleSet, Tile, TileColor, TurnMode, TurnPhase, ZagMismatchCount,
	BAG_SIZE_DEFAULT,
};

/// Previous desktop tile radius was 22px at a fixed scale of 210 board-px.
pub const PREV_TILE_RADIUS_PX: f32 = 22.0;
pub const PREV_SCALE: f32 = 210.0;

/// Doubled tile radius in board units (`2 * 22 / 210`), then 1.1× so tiles
/// read larger on the board and in the deck without overlapping neighbors.
/// Closest inner-ring nodes are ~0.5858 apart.
pub const TILE_SIZE_SCALE: f32 = 1.1;
pub const TILE_RADIUS_UNITS: f32 = (PREV_TILE_RADIUS_PX / PREV_SCALE) * 2.0 * TILE_SIZE_SCALE;

/// Empty-node radius in board units; not doubled, so tiles stay the focus.
pub const NODE_RADIUS_UNITS: f32 = 8.0 / PREV_SCALE;
pub const SPAWN_RADIUS_UNITS: f32 = 10.0 / PREV_SCALE;

/// Generating circles have radius 1 centered 1 from the origin, so the
/// drawn petals reach 2 board units. Tiles on the outer ring stick out a bit
/// further; [`BOARD_EXTENT_UNITS`] covers both.
pub const BOARD_EXTENT_UNITS: f32 = 2.0 + TILE_RADIUS_UNITS;

/// Single-color arc width in board units (~4.2px at the old scale of 210).
pub const ARC_WIDTH_UNITS: f32 = 0.020;
pub const ARC_WIDTH_MIN_PX: f32 = 3.0;
pub const ARC_SAME_COLOR_WIDTH_SCALE: f32 = 1.45;
pub const STRIPE_STRAND_WIDTH_SCALE: f32 = 0.70;
pub const STRIPE_OFFSET_UNITS: f32 = 0.022;
pub const STRIPE_OFFSET_CENTER_UNITS: f32 = 0.014;
/// Compact diamond at a conflict-arc midpoint. `hitch_r` is the half-length
/// along the arc; the half-width across it is `hitch_r * DIAMOND_SLOPE` so
/// each edge has the same rise/run as a zag tooth.
pub const HITCH_RADIUS_UNITS: f32 = 0.052;
pub const HITCH_RADIUS_CENTER_UNITS: f32 = 0.040;
pub const HITCH_RADIUS_MIN_PX: f32 = 9.0;
pub const HITCH_RADIUS_CENTER_MIN_PX: f32 = 7.0;
/// Samples along each diamond edge so parallel offsets stay even.
pub const DIAMOND_EDGE_SAMPLES: usize = 4;
/// Finer than a highway strand so the skinny diamond does not fill in.
pub const DIAMOND_STRAND_WIDTH_SCALE: f32 = 0.42;
/// Spellcheck-underline zag: low amplitude, long wavelength, thin stroke.
pub const ZAG_AMP_UNITS: f32 = 0.008;
pub const ZAG_AMP_CENTER_UNITS: f32 = 0.006;
/// Trough-to-trough length of one arc zag tooth in board units.
pub const ZAG_TOOTH_UNITS: f64 = 0.12;
/// Diamond edge slope (across / along). Equal to a zag tooth's peak-to-trough
/// rise over a half-period (`ZAG_AMP` × 2 over `ZAG_TOOTH_UNITS / 2`).
pub const DIAMOND_SLOPE: f64 = (2.0 * ZAG_AMP_UNITS as f64) / (ZAG_TOOTH_UNITS * 0.5);
/// 1.5× the previous 0.22 scale; still finer than a highway strand (0.70).
pub const ZAG_STRAND_WIDTH_SCALE: f32 = 0.33;
/// Parallel zag-lane spacing as a fraction of the highway stripe offset.
/// Scaled with the thicker stroke so air between lines stays countable.
pub const ZAG_LANE_SPACING_SCALE: f64 = 1.55;
/// One overlay line per zag ring on a single tile (`n_rings` ≤ 3).
pub const MAX_TILE_ZAGS: usize = 3;
/// Two-ended SUM can ink every hitting zag on both tiles (3 + 3).
pub const MAX_EDGE_ZAGS: usize = MAX_TILE_ZAGS * 2;
/// Bead-ring slots on a tile. Same slot count as zag overlays.
pub const MAX_TILE_BEADS: usize = 3;
/// Unmatched bead rings on both tiles of an edge (3 + 3).
pub const MAX_EDGE_BEADS: usize = MAX_TILE_BEADS * 2;
/// Swells on a tile bead-chain ring.
pub const TILE_BEAD_COUNT: u32 = 12;
/// Peak half-width of a tile-ring bead chain, in 22px-tile units.
/// Modest relative to a normal ring stroke (`2.2`).
pub const TILE_BEAD_R: f32 = 1.85;
/// Pinch half-width as a fraction of the peak. Thin, but the strand
/// never breaks — pinch points still touch.
pub const BEAD_PINCH_SCALE: f32 = 0.52;
/// Floor on pinch half-width so a connected strand covers a pixel at
/// board scale (~25px tiles, ~3px arcs).
pub const BEAD_PINCH_MIN: f32 = 1.15;
/// Board-unit spacing between bead *swells* along an arc lane (peak to peak).
pub const ARC_BEAD_SPACING_UNITS: f64 = 0.10;
/// Arc-lane bead peak half-width as a fraction of the arc stroke. The
/// previous `layout.scale * TILE_BEAD_R * 0.35` formula used board-pixel
/// scale and drew ~40px blobs that swallowed the edge.
pub const ARC_BEAD_RADIUS_SCALE: f32 = 0.78;
/// Samples along a tile bead-chain ring so pinches stay smooth.
pub const TILE_BEAD_SAMPLES: u32 = 192;
/// At least this many samples per swell so a pinch is a short ribbon,
/// not a single vanishing quad.
pub const BEAD_SAMPLES_PER_PERIOD: f64 = 8.0;
/// Packed unmatched **normal** colors on one half of a conflict diamond.
pub const MAX_HITCH_COLORS: usize = 3;
pub const ARC_SAMPLES: usize = 96;
/// Tile-ring layout in 22px-tile units; scaled by `radius / PREV_TILE_RADIUS_PX`.
pub const TILE_RING_INSET: f32 = 1.7;
pub const TILE_RING_GAP: f32 = 3.3;
pub const TILE_ZAG_AMP: f32 = 0.80;
/// Tile zag stroke in 22px-tile units. 1.3× the previous `0.90 * 1.3`, still
/// thinner than a normal ring so concentric zags keep air inside the rim.
/// Arc zag stroke is unchanged.
pub const TILE_ZAG_STROKE: f32 = 0.90 * 1.3 * 1.3;
pub const TILE_ZAG_TEETH: u32 = 16;
/// Kept for call-site compatibility; tile zags emit `2 * teeth` sharp corners
/// rather than a densely sampled wave.
pub const TILE_ZAG_SAMPLES: u32 = 96;
/// Tile-rim braid: the old conflict weave, one thread per braid slot.
pub const TILE_BRAID_AMP: f32 = 1.6;
/// Thinner than a zag ring so over/under threads keep visible air between them.
/// 1.3× the previous `0.70 * 1.3`. Arc braid stroke is unchanged.
pub const TILE_BRAID_STROKE: f32 = 0.70 * 1.3 * 1.3;
pub const TILE_BRAID_SAMPLES: u32 = 128;
/// Tile-rim weave period: half the arc conflict period (~2× frequency).
pub const TILE_BRAID_TURN_UNITS: f64 = BRAID_TURN_UNITS * 0.5;
/// Satisfied-braid weave (the old two-ended conflict braid). Amplitude and
/// strand width match that glyph; turn count follows arc length.
pub const BRAID_AMP_UNITS: f32 = 0.030;
pub const BRAID_AMP_CENTER_UNITS: f32 = 0.016;
pub const BRAID_STRAND_WIDTH_SCALE: f32 = 0.78;
/// Board units per full braid twist. The original conflict-weave period
/// (`arc_length / 0.42`), not the zag tooth length.
pub const BRAID_TURN_UNITS: f64 = 0.42;
/// Floor/ceiling on [`braid_turns`] / [`braid_turns_along`], from the original
/// conflict braid (`(arc_length / 0.42).clamp(1.2, 3.6)`).
pub const BRAID_TURNS_MIN: f64 = 1.2;
pub const BRAID_TURNS_MAX: f64 = 3.6;

pub const Z_ARC: f32 = 0.0;
pub const Z_ARC_OVER: f32 = 0.08;
pub const Z_NODE: f32 = 1.0;
pub const Z_TILE: f32 = 2.0;
pub const Z_TILE_RING: f32 = 2.15;
pub const Z_TILE_DOT: f32 = 2.3;
pub const Z_HIGHLIGHT: f32 = 3.0;
/// Last-move capture freeze-frame in the left gutter, above board arcs.
pub const Z_FLASH: f32 = 2.35;
pub const Z_MARKER: f32 = 4.0;
/// Budget-token stack sits above tile rims. Later discs (higher index, toward
/// the board) must have fill **and** rim above the previous disc, or Bevy's
/// z-sort draws every rim on top of every fill and the pile looks like
/// transparent outlined rings.
pub const Z_TOKEN: f32 = 2.40;
pub const Z_TOKEN_STEP: f32 = 0.025;
pub const Z_TOKEN_RIM_EPS: f32 = 0.008;

/// Fill z for budget-token stack index `i` (0 = back of the pile).
pub fn token_stack_fill_z(index: usize) -> f32 {
	Z_TOKEN + index as f32 * Z_TOKEN_STEP
}

/// Rim z for the same disc: above its fill, below the next disc's fill.
pub fn token_stack_rim_z(index: usize) -> f32 {
	token_stack_fill_z(index) + Z_TOKEN_RIM_EPS
}

/// Top HUD band (title, turn, last action, warning) in window pixels.
pub const HUD_TOP_PX: f32 = 112.0;
/// Bottom help line in window pixels.
pub const HELP_BOTTOM_PX: f32 = 36.0;
pub const MARGIN_PX: f32 = 14.0;
pub const BOARD_GAP_PX: f32 = 12.0;
pub const SIDE_MARGIN_PX: f32 = 16.0;
/// Left graveyard panel: fraction of the window width, clamped to
/// [`GRAVEYARD_PANEL_MIN_PX`, `GRAVEYARD_PANEL_MAX_PX`].
pub const GRAVEYARD_PANEL_FRAC: f32 = 0.14;
pub const GRAVEYARD_PANEL_MIN_PX: f32 = 56.0;
pub const GRAVEYARD_PANEL_MAX_PX: f32 = 200.0;
/// Header strip at the top of each graveyard section (label + count).
pub const GRAVEYARD_TITLE_PX: f32 = 34.0;
/// Inner padding of a graveyard section around its tile grid.
pub const GRAVEYARD_PAD_PX: f32 = 8.0;
/// Vertical gap between stacked graveyard sections.
pub const GRAVEYARD_SECTION_GAP_PX: f32 = 8.0;
/// Height of the lower-left history bar (back / position / forward).
pub const HISTORY_BAR_PX: f32 = 30.0;
/// Corner radius of the graveyard panel.
pub const GRAVEYARD_CORNER_PX: f32 = 10.0;
/// Footer strip for the "click to RECOVER" hint inside a section.
pub const GRAVEYARD_HINT_PX: f32 = 22.0;
/// Budget token pile: at most this many discs spread at the full step;
/// longer piles compress so the pile never reaches past
/// [`ViewLayout::budget_stack_reach`] (the graveyard panel starts beyond).
pub const BUDGET_STACK_SPREAD_TOKENS: f32 = 10.0;
/// How long captured tiles stay lit on the board before they disappear.
pub const CAPTURE_LIGHT_SECS: f32 = 1.0;

/// ASCII separator: the default Bevy font cannot draw U+00B7 (`·`), which
/// showed up as tofu boxes between HUD items.
pub const HUD_SEP: &str = " | ";

/// Footer for the current rules. Short enough to fit one line on a desktop
/// window (the old fixed text described the retired control game and ran
/// off the right edge).
pub fn help_text(rules: &RuleSet) -> String {
	if rules.pattern_book.is_some() {
		return pattern_book_help(rules);
	}
	if rules.objective.is_pattern() {
		return match rules.pattern_finish {
			crate::game::PatternFinish::Hold => PATTERN_HOLD_HELP.to_string(),
			crate::game::PatternFinish::Double => PATTERN_DOUBLE_HELP.to_string(),
			crate::game::PatternFinish::Instant if rules.must_add.is_soft() => {
				PATTERN_PAIRS_MUST_ADD_HELP.to_string()
			}
			crate::game::PatternFinish::Instant => PATTERN_PAIRS_HELP.to_string(),
		};
	}
	if rules.objective != Objective::CaptureScore {
		return HELP_TEXT.to_string();
	}
	let spawn = if rules.team_spawn { "onto your diamond" } else { "onto a spawn" };
	let mut s = format!(
		"First to {} captures wins.{HUD_SEP}ADD a bench tile {spawn}{HUD_SEP}MOVE your tile",
		rules.score_target
	);
	if rules.capture_mode.allows_claim() {
		s.push_str(&format!("{HUD_SEP}CLAIM an overwhelmed tile"));
	}
	if rules.graveyard {
		s.push_str(&format!("{HUD_SEP}RECOVER: click the graveyard"));
	}
	s
}

/// Footer including the two-phase skip hint when that mode is live.
/// Two-phase help is a short prefix so the skip control fits a 1280px window.
pub fn help_text_game(game: &Game) -> String {
	if !game.turn_mode().is_two_phase() {
		return help_text(game.rules());
	}
	let mut s = if game.must_add_binds() {
		format!("MUST ADD a surviving home tile{HUD_SEP}MAIN MOVE/SWAP")
	} else {
		format!("PREP ADD/CLAIM/RECOVER (Space skip){HUD_SEP}MAIN MOVE/SWAP")
	};
	if game.rules().objective == Objective::CaptureScore {
		s.push_str(&format!("{HUD_SEP}First to {} captures wins.", game.rules().score_target));
	} else if game.rules().pattern_book.is_some() {
		s.push_str(&format!("{HUD_SEP}Win: complete any shown card"));
	} else if game.rules().objective.is_pattern() {
		let win = match game.rules().pattern_finish {
			crate::game::PatternFinish::Hold => "Win: keep a pair through the reply",
			crate::game::PatternFinish::Double => "Win: two complete pairs at once",
			crate::game::PatternFinish::Instant => "Win: two pairs (skip center)",
		};
		s.push_str(&format!("{HUD_SEP}{win}"));
	}
	s
}

/// Control-game footer (ratchet race), kept for `--ruleset` control runs.
pub const HELP_TEXT: &str =
	"Opening 2-2-1-1 | ADD onto a spawn (1 token) | MOVE your tile | SWAP a 1-ring normal | CLAIM an overwhelmed tile | Win: hold 5 of 9 (ratchets 4-3-2)";

/// Short OTB rules for `--ruleset pattern-pairs`.
pub const PATTERN_PAIRS_HELP: &str =
	"Win: two pairs on one printed circle (skip center). 4-in-a-row or split. Both at once = draw.";

/// Short OTB rules for `--ruleset pattern-book`.
pub fn pattern_book_help(rules: &RuleSet) -> String {
	let names = rules
		.pattern_book
		.map(|b| b.display_names())
		.unwrap_or_else(|| "constellation/crescent/twins".into());
	format!("Win: any shown card ({names}). Both at once = draw.")
}

pub fn format_book_line(rules: &RuleSet) -> Option<String> {
	let book = rules.pattern_book?;
	Some(format!(
		"book {}{} {}{} {}{}",
		book.families[0].glyph(),
		book.families[0].id(),
		book.families[1].glyph(),
		book.families[1].id(),
		book.families[2].glyph(),
		book.families[2].id()
	))
}

/// `--pattern-finish hold`: one-reply snapshot. Threatened sites are shown;
/// occupy one to break.
pub const PATTERN_HOLD_HELP: &str =
	"Win: finish a pair and still own those 4 sites after the reply. Occupy a threatened site to break.";

/// `--pattern-finish double`: two distinct complete masks at instant timing.
pub const PATTERN_DOUBLE_HELP: &str =
	"Win: own two distinct 4-node pairs at once. Same circle or not. Both qualify = draw.";

/// OTB footer when `--must-add soft` is live.
pub const PATTERN_PAIRS_MUST_ADD_HELP: &str =
	"Win: two pairs (skip center). After opening, a surviving ADD onto an empty home node is required.";

/// Traced printed-circle polyline (skip-0 6-cycle).
pub const PATTERN_CIRCLE_RGB: [f32; 3] = [0.95, 0.78, 0.22];
/// Tiles of a completed (or completing) mask.
pub const PATTERN_WIN_RGB: [f32; 3] = [1.00, 0.84, 0.20];
/// Geometric one-away gap that is not a legal winning action.
pub const PATTERN_GAP_RGB: [f32; 3] = [0.62, 0.68, 0.76];
/// Legal action that actually completes a pattern after resolution.
pub const PATTERN_LEGAL_RGB: [f32; 3] = [0.40, 0.92, 0.48];
/// Threatened four-node hold still waiting on the reply (#137).
pub const PATTERN_HOLD_RGB: [f32; 3] = [1.00, 0.55, 0.18];
/// Legal landing that breaks the pending hold.
pub const PATTERN_BREAK_RGB: [f32; 3] = [0.20, 0.78, 0.92];

/// Overlay for `--ruleset pattern-pairs`: the printed circle, winning tiles,
/// geometric gaps, and legal finishing nodes. A geometric hole is not always
/// a legal winning action (suicide ADD, a MOVE that vacates a required tile).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternOverlay {
	pub circle: Vec<NodeId>,
	pub winning: Vec<NodeId>,
	pub owned_threat: Vec<NodeId>,
	pub geometric_gaps: Vec<NodeId>,
	pub legal_finishes: Vec<NodeId>,
	/// Pending hold sites (`--pattern-finish hold`).
	pub hold_sites: Vec<NodeId>,
	/// Destinations of legal replies that empty the pending hold.
	pub hold_breaks: Vec<NodeId>,
}

impl PatternOverlay {
	pub fn is_empty(&self) -> bool {
		self.circle.is_empty()
			&& self.winning.is_empty()
			&& self.owned_threat.is_empty()
			&& self.geometric_gaps.is_empty()
			&& self.legal_finishes.is_empty()
			&& self.hold_sites.is_empty()
			&& self.hold_breaks.is_empty()
	}
}

/// Live pattern overlay, or `None` when the objective is not pattern.
pub fn pattern_overlay(game: &Game) -> Option<PatternOverlay> {
	if !game.rules().is_pattern() {
		return None;
	}
	let set = game.pattern_set()?;
	let mut winning = Vec::new();
	let mut provenance: Option<u8> = None;
	if let Some(report) = game.pattern_report() {
		winning = report.winning_nodes().into_iter().collect();
		provenance = report
			.hits
			.iter()
			.find_map(|h| h.mask.family.is_printed_circle().then_some(h.mask.provenance));
	} else if !game.rules().pattern_finish.is_hold() {
		for player in [Player::One, Player::Two] {
			for mask in set.distinct_matches(game.pattern_occupancy(player)) {
				winning.extend(mask.nodes);
				if provenance.is_none() && mask.family.is_printed_circle() {
					provenance = Some(mask.provenance);
				}
			}
		}
		winning.sort_unstable();
		winning.dedup();
	}
	let mut hold_sites = Vec::new();
	let mut hold_breaks = std::collections::BTreeSet::new();
	if let Some(hold) = game.pattern_hold() {
		hold_sites = hold.nodes().into_iter().collect();
		if provenance.is_none() {
			provenance = hold.masks.first().map(|m| m.provenance);
		}
		for action in game.pattern_hold_break_actions() {
			if let Some(n) = Game::action_destination(action) {
				hold_breaks.insert(n);
			}
		}
	}
	let mut geometric = std::collections::BTreeSet::new();
	let mut owned_threat = std::collections::BTreeSet::new();
	for player in [Player::One, Player::Two] {
		for t in game.pattern_threats(player) {
			geometric.insert(t.missing);
			owned_threat.extend(t.owned);
			if provenance.is_none() && t.mask.family.is_printed_circle() {
				provenance = Some(t.mask.provenance);
			}
		}
	}
	let legal: std::collections::BTreeSet<NodeId> = game
		.pattern_legal_finishes()
		.into_iter()
		.filter_map(|(action, _)| Game::action_destination(action))
		.collect();
	for n in &legal {
		geometric.insert(*n);
	}
	let mut circle_nodes = winning.clone();
	circle_nodes.extend_from_slice(&hold_sites);
	let circle = overlay_printed_circle(game, provenance, &circle_nodes, &owned_threat, &geometric);
	Some(PatternOverlay {
		circle,
		winning,
		owned_threat: owned_threat.into_iter().collect(),
		geometric_gaps: geometric.into_iter().filter(|n| !legal.contains(n)).collect(),
		legal_finishes: legal.into_iter().collect(),
		hold_sites,
		hold_breaks: hold_breaks.into_iter().collect(),
	})
}

fn overlay_printed_circle(
	game: &Game,
	provenance: Option<u8>,
	winning: &[NodeId],
	owned: &std::collections::BTreeSet<NodeId>,
	gaps: &std::collections::BTreeSet<NodeId>,
) -> Vec<NodeId> {
	let Ok(cycles) = crate::pattern::printed_circle_cycles(game.board()) else {
		return Vec::new();
	};
	if let Some(i) = provenance {
		if let Some(c) = cycles.get(i as usize) {
			return c.clone();
		}
	}
	let example = crate::pattern::EXAMPLE_CIRCLE;
	let interesting: std::collections::BTreeSet<NodeId> =
		winning.iter().chain(owned.iter()).chain(gaps.iter()).copied().collect();
	if example.iter().any(|n| interesting.contains(n)) {
		if cycles.iter().any(|c| cycle_rot_eq(c, &example)) {
			return example.to_vec();
		}
	}
	cycles
		.into_iter()
		.max_by_key(|c| c.iter().filter(|n| interesting.contains(n)).count())
		.unwrap_or_default()
}

fn cycle_rot_eq(a: &[NodeId], e: &[NodeId]) -> bool {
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

pub const SETUP_HELP_TEXT: &str =
	"Pick 7, both reveal, then 4 from reserves. Cap: 6 rings of each non-normal type on the 11-tile bench (zag, braid, bead; a 3-braid uses 3 of 6, a 1-slot braid uses 1). Normal uncapped.";

pub const NEUTRAL_ARC_RGB: [f32; 3] = [0.38, 0.40, 0.45];
pub const BG_RGB: [f32; 3] = [0.07, 0.08, 0.10];
pub const P1_FILL_RGB: [f32; 3] = [0.91, 0.89, 0.82];
pub const P2_FILL_RGB: [f32; 3] = [0.12, 0.12, 0.14];
pub const SPAWN_RGB: [f32; 3] = [0.93, 0.84, 0.43];
/// Team spawn zone tint for P1 (light team) under team spawn.
pub const P1_SPAWN_RGB: [f32; 3] = [0.91, 0.89, 0.82];
/// Team spawn zone tint for P2 (dark team): a slate that reads on the
/// dark background where the P2 fill would vanish.
pub const P2_SPAWN_RGB: [f32; 3] = [0.47, 0.54, 0.70];
/// Graveyard panel: body fill, header strip, border, label, count badge.
pub const GRAVEYARD_FILL_RGB: [f32; 3] = [0.13, 0.14, 0.18];
pub const GRAVEYARD_HEADER_RGB: [f32; 3] = [0.20, 0.22, 0.28];
pub const GRAVEYARD_FRAME_RGB: [f32; 3] = [0.40, 0.43, 0.52];
pub const GRAVEYARD_TITLE_RGB: [f32; 3] = [0.93, 0.94, 0.96];
pub const GRAVEYARD_BADGE_RGB: [f32; 3] = [0.55, 0.36, 0.40];
pub const GRAVEYARD_EMPTY_RGB: [f32; 3] = [0.52, 0.55, 0.62];
/// History bar fill while a past position is shown.
pub const HISTORY_ACTIVE_RGB: [f32; 3] = [0.30, 0.24, 0.12];
/// Captured tiles lighting up on the board before removal.
pub const CAPTURE_LIGHT_RGB: [f32; 3] = [1.00, 0.36, 0.30];
pub const CAPTURE_LIGHT_CORE_RGB: [f32; 3] = [1.00, 0.86, 0.80];
/// The acting tile / move that caused the capture.
pub const CAPTURE_CAUSE_RGB: [f32; 3] = [0.40, 0.90, 1.00];
pub const NODE_RGB: [f32; 3] = [0.75, 0.75, 0.75];
pub const CENTER_RGB: [f32; 3] = [0.85, 0.85, 0.85];
pub const HIGHLIGHT_RGB: [f32; 3] = [0.95, 0.85, 0.25];
pub const DEST_RGB: [f32; 3] = [0.55, 0.85, 1.00];
/// Occupied SWAP partner highlight. Distinct from MOVE-dest cyan.
pub const SWAP_RGB: [f32; 3] = [0.95, 0.45, 0.75];
/// Extra-turn CONVERT target (opponent tile, stays put). Distinct from SWAP pink.
pub const CONVERT_RGB: [f32; 3] = [0.45, 0.95, 0.55];
/// Amber outline on a tile that just landed (token stack or bench) after
/// a capture. Distinct from selection gold.
pub const CAPTURE_GLOW_RGB: [f32; 3] = [1.00, 0.72, 0.28];
pub const CAPTURE_GLOW_INNER_RGB: [f32; 3] = [0.99, 0.94, 0.82];
/// Rim on a blank budget token so dark P2 blanks stay visible.
pub const BLANK_TOKEN_RIM_RGB: [f32; 3] = [0.55, 0.56, 0.58];
/// Bottom notch in a 1-mark tile ring (~64°). Rings are a C opening down.
pub const TILE_RING_NOTCH_1: f32 = 64.0 * std::f32::consts::PI / 180.0;
/// Notch for 2 marks (~72°).
pub const TILE_RING_NOTCH_2: f32 = 72.0 * std::f32::consts::PI / 180.0;
/// Notch for 3 marks (~80°), wide enough that marks do not overlap the ends.
pub const TILE_RING_NOTCH_3: f32 = 80.0 * std::f32::consts::PI / 180.0;
/// Top emblem notch (~70°). Wide enough for two vertical zags or a moon.
pub const TILE_EMBLEM_NOTCH: f32 = 70.0 * std::f32::consts::PI / 180.0;
/// Samples along an open tile-ring arc.
pub const TILE_RING_ARC_SAMPLES: u32 = 96;
/// Samples around a capture-dot warped through tile polar coordinates.
pub const TILE_MARK_DOT_SAMPLES: u32 = 28;
/// Samples along each triangle edge so the sides follow the tile arc.
pub const TILE_MARK_TRI_EDGE_SAMPLES: u32 = 10;

/// Unusable surplus or unfilled blanks: opaque owner-fill face, rim only.
pub fn budget_slot_is_blank_face(token: &BudgetToken, index: usize, usable: usize) -> bool {
	index >= usable || matches!(token, BudgetToken::Blank)
}

/// Desktop light-up of the last capture: the removed tiles stay drawn on
/// their nodes, glowing, for [`CAPTURE_LIGHT_SECS`], with the acting
/// tile / move that caused it outlined; then they disappear. Purely
/// visual: the game has already removed them, and only the desktop client
/// times it (headless play and benches never wait on it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptureLight {
	/// Removed tiles at the node they were removed from (pre-removal owner).
	pub removed: Vec<(NodeId, Tile)>,
	/// Nodes of the acting tile(s) after the action (ADD / MOVE landing,
	/// both SWAP ends, CONVERT target).
	pub cause: Vec<NodeId>,
	/// MOVE origin, for the cause trail.
	pub cause_from: Option<NodeId>,
	/// Tag drawn by the cause, e.g. "P2 ADD".
	pub cause_label: String,
	/// MOVE route (arc indices in travel order, [`Game::move_path`]),
	/// traced from `cause_from` to the landing node.
	pub route: Vec<usize>,
}

impl CaptureLight {
	/// `None` when the action removed nothing.
	pub fn from_action(action: Action, outcome: &ActionOutcome) -> Option<Self> {
		if outcome.removals.is_empty() {
			return None;
		}
		let (cause, cause_from, verb) = match action {
			Action::Add { node, .. } => (vec![node], None, "ADD"),
			Action::Move { from, to } => (vec![to], Some(from), "MOVE"),
			Action::Swap { from, to } => (vec![from, to], None, "SWAP"),
			Action::Convert { node } => (vec![node], None, "CONVERT"),
			Action::Claim { node } => (vec![node], None, "CLAIM"),
			_ => (Vec::new(), None, ""),
		};
		Some(Self {
			removed: outcome.removals.iter().map(|r| (r.node, r.tile)).collect(),
			cause,
			cause_from,
			cause_label: format!("{} {verb}", outcome.player.label()).trim().to_string(),
			route: Vec::new(),
		})
	}

	pub fn with_route(mut self, route: Vec<usize>) -> Self {
		self.route = route;
		self
	}

	pub fn removed_at(&self, node: NodeId) -> Option<Tile> {
		self.removed.iter().find(|(n, _)| *n == node).map(|(_, t)| *t)
	}
}

/// Board-space polyline along `route` (arc indices) starting at `from`:
/// each arc is sampled in travel direction, so the trace follows the
/// rosette's circles rather than cutting straight across.
pub fn route_polyline(board: &Board, from: NodeId, route: &[usize]) -> Vec<[f64; 2]> {
	let mut pts = vec![board.position(from)];
	let mut at = from;
	for &i in route {
		let Some(arc) = board.arcs().get(i) else {
			break;
		};
		let mut seg = arc.sample(24);
		if arc.from == at {
			at = arc.to;
		} else {
			seg.reverse();
			at = arc.from;
		}
		pts.extend(seg.into_iter().skip(1));
	}
	pts
}

/// Filled triangle arrow inside a history button rect (world coords).
pub fn history_arrow(rect: [f32; 4], forward: bool) -> Vec<[f32; 2]> {
	let cx = 0.5 * (rect[0] + rect[2]);
	let cy = 0.5 * (rect[1] + rect[3]);
	let h = 0.28 * (rect[3] - rect[1]);
	let w = 0.8 * h;
	if forward {
		vec![[cx - w, cy - h], [cx + w, cy], [cx - w, cy + h]]
	} else {
		vec![[cx + w, cy + h], [cx - w, cy], [cx + w, cy - h]]
	}
}

/// One step of the client's position history.
#[derive(Clone, Debug)]
pub struct HistoryEntry {
	pub game: Game,
	/// What the step shows, e.g. "after P1 MOVE 19->4 (before captures)".
	pub label: String,
	/// Half position: the action is placed, captures not yet evaluated.
	pub half: bool,
	/// On a half position: the tiles about to be captured and the cause.
	pub pending: Option<CaptureLight>,
}

/// Read-only position history: full positions after every action plus
/// half positions (before captures) for actions that captured. The last
/// entry is always the live position; `view == None` means live.
#[derive(Clone, Debug, Default)]
pub struct History {
	pub entries: Vec<HistoryEntry>,
	pub view: Option<usize>,
}

impl History {
	pub fn start(game: &Game) -> Self {
		Self {
			entries: vec![HistoryEntry {
				game: game.clone(),
				label: "start".into(),
				half: false,
				pending: None,
			}],
			view: None,
		}
	}

	/// Record one applied action: `half` is the pre-capture position (kept
	/// only when the action captured), `after` the resolved one.
	pub fn record(&mut self, desc: &str, half: Option<(Game, CaptureLight)>, after: &Game) {
		if let Some((g, light)) = half {
			self.entries.push(HistoryEntry {
				game: g,
				label: format!("{desc} (before captures)"),
				half: true,
				pending: Some(light),
			});
		}
		self.entries.push(HistoryEntry {
			game: after.clone(),
			label: format!("after {desc}"),
			half: false,
			pending: None,
		});
	}

	pub fn is_live(&self) -> bool {
		self.view.is_none()
	}

	pub fn viewed(&self) -> Option<&HistoryEntry> {
		self.view.and_then(|i| self.entries.get(i))
	}

	/// Step back one entry (from live: the entry before the live one).
	pub fn back(&mut self) {
		let last = self.entries.len().saturating_sub(1);
		self.view = match self.view {
			None if last > 0 => Some(last - 1),
			None => None,
			Some(i) => Some(i.saturating_sub(1)),
		};
	}

	/// Step forward; reaching the last entry returns to live.
	pub fn forward(&mut self) {
		let last = self.entries.len().saturating_sub(1);
		self.view = match self.view {
			Some(i) if i + 1 < last => Some(i + 1),
			_ => None,
		};
	}

	pub fn go_live(&mut self) {
		self.view = None;
	}

	/// Bar label: "LIVE" or "i/n" (1-based over the non-live entries),
	/// with a trailing "*" on a half position.
	pub fn bar_label(&self) -> String {
		match self.viewed() {
			None => "LIVE".into(),
			Some(e) => format!(
				"{}/{}{}",
				self.view.unwrap_or(0) + 1,
				self.entries.len().saturating_sub(1),
				if e.half { "*" } else { "" }
			),
		}
	}
}

/// Short action text for history labels.
pub fn action_desc(player: Player, action: Action) -> String {
	let p = player.label();
	match action {
		Action::Add { node, .. } => format!("{p} ADD {node}"),
		Action::Move { from, to } => format!("{p} MOVE {from}->{to}"),
		Action::Swap { from, to } => format!("{p} SWAP {from}<->{to}"),
		Action::Convert { node } => format!("{p} CONVERT {node}"),
		Action::Claim { node } => format!("{p} CLAIM {node}"),
		Action::Recover => format!("{p} RECOVER"),
		Action::Pass => format!("{p} PASS"),
	}
}

/// Glow strength in `[0, 1]` at `t` seconds into the light-up: a fast
/// rise, two pulses, then a fade so the removal reads as the end of it.
pub fn capture_light_strength(t: f32) -> f32 {
	let d = CAPTURE_LIGHT_SECS;
	if !(0.0..d).contains(&t) {
		return 0.0;
	}
	let u = t / d;
	let rise = (u / 0.12).min(1.0);
	let fade = ((1.0 - u) / 0.25).min(1.0);
	let pulse = 0.75 + 0.25 * (u * std::f32::consts::TAU * 2.0).cos();
	(rise * fade * pulse).clamp(0.0, 1.0)
}

/// Closed rounded-rectangle outline (world coords, counter-clockwise,
/// first point not repeated). `rect` is `[left, bottom, right, top]`.
pub fn rounded_rect_points(rect: [f32; 4], radius: f32) -> Vec<[f32; 2]> {
	let [l, b, r, t] = rect;
	let rad = radius.min(0.5 * (r - l)).min(0.5 * (t - b)).max(0.0);
	let segs = 6;
	let corners = [
		([r - rad, b + rad], -0.5f32),
		([r - rad, t - rad], 0.0),
		([l + rad, t - rad], 0.5),
		([l + rad, b + rad], 1.0),
	];
	let mut out = Vec::with_capacity(4 * (segs + 1));
	for (c, start) in corners {
		for i in 0..=segs {
			let a = (start + 0.5 * i as f32 / segs as f32) * std::f32::consts::PI;
			out.push([c[0] + rad * a.cos(), c[1] + rad * a.sin()]);
		}
	}
	out
}

/// Visual-only snapshot of captures from the last applied action. Not part of
/// game rules: UI and the PNG renderer keep this beside `Game`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureFlash {
	pub mover: Player,
	pub dest: Option<CaptureDest>,
	/// Bench dest: tiles with mover ownership (the flip onto the hand).
	/// Tokens dest: original owner on the stored tile; the stack itself is
	/// the mover's.
	pub tiles: Vec<Tile>,
}

impl CaptureFlash {
	pub fn empty() -> Self {
		Self { mover: Player::One, dest: None, tiles: Vec::new() }
	}

	pub fn from_outcome(outcome: &ActionOutcome) -> Self {
		if outcome.removals.is_empty() {
			return Self::empty();
		}
		let dest = outcome.removals.first().map(|r| r.dest);
		Self {
			mover: outcome.player,
			dest,
			tiles: outcome
				.removals
				.iter()
				.map(|r| {
					let mut t = r.tile;
					if r.dest == CaptureDest::Bench {
						t.owner = outcome.player;
					}
					t
				})
				.collect(),
		}
	}

	pub fn is_empty(&self) -> bool {
		self.tiles.is_empty()
	}

	pub fn contains_id(&self, id: u32) -> bool {
		self.tiles.iter().any(|t| t.id == id)
	}

	pub fn highlights_dest(&self, dest: CaptureDest) -> bool {
		self.dest == Some(dest) && !self.tiles.is_empty()
	}

	pub fn highlights_tile(&self, id: u32, dest: CaptureDest) -> bool {
		self.highlights_dest(dest) && self.contains_id(id)
	}
}

/// Peak half-width of a bead chain on an arc lane, in pixels.
pub fn arc_bead_radius(arc_width: f32) -> f32 {
	(arc_width * ARC_BEAD_RADIUS_SCALE).max(1.15)
}

/// Pinch half-width of a bead chain. Stays positive so swells connect, but
/// never thicker than the peak (tiny freeze-frame tiles would otherwise
/// invert swell and pinch and merge concentric bead rings).
pub fn bead_pinch(half_w: f32) -> f32 {
	let peak_cap = (half_w * 0.85).max(0.2);
	let floor = BEAD_PINCH_MIN.min(peak_cap);
	(half_w * BEAD_PINCH_SCALE).max(floor).min(peak_cap)
}

/// Usable budget, or `usable+surplus` when tokens exceed the remaining deck.
pub fn format_budget(game: &Game, player: Player) -> String {
	let usable = game.budget(player);
	let surplus = game.budget_surplus(player);
	if surplus == 0 {
		usable.to_string()
	} else {
		format!("{usable}+{surplus}")
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArcPaint {
	/// Normal-channel glyph, or Neutral/Hidden when that channel is omitted.
	pub body: ArcBody,
	/// Zag strokes **from** the arc's `from` tile, fanning out on the + side.
	/// Used for one-ended potentials.
	pub zags_from: [Option<TileColor>; MAX_TILE_ZAGS],
	/// Zag strokes **from** the arc's `to` tile, fanning out on the − side.
	pub zags_to: [Option<TileColor>; MAX_TILE_ZAGS],
	/// Realized zag mismatches bundled on the zag lane (SUM / MAX two-ended
	/// edges). One-ended edges leave this empty.
	pub zags_mid: [Option<TileColor>; MAX_EDGE_ZAGS],
	/// Braid-channel glyph. Independent of [`Self::body`].
	pub braid: Option<BraidLane>,
	/// Bead discs **from** the arc's `from` tile (one-ended potentials).
	pub beads_from: [Option<TileColor>; MAX_TILE_BEADS],
	/// Bead discs **from** the arc's `to` tile.
	pub beads_to: [Option<TileColor>; MAX_TILE_BEADS],
	/// Unmatched bead rings bundled on the bead lane (two-ended).
	pub beads_mid: [Option<TileColor>; MAX_EDGE_BEADS],
	/// Single matched-bead color when any bead on the edge is matched.
	pub bead_match: Option<TileColor>,
	/// IndependentMax (and Additive `--bead-scoring shared`): bead discs sit
	/// on the normal lane. Additive Independent keeps a fourth bead lane.
	pub beads_folded: bool,
}

/// Braid lane: a fulfilled (or one-ended potential) weave, or a failed braid
/// whose threads wrap a midpoint diamond — analogous to a normal hitch.
///
/// Failed halves use **that tile's own** braid colors, not a union: each
/// side weaves toward the middle and they meet at the diamond. A missing
/// braid on one side leaves that half empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BraidLane {
	Weave { colors: [Option<TileColor>; 3] },
	Failed { from: [Option<TileColor>; 3], to: [Option<TileColor>; 3] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcBody {
	Neutral,
	Solid {
		color: TileColor,
		thick: bool,
	},
	/// Midpoint diamond joining unmatched leftover **normal** colors. The
	/// normal channel only: leftover highways wrap one pair of edges as a
	/// bundle. Braid failure is a separate lane, not mixed into this hitch.
	Hitch {
		from: [Option<TileColor>; MAX_HITCH_COLORS],
		to: [Option<TileColor>; MAX_HITCH_COLORS],
	},
	/// Parallel highway stripes: one-ended undecided edges, or two-ended
	/// edges that match more than one normal color.
	Stripes {
		a: TileColor,
		b: TileColor,
		zag_a: bool,
		zag_b: bool,
	},
	/// No normal-channel connection line. Used when only zag, braid, and/or
	/// bead lanes fire, or a one-ended special-only edge.
	Hidden,
}

impl ArcPaint {
	fn no_zags() -> [Option<TileColor>; MAX_TILE_ZAGS] {
		[None; MAX_TILE_ZAGS]
	}

	fn no_mid() -> [Option<TileColor>; MAX_EDGE_ZAGS] {
		[None; MAX_EDGE_ZAGS]
	}

	fn no_beads() -> [Option<TileColor>; MAX_TILE_BEADS] {
		[None; MAX_TILE_BEADS]
	}

	fn no_bead_mid() -> [Option<TileColor>; MAX_EDGE_BEADS] {
		[None; MAX_EDGE_BEADS]
	}

	fn with_sides(
		body: ArcBody,
		zags_from: [Option<TileColor>; MAX_TILE_ZAGS],
		zags_to: [Option<TileColor>; MAX_TILE_ZAGS],
	) -> Self {
		Self {
			body,
			zags_from,
			zags_to,
			zags_mid: Self::no_mid(),
			braid: None,
			beads_from: Self::no_beads(),
			beads_to: Self::no_beads(),
			beads_mid: Self::no_bead_mid(),
			bead_match: None,
			beads_folded: true,
		}
	}

	pub fn with_braid(mut self, braid: BraidLane) -> Self {
		self.braid = Some(braid);
		self
	}

	pub fn has_normal_lane(self) -> bool {
		matches!(self.body, ArcBody::Solid { .. } | ArcBody::Stripes { .. } | ArcBody::Hitch { .. })
	}

	pub fn has_zag_lane(self) -> bool {
		self.zag_count() > 0
	}

	pub fn has_braid_lane(self) -> bool {
		self.braid.is_some()
	}

	pub fn has_bead_lane(self) -> bool {
		self.bead_count() > 0 || self.bead_match.is_some()
	}

	/// Lane offsets in order (normal, zag, braid, bead). Folded beads share
	/// the normal lane. Separate beads (`beads_folded == false`) occupy the
	/// fourth channel slot. Absent channels are `None`.
	pub fn lane_offsets(self, pitch: f64) -> [Option<f64>; 4] {
		if self.beads_folded {
			let mut offs = channel_lane_offsets(
				self.has_normal_lane() || self.has_bead_lane(),
				self.has_zag_lane(),
				self.has_braid_lane(),
				false,
				pitch,
			);
			if self.has_bead_lane() {
				offs[3] = offs[0];
			}
			offs
		} else {
			channel_lane_offsets(
				self.has_normal_lane(),
				self.has_zag_lane(),
				self.has_braid_lane(),
				self.has_bead_lane(),
				pitch,
			)
		}
	}

	pub fn neutral() -> Self {
		Self::with_sides(ArcBody::Neutral, Self::no_zags(), Self::no_zags())
	}

	pub fn solid(color: TileColor, thick: bool) -> Self {
		Self::with_sides(ArcBody::Solid { color, thick }, Self::no_zags(), Self::no_zags())
	}

	pub fn hitch(
		from: [Option<TileColor>; MAX_HITCH_COLORS],
		to: [Option<TileColor>; MAX_HITCH_COLORS],
	) -> Self {
		Self::with_sides(ArcBody::Hitch { from, to }, Self::no_zags(), Self::no_zags())
	}

	pub fn stripes(a: TileColor, b: TileColor, zag_a: bool, zag_b: bool) -> Self {
		Self::with_sides(ArcBody::Stripes { a, b, zag_a, zag_b }, Self::no_zags(), Self::no_zags())
	}

	pub fn braid(colors: [Option<TileColor>; 3]) -> Self {
		Self::with_sides(ArcBody::Hidden, Self::no_zags(), Self::no_zags())
			.with_braid(BraidLane::Weave { colors })
	}

	pub fn failed_braid(from: [Option<TileColor>; 3], to: [Option<TileColor>; 3]) -> Self {
		Self::with_sides(ArcBody::Hidden, Self::no_zags(), Self::no_zags())
			.with_braid(BraidLane::Failed { from, to })
	}

	pub fn zag_count(self) -> usize {
		self.zag_from_count() + self.zag_to_count() + self.zag_mid_count()
	}

	pub fn zag_from_count(self) -> usize {
		self.zags_from.iter().filter(|z| z.is_some()).count()
	}

	pub fn zag_to_count(self) -> usize {
		self.zags_to.iter().filter(|z| z.is_some()).count()
	}

	pub fn zag_mid_count(self) -> usize {
		self.zags_mid.iter().filter(|z| z.is_some()).count()
	}

	pub fn bead_count(self) -> usize {
		self.bead_from_count() + self.bead_to_count() + self.bead_mid_count()
	}

	pub fn bead_from_count(self) -> usize {
		self.beads_from.iter().filter(|z| z.is_some()).count()
	}

	pub fn bead_to_count(self) -> usize {
		self.beads_to.iter().filter(|z| z.is_some()).count()
	}

	pub fn bead_mid_count(self) -> usize {
		self.beads_mid.iter().filter(|z| z.is_some()).count()
	}

	/// Independent-max HUD: keep only the max-match channel and the
	/// max-mismatch channel. Quiet and losing channels are omitted. One
	/// channel can win both.
	pub fn keep_independent_max_lanes(mut self, ch: EdgeChannels) -> Self {
		let match_k = ch.max_match_kind();
		let mismatch_k = ch.max_mismatch_kind();
		let keep_normal_match = match_k == Some(ChannelKind::Normal);
		let keep_normal_mis = mismatch_k == Some(ChannelKind::Normal);
		self.body = match self.body {
			ArcBody::Solid { .. } | ArcBody::Stripes { .. } if !keep_normal_match => {
				ArcBody::Hidden
			}
			ArcBody::Hitch { .. } if !keep_normal_mis => ArcBody::Hidden,
			other => other,
		};
		if mismatch_k != Some(ChannelKind::Zag) {
			self.zags_from = Self::no_zags();
			self.zags_to = Self::no_zags();
			self.zags_mid = Self::no_mid();
		}
		self.braid = match self.braid {
			Some(BraidLane::Weave { colors }) if match_k == Some(ChannelKind::Braid) => {
				Some(BraidLane::Weave { colors })
			}
			Some(BraidLane::Failed { from, to }) if mismatch_k == Some(ChannelKind::Braid) => {
				Some(BraidLane::Failed { from, to })
			}
			_ => None,
		};
		// Beads are part of the normal channel: keep their discs whenever the
		// normal (or bead) component is a winning match or mismatch. Do not
		// drop them just because zag won a mismatch tie.
		let keep_beads = match_k == Some(ChannelKind::Normal)
			|| match_k == Some(ChannelKind::Bead)
			|| mismatch_k == Some(ChannelKind::Normal)
			|| mismatch_k == Some(ChannelKind::Bead);
		if !keep_beads {
			self.bead_match = None;
			self.beads_from = Self::no_beads();
			self.beads_to = Self::no_beads();
			self.beads_mid = Self::no_bead_mid();
		}
		self
	}

	/// Extremum HUD: one winning effect (or a quiet/neutral contact).
	/// Equal winning types on one side count once (same kind order as
	/// independent-max). Raw firing channels stay available via
	/// [`arc_paint`] for inspection.
	pub fn keep_extremum_lanes(self, ch: EdgeChannels) -> Self {
		self.keep_extremum_lanes_directed(ch, ch)
	}

	/// Directed extremum paint. Symmetric contacts (`from_recv` and
	/// `to_recv` resolve the same) use the undirected max. When endpoints
	/// disagree (Two Zag Zs), keep the winning effect on the affected
	/// endpoint only.
	pub fn keep_extremum_lanes_directed(
		mut self,
		from_recv: EdgeChannels,
		to_recv: EdgeChannels,
	) -> Self {
		let from_score = from_recv.extremum_score();
		let to_score = to_recv.extremum_score();
		if from_score == to_score {
			let ch = EdgeChannels {
				normal_match: from_recv.normal_match.max(to_recv.normal_match),
				normal_mismatch: from_recv.normal_mismatch.max(to_recv.normal_mismatch),
				zag_mismatch: from_recv.zag_mismatch.max(to_recv.zag_mismatch),
				braid_match: from_recv.braid_match.max(to_recv.braid_match),
				braid_mismatch: from_recv.braid_mismatch.max(to_recv.braid_mismatch),
				bead_match: from_recv.bead_match.max(to_recv.bead_match),
				bead_mismatch: from_recv.bead_mismatch.max(to_recv.bead_mismatch),
			};
			return self.keep_extremum_one_side(ch.extremum_score(), ch);
		}
		// Endpoints differ: apply each receiver's winner to that end, then
		// drop any channel neither end won.
		let from_kept = self.keep_extremum_one_side(from_score, from_recv);
		let to_kept = self.keep_extremum_one_side(to_score, to_recv);
		self.body = if from_score.0 > 0 || to_score.0 > 0 {
			if from_kept.has_normal_lane() {
				from_kept.body
			} else {
				to_kept.body
			}
		} else {
			ArcBody::Hidden
		};
		let from_zag = from_score.1 > 0 && from_recv.max_mismatch_kind() == Some(ChannelKind::Zag);
		let to_zag = to_score.1 > 0 && to_recv.max_mismatch_kind() == Some(ChannelKind::Zag);
		if from_zag && !to_zag {
			self.zags_to = Self::no_zags();
		} else if to_zag && !from_zag {
			self.zags_from = Self::no_zags();
		} else if !from_zag && !to_zag {
			self.zags_from = Self::no_zags();
			self.zags_to = Self::no_zags();
			self.zags_mid = Self::no_mid();
		}
		let keep_braid_match = (from_score.0 > 0
			&& from_recv.max_match_kind() == Some(ChannelKind::Braid))
			|| (to_score.0 > 0 && to_recv.max_match_kind() == Some(ChannelKind::Braid));
		let keep_braid_fail = (from_score.1 > 0
			&& from_recv.max_mismatch_kind() == Some(ChannelKind::Braid))
			|| (to_score.1 > 0 && to_recv.max_mismatch_kind() == Some(ChannelKind::Braid));
		self.braid = match self.braid {
			Some(BraidLane::Weave { colors }) if keep_braid_match => {
				Some(BraidLane::Weave { colors })
			}
			Some(BraidLane::Failed { from, to }) if keep_braid_fail => {
				Some(BraidLane::Failed { from, to })
			}
			_ => None,
		};
		let keep_beads = matches!(from_recv.max_match_kind(), Some(ChannelKind::Bead))
			&& from_score.0 > 0
			|| matches!(to_recv.max_match_kind(), Some(ChannelKind::Bead)) && to_score.0 > 0
			|| matches!(
				from_recv.max_mismatch_kind(),
				Some(ChannelKind::Bead | ChannelKind::Normal)
			) && from_score.1 > 0
			|| matches!(to_recv.max_mismatch_kind(), Some(ChannelKind::Bead | ChannelKind::Normal))
				&& to_score.1 > 0;
		if !keep_beads {
			self.bead_match = None;
			self.beads_from = Self::no_beads();
			self.beads_to = Self::no_beads();
			self.beads_mid = Self::no_bead_mid();
		}
		self
	}

	fn keep_extremum_one_side(mut self, resolved: (i32, i32), ch: EdgeChannels) -> Self {
		let (m, x) = resolved;
		if m == 0 && x == 0 {
			self.body = ArcBody::Neutral;
			self.zags_from = Self::no_zags();
			self.zags_to = Self::no_zags();
			self.zags_mid = Self::no_mid();
			self.braid = None;
			self.bead_match = None;
			self.beads_from = Self::no_beads();
			self.beads_to = Self::no_beads();
			self.beads_mid = Self::no_bead_mid();
			return self;
		}
		if m > x {
			let match_k = ch.max_match_kind();
			self.body = match self.body {
				ArcBody::Solid { .. } | ArcBody::Stripes { .. }
					if match_k == Some(ChannelKind::Normal) =>
				{
					self.body
				}
				_ => ArcBody::Hidden,
			};
			self.zags_from = Self::no_zags();
			self.zags_to = Self::no_zags();
			self.zags_mid = Self::no_mid();
			self.braid = match self.braid {
				Some(BraidLane::Weave { colors }) if match_k == Some(ChannelKind::Braid) => {
					Some(BraidLane::Weave { colors })
				}
				_ => None,
			};
			let keep_beads =
				match_k == Some(ChannelKind::Bead) || match_k == Some(ChannelKind::Normal);
			if !keep_beads {
				self.bead_match = None;
				self.beads_from = Self::no_beads();
				self.beads_to = Self::no_beads();
				self.beads_mid = Self::no_bead_mid();
			}
			return self;
		}
		let mismatch_k = ch.max_mismatch_kind();
		self.body = match self.body {
			ArcBody::Hitch { .. } if mismatch_k == Some(ChannelKind::Normal) => self.body,
			_ => ArcBody::Hidden,
		};
		if mismatch_k != Some(ChannelKind::Zag) {
			self.zags_from = Self::no_zags();
			self.zags_to = Self::no_zags();
			self.zags_mid = Self::no_mid();
		}
		self.braid = match self.braid {
			Some(BraidLane::Failed { from, to }) if mismatch_k == Some(ChannelKind::Braid) => {
				Some(BraidLane::Failed { from, to })
			}
			_ => None,
		};
		let keep_beads =
			mismatch_k == Some(ChannelKind::Bead) || mismatch_k == Some(ChannelKind::Normal);
		if !keep_beads {
			self.bead_match = None;
			self.beads_from = Self::no_beads();
			self.beads_to = Self::no_beads();
			self.beads_mid = Self::no_bead_mid();
		}
		self
	}
}

pub fn shared_normal_colors(a: Tile, b: Tile) -> [Option<TileColor>; 2] {
	matched_normal_colors(a, b)
}

/// Unique colors that score a folded-normal match: a normal- or bead-ring
/// color of either tile that appears among the other tile's non-zag colors.
pub fn matched_normal_colors(a: Tile, b: Tile) -> [Option<TileColor>; 2] {
	let mut out = [None; 2];
	let mut n = 0usize;
	for (src, dst) in [(a, b), (b, a)] {
		for (i, &c) in src.ring_colors().iter().enumerate() {
			if !src.ring_type[i].is_folded_normal() || !dst.has_non_zag_color(c) {
				continue;
			}
			if !out.contains(&Some(c)) && n < 2 {
				out[n] = Some(c);
				n += 1;
			}
		}
	}
	out
}

/// This tile's braid-lane threads, or empty when it has no 2-/3-slot braid.
pub fn side_braid_colors(tile: Tile) -> [Option<TileColor>; 3] {
	side_braid_colors_min(tile, 2)
}

fn side_braid_colors_min(tile: Tile, min_size: u8) -> [Option<TileColor>; 3] {
	if tile.braid_ring_count() >= min_size {
		tile.braid_colors()
	} else {
		[None; 3]
	}
}

/// Unique colors that score a **normal-only** match (beads excluded).
fn matched_true_normal_colors(a: Tile, b: Tile) -> [Option<TileColor>; 2] {
	let mut out = [None; 2];
	let mut n = 0usize;
	for (src, dst) in [(a, b), (b, a)] {
		for (i, &c) in src.ring_colors().iter().enumerate() {
			if !src.ring_type[i].is_normal() || !dst.has_non_zag_color(c) {
				continue;
			}
			if !out.contains(&Some(c)) && n < 2 {
				out[n] = Some(c);
				n += 1;
			}
		}
	}
	out
}

/// Leftover unique **normal** colors on `tile` (beads excluded).
fn unique_true_normals(tile: Tile) -> [Option<TileColor>; MAX_HITCH_COLORS] {
	let mut out = [None; MAX_HITCH_COLORS];
	let mut n = 0usize;
	for k in 0..tile.ring_strokes() {
		if !tile.stroke_type(k).is_normal() {
			continue;
		}
		let c = tile.stroke_color(k);
		if !out.contains(&Some(c)) && n < MAX_HITCH_COLORS {
			out[n] = Some(c);
			n += 1;
		}
	}
	out
}

/// Parallel-lane offsets for the fixed order normal, zag, braid, bead.
/// Omitted channels are `None`. One active lane sits on the centerline;
/// two straddle it; three use `+pitch`, `0`, `−pitch`; four use
/// `±1.5 pitch` and `±0.5 pitch`. Quiet beads leave the 1–3 layout unchanged.
pub fn channel_lane_offsets(
	normal: bool,
	zag: bool,
	braid: bool,
	bead: bool,
	pitch: f64,
) -> [Option<f64>; 4] {
	let flags = [normal, zag, braid, bead];
	let n = flags.iter().filter(|on| **on).count();
	let slots = match n {
		2 => [pitch, -pitch, 0.0, 0.0],
		3 => [pitch, 0.0, -pitch, 0.0],
		4 => [1.5 * pitch, 0.5 * pitch, -0.5 * pitch, -1.5 * pitch],
		_ => [0.0, 0.0, 0.0, 0.0],
	};
	let mut i = 0usize;
	let mut out = [None; 4];
	for (k, on) in flags.iter().enumerate() {
		if *on {
			out[k] = Some(slots[i]);
			i += 1;
		}
	}
	out
}

pub fn channel_lane_pitch(stripe_off: f64) -> f64 {
	stripe_off.abs() * 2.4
}

fn pack_zags(colors: impl IntoIterator<Item = TileColor>) -> [Option<TileColor>; MAX_TILE_ZAGS] {
	let mut out = [None; MAX_TILE_ZAGS];
	let mut n = 0usize;
	for c in colors {
		if n >= MAX_TILE_ZAGS {
			break;
		}
		out[n] = Some(c);
		n += 1;
	}
	out
}

/// Zag strokes on a single tile, one color per drawn zag ring.
/// One-ended edges draw every zag (potential). Two-ended edges use
/// [`edge_zag_strokes`] so only a realized mismatch is inked.
pub fn tile_zag_strokes(tile: Tile) -> [Option<TileColor>; MAX_TILE_ZAGS] {
	pack_zags(
		(0..tile.ring_strokes())
			.filter(|&k| tile.stroke_is_zag(k))
			.map(|k| tile.stroke_color(k)),
	)
}

fn hitting_zag_colors(tile: Tile, other: Tile) -> impl Iterator<Item = TileColor> {
	(0..tile.ring_strokes()).filter_map(move |k| {
		if tile.stroke_is_zag(k) && other.has_color(tile.stroke_color(k)) {
			Some(tile.stroke_color(k))
		} else {
			None
		}
	})
}

fn pack_edge_zags(
	colors: impl IntoIterator<Item = TileColor>,
) -> [Option<TileColor>; MAX_EDGE_ZAGS] {
	let mut out = [None; MAX_EDGE_ZAGS];
	let mut n = 0usize;
	for c in colors {
		if n >= MAX_EDGE_ZAGS {
			break;
		}
		out[n] = Some(c);
		n += 1;
	}
	out
}

fn pack_beads(colors: impl IntoIterator<Item = TileColor>) -> [Option<TileColor>; MAX_TILE_BEADS] {
	let mut out = [None; MAX_TILE_BEADS];
	let mut n = 0usize;
	for c in colors {
		if n >= MAX_TILE_BEADS {
			break;
		}
		out[n] = Some(c);
		n += 1;
	}
	out
}

fn pack_edge_beads(
	colors: impl IntoIterator<Item = TileColor>,
) -> [Option<TileColor>; MAX_EDGE_BEADS] {
	let mut out = [None; MAX_EDGE_BEADS];
	let mut n = 0usize;
	for c in colors {
		if n >= MAX_EDGE_BEADS {
			break;
		}
		out[n] = Some(c);
		n += 1;
	}
	out
}

/// Bead strokes on a single tile, one color per bead ring (one-ended potential).
pub fn tile_bead_strokes(tile: Tile) -> [Option<TileColor>; MAX_TILE_BEADS] {
	pack_beads(
		(0..tile.ring_strokes())
			.filter(|&k| tile.stroke_is_bead(k))
			.map(|k| tile.stroke_color(k)),
	)
}

fn unmatched_bead_colors(tile: Tile, other: Tile) -> impl Iterator<Item = TileColor> {
	(0..tile.ring_strokes()).filter_map(move |k| {
		if tile.stroke_is_bead(k) && !other.has_non_zag_color(tile.stroke_color(k)) {
			Some(tile.stroke_color(k))
		} else {
			None
		}
	})
}

fn first_matched_bead_color(a: Tile, b: Tile) -> Option<TileColor> {
	for (src, dst) in [(a, b), (b, a)] {
		for k in 0..src.ring_strokes() {
			if src.stroke_is_bead(k) && dst.has_non_zag_color(src.stroke_color(k)) {
				return Some(src.stroke_color(k));
			}
		}
	}
	None
}

/// Realized zag strokes inked on the center line for an undirected edge count.
pub fn edge_zag_strokes(
	a: Tile,
	b: Tile,
	mode: ZagMismatchCount,
) -> [Option<TileColor>; MAX_EDGE_ZAGS] {
	match mode {
		ZagMismatchCount::Sum => {
			pack_edge_zags(hitting_zag_colors(a, b).chain(hitting_zag_colors(b, a)))
		}
		ZagMismatchCount::Max => pack_edge_zags(TileColor::ALL.iter().flat_map(|&c| {
			let n = a.zag_hits_of_color(b, c).max(b.zag_hits_of_color(a, c));
			std::iter::repeat(c).take(n as usize)
		})),
	}
}

/// Leftover unique **normal and bead** colors on `tile` for a conflict
/// diamond. Beads are part of the normal channel. Zags and braid slots are
/// omitted: they occupy their own lanes.
pub fn unique_normals(tile: Tile) -> [Option<TileColor>; MAX_HITCH_COLORS] {
	let mut out = [None; MAX_HITCH_COLORS];
	let mut n = 0usize;
	for k in 0..tile.ring_strokes() {
		if !tile.stroke_type(k).is_folded_normal() {
			continue;
		}
		let c = tile.stroke_color(k);
		if !out.contains(&Some(c)) && n < MAX_HITCH_COLORS {
			out[n] = Some(c);
			n += 1;
		}
	}
	out
}

pub fn packed_color_count(colors: [Option<TileColor>; MAX_HITCH_COLORS]) -> usize {
	colors.iter().filter(|c| c.is_some()).count()
}

/// Lane offsets for 1 / 2 / 3 parallel highway stripes on a hitch half.
pub fn highway_offsets(n: usize, stripe_off: f64) -> [f64; MAX_HITCH_COLORS] {
	match n {
		0 | 1 => [0.0, 0.0, 0.0],
		2 => [stripe_off, -stripe_off, 0.0],
		_ => [stripe_off, 0.0, -stripe_off],
	}
}

pub fn highway_strand_width(n: usize, arc_width: f64) -> f64 {
	if n <= 1 {
		arc_width
	} else {
		arc_width * f64::from(STRIPE_STRAND_WIDTH_SCALE)
	}
}

/// Bundle offsets around **one** diamond. Lane 0 is the diamond centerline;
/// extra colors pack on the outside (`outside` is +1 left / −1 right) so a
/// multi-color edge never draws a second inner diamond.
pub fn diamond_bundle_offsets(n: usize, stripe_off: f64, outside: f64) -> [f64; MAX_HITCH_COLORS] {
	let s = if outside < 0.0 { -stripe_off.abs() } else { stripe_off.abs() };
	match n {
		0 | 1 => [0.0, 0.0, 0.0],
		2 => [0.0, s, 0.0],
		_ => [0.0, s, 2.0 * s],
	}
}

/// Spacing that keeps leftover highway stripes outside a hitch-half braid
/// weave so both stay readable in the diamond bundle.
pub fn hitch_leftover_lane(stripe_off: f64, braid_amp: f64, braid_w: f64, leftover_w: f64) -> f64 {
	let need = braid_amp.abs() + braid_w.abs() * 0.5 + leftover_w.abs() * 0.5 + 0.8;
	stripe_off.abs().max(need)
}

/// Leftover highway lanes when a braid weave occupies the diamond centerline.
pub fn diamond_leftover_offsets(n: usize, lane: f64, outside: f64) -> [f64; MAX_HITCH_COLORS] {
	let s = if outside < 0.0 { -lane.abs() } else { lane.abs() };
	match n {
		0 => [0.0, 0.0, 0.0],
		1 => [s, 0.0, 0.0],
		_ => [s, 2.0 * s, 0.0],
	}
}

pub fn diamond_strand_width(arc_width: f64) -> f64 {
	arc_width * f64::from(DIAMOND_STRAND_WIDTH_SCALE)
}

pub fn diamond_across(along_r: f64) -> f64 {
	along_r * DIAMOND_SLOPE
}

fn two_ended(a: Tile, b: Tile, mode: ZagMismatchCount) -> ArcPaint {
	two_ended_with(a, b, mode, true, BraidScoring::Current)
}

fn two_ended_with(
	a: Tile,
	b: Tile,
	mode: ZagMismatchCount,
	fold_beads: bool,
	braid: BraidScoring,
) -> ArcPaint {
	let zag_mid = if a.zag_hits_on(b) > 0 || b.zag_hits_on(a) > 0 {
		edge_zag_strokes(a, b, mode)
	} else {
		ArcPaint::no_mid()
	};
	let normal_fires = if fold_beads {
		a.normal_ring_count() > 0
			|| b.normal_ring_count() > 0
			|| a.bead_ring_count() > 0
			|| b.bead_ring_count() > 0
	} else {
		a.normal_ring_count() > 0 || b.normal_ring_count() > 0
	};
	let bead_fires = a.bead_ring_count() > 0 || b.bead_ring_count() > 0;
	let braid_min = braid.min_slots();
	let body = if !normal_fires {
		if zag_mid[0].is_some()
			|| a.braid_ring_count() >= braid_min
			|| b.braid_ring_count() >= braid_min
			|| bead_fires
		{
			ArcBody::Hidden
		} else {
			ArcBody::Neutral
		}
	} else if fold_beads && a.folded_normal_channel_matches(b) {
		match matched_normal_colors(a, b) {
			[Some(color), None] => ArcBody::Solid { color, thick: true },
			[Some(c1), Some(c2)] => ArcBody::Stripes { a: c1, b: c2, zag_a: false, zag_b: false },
			_ => ArcBody::Solid { color: a.primary(), thick: true },
		}
	} else if !fold_beads && a.normal_channel_matches(b) {
		match matched_true_normal_colors(a, b) {
			[Some(color), None] => ArcBody::Solid { color, thick: true },
			[Some(c1), Some(c2)] => ArcBody::Stripes { a: c1, b: c2, zag_a: false, zag_b: false },
			_ => ArcBody::Solid { color: a.primary(), thick: true },
		}
	} else if fold_beads {
		ArcBody::Hitch { from: unique_normals(a), to: unique_normals(b) }
	} else {
		ArcBody::Hitch { from: unique_true_normals(a), to: unique_true_normals(b) }
	};
	let braid_lane = if let Some((tile, _)) = selected_braid_with(a, b, braid) {
		Some(BraidLane::Weave { colors: tile.braid_colors() })
	} else if a.braid_ring_count() >= braid_min || b.braid_ring_count() >= braid_min {
		Some(BraidLane::Failed {
			from: side_braid_colors_min(a, braid_min),
			to: side_braid_colors_min(b, braid_min),
		})
	} else {
		None
	};
	let beads_mid = if bead_fires {
		pack_edge_beads(unmatched_bead_colors(a, b).chain(unmatched_bead_colors(b, a)))
	} else {
		ArcPaint::no_bead_mid()
	};
	let bead_match = if bead_fires { first_matched_bead_color(a, b) } else { None };
	let paint = ArcPaint {
		body,
		zags_from: ArcPaint::no_zags(),
		zags_to: ArcPaint::no_zags(),
		zags_mid: zag_mid,
		braid: braid_lane,
		beads_from: ArcPaint::no_beads(),
		beads_to: ArcPaint::no_beads(),
		beads_mid,
		bead_match,
		beads_folded: fold_beads,
	};
	paint
}

/// Paint an arc using the default SUM zag-mismatch rule.
/// Component lanes (every firing channel). HUD uses [`arc_paint_for_rules`].
pub fn arc_paint(from: Option<Tile>, to: Option<Tile>) -> ArcPaint {
	arc_paint_with(from, to, ZagMismatchCount::Sum)
}

pub fn arc_paint_with(from: Option<Tile>, to: Option<Tile>, mode: ZagMismatchCount) -> ArcPaint {
	match (from, to) {
		(None, None) => ArcPaint::neutral(),
		(Some(t), None) => one_ended(t, true),
		(None, Some(t)) => one_ended(t, false),
		(Some(a), Some(b)) => two_ended(a, b, mode),
	}
}

/// Live HUD/renderer paint: independent-max keeps only the two winning
/// channels; extremum keeps a single winning effect (or a quiet contact);
/// additive still draws every firing channel. Additive Independent
/// keeps beads on their own lane. Raw `arc_paint` still has every firing
/// channel for inspection.
pub fn arc_paint_for_rules(from: Option<Tile>, to: Option<Tile>, rules: &RuleSet) -> ArcPaint {
	let fold = rules.folds_beads_into_normal();
	let paint = match (from, to) {
		(None, None) => ArcPaint::neutral(),
		(Some(t), None) => one_ended_with(t, true, fold, rules.braid_scoring),
		(None, Some(t)) => one_ended_with(t, false, fold, rules.braid_scoring),
		(Some(a), Some(b)) => two_ended_with(a, b, rules.zag_mismatch, fold, rules.braid_scoring),
	};
	match (from, to, rules.channel_mode) {
		(Some(a), Some(b), ChannelMode::IndependentMax) => {
			paint.keep_independent_max_lanes(EdgeChannels::undirected(a, b, rules))
		}
		(Some(a), Some(b), ChannelMode::Extremum) => paint.keep_extremum_lanes_directed(
			EdgeChannels::between(a, b, rules),
			EdgeChannels::between(b, a, rules),
		),
		_ => paint,
	}
}

/// One-ended edges: unique **normal** colors as a highway, this tile's zag
/// strokes as a zag lane, a would-be braid as the threaded weave, and beads
/// as dotted discs.
fn one_ended(tile: Tile, on_from: bool) -> ArcPaint {
	one_ended_with(tile, on_from, true, BraidScoring::Current)
}

fn one_ended_with(tile: Tile, on_from: bool, fold_beads: bool, braid: BraidScoring) -> ArcPaint {
	let zags = tile_zag_strokes(tile);
	let mut normals: Vec<TileColor> = Vec::new();
	for k in 0..tile.ring_strokes() {
		let keep =
			if fold_beads { tile.stroke_is_folded_normal(k) } else { tile.stroke_is_normal(k) };
		if !keep {
			continue;
		}
		let c = tile.stroke_color(k);
		if !normals.contains(&c) {
			normals.push(c);
		}
	}
	let beads = tile_bead_strokes(tile);
	let braid_min = braid.min_slots();
	let body = match normals.as_slice() {
		[] if zags[0].is_none() && tile.braid_ring_count() < braid_min && beads[0].is_none() => {
			ArcBody::Neutral
		}
		[] => ArcBody::Hidden,
		[c] => ArcBody::Solid { color: *c, thick: false },
		[a, b, ..] => ArcBody::Stripes { a: *a, b: *b, zag_a: false, zag_b: false },
	};
	let braid_lane = if tile.braid_ring_count() >= braid_min {
		Some(BraidLane::Weave { colors: tile.braid_colors() })
	} else {
		None
	};
	let mut paint = if on_from {
		ArcPaint::with_sides(body, zags, ArcPaint::no_zags())
	} else {
		ArcPaint::with_sides(body, ArcPaint::no_zags(), zags)
	};
	paint.braid = braid_lane;
	paint.beads_folded = fold_beads;
	if on_from {
		paint.beads_from = beads;
	} else {
		paint.beads_to = beads;
	}
	paint
}

/// Filled piece of an emblem. New emblems add a match arm in
/// [`TileRingDraw::emblem_glyph`].
#[derive(Clone, Debug)]
pub enum EmblemFill {
	Tris(Vec<[[f32; 2]; 3]>),
	Poly(Vec<[f32; 2]>),
}

/// Stroked polyline of an emblem, in the same units as [`TileRingDraw::zag_stroke`].
#[derive(Clone, Debug)]
pub struct EmblemStroke {
	pub pts: Vec<[f32; 2]>,
	pub width: f32,
}

/// Drawable parts of one emblem. Keep this the single extension point so a
/// later emblem only needs a new `Emblem` variant and a match arm.
#[derive(Clone, Debug, Default)]
pub struct EmblemGlyph {
	pub fills: Vec<EmblemFill>,
	pub strokes: Vec<EmblemStroke>,
}

impl EmblemGlyph {
	pub fn empty() -> Self {
		Self::default()
	}
}

/// Stroke counts and radii for concentric tile rings, including zag amplitude
/// small enough that two zag rings stay distinguishable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileRingDraw {
	pub scale: f32,
	pub inset: f32,
	pub gap: f32,
	pub stroke: f32,
	pub zag_amp: f32,
	pub zag_stroke: f32,
	pub zag_teeth: u32,
	pub zag_samples: u32,
	pub braid_amp: f32,
	pub braid_stroke: f32,
	pub braid_samples: u32,
	pub bead_r: f32,
	pub bead_count: u32,
}

impl TileRingDraw {
	pub fn for_radius(radius: f32) -> Self {
		let scale = radius / PREV_TILE_RADIUS_PX;
		let gap = TILE_RING_GAP * scale;
		let peak = (TILE_BEAD_R * scale).max(0.7);
		// Two concentric bead chains must leave air between peaks.
		let fit = (gap * 0.42).max(0.55);
		Self {
			scale,
			inset: TILE_RING_INSET * scale,
			gap,
			stroke: (2.2 * scale).max(1.6),
			zag_amp: (TILE_ZAG_AMP * scale).max(0.6),
			zag_stroke: (TILE_ZAG_STROKE * scale).max(0.5),
			zag_teeth: TILE_ZAG_TEETH,
			zag_samples: TILE_ZAG_SAMPLES,
			braid_amp: (TILE_BRAID_AMP * scale).max(0.4),
			braid_stroke: (TILE_BRAID_STROKE * scale).max(0.28),
			braid_samples: TILE_BRAID_SAMPLES,
			bead_r: peak.min(fit),
			bead_count: TILE_BEAD_COUNT,
		}
	}

	pub fn ring_radius(self, tile_radius: f32, k: u8) -> f32 {
		tile_radius - self.inset - f32::from(k) * self.gap
	}

	/// Capture-mark radius sized to the bottom notch for `count` marks (1–3).
	///
	/// Capped as a fraction of `tile_radius` so a single mark cannot grow into
	/// a blob that eats the tile center (close-ups used to hit ~0.23 r).
	pub fn capture_mark_r(self, tile_radius: f32, count: u8) -> f32 {
		let notch = tile_ring_notch(count);
		let rho = self.ring_radius(tile_radius, 0).max(tile_radius * 0.55);
		let slot = rho * notch / f32::from(count.max(1));
		let k = match count {
			0 | 1 => 0.12,
			2 => 0.15,
			_ => 0.13,
		};
		let raw = slot * k;
		let floor = (1.65 * self.scale.max(0.4)).min(tile_radius * 0.07);
		let cap = tile_radius * 0.11;
		raw.max(floor).min(cap)
	}

	/// Polar frame of capture mark `i`: tile center, angle, and radius.
	/// Marks sit in the bottom ring-notch, on the outermost ring's circle.
	pub fn capture_mark_frame(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		i: u8,
		count: u8,
		down: [f32; 2],
	) -> Option<([f32; 2], f32, f32)> {
		let n = count.max(1);
		let notch = tile_ring_notch(n);
		let mid = down_angle(down);
		let half = notch * 0.5;
		let mark_r = self.capture_mark_r(tile_radius, n);
		let rho_track = self.ring_radius(tile_radius, 0).max(tile_radius * 0.55);
		let rho = (rho_track - mark_r * 0.12)
			.min(tile_radius - mark_r * 1.05)
			.max(tile_radius * 0.45);
		let pad = (mark_r / rho.max(1e-4)) + 0.08;
		let usable = (half - pad).max(0.0);
		let t = if n == 1 { 0.0 } else { -0.5 + f32::from(i) / f32::from(n - 1) };
		let theta = mid + usable * 2.0 * t;
		Some((tile_center, theta, rho))
	}

	pub fn capture_mark_pos(
		self,
		center: [f32; 2],
		tile_radius: f32,
		i: u8,
		count: u8,
		down: [f32; 2],
	) -> [f32; 2] {
		match self.capture_mark_frame(center, tile_radius, i, count, down) {
			Some((origin, theta, rho)) => polar_point(origin, theta, rho),
			None => center,
		}
	}

	/// Dot or triangle built in tile polar coordinates so the shape
	/// follows the ring's tangent and normal.
	pub fn capture_mark_poly(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		i: u8,
		count: u8,
		down: [f32; 2],
		triangle: bool,
	) -> Vec<[f32; 2]> {
		let Some((origin, theta, rho)) =
			self.capture_mark_frame(tile_center, tile_radius, i, count, down)
		else {
			return Vec::new();
		};
		let r = self.capture_mark_r(tile_radius, count);
		if triangle {
			capture_triangle_on_arc(origin, theta, rho, r)
		} else {
			capture_dot_on_arc(origin, theta, rho, r)
		}
	}

	/// Rigid frame of the emblem slot: tile center, mid-angle, radius.
	/// Glyphs sit in the top notch, fully inside the disc; the pair rotates
	/// with the tile as a unit (no per-stroke polar fan along the rim).
	pub fn emblem_frame(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> ([f32; 2], f32, f32) {
		let mid = down_angle(up);
		let half = self.emblem_half_extent();
		let pad = (0.80 * self.scale).max(0.55);
		let rho = (tile_radius - half - pad).max(tile_radius * 0.42);
		(tile_center, mid, rho)
	}

	/// Outer-circle radius of the two-circle moon. Kept smaller than a ring-gap
	/// so the top slot does not eat the center character disc.
	pub fn crescent_radius(self) -> f32 {
		let stroke = self.zag_stroke.max(0.55);
		(self.gap * 1.08).max(stroke * 2.05)
	}

	fn emblem_half_extent(self) -> f32 {
		let stroke = self.zag_stroke.max(0.55);
		let zag_h = stroke * 2.20;
		(self.crescent_radius() * 0.92).max(zag_h + stroke * 0.45)
	}

	/// Bowl outline of the crescent (no star/rays). Opening along `up`.
	pub fn crescent_poly(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> Vec<[f32; 2]> {
		let (origin, theta, rho) = self.emblem_frame(tile_center, tile_radius, up);
		crescent_on_arc(origin, theta, rho, self.crescent_radius())
	}

	/// Strip triangles for the two-circle bowl (a centroid fan would fill the bite).
	pub fn crescent_tris(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> Vec<[[f32; 2]; 3]> {
		let (origin, theta, rho) = self.emblem_frame(tile_center, tile_radius, up);
		crescent_tris_on_arc(origin, theta, rho, self.crescent_radius())
	}

	/// Small filled dot in the bowl's opening.
	pub fn crescent_dot_poly(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> Vec<[f32; 2]> {
		let (origin, theta, rho) = self.emblem_frame(tile_center, tile_radius, up);
		crescent_dot_on_arc(origin, theta, rho, self.crescent_radius())
	}

	/// Two identical parallel upright zigzags (lightning / `>` over `<`).
	pub fn two_zag_z_polys(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> [Vec<[f32; 2]>; 2] {
		let (origin, theta, rho) = self.emblem_frame(tile_center, tile_radius, up);
		let stroke = self.zag_stroke.max(0.55);
		let h = stroke * 2.20;
		let w = stroke * 0.70;
		let sep = w + stroke * 1.00;
		[
			zag_zigzag_upright(origin, theta, rho, h, w, -sep),
			zag_zigzag_upright(origin, theta, rho, h, w, sep),
		]
	}

	/// Chambered diamond: concave-sided outline with a cross that splits
	/// four chambers. Upright in the slot (+n toward the rim).
	pub fn blocker_strokes(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> Vec<EmblemStroke> {
		let (origin, theta, rho) = self.emblem_frame(tile_center, tile_radius, up);
		let unit = self.crescent_radius();
		let h = unit * 0.98;
		let w = unit * 0.86;
		let width = (self.zag_stroke * 0.36).max(0.45);
		chambered_diamond_local(h, w)
			.into_iter()
			.map(|pts| EmblemStroke { pts: emblem_place(origin, theta, rho, &pts), width })
			.collect()
	}

	/// Eight overlapping outlined rings matching the board's generating-circle
	/// motif (`d == petal_r`). Unfilled: tile face shows through.
	pub fn rosette_strokes(
		self,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> Vec<EmblemStroke> {
		let (origin, theta, rho) = self.emblem_frame(tile_center, tile_radius, up);
		let unit = self.crescent_radius();
		let petal_r = unit * 0.40;
		let d = petal_r;
		let width = (self.zag_stroke * 0.30).max(0.45);
		eight_petal_local(petal_r, d)
			.into_iter()
			.map(|pts| EmblemStroke { pts: emblem_place(origin, theta, rho, &pts), width })
			.collect()
	}

	/// All drawable parts of `emblem`. New kinds add a match arm here.
	pub fn emblem_glyph(
		self,
		emblem: Emblem,
		tile_center: [f32; 2],
		tile_radius: f32,
		up: [f32; 2],
	) -> EmblemGlyph {
		match emblem {
			Emblem::None => EmblemGlyph::empty(),
			Emblem::CrescentMoon => EmblemGlyph {
				fills: vec![
					EmblemFill::Tris(self.crescent_tris(tile_center, tile_radius, up)),
					EmblemFill::Poly(self.crescent_dot_poly(tile_center, tile_radius, up)),
				],
				strokes: Vec::new(),
			},
			Emblem::TwoZagZs => {
				let width = (self.zag_stroke * 0.82).max(0.45);
				EmblemGlyph {
					fills: Vec::new(),
					strokes: self
						.two_zag_z_polys(tile_center, tile_radius, up)
						.into_iter()
						.map(|pts| EmblemStroke { pts, width })
						.collect(),
				}
			}
			Emblem::Blocker => EmblemGlyph {
				fills: Vec::new(),
				strokes: self.blocker_strokes(tile_center, tile_radius, up),
			},
			Emblem::Rosette => EmblemGlyph {
				fills: Vec::new(),
				strokes: self.rosette_strokes(tile_center, tile_radius, up),
			},
		}
	}

	/// Inscribed radius for a centered character medallion.
	///
	/// Preview-only: fits inside the innermost *drawn* ring (zag/bead/braid
	/// bulge included) and stays inward of the emblem slot and capture marks.
	/// Not used by generation.
	pub fn character_fit_radius(self, tile: Tile, tile_radius: f32) -> f32 {
		let strokes = tile.ring_strokes();
		let mut inner_k = 0u8;
		let mut inner_kind = tile.stroke_type(0);
		for k in 0..strokes {
			if tile.stroke_is_braid(k) {
				continue;
			}
			inner_k = k;
			inner_kind = tile.stroke_type(k);
		}
		let rr = self.ring_radius(tile_radius, inner_k);
		let bulge = match inner_kind {
			RingType::Zag => self.zag_amp + self.zag_stroke * 0.5,
			RingType::Bead => self.bead_r,
			RingType::Braid => self.braid_amp + self.braid_stroke * 0.5,
			RingType::Normal => self.stroke * 0.5,
		};
		let pad = (0.85 * self.scale).max(0.75);
		let mut fit = rr - bulge - pad;
		if tile.emblem != Emblem::None {
			let half = self.emblem_half_extent();
			let e_pad = (0.55 * self.scale).max(0.4);
			let emblem_inner = tile_radius - 2.0 * half - e_pad;
			fit = fit.min(emblem_inner - pad);
		}
		let marks = capture_mark_count(tile);
		let mark_r = self.capture_mark_r(tile_radius, marks);
		let mark_inward =
			if matches!(tile.capture, CaptureMark::Triangle) { mark_r * 1.35 } else { mark_r };
		let rho_track = self.ring_radius(tile_radius, 0).max(tile_radius * 0.55);
		let mark_rho = (rho_track - mark_r * 0.12)
			.min(tile_radius - mark_r * 1.05)
			.max(tile_radius * 0.45);
		fit = fit.min(mark_rho - mark_inward - pad);
		fit.max(tile_radius * 0.18)
	}
}

/// Screen-down in Bevy world coordinates (+Y up).
pub const CAPTURE_DOWN_BEVY: [f32; 2] = [0.0, -1.0];
/// Screen-down in PNG image coordinates (+Y down).
pub const CAPTURE_DOWN_IMAGE: [f32; 2] = [0.0, 1.0];

/// Bottom notch width so rings open like a C. Wider for more marks.
pub fn tile_ring_notch(count: u8) -> f32 {
	match count.max(1) {
		1 => TILE_RING_NOTCH_1,
		2 => TILE_RING_NOTCH_2,
		_ => TILE_RING_NOTCH_3,
	}
}

pub fn down_angle(down: [f32; 2]) -> f32 {
	down[1].atan2(down[0])
}

#[cfg(test)]
fn ang_dist(a: f32, b: f32) -> f32 {
	use std::f32::consts::PI;
	let mut d = (b - a).abs();
	if d > PI {
		d = 2.0 * PI - d;
	}
	d
}

fn polar_point(origin: [f32; 2], theta: f32, rho: f32) -> [f32; 2] {
	[origin[0] + rho * theta.cos(), origin[1] + rho * theta.sin()]
}

/// `(s, n)` is arc-length along the tangent and signed radius from the
/// tile center. Mapping through polar coords bends the shape with the ring.
fn polar_local_to_world(origin: [f32; 2], theta: f32, rho: f32, s: f32, n: f32) -> [f32; 2] {
	let th = theta + s / rho.max(1e-4);
	polar_point(origin, th, (rho + n).max(0.05))
}

fn capture_dot_on_arc(origin: [f32; 2], theta: f32, rho: f32, r: f32) -> Vec<[f32; 2]> {
	use std::f32::consts::TAU;
	let n = TILE_MARK_DOT_SAMPLES.max(8);
	(0..n)
		.map(|i| {
			let a = TAU * i as f32 / n as f32;
			polar_local_to_world(origin, theta, rho, r * a.cos(), r * a.sin())
		})
		.collect()
}

fn crescent_on_arc(origin: [f32; 2], theta: f32, rho: f32, r: f32) -> Vec<[f32; 2]> {
	let (outer, inner) = crescent_arcs(origin, theta, rho, r);
	let mut out = outer;
	out.extend(inner.into_iter().rev());
	out
}

/// Thin bowl: outer disc minus a similar disc offset toward +n (opening up).
/// Local +n is the emblem `up`; the bowl is rigid, not polar-warped along the arc.
fn crescent_bowl_local(r: f32) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
	let n = TILE_MARK_DOT_SAMPLES.max(20);
	let outer_r = r;
	let inner_r = r * 0.93;
	let offset = r * 0.40;
	let c0 = [0.0_f32, 0.0_f32];
	let c1 = [0.0, offset];
	let Some((p, q)) = circle_circle_hits(c0, outer_r, c1, inner_r) else {
		return (Vec::new(), Vec::new());
	};
	let back = [0.0, -outer_r];
	let terminator = [0.0, c1[1] - inner_r];
	let mut outer = sample_circle_arc(c0, outer_r, p, q, back, n);
	let mut inner = sample_circle_arc(c1, inner_r, p, q, terminator, n);
	center_local_pair(&mut outer, &mut inner);
	(outer, inner)
}

fn crescent_arcs(origin: [f32; 2], theta: f32, rho: f32, r: f32) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
	let (outer, inner) = crescent_bowl_local(r);
	(emblem_place(origin, theta, rho, &outer), emblem_place(origin, theta, rho, &inner))
}

fn crescent_dot_on_arc(origin: [f32; 2], theta: f32, rho: f32, r: f32) -> Vec<[f32; 2]> {
	use std::f32::consts::TAU;
	let (outer, inner) = crescent_bowl_local(r);
	if inner.is_empty() || outer.is_empty() {
		return Vec::new();
	}
	let lip_n = inner.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
	let horn_n = inner.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
	let dot_n = lip_n + (horn_n - lip_n) * 0.68;
	let dr = r * 0.15;
	let samples = TILE_MARK_DOT_SAMPLES.max(12);
	let local: Vec<[f32; 2]> = (0..samples)
		.map(|i| {
			let a = TAU * i as f32 / samples as f32;
			[dr * a.cos(), dot_n + dr * a.sin()]
		})
		.collect();
	emblem_place(origin, theta, rho, &local)
}

fn emblem_place(origin: [f32; 2], theta: f32, rho: f32, pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
	pts.iter()
		.map(|p| emblem_local_to_world(origin, theta, rho, p[0], p[1]))
		.collect()
}

fn crescent_tris_on_arc(origin: [f32; 2], theta: f32, rho: f32, r: f32) -> Vec<[[f32; 2]; 3]> {
	let (outer, inner) = crescent_arcs(origin, theta, rho, r);
	let mut tris = Vec::with_capacity(outer.len().saturating_sub(1) * 2);
	for i in 0..outer.len().saturating_sub(1) {
		tris.push([outer[i], outer[i + 1], inner[i]]);
		tris.push([inner[i], outer[i + 1], inner[i + 1]]);
	}
	tris
}

fn wrap_tau(a: f32) -> f32 {
	use std::f32::consts::TAU;
	((a % TAU) + TAU) % TAU
}

fn circle_circle_hits(
	c0: [f32; 2],
	r0: f32,
	c1: [f32; 2],
	r1: f32,
) -> Option<([f32; 2], [f32; 2])> {
	let dx = c1[0] - c0[0];
	let dy = c1[1] - c0[1];
	let d = dx.hypot(dy);
	if d < 1e-5 || d > r0 + r1 || d < (r0 - r1).abs() {
		return None;
	}
	let a = (d * d + r0 * r0 - r1 * r1) / (2.0 * d);
	let h = (r0 * r0 - a * a).max(0.0).sqrt();
	let mx = c0[0] + a * dx / d;
	let my = c0[1] + a * dy / d;
	let px = -dy / d * h;
	let py = dx / d * h;
	Some(([mx + px, my + py], [mx - px, my - py]))
}

fn sample_circle_arc(
	c: [f32; 2],
	radius: f32,
	from: [f32; 2],
	to: [f32; 2],
	via: [f32; 2],
	n: u32,
) -> Vec<[f32; 2]> {
	let a0 = (from[1] - c[1]).atan2(from[0] - c[0]);
	let a1 = (to[1] - c[1]).atan2(to[0] - c[0]);
	let av = (via[1] - c[1]).atan2(via[0] - c[0]);
	let ccw_span = wrap_tau(a1 - a0);
	let via_span = wrap_tau(av - a0);
	let span = if via_span <= ccw_span + 1e-4 { ccw_span } else { -(wrap_tau(a0 - a1)) };
	(0..=n)
		.map(|i| {
			let a = a0 + span * i as f32 / n as f32;
			[c[0] + radius * a.cos(), c[1] + radius * a.sin()]
		})
		.collect()
}

fn center_local_pair(a: &mut [[f32; 2]], b: &mut [[f32; 2]]) {
	let mut min_s = f32::INFINITY;
	let mut max_s = f32::NEG_INFINITY;
	let mut min_n = f32::INFINITY;
	let mut max_n = f32::NEG_INFINITY;
	for p in a.iter().chain(b.iter()) {
		min_s = min_s.min(p[0]);
		max_s = max_s.max(p[0]);
		min_n = min_n.min(p[1]);
		max_n = max_n.max(p[1]);
	}
	let ds = -0.5 * (min_s + max_s);
	let dn = -0.5 * (min_n + max_n);
	for p in a.iter_mut().chain(b.iter_mut()) {
		p[0] += ds;
		p[1] += dn;
	}
}

/// Rigid `(s, n)` → world: `+n` along the emblem radial, `+s` 90° CCW.
/// Same first-order frame as polar, without fanning each stroke along the rim.
fn emblem_local_to_world(origin: [f32; 2], theta: f32, rho: f32, s: f32, n: f32) -> [f32; 2] {
	let (ct, st) = (theta.cos(), theta.sin());
	[origin[0] + (rho + n) * ct - s * st, origin[1] + (rho + n) * st + s * ct]
}

fn zag_zigzag_upright(
	origin: [f32; 2],
	theta: f32,
	rho: f32,
	h: f32,
	w: f32,
	s_off: f32,
) -> Vec<[f32; 2]> {
	// Vertical lightning: top-left, down-right, down-left, down-right (`>` over `<`).
	[[-w + s_off, h], [w + s_off, h / 3.0], [-w + s_off, -h / 3.0], [w + s_off, -h]]
		.into_iter()
		.map(|p| emblem_local_to_world(origin, theta, rho, p[0], p[1]))
		.collect()
}

fn quad_bezier(p0: [f32; 2], c: [f32; 2], p1: [f32; 2], n: u32) -> Vec<[f32; 2]> {
	(0..=n)
		.map(|i| {
			let t = i as f32 / n as f32;
			let u = 1.0 - t;
			[
				u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p1[0],
				u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p1[1],
			]
		})
		.collect()
}

/// Concave diamond outline plus a centered cross. Local +n is up in the slot.
fn chambered_diamond_local(h: f32, w: f32) -> Vec<Vec<[f32; 2]>> {
	let n = [0.0, h];
	let e = [w, 0.0];
	let s = [0.0, -h];
	let west = [-w, 0.0];
	let k = 0.48;
	let samples = 10;
	let mut outline = Vec::new();
	for (a, b) in [(n, e), (e, s), (s, west), (west, n)] {
		let ctrl = [(a[0] + b[0]) * 0.5 * k, (a[1] + b[1]) * 0.5 * k];
		let mut seg = quad_bezier(a, ctrl, b, samples);
		if !outline.is_empty() {
			seg.remove(0);
		}
		outline.extend(seg);
	}
	if let Some(first) = outline.first().copied() {
		outline.push(first);
	}
	let inset = 0.58;
	let cross_v = vec![[0.0, h * inset], [0.0, -h * inset]];
	let cross_h = vec![[-w * inset, 0.0], [w * inset, 0.0]];
	vec![outline, cross_v, cross_h]
}

/// Eight overlapping circles, one along +n, matching the board's 8-circle
/// rosette. Closed polylines so they stroke as rings. The board uses
/// `d == petal_r` (each generating circle passes through the origin).
fn eight_petal_local(petal_r: f32, d: f32) -> Vec<Vec<[f32; 2]>> {
	use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
	let n = TILE_MARK_DOT_SAMPLES.max(20);
	(0..8)
		.map(|k| {
			let a = FRAC_PI_2 + k as f32 * FRAC_PI_4;
			let c = [d * a.cos(), d * a.sin()];
			let mut pts: Vec<[f32; 2]> = (0..n)
				.map(|i| {
					let t = TAU * i as f32 / n as f32;
					[c[0] + petal_r * t.cos(), c[1] + petal_r * t.sin()]
				})
				.collect();
			if let Some(first) = pts.first().copied() {
				pts.push(first);
			}
			pts
		})
		.collect()
}

fn capture_triangle_on_arc(origin: [f32; 2], theta: f32, rho: f32, r: f32) -> Vec<[f32; 2]> {
	let h = r * 1.25;
	let w = r * 1.15;
	// Tip along −radial (toward the tile center, the inward arc normal).
	let verts = [[0.0, -h], [-w, h * 0.55], [w, h * 0.55]];
	let m = TILE_MARK_TRI_EDGE_SAMPLES.max(4);
	let mut out = Vec::with_capacity((m as usize) * 3);
	for i in 0..3 {
		let a = verts[i];
		let b = verts[(i + 1) % 3];
		for k in 0..m {
			let t = k as f32 / m as f32;
			out.push(polar_local_to_world(
				origin,
				theta,
				rho,
				a[0] + (b[0] - a[0]) * t,
				a[1] + (b[1] - a[1]) * t,
			));
		}
	}
	out
}

/// Fan triangulation of a simple closed polygon (bead spindle, etc.).
pub fn polygon_triangles(pts: &[[f32; 2]]) -> Vec<[[f32; 2]; 3]> {
	if pts.len() < 3 {
		return Vec::new();
	}
	let mut cx = 0.0;
	let mut cy = 0.0;
	for p in pts {
		cx += p[0];
		cy += p[1];
	}
	let n = pts.len() as f32;
	let c = [cx / n, cy / n];
	let mut out = Vec::with_capacity(pts.len());
	for w in pts.windows(2) {
		out.push([c, w[0], w[1]]);
	}
	if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
		out.push([c, last, first]);
	}
	out
}

pub fn capture_mark_count(tile: Tile) -> u8 {
	tile.dots.clamp(1, 3)
}

pub fn tile_rgb(color: TileColor) -> [f32; 3] {
	color.rgb()
}

pub fn rgb8(rgb: [f32; 3]) -> [u8; 3] {
	[
		(rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8,
		(rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8,
		(rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8,
	]
}

/// Team spawn zone tint for `player`.
pub fn team_spawn_rgb(player: Player) -> [f32; 3] {
	match player {
		Player::One => P1_SPAWN_RGB,
		Player::Two => P2_SPAWN_RGB,
	}
}

/// How an empty board node is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeMark {
	Plain,
	Center,
	/// Open spawn (yellow): an ADD target when team spawn is off.
	OpenSpawn,
	/// A team's spawn zone under [`crate::game::RuleSet::team_spawn`]; the
	/// only ADD targets for that team. Read from the board spec.
	TeamSpawn(Player),
}

/// [`NodeMark`] for `id` under the game's rules and board spec. Under team
/// spawn, open spawns outside both team zones are plain nodes (no ADD).
pub fn node_mark(game: &crate::game::Game, id: crate::board::NodeId) -> NodeMark {
	let board = game.board();
	if game.rules().team_spawn {
		if let Some(p) = game.team_spawn_owner(id) {
			return NodeMark::TeamSpawn(p);
		}
	} else if board.is_spawn(id) {
		return NodeMark::OpenSpawn;
	}
	if id == board.center() {
		NodeMark::Center
	} else {
		NodeMark::Plain
	}
}

/// One graveyard section in the left panel: a title and its tiles, oldest
/// first (RECOVER takes index 0).
#[derive(Clone, Debug, PartialEq)]
pub struct GraveyardSection {
	/// Header label without the count (the count is drawn as a badge).
	pub title: String,
	pub tiles: Vec<crate::game::Tile>,
	/// False when no graveyard rule is live (header reads "off").
	pub live: bool,
}

impl GraveyardSection {
	/// Badge text: the pile size, or "off".
	pub fn count_label(&self) -> String {
		if self.live {
			self.tiles.len().to_string()
		} else {
			"off".into()
		}
	}
}

/// What the left graveyard panel shows: the shared pile under
/// [`crate::game::MarkCaptureRouting::Shared`], per-player piles under the
/// other graveyard rules (P2 on top, matching the bench), or a single
/// "off" section when no graveyard rule is live.
pub fn graveyard_sections(game: &crate::game::Game) -> Vec<GraveyardSection> {
	if !game.graveyards_live() {
		return vec![GraveyardSection {
			title: "GRAVEYARD".into(),
			tiles: Vec::new(),
			live: false,
		}];
	}
	if game.graveyard_is_shared() {
		let tiles = game.graveyard(Player::One).to_vec();
		return vec![GraveyardSection { title: "GRAVEYARD".into(), tiles, live: true }];
	}
	[Player::Two, Player::One]
		.into_iter()
		.map(|p| {
			let tiles = game.graveyard(p).to_vec();
			GraveyardSection { title: format!("P{} GRAVEYARD", p.index() + 1), tiles, live: true }
		})
		.collect()
}

pub fn owner_fill_rgb(player: Player) -> [f32; 3] {
	match player {
		Player::One => P1_FILL_RGB,
		Player::Two => P2_FILL_RGB,
	}
}

/// Pixel layout for a window whose camera origin is the window center, +Y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewLayout {
	pub width: f32,
	pub height: f32,
	pub scale: f32,
	pub origin_x: f32,
	pub origin_y: f32,
	pub tile_radius: f32,
	pub node_radius: f32,
	pub spawn_radius: f32,
	pub bench_tile_radius: f32,
	pub bench_spacing: f32,
	pub p1_bench_y: f32,
	pub p2_bench_y: f32,
	pub n_deck_slots: usize,
	pub deck_origin_x: f32,
	pub arc_width: f32,
	pub stripe_off: f32,
	pub stripe_off_center: f32,
	pub hitch_r: f32,
	pub hitch_r_center: f32,
	pub zag_amp: f32,
	pub zag_amp_center: f32,
	pub braid_amp: f32,
	pub braid_amp_center: f32,
	/// Left graveyard panel, world x range (`gy_left` < `gy_right`).
	pub gy_left: f32,
	pub gy_right: f32,
}

impl ViewLayout {
	pub fn from_window(width: f32, height: f32) -> Self {
		Self::from_window_with_deck(width, height, BAG_SIZE_DEFAULT)
	}

	pub fn from_window_with_deck(width: f32, height: f32, deck_slots: usize) -> Self {
		let width = width.max(320.0);
		let height = height.max(240.0);
		let n_deck_slots = deck_slots.max(1);
		let tile_u = TILE_RADIUS_UNITS;
		let extent_u = BOARD_EXTENT_UNITS;
		let fixed_h = HUD_TOP_PX + HELP_BOTTOM_PX + 2.0 * MARGIN_PX + 2.0 * BOARD_GAP_PX;
		let h_denom = 4.0 * tile_u + 2.0 * extent_u;
		let scale_h = (height - fixed_h) / h_denom;
		// Reserve the graveyard panel on the left; the board centers in
		// the remaining width.
		let gy_w =
			(width * GRAVEYARD_PANEL_FRAC).clamp(GRAVEYARD_PANEL_MIN_PX, GRAVEYARD_PANEL_MAX_PX);
		let gy_left = -width / 2.0 + SIDE_MARGIN_PX;
		let gy_right = gy_left + gy_w;
		let board_left = gy_right + BOARD_GAP_PX;
		let board_right = width / 2.0 - SIDE_MARGIN_PX;
		let scale_w = (board_right - board_left) / (2.0 * extent_u);
		let scale = scale_h.min(scale_w).max(8.0);

		let tile_radius = tile_u * scale;
		let node_radius = NODE_RADIUS_UNITS * scale;
		let spawn_radius = SPAWN_RADIUS_UNITS * scale;
		// Full-deck row (default 11) plus a budget-token stack on the left;
		// shrink the deck discs (not the board tiles) and cap spacing.
		let n_slots = n_deck_slots as f32;
		let min_gap = 4.0;
		let stack_reserve = ((width - 2.0 * SIDE_MARGIN_PX) / 9.0).max(26.0);
		let available_w = (width - 2.0 * SIDE_MARGIN_PX - stack_reserve).max(80.0);
		let gaps = (n_slots - 1.0).max(1.0);
		let max_bench_r = ((available_w - gaps * min_gap) / (2.0 * n_slots)).max(7.0);
		let bench_tile_radius = tile_radius.min(max_bench_r);
		let desired_spacing = 2.0 * bench_tile_radius + (0.28 * bench_tile_radius).max(min_gap);
		let max_spacing = (available_w - 2.0 * bench_tile_radius) / gaps;
		let bench_spacing = desired_spacing.min(max_spacing.max(2.0 * bench_tile_radius + 1.0));

		let top = height / 2.0;
		let bottom = -height / 2.0;
		let p2_bench_y = top - HUD_TOP_PX - MARGIN_PX - bench_tile_radius;
		let p1_bench_y = bottom + HELP_BOTTOM_PX + MARGIN_PX + bench_tile_radius;

		let board_top = p2_bench_y - bench_tile_radius - BOARD_GAP_PX;
		let board_bot = p1_bench_y + bench_tile_radius + BOARD_GAP_PX;
		let origin_y = 0.5 * (board_top + board_bot);
		let origin_x = 0.5 * (board_left + board_right);
		// Keep the budget stack in the left gutter; shift the deck right if a
		// centered 11-tile row would collide with it (narrow/mobile windows).
		let row_span = bench_spacing * (n_slots - 1.0);
		let stack_x = -width / 2.0 + SIDE_MARGIN_PX + bench_tile_radius;
		let first_min = stack_x + bench_spacing;
		let last_max = width / 2.0 - SIDE_MARGIN_PX - bench_tile_radius;
		let mut deck_origin_x = 0.0;
		if -row_span / 2.0 < first_min {
			deck_origin_x = first_min + row_span / 2.0;
		}
		if deck_origin_x + row_span / 2.0 > last_max {
			deck_origin_x = last_max - row_span / 2.0;
		}

		let arc_width = (ARC_WIDTH_UNITS * scale).max(ARC_WIDTH_MIN_PX);
		let stripe_off = (STRIPE_OFFSET_UNITS * scale).max(2.2);
		let stripe_off_center = (STRIPE_OFFSET_CENTER_UNITS * scale).max(1.6);
		let hitch_r = (HITCH_RADIUS_UNITS * scale).max(HITCH_RADIUS_MIN_PX);
		let hitch_r_center = (HITCH_RADIUS_CENTER_UNITS * scale).max(HITCH_RADIUS_CENTER_MIN_PX);
		let zag_amp = (ZAG_AMP_UNITS * scale).max(0.85);
		let zag_amp_center = (ZAG_AMP_CENTER_UNITS * scale).max(0.7);
		let braid_amp = (BRAID_AMP_UNITS * scale).max(2.0);
		let braid_amp_center = (BRAID_AMP_CENTER_UNITS * scale).max(1.4);

		Self {
			width,
			height,
			scale,
			origin_x,
			origin_y,
			tile_radius,
			node_radius,
			spawn_radius,
			bench_tile_radius,
			bench_spacing,
			p1_bench_y,
			p2_bench_y,
			n_deck_slots,
			deck_origin_x,
			arc_width,
			stripe_off,
			stripe_off_center,
			hitch_r,
			hitch_r_center,
			zag_amp,
			zag_amp_center,
			braid_amp,
			braid_amp_center,
			gy_left,
			gy_right,
		}
	}

	/// Graveyard panel top / bottom (world y): the band between the two
	/// budget token piles (which grow from the benches toward the board in
	/// the same left gutter), so the panel never overlaps a bench or a pile.
	pub fn graveyard_top(&self) -> f32 {
		self.p2_bench_y - self.budget_stack_reach() - self.bench_tile_radius - BOARD_GAP_PX
	}

	pub fn graveyard_bottom(&self) -> f32 {
		self.history_bar_rect()[3] + BOARD_GAP_PX
	}

	/// History bar `[left, bottom, right, top]`: lower-left, in the gutter
	/// column, just above P1's budget pile (and below the graveyard).
	pub fn history_bar_rect(&self) -> [f32; 4] {
		let bot =
			self.p1_bench_y + self.budget_stack_reach() + self.bench_tile_radius + BOARD_GAP_PX;
		[self.gy_left, bot, self.gy_right, bot + HISTORY_BAR_PX]
	}

	/// Back ("<") button rect at the bar's left end.
	pub fn history_back_rect(&self) -> [f32; 4] {
		let r = self.history_bar_rect();
		let w = (r[3] - r[1]).min(0.4 * (r[2] - r[0]));
		[r[0], r[1], r[0] + w, r[3]]
	}

	/// Forward (">") button rect at the bar's right end.
	pub fn history_fwd_rect(&self) -> [f32; 4] {
		let r = self.history_bar_rect();
		let w = (r[3] - r[1]).min(0.4 * (r[2] - r[0]));
		[r[2] - w, r[1], r[2], r[3]]
	}

	/// Center of the "LIVE" / "12/40" label between the buttons.
	pub fn history_label_pos(&self) -> [f32; 2] {
		let r = self.history_bar_rect();
		[0.5 * (r[0] + r[2]), 0.5 * (r[1] + r[3])]
	}

	/// World-space rect `[left, bottom, right, top]` of section `section` of
	/// `n_sections` (stacked top to bottom, with a gap between sections).
	pub fn graveyard_section_rect(&self, section: usize, n_sections: usize) -> [f32; 4] {
		let n = n_sections.max(1) as f32;
		let gap = GRAVEYARD_SECTION_GAP_PX;
		let h = (self.graveyard_top() - self.graveyard_bottom() - gap * (n - 1.0)) / n;
		let top = self.graveyard_top() - (h + gap) * section as f32;
		[self.gy_left, top - h, self.gy_right, top]
	}

	/// Header strip `[left, bottom, right, top]` of a section.
	pub fn graveyard_header_rect(&self, section: usize, n_sections: usize) -> [f32; 4] {
		let r = self.graveyard_section_rect(section, n_sections);
		[r[0], r[3] - self.graveyard_header_h(), r[2], r[3]]
	}

	fn graveyard_header_h(&self) -> f32 {
		GRAVEYARD_TITLE_PX.min(self.graveyard_font_px() + 14.0)
	}

	/// Header label font size (px): 18 on a desktop window, smaller when
	/// the panel is narrow so "P2 GRAVEYARD" plus the badge still fit.
	pub fn graveyard_font_px(&self) -> f32 {
		let w = self.gy_right - self.gy_left;
		((w - 2.0 * GRAVEYARD_PAD_PX - 30.0) / 7.2).clamp(9.0, 18.0)
	}

	/// Center and radius of the count badge at the header's right end.
	pub fn graveyard_badge(&self, section: usize, n_sections: usize) -> ([f32; 2], f32) {
		let h = self.graveyard_header_rect(section, n_sections);
		let r = ((h[3] - h[1]) * 0.36).max(6.0);
		([h[2] - GRAVEYARD_PAD_PX - r, 0.5 * (h[1] + h[3])], r)
	}

	/// Left-aligned label anchor (world): x of the text's left edge, y of
	/// its vertical middle.
	pub fn graveyard_label_anchor(&self, section: usize, n_sections: usize) -> [f32; 2] {
		let h = self.graveyard_header_rect(section, n_sections);
		[h[0] + GRAVEYARD_PAD_PX + 2.0, 0.5 * (h[1] + h[3])]
	}

	/// Tile grid area `[left, bottom, right, top]` inside a section: under
	/// the header, above the RECOVER hint strip.
	pub fn graveyard_grid_rect(&self, section: usize, n_sections: usize) -> [f32; 4] {
		let r = self.graveyard_section_rect(section, n_sections);
		let p = GRAVEYARD_PAD_PX;
		let top = r[3] - self.graveyard_header_h() - p;
		let bot = (r[1] + GRAVEYARD_HINT_PX).min(top);
		[r[0] + p, bot, r[2] - p, top]
	}

	/// Center of the "click to RECOVER" hint at a section's bottom.
	pub fn graveyard_hint_pos(&self, section: usize, n_sections: usize) -> [f32; 2] {
		let r = self.graveyard_section_rect(section, n_sections);
		[0.5 * (r[0] + r[2]), r[1] + GRAVEYARD_HINT_PX * 0.5]
	}

	/// Mini-tile radius in the graveyard panel.
	pub fn graveyard_tile_radius(&self) -> f32 {
		let w = self.gy_right - self.gy_left - 2.0 * GRAVEYARD_PAD_PX;
		let cols = if w >= 100.0 { 3.0 } else { 2.0 };
		(w / cols * 0.5 - 3.0).clamp(4.0, (self.bench_tile_radius * 0.72).max(4.0))
	}

	fn graveyard_cols(&self) -> usize {
		let w = self.gy_right - self.gy_left - 2.0 * GRAVEYARD_PAD_PX;
		let step = 2.0 * self.graveyard_tile_radius() + 6.0;
		(((w + 6.0) / step).floor() as usize).max(1)
	}

	/// Title anchor (world, centered) for a graveyard section.
	pub fn graveyard_title_pos(&self, section: usize, n_sections: usize) -> [f32; 2] {
		let r = self.graveyard_header_rect(section, n_sections);
		[0.5 * (r[0] + r[2]), 0.5 * (r[1] + r[3])]
	}

	/// Center of tile `index` (0 = oldest, top-left, next to RECOVER) in a
	/// section. Rows compress when a pile outgrows its section.
	pub fn graveyard_tile_pos(
		&self,
		section: usize,
		n_sections: usize,
		index: usize,
		count: usize,
	) -> [f32; 2] {
		let grid = self.graveyard_grid_rect(section, n_sections);
		let r = self.graveyard_tile_radius();
		let cols = self.graveyard_cols();
		let step_x = 2.0 * r + 6.0;
		let rows = count.max(1).div_ceil(cols);
		let avail = (grid[3] - grid[1] - 2.0 * r).max(0.0);
		let mut step_y = 2.0 * r + 6.0;
		if rows > 1 && step_y * (rows - 1) as f32 > avail {
			step_y = avail / (rows - 1) as f32;
		}
		let row_w = step_x * (cols - 1) as f32;
		let cx = 0.5 * (grid[0] + grid[2]);
		let x = cx - row_w / 2.0 + (index % cols) as f32 * step_x;
		let y = grid[3] - r - (index / cols) as f32 * step_y;
		[x, y]
	}

	/// Is world point `p` inside the graveyard panel?
	pub fn in_graveyard_panel(&self, p: [f32; 2]) -> bool {
		p[0] >= self.gy_left
			&& p[0] <= self.gy_right
			&& p[1] >= self.graveyard_bottom()
			&& p[1] <= self.graveyard_top()
	}

	pub fn visual_radius(&self) -> f32 {
		BOARD_EXTENT_UNITS * self.scale
	}

	pub fn board_to_world(&self, p: [f64; 2]) -> [f32; 2] {
		[self.origin_x + p[0] as f32 * self.scale, self.origin_y + p[1] as f32 * self.scale]
	}

	pub fn world_to_image(&self, w: [f32; 2]) -> [f32; 2] {
		[w[0] + self.width / 2.0, self.height / 2.0 - w[1]]
	}

	pub fn board_to_image(&self, p: [f64; 2]) -> [f32; 2] {
		self.world_to_image(self.board_to_world(p))
	}

	/// Grid for the 27-tile collection (or remaining reserves) during setup.
	pub fn setup_grid_pos(&self, index: usize, len: usize) -> [f32; 2] {
		let n = len.max(1);
		let cols = 9.min(n).max(1);
		let rows = n.div_ceil(cols);
		let r = self.bench_tile_radius;
		let gap = (r * 0.35).max(6.0);
		let step = 2.0 * r + gap;
		let row = index / cols;
		let col = index % cols;
		let row_n = if row + 1 == rows { n - row * cols } else { cols };
		let total_w = step * row_n.saturating_sub(1) as f32;
		let total_h = step * rows.saturating_sub(1) as f32;
		let x = self.origin_x - total_w / 2.0 + col as f32 * step;
		let y = self.origin_y + total_h / 2.0 - row as f32 * step;
		[x, y]
	}

	pub fn setup_confirm_pos(&self) -> [f32; 2] {
		[self.origin_x, self.p1_bench_y + (self.origin_y - self.p1_bench_y) * 0.22]
	}

	pub fn bench_pos(&self, player: Player, index: usize, len: usize) -> [f32; 2] {
		let y = match player {
			Player::Two => self.p2_bench_y,
			Player::One => self.p1_bench_y,
		};
		let total = self.bench_spacing * len.saturating_sub(1) as f32;
		let start = self.deck_origin_x - total / 2.0;
		[start + index as f32 * self.bench_spacing, y]
	}

	/// Overlapping pile just to the left of the full-deck row. Index 0 is
	/// the back of the stack (opening blanks); later tokens sit toward the board.
	pub fn budget_stack_pos(&self, player: Player, index: usize, len: usize) -> [f32; 2] {
		let y = match player {
			Player::Two => self.p2_bench_y,
			Player::One => self.p1_bench_y,
		};
		let bench_left = self.bench_pos(player, 0, self.n_deck_slots);
		let min_x = -self.width / 2.0 + SIDE_MARGIN_PX + self.bench_tile_radius;
		let x = (bench_left[0] - self.bench_spacing).max(min_x);
		let toward_board = match player {
			Player::One => 1.0,
			Player::Two => -1.0,
		};
		let step = self.budget_stack_step(len);
		let i = index as f32;
		[x, y + toward_board * i * step]
	}

	/// Furthest a budget pile's last disc center sits from its bench row.
	pub fn budget_stack_reach(&self) -> f32 {
		self.budget_stack_base_step() * (BUDGET_STACK_SPREAD_TOKENS - 1.0)
	}

	fn budget_stack_base_step(&self) -> f32 {
		(self.bench_tile_radius * 0.22).max(2.5)
	}

	/// Disc spacing for a pile of `len`: the base step, compressed so a
	/// long pile stays within [`Self::budget_stack_reach`].
	pub fn budget_stack_step(&self, len: usize) -> f32 {
		let base = self.budget_stack_base_step();
		if len > 1 && base * (len - 1) as f32 > self.budget_stack_reach() {
			self.budget_stack_reach() / (len - 1) as f32
		} else {
			base
		}
	}

	pub fn board_top(&self) -> f32 {
		self.origin_y + self.visual_radius()
	}

	pub fn board_bottom(&self) -> f32 {
		self.origin_y - self.visual_radius()
	}

	pub fn p2_bench_bottom(&self) -> f32 {
		self.p2_bench_y - self.bench_tile_radius
	}

	pub fn p1_bench_top(&self) -> f32 {
		self.p1_bench_y + self.bench_tile_radius
	}

	pub fn hud_world_bottom(&self) -> f32 {
		self.height / 2.0 - HUD_TOP_PX
	}

	pub fn help_world_top(&self) -> f32 {
		-self.height / 2.0 + HELP_BOTTOM_PX
	}
}

pub fn offset_polyline(centerline: &[[f64; 2]], offset: f64) -> Vec<[f64; 2]> {
	let mut out = Vec::with_capacity(centerline.len());
	for i in 0..centerline.len() {
		let (nx, ny) = polyline_normal(centerline, i);
		let p = centerline[i];
		out.push([p[0] + nx * offset, p[1] + ny * offset]);
	}
	out
}

/// Constant-offset parallel strokes (highway stripes) along `centerline`.
pub fn parallel_strands(centerline: &[[f64; 2]], offset: f64) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
	(offset_polyline(centerline, offset), offset_polyline(centerline, -offset))
}

#[derive(Clone, Copy, Debug)]
pub struct HitchFrame {
	pub index: usize,
	pub mid: [f64; 2],
	pub tangent: [f64; 2],
	pub normal: [f64; 2],
}

pub fn midpoint_frame(pts: &[[f64; 2]]) -> HitchFrame {
	let index = pts.len() / 2;
	let mid = pts.get(index).copied().unwrap_or([0.0, 0.0]);
	let (nx, ny) = if pts.is_empty() { (0.0, 1.0) } else { polyline_normal(pts, index) };
	HitchFrame { index, mid, tangent: [ny, -nx], normal: [nx, ny] }
}

fn unit2(v: [f64; 2], fallback: [f64; 2]) -> [f64; 2] {
	let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
	if len > 1e-12 {
		[v[0] / len, v[1] / len]
	} else {
		fallback
	}
}

/// Vertices of the compact conflict diamond at an arc midpoint.
/// Diagonals sit on the arc tangent (`along_from` / `along_to`) and its normal
/// (`left` / `right`). Tile A wraps the left pair of edges; tile B the right.
#[derive(Clone, Copy, Debug)]
pub struct ConflictDiamond {
	pub along_from: [f64; 2],
	pub along_to: [f64; 2],
	pub left: [f64; 2],
	pub right: [f64; 2],
}

pub fn conflict_diamond(
	mid: [f64; 2],
	tangent: [f64; 2],
	normal: [f64; 2],
	radius: f64,
) -> ConflictDiamond {
	let tan = unit2(tangent, [1.0, 0.0]);
	let nor = unit2(normal, [-tan[1], tan[0]]);
	let along = radius.max(0.0);
	let across = diamond_across(along);
	ConflictDiamond {
		along_from: [mid[0] - tan[0] * along, mid[1] - tan[1] * along],
		along_to: [mid[0] + tan[0] * along, mid[1] + tan[1] * along],
		left: [mid[0] + nor[0] * across, mid[1] + nor[1] * across],
		right: [mid[0] - nor[0] * across, mid[1] - nor[1] * across],
	}
}

fn push_diamond_edge(out: &mut Vec<[f64; 2]>, a: [f64; 2], b: [f64; 2]) {
	let n = DIAMOND_EDGE_SAMPLES.max(1);
	for i in 1..=n {
		let t = i as f64 / n as f64;
		out.push(polyline_lerp(a, b, t));
	}
}

/// From-tile highway continued around the left two edges of the diamond
/// (`along_from` → `left` → `along_to`). `from_pts` is the shortened arc half
/// that already ends at the from-side vertex.
pub fn diamond_from_path(from_pts: &[[f64; 2]], diamond: &ConflictDiamond) -> Vec<[f64; 2]> {
	let mut out = from_pts.to_vec();
	match out.last_mut() {
		Some(last) => *last = diamond.along_from,
		None => out.push(diamond.along_from),
	}
	push_diamond_edge(&mut out, diamond.along_from, diamond.left);
	push_diamond_edge(&mut out, diamond.left, diamond.along_to);
	out
}

/// To-tile highway continued around the right two edges of the diamond
/// (`along_from` → `right` → `along_to`, then the shortened to-half).
pub fn diamond_to_path(to_pts: &[[f64; 2]], diamond: &ConflictDiamond) -> Vec<[f64; 2]> {
	let mut out = Vec::with_capacity(to_pts.len() + 2 * DIAMOND_EDGE_SAMPLES + 1);
	out.push(diamond.along_from);
	push_diamond_edge(&mut out, diamond.along_from, diamond.right);
	push_diamond_edge(&mut out, diamond.right, diamond.along_to);
	if to_pts.is_empty() {
		return out;
	}
	let mut rest = to_pts.to_vec();
	if let Some(first) = rest.first_mut() {
		*first = diamond.along_to;
	}
	if let Some(&last) = out.last() {
		if polyline_dist(last, rest[0]) < 1e-9 {
			out.extend(rest.into_iter().skip(1));
			return out;
		}
	}
	out.extend(rest);
	out
}

fn polyline_dist(a: [f64; 2], b: [f64; 2]) -> f64 {
	let dx = a[0] - b[0];
	let dy = a[1] - b[1];
	(dx * dx + dy * dy).sqrt()
}

pub fn polyline_length(pts: &[[f64; 2]]) -> f64 {
	pts.windows(2).map(|w| polyline_dist(w[0], w[1])).sum()
}

fn polyline_lerp(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
	[a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Drop the last `clearance` of path length so stripes meet the diamond vertex.
pub fn shorten_polyline_end(pts: &[[f64; 2]], clearance: f64) -> Vec<[f64; 2]> {
	if pts.len() < 2 || clearance <= 0.0 {
		return pts.to_vec();
	}
	let mut acc = 0.0;
	let mut i = pts.len() - 1;
	while i > 0 {
		let d = polyline_dist(pts[i], pts[i - 1]);
		if acc + d >= clearance {
			let t = ((clearance - acc) / d.max(1e-12)).clamp(0.0, 1.0);
			let p = polyline_lerp(pts[i], pts[i - 1], t);
			let mut out = pts[..i].to_vec();
			out.push(p);
			return out;
		}
		acc += d;
		i -= 1;
	}
	vec![pts[0]]
}

pub fn shorten_polyline_start(pts: &[[f64; 2]], clearance: f64) -> Vec<[f64; 2]> {
	let mut rev = pts.to_vec();
	rev.reverse();
	let mut out = shorten_polyline_end(&rev, clearance);
	out.reverse();
	out
}

pub fn hitch_clearance(hitch_r: f64) -> f64 {
	hitch_r
}

/// Tight zigzag that traces `centerline`, optionally shifted alongside it.
/// Vertices sit only at triangle-wave peaks and troughs so the stroke is a
/// sharp, straight-segment zigzag rather than a sampled smooth wave.
pub fn zigzag_alongside(
	centerline: &[[f64; 2]],
	side_offset: f64,
	amplitude: f64,
	teeth: f64,
) -> Vec<[f64; 2]> {
	if centerline.len() < 2 {
		return centerline.to_vec();
	}
	let corners = ((teeth * 2.0).round() as usize).max(2);
	let n = corners + 1;
	let mut out = Vec::with_capacity(n);
	for i in 0..n {
		let t = i as f64 / (n - 1) as f64;
		let (p, (nx, ny)) = polyline_sample(centerline, t);
		let wave = if i % 2 == 0 { -1.0 } else { 1.0 };
		let off = side_offset + amplitude * wave;
		out.push([p[0] + nx * off, p[1] + ny * off]);
	}
	out
}

/// Point and path-normal at normalized arc-length `t` in \[0, 1\].
fn polyline_sample(pts: &[[f64; 2]], t: f64) -> ([f64; 2], (f64, f64)) {
	if pts.len() < 2 {
		return (pts.first().copied().unwrap_or([0.0, 0.0]), (0.0, 1.0));
	}
	let total = polyline_length(pts);
	if total <= 1e-12 {
		return (pts[0], polyline_normal(pts, 0));
	}
	let mut remain = t.clamp(0.0, 1.0) * total;
	let last = pts.len() - 2;
	for i in 0..=last {
		let d = polyline_dist(pts[i], pts[i + 1]);
		if remain <= d || i == last {
			let u = if d <= 1e-12 { 0.0 } else { (remain / d).clamp(0.0, 1.0) };
			return (polyline_lerp(pts[i], pts[i + 1], u), polyline_normal(pts, i));
		}
		remain -= d;
	}
	(pts[pts.len() - 1], polyline_normal(pts, pts.len() - 1))
}

pub fn zigzag_polyline(centerline: &[[f64; 2]], amplitude: f64, teeth: f64) -> Vec<[f64; 2]> {
	zigzag_alongside(centerline, 0.0, amplitude, teeth)
}

/// One thread of the old conflict-style braid weave.
#[derive(Clone, Debug)]
pub struct BraidThread {
	pub pts: Vec<[f64; 2]>,
	/// `2π · turns · t + slot_offset`. Over/under uses `phase.cos() >= 0`.
	pub phase: Vec<f64>,
	pub color: TileColor,
}

pub fn braid_strand_count(colors: [Option<TileColor>; 3]) -> usize {
	colors.iter().filter(|c| c.is_some()).count()
}

/// Closed circle used as a braid centerline (last point repeats the first).
pub fn circle_polyline(center: [f64; 2], radius: f64, samples: u32) -> Vec<[f64; 2]> {
	let n = samples.max(8);
	let mut pts = Vec::with_capacity(n as usize + 1);
	for i in 0..=n {
		let ang = f64::from(i) / f64::from(n) * 2.0 * PI;
		pts.push([center[0] + radius * ang.cos(), center[1] + radius * ang.sin()]);
	}
	pts
}

/// Open circular arc, `sweep` radians from `from` (not closed).
pub fn circle_arc_polyline(
	center: [f64; 2],
	radius: f64,
	from: f64,
	sweep: f64,
	samples: u32,
) -> Vec<[f64; 2]> {
	let n = samples.max(8);
	(0..=n)
		.map(|i| {
			let t = f64::from(i) / f64::from(n);
			let ang = from + sweep * t;
			[center[0] + radius * ang.cos(), center[1] + radius * ang.sin()]
		})
		.collect()
}

/// C-shaped ring: the full circle minus a bottom notch around `down`.
pub fn tile_ring_arc(
	center: [f64; 2],
	radius: f64,
	down: [f32; 2],
	notch: f32,
	samples: u32,
) -> Vec<[f64; 2]> {
	let mid = f64::from(down_angle(down));
	let half = f64::from(notch) * 0.5;
	circle_arc_polyline(center, radius, mid + half, 2.0 * PI - f64::from(notch), samples)
}

/// Capture-mark notch at the bottom plus an emblem notch at the top when the
/// tile has a glyph. Tiles without emblems keep a full ring at the top.
pub fn tile_notches(tile: Tile, down: [f32; 2]) -> Vec<(f32, f32)> {
	let mut n = vec![(down_angle(down), tile_ring_notch(capture_mark_count(tile)))];
	if !tile.emblem.is_none() {
		n.push((down_angle([-down[0], -down[1]]), TILE_EMBLEM_NOTCH));
	}
	n
}

/// Remaining `(from, sweep)` arcs after subtracting notches `(mid, width)`.
pub fn ring_open_spans(notches: &[(f32, f32)]) -> Vec<(f64, f64)> {
	if notches.is_empty() {
		return vec![(0.0, 2.0 * PI)];
	}
	if notches.len() == 1 {
		let mid = f64::from(notches[0].0);
		let w = f64::from(notches[0].1);
		return vec![(mid + w * 0.5, 2.0 * PI - w)];
	}
	let mut n: Vec<(f64, f64)> =
		notches.iter().map(|&(m, w)| (f64::from(m), f64::from(w))).collect();
	n.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut spans = Vec::new();
	for i in 0..n.len() {
		let (mid, w) = n[i];
		let end = mid + w * 0.5;
		let (nmid, nw) = n[(i + 1) % n.len()];
		let mut start_next = nmid - nw * 0.5;
		if i + 1 == n.len() {
			start_next += 2.0 * PI;
		}
		let sweep = start_next - end;
		if sweep > 0.04 {
			spans.push((end, sweep));
		}
	}
	spans
}

/// Angular sweep of an open polyline around `center`, in (0, 2π].
pub fn polyline_angular_sweep(pts: &[[f64; 2]], center: [f64; 2]) -> f64 {
	if pts.len() < 2 {
		return 0.0;
	}
	let a0 = (pts[0][1] - center[1]).atan2(pts[0][0] - center[0]);
	let a1 = (pts[pts.len() - 1][1] - center[1]).atan2(pts[pts.len() - 1][0] - center[0]);
	let mut d = a1 - a0;
	if d <= 0.0 {
		d += 2.0 * PI;
	}
	d
}

/// Open ring arcs with one or two notches (capture bottom, emblem top).
pub fn tile_ring_notched(
	center: [f64; 2],
	radius: f64,
	notches: &[(f32, f32)],
	samples: u32,
) -> Vec<Vec<[f64; 2]>> {
	ring_open_spans(notches)
		.into_iter()
		.map(|(from, sweep)| circle_arc_polyline(center, radius, from, sweep, samples))
		.collect()
}

/// Angular zag along the same C-shaped ring. Starts and ends on a trough
/// so the stroke finishes on the ring track.
pub fn zigzag_arc(
	center: [f64; 2],
	radius: f64,
	amplitude: f64,
	teeth: u32,
	down: [f32; 2],
	notch: f32,
) -> Vec<[f64; 2]> {
	let mid = f64::from(down_angle(down));
	let half = f64::from(notch) * 0.5;
	let from = mid + half;
	let sweep = 2.0 * PI - f64::from(notch);
	let n_teeth = ((f64::from(teeth.max(2)) * sweep / (2.0 * PI)).round() as u32).max(3);
	let n = n_teeth * 2;
	let mut pts = Vec::with_capacity(n as usize + 1);
	for i in 0..=n {
		let t = f64::from(i) / f64::from(n);
		let ang = from + sweep * t;
		let wave = if i % 2 == 0 { -1.0 } else { 1.0 };
		let rr = radius + amplitude * wave;
		pts.push([center[0] + rr * ang.cos(), center[1] + rr * ang.sin()]);
	}
	pts
}

/// Angular zag along each open span of a notched ring.
pub fn zigzag_notched(
	center: [f64; 2],
	radius: f64,
	amplitude: f64,
	teeth: u32,
	notches: &[(f32, f32)],
) -> Vec<Vec<[f64; 2]>> {
	ring_open_spans(notches)
		.into_iter()
		.map(|(from, sweep)| {
			let n_teeth = ((f64::from(teeth.max(2)) * sweep / (2.0 * PI)).round() as u32).max(2);
			let n = n_teeth * 2;
			let mut pts = Vec::with_capacity(n as usize + 1);
			for i in 0..=n {
				let t = f64::from(i) / f64::from(n);
				let ang = from + sweep * t;
				let wave = if i % 2 == 0 { -1.0 } else { 1.0 };
				let rr = radius + amplitude * wave;
				pts.push([center[0] + rr * ang.cos(), center[1] + rr * ang.sin()]);
			}
			pts
		})
		.collect()
}

/// Old conflict braid: opposite sines for two slots (`0` and `π`), 120°
/// spacing for three. Each slot is one thread in that slot's color.
pub fn braid_threads(
	centerline: &[[f64; 2]],
	amplitude: f64,
	turns: f64,
	colors: [Option<TileColor>; 3],
) -> Vec<BraidThread> {
	let n_slots = braid_strand_count(colors).max(1) as f64;
	let n = centerline.len();
	let mut out = Vec::new();
	for (i, color) in colors.iter().enumerate() {
		let Some(color) = *color else {
			continue;
		};
		let offset = 2.0 * PI * (i as f64) / n_slots;
		let mut pts = Vec::with_capacity(n);
		let mut phase = Vec::with_capacity(n);
		for j in 0..n {
			let t = if n <= 1 { 0.0 } else { j as f64 / (n - 1) as f64 };
			let ph = 2.0 * PI * turns * t + offset;
			let (nx, ny) = polyline_normal(centerline, j);
			let p = centerline[j];
			let off = amplitude * ph.sin();
			pts.push([p[0] + nx * off, p[1] + ny * off]);
			phase.push(ph);
		}
		out.push(BraidThread { pts, phase, color });
	}
	out
}

/// Split a thread into over/under slices so the weave stacks in z-order.
/// `true` = this slice sits in front ([`Z_ARC_OVER`]).
pub fn for_braid_segments(
	pts: &[[f64; 2]],
	phase: &[f64],
	mut emit: impl FnMut(&[[f64; 2]], bool),
) {
	if pts.len() < 2 || phase.len() != pts.len() {
		return;
	}
	let mut start = 0usize;
	for i in 1..pts.len() {
		let this_front = phase[i].cos() >= 0.0;
		let prev_front = phase[i - 1].cos() >= 0.0;
		if this_front != prev_front || i + 1 == pts.len() {
			if i > start {
				emit(&pts[start..=i], prev_front);
			}
			start = i.saturating_sub(1);
		}
	}
}

/// Half-width of the bead chain at arc-length `s`. Cosine swell: pinch at
/// phase 0, peak at π. Never hits zero, so the strand stays connected.
pub fn bead_half_width_at(s: f64, period: f64, half_w: f64, pinch: f64) -> f64 {
	let phase = 2.0 * PI * (s / period.max(1e-9));
	pinch + (half_w - pinch) * 0.5 * (1.0 - phase.cos())
}

fn polyline_is_closed(pts: &[[f64; 2]]) -> bool {
	if pts.len() < 3 {
		return false;
	}
	let a = pts[0];
	let b = pts[pts.len() - 1];
	let dx = a[0] - b[0];
	let dy = a[1] - b[1];
	dx * dx + dy * dy < 1e-8
}

fn densify_polyline(pts: &[[f64; 2]], max_seg: f64) -> Vec<[f64; 2]> {
	if pts.len() < 2 || max_seg <= 1e-9 {
		return pts.to_vec();
	}
	let closed = polyline_is_closed(pts);
	let last = if closed { pts.len() - 1 } else { pts.len() };
	let mut out = Vec::new();
	let count = if closed { last } else { last.saturating_sub(1) };
	for i in 0..count {
		let a = pts[i];
		let b = if closed && i + 1 == last { pts[0] } else { pts[i + 1] };
		out.push(a);
		let dx = b[0] - a[0];
		let dy = b[1] - a[1];
		let seg = (dx * dx + dy * dy).sqrt();
		let steps = (seg / max_seg).floor().max(1.0) as i32;
		for k in 1..steps {
			let t = f64::from(k) / f64::from(steps);
			out.push([a[0] + dx * t, a[1] + dy * t]);
		}
	}
	if closed {
		out.push(pts[0]);
	} else if let Some(&p) = pts.last() {
		out.push(p);
	}
	out
}

fn bead_chain_sides(
	pts: &[[f64; 2]],
	period: f64,
	half_w: f64,
	pinch: f64,
) -> Option<(Vec<[f32; 2]>, Vec<[f32; 2]>, bool)> {
	if pts.len() < 2 || half_w <= 0.0 || pinch < 0.0 {
		return None;
	}
	let max_seg = (period / BEAD_SAMPLES_PER_PERIOD).max(0.55);
	let pts = densify_polyline(pts, max_seg);
	let closed = polyline_is_closed(&pts);
	let n = if closed { pts.len() - 1 } else { pts.len() };
	if n < 2 {
		return None;
	}
	let mut s = vec![0.0; n];
	for i in 1..n {
		let dx = pts[i][0] - pts[i - 1][0];
		let dy = pts[i][1] - pts[i - 1][1];
		s[i] = s[i - 1] + (dx * dx + dy * dy).sqrt();
	}
	let mut left = Vec::with_capacity(n);
	let mut right = Vec::with_capacity(n);
	for i in 0..n {
		let prev = if i == 0 {
			if closed {
				pts[n - 1]
			} else {
				pts[0]
			}
		} else {
			pts[i - 1]
		};
		let next = if i + 1 >= n {
			if closed {
				pts[0]
			} else {
				pts[i]
			}
		} else {
			pts[i + 1]
		};
		let dx = next[0] - prev[0];
		let dy = next[1] - prev[1];
		let len = (dx * dx + dy * dy).sqrt();
		let (nx, ny) = if len <= 1e-12 { (0.0, 1.0) } else { (-dy / len, dx / len) };
		let w = bead_half_width_at(s[i], period, half_w, pinch);
		let p = pts[i];
		left.push([(p[0] + nx * w) as f32, (p[1] + ny * w) as f32]);
		right.push([(p[0] - nx * w) as f32, (p[1] - ny * w) as f32]);
	}
	Some((left, right, closed))
}

/// Triangle strip for a connected bead-chain ribbon along `pts`.
pub fn bead_chain_triangles(
	pts: &[[f64; 2]],
	period: f64,
	half_w: f64,
	pinch: f64,
) -> Vec<[[f32; 2]; 3]> {
	let Some((left, right, closed)) = bead_chain_sides(pts, period, half_w, pinch) else {
		return Vec::new();
	};
	let n = left.len();
	if n < 2 {
		return Vec::new();
	}
	let segs = if closed { n } else { n - 1 };
	let mut out = Vec::with_capacity(segs * 2);
	for i in 0..segs {
		let j = (i + 1) % n;
		out.push([left[i], left[j], right[i]]);
		out.push([left[j], right[j], right[i]]);
	}
	out
}

/// Closed bead-chain ring: `n_beads` swells around `radius`, pinch points
/// still connected.
pub fn bead_chain_ring(
	center: [f64; 2],
	radius: f64,
	n_beads: u32,
	half_w: f64,
	pinch: f64,
	samples: u32,
) -> Vec<[[f32; 2]; 3]> {
	let n_beads = n_beads.max(3);
	let rim = circle_polyline(center, radius, samples.max(TILE_BEAD_SAMPLES));
	let period = 2.0 * PI * radius / f64::from(n_beads);
	bead_chain_triangles(&rim, period, half_w, pinch)
}

/// Open bead-chain along the C-shaped ring. Period is chosen so both ends
/// land on a pinch.
pub fn bead_chain_arc(
	center: [f64; 2],
	radius: f64,
	n_beads: u32,
	half_w: f64,
	pinch: f64,
	samples: u32,
	down: [f32; 2],
	notch: f32,
) -> Vec<[[f32; 2]; 3]> {
	let sweep = 2.0 * PI - f64::from(notch);
	let rim = tile_ring_arc(center, radius, down, notch, samples.max(TILE_BEAD_SAMPLES));
	let n_beads = ((f64::from(n_beads.max(3)) * sweep / (2.0 * PI)).round() as u32).max(6);
	let period = radius * sweep / f64::from(n_beads);
	bead_chain_triangles(&rim, period, half_w, pinch)
}

/// Bead chain along each open span of a notched ring.
pub fn bead_chain_notched(
	center: [f64; 2],
	radius: f64,
	n_beads: u32,
	half_w: f64,
	pinch: f64,
	samples: u32,
	notches: &[(f32, f32)],
) -> Vec<[[f32; 2]; 3]> {
	let mut out = Vec::new();
	for (from, sweep) in ring_open_spans(notches) {
		let rim = circle_arc_polyline(center, radius, from, sweep, samples.max(TILE_BEAD_SAMPLES));
		let n = ((f64::from(n_beads.max(3)) * sweep / (2.0 * PI)).round() as u32).max(3);
		let period = radius * sweep / f64::from(n);
		out.extend(bead_chain_triangles(&rim, period, half_w, pinch));
	}
	out
}

pub fn zigzag_circle(
	center: [f64; 2],
	radius: f64,
	amplitude: f64,
	teeth: u32,
	_samples: u32,
) -> Vec<[f64; 2]> {
	let n = teeth.max(2) * 2;
	let mut pts = Vec::with_capacity(n as usize + 1);
	for i in 0..=n {
		let t = f64::from(i) / f64::from(n);
		let ang = t * 2.0 * PI;
		let wave = if i % 2 == 0 { -1.0 } else { 1.0 };
		let rr = radius + amplitude * wave;
		pts.push([center[0] + rr * ang.cos(), center[1] + rr * ang.sin()]);
	}
	pts
}

pub fn arc_length(arc: &ArcEdge) -> f64 {
	let mut sweep = arc.angle_to - arc.angle_from;
	if sweep <= 0.0 {
		sweep += 2.0 * PI;
	}
	arc.radius * sweep
}

/// Spellcheck-underline teeth: twice the previous frequency, still low amp.
pub fn zag_teeth(arc: &ArcEdge) -> f64 {
	(arc_length(arc) / ZAG_TOOTH_UNITS).clamp(7.0, 16.0)
}

/// How many twists the old conflict braid makes along `arc`.
pub fn braid_turns(arc: &ArcEdge) -> f64 {
	(arc_length(arc) / BRAID_TURN_UNITS).clamp(BRAID_TURNS_MIN, BRAID_TURNS_MAX)
}

/// Twist count along a pixel-space path (hitch halves), using the original
/// conflict-weave board-unit period. Short paths keep that wavelength instead
/// of packing a full-arc twist count into the diamond.
pub fn braid_turns_along(pts: &[[f64; 2]], scale: f32) -> f64 {
	let len_board = polyline_length(pts) / f64::from(scale).max(1e-6);
	(len_board / BRAID_TURN_UNITS).clamp(BRAID_TURNS_MIN, BRAID_TURNS_MAX)
}

/// Weave amplitude on a hitch half: stay near the diamond so leftover
/// highway stripes can pack outside the threads.
pub fn hitch_braid_amp(full_amp: f64, hitch_r: f64) -> f64 {
	let cap = diamond_across(hitch_r) * 1.2;
	if cap <= 0.0 {
		full_amp
	} else {
		full_amp.min(cap).max(1.0)
	}
}

/// Integer twists around a tile rim so a closed weave meets itself.
/// ~2× the arc conflict frequency (`TILE_BRAID_TURN_UNITS`), not
/// [`TILE_ZAG_TEETH`] and not the slower arc clamp.
pub fn tile_braid_turns(radius: f64) -> f64 {
	((2.0 * PI * radius) / (TILE_BRAID_TURN_UNITS * f64::from(PREV_SCALE)))
		.clamp(4.0, 6.0)
		.round()
}

pub fn zag_lane_spacing(stripe_off: f64) -> f64 {
	stripe_off * ZAG_LANE_SPACING_SCALE
}

/// Distance from the zag-lane centerline to the first one-ended fan stroke.
/// Two-ended zags sit on the zag lane itself via [`zag_center_offsets`].
pub fn zag_lane_inner(body: ArcBody, stripe_off: f64, hitch_r: f64) -> f64 {
	let spacing = zag_lane_spacing(stripe_off);
	match body {
		ArcBody::Hitch { .. } => hitch_r.max(stripe_off) + spacing,
		ArcBody::Stripes { .. } | ArcBody::Solid { .. } => stripe_off + spacing,
		ArcBody::Hidden | ArcBody::Neutral => spacing,
	}
}

/// Fan zag `index` (0 = nearest the middle) to `sign` (+1 from, −1 to).
pub fn zag_fan_offset(index: usize, sign: f64, inner: f64, spacing: f64) -> f64 {
	sign * (inner + index as f64 * spacing)
}

/// Offsets for `n` zag strokes bundled around the arc center line.
/// One stroke sits on the path; two or more straddle it symmetrically.
pub fn zag_center_offsets(n: usize, spacing: f64) -> [f64; MAX_EDGE_ZAGS] {
	let mut out = [0.0; MAX_EDGE_ZAGS];
	if n == 0 {
		return out;
	}
	let count = n.min(MAX_EDGE_ZAGS);
	let start = -((count as f64 - 1.0) * spacing) / 2.0;
	for (i, slot) in out.iter_mut().enumerate().take(count) {
		*slot = start + i as f64 * spacing;
	}
	out
}

pub fn arc_touches_center(arc: &ArcEdge, center: NodeId) -> bool {
	arc.from == center || arc.to == center
}

fn polyline_normal(pts: &[[f64; 2]], i: usize) -> (f64, f64) {
	let n = pts.len();
	let prev = if i == 0 { pts[0] } else { pts[i - 1] };
	let next = if i + 1 >= n { pts[i] } else { pts[i + 1] };
	let dx = next[0] - prev[0];
	let dy = next[1] - prev[1];
	let len = (dx * dx + dy * dy).sqrt();
	if len <= 1e-12 {
		(0.0, 1.0)
	} else {
		(-dy / len, dx / len)
	}
}

pub fn min_node_distance(board: &Board) -> f64 {
	let n = board.node_count();
	let mut min = f64::INFINITY;
	for i in 0..n {
		for j in (i + 1)..n {
			let a = board.position(i as NodeId);
			let b = board.position(j as NodeId);
			let dx = a[0] - b[0];
			let dy = a[1] - b[1];
			let d = (dx * dx + dy * dy).sqrt();
			if d < min {
				min = d;
			}
		}
	}
	min
}

pub fn is_hud_safe(s: &str) -> bool {
	s.chars().all(|c| c.is_ascii() && (!c.is_ascii_control() || c == '\n'))
}

pub fn format_title(bot1: &str, bot2: &str) -> String {
	format!("Apa Kan    P1 {bot1} vs P2 {bot2}")
}

pub fn format_header(bot1: &str, bot2: &str, turn: &str) -> String {
	format!("{}{}{}", format_title(bot1, bot2), HUD_SEP, turn)
}

pub fn format_setup_cap(tiles: &[crate::game::Tile]) -> String {
	let types = format!(
		"zag {}/{} braid {}/{} bead {}/{}",
		crate::deck::zag_ring_count(tiles),
		crate::deck::RING_TYPE_CAP,
		crate::deck::braid_ring_count(tiles),
		crate::deck::RING_TYPE_CAP,
		crate::deck::bead_ring_count(tiles),
		crate::deck::RING_TYPE_CAP
	);
	let extra = crate::deck::format_active_caps(tiles);
	if extra.is_empty() {
		types
	} else {
		format!("{types} {extra}")
	}
}

pub fn format_turn_line(game: &Game, actor_name: &str) -> String {
	match game.status() {
		GameStatus::InProgress => {
			let mut extra = String::new();
			if game.rules().center_hold_win {
				extra.push_str(&format!(
					"{HUD_SEP}hold P1 {}/{} P2 {}/{}",
					game.center_hold(Player::One),
					game.rules().center_hold_n,
					game.center_hold(Player::Two),
					game.rules().center_hold_n
				));
			}
			if game.rules().petal_majority_win {
				extra.push_str(&format!(
					"{HUD_SEP}petals P1 {}/{} ({}/{}) P2 {}/{} ({}/{})",
					game.petal_count(Player::One),
					game.petal_majority_need(),
					game.petal_majority(Player::One),
					game.rules().petal_majority_n,
					game.petal_count(Player::Two),
					game.petal_majority_need(),
					game.petal_majority(Player::Two),
					game.rules().petal_majority_n
				));
			}
			if game.rules().is_capture_score() {
				extra.push_str(&format!(
					"{HUD_SEP}score P1 {}/{} P2 {}/{}",
					game.capture_score(Player::One),
					game.rules().score_target,
					game.capture_score(Player::Two),
					game.rules().score_target
				));
			} else if game.rules().is_pattern() {
				if let Some(book) = format_book_line(game.rules()) {
					extra.push_str(&format!("{HUD_SEP}{book}"));
				}
				if let Some(hold) = game.pattern_hold() {
					let who = hold.player.label();
					let sites: Vec<_> = hold.nodes().into_iter().map(|n| n.to_string()).collect();
					extra.push_str(&format!("{HUD_SEP}hold {who} {}", sites.join(",")));
				} else if game.rules().pattern_finish.is_double() {
					let d1 = game.pattern_distinct_masks(Player::One).len();
					let d2 = game.pattern_distinct_masks(Player::Two).len();
					extra.push_str(&format!("{HUD_SEP}double P1 {d1} P2 {d2}"));
				} else {
					let p1 = game.pattern_threats(Player::One).len();
					let p2 = game.pattern_threats(Player::Two).len();
					if game.rules().pattern_book.is_some() {
						extra.push_str(&format!("{HUD_SEP}3/4 P1 {p1} P2 {p2}"));
					} else {
						extra.push_str(&format!("{HUD_SEP}pairs 3/4 P1 {p1} P2 {p2}"));
					}
				}
			} else if game.rules().control_win {
				if game.rules().endgame_rule.is_control_cascade()
					&& game.cascade_control_target().is_none()
				{
					extra.push_str(&format!("{HUD_SEP}ctl lv"));
				} else {
					extra.push_str(&format!(
						"{HUD_SEP}ctl P1 {}/{} {}/{} P2 {}/{} {}/{}",
						game.control_count(Player::One),
						game.control_need(),
						game.control_hold(Player::One),
						game.rules().control_hold_turns,
						game.control_count(Player::Two),
						game.control_need(),
						game.control_hold(Player::Two),
						game.rules().control_hold_turns
					));
				}
			}
			if game.ratchet_reward_active() {
				let tier = match game.active_ratchet_tier() {
					Some(crate::game::RatchetTier::Later) => "2+",
					_ => "1",
				};
				if game.extra_convert_active() {
					extra.push_str(&format!("{HUD_SEP}ratchet-{tier} flip"));
				} else if game.extra_swap_active() {
					extra.push_str(&format!("{HUD_SEP}ratchet-{tier} swap"));
				} else {
					extra.push_str(&format!("{HUD_SEP}ratchet-{tier}"));
				}
			}
			if game.extra_turn_active() && !game.ratchet_reward_active() {
				extra.push_str(&format!("{HUD_SEP}+turn"));
			}
			if game.opening_double_pending() && !game.ratchet_reward_active() {
				extra.push_str(&format!("{HUD_SEP}open-2"));
			}
			for player in [Player::One, Player::Two] {
				let n = game.extra_turns(player);
				if n > 0 {
					extra.push_str(&format!("{HUD_SEP}bank {}+{n}", player.label()));
				}
			}
			let hold = extra;
			let body = format!(
				"Turn {}{HUD_SEP}{} ({}) to play{HUD_SEP}P1 light {}/{} bud {}{HUD_SEP}P2 dark {}/{} bud {}{hold}",
				game.turn_count() + 1,
				game.current_player().label(),
				actor_name,
				game.bench(Player::One).len(),
				game.rules().bag_size,
				format_budget(game, Player::One),
				game.bench(Player::Two).len(),
				game.rules().bag_size,
				format_budget(game, Player::Two)
			);
			let body = if game.must_add_binds() {
				let tiles: Vec<String> =
					game.must_add_satisfying_tiles().iter().map(|t| t.kind_label()).collect();
				let why = if tiles.is_empty() {
					"MUST ADD a surviving tile onto an empty home node".into()
				} else {
					format!(
						"MUST ADD a surviving tile onto an empty home node ({})",
						tiles.join(", ")
					)
				};
				format!("{why}{HUD_SEP}{body}")
			} else {
				body
			};
			if !game.turn_mode().is_two_phase() {
				body
			} else {
				let phase = if !game.two_phase_structure() {
					"OPEN ADD"
				} else if game.turn_phase() == TurnPhase::Main {
					"MAIN"
				} else if game.must_add_binds() {
					"MUST ADD"
				} else {
					"PREP [Space]"
				};
				format!("{phase}{HUD_SEP}{body}")
			}
		}
		GameStatus::Won { winner, reason } => {
			format!("Game over: {} wins by {:?}", winner.label(), reason)
		}
		GameStatus::Draw { reason } => format!("Draw ({reason:?})"),
	}
}

/// Deterministic two-phase HUD fixture: post-opening PREP with a legal skip
/// to MOVE. Empty benches so the team-spawn opening gate is already off.
pub fn demo_two_phase_prep() -> Game {
	let mut game = Game::empty(RuleSet::capture_simple());
	game.set_turn_mode(TurnMode::TwoPhase);
	let p1 = game.board().team_spawns(0)[0];
	let p2 = game.board().team_spawns(1)[0];
	let t1 = game.alloc_tile(Player::One, TileColor::Blue, 1, 1);
	let t2 = game.alloc_tile(Player::Two, TileColor::Orange, 1, 1);
	game.place_tile(p1, t1);
	game.place_tile(p2, t2);
	game.set_current(Player::One);
	game
}

/// Two-way Pattern Maker fixture: P1 holds `{1,2,7}` on the example circle.
/// Geometric finishes are 4 (Crescent) and 8 (Twins); neither is a legal
/// winning action yet (no mover).
pub fn demo_pattern_pairs_two_way() -> Game {
	let mut game = crate::pattern::fixture_two_way();
	game.remember_full_decks();
	game
}

/// Two-way setup after P1 owns 4 (Crescent `{1,2,4,7}`).
pub fn demo_pattern_pairs_crescent() -> Game {
	let mut game = crate::pattern::fixture_crescent_finish();
	game.remember_full_decks();
	game.refresh_pattern_from_board();
	game
}

/// Two-way setup after P1 owns 8 (Twins `{1,2,7,8}`).
pub fn demo_pattern_pairs_twins() -> Game {
	let mut game = crate::pattern::fixture_twins_finish();
	game.remember_full_decks();
	game.refresh_pattern_from_board();
	game
}

/// Empty pattern-book opening: three public cards before draft.
pub fn demo_pattern_book_draft() -> Game {
	let mut game = Game::empty(RuleSet::pattern_book());
	game.remember_full_decks();
	game
}

pub fn demo_pattern_book_dual_complete() -> Game {
	let mut game = crate::pattern_catalog::fixtures::dual_complete();
	game.remember_full_decks();
	game
}

pub fn demo_pattern_book_dual_develop() -> Game {
	let mut game = crate::pattern_catalog::fixtures::dual_develop();
	game.remember_full_decks();
	game
}

pub fn demo_pattern_book_win() -> Game {
	let mut game = crate::pattern_catalog::fixtures::challenger_bridge();
	game.remember_full_decks();
	game.refresh_pattern_from_board();
	game
}

/// Crescent `{1,2,4,7}` armed as a one-reply hold. P2 to reply.
pub fn demo_pattern_finish_hold() -> Game {
	let mut game = crate::pattern::fixture_hold_armed();
	game.remember_full_decks();
	game
}

/// Overlapping crescent + twins on `{1,2,4,7,8}` — a single-circle double.
pub fn demo_pattern_finish_double() -> Game {
	let mut game = crate::pattern::fixture_double_overlap();
	game.remember_full_decks();
	game
}

pub fn format_log_line(log: &str, last_removals: &str) -> String {
	if log.is_empty() && last_removals.is_empty() {
		return String::new();
	}
	if last_removals.is_empty() {
		format!("Last: {log}")
	} else {
		format!("Last: {log}{HUD_SEP}{last_removals}")
	}
}

/// Constructed mid-game fixture used by screenshots. Tiles are placed directly
/// (no `apply`), so overwhelm does not clear the position. Covers gray, one-
/// color, same-color, two-ended multi-shared highways, conflict diamonds,
/// one-ended highway stripes (including a zag strand), single and double zag
/// tiles, a two-ended zag-only mismatch, a zag-on-zag edge, a grey no-effect
/// edge (non-hitting zag), and one-ended potential zags.
pub fn demo_midgame() -> Game {
	let mut game = Game::empty(RuleSet::default());
	let board = game.board().clone();
	let center = board.center();
	let r = board.construction_radius();

	let mut inner: Vec<NodeId> = Vec::new();
	let mut outer: Vec<NodeId> = Vec::new();
	for id in 0..board.node_count() as NodeId {
		if id == center || board.is_spawn(id) {
			continue;
		}
		if board.radius_of(id) < 1.1 * r {
			inner.push(id);
		} else {
			outer.push(id);
		}
	}
	inner.sort_by(|&a, &b| angle_of(board.position(a)).total_cmp(&angle_of(board.position(b))));
	outer.sort_by(|&a, &b| angle_of(board.position(a)).total_cmp(&angle_of(board.position(b))));
	let spawns = board.spawns().to_vec();

	place(&mut game, center, Player::One, TileColor::Orange, 2, 2);

	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)],
			3,
			1,
		);
		let u = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)],
			3,
			1,
		);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}

	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_rings(Player::One, &[TileColor::Green, TileColor::LavenderPink], 2, 1);
		let u = game.alloc_rings(Player::Two, &[TileColor::Green, TileColor::LavenderPink], 2, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		// Dedicated multi-color conflict diamond: A blue+green vs B orange+teal.
		let t = game.alloc_rings(Player::One, &[TileColor::Blue, TileColor::Green], 2, 1);
		let u = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Teal], 2, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		);
		let u = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
			1,
			1,
		);
		let u = game.alloc_rings(Player::Two, &[TileColor::Blue, TileColor::Teal], 1, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			2,
			1,
		);
		let u = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			2,
			1,
		);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}

	if let Some(&n) = inner.first() {
		if game.tile_at(n).is_none() {
			// Green vs center orange is a diamond; the pink zag does not hit.
			let tile = game.alloc_ring_kinds(
				Player::Two,
				&[(TileColor::Green, false), (TileColor::LavenderPink, true)],
				3,
				1,
			);
			game.place_tile(n, tile);
		}
	}
	if let Some(&n) = inner.get(1) {
		if game.tile_at(n).is_none() {
			// Orange match with the center, plus a blue zag beside it.
			let tile = game.alloc_ring_kinds(
				Player::Two,
				&[(TileColor::Orange, false), (TileColor::Blue, true)],
				2,
				2,
			);
			game.place_tile(n, tile);
		}
	}
	if let Some(&n) = inner.get(2) {
		place(&mut game, n, Player::One, TileColor::Blue, 2, 2);
	}
	if let Some(&n) = inner.get(4) {
		place(&mut game, n, Player::One, TileColor::Green, 1, 3);
	}
	if let Some(&n) = inner.get(5) {
		place(&mut game, n, Player::Two, TileColor::Blue, 3, 1);
	}
	if let Some(&n) = inner.get(7) {
		if game.tile_at(n).is_none() {
			let tile = game.alloc_ring_kinds(
				Player::One,
				&[(TileColor::Orange, true), (TileColor::Orange, true)],
				2,
				1,
			);
			game.place_tile(n, tile);
		}
	}
	if let Some(n) = inner.iter().copied().find(|&id| game.tile_at(id).is_none()) {
		let tile = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Orange, true), (TileColor::Green, true)],
			2,
			1,
		);
		game.place_tile(n, tile);
	}

	if let Some(&n) = inner.first() {
		if let Some(spawn) = board.neighbors(n).iter().copied().find(|&k| board.is_spawn(k)) {
			place(&mut game, spawn, Player::One, TileColor::Blue, 2, 1);
		}
	}
	if let Some(&s) = spawns.get(3) {
		if game.tile_at(s).is_none() {
			place(&mut game, s, Player::Two, TileColor::Green, 2, 2);
		}
	}
	if let Some(&s) = spawns.get(6) {
		if game.tile_at(s).is_none() {
			place(&mut game, s, Player::One, TileColor::Orange, 3, 1);
		}
	}

	if let Some(&n) = outer.get(1) {
		place(&mut game, n, Player::Two, TileColor::Blue, 1, 2);
	}
	if let Some(&n) = outer.get(2) {
		place(&mut game, n, Player::One, TileColor::Green, 2, 1);
	}
	if let Some(&n) = outer.get(5) {
		place(&mut game, n, Player::Two, TileColor::Orange, 2, 3);
	}
	if let Some(n) = outer.iter().copied().find(|&id| game.tile_at(id).is_none()) {
		// One-ended highway with a zag strand (undecided: only this end occupied).
		let tile = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Green, false), (TileColor::Orange, true)],
			2,
			1,
		);
		game.place_tile(n, tile);
	}
	if let Some(n) = outer.iter().copied().find(|&id| game.tile_at(id).is_none()) {
		// One-ended triple zag: three parallel squiggles, no match body.
		let tile = game.alloc_ring_kinds(
			Player::Two,
			&[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)],
			3,
			1,
		);
		game.place_tile(n, tile);
	}
	if let Some(n) = outer.iter().copied().find(|&id| game.tile_at(id).is_none()) {
		let tile = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Bead), (TileColor::Orange, RingType::Bead)],
			1,
			1,
		);
		game.place_tile(n, tile);
	}

	{
		let is_blue_only = |t: Tile| {
			t.has_normal(TileColor::Blue) && t.n_rings == 1 && t.zag().iter().all(|z| !*z)
		};
		let mut extra = 0u8;
		for id in 0..board.node_count() as NodeId {
			let Some(t) = game.tile_at(id) else {
				continue;
			};
			if !is_blue_only(t) {
				continue;
			}
			let Some(&nb) = board.neighbors(id).iter().find(|&&k| game.tile_at(k).is_none()) else {
				continue;
			};
			if extra == 0 {
				let zag = game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1);
				game.place_tile(nb, zag);
				extra = 1;
			} else {
				let mixed = game.alloc_ring_kinds(
					Player::One,
					&[(TileColor::Blue, false), (TileColor::Orange, true)],
					2,
					1,
				);
				game.place_tile(nb, mixed);
				break;
			}
		}
	}
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1);
		let u = game.alloc_ring_kinds(Player::Two, &[(TileColor::Teal, true)], 1, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}

	let p1_bench = vec![
		game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Orange, true), (TileColor::Orange, true)],
			2,
			1,
		),
		game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1),
		game.alloc_tile(Player::One, TileColor::Blue, 1, 3),
		game.alloc_rings(Player::One, &[TileColor::Green, TileColor::LavenderPink], 2, 1),
		game.alloc_tile(Player::One, TileColor::Orange, 1, 2),
	];
	let p2_bench = vec![
		game.alloc_tile(Player::Two, TileColor::Orange, 1, 2),
		game.alloc_tile(Player::Two, TileColor::Green, 2, 1),
		game.alloc_tile(Player::Two, TileColor::Blue, 3, 2),
		game.alloc_tile(Player::Two, TileColor::Orange, 2, 3),
		game.alloc_tile(Player::Two, TileColor::Green, 1, 1),
	];
	game.set_bench(Player::One, p1_bench);
	game.set_bench(Player::Two, p2_bench);
	let p1_cap = game.alloc_tile(Player::Two, TileColor::Orange, 2, 1);
	let p1_cap2 = game.alloc_rings(Player::Two, &[TileColor::Blue, TileColor::Green], 2, 2);
	let mut p1_tokens = game.budget_tokens(Player::One).to_vec();
	p1_tokens.push(BudgetToken::Captured(p1_cap));
	p1_tokens.push(BudgetToken::Captured(p1_cap2));
	game.set_budget_tokens(Player::One, p1_tokens);
	let p2_cap = game.alloc_tile(Player::One, TileColor::Green, 1, 3);
	let mut p2_tokens = game.budget_tokens(Player::Two).to_vec();
	p2_tokens.push(BudgetToken::Captured(p2_cap));
	game.set_budget_tokens(Player::Two, p2_tokens);
	game.remember_full_decks();
	game.set_current(Player::One);
	game
}

/// Mid-game board plus a freeze-frame of captured tiles (visual fixture).
pub fn demo_midgame_capture_flash(dest: CaptureDest) -> (Game, CaptureFlash) {
	let game = demo_midgame();
	let tiles = match dest {
		CaptureDest::Tokens => game
			.budget_tokens(Player::One)
			.iter()
			.filter_map(|t| match t {
				BudgetToken::Captured(tile) => Some(*tile),
				BudgetToken::Blank => None,
			})
			.collect(),
		CaptureDest::Bench => game.bench(Player::One).iter().copied().take(2).collect(),
		CaptureDest::Owner => game.bench(Player::Two).iter().copied().take(2).collect(),
		CaptureDest::Hand
		| CaptureDest::Graveyard
		| CaptureDest::OppGraveyard
		| CaptureDest::SharedGraveyard
		| CaptureDest::Discard => game.bench(Player::One).iter().copied().take(2).collect(),
	};
	(game, CaptureFlash { mover: Player::One, dest: Some(dest), tiles })
}

/// Two neighboring tiles only, for close-up screenshots of a single edge.
pub fn demo_pair(
	a_kinds: &[(TileColor, bool)],
	a_weight: u8,
	b_kinds: &[(TileColor, bool)],
	b_weight: u8,
) -> Game {
	demo_pair_with(RuleSet::default(), a_kinds, a_weight, b_kinds, b_weight)
}

pub fn demo_pair_with(
	rules: RuleSet,
	a_kinds: &[(TileColor, bool)],
	a_weight: u8,
	b_kinds: &[(TileColor, bool)],
	b_weight: u8,
) -> Game {
	let mut game = Game::empty(rules);
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_ring_kinds(Player::One, a_kinds, a_weight, 1);
		let u = game.alloc_ring_kinds(Player::Two, b_kinds, b_weight, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	game
}

/// Occupied origin plus one inner-ring node, so both generating-circle
/// petals between them are live for scoring and paint.
pub fn demo_center_inner_pair(
	a_parts: &[(TileColor, RingType)],
	a_weight: u8,
	b_parts: &[(TileColor, RingType)],
	b_weight: u8,
) -> Game {
	let mut game = Game::empty(RuleSet::default());
	let center = game.board().center();
	let inner = game.board().inner_ring()[0];
	let t = game.alloc_typed_rings(Player::One, a_parts, a_weight, 1);
	let u = game.alloc_typed_rings(Player::Two, b_parts, b_weight, 1);
	game.place_tile(center, t);
	game.place_tile(inner, u);
	game
}

/// Orange zag at a spawn, same-color normal and bead on two neighbors.
pub fn demo_zag_color_exclusion_board() -> Game {
	let mut game = Game::empty(RuleSet::default());
	let spawn = game.board().spawns()[0];
	let nbs = game.board().neighbors(spawn).to_vec();
	let zag = game.alloc_typed_rings(Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1);
	let normal =
		game.alloc_typed_rings(Player::Two, &[(TileColor::Orange, RingType::Normal)], 1, 1);
	let bead = game.alloc_typed_rings(
		Player::Two,
		&[(TileColor::Orange, RingType::Bead), (TileColor::Blue, RingType::Bead)],
		2,
		1,
	);
	game.place_tile(spawn, zag);
	if let Some(&nb0) = nbs.first() {
		game.place_tile(nb0, normal);
	}
	if let Some(&nb1) = nbs.get(1) {
		game.place_tile(nb1, bead);
	}
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let z0 = game.alloc_typed_rings(Player::One, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		let z1 = game.alloc_typed_rings(Player::Two, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		game.place_tile(a, z0);
		game.place_tile(b, z1);
	}
	game
}

pub fn demo_typed_pair(
	a_parts: &[(TileColor, RingType)],
	a_weight: u8,
	b_parts: &[(TileColor, RingType)],
	b_weight: u8,
) -> Game {
	demo_typed_pair_with(RuleSet::default(), a_parts, a_weight, b_parts, b_weight)
}

pub fn demo_typed_pair_with(
	rules: RuleSet,
	a_parts: &[(TileColor, RingType)],
	a_weight: u8,
	b_parts: &[(TileColor, RingType)],
	b_weight: u8,
) -> Game {
	let mut game = Game::empty(rules);
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_typed_rings(Player::One, a_parts, a_weight, 1);
		let u = game.alloc_typed_rings(Player::Two, b_parts, b_weight, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	game
}

/// Capture-E + extremum board with a positive-tie contact and a winning
/// extreme on the same rosette, for the OTB screenshot.
pub fn demo_extremum_tie_and_extreme() -> Game {
	let mut rules = RuleSet::capture_e();
	rules.channel_mode = ChannelMode::Extremum;
	let mut game = Game::empty(rules);
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_typed_rings(
			Player::One,
			&[(TileColor::Orange, RingType::Bead), (TileColor::Green, RingType::Bead)],
			1,
			1,
		);
		let u = game.alloc_rings(Player::Two, &[TileColor::Orange], 1, 1);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let t = game.alloc_typed_rings(
			Player::One,
			&[
				(TileColor::Orange, RingType::Bead),
				(TileColor::Orange, RingType::Bead),
				(TileColor::Orange, RingType::Bead),
			],
			1,
			1,
		);
		let u = game.alloc_typed_rings(
			Player::Two,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
			1,
		);
		game.place_tile(a, t);
		game.place_tile(b, u);
	}
	game
}

/// One occupied node with a braid, for one-ended would-be-braid close-ups.
pub fn demo_typed_tile(parts: &[(TileColor, RingType)], weight: u8) -> Game {
	let mut game = Game::empty(RuleSet::default());
	let board = game.board().clone();
	let center = board.center();
	let id = (0..board.node_count() as NodeId).find(|&n| n != center && !board.is_spawn(n));
	if let Some(id) = id {
		let tile = game.alloc_typed_rings(Player::One, parts, weight, 1);
		game.place_tile(id, tile);
	}
	game
}

/// One occupied node with concentric zag rings, for stroke-weight close-ups.
pub fn demo_zag_tile() -> Game {
	let mut game = Game::empty(RuleSet::default());
	let board = game.board().clone();
	let center = board.center();
	let id = (0..board.node_count() as NodeId).find(|&n| n != center && !board.is_spawn(n));
	if let Some(id) = id {
		let tile = game.alloc_ring_kinds(
			Player::One,
			&[(TileColor::Blue, true), (TileColor::Orange, true), (TileColor::Green, true)],
			3,
			1,
		);
		game.place_tile(id, tile);
	}
	game
}

fn ring_nodes(board: &Board, inner_band: bool) -> Vec<NodeId> {
	let center = board.center();
	let r = board.construction_radius();
	let mut nodes: Vec<NodeId> = (0..board.node_count() as NodeId)
		.filter(|&id| {
			if id == center || board.is_spawn(id) {
				return false;
			}
			let inner = board.radius_of(id) < 1.1 * r;
			if inner_band {
				inner
			} else {
				!inner
			}
		})
		.collect();
	nodes.sort_by(|&a, &b| angle_of(board.position(a)).total_cmp(&angle_of(board.position(b))));
	nodes
}

fn closest_angle(board: &Board, nodes: &[NodeId], target: f64) -> Option<NodeId> {
	nodes.iter().copied().min_by(|&a, &b| {
		angle_dist(angle_of(board.position(a)), target)
			.total_cmp(&angle_dist(angle_of(board.position(b)), target))
	})
}

fn angle_dist(a: f64, b: f64) -> f64 {
	let mut d = (a - b).abs();
	if d > PI {
		d = 2.0 * PI - d;
	}
	d
}

/// Left-side orange/green/blue cluster from the board screenshot: a green zag
/// against an orange holder, a blue-zag tile with no realized effect, and a
/// one-ended potential-effects edge.
pub fn demo_left_cluster() -> Game {
	let mut game = Game::empty(RuleSet::default());
	let board = game.board().clone();
	let center = board.center();
	let inner = ring_nodes(&board, true);
	let outer = ring_nodes(&board, false);
	let spawns = board.spawns().to_vec();
	let west_spawn = closest_angle(&board, &spawns, PI).unwrap();
	let west_inner = closest_angle(&board, &inner, PI).unwrap();
	let sw_outer = closest_angle(&board, &outer, PI + PI / 4.0).unwrap();
	let sw_inner = closest_angle(&board, &inner, PI + PI / 4.0).unwrap();
	let south_inner = closest_angle(&board, &inner, 3.0 * PI / 2.0).unwrap();
	let sse_inner = closest_angle(&board, &inner, 1.75 * PI).unwrap();
	let nw_inner = closest_angle(&board, &inner, 3.0 * PI / 4.0).unwrap();

	let cream_zag = game.alloc_ring_kinds(
		Player::One,
		&[(TileColor::Orange, false), (TileColor::Green, true)],
		2,
		3,
	);
	game.place_tile(west_spawn, cream_zag);
	let dark_holder = game.alloc_rings(Player::Two, &[TileColor::Orange, TileColor::Green], 2, 1);
	game.place_tile(west_inner, dark_holder);
	let blue_zags = game.alloc_ring_kinds(
		Player::Two,
		&[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)],
		3,
		3,
	);
	game.place_tile(sw_inner, blue_zags);
	let cream_og = game.alloc_rings(Player::One, &[TileColor::Orange, TileColor::Green], 2, 1);
	game.place_tile(sw_outer, cream_og);
	let green_zag = game.alloc_ring_kinds(
		Player::Two,
		&[(TileColor::Green, true), (TileColor::Green, true), (TileColor::Green, true)],
		3,
		3,
	);
	game.place_tile(south_inner, green_zag);
	place(&mut game, sse_inner, Player::One, TileColor::Orange, 2, 1);
	place(&mut game, center, Player::One, TileColor::Blue, 2, 2);
	place(&mut game, nw_inner, Player::Two, TileColor::Blue, 2, 2);
	if let Some((a, b)) = empty_neighbor_pair(&game) {
		let zag = game.alloc_ring_kinds(Player::Two, &[(TileColor::Blue, true)], 1, 1);
		let other = game.alloc_ring_kinds(Player::One, &[(TileColor::Orange, true)], 1, 1);
		game.place_tile(a, zag);
		game.place_tile(b, other);
	}
	game
}

/// d=1 hop that turns at the center: green mover on a spawn, hoppable green
/// tiles on the inner neighbor and the center.
pub fn demo_hop_turn() -> (Game, NodeId) {
	let mut rules = RuleSet::default();
	rules.counted_pass_through = false;
	let mut game = Game::empty(rules);
	let board = game.board().clone();
	let center = board.center();
	let spawn = board.spawns()[0];
	let inner = *board
		.neighbors(spawn)
		.iter()
		.find(|&&n| board.neighbors(n).contains(&center))
		.expect("spawn neighbors an inner that touches center");
	place(&mut game, spawn, Player::One, TileColor::Green, 3, 1);
	place(&mut game, inner, Player::Two, TileColor::Green, 1, 1);
	place(&mut game, center, Player::Two, TileColor::Green, 1, 1);
	game.set_current(Player::One);
	(game, spawn)
}

fn place(game: &mut Game, node: NodeId, owner: Player, color: TileColor, weight: u8, dots: u8) {
	if game.tile_at(node).is_some() {
		return;
	}
	let tile = game.alloc_tile(owner, color, weight, dots);
	game.place_tile(node, tile);
}

fn empty_neighbor_pair(game: &Game) -> Option<(NodeId, NodeId)> {
	let board = game.board();
	let center = board.center();
	for id in 0..board.node_count() as NodeId {
		if game.tile_at(id).is_some() || board.is_spawn(id) || id == center {
			continue;
		}
		for &nb in board.neighbors(id) {
			if game.tile_at(nb).is_none() && !board.is_spawn(nb) && nb != center {
				return Some((id, nb));
			}
		}
	}
	None
}

fn angle_of(p: [f64; 2]) -> f64 {
	let a = p[1].atan2(p[0]);
	if a < 0.0 {
		a + 2.0 * PI
	} else {
		a
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;

	#[test]
	fn tiles_are_scaled_from_the_doubled_radius() {
		let prev = (PREV_TILE_RADIUS_PX / PREV_SCALE) * 2.0;
		assert!((TILE_RADIUS_UNITS - prev * TILE_SIZE_SCALE).abs() < 1e-6);
		assert!((TILE_SIZE_SCALE - 1.1).abs() < 1e-6);
	}

	#[test]
	fn larger_tiles_still_read_at_closest_nodes() {
		let board = Board::rosette_8();
		let min_d = min_node_distance(&board);
		// Adjacent inner-ring nodes are the tightest pair (~0.5858).
		assert!((min_d - 0.5858).abs() < 0.01, "closest node spacing changed: {min_d}");
		let diameter = f64::from(TILE_RADIUS_UNITS) * 2.0;
		assert!(diameter < min_d, "tile diameter {diameter} collides at min spacing {min_d}");
		let gap = min_d - diameter;
		assert!(gap > 0.12, "expected a comfortable gap, got {gap} (min_d={min_d})");
	}

	#[test]
	fn tile_zag_rings_keep_concentric_gap() {
		let d = TileRingDraw::for_radius(33.0);
		assert!(
			2.0 * d.zag_amp + d.zag_stroke < d.gap,
			"zag amp {} + stroke {} must fit in ring gap {}",
			d.zag_amp,
			d.zag_stroke,
			d.gap
		);
		assert_eq!(d.zag_teeth, 16, "zag rings should double the underline frequency");
		assert!(d.zag_stroke < d.stroke, "zag rings should stay finer than normals");
		assert!(
			d.gap - d.zag_stroke > d.zag_stroke,
			"air between concentric zags should stay wider than the stroke (stroke={} gap={})",
			d.zag_stroke,
			d.gap
		);
		assert!(
			TILE_RING_GAP <= 3.6 && TILE_RING_INSET <= 2.0,
			"rings should hug the rim (gap={}, inset={})",
			TILE_RING_GAP,
			TILE_RING_INSET
		);
	}

	#[test]
	fn tile_bead_rings_keep_concentric_gap() {
		for radius in [9.0_f32, 22.0, 33.0] {
			let d = TileRingDraw::for_radius(radius);
			assert!(
				2.0 * d.bead_r < d.gap,
				"two bead peaks must not swallow each other: bead_r={} gap={} at r={}",
				d.bead_r,
				d.gap,
				radius
			);
			let pinch = bead_pinch(d.bead_r);
			assert!(
				pinch < d.bead_r,
				"pinch must stay thinner than the peak: pinch={pinch} bead_r={} at r={}",
				d.bead_r,
				radius
			);
		}
	}

	#[test]
	fn zag_on_zag_is_decided_zag_only_not_a_match() {
		let rings = [(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)];
		let a = Tile::with_ring_kinds(1, Player::One, &rings, 3, 1);
		let b = Tile::with_ring_kinds(2, Player::Two, &rings, 3, 1);
		assert!(shared_normal_colors(a, b)[0].is_none());
		let paint = arc_paint(Some(a), Some(b));
		assert_eq!(paint.body, ArcBody::Hidden, "zag-on-zag must not draw a match stroke");
		assert_eq!(paint.zag_from_count(), 0, "SUM inks the center, not the sides");
		assert_eq!(paint.zag_to_count(), 0);
		assert_eq!(paint.zag_mid_count(), 6, "SUM: three hitting strokes per tile");
		assert!(paint.zags_mid.iter().all(|c| *c == Some(TileColor::Blue)));
		let one = Tile::with_ring_kinds(3, Player::One, &[(TileColor::Blue, true)], 1, 1);
		let paint = arc_paint(Some(one), Some(one));
		assert_eq!(paint.body, ArcBody::Hidden);
		assert_eq!(paint.zag_mid_count(), 2, "A orange-vs-orange analogue: two blue zags");
		assert_eq!(paint.zags_mid[0], Some(TileColor::Blue));
		assert_eq!(paint.zags_mid[1], Some(TileColor::Blue));
		let max = arc_paint_with(Some(a), Some(b), ZagMismatchCount::Max);
		assert_eq!(max.body, ArcBody::Hidden);
		assert_eq!(max.zag_from_count(), 0);
		assert_eq!(max.zag_to_count(), 0);
		assert_eq!(max.zag_mid_count(), 3, "MAX: 3 blue vs 3 blue is three squiggles");
		assert!(max.zags_mid.iter().take(3).all(|c| *c == Some(TileColor::Blue)));
		let one_max = arc_paint_with(Some(one), Some(one), ZagMismatchCount::Max);
		assert_eq!(one_max.zag_mid_count(), 1, "MAX orange-vs-orange analogue: one squiggle");
		assert_eq!(one_max.zags_mid[0], Some(TileColor::Blue));
	}

	#[test]
	fn each_zag_stroke_is_its_own_arc_line() {
		let three = Tile::with_ring_kinds(
			1,
			Player::One,
			&[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)],
			3,
			1,
		);
		let two = Tile::with_ring_kinds(
			2,
			Player::One,
			&[(TileColor::Orange, true), (TileColor::Orange, true)],
			2,
			1,
		);
		let one_ended_three = arc_paint(Some(three), None);
		assert_eq!(one_ended_three.body, ArcBody::Hidden);
		assert_eq!(one_ended_three.zag_from_count(), 3);
		assert_eq!(one_ended_three.zag_to_count(), 0);
		let one_ended_to = arc_paint(None, Some(three));
		assert_eq!(one_ended_to.zag_from_count(), 0);
		assert_eq!(one_ended_to.zag_to_count(), 3);
		let one_ended_two = arc_paint(Some(two), None);
		assert_eq!(one_ended_two.body, ArcBody::Hidden);
		assert_eq!(one_ended_two.zag_from_count(), 2);
		let two_ended_two = arc_paint(Some(two), Some(two));
		assert_eq!(two_ended_two.body, ArcBody::Hidden);
		assert_eq!(two_ended_two.zag_from_count(), 0);
		assert_eq!(two_ended_two.zag_to_count(), 0);
		assert_eq!(two_ended_two.zag_mid_count(), 4, "SUM bundles 2+2 on the center line");
		let two_vs_one = Tile::with_ring_kinds(4, Player::Two, &[(TileColor::Orange, true)], 1, 1);
		let sum_2v1 = arc_paint(Some(two), Some(two_vs_one));
		assert_eq!(sum_2v1.zag_mid_count(), 3, "SUM: 2 orange vs 1 orange = 3");
		let max_2v1 = arc_paint_with(Some(two), Some(two_vs_one), ZagMismatchCount::Max);
		assert_eq!(max_2v1.zag_mid_count(), 2, "MAX: 2 orange vs 1 orange = 2");
		assert!(max_2v1.zags_mid.iter().take(2).all(|c| *c == Some(TileColor::Orange)));
		let mixed = Tile::with_ring_kinds(
			3,
			Player::One,
			&[(TileColor::Green, false), (TileColor::Orange, true), (TileColor::Orange, true)],
			2,
			1,
		);
		let paint = arc_paint(Some(mixed), None);
		assert_eq!(paint.body, ArcBody::Solid { color: TileColor::Green, thick: false });
		assert_eq!(paint.zag_from_count(), 2);
		assert_eq!(paint.zags_from[0], Some(TileColor::Orange));
		assert_eq!(paint.zags_from[1], Some(TileColor::Orange));
		assert_eq!(paint.zag_to_count(), 0);
	}

	#[test]
	fn zag_lanes_fan_outward_from_an_empty_middle() {
		let off = 4.0;
		let spacing = zag_lane_spacing(off);
		let inner = zag_lane_inner(ArcBody::Hidden, off, 0.0);
		let a0 = zag_fan_offset(0, 1.0, inner, spacing);
		let a1 = zag_fan_offset(1, 1.0, inner, spacing);
		let a2 = zag_fan_offset(2, 1.0, inner, spacing);
		let b0 = zag_fan_offset(0, -1.0, inner, spacing);
		assert!(a0 > 0.0 && b0 < 0.0, "A and B occupy opposite sides");
		assert!((a0 + b0).abs() < 1e-9, "innermost lanes are symmetric");
		assert!(
			(a0 - b0).abs() >= 2.0 * spacing - 1e-9,
			"middle gap between A and B must stay empty, gap={}",
			a0 - b0
		);
		assert!(a1 > a0 && a2 > a1, "A's zags fan outward");
		let match_inner =
			zag_lane_inner(ArcBody::Solid { color: TileColor::Blue, thick: true }, off, 0.0);
		assert!(match_inner > inner + 1e-9, "zags sit outside a center match stroke");
	}

	#[test]
	fn channel_lanes_omit_quiet_channels_and_order_normal_zag_braid() {
		let pitch = 4.0;
		assert_eq!(
			channel_lane_offsets(true, false, false, false, pitch),
			[Some(0.0), None, None, None]
		);
		assert_eq!(
			channel_lane_offsets(false, true, false, false, pitch),
			[None, Some(0.0), None, None]
		);
		assert_eq!(
			channel_lane_offsets(true, true, false, false, pitch),
			[Some(pitch), Some(-pitch), None, None]
		);
		assert_eq!(
			channel_lane_offsets(true, true, true, false, pitch),
			[Some(pitch), Some(0.0), Some(-pitch), None]
		);
		assert_eq!(
			channel_lane_offsets(true, true, true, true, pitch),
			[Some(1.5 * pitch), Some(0.5 * pitch), Some(-0.5 * pitch), Some(-1.5 * pitch)]
		);
		let braid = Tile::with_typed_rings(
			1,
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Zag),
			],
			1,
			1,
		);
		let cover = Tile::with_rings(
			2,
			Player::Two,
			&[TileColor::Orange, TileColor::Green, TileColor::Blue],
			1,
			1,
		);
		let paint = arc_paint(Some(braid), Some(cover));
		assert!(paint.has_normal_lane());
		assert!(paint.has_zag_lane());
		assert!(matches!(paint.braid, Some(BraidLane::Weave { .. })));
		let offs = paint.lane_offsets(pitch);
		assert_eq!(offs, [Some(pitch), Some(0.0), Some(-pitch), None]);
	}

	#[test]
	fn extremum_hud_paints_a_neutral_tie_or_a_single_winner() {
		let rules = RuleSet::extremum();
		let mixed = Tile::with_typed_rings(
			1,
			Player::One,
			&[(TileColor::Orange, RingType::Bead), (TileColor::Green, RingType::Bead)],
			1,
			1,
		);
		let hit =
			Tile::with_typed_rings(2, Player::Two, &[(TileColor::Orange, RingType::Normal)], 1, 1);
		let raw = arc_paint(Some(mixed), Some(hit));
		assert!(raw.has_bead_lane(), "raw inspection still shows both bead effects");
		let hud = arc_paint_for_rules(Some(mixed), Some(hit), &rules);
		assert!(
			!hud.has_bead_lane() && !hud.has_normal_lane() && !hud.has_zag_lane(),
			"positive tie paints as a quiet contact: {hud:?}"
		);
		assert!(matches!(hud.body, ArcBody::Neutral | ArcBody::Hidden));

		let beads = Tile::with_typed_rings(
			3,
			Player::One,
			&[
				(TileColor::Orange, RingType::Bead),
				(TileColor::Orange, RingType::Bead),
				(TileColor::Orange, RingType::Bead),
			],
			1,
			1,
		);
		let fail = Tile::with_typed_rings(
			4,
			Player::Two,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
			1,
		);
		let bomb = arc_paint_for_rules(Some(beads), Some(fail), &rules);
		assert!(bomb.has_bead_lane(), "bead mismatch 3 is the winning extreme");
		assert!(!bomb.has_braid_lane(), "failed-braid 1 loses");
	}

	#[test]
	fn extremum_hud_shows_zs_on_the_affected_endpoint() {
		let rules = RuleSet::extremum();
		let zs =
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1)
				.with_emblem(Emblem::TwoZagZs);
		let hit =
			Tile::with_typed_rings(2, Player::Two, &[(TileColor::Orange, RingType::Normal)], 1, 1);
		let from_zs = EdgeChannels::between(zs, hit, &rules);
		let from_hit = EdgeChannels::between(hit, zs, &rules);
		assert!(from_zs.extremum_score().1 > from_hit.extremum_score().1);
		let hud = arc_paint_for_rules(Some(zs), Some(hit), &rules);
		assert!(hud.has_zag_lane(), "larger Zs mismatch is the painted effect");
	}

	#[test]
	fn independent_max_hud_paints_only_the_two_winning_channels() {
		let rules = RuleSet::independent_max();
		assert!(rules.channel_mode.is_independent_max());
		let zag =
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Orange, RingType::Zag)], 1, 1);
		let normal =
			Tile::with_typed_rings(2, Player::Two, &[(TileColor::Orange, RingType::Normal)], 1, 1);
		let all = arc_paint(Some(zag), Some(normal));
		assert!(all.has_zag_lane() && all.has_normal_lane());
		let hud = arc_paint_for_rules(Some(zag), Some(normal), &rules);
		assert!(hud.has_normal_lane(), "tied mismatch 1 prefers the hitch");
		assert!(!hud.has_zag_lane(), "zag is not the unique max mismatch");
		let beads = Tile::with_typed_rings(
			3,
			Player::One,
			&[
				(TileColor::Orange, RingType::Bead),
				(TileColor::Orange, RingType::Bead),
				(TileColor::Orange, RingType::Bead),
			],
			1,
			1,
		);
		let fail = Tile::with_typed_rings(
			4,
			Player::Two,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
			1,
		);
		let bomb = arc_paint_for_rules(Some(beads), Some(fail), &rules);
		assert!(bomb.has_bead_lane());
		assert!(!bomb.has_braid_lane(), "bead mismatch 3 beats failed-braid 1");
	}

	#[test]
	fn beads_share_the_normal_lane() {
		let pitch = 4.0;
		let bead =
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Orange, RingType::Bead)], 1, 1);
		let miss = Tile::with_rings(2, Player::Two, &[TileColor::Blue], 1, 1);
		let paint = arc_paint(Some(bead), Some(miss));
		assert!(paint.has_normal_lane(), "unmatched beads hitch on the normal lane");
		assert!(paint.has_bead_lane());
		assert!(!paint.has_zag_lane());
		assert!(!paint.has_braid_lane());
		let offs = paint.lane_offsets(pitch);
		assert_eq!(offs[0], offs[3], "bead discs sit on the normal offset");
		assert_eq!(offs[1], None);
		assert_eq!(offs[2], None);
		assert!(paint.bead_match.is_none());
		assert!(paint.bead_mid_count() >= 1);
		let hit = Tile::with_rings(3, Player::Two, &[TileColor::Orange], 1, 1);
		let matched = arc_paint(Some(bead), Some(hit));
		assert_eq!(matched.bead_match, Some(TileColor::Orange));
		assert_eq!(matched.bead_mid_count(), 0);
		let one_ended = arc_paint(Some(bead), None);
		assert!(one_ended.has_bead_lane());
		assert_eq!(one_ended.bead_from_count(), 1);
		assert_eq!(one_ended.bead_to_count(), 0);
	}

	#[test]
	fn additive_independent_paints_beads_on_their_own_lane() {
		let rules = RuleSet::additive();
		assert_eq!(rules.bead_scoring, crate::game::BeadScoring::Independent);
		assert!(!rules.folds_beads_into_normal());
		let bead =
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Orange, RingType::Bead)], 1, 1);
		let miss = Tile::with_rings(2, Player::Two, &[TileColor::Blue], 1, 1);
		let paint = arc_paint_for_rules(Some(bead), Some(miss), &rules);
		assert!(paint.has_bead_lane());
		assert!(paint.has_normal_lane(), "blue leftover hitch stays on the normal lane");
		assert!(!paint.beads_folded);
		let pitch = 4.0;
		let offs = paint.lane_offsets(pitch);
		assert_ne!(offs[0], offs[3], "bead discs sit on a separate Additive lane");
		let hit = Tile::with_rings(3, Player::Two, &[TileColor::Orange], 1, 1);
		let matched = arc_paint_for_rules(Some(bead), Some(hit), &rules);
		assert_eq!(matched.bead_match, Some(TileColor::Orange));
		assert!(matched.has_normal_lane(), "orange normal still matches the bead's non-zag orange");
		let matched_offs = matched.lane_offsets(pitch);
		assert_ne!(matched_offs[0], matched_offs[3], "matched bead discs stay off the normal lane");
	}

	#[test]
	fn braid_only_match_still_paints_non_braid_matches() {
		let mut rules = RuleSet::additive();
		rules.braid_scoring = crate::game::BraidScoring::BraidOnlyMatch;
		let a = Tile::with_rings(1, Player::One, &[TileColor::Orange], 1, 1);
		let b = Tile::with_rings(2, Player::Two, &[TileColor::Orange], 1, 1);
		let paint = arc_paint_for_rules(Some(a), Some(b), &rules);
		assert!(
			paint.has_normal_lane(),
			"braid-only-match still displays a normal match; it just scores 0"
		);
		assert!(matches!(paint.body, ArcBody::Solid { color: TileColor::Orange, thick: true }));
		let bead =
			Tile::with_typed_rings(3, Player::One, &[(TileColor::Orange, RingType::Bead)], 1, 1);
		let hit = Tile::with_rings(4, Player::Two, &[TileColor::Orange], 1, 1);
		let matched = arc_paint_for_rules(Some(bead), Some(hit), &rules);
		assert_eq!(matched.bead_match, Some(TileColor::Orange));
		assert!(matched.has_normal_lane());
	}

	#[test]
	fn default_braid_only_exact_still_paints_non_braid_matches() {
		let rules = RuleSet::default();
		assert_eq!(rules.braid_scoring, crate::game::BraidScoring::BraidOnlyExact);
		let a = Tile::with_rings(1, Player::One, &[TileColor::Orange], 1, 1);
		let b = Tile::with_rings(2, Player::Two, &[TileColor::Orange], 1, 1);
		let paint = arc_paint_for_rules(Some(a), Some(b), &rules);
		assert!(
			paint.has_normal_lane(),
			"braid-only-exact still displays a normal match; it just scores 0"
		);
		assert!(matches!(paint.body, ArcBody::Solid { color: TileColor::Orange, thick: true }));
	}

	#[test]
	fn braid_only_exact_paints_a_one_slot_braid() {
		let rules = RuleSet::default();
		assert_eq!(rules.braid_scoring, crate::game::BraidScoring::BraidOnlyExact);
		let a =
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Orange, RingType::Braid)], 1, 1);
		let b = Tile::with_rings(2, Player::Two, &[TileColor::Orange], 1, 1);
		let paint = arc_paint_for_rules(Some(a), Some(b), &rules);
		assert!(
			matches!(paint.braid, Some(BraidLane::Weave { .. })),
			"1-slot exact braid paints a weave: {:?}",
			paint.braid
		);
	}

	#[test]
	fn independent_max_keeps_beads_on_a_green_match_next_to_a_zag() {
		let rules = RuleSet::independent_max();
		let a = Tile::with_typed_rings(
			1,
			Player::One,
			&[(TileColor::Orange, RingType::Bead), (TileColor::Green, RingType::Normal)],
			1,
			1,
		);
		let b = Tile::with_typed_rings(
			2,
			Player::Two,
			&[
				(TileColor::LavenderPink, RingType::Zag),
				(TileColor::Orange, RingType::Zag),
				(TileColor::Green, RingType::Normal),
			],
			1,
			1,
		);
		let hud = arc_paint_for_rules(Some(a), Some(b), &rules);
		assert!(hud.has_normal_lane(), "green match stays on the normal lane");
		assert!(hud.has_zag_lane(), "zag mismatch is the other winning channel");
		assert!(hud.has_bead_lane(), "unmatched orange bead stays on the normal lane");
		let pitch = 4.0;
		let offs = hud.lane_offsets(pitch);
		assert_eq!(offs[0], offs[3]);
	}

	#[test]
	fn zag_center_offsets_bundle_around_the_path() {
		let spacing = 4.0;
		let one = zag_center_offsets(1, spacing);
		assert!((one[0]).abs() < 1e-12, "a single zag sits on the center line");
		let two = zag_center_offsets(2, spacing);
		assert!((two[0] + two[1]).abs() < 1e-12, "two zags straddle the center");
		assert!((two[1] - two[0] - spacing).abs() < 1e-12);
		let three = zag_center_offsets(3, spacing);
		assert!((three[1]).abs() < 1e-12, "odd counts keep a center stroke");
		assert!((three[2] - three[0] - 2.0 * spacing).abs() < 1e-12);
	}

	#[test]
	fn parallel_zag_strokes_are_finer_than_the_lane_gap() {
		let layout = ViewLayout::from_window(1280.0, 800.0);
		let zag_w = f64::from(layout.arc_width) * f64::from(ZAG_STRAND_WIDTH_SCALE);
		let spacing = f64::from(layout.stripe_off) * ZAG_LANE_SPACING_SCALE;
		assert!(
			spacing > zag_w * 2.5,
			"parallel zags must show empty space (width={zag_w} spacing={spacing})"
		);
		assert!(
			(ZAG_STRAND_WIDTH_SCALE - 0.33).abs() < 1e-6,
			"arc zag stroke should be 1.5× the previous 0.22 scale"
		);
		assert!(
			ZAG_STRAND_WIDTH_SCALE < STRIPE_STRAND_WIDTH_SCALE,
			"arc zag stroke should stay finer than a highway strand"
		);
		let span = 6.0 * spacing;
		assert!(
			span < f64::from(layout.tile_radius) * 1.2,
			"3|gap|3 bundle should still fit beside a tile (span={span} r={})",
			layout.tile_radius
		);
		assert!((TILE_ZAG_AMP - 0.80).abs() < 1e-6, "keep low tile-zag amplitude");
		assert_eq!(TILE_ZAG_TEETH, 16, "keep 2x squiggle frequency");
		assert!((ZAG_TOOTH_UNITS - 0.12).abs() < 1e-12, "zag tooth period is unchanged");
		assert!((BRAID_TURN_UNITS - 0.42).abs() < 1e-12, "braid uses the original conflict period");
		assert!(
			(BRAID_TURN_UNITS - ZAG_TOOTH_UNITS).abs() > 1e-6,
			"braid weave must not share the zag tooth period"
		);
		assert!((TILE_BRAID_TURN_UNITS - BRAID_TURN_UNITS * 0.5).abs() < 1e-12);
		assert!(
			(TILE_BRAID_STROKE - 0.70 * 1.3 * 1.3).abs() < 1e-6,
			"tile-rim braid threads stay thinner than a zag ring"
		);
		assert!(
			(TILE_ZAG_STROKE - 0.90 * 1.3 * 1.3).abs() < 1e-6,
			"tile zag stroke is 1.3× the previous 0.90*1.3"
		);
		assert!(TILE_BRAID_STROKE < TILE_ZAG_STROKE);
		assert_eq!(
			tile_braid_turns(22.0),
			((2.0 * PI * 22.0) / (TILE_BRAID_TURN_UNITS * f64::from(PREV_SCALE)))
				.clamp(4.0, 6.0)
				.round(),
			"tile-rim braid is ~2× the arc conflict frequency, not TILE_ZAG_TEETH"
		);
		assert_eq!(tile_braid_turns(22.0), 4.0);
		assert_ne!(tile_braid_turns(22.0), f64::from(TILE_ZAG_TEETH));
	}

	#[test]
	fn layout_keeps_chrome_off_the_rosette() {
		for (w, h) in [
			(1024.0, 728.0),
			(1280.0, 800.0),
			(1920.0, 1080.0),
			(800.0, 600.0),
			(390.0, 844.0),
			(430.0, 932.0),
			(375.0, 667.0),
		] {
			let layout = ViewLayout::from_window(w, h);
			let slack = 3.0;
			assert!(
				layout.p2_bench_bottom() + slack <= layout.hud_world_bottom(),
				"{w}x{h}: P2 bench overlaps HUD"
			);
			assert!(
				layout.board_top() + slack <= layout.p2_bench_bottom(),
				"{w}x{h}: board overlaps P2 bench (board_top={} bench_bot={})",
				layout.board_top(),
				layout.p2_bench_bottom()
			);
			assert!(
				layout.board_bottom() >= layout.p1_bench_top() + slack,
				"{w}x{h}: board overlaps P1 bench (board_bot={} bench_top={})",
				layout.board_bottom(),
				layout.p1_bench_top()
			);
			assert!(
				layout.p1_bench_y - layout.bench_tile_radius >= layout.help_world_top() + slack,
				"{w}x{h}: P1 bench overlaps help text"
			);
			assert!(layout.tile_radius > 8.0, "{w}x{h}: tiles too small ({})", layout.tile_radius);
			assert_eq!(layout.n_deck_slots, BAG_SIZE_DEFAULT);
			let n = layout.n_deck_slots;
			let half =
				layout.bench_spacing * n.saturating_sub(1) as f32 / 2.0 + layout.bench_tile_radius;
			assert!(
				half + slack <= w / 2.0 - 8.0,
				"{w}x{h}: {n}-tile deck overflows width (half={half})"
			);
			for player in [Player::One, Player::Two] {
				let bench0 = layout.bench_pos(player, 0, n);
				let stack0 = layout.budget_stack_pos(player, 0, 7);
				let stack_n = layout.budget_stack_pos(player, 6, 7);
				assert!(
					stack0[0] + layout.bench_tile_radius + slack
						<= bench0[0] - layout.bench_tile_radius,
					"{w}x{h}: budget stack overlaps P{player:?} deck (stack_x={} bench_x={})",
					stack0[0],
					bench0[0]
				);
				assert!(
					stack0[0] - layout.bench_tile_radius + slack >= -w / 2.0,
					"{w}x{h}: budget stack overflows left (x={} r={})",
					stack0[0],
					layout.bench_tile_radius
				);
				assert!(
					stack_n[0] - layout.bench_tile_radius + slack >= -w / 2.0,
					"{w}x{h}: stacked token overflows left"
				);
			}
		}
	}

	#[test]
	fn budget_stack_sits_on_the_left() {
		let layout = ViewLayout::from_window(1280.0, 800.0);
		for player in [Player::One, Player::Two] {
			let bench0 = layout.bench_pos(player, 0, layout.n_deck_slots);
			let stack = layout.budget_stack_pos(player, 0, 9);
			assert!(
				stack[0] < bench0[0],
				"stack must sit left of the bench (stack={} bench={})",
				stack[0],
				bench0[0]
			);
			assert!(
				stack[0] < 0.0,
				"stack should be on the left half of the window, got {}",
				stack[0]
			);
		}
		let p1_0 = layout.budget_stack_pos(Player::One, 0, 9);
		let p1_1 = layout.budget_stack_pos(Player::One, 1, 9);
		assert!(p1_1[1] > p1_0[1], "P1 stack grows toward the board (+Y)");
		let p2_0 = layout.budget_stack_pos(Player::Two, 0, 9);
		let p2_1 = layout.budget_stack_pos(Player::Two, 1, 9);
		assert!(p2_1[1] < p2_0[1], "P2 stack grows toward the board (-Y)");
	}

	#[test]
	fn token_stack_later_fill_covers_earlier_rim() {
		for i in 0..24 {
			assert!(
				token_stack_rim_z(i) > token_stack_fill_z(i),
				"rim must sit above its own fill"
			);
			assert!(
				token_stack_fill_z(i + 1) > token_stack_rim_z(i),
				"disc {} fill z {} must cover disc {} rim z {}",
				i + 1,
				token_stack_fill_z(i + 1),
				i,
				token_stack_rim_z(i)
			);
			assert!(
				token_stack_rim_z(i) < Z_HIGHLIGHT,
				"token stack must stay below highlights, rim[{i}]={}",
				token_stack_rim_z(i)
			);
		}
	}

	#[test]
	fn empty_budget_slots_are_blank_faces() {
		let blank = BudgetToken::Blank;
		let captured = BudgetToken::Captured(Tile::mono(1, Player::Two, TileColor::Orange, 2, 1));
		assert!(budget_slot_is_blank_face(&blank, 0, 5), "unfilled blanks stay blank");
		assert!(budget_slot_is_blank_face(&captured, 5, 5), "unusable surplus is a blank face");
		assert!(budget_slot_is_blank_face(&captured, 6, 5), "tokens past usable are blank faces");
		assert!(
			!budget_slot_is_blank_face(&captured, 4, 5),
			"a usable captured token is a filled disc, not a blank surplus face"
		);
	}

	#[test]
	fn demo_midgame_deck_shows_only_unplaced_tiles() {
		let game = demo_midgame();
		for player in [Player::One, Player::Two] {
			let slots = game.deck_slots(player);
			assert!(slots.iter().all(|s| s.is_live()), "{player:?} deck is unplaced tiles only");
			assert_eq!(slots.len(), game.bench(player).len(), "{player:?} deck length");
			assert!(
				slots.len() < BAG_SIZE_DEFAULT,
				"{player:?} placed tiles must leave the deck row"
			);
		}
	}

	#[test]
	fn both_center_petal_arcs_paint_failed_braid_and_match() {
		let failed = demo_center_inner_pair(
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
		);
		let center = failed.board().center();
		let inner = failed.board().inner_ring()[0];
		let mut failed_paints = 0;
		for arc in failed.board().arcs() {
			let ends_pair =
				(arc.from == center && arc.to == inner) || (arc.from == inner && arc.to == center);
			if !ends_pair {
				continue;
			}
			let paint = arc_paint(failed.tile_at(arc.from), failed.tile_at(arc.to));
			assert!(
				matches!(paint.braid, Some(BraidLane::Failed { .. })),
				"each center-petal arc paints the failed-braid lane"
			);
			failed_paints += 1;
		}
		assert_eq!(failed_paints, 2, "both generating-circle petals are drawn");

		let matched = demo_center_inner_pair(
			&[(TileColor::Orange, RingType::Normal)],
			1,
			&[(TileColor::Orange, RingType::Normal)],
			1,
		);
		let mut match_paints = 0;
		for arc in matched.board().arcs() {
			let ends_pair =
				(arc.from == center && arc.to == inner) || (arc.from == inner && arc.to == center);
			if !ends_pair {
				continue;
			}
			let paint = arc_paint(matched.tile_at(arc.from), matched.tile_at(arc.to));
			assert_eq!(
				paint.body,
				ArcBody::Solid { color: TileColor::Orange, thick: true },
				"each center-petal arc paints the match highway"
			);
			assert!(paint.braid.is_none());
			match_paints += 1;
		}
		assert_eq!(match_paints, 2);
	}

	#[test]
	fn arc_paint_covers_gray_one_two_and_same() {
		let orange = Tile::mono(1, Player::One, TileColor::Orange, 1, 1);
		let green = Tile::mono(2, Player::One, TileColor::Green, 1, 1);
		assert_eq!(arc_paint(None, None), ArcPaint::neutral());
		assert_eq!(arc_paint(Some(orange), None), ArcPaint::solid(TileColor::Orange, false));
		assert_eq!(arc_paint(Some(orange), Some(orange)), ArcPaint::solid(TileColor::Orange, true));
		assert_eq!(
			arc_paint(Some(orange), Some(green)),
			ArcPaint::hitch(
				[Some(TileColor::Orange), None, None],
				[Some(TileColor::Green), None, None]
			)
		);
		let duo = Tile::with_rings(3, Player::One, &[TileColor::Green, TileColor::Teal], 1, 1);
		assert_eq!(arc_paint(Some(green), Some(duo)), ArcPaint::solid(TileColor::Green, true));
		let gb = Tile::with_rings(4, Player::One, &[TileColor::Green, TileColor::Blue], 1, 1);
		let paint = arc_paint(Some(gb), Some(gb));
		assert_eq!(
			paint.body,
			ArcBody::Stripes {
				a: TileColor::Green,
				b: TileColor::Blue,
				zag_a: false,
				zag_b: false
			}
		);
		assert_eq!(
			arc_paint(Some(gb), None),
			ArcPaint::stripes(TileColor::Green, TileColor::Blue, false, false)
		);
		let zag = Tile::with_ring_kinds(
			5,
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			1,
			1,
		);
		let paint = arc_paint(Some(zag), Some(zag));
		assert_eq!(
			paint.body,
			ArcBody::Solid { color: TileColor::Blue, thick: true },
			"blue normals still match on their own lane"
		);
		assert_eq!(paint.zag_from_count(), 0);
		assert_eq!(paint.zag_to_count(), 0);
		assert_eq!(paint.zag_mid_count(), 2);
		assert_eq!(paint.zags_mid[0], Some(TileColor::Orange));
		assert_eq!(paint.zags_mid[1], Some(TileColor::Orange));
		let max = arc_paint_with(Some(zag), Some(zag), ZagMismatchCount::Max);
		assert_eq!(max.zag_mid_count(), 1, "MAX orange vs orange is one squiggle");
		let orange_zag = Tile::with_ring_kinds(6, Player::One, &[(TileColor::Orange, true)], 1, 1);
		let orange_normal = Tile::mono(7, Player::Two, TileColor::Orange, 1, 1);
		let paint = arc_paint(Some(orange_zag), Some(orange_normal));
		assert!(
			matches!(paint.body, ArcBody::Hitch { .. }),
			"zag color is not a match for the orange normal"
		);
		assert_eq!(paint.zag_mid_count(), 1, "one-sided hit still sits on the zag lane");
		assert_eq!(paint.zags_mid[0], Some(TileColor::Orange));
		assert_eq!(paint.zag_from_count(), 0);
		assert_eq!(paint.zag_to_count(), 0);
		let mixed = Tile::with_ring_kinds(
			8,
			Player::One,
			&[(TileColor::Green, false), (TileColor::Orange, true)],
			2,
			1,
		);
		let mixed_one = arc_paint(Some(mixed), None);
		assert_eq!(mixed_one.body, ArcBody::Solid { color: TileColor::Green, thick: false });
		assert_eq!(mixed_one.zag_from_count(), 1);
		assert_eq!(mixed_one.zags_from[0], Some(TileColor::Orange));
		assert_eq!(arc_paint(Some(orange_zag), None).body, ArcBody::Hidden);
		assert_eq!(arc_paint(Some(orange_zag), None).zags_from[0], Some(TileColor::Orange));
		let match_and_zag = Tile::with_ring_kinds(
			9,
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			2,
			1,
		);
		let blue_and_orange =
			Tile::with_rings(10, Player::Two, &[TileColor::Blue, TileColor::Orange], 2, 1);
		let paint = arc_paint(Some(match_and_zag), Some(blue_and_orange));
		assert!(
			matches!(paint.body, ArcBody::Solid { .. } | ArcBody::Stripes { .. }),
			"hitting zag no longer suppresses the normal match lane: {:?}",
			paint.body
		);
		assert_eq!(paint.zags_mid[0], Some(TileColor::Orange));
		assert_eq!(paint.zag_mid_count(), 1);
		assert_eq!(paint.zag_from_count(), 0);
		assert_eq!(paint.zag_to_count(), 0);
		let blue_only = Tile::mono(12, Player::Two, TileColor::Blue, 1, 1);
		let paint = arc_paint(Some(orange_zag), Some(blue_only));
		assert!(
			matches!(paint.body, ArcBody::Hitch { .. }),
			"zag-only vs other-color normal is a normal hitch"
		);
		assert_eq!(paint.zag_count(), 0, "non-hitting zag is not drawn two-ended");
		let mixed_vs_blue = Tile::with_ring_kinds(
			13,
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			2,
			1,
		);
		let paint = arc_paint(Some(mixed_vs_blue), Some(blue_only));
		assert_eq!(paint.body, ArcBody::Solid { color: TileColor::Blue, thick: true });
		assert_eq!(paint.zag_count(), 0, "non-hitting orange zag is omitted on a match");
		let green = Tile::mono(14, Player::Two, TileColor::Green, 1, 1);
		let paint = arc_paint(Some(mixed_vs_blue), Some(green));
		assert!(
			matches!(paint.body, ArcBody::Hitch { .. }),
			"blue vs green is still a real conflict"
		);
		assert_eq!(paint.zag_count(), 0, "non-hitting zag is omitted on a hitch");
		let bg = Tile::with_rings(15, Player::One, &[TileColor::Blue, TileColor::Green], 2, 1);
		let ot = Tile::with_rings(16, Player::Two, &[TileColor::Orange, TileColor::Teal], 2, 1);
		let paint = arc_paint(Some(bg), Some(ot));
		assert_eq!(
			paint.body,
			ArcBody::Hitch {
				from: [Some(TileColor::Blue), Some(TileColor::Green), None],
				to: [Some(TileColor::Orange), Some(TileColor::Teal), None],
			},
			"diamond halves list unmatched normals only"
		);
		assert_eq!(paint.zag_count(), 0);
		let mixed_hitch = Tile::with_ring_kinds(
			17,
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			2,
			1,
		);
		let paint = arc_paint(Some(mixed_hitch), Some(green));
		match paint.body {
			ArcBody::Hitch { from, to } => {
				assert_eq!(from, [Some(TileColor::Blue), None, None]);
				assert_eq!(to, [Some(TileColor::Green), None, None]);
			}
			other => panic!("expected hitch, got {other:?}"),
		}
		assert_eq!(paint.zag_count(), 0);
		let orange_green_zag = Tile::with_ring_kinds(
			18,
			Player::Two,
			&[(TileColor::Orange, false), (TileColor::Green, true)],
			1,
			1,
		);
		let paint = arc_paint(Some(blue_only), Some(orange_green_zag));
		assert!(
			matches!(paint.body, ArcBody::Hitch { .. }),
			"blue vs orange is a hitch; green zag does not hit blue"
		);
		assert_eq!(paint.zag_count(), 0);
		let two_green = Tile::with_rings(
			19,
			Player::Two,
			&[TileColor::Orange, TileColor::Green, TileColor::Green],
			3,
			1,
		);
		let green_zag_only =
			Tile::with_ring_kinds(20, Player::One, &[(TileColor::Green, true)], 1, 1);
		let paint = arc_paint(Some(green_zag_only), Some(two_green));
		assert!(
			matches!(paint.body, ArcBody::Hitch { .. }),
			"holder's green normal does not match a green zag"
		);
		assert_eq!(paint.zags_mid[0], Some(TileColor::Green));
		assert_eq!(paint.zag_mid_count(), 1);
		assert_eq!(paint.zag_from_count(), 0);
		assert_eq!(paint.zag_to_count(), 0);
		let mixed = Tile::with_ring_kinds(
			21,
			Player::One,
			&[(TileColor::Blue, false), (TileColor::Orange, true)],
			2,
			1,
		);
		let other = Tile::with_ring_kinds(
			22,
			Player::Two,
			&[(TileColor::Green, false), (TileColor::Orange, false)],
			2,
			1,
		);
		let paint = arc_paint(Some(mixed), Some(other));
		assert!(
			matches!(paint.body, ArcBody::Hitch { .. }),
			"other's orange normal does not match mixed's orange zag"
		);
		assert_eq!(paint.zags_mid[0], Some(TileColor::Orange));
		assert_eq!(paint.zag_mid_count(), 1);
	}

	#[test]
	fn satisfied_braid_paints_twisted_strands() {
		let braid = Tile::with_typed_rings(
			1,
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
			1,
			1,
		);
		let cover = Tile::with_rings(2, Player::Two, &[TileColor::Orange, TileColor::Green], 1, 1);
		let paint = arc_paint(Some(braid), Some(cover));
		assert_eq!(
			paint.braid,
			Some(BraidLane::Weave {
				colors: [Some(TileColor::Orange), Some(TileColor::Green), None]
			})
		);
		assert!(
			matches!(paint.body, ArcBody::Solid { .. } | ArcBody::Stripes { .. }),
			"fulfilled braid stacks with the cover's normal match: {:?}",
			paint.body
		);
		assert_eq!(paint.zag_count(), 0);
		let failed = Tile::with_rings(3, Player::Two, &[TileColor::Blue], 1, 1);
		let hitch = arc_paint(Some(braid), Some(failed));
		match hitch.body {
			ArcBody::Hitch { from, to } => {
				assert_eq!(from, [None; 3], "braid slots are not leftover highway");
				assert_eq!(to, [Some(TileColor::Blue), None, None]);
			}
			other => panic!("expected hitch, got {other:?}"),
		}
		assert_eq!(
			hitch.braid,
			Some(BraidLane::Failed {
				from: [Some(TileColor::Orange), Some(TileColor::Green), None],
				to: [None; 3],
			}),
			"one-sided fail weaves only the braid's own colors up to the diamond"
		);
		let one_ended = arc_paint(Some(braid), None);
		assert_eq!(one_ended.body, ArcBody::Hidden);
		assert_eq!(
			one_ended.braid,
			Some(BraidLane::Weave {
				colors: [Some(TileColor::Orange), Some(TileColor::Green), None]
			}),
			"unconnected edge still shows the would-be braid weave"
		);
		let mixed = Tile::with_typed_rings(
			8,
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Normal),
			],
			1,
			1,
		);
		let teal = Tile::mono(9, Player::Two, TileColor::Teal, 1, 1);
		let mixed_paint = arc_paint(Some(mixed), Some(teal));
		match mixed_paint.body {
			ArcBody::Hitch { from, to } => {
				assert_eq!(from, [Some(TileColor::Blue), None, None]);
				assert_eq!(to, [Some(TileColor::Teal), None, None]);
			}
			other => panic!("expected mixed hitch, got {other:?}"),
		}
		assert_eq!(
			mixed_paint.braid,
			Some(BraidLane::Failed {
				from: [Some(TileColor::Orange), Some(TileColor::Green), None],
				to: [None; 3],
			})
		);
		let both_fail = Tile::with_typed_rings(
			10,
			Player::Two,
			&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
			1,
			1,
		);
		assert_eq!(
			arc_paint(Some(braid), Some(both_fail)).braid,
			Some(BraidLane::Failed {
				from: [Some(TileColor::Orange), Some(TileColor::Green), None],
				to: [Some(TileColor::Blue), Some(TileColor::Teal), None],
			}),
			"each side weaves only its own braid colors; they meet at the diamond"
		);
		let braid_zag = Tile::with_typed_rings(
			4,
			Player::One,
			&[
				(TileColor::Orange, RingType::Braid),
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Zag),
			],
			1,
			1,
		);
		let cover3 = Tile::with_rings(
			5,
			Player::Two,
			&[TileColor::Orange, TileColor::Green, TileColor::Blue],
			1,
			1,
		);
		let both = arc_paint(Some(braid_zag), Some(cover3));
		assert!(
			matches!(both.braid, Some(BraidLane::Weave { .. })),
			"satisfied braid stays visible next to a jag"
		);
		assert!(both.has_normal_lane(), "cover normals still match");
		assert_eq!(both.zag_mid_count(), 1);
		let same = Tile::with_typed_rings(
			6,
			Player::One,
			&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
			1,
			1,
		);
		let two_orange = Tile::with_typed_rings(
			7,
			Player::Two,
			&[(TileColor::Orange, RingType::Normal), (TileColor::Orange, RingType::Normal)],
			1,
			1,
		);
		match arc_paint(Some(same), Some(two_orange)).braid {
			Some(BraidLane::Weave { colors }) => {
				assert_eq!(colors, [Some(TileColor::Orange), Some(TileColor::Orange), None]);
				assert_eq!(braid_strand_count(colors), 2);
			}
			other => panic!("expected braid weave, got {other:?}"),
		}
	}

	#[test]
	fn braid_threads_are_one_per_slot_with_old_opposite_sines() {
		let pts = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]];
		let two =
			braid_threads(&pts, 0.5, 1.0, [Some(TileColor::Orange), Some(TileColor::Green), None]);
		assert_eq!(two.len(), 2);
		assert_eq!(two[0].color, TileColor::Orange);
		assert_eq!(two[1].color, TileColor::Green);
		assert_eq!(two[0].pts.len(), 4);
		assert!(two[0].pts[1][1].abs() > 0.2);
		assert!(
			(two[0].pts[1][1] + two[1].pts[1][1]).abs() < 1e-9,
			"two-slot braid is the old +sin / −sin pair"
		);
		let three = braid_threads(
			&pts,
			0.5,
			1.0,
			[Some(TileColor::Orange), Some(TileColor::Green), Some(TileColor::Blue)],
		);
		assert_eq!(three.len(), 3);
		assert_eq!(three[2].color, TileColor::Blue);
		let same =
			braid_threads(&pts, 0.5, 1.0, [Some(TileColor::Orange), Some(TileColor::Orange), None]);
		assert_eq!(same.len(), 2);
		assert!(same.iter().all(|t| t.color == TileColor::Orange));
	}

	#[test]
	fn braid_turns_use_original_conflict_period_not_zag_teeth() {
		let arc = crate::board::ArcEdge {
			circle: 0,
			from: 0,
			to: 1,
			center: [0.0, 0.0],
			radius: 1.0,
			angle_from: 0.0,
			angle_to: 1.2,
		};
		let expected = (arc_length(&arc) / 0.42).clamp(1.2, 3.6);
		assert!((braid_turns(&arc) - expected).abs() < 1e-12);
		assert!((braid_turns(&arc) - zag_teeth(&arc)).abs() > 1.0, "braid is not zag cadence");
		let layout = ViewLayout::from_window(1280.0, 800.0);
		let pts: Vec<[f64; 2]> =
			(0..20).map(|i| [i as f64 * f64::from(layout.scale) * 0.05, 0.0]).collect();
		let turns = braid_turns_along(&pts, layout.scale);
		let expected_along =
			(polyline_length(&pts) / f64::from(layout.scale) / 0.42).clamp(1.2, 3.6);
		assert!((turns - expected_along).abs() < 1e-9);
		assert!(turns <= BRAID_TURNS_MAX);
		assert!(turns >= BRAID_TURNS_MIN);
	}

	#[test]
	fn demo_midgame_has_center_and_mixed_arcs() {
		let game = demo_midgame();
		assert!(game.tile_at(game.board().center()).is_some(), "center must have a tile");
		let mut gray = 0;
		let mut one = 0;
		let mut same = 0;
		let mut hitch = 0;
		let mut multi_color_hitch = 0;
		let mut hitch_with_zag = 0;
		let mut stripes = 0;
		let mut two_ended_stripes = 0;
		let mut stripe_with_zag = 0;
		let mut one_ended_zag_highway = 0;
		let mut one_ended_triple_zag = 0;
		let mut hidden = 0;
		let mut braid_arcs = 0;
		let mut zag_arcs = 0;
		let mut zag_only = 0;
		let mut zag_on_zag = 0;
		let mut grey_no_effect = 0;
		let mut double_zag_tiles = 0;
		let mut single_zag_tiles = 0;
		for id in 0..game.board().node_count() as NodeId {
			if let Some(tile) = game.tile_at(id) {
				let zags = (0..tile.n_rings as usize).filter(|&i| tile.ring_is_zag(i)).count();
				if zags == 1 {
					single_zag_tiles += 1;
				}
				if zags >= 2 {
					double_zag_tiles += 1;
				}
			}
		}
		for arc in game.board().arcs() {
			let from = game.tile_at(arc.from);
			let to = game.tile_at(arc.to);
			let paint = arc_paint_with(from, to, game.rules().zag_mismatch);
			if paint.zag_count() > 0 {
				zag_arcs += 1;
			}
			match (from, to) {
				(Some(_), None) | (None, Some(_)) => {
					if paint.zag_count() > 0 && !matches!(paint.body, ArcBody::Hidden) {
						one_ended_zag_highway += 1;
					}
					if paint.body == ArcBody::Hidden && paint.zag_count() >= 3 {
						one_ended_triple_zag += 1;
					}
				}
				_ => {}
			}
			if let (Some(a), Some(b)) = (from, to) {
				if paint.body == ArcBody::Hidden && paint.zag_count() > 0 {
					assert_eq!(
						paint.zag_from_count() + paint.zag_to_count(),
						0,
						"two-ended SUM zags sit on the center line"
					);
					assert!(paint.zag_mid_count() > 0);
					zag_only += 1;
				}
				if paint.body == ArcBody::Hidden
					&& a.zag_hits_on(b) > 0
					&& b.zag_hits_on(a) > 0
					&& !a.shares_normal(b)
				{
					zag_on_zag += 1;
				}
				if paint.body == ArcBody::Neutral
					&& paint.zag_count() == 0
					&& (a.zag_hits_on(b) == 0 && b.zag_hits_on(a) == 0)
					&& !a.shares_normal(b)
					&& (a.normal_mask() == 0 || b.normal_mask() == 0)
				{
					grey_no_effect += 1;
				}
				if matches!(paint.body, ArcBody::Hitch { .. }) && paint.zag_count() > 0 {
					hitch_with_zag += 1;
				}
				if matches!(paint.body, ArcBody::Solid { .. } | ArcBody::Stripes { .. })
					&& paint.zag_count() > 0
				{
					stripe_with_zag += 1;
				}
			}
			match paint.body {
				ArcBody::Neutral => gray += 1,
				ArcBody::Solid { thick: false, .. } => one += 1,
				ArcBody::Solid { thick: true, .. } => same += 1,
				ArcBody::Hitch { from: cols_a, to: cols_b } => {
					hitch += 1;
					assert!(from.is_some() && to.is_some(), "hitch is two-ended only");
					if let (Some(a), Some(b)) = (from, to) {
						assert!(
							!a.normal_channel_matches(b),
							"hitch is the normal-channel mismatch"
						);
						assert_eq!(cols_a, unique_normals(a));
						assert_eq!(cols_b, unique_normals(b));
						if packed_color_count(cols_a) >= 2 && packed_color_count(cols_b) >= 2 {
							multi_color_hitch += 1;
						}
					}
				}
				ArcBody::Stripes { zag_a, zag_b, .. } => {
					stripes += 1;
					match (from, to) {
						(Some(_), Some(_)) => two_ended_stripes += 1,
						(Some(_), None) | (None, Some(_)) => {}
						(None, None) => panic!("stripes on an empty-empty arc"),
					}
					if zag_a || zag_b {
						stripe_with_zag += 1;
					}
				}
				ArcBody::Hidden => hidden += 1,
			}
			if paint.braid.is_some() {
				braid_arcs += 1;
			}
		}
		assert!(braid_arcs > 0, "need a satisfied-braid arc");
		assert!(gray > 0, "need empty gray arcs");
		assert!(one > 0, "need one-ended colored arcs");
		assert!(same > 0, "need same-color solid arcs");
		assert!(hitch > 0, "need two-ended conflicting hitches");
		assert!(multi_color_hitch > 0, "need a multi-color vs multi-color hitch");
		assert!(
			hitch_with_zag > 0 || stripe_with_zag > 0,
			"independent lanes may draw a hitch or match beside a zag"
		);
		assert!(stripes > 0, "need highway-stripe arcs");
		assert!(two_ended_stripes > 0, "need a two-ended multi-shared-color highway");
		assert!(
			stripe_with_zag > 0 || one_ended_zag_highway > 0,
			"need an undecided highway with a zag strand"
		);
		assert!(one_ended_triple_zag > 0, "need a one-ended triple-zag arc");
		assert!(zag_arcs > 0, "need a firing zag on an arc");
		assert!(hidden > 0, "need a decided zag-only arc (no match line)");
		assert!(zag_only > 0, "need a two-ended zag-only mismatch");
		assert!(zag_on_zag > 0, "need a zag-on-zag edge with no match stroke");
		assert!(grey_no_effect > 0, "need a two-ended grey no-effect edge");
		assert!(single_zag_tiles > 0, "need a single-zag tile");
		assert!(double_zag_tiles > 0, "need a double-zag tile");
		assert_eq!(game.bench(Player::One).len(), 5);
		assert_eq!(game.bench(Player::Two).len(), 5);
	}

	#[test]
	fn left_cluster_draws_zag_only_and_grey_no_effect() {
		let game = demo_left_cluster();
		let board = game.board();
		let mut zag_only_orange_green = 0;
		let mut grey_blue_zag = 0;
		let mut hitch = 0;
		let mut one_ended_potential = 0;
		for arc in board.arcs() {
			let from = game.tile_at(arc.from);
			let to = game.tile_at(arc.to);
			let paint = arc_paint_with(from, to, game.rules().zag_mismatch);
			match (from, to) {
				(Some(a), Some(b)) => {
					let orange_and_green_zag = |t: crate::game::Tile, other: crate::game::Tile| {
						t.has_normal(TileColor::Orange)
							&& other.has_normal(TileColor::Orange)
							&& other.has_color(TileColor::Green)
							&& t.zag_hits_on(other) > 0
					};
					if orange_and_green_zag(a, b) || orange_and_green_zag(b, a) {
						assert!(
							paint.has_normal_lane(),
							"green zag vs orange holder keeps the orange match lane"
						);
						assert!(paint.zag_count() > 0);
						zag_only_orange_green += 1;
					}
					if paint.body == ArcBody::Neutral
						&& paint.zag_count() == 0
						&& a.zag_hits_on(b) == 0
						&& b.zag_hits_on(a) == 0
						&& (a.has_color(TileColor::Blue) || b.has_color(TileColor::Blue))
					{
						grey_blue_zag += 1;
					}
					if matches!(paint.body, ArcBody::Hitch { .. }) {
						hitch += 1;
					}
				}
				(Some(t), None) | (None, Some(t)) => {
					if paint.zag_count() > 0 {
						one_ended_potential += 1;
						assert_eq!(
							paint.zag_count(),
							tile_zag_strokes(t).iter().filter(|c| c.is_some()).count()
						);
					}
				}
				_ => {}
			}
		}
		assert!(
			zag_only_orange_green > 0,
			"left cluster must include the green-zag vs orange-holder edge"
		);
		assert!(grey_blue_zag > 0, "left cluster must include a grey no-effect blue-zag edge");
		assert!(hitch > 0, "left cluster still has a normal-vs-normal hitch");
		assert!(one_ended_potential > 0, "one-ended edges keep potential zags");
	}

	#[test]
	fn hud_strings_are_ascii() {
		let game = demo_midgame();
		let turn = format_turn_line(&game, "human");
		let title = format_title("human", "greedy");
		let header = format_header("human", "greedy", &turn);
		let log = format_log_line("P1 ADD orange w2 d2 at 0", "P2 green gone at 4 (m2 / x2)");
		assert!(is_hud_safe(&title), "{title}");
		assert!(is_hud_safe(&header), "{header}");
		assert!(is_hud_safe(&turn), "{turn}");
		assert!(is_hud_safe(&log), "{log}");
		assert!(is_hud_safe(HELP_TEXT), "{HELP_TEXT}");
		assert!(is_hud_safe(SETUP_HELP_TEXT), "{SETUP_HELP_TEXT}");
		assert!(HELP_TEXT.contains("5 of 9"));
		assert!(HELP_TEXT.contains("1-ring normal"), "{HELP_TEXT}");
		assert!(HELP_TEXT.len() <= 150, "footer must fit one line: {}", HELP_TEXT.len());
		assert!(SETUP_HELP_TEXT.contains("3-braid uses 3 of 6"), "{SETUP_HELP_TEXT}");
		assert!(SETUP_HELP_TEXT.contains("1-slot braid uses 1"), "{SETUP_HELP_TEXT}");
		let braid = Tile::with_typed_rings(
			1,
			Player::One,
			&[
				(TileColor::Green, RingType::Braid),
				(TileColor::Blue, RingType::Braid),
				(TileColor::Orange, RingType::Braid),
			],
			3,
			1,
		);
		let cap = format_setup_cap(&[braid]);
		assert!(is_hud_safe(&cap), "{cap}");
		assert!(cap.contains("braid 3/6"), "{cap}");
		assert!(cap.contains("zag 0/6"), "{cap}");
		assert!(cap.contains("bead 0/6"), "{cap}");
		assert!(SETUP_HELP_TEXT.contains("bead"), "{SETUP_HELP_TEXT}");
		assert!(!header.contains('·'));
		assert!(!turn.contains('·'));
		assert!(turn.len() < 140, "turn line should fit a 1024px window: {turn}");
		assert!(turn.contains("ctl"), "control-win HUD should show on default rules: {turn}");
	}

	#[test]
	fn opening_hud_uses_control_win_and_full_public_deck() {
		let game = Game::new(RuleSet::default(), 1);
		assert!(game.rules().control_win);
		assert!(!game.rules().is_capture_score());
		assert!(!game.rules().center_hold_win);
		assert_eq!(game.bench(Player::One).len(), 11);
		assert_eq!(game.bag_len(Player::One), 16);
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("ctl P1 0/5 0/1 P2 0/5 0/1"), "{turn}");
		assert_eq!(game.control_need(), 5);
		assert_eq!(game.cascade_control_target(), Some(5));
		assert!(turn.contains("P1 light 11/11 bud 7"), "{turn}");
		assert!(turn.contains("P2 dark 11/11 bud 7"), "{turn}");
		assert!(!turn.contains("hold P1"), "{turn}");
		assert!(turn.len() < 140, "turn line should fit a 1024px window: {turn}");
	}

	#[test]
	fn two_phase_hud_shows_prep_and_skip() {
		let game = demo_two_phase_prep();
		let turn = format_turn_line(&game, "human");
		assert!(turn.starts_with("PREP [Space]"), "{turn}");
		assert!(is_hud_safe(&turn), "{turn}");
		let help = help_text_game(&game);
		assert!(help.contains("PREP"), "{help}");
		assert!(help.contains("Space skip"), "{help}");
		assert!(help.contains("MAIN MOVE/SWAP"), "{help}");
		assert!(is_hud_safe(&help), "{help}");
		assert!(help.len() <= 105, "footer must fit 1280px bitmap HUD: {} {help}", help.len());
	}

	#[test]
	fn capture_score_hud_shows_scores_not_control() {
		let mut rules = RuleSet::default();
		rules.objective = crate::game::Objective::CaptureScore;
		let game = Game::empty(rules);
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("score P1 0/6 P2 0/6"), "{turn}");
		assert!(!turn.contains("ctl "), "{turn}");
	}

	#[test]
	fn must_add_hud_names_satisfying_tiles_and_why() {
		use crate::game::MustAdd;
		use crate::pattern::HOME_TOP;

		let mut rules = RuleSet::pattern_pairs();
		rules.must_add = MustAdd::Soft;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		if game.tile_at(HOME_TOP[0]).is_none() {
			let t = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
			game.place_tile(HOME_TOP[0], t);
		}
		let tile = game.alloc_tile(Player::One, TileColor::Green, 1, 1);
		game.set_bench(Player::One, vec![tile]);
		game.set_current(Player::One);
		assert!(game.must_add_binds(), "ordinary 1-ring home ADD should bind");
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("MUST ADD"), "{turn}");
		assert!(turn.contains("surviving"), "{turn}");
		assert!(is_hud_safe(&turn), "{turn}");
		let help = help_text(game.rules());
		assert_eq!(help, PATTERN_PAIRS_MUST_ADD_HELP);
		assert!(is_hud_safe(&help), "{help}");
		assert!(help.len() <= 120, "{}", help.len());
		let two = {
			let mut g = game.clone();
			g.set_turn_mode(TurnMode::TwoPhase);
			g
		};
		let two_help = help_text_game(&two);
		assert!(two_help.contains("MUST ADD") || two_help.contains("surviving"), "{two_help}");
		assert!(is_hud_safe(&two_help), "{two_help}");
	}

	#[test]
	fn pattern_pairs_hud_and_overlay_distinguish_gap_from_legal() {
		assert!(is_hud_safe(PATTERN_PAIRS_HELP), "{PATTERN_PAIRS_HELP}");
		assert!(PATTERN_PAIRS_HELP.len() <= 110, "{}", PATTERN_PAIRS_HELP.len());
		let game = demo_pattern_pairs_two_way();
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("pairs 3/4"), "{turn}");
		assert!(!turn.contains("ctl "), "{turn}");
		assert!(!turn.contains("score P1"), "{turn}");
		assert!(is_hud_safe(&turn), "{turn}");
		let help = help_text_game(&game);
		assert!(help.contains("printed circle") || help.contains("pairs"), "{help}");
		let ov = pattern_overlay(&game).unwrap();
		assert!(ov.geometric_gaps.contains(&4) && ov.geometric_gaps.contains(&8));
		assert!(ov.legal_finishes.is_empty());
		assert_eq!(help_text(game.rules()), PATTERN_PAIRS_HELP);
	}

	#[test]
	fn pattern_book_hud_lists_the_three_cards_before_and_during_play() {
		let game = demo_pattern_book_draft();
		let help = help_text(game.rules());
		assert!(is_hud_safe(&help), "{help}");
		assert!(help.contains("constellation/crescent/twins"), "{help}");
		assert!(help.len() <= 110, "{}", help.len());
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("book "), "{turn}");
		assert!(turn.contains("constellation"), "{turn}");
		assert!(is_hud_safe(&turn), "{turn}");
		let line = format_book_line(game.rules()).unwrap();
		assert!(is_hud_safe(&line), "{line}");
		for family in crate::pattern::Family::ALL {
			assert!(is_hud_safe(family.glyph()), "{}", family.id());
			assert!(family.glyph().chars().all(|c| c.is_ascii() && !c.is_ascii_control()));
		}
		let mut two = demo_pattern_book_draft();
		two.set_turn_mode(crate::game::TurnMode::TwoPhase);
		let two_help = help_text_game(&two);
		assert!(is_hud_safe(&two_help), "{two_help}");
		assert!(two_help.contains("Win: complete any shown card"), "{two_help}");
		assert!(two_help.len() <= 105, "{}", two_help.len());
		let win = demo_pattern_book_win();
		assert!(matches!(
			win.status(),
			crate::game::GameStatus::Won { reason: crate::game::EndReason::Pattern, .. }
		));
		let ov = pattern_overlay(&win).expect("overlay");
		assert!(ov.winning.contains(&1) && ov.winning.contains(&24), "{ov:?}");
	}

	#[test]
	fn pattern_finish_hold_and_double_hud_and_overlay() {
		assert!(is_hud_safe(PATTERN_HOLD_HELP), "{PATTERN_HOLD_HELP}");
		assert!(PATTERN_HOLD_HELP.len() <= 120, "{}", PATTERN_HOLD_HELP.len());
		assert!(is_hud_safe(PATTERN_DOUBLE_HELP), "{PATTERN_DOUBLE_HELP}");
		assert!(PATTERN_DOUBLE_HELP.len() <= 110, "{}", PATTERN_DOUBLE_HELP.len());

		let hold = demo_pattern_finish_hold();
		assert!(hold.pattern_hold().is_some(), "armed hold");
		let turn = format_turn_line(&hold, "human");
		assert!(turn.contains("hold"), "{turn}");
		assert!(is_hud_safe(&turn), "{turn}");
		assert_eq!(help_text(hold.rules()), PATTERN_HOLD_HELP);
		let ov = pattern_overlay(&hold).unwrap();
		assert!(ov.hold_sites.contains(&1) && ov.hold_sites.contains(&4), "{ov:?}");
		assert!(ov.circle.contains(&1) && ov.circle.contains(&9), "{ov:?}");

		let dbl = demo_pattern_finish_double();
		assert!(matches!(
			dbl.status(),
			crate::game::GameStatus::Won {
				winner: Player::One,
				reason: crate::game::EndReason::DoublePattern
			}
		));
		assert_eq!(
			dbl.pattern_report().and_then(|r| r.double_kind()),
			Some(crate::pattern::DoubleKind::SingleCircle)
		);
		assert_eq!(help_text(dbl.rules()), PATTERN_DOUBLE_HELP);
		let ov = pattern_overlay(&dbl).unwrap();
		assert!(ov.winning.contains(&4) && ov.winning.contains(&8), "all winning masks {ov:?}");
		assert!(ov.hold_sites.is_empty());
	}

	#[test]
	fn hud_shows_the_ratcheted_cascade_control_target() {
		use crate::game::BudgetToken;

		let mut game = Game::empty(RuleSet::default());
		let center = game.board().center();
		let inner = game.board().inner_ring().to_vec();
		let p1 = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(center, p1);
		for &node in inner.iter().take(3) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		game.set_budget_tokens(Player::One, Vec::new());
		game.set_budget_tokens(Player::Two, Vec::new());
		assert_eq!(game.total_material(Player::One), 4);
		assert_eq!(game.control_need(), 4);
		assert_eq!(game.cascade_control_target(), Some(4));
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("ctl P1 4/4 0/1 P2 0/4 0/1"), "{turn}");
		assert!(turn.len() < 140, "turn line should fit a 1024px window: {turn}");
		let extra = game.alloc_tile(Player::Two, TileColor::Orange, 1, 1);
		game.set_bench(Player::Two, vec![extra]);
		game.set_budget_tokens(Player::Two, vec![BudgetToken::Blank]);
		assert_eq!(game.max_material(), 4.max(1));
		assert_eq!(game.control_need(), 4, "HUD target must not rise with recovered material");
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("ctl P1 4/4 0/1 P2 0/4 0/1"), "{turn}");
	}

	#[test]
	fn hud_shows_opening_double_pending() {
		let game = Game::empty(RuleSet::default());
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("open-2"), "pending 2-2-1-1 opening: {turn}");
		let mut off_rules = RuleSet::default();
		off_rules.opening_double = false;
		let off = format_turn_line(&Game::empty(off_rules), "human");
		assert!(!off.contains("open-2"), "{off}");
	}

	#[test]
	fn hud_shows_active_and_banked_extra_turns() {
		let (mut game, dest) = crate::game::Game::cascade_turn_gain_mover_add_drop();
		let turn = format_turn_line(&game, "human");
		assert!(!turn.contains("+turn"), "{turn}");
		assert!(!turn.contains("bank"), "{turn}");
		game.apply(crate::game::Action::Add { bench_index: 0, node: dest }).unwrap();
		assert!(game.extra_turn_active());
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("+turn"), "active extra turn: {turn}");
		assert!(turn.len() < 160, "turn line should still fit: {turn}");

		let (mut opp, extra) = crate::game::Game::cascade_turn_gain_drop_position(3, 5);
		opp.apply(crate::game::Action::Claim { node: extra }).unwrap();
		assert_eq!(opp.extra_turns(crate::game::Player::Two), 1);
		let turn = format_turn_line(&opp, "human");
		assert!(turn.contains("bank P2+1"), "banked extra turn: {turn}");
		assert!(!turn.contains("+turn"), "{turn}");
	}

	#[test]
	fn opening_hud_shows_the_11_tile_bench() {
		let mut rules = RuleSet::default();
		rules.deck_size = 27;
		let game = Game::new(rules, 1);
		assert_eq!(game.collection(Player::One).len(), 27);
		assert_eq!(game.bench(Player::One).len(), 11);
		assert_eq!(game.bag_len(Player::One), 16);
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("P1 light 11/11 bud 7"), "{turn}");
		assert!(turn.contains("P2 dark 11/11 bud 7"), "{turn}");
		assert!(turn.len() < 140, "turn line should fit a 1024px window: {turn}");
	}

	#[test]
	fn hud_shows_surplus_tokens_beside_usable_budget() {
		let game = demo_midgame();
		assert_eq!(game.budget(Player::One), 5);
		assert_eq!(game.budget_surplus(Player::One), 4);
		assert_eq!(game.budget(Player::Two), 5);
		assert_eq!(game.budget_surplus(Player::Two), 3);
		let turn = format_turn_line(&game, "human");
		assert!(turn.contains("P1 light 5/11 bud 5+4"), "{turn}");
		assert!(turn.contains("P2 dark 5/11 bud 5+3"), "{turn}");
		assert!(turn.len() < 140, "turn line should fit a 1024px window: {turn}");
	}

	#[test]
	fn parallel_strands_are_constant_offset() {
		let pts = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]];
		let (a, b) = parallel_strands(&pts, 0.5);
		assert_eq!(a.len(), 4);
		assert!((a[1][1] - 0.5).abs() < 1e-9);
		assert!((b[1][1] + 0.5).abs() < 1e-9);
		assert!((a[0][1] - a[2][1]).abs() < 1e-9);
	}

	#[test]
	fn hitch_glyph_is_a_compact_diamond() {
		let zag_rise = 2.0 * f64::from(ZAG_AMP_UNITS);
		let zag_run = ZAG_TOOTH_UNITS * 0.5;
		assert!(
			(DIAMOND_SLOPE - zag_rise / zag_run).abs() < 1e-12,
			"diamond slope {} != zag tooth {}",
			DIAMOND_SLOPE,
			zag_rise / zag_run
		);
		let d = conflict_diamond([0.0, 0.0], [1.0, 0.0], [0.0, 1.0], 1.0);
		assert!((d.along_from[0] + 1.0).abs() < 1e-9);
		assert!((d.along_to[0] - 1.0).abs() < 1e-9);
		assert!((d.left[1] - DIAMOND_SLOPE).abs() < 1e-9);
		assert!((d.right[1] + DIAMOND_SLOPE).abs() < 1e-9);
		assert!(d.left[1].abs() < d.along_to[0], "diamond must be longer along the arc");
		let from = diamond_from_path(&[d.along_from], &d);
		let to = diamond_to_path(&[d.along_to], &d);
		let near =
			|p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9;
		assert!(from.iter().copied().any(|p| near(p, d.left)), "from wrap misses left vertex");
		assert!(to.iter().copied().any(|p| near(p, d.right)), "to wrap misses right vertex");
		assert!(near(*from.last().expect("from wrap"), d.along_to), "halves must meet at along_to");
		assert!(near(to[0], d.along_from), "halves must meet at along_from");
		assert!(!from.iter().copied().any(|p| near(p, d.right)), "from wrap must stay on one side");
		assert!(
			!to.iter().copied().any(|p| near(p, d.left)),
			"to wrap must stay on the other side"
		);
		let along_r = [d.along_from, d.along_to]
			.iter()
			.map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt())
			.fold(0.0, f64::max);
		let across_r = [d.left, d.right]
			.iter()
			.map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt())
			.fold(0.0, f64::max);
		assert!(along_r < 1.01, "diamond escaped along radius: {along_r}");
		assert!(across_r < along_r * 0.4, "diamond should stay skinny across the arc");
		let left_off = diamond_bundle_offsets(2, 0.12, 1.0);
		let right_off = diamond_bundle_offsets(2, 0.12, -1.0);
		assert_eq!(left_off[0], 0.0, "lane 0 is the single diamond centerline");
		assert_eq!(right_off[0], 0.0, "both halves share one diamond");
		assert!(left_off[1] > 0.0 && right_off[1] < 0.0, "extra colors pack outside, not inward");
		let lane = hitch_leftover_lane(0.12, 0.05, 0.04, 0.03);
		assert!(lane > 0.05 + 0.02 + 0.015, "leftover lane clears the weave envelope");
		let beside = diamond_leftover_offsets(1, lane, 1.0);
		assert!(beside[0] > 0.0, "leftover beside a braid weave sits outside the centerline");
		let a = offset_polyline(&from, left_off[0]);
		let b = offset_polyline(&from, left_off[1]);
		assert_eq!(a.len(), b.len());
		let sep = a
			.iter()
			.zip(&b)
			.map(|(p, q)| polyline_dist(*p, *q))
			.fold(f64::INFINITY, f64::min);
		assert!(sep > 0.1, "bundle stripes should stay parallel, sep={sep}");
		let frame = midpoint_frame(&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]]);
		assert_eq!(frame.index, 2);
		assert!((frame.mid[0] - 2.0).abs() < 1e-9);
		let half = shorten_polyline_end(&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]], 0.5);
		assert!((half[half.len() - 1][0] - 2.5).abs() < 1e-9);
		let layout = ViewLayout::from_window(1280.0, 800.0);
		assert!(
			layout.hitch_r >= HITCH_RADIUS_MIN_PX,
			"diamond must stay readable at board scale (r={})",
			layout.hitch_r
		);
		let across = diamond_across(f64::from(layout.hitch_r));
		assert!(across < f64::from(layout.hitch_r) * 0.4, "across={across}");
		assert!(
			layout.hitch_r < 14.0,
			"along-arc half-length must stay compact (r={})",
			layout.hitch_r
		);
	}

	#[test]
	fn zigzag_alongside_stays_tight_to_the_path() {
		let pts: Vec<[f64; 2]> = (0..80).map(|i| [i as f64 * 0.05, 0.0]).collect();
		let amp = 0.04;
		let zig = zigzag_alongside(&pts, 0.0, amp, 4.0);
		assert_eq!(zig.len(), 9, "4 teeth → 8 corners + close");
		let max_dev = zig.iter().map(|p| p[1].abs()).fold(0.0, f64::max);
		assert!(max_dev <= amp + 1e-9, "zag departed from the path: {max_dev} > {amp}");
		assert!(zig.iter().any(|p| p[1].abs() > amp * 0.5));
		assert!(
			zig.windows(3).any(|w| {
				let v1 = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
				let v2 = [w[2][0] - w[1][0], w[2][1] - w[1][1]];
				let cr = v1[0] * v2[1] - v1[1] * v2[0];
				cr.abs() > 1e-6
			}),
			"sharp zags must turn at corners, not stay collinear"
		);
		let side = zigzag_alongside(&pts, 0.2, amp, 4.0);
		let mean_y: f64 = side.iter().map(|p| p[1]).sum::<f64>() / side.len() as f64;
		assert!(mean_y > 0.1, "alongside zag should sit beside the path, got mean {mean_y}");
		let ring = zigzag_circle([0.0, 0.0], 10.0, 0.4, 16, 96);
		assert_eq!(ring.len(), 33, "16 teeth → 32 corners plus close");
		assert!((ring[0][0] - ring[ring.len() - 1][0]).abs() < 1e-9);
		let rs: Vec<f64> = ring.iter().map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt()).collect();
		let rmin = rs.iter().copied().fold(f64::INFINITY, f64::min);
		let rmax = rs.iter().copied().fold(0.0, f64::max);
		assert!(rmax - rmin <= 0.8 + 1e-6, "tile zag amplitude too wide: {}", rmax - rmin);
		let turn = (0..ring.len() - 2)
			.map(|i| {
				let a = ring[i];
				let b = ring[i + 1];
				let c = ring[i + 2];
				let v1 = [b[0] - a[0], b[1] - a[1]];
				let v2 = [c[0] - b[0], c[1] - b[1]];
				(v1[0] * v2[1] - v1[1] * v2[0]).abs()
			})
			.fold(0.0, f64::max);
		assert!(turn > 0.5, "tile zag corners must be angular, max cross={turn}");
	}

	#[test]
	fn capture_marks_sit_in_the_bottom_ring_notch() {
		let r = 22.0;
		let draw = TileRingDraw::for_radius(r);
		let tile = [0.0, 0.0];
		for n in 1..=3u8 {
			let notch = tile_ring_notch(n);
			assert!(notch > 1.0 && notch < 1.6, "notch should be ~60–80°, n={n} rad={notch}");
			let ring = tile_ring_arc([0.0, 0.0], 10.0, CAPTURE_DOWN_BEVY, notch, 64);
			assert!(ring.len() > 8, "open ring needs the C span");
			let first = ring.first().copied().unwrap();
			let last = ring.last().copied().unwrap();
			let close = (first[0] - last[0]).hypot(first[1] - last[1]);
			assert!(close > 4.0, "C-ring must stay open at the bottom, gap={close}");
			let mid = down_angle(CAPTURE_DOWN_BEVY);
			for p in &ring {
				let ang = (p[1] as f32).atan2(p[0] as f32);
				assert!(
					ang_dist(ang, mid) > notch * 0.5 - 0.08,
					"ring must not enter the notch, p={p:?}"
				);
			}
			let mark_r = draw.capture_mark_r(r, n);
			assert!(mark_r > 1.4, "marks stay readable at board scale, n={n} r={mark_r}");
			assert!(
				mark_r <= r * 0.11 + 1e-4,
				"a single mark cannot balloon into the center, n={n} r={mark_r}"
			);
			for i in 0..n {
				let p = draw.capture_mark_pos(tile, r, i, n, CAPTURE_DOWN_BEVY);
				let dist = p[0].hypot(p[1]);
				assert!(dist < r - mark_r * 0.1, "mark {i}/{n} must stay inside the tile, {p:?}");
				assert!(dist > r * 0.4, "mark {i}/{n} must leave the center free, dist={dist}");
				let ang = p[1].atan2(p[0]);
				assert!(
					ang_dist(ang, mid) < notch * 0.5,
					"mark {i}/{n} must sit in the notch, ang={ang}"
				);
				let poly = draw.capture_mark_poly(tile, r, i, n, CAPTURE_DOWN_BEVY, true);
				assert!(poly.len() > 6, "warped triangle is a sampled polygon");
				let tip = poly[0];
				let d_tip = tip[0].hypot(tip[1]);
				assert!(d_tip < dist, "triangle tip must point toward the tile center");
			}
		}
		let side = draw.capture_mark_poly(tile, r, 0, 3, CAPTURE_DOWN_BEVY, true);
		let frame = draw.capture_mark_frame(tile, r, 0, 3, CAPTURE_DOWN_BEVY).unwrap();
		let tip = side[0];
		let vx = tip[0] - frame.0[0];
		let vy = tip[1] - frame.0[1];
		let down = CAPTURE_DOWN_BEVY;
		let cross = vx * down[1] - vy * down[0];
		assert!(
			cross.abs() > 1.0,
			"a side triangle must rotate with the arc, not point straight up, cross={cross}"
		);
		let layout = ViewLayout::from_window(1280.0, 800.0);
		let bead = arc_bead_radius(layout.arc_width);
		assert!(
			bead < layout.arc_width * 0.8,
			"arc beads must sit on the stroke (bead={bead} arc={})",
			layout.arc_width
		);
		assert!(bead < 4.0, "arc beads must not dominate the edge, got {bead}");
		let pinch = bead_pinch(bead);
		assert!(
			pinch >= 1.1,
			"pinch must cover a pixel at board scale so the chain stays connected, pinch={pinch}"
		);
		assert!(pinch < bead, "pinch must be thinner than the swell");
	}

	#[test]
	fn emblem_notch_opens_the_top_of_the_ring() {
		use crate::game::{Emblem, Player, Tile, TileColor};
		let r = 22.0;
		let draw = TileRingDraw::for_radius(r);
		let moon =
			Tile::mono(1, Player::One, TileColor::Green, 1, 2).with_emblem(Emblem::CrescentMoon);
		let zs = Tile::mono(1, Player::One, TileColor::Orange, 1, 2).with_emblem(Emblem::TwoZagZs);
		let plain = Tile::mono(1, Player::One, TileColor::Blue, 1, 2);
		let down = CAPTURE_DOWN_BEVY;
		let up = [-down[0], -down[1]];
		let moon_notches = tile_notches(moon, down);
		assert_eq!(moon_notches.len(), 2, "capture bottom + emblem top");
		assert_eq!(tile_notches(plain, down).len(), 1, "no-emblem tiles keep a full top");
		let spans = ring_open_spans(&moon_notches);
		assert_eq!(spans.len(), 2);
		let rims = tile_ring_notched([0.0, 0.0], 10.0, &moon_notches, 64);
		assert_eq!(rims.len(), 2);
		for rim in &rims {
			assert!(rim.len() > 8);
			for p in rim {
				let ang = (p[1] as f32).atan2(p[0] as f32);
				assert!(
					ang_dist(ang, down_angle(up)) > TILE_EMBLEM_NOTCH * 0.5 - 0.08,
					"ring must not enter the emblem notch, p={p:?}"
				);
			}
		}
		let glyph = draw.emblem_glyph(Emblem::CrescentMoon, [0.0, 0.0], r, up);
		assert_eq!(glyph.fills.len(), 2, "bowl strip plus a filled dot");
		assert!(glyph.strokes.is_empty(), "crescent is filled, not stroked");
		let poly = draw.crescent_poly([0.0, 0.0], r, up);
		assert!(poly.len() > 12, "crescent is a two-circle bowl");
		let tris = draw.crescent_tris([0.0, 0.0], r, up);
		assert!(tris.len() > 16, "crescent is a C strip, not a fan-filled disc");
		let mut dist_sum = 0.0f32;
		let mut min_x = f32::INFINITY;
		let mut max_x = f32::NEG_INFINITY;
		let mut min_y = f32::INFINITY;
		let mut max_y = f32::NEG_INFINITY;
		let mut max_hyp = 0.0f32;
		let mut back_y = f32::INFINITY;
		for p in &poly {
			let hyp = p[0].hypot(p[1]);
			dist_sum += hyp;
			max_hyp = max_hyp.max(hyp);
			assert!(p[1] > 0.0, "crescent sits at the top of the tile in Bevy coords");
			min_x = min_x.min(p[0]);
			max_x = max_x.max(p[0]);
			min_y = min_y.min(p[1]);
			max_y = max_y.max(p[1]);
			if p[1] < back_y {
				back_y = p[1];
			}
		}
		assert!(dist_sum / poly.len() as f32 > r * 0.4);
		assert!(max_hyp < r - 0.2, "crescent stays inside the tile, max={max_hyp} r={r}");
		assert!(
			max_y - min_y > draw.crescent_radius() * 0.85,
			"bowl fills the notch, height={} r={}",
			max_y - min_y,
			draw.crescent_radius()
		);
		assert!(max_x > 0.0 && min_x < 0.0, "bowl is symmetric about the vertical");
		assert!(max_y > back_y + (max_y - min_y) * 0.35, "horns point up, above the bowl back");
		let dot = draw.crescent_dot_poly([0.0, 0.0], r, up);
		assert!(dot.len() > 8, "a small filled dot sits in the opening");
		let (dx, dy) = {
			let n = dot.len() as f32;
			(dot.iter().map(|p| p[0]).sum::<f32>() / n, dot.iter().map(|p| p[1]).sum::<f32>() / n)
		};
		assert!(dx.abs() < r * 0.08, "dot is centered above the bowl, dx={dx}");
		assert!(dy > back_y, "dot sits above the bowl back");
		assert!(dy < max_y + r * 0.05, "dot stays inside the horns, dy={dy} max_y={max_y}");
		for p in &dot {
			assert!(p[0].hypot(p[1]) < r - 0.2, "dot stays inside the tile");
		}
		let zigs = draw.two_zag_z_polys([0.0, 0.0], r, up);
		assert_eq!(zigs.len(), 2);
		assert_eq!(zigs[0].len(), zigs[1].len());
		assert!(zigs[0].len() >= 4, "each zag is an angular polyline");
		let d0 = [zigs[1][0][0] - zigs[0][0][0], zigs[1][0][1] - zigs[0][0][1]];
		for i in 0..zigs[0].len() {
			let d = [zigs[1][i][0] - zigs[0][i][0], zigs[1][i][1] - zigs[0][i][1]];
			assert!(
				(d[0] - d0[0]).abs() < 1e-4 && (d[1] - d0[1]).abs() < 1e-4,
				"zags are identical up to a shared translation, i={i} d={d:?} d0={d0:?}"
			);
		}
		for zig in &zigs {
			let mut min_zx = f32::INFINITY;
			let mut max_zx = f32::NEG_INFINITY;
			let mut min_zy = f32::INFINITY;
			let mut max_zy = f32::NEG_INFINITY;
			for p in zig {
				let hyp = p[0].hypot(p[1]);
				assert!(p[1] > 0.0, "zag glyphs sit at the top, p={p:?}");
				assert!(
					hyp + draw.zag_stroke * 0.5 < r - 0.15,
					"zag stroke stays inside the tile, hyp={hyp} r={r}"
				);
				min_zx = min_zx.min(p[0]);
				max_zx = max_zx.max(p[0]);
				min_zy = min_zy.min(p[1]);
				max_zy = max_zy.max(p[1]);
			}
			assert!(max_zy - min_zy > max_zx - min_zx, "each zag is taller than wide");
		}
		let zs_notches = tile_notches(zs, down);
		assert_eq!(zs_notches.len(), 2);
	}

	#[test]
	fn blocker_and_rosette_glyphs_fit_the_emblem_slot() {
		use crate::game::{Emblem, Player, Tile, TileColor};
		let r = 22.0;
		let draw = TileRingDraw::for_radius(r);
		let down = CAPTURE_DOWN_BEVY;
		let up = [-down[0], -down[1]];
		let wall = Tile::mono(1, Player::One, TileColor::Green, 1, 2).with_emblem(Emblem::Blocker);
		let rose = Tile::mono(1, Player::One, TileColor::Orange, 1, 2).with_emblem(Emblem::Rosette);
		assert_eq!(tile_notches(wall, down).len(), 2);
		assert_eq!(tile_notches(rose, down).len(), 2);
		let blocker = draw.emblem_glyph(Emblem::Blocker, [0.0, 0.0], r, up);
		assert!(blocker.fills.is_empty(), "Blocker is an outlined lattice");
		assert_eq!(blocker.strokes.len(), 3, "diamond outline plus a two-arm cross");
		assert!(blocker.strokes[0].pts.len() > 16, "concave diamond is a sampled outline");
		for stroke in &blocker.strokes {
			for p in &stroke.pts {
				assert!(p[1] > 0.0, "Blocker sits at the top of the tile, p={p:?}");
				assert!(
					p[0].hypot(p[1]) + stroke.width * 0.5 < r - 0.15,
					"Blocker stays inside the tile, p={p:?} r={r}"
				);
			}
		}
		let outline = &blocker.strokes[0].pts;
		let max_n = outline.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
		let min_n = outline.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
		let max_s = outline.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
		let min_s = outline.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
		assert!(max_n - min_n > max_s - min_s, "diamond is taller than wide (upright)");
		let rosette = draw.emblem_glyph(Emblem::Rosette, [0.0, 0.0], r, up);
		assert!(rosette.fills.is_empty(), "Rosette is outlined, unfilled rings");
		assert_eq!(rosette.strokes.len(), 8, "eight generating circles");
		for stroke in &rosette.strokes {
			assert!(stroke.pts.len() >= 16, "each ring is a sampled circle");
			let first = stroke.pts.first().copied();
			let last = stroke.pts.last().copied();
			assert_eq!(first, last, "each ring is a closed polyline");
			for p in &stroke.pts {
				assert!(p[1] > 0.0, "rosette sits at the top, p={p:?}");
				assert!(
					p[0].hypot(p[1]) + stroke.width * 0.5 < r - 0.15,
					"rosette stays inside the tile, p={p:?} r={r}"
				);
			}
		}
	}

	#[test]
	fn character_fit_radius_stays_inside_the_innermost_ring() {
		use crate::game::{Emblem, Player, RingType, Tile, TileColor};
		let r = 22.0;
		let draw = TileRingDraw::for_radius(r);
		let three = Tile::with_typed_rings(
			1,
			Player::One,
			&[
				(TileColor::Green, RingType::Normal),
				(TileColor::Blue, RingType::Normal),
				(TileColor::Orange, RingType::Zag),
			],
			3,
			2,
		);
		let fit = draw.character_fit_radius(three, r);
		let inner = draw.ring_radius(r, 2);
		assert!(fit > 2.0, "preview medallion needs some air, fit={fit}");
		assert!(
			fit < inner,
			"character must sit inside the innermost ring, fit={fit} inner={inner}"
		);
		let moon = three.with_emblem(Emblem::CrescentMoon);
		let moon_fit = draw.character_fit_radius(moon, r);
		assert!(moon_fit <= fit + 1e-4, "emblem shrinks or keeps the inner-ring bound");
		let one = Tile::mono(2, Player::Two, TileColor::Teal, 1, 1).with_emblem(Emblem::Blocker);
		let one_fit = draw.character_fit_radius(one, r);
		let outer = draw.ring_radius(r, 0);
		assert!(one_fit < outer, "1-ring emblem tile still keeps art inside the ring");
		let close_r = 330.0;
		let close = TileRingDraw::for_radius(close_r);
		let blob = close.capture_mark_r(close_r, 1);
		assert!(blob <= close_r * 0.11 + 1e-3, "close-up 1-marks stay capped, r={blob}");
		assert!(blob > close_r * 0.05, "capped 1-marks remain visible, r={blob}");
		assert!(draw.crescent_radius() < draw.gap * 1.15, "emblem slot is smaller than a ring gap");
	}

	#[test]
	fn bead_chain_swells_but_never_breaks() {
		let half_w = 1.5;
		let pinch = 0.5;
		let period = 8.0;
		let min = bead_half_width_at(0.0, period, half_w, pinch);
		let max = bead_half_width_at(period * 0.5, period, half_w, pinch);
		assert!((min - pinch).abs() < 1e-9, "phase 0 is a pinch, min={min}");
		assert!((max - half_w).abs() < 1e-9, "phase π is a swell, max={max}");
		let line: Vec<[f64; 2]> = (0..=40).map(|i| [f64::from(i), 0.0]).collect();
		let tris = bead_chain_triangles(&line, period, half_w, pinch);
		assert!(tris.len() > 16, "connected chain is one ribbon, not separate spindles");
		let mut min_w = f64::INFINITY;
		let mut max_w = 0.0f64;
		for t in 0..40 {
			let w = bead_half_width_at(f64::from(t), period, half_w, pinch);
			min_w = min_w.min(w);
			max_w = max_w.max(w);
		}
		assert!(min_w >= pinch - 1e-9, "pinch points still have width, min_w={min_w}");
		assert!(max_w <= half_w + 1e-9);
		let ring = bead_chain_ring([0.0, 0.0], 10.0, 12, half_w, pinch, 96);
		assert!(ring.len() > 24, "tile ring is one closed chain");
	}

	#[test]
	fn node_marks_follow_team_spawn_and_the_board_spec() {
		use crate::game::{Game, RuleSet};
		let cd = Game::new(RuleSet::capture_d(), 300);
		// Each team's zone is on its own side: P1 (bottom bench) bottom.
		assert_eq!(node_mark(&cd, 19), NodeMark::TeamSpawn(Player::One));
		assert_eq!(node_mark(&cd, 17), NodeMark::TeamSpawn(Player::One));
		assert_eq!(node_mark(&cd, 7), NodeMark::TeamSpawn(Player::Two));
		let mut far = RuleSet::capture_d();
		far.team_spawn_far = true;
		let legacy = Game::new(far, 300);
		assert_eq!(node_mark(&legacy, 7), NodeMark::TeamSpawn(Player::One));
		assert_eq!(node_mark(&cd, 2), NodeMark::Plain, "open spawn outside both zones");
		assert_eq!(node_mark(&cd, 0), NodeMark::Center);
		let ctl = Game::new(RuleSet::default(), 300);
		assert_eq!(node_mark(&ctl, 2), NodeMark::OpenSpawn);
		assert_eq!(node_mark(&ctl, 7), NodeMark::Plain);
	}

	#[test]
	fn graveyard_sections_show_shared_or_per_player_piles() {
		use crate::game::{Game, RuleSet, TileColor};
		let t = |id| Tile::mono(id, Player::One, TileColor::Green, 1, 0);
		let ctl = Game::new(RuleSet::default(), 1);
		let off = graveyard_sections(&ctl);
		assert_eq!(off.len(), 1);
		assert!(!off[0].live);
		assert_eq!(off[0].count_label(), "off");
		let mut cd = Game::new(RuleSet::capture_d(), 1);
		cd.push_graveyard_for_test(Player::One, t(900));
		cd.push_graveyard_for_test(Player::Two, t(901));
		let shared = graveyard_sections(&cd);
		assert_eq!(shared.len(), 1, "one shared pile");
		assert_eq!(shared[0].title, "GRAVEYARD");
		assert_eq!(shared[0].count_label(), "2");
		assert_eq!(shared[0].tiles.iter().map(|t| t.id).collect::<Vec<_>>(), vec![900, 901]);
		let mut rules = RuleSet::default();
		rules.graveyard = true;
		let mut per = Game::new(rules, 1);
		per.push_graveyard_for_test(Player::One, t(902));
		let s = graveyard_sections(&per);
		assert_eq!(s.len(), 2);
		assert_eq!(s[0].title, "P2 GRAVEYARD");
		assert_eq!(s[1].title, "P1 GRAVEYARD");
		assert_eq!(s[1].count_label(), "1");
	}

	/// The graveyard panel must not overlap any other element: benches,
	/// budget token piles (even long ones), the board, the HUD band, the
	/// footer, or the capture freeze-frame column.
	#[test]
	fn graveyard_panel_overlaps_nothing() {
		let overlap =
			|a: [f32; 4], b: [f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
		let disc = |c: [f32; 2], r: f32| [c[0] - r, c[1] - r, c[0] + r, c[1] + r];
		for (w, h) in
			[(1280.0, 900.0), (1024.0, 728.0), (1920.0, 1080.0), (800.0, 600.0), (390.0, 844.0)]
		{
			let l = ViewLayout::from_window(w, h);
			for sections in [1usize, 2] {
				for s in 0..sections {
					let rect = l.graveyard_section_rect(s, sections);
					assert!(rect[3] > rect[1] + 40.0, "{w}x{h}: section too short {rect:?}");
					assert!(rect[3] <= l.hud_world_bottom(), "{w}x{h}: panel under the HUD");
					assert!(rect[1] >= l.help_world_top(), "{w}x{h}: panel under the footer");
					let board = [
						l.origin_x - l.visual_radius(),
						l.board_bottom(),
						l.origin_x + l.visual_radius(),
						l.board_top(),
					];
					assert!(!overlap(rect, board), "{w}x{h}: panel overlaps the board");
					for p in [Player::One, Player::Two] {
						for i in 0..l.n_deck_slots {
							let b = disc(l.bench_pos(p, i, l.n_deck_slots), l.bench_tile_radius);
							assert!(!overlap(rect, b), "{w}x{h}: panel overlaps {p:?} bench {i}");
						}
						for len in [1usize, 7, 12, 30] {
							for i in 0..len {
								let t = disc(l.budget_stack_pos(p, i, len), l.bench_tile_radius);
								assert!(
									!overlap(rect, t),
									"{w}x{h}: panel overlaps {p:?} token {i}/{len}"
								);
							}
						}
					}
					assert!(
						!overlap(rect, l.history_bar_rect()),
						"{w}x{h}: panel overlaps the history bar"
					);
					if sections == 2 && s == 1 {
						let above = l.graveyard_section_rect(0, 2);
						assert!(above[1] > rect[3], "{w}x{h}: sections touch");
					}
					// Header, badge, grid and hint stay inside the section.
					let head = l.graveyard_header_rect(s, sections);
					let grid = l.graveyard_grid_rect(s, sections);
					assert!(head[1] >= rect[1] && head[3] <= rect[3]);
					assert!(grid[3] <= head[1] && grid[1] >= rect[1], "{w}x{h}: grid {grid:?}");
					let (bc, br) = l.graveyard_badge(s, sections);
					assert!(
						bc[0] + br <= rect[2] && bc[1] - br >= head[1] && bc[1] + br <= head[3]
					);
				}
			}
		}
	}

	/// Lower-left history bar: inside the window, clear of benches, piles,
	/// board, graveyard and footer.
	#[test]
	fn history_bar_sits_lower_left_and_overlaps_nothing() {
		let overlap =
			|a: [f32; 4], b: [f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
		let disc = |c: [f32; 2], r: f32| [c[0] - r, c[1] - r, c[0] + r, c[1] + r];
		for (w, h) in
			[(1280.0, 900.0), (1024.0, 728.0), (1920.0, 1080.0), (800.0, 600.0), (390.0, 844.0)]
		{
			let l = ViewLayout::from_window(w, h);
			let bar = l.history_bar_rect();
			assert!(bar[0] >= -w / 2.0 && bar[1] >= l.help_world_top(), "{w}x{h}: {bar:?}");
			assert!(bar[0] < 0.0 && bar[3] < l.origin_y, "{w}x{h}: bar is lower-left");
			let board = [
				l.origin_x - l.visual_radius(),
				l.board_bottom(),
				l.origin_x + l.visual_radius(),
				l.board_top(),
			];
			assert!(!overlap(bar, board), "{w}x{h}: bar overlaps the board");
			for p in [Player::One, Player::Two] {
				for i in 0..l.n_deck_slots {
					let b = disc(l.bench_pos(p, i, l.n_deck_slots), l.bench_tile_radius);
					assert!(!overlap(bar, b), "{w}x{h}: bar overlaps {p:?} bench {i}");
				}
				for len in [1usize, 12, 30] {
					for i in 0..len {
						let t = disc(l.budget_stack_pos(p, i, len), l.bench_tile_radius);
						assert!(!overlap(bar, t), "{w}x{h}: bar overlaps {p:?} token {i}/{len}");
					}
				}
			}
			let back = l.history_back_rect();
			let fwd = l.history_fwd_rect();
			assert!(back[2] < fwd[0], "{w}x{h}: buttons apart");
			assert!(back[2] - back[0] >= 18.0, "{w}x{h}: clickable back button");
		}
	}

	#[test]
	fn history_steps_through_full_and_half_positions_and_back_to_live() {
		use crate::game::{Action, Game, RuleSet};
		let mut game = Game::new(RuleSet::capture_d(), 300);
		let mut h = History::start(&game);
		assert_eq!(h.bar_label(), "LIVE");
		h.back();
		assert!(h.is_live(), "nothing to step back to yet");
		let a = game.legal_actions()[0];
		let half = game.half_position(a).unwrap();
		game.apply(a).unwrap();
		h.record("P1 ADD", Some((half, CaptureLight::default())), &game);
		let a2 = game.legal_actions()[0];
		game.apply(a2).unwrap();
		h.record("P2 ADD", None, &game);
		assert_eq!(h.entries.len(), 4, "start, half, full, full");
		h.back();
		assert_eq!(h.view, Some(2));
		assert_eq!(h.bar_label(), "3/3");
		h.back();
		assert!(h.viewed().unwrap().half);
		assert_eq!(h.bar_label(), "2/3*");
		h.back();
		h.back();
		assert_eq!(h.view, Some(0), "clamps at the start");
		h.forward();
		h.forward();
		h.forward();
		assert!(h.is_live(), "forward past the last stored step resumes live");
		let _ = Action::Pass;
	}

	#[test]
	fn route_polyline_follows_the_arcs() {
		use crate::game::{Action, Game, RuleSet};
		let mut game = Game::new(RuleSet::capture_d(), 300);
		let mut traced = 0;
		for _ in 0..40 {
			if game.status().is_over() {
				break;
			}
			if let Some(Action::Move { from, to }) =
				game.legal_actions().into_iter().find(|a| matches!(a, Action::Move { .. }))
			{
				let route = game.move_path(from, to).unwrap();
				let pts = route_polyline(game.board(), from, &route);
				let d = |a: [f64; 2], b: [f64; 2]| {
					((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
				};
				assert!(d(pts[0], game.board().position(from)) < 1e-6);
				assert!(d(*pts.last().unwrap(), game.board().position(to)) < 1e-6, "ends on {to}");
				for w in pts.windows(2) {
					assert!(d(w[0], w[1]) < 0.2, "continuous trace");
				}
				traced += 1;
			}
			let a = game.legal_actions()[0];
			game.apply(a).unwrap();
		}
		assert!(traced > 0);
	}

	#[test]
	fn graveyard_header_font_is_bigger_on_desktop() {
		let l = ViewLayout::from_window(1280.0, 900.0);
		assert!(l.graveyard_font_px() >= 16.0, "{}", l.graveyard_font_px());
		assert!(ViewLayout::from_window(390.0, 844.0).graveyard_font_px() >= 9.0);
	}

	#[test]
	fn long_budget_piles_compress_instead_of_growing_into_the_panel() {
		let l = ViewLayout::from_window(1280.0, 900.0);
		let short =
			l.budget_stack_pos(Player::One, 1, 3)[1] - l.budget_stack_pos(Player::One, 0, 3)[1];
		let long =
			l.budget_stack_pos(Player::One, 1, 40)[1] - l.budget_stack_pos(Player::One, 0, 40)[1];
		assert!(long < short, "long pile packs tighter");
		let last = l.budget_stack_pos(Player::One, 39, 40)[1] - l.p1_bench_y;
		assert!(last <= l.budget_stack_reach() + 0.01);
	}

	#[test]
	fn footer_describes_the_capture_game_and_fits_one_line() {
		let cd = help_text(&RuleSet::capture_d());
		assert!(is_hud_safe(&cd), "{cd}");
		assert!(cd.contains("First to 5 captures wins"), "{cd}");
		assert!(cd.contains("onto your diamond"), "{cd}");
		assert!(cd.contains("RECOVER"), "{cd}");
		assert!(!cd.contains("2-2-1-1"), "stale control-game opening text: {cd}");
		// ~7.5 px per char at 15 px: stays inside a 1280 px window.
		assert!(cd.len() <= 150, "{} chars: {cd}", cd.len());
		let ctl = help_text(&RuleSet::default());
		assert_eq!(ctl, HELP_TEXT, "control runs keep the control footer");
	}

	#[test]
	fn capture_light_keeps_removed_tiles_and_names_the_cause() {
		use crate::game::{Action, Game, RuleSet, TileColor};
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
		let opp = game.alloc_tile(Player::Two, TileColor::Green, 2, 1);
		let opp_id = opp.id;
		game.place_tile(spawn, opp);
		let holder = game.alloc_tile(Player::One, TileColor::Orange, 1, 1);
		game.place_tile(nbs[1], holder);
		let mover = game.alloc_tile(Player::One, TileColor::Blue, 3, 1);
		game.place_tile(from, mover);
		game.set_current(Player::One);
		let action = Action::Move { from, to: land };
		let outcome = game.apply(action).unwrap();
		let light = CaptureLight::from_action(action, &outcome).expect("a capture lights up");
		let lit = light.removed_at(spawn).expect("captured tile stays drawn at its node");
		assert_eq!(lit.id, opp_id);
		assert_eq!(lit.owner, Player::Two, "lit before the flip/route, as it stood");
		assert!(game.tile_at(spawn).is_none(), "the game already removed it");
		assert_eq!(light.cause, vec![land], "the moved tile caused it");
		assert_eq!(light.cause_from, Some(from));
		assert_eq!(light.cause_label, format!("{} MOVE", Player::One.label()));
		let quiet = game.apply(Action::Pass);
		if let Ok(o) = quiet {
			assert!(CaptureLight::from_action(Action::Pass, &o).is_none());
		}
	}

	#[test]
	fn capture_light_strength_rises_pulses_and_ends_at_one_second() {
		assert_eq!(capture_light_strength(-0.1), 0.0);
		assert!(capture_light_strength(0.15) > 0.6);
		assert!(capture_light_strength(0.5) > 0.3);
		assert!(capture_light_strength(0.98) < 0.2);
		assert_eq!(capture_light_strength(CAPTURE_LIGHT_SECS), 0.0);
		assert!((CAPTURE_LIGHT_SECS - 1.0).abs() < 1e-6);
	}

	#[test]
	fn rounded_rect_points_stay_inside_the_rect() {
		let r = [-10.0, -5.0, 30.0, 25.0];
		let pts = rounded_rect_points(r, 6.0);
		assert!(pts.len() >= 8);
		for p in &pts {
			assert!(
				p[0] >= r[0] - 1e-3
					&& p[0] <= r[2] + 1e-3
					&& p[1] >= r[1] - 1e-3
					&& p[1] <= r[3] + 1e-3
			);
		}
		assert!(
			!pts.iter().any(|p| (p[0] - r[0]).abs() < 1e-3 && (p[1] - r[1]).abs() < 1e-3),
			"corner cut"
		);
	}

	#[test]
	fn graveyard_panel_sits_left_of_the_board_between_benches() {
		for (w, h) in
			[(1280.0, 900.0), (1024.0, 728.0), (1920.0, 1080.0), (800.0, 600.0), (390.0, 844.0)]
		{
			let l = ViewLayout::from_window(w, h);
			let slack = 1.0;
			assert!(l.gy_left >= -w / 2.0, "{w}x{h}: panel off-screen");
			assert!(l.gy_right - l.gy_left >= GRAVEYARD_PANEL_MIN_PX - 0.01);
			assert!(
				l.origin_x - l.visual_radius() >= l.gy_right + slack,
				"{w}x{h}: board overlaps graveyard (board_left={} gy_right={})",
				l.origin_x - l.visual_radius(),
				l.gy_right
			);
			assert!(l.origin_x + l.visual_radius() <= w / 2.0 + slack, "{w}x{h}: board off right");
			assert!(l.graveyard_top() < l.p2_bench_bottom(), "{w}x{h}: panel under P2 bench");
			assert!(l.graveyard_bottom() > l.p1_bench_top(), "{w}x{h}: panel under P1 bench");
			// Board centered in the space right of the panel.
			let left_gap = l.origin_x - (l.gy_right + BOARD_GAP_PX);
			let right_gap = (w / 2.0 - SIDE_MARGIN_PX) - l.origin_x;
			assert!((left_gap - right_gap).abs() < 0.5, "{w}x{h}: board not centered");
			for sections in [1usize, 2] {
				for s in 0..sections {
					let rect = l.graveyard_section_rect(s, sections);
					for i in 0..12 {
						let p = l.graveyard_tile_pos(s, sections, i, 12);
						let r = l.graveyard_tile_radius();
						assert!(p[0] - r >= rect[0] - slack && p[0] + r <= rect[2] + slack);
						assert!(
							p[1] - r >= rect[1] - slack && p[1] + r <= rect[3] + slack,
							"{w}x{h} s{s} i{i}"
						);
						assert!(l.in_graveyard_panel(p));
					}
				}
			}
			let a = l.graveyard_tile_pos(0, 1, 0, 4);
			let b = l.graveyard_tile_pos(0, 1, 1, 4);
			assert!(b[0] > a[0] || b[1] < a[1], "oldest first, reading order");
		}
	}

	#[test]
	fn capture_flash_clears_when_the_next_move_has_no_removals() {
		assert!(CaptureFlash::empty().is_empty());
		assert!(!CaptureFlash::empty().highlights_dest(CaptureDest::Tokens));
	}

	#[test]
	fn capture_flash_bench_dest_flips_opponent_tiles_to_mover() {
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
		let opp = game.alloc_tile(Player::Two, TileColor::Green, 2, 1);
		let opp_id = opp.id;
		game.place_tile(spawn, opp);
		let holder = game.alloc_tile(Player::One, TileColor::Orange, 1, 1);
		game.place_tile(nbs[1], holder);
		let mover = game
			.alloc_tile(Player::One, TileColor::Blue, 3, 1)
			.with_capture(crate::game::CaptureMark::Dot);
		game.place_tile(from, mover);
		game.set_current(Player::One);
		let outcome = game.apply(crate::game::Action::Move { from, to: land }).unwrap();
		assert!(outcome
			.removals
			.iter()
			.any(|r| r.tile.id == opp_id && r.tile.owner == Player::Two));
		let flash = CaptureFlash::from_outcome(&outcome);
		assert_eq!(flash.dest, Some(CaptureDest::Bench));
		assert!(
			flash.tiles.iter().any(|t| t.id == opp_id && t.owner == Player::One),
			"freeze-frame must show the flip: {:?}",
			flash.tiles
		);
		assert!(flash.highlights_tile(opp_id, CaptureDest::Bench));
	}

	#[test]
	fn capture_flash_token_dest_keeps_original_owner_on_stored_tile() {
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
		let opp = game.alloc_tile(Player::Two, TileColor::Green, 2, 1);
		let opp_id = opp.id;
		game.place_tile(spawn, opp);
		let holder = game.alloc_tile(Player::One, TileColor::Orange, 1, 1);
		game.place_tile(nbs[1], holder);
		let mover = game
			.alloc_tile(Player::One, TileColor::Blue, 3, 1)
			.with_capture(crate::game::CaptureMark::Triangle);
		game.place_tile(from, mover);
		game.set_current(Player::One);
		let outcome = game.apply(crate::game::Action::Move { from, to: land }).unwrap();
		let flash = CaptureFlash::from_outcome(&outcome);
		assert_eq!(flash.dest, Some(CaptureDest::Tokens));
		assert!(
			flash.tiles.iter().any(|t| t.id == opp_id && t.owner == Player::Two),
			"token freeze-frame keeps the captured face: {:?}",
			flash.tiles
		);
	}
}
