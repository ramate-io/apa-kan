//! Reproducible H2H diagnostics for issues #127 and #139: seed-block checks,
//! engine replay, per-cell summaries, Stage 1 / Stage 3 comparison tables,
//! and Pattern Maker optional-field / fork diagnostics.
//!
//! Long benchmark runs stay out of CI. Tests here cover the seed schedule,
//! schema, summary arithmetic, and a 1–2 seed replay round-trip.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use crate::bench_log::{self, collection_fingerprint, ActionLog, GameLog, SCHEMA_VERSION};
use crate::game::Game;

/// Second `--pairings` entry is offset by this many from `--seed`.
/// `apa-kan-bench` uses `(pairing_index as u64) * 10_000` (see `bench.rs`).
pub const SECOND_PAIRING_OFFSET: u64 = 10_000;
pub const DEFAULT_SEED: u64 = 300;
pub const DEFAULT_GAMES_PER_PAIRING: u32 = 75;
pub const DEFAULT_PAIRINGS: u32 = 2;
pub const LIGHT_NODES: u64 = 33_000;
pub const LIGHT_ITERS: u32 = 650;

/// Expected seeds for one H2H cell. These are **two seed blocks**, not 75
/// verified seat swaps: pairing 0 uses `base..base+games-1` and pairing 1
/// uses `base+10_000..base+10_000+games-1`.
pub fn expected_seeds(base: u64, games: u32, pairings: u32) -> Vec<u64> {
	let mut out = Vec::with_capacity((games as usize) * (pairings as usize));
	for p in 0..pairings {
		let off = u64::from(p).wrapping_mul(SECOND_PAIRING_OFFSET);
		for g in 0..games {
			out.push(base.wrapping_add(off).wrapping_add(u64::from(g)));
		}
	}
	out
}

pub fn seed_block_note() -> &'static str {
	"Seeds 300–374 and 10300–10374 are two seed blocks from pairing_index * 10_000, \
	 not 75 verified seat swaps. Use paired claims only where inputs really match."
}

pub fn load_logs(path: &Path) -> Result<Vec<GameLog>, String> {
	let bytes =
		std::fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
	if bench_log::path_is_gzip(path) {
		bench_log::decode_jsonl_gz(&bytes)
	} else {
		let text = String::from_utf8(bytes)
			.map_err(|e| format!("{} is not utf-8: {e}", path.display()))?;
		bench_log::decode_jsonl(&text)
	}
}

#[derive(Clone, Debug, Default)]
pub struct CellSpec {
	pub name: String,
	pub games: u32,
	pub seed: u64,
	pub pairings: u32,
	pub expect_replay: bool,
}

impl CellSpec {
	pub fn stage1(name: impl Into<String>) -> Self {
		Self {
			name: name.into(),
			games: DEFAULT_GAMES_PER_PAIRING,
			seed: DEFAULT_SEED,
			pairings: DEFAULT_PAIRINGS,
			expect_replay: true,
		}
	}

	pub fn smoke(name: impl Into<String>) -> Self {
		Self { games: 2, ..Self::stage1(name) }
	}

	pub fn expected_seeds(&self) -> Vec<u64> {
		expected_seeds(self.seed, self.games, self.pairings)
	}

	pub fn expected_n(&self) -> usize {
		(self.games as usize) * (self.pairings as usize)
	}
}

#[derive(Clone, Debug, Default)]
pub struct ValidationReport {
	pub cell: String,
	pub n: usize,
	pub expected_n: usize,
	pub unique_seeds: usize,
	pub missing_seeds: Vec<u64>,
	pub extra_seeds: Vec<u64>,
	pub duplicate_seeds: Vec<u64>,
	pub schema_errors: Vec<String>,
	pub replay_errors: Vec<String>,
	pub fingerprint_p1: BTreeSet<String>,
	pub fingerprint_p2: BTreeSet<String>,
	pub ok: bool,
}

impl ValidationReport {
	pub fn summary_line(&self) -> String {
		format!(
			"{} n={}/{} unique_seeds={} missing={} extra={} dup={} schema={} replay={} {}",
			self.cell,
			self.n,
			self.expected_n,
			self.unique_seeds,
			self.missing_seeds.len(),
			self.extra_seeds.len(),
			self.duplicate_seeds.len(),
			self.schema_errors.len(),
			self.replay_errors.len(),
			if self.ok { "PASS" } else { "FAIL" }
		)
	}
}

pub fn validate_cell(logs: &[GameLog], spec: &CellSpec) -> ValidationReport {
	let expected = spec.expected_seeds();
	let expected_set: BTreeSet<u64> = expected.iter().copied().collect();
	let mut seen: HashMap<u64, u32> = HashMap::new();
	let mut report = ValidationReport {
		cell: spec.name.clone(),
		n: logs.len(),
		expected_n: spec.expected_n(),
		..ValidationReport::default()
	};
	for (i, log) in logs.iter().enumerate() {
		*seen.entry(log.seed).or_insert(0) += 1;
		if let Err(e) = schema_check(log) {
			report.schema_errors.push(format!("game[{i}] seed={}: {e}", log.seed));
		}
		if let Some(fp) = &log.p1_collection_fp {
			report.fingerprint_p1.insert(fp.clone());
		} else if let Some(setup) = &log.setup {
			report.fingerprint_p1.insert(collection_fingerprint(&setup.p1_deck));
		}
		if let Some(fp) = &log.p2_collection_fp {
			report.fingerprint_p2.insert(fp.clone());
		} else if let Some(setup) = &log.setup {
			report.fingerprint_p2.insert(collection_fingerprint(&setup.p2_deck));
		}
		if spec.expect_replay {
			if let Err(e) = replay_and_check(log) {
				report.replay_errors.push(format!("game[{i}] seed={}: {e}", log.seed));
			}
		}
	}
	let observed: BTreeSet<u64> = seen.keys().copied().collect();
	report.unique_seeds = observed.len();
	report.missing_seeds = expected_set.difference(&observed).copied().collect();
	report.extra_seeds = observed.difference(&expected_set).copied().collect();
	report.duplicate_seeds = seen.into_iter().filter(|(_, n)| *n > 1).map(|(s, _)| s).collect();
	report.ok = report.n == spec.expected_n()
		&& report.missing_seeds.is_empty()
		&& report.duplicate_seeds.is_empty()
		&& report.schema_errors.is_empty()
		&& report.replay_errors.is_empty();
	report
}

pub fn schema_check(log: &GameLog) -> Result<(), String> {
	if log.v != SCHEMA_VERSION {
		return Err(format!("unsupported schema v={}", log.v));
	}
	if log.pairing.is_empty() {
		return Err("missing pairing".into());
	}
	if log.p1.is_empty() || log.p2.is_empty() {
		return Err("missing seat identities".into());
	}
	if log.end.status.is_empty() {
		return Err("missing end.status".into());
	}
	if log.end.reason.is_none() && log.end.status != "in_progress" {
		return Err("missing end.reason on a finished game".into());
	}
	if log.setup.is_none() {
		return Err("missing setup (collections and picks)".into());
	}
	if log.final_state.is_none() {
		return Err("missing final_state".into());
	}
	Ok(())
}

#[derive(Clone, Debug)]
pub struct ReplayCheck {
	pub seed: u64,
	pub turns: u32,
	pub end_status: String,
	pub end_reason: Option<String>,
}

pub fn replay_and_check(log: &GameLog) -> Result<ReplayCheck, String> {
	let (replayed, _) = replay_with_removals(log)?;
	if let Err(e) = bench_log::assert_same_terminal_status_and_board(log, &replayed) {
		return Err(e);
	}
	if let Some(setup) = &log.setup {
		let rec = setup.to_record()?;
		if rec.decks[0].len() != setup.p1_deck.len() || rec.decks[1].len() != setup.p2_deck.len() {
			return Err("setup collection round-trip length mismatch".into());
		}
	}
	Ok(ReplayCheck {
		seed: log.seed,
		turns: replayed.turn_count(),
		end_status: log.end.status.clone(),
		end_reason: log.end.reason.clone(),
	})
}

fn replay_with_removals(log: &GameLog) -> Result<(Game, Vec<ActionLog>), String> {
	let mut game = bench_log::start_from_log(log)?;
	let mut applied = Vec::new();
	for (i, act) in log.actions.iter().enumerate() {
		let action = act.to_action().map_err(|e| format!("action {i}: {e}"))?;
		let outcome = game.apply(action).map_err(|e| format!("action {i} apply: {e}"))?;
		if act.capture as usize
			!= outcome.removals.iter().filter(|r| r.tile.owner != outcome.player).count()
		{
			return Err(format!(
				"action {i}: enemy removal count logged {} vs replay {}",
				act.capture,
				outcome.removals.iter().filter(|r| r.tile.owner != outcome.player).count()
			));
		}
		if act.self_capture as usize
			!= outcome.removals.iter().filter(|r| r.tile.owner == outcome.player).count()
		{
			return Err(format!(
				"action {i}: self removal count logged {} vs replay {}",
				act.self_capture,
				outcome.removals.iter().filter(|r| r.tile.owner == outcome.player).count()
			));
		}
		if !act.flips.is_empty() && act.flips.len() != outcome.flips.len() {
			return Err(format!(
				"action {i}: flip count logged {} vs replay {}",
				act.flips.len(),
				outcome.flips.len()
			));
		}
		applied.push(act.clone());
	}
	Ok((game, applied))
}

/// Compare logged terminal physics to a replayed [`Game`].
pub fn assert_same_terminal_status_and_board(log: &GameLog, replayed: &Game) -> Result<(), String> {
	bench_log::assert_same_terminal_status_and_board(log, replayed)
}

#[derive(Clone, Debug, Default)]
pub struct CellSummary {
	pub name: String,
	pub n: usize,
	pub p1_wins: u32,
	pub draws: u32,
	pub p2_wins: u32,
	pub by_reason: BTreeMap<String, u32>,
	pub objective: u32,
	pub lockout: u32,
	pub elimination: u32,
	pub repetition: u32,
	pub turn_limit: u32,
	pub turns: Vec<u32>,
	pub actions_per_turn: Vec<f64>,
	pub ended_by_12: u32,
	pub ended_by_20: u32,
	pub enemy_removals: Vec<u32>,
	pub self_removals: Vec<u32>,
	pub mutual_trades: u32,
	pub repeated_swap_pairs: u32,
	pub longest_quiet_run: Vec<u32>,
	pub recovers: Vec<u32>,
	pub center_occupied_snaps: u64,
	pub center_snaps: u64,
	pub diamond_occupied: u64,
	pub diamond_slots: u64,
	pub quiet_turns: u32,
	pub total_turns: u32,
	pub total_actions: u32,
	pub pick_failures: u32,
	pub resamples: u32,
	pub repairs: u32,
	pub extend_repairs: u32,
	pub color_cap_skips: u32,
	pub ring_cap_skips: u32,
	pub type_cap_skips: u32,
	pub cap_saturation: u32,
	pub color_tight: u32,
	pub ring_tight: u32,
	pub singles: u32,
	pub doubles: u32,
	pub triples: u32,
	pub bench_n: u32,
	pub colors_sum: u32,
	pub ties: u32,
	pub positive_ties: u32,
	pub clean_captures: u32,
	pub mutual_captures: u32,
	pub search_nodes_sum: u64,
	pub search_truncated: u32,
	pub search_fallback: u32,
	pub dropped_support: u32,
	pub neutral_edges: u32,
	pub mm_depth: Vec<f64>,
	pub fingerprints_p1: BTreeSet<String>,
	pub fingerprints_p2: BTreeSet<String>,
	/// Stage 3 hooks (None when the field is absent on every log).
	pub extinction: ExtinctionSummary,
	pub clean: CleanSummary,
	pub two_phase: TwoPhaseSummary,
	pub threat: ThreatSummary,
	pub must_add: MustAddSummary,
	/// Pattern Maker rollup. `present=false` on Stage 1 / capture-score logs.
	pub pattern: crate::h2h_pattern::PatternSummary,
}

#[derive(Clone, Debug, Default)]
pub struct ExtinctionSummary {
	pub present: bool,
	pub first_missing_turns: Vec<u32>,
	pub restorations: BTreeMap<String, u32>,
	pub replace_mark_turns: u32,
	pub failed_rescues: u32,
	pub time_to_extinction: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct CleanSummary {
	pub present: bool,
	pub clean_actions: u32,
	pub trades: u32,
	pub claim_wins: u32,
	pub winning_kinds: BTreeMap<String, u32>,
	pub empty_diamond_defense: u32,
}

#[derive(Clone, Debug, Default)]
pub struct TwoPhaseSummary {
	pub present: bool,
	pub skip: u32,
	pub add: u32,
	pub claim: u32,
	pub recover: u32,
	pub immediate_prep_wins: u32,
}

/// Soft Must Add (#138) counters for the #139 matrix. `would_bind` is
/// filled even on `--must-add off` pattern-pairs cells so matched runs
/// compare the same pressure.
#[derive(Clone, Debug, Default)]
pub struct MustAddSummary {
	pub present: bool,
	pub bind: u32,
	pub would_bind: u32,
	pub safe_sum: u32,
	pub full_diamond: u32,
	pub one_reply: u32,
	pub holes: u32,
	pub forced_wins: u32,
	pub stalls: u32,
}

/// Threat / saving-reply / zugzwang interface. Incomplete searches are
/// `unknown`; a forced move alone is never counted as zugzwang.
#[derive(Clone, Debug, Default)]
pub struct ThreatSummary {
	pub inspected: u32,
	pub avert_next_loss: u32,
	pub one_saving_reply: u32,
	pub no_saving_reply: u32,
	pub zugzwang: u32,
	pub unknown: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZugzwangCall {
	Unknown,
	ForcedMoveOnly,
	NoLegalReply,
	SavingReplies { n: u32 },
	Confirmed,
}

impl ZugzwangCall {
	pub fn label(self) -> &'static str {
		match self {
			Self::Unknown => "unknown (incomplete search)",
			Self::ForcedMoveOnly => "forced move (not zugzwang)",
			Self::NoLegalReply => "no legal reply",
			Self::SavingReplies { .. } => "saving replies exist",
			Self::Confirmed => "zugzwang (pass worse than every legal reply)",
		}
	}
}

/// Prefer [`crate::bench_log::SetupLog::draft`] (`DraftDiagnostics` from #126)
/// when present. Fall back to [`GameLog::draft`] bench shares only — never add
/// both, so pick-failure / share fields are not double-counted.
fn accumulate_draft(s: &mut CellSummary, log: &GameLog) {
	if let Some(d) = log.setup.as_ref().and_then(|setup| setup.draft.as_ref()) {
		s.pick_failures += d.pick_failures;
		s.resamples += d.collection_resamples;
		s.repairs += d.collection_repairs;
		s.extend_repairs += d.extend_repairs;
		s.color_cap_skips += d.color_cap_skips;
		s.ring_cap_skips += d.ring_cap_skips;
		s.type_cap_skips += d.type_cap_skips;
		s.singles += d.p1.singles + d.p2.singles;
		s.doubles += d.p1.doubles + d.p2.doubles;
		s.triples += d.p1.triples + d.p2.triples;
		s.colors_sum += d.p1.colors_used + d.p2.colors_used;
		if d.p1.color_tight {
			s.color_tight += 1;
		}
		if d.p2.color_tight {
			s.color_tight += 1;
		}
		if d.p1.ring_tight {
			s.ring_tight += 1;
		}
		if d.p2.ring_tight {
			s.ring_tight += 1;
		}
		if d.p1.color_tight || d.p1.ring_tight {
			s.cap_saturation += 1;
		}
		if d.p2.color_tight || d.p2.ring_tight {
			s.cap_saturation += 1;
		}
		s.bench_n += 2;
		return;
	}
	if let Some(d) = &log.draft {
		s.pick_failures += d.pick_failures;
		s.resamples += d.resamples;
		s.repairs += d.repairs;
		s.cap_saturation += d.cap_saturation;
		s.singles += u32::from(d.p1.singles) + u32::from(d.p2.singles);
		s.doubles += u32::from(d.p1.doubles) + u32::from(d.p2.doubles);
		s.triples += u32::from(d.p1.triples) + u32::from(d.p2.triples);
		s.colors_sum += u32::from(d.p1.colors) + u32::from(d.p2.colors);
		s.bench_n += 2;
	}
}

pub fn summarize(name: &str, logs: &[GameLog]) -> CellSummary {
	let mut s = CellSummary { name: name.into(), n: logs.len(), ..CellSummary::default() };
	for log in logs {
		match log.end.status.as_str() {
			"won" if log.end.winner == Some(1) => s.p1_wins += 1,
			"won" if log.end.winner == Some(2) => s.p2_wins += 1,
			_ => s.draws += 1,
		}
		let reason = log.end.reason.as_deref().unwrap_or("unknown");
		*s.by_reason.entry(reason.to_string()).or_insert(0) += 1;
		match reason {
			"score"
			| "clean_capture"
			| "clean_breakthrough"
			| "extinction"
			| "control"
			| "pattern"
			| "Pattern"
			| "simultaneous_pattern"
			| "SimultaneousPattern"
			| "pattern_hold"
			| "PatternHold"
			| "double_pattern"
			| "DoublePattern" => {
				s.objective += 1;
			}
			"locked_out" => s.lockout += 1,
			"elimination" => s.elimination += 1,
			"repetition" => s.repetition += 1,
			"turn_limit" => s.turn_limit += 1,
			_ => {}
		}
		s.turns.push(log.turns);
		if log.turns <= 12 {
			s.ended_by_12 += 1;
		}
		if log.turns <= 20 {
			s.ended_by_20 += 1;
		}
		let actions = log.actions.len() as u32;
		s.total_actions += actions;
		s.total_turns += log.turns;
		if log.turns > 0 {
			s.actions_per_turn.push(f64::from(actions) / f64::from(log.turns.max(1)));
		}
		let mut enemy = 0u32;
		let mut slf = 0u32;
		let mut rec = 0u32;
		let mut quiet_run = 0u32;
		let mut quiet_max = 0u32;
		let mut swap_pairs: HashMap<(u32, u32), u32> = HashMap::new();
		let mut last_turn_enemy = 0u32;
		for act in &log.actions {
			enemy += u32::from(act.capture);
			slf += u32::from(act.self_capture);
			if act.kind == "RECOVER" {
				rec += 1;
			}
			if act.kind == "SWAP" {
				if let (Some(a), Some(b)) =
					(act.piece.as_ref().map(|p| p.id), act.partner.as_ref().map(|p| p.id))
				{
					let key = if a < b { (a, b) } else { (b, a) };
					*swap_pairs.entry(key).or_insert(0) += 1;
				}
			}
			if u32::from(act.capture) > 0 && u32::from(act.self_capture) > 0 {
				s.mutual_trades += 1;
				s.mutual_captures += 1;
			} else if u32::from(act.capture) > 0 && act.self_capture == 0 {
				s.clean_captures += 1;
			}
			let turn_key = act.turn_id.unwrap_or(act.turn);
			if turn_key != last_turn_enemy {
				if act.capture == 0 {
					quiet_run += 1;
					s.quiet_turns += 1;
				} else {
					quiet_max = quiet_max.max(quiet_run);
					quiet_run = 0;
				}
				last_turn_enemy = turn_key;
			}
			if act.mm_depth > 0 {
				s.mm_depth.push(f64::from(act.mm_depth));
			}
			s.dropped_support += u32::from(act.dropped_support);
			s.neutral_edges += u32::from(act.neutral_edges);
			s.positive_ties += u32::from(act.positive_ties);
			if act.phase.is_some() {
				s.two_phase.present = true;
				match act.phase.as_deref() {
					Some("skip-prep") | Some("skip") => s.two_phase.skip += 1,
					Some("prep") if act.kind == "ADD" => s.two_phase.add += 1,
					Some("prep") if act.kind == "CLAIM" => s.two_phase.claim += 1,
					Some("prep") if act.kind == "RECOVER" => s.two_phase.recover += 1,
					_ => {}
				}
			}
			if let Some(clean) = act.clean {
				s.clean.present = true;
				if clean {
					s.clean.clean_actions += 1;
				}
			}
			if act.must_add_bind
				|| act.must_add_would_bind
				|| act.must_add_safe > 0
				|| act.must_add_full_diamond
				|| act.must_add_one_reply
				|| act.must_add_hole
				|| act.must_add_forced_win
				|| act.must_add_stall
			{
				s.must_add.present = true;
			}
			if act.must_add_bind {
				s.must_add.bind += 1;
			}
			if act.must_add_would_bind {
				s.must_add.would_bind += 1;
			}
			s.must_add.safe_sum += u32::from(act.must_add_safe);
			if act.must_add_full_diamond {
				s.must_add.full_diamond += 1;
			}
			if act.must_add_one_reply {
				s.must_add.one_reply += 1;
			}
			if act.must_add_hole {
				s.must_add.holes += 1;
			}
			if act.must_add_forced_win {
				s.must_add.forced_wins += 1;
			}
			if act.must_add_stall {
				s.must_add.stalls += 1;
			}
			if act.missing_marks.is_some() {
				s.extinction.present = true;
			}
			if let Some(r) = &act.restoration {
				s.extinction.present = true;
				*s.extinction.restorations.entry(r.clone()).or_insert(0) += 1;
			}
		}
		quiet_max = quiet_max.max(quiet_run);
		s.enemy_removals.push(enemy);
		s.self_removals.push(slf);
		s.recovers.push(rec);
		s.longest_quiet_run.push(quiet_max);
		s.repeated_swap_pairs += swap_pairs.values().filter(|n| **n >= 2).count() as u32;
		s.search_nodes_sum += log.search_nodes_sum;
		s.search_truncated += log.search_truncated;
		s.search_fallback += log.search_fallback;
		if let Some(fp) = &log.p1_collection_fp {
			s.fingerprints_p1.insert(fp.clone());
		}
		if let Some(fp) = &log.p2_collection_fp {
			s.fingerprints_p2.insert(fp.clone());
		}
		accumulate_draft(&mut s, log);
		if log.end.p1_score == log.end.p2_score && log.end.status != "won" {
			s.ties += 1;
		}
		if let Some(fin) = &log.final_state {
			s.center_snaps += 1;
			if fin.p1_board.iter().any(|p| p.node == 0) || fin.p2_board.iter().any(|p| p.node == 0)
			{
				s.center_occupied_snaps += 1;
			}
			// Near-side rosette diamonds: P1 {17,18,19,20}, P2 {5,6,7,8}.
			const P1_D: [u8; 4] = [17, 18, 19, 20];
			const P2_D: [u8; 4] = [5, 6, 7, 8];
			s.diamond_slots += 8;
			for p in fin.p1_board.iter().chain(fin.p2_board.iter()) {
				if P1_D.contains(&p.node) || P2_D.contains(&p.node) {
					s.diamond_occupied += 1;
				}
			}
		}
		if log.turn_mode.as_deref() == Some("two-phase") {
			s.two_phase.present = true;
		}
		if log.end.status == "won" {
			if let Some(last) = log.actions.last() {
				if last.phase.as_deref() == Some("prep") {
					s.two_phase.present = true;
					s.two_phase.immediate_prep_wins += 1;
				}
			}
		}
		if matches!(reason, "extinction") {
			s.extinction.present = true;
			s.extinction.time_to_extinction.push(log.turns);
			s.extinction.failed_rescues += 1;
		}
		if matches!(reason, "clean_capture" | "clean_breakthrough") {
			s.clean.present = true;
			if let Some(last) = log.actions.last() {
				*s.clean.winning_kinds.entry(last.kind.clone()).or_insert(0) += 1;
				if last.kind == "CLAIM" {
					s.clean.claim_wins += 1;
				}
			}
		}
		crate::h2h_pattern::accumulate_pattern(&mut s.pattern, log);
	}
	s
}

fn mean_u32(xs: &[u32]) -> f64 {
	if xs.is_empty() {
		0.0
	} else {
		f64::from(xs.iter().copied().sum::<u32>()) / xs.len() as f64
	}
}

fn percentile(mut xs: Vec<u32>, p: f64) -> f64 {
	if xs.is_empty() {
		return 0.0;
	}
	xs.sort_unstable();
	let idx = ((p / 100.0) * (xs.len() as f64 - 1.0)).round() as usize;
	f64::from(xs[idx.min(xs.len() - 1)])
}

fn mean_f64(xs: &[f64]) -> f64 {
	if xs.is_empty() {
		0.0
	} else {
		xs.iter().sum::<f64>() / xs.len() as f64
	}
}

impl CellSummary {
	pub fn wdl(&self) -> String {
		format!("{}-{}-{}", self.p1_wins, self.draws, self.p2_wins)
	}

	pub fn render(&self) -> String {
		let mut lines = Vec::new();
		lines.push(format!("# cell {}", self.name));
		lines.push(format!("# n={}  (denominator: games in this cell)", self.n));
		lines.push(format!("# P1_W-D-L {}", self.wdl()));
		lines.push(format!(
			"# ends objective={} lockout={} elimination={} repetition={} limit={}  (denom: games)",
			self.objective, self.lockout, self.elimination, self.repetition, self.turn_limit
		));
		lines.push(format!("# end_reasons {:?}", self.by_reason));
		lines.push(format!(
			"# turns median={:.1} p90={:.1} mean={:.2}  (denom: games; completed player turns)",
			percentile(self.turns.clone(), 50.0),
			percentile(self.turns.clone(), 90.0),
			mean_u32(&self.turns)
		));
		lines.push(format!(
			"# actions_per_turn mean={:.3}  (denom: completed player turns; quiet turns counted separately)",
			mean_f64(&self.actions_per_turn)
		));
		lines.push(format!(
			"# ended_by_turn12={} ended_by_turn20={}  (denom: games)",
			self.ended_by_12, self.ended_by_20
		));
		lines.push(format!(
			"# removals enemy/g={:.2} self/g={:.2} mutual_trades={}  (denom: games; a mutual trade is one action with enemy>=1 and self>=1)",
			mean_u32(&self.enemy_removals),
			mean_u32(&self.self_removals),
			self.mutual_trades
		));
		lines.push(format!(
			"# clean_vs_mutual clean_actions={} mutual_actions={}  (denom: actions with a capture)",
			self.clean_captures, self.mutual_captures
		));
		lines.push(format!(
			"# repeated_SWAP_pairs={}  (denom: unordered tile-id pairs that SWAP ≥2 times in a game, summed over games)",
			self.repeated_swap_pairs
		));
		lines.push(format!(
			"# quiet_run_max mean={:.2} quiet_turns={} total_turns={}  (quiet = completed player turn with 0 enemy removals)",
			mean_u32(&self.longest_quiet_run),
			self.quiet_turns,
			self.total_turns
		));
		lines.push(format!("# recover/g={:.2}  (denom: games)", mean_u32(&self.recovers)));
		let center = if self.center_snaps == 0 {
			0.0
		} else {
			self.center_occupied_snaps as f64 / self.center_snaps as f64
		};
		let diamond = if self.diamond_slots == 0 {
			0.0
		} else {
			self.diamond_occupied as f64 / self.diamond_slots as f64
		};
		lines.push(format!(
			"# occupancy center_end={center:.3} diamond_end={diamond:.3}  (denom: games × 1 center; games × 8 diamond nodes)"
		));
		lines.push(format!(
			"# draft pick_failures={} collection_resamples={} collection_repairs={} extend_repairs={} color_cap_skips={} ring_cap_skips={} type_cap_skips={}  (denom: games; from SetupLog.draft)",
			self.pick_failures,
			self.resamples,
			self.repairs,
			self.extend_repairs,
			self.color_cap_skips,
			self.ring_cap_skips,
			self.type_cap_skips
		));
		lines.push(format!(
			"# cap_saturation={} color_tight={} ring_tight={}  (denom: benches={})",
			self.cap_saturation, self.color_tight, self.ring_tight, self.bench_n
		));
		let benches = self.bench_n.max(1) as f64;
		lines.push(format!(
			"# bench_shares singles={:.2} doubles={:.2} triples={:.2} colors={:.2}  (denom: benches)",
			f64::from(self.singles) / benches,
			f64::from(self.doubles) / benches,
			f64::from(self.triples) / benches,
			f64::from(self.colors_sum) / benches
		));
		lines.push(format!(
			"# ties={}  (denom: games; equal capture scores on a non-win)",
			self.ties
		));
		lines.push(format!(
			"# edge_telemetry positive_ties={} (tie_freq) neutral_edges={} dropped_support={}  (denom: directed scoring contacts / MOVE origins; read-only)",
			self.positive_ties, self.neutral_edges, self.dropped_support
		));
		lines.push(format!(
			"# search nodes_sum={} truncated={} fallback={} mm_depth_mean={:.2}  (denom: completed search plies)",
			self.search_nodes_sum,
			self.search_truncated,
			self.search_fallback,
			mean_f64(&self.mm_depth)
		));
		lines.push(format!(
			"# fingerprints p1_unique={} p2_unique={}",
			self.fingerprints_p1.len(),
			self.fingerprints_p2.len()
		));
		lines.push(format!(
			"# extinction present={} first_missing={:?} restorations={:?} failed_rescues={} time_to={:?}  (n/a on Stage 1)",
			self.extinction.present,
			self.extinction.first_missing_turns,
			self.extinction.restorations,
			self.extinction.failed_rescues,
			self.extinction.time_to_extinction
		));
		lines.push(format!(
			"# clean present={} actions={} trades={} claim_wins={} winning={:?} empty_diamond={}  (n/a on Stage 1)",
			self.clean.present,
			self.clean.clean_actions,
			self.clean.trades,
			self.clean.claim_wins,
			self.clean.winning_kinds,
			self.clean.empty_diamond_defense
		));
		lines.push(format!(
			"# two_phase present={} skip={} ADD={} CLAIM={} RECOVER={} prep_wins={} actions_per_turn={:.3}",
			self.two_phase.present,
			self.two_phase.skip,
			self.two_phase.add,
			self.two_phase.claim,
			self.two_phase.recover,
			self.two_phase.immediate_prep_wins,
			mean_f64(&self.actions_per_turn)
		));
		lines.push(format!(
			"# must_add present={} bind={} would_bind={} safe_sum={} full_diamond={} one_reply={} holes={} forced_wins={} stalls={}",
			self.must_add.present,
			self.must_add.bind,
			self.must_add.would_bind,
			self.must_add.safe_sum,
			self.must_add.full_diamond,
			self.must_add.one_reply,
			self.must_add.holes,
			self.must_add.forced_wins,
			self.must_add.stalls
		));
		lines.push(format!(
			"# threat inspected={} avert={} one_save={} none={} zugzwang={} unknown={}  (unknown = incomplete search, never counted as zugzwang)",
			self.threat.inspected,
			self.threat.avert_next_loss,
			self.threat.one_saving_reply,
			self.threat.no_saving_reply,
			self.threat.zugzwang,
			self.threat.unknown
		));
		lines.push(self.pattern.render());
		lines.join("\n")
	}
}

pub fn comparison_table(cells: &[(&str, &CellSummary)]) -> String {
	let mut out = String::from(
		"| cell | n | P1 W-D-L | med turns | p90 | ≤12 | ≤20 | obj | lock | elim | rep | lim | enemy/g | self/g | quiet_max |\n\
		 |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
	);
	for (name, s) in cells {
		out.push_str(&format!(
			"| {name} | {} | {} | {:.1} | {:.1} | {} | {} | {} | {} | {} | {} | {} | {:.2} | {:.2} | {:.1} |\n",
			s.n,
			s.wdl(),
			percentile(s.turns.clone(), 50.0),
			percentile(s.turns.clone(), 90.0),
			s.ended_by_12,
			s.ended_by_20,
			s.objective,
			s.lockout,
			s.elimination,
			s.repetition,
			s.turn_limit,
			mean_u32(&s.enemy_removals),
			mean_u32(&s.self_removals),
			mean_u32(&s.longest_quiet_run),
		));
	}
	out.push_str(
		"\n| cell | pick_fail | resamples | repairs | extend_rep | color_skips | ring_skips | type_skips | color_tight | ring_tight | +ties | neutral | dropped |\n\
		 |---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
	);
	for (name, s) in cells {
		out.push_str(&format!(
			"| {name} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
			s.pick_failures,
			s.resamples,
			s.repairs,
			s.extend_repairs,
			s.color_cap_skips,
			s.ring_cap_skips,
			s.type_cap_skips,
			s.color_tight,
			s.ring_tight,
			s.positive_ties,
			s.neutral_edges,
			s.dropped_support,
		));
	}
	out.push('\n');
	out.push_str(&crate::h2h_pattern::pattern_comparison_table(cells));
	out
}

/// Compatible treatments should share collection fingerprints (same deals).
/// Color-capped sampling zeros drift, so `deck`/`simple` may differ from
/// `legacy`/`edge`. Report both matches and drift.
pub fn compare_fingerprints(cells: &[(&str, &CellSummary)]) -> String {
	let mut lines = vec!["# collection fingerprints (unique P1 hashes per cell)".into()];
	for (name, s) in cells {
		lines.push(format!(
			"#   {name}: p1={} p2={}",
			s.fingerprints_p1.len(),
			s.fingerprints_p2.len()
		));
	}
	if cells.len() >= 2 {
		let (a_name, a) = cells[0];
		for (b_name, b) in cells.iter().skip(1) {
			let inter1 = a.fingerprints_p1.intersection(&b.fingerprints_p1).count();
			let drift1 = a.fingerprints_p1.symmetric_difference(&b.fingerprints_p1).count();
			let inter2 = a.fingerprints_p2.intersection(&b.fingerprints_p2).count();
			let drift2 = a.fingerprints_p2.symmetric_difference(&b.fingerprints_p2).count();
			lines.push(format!(
				"#   {a_name} vs {b_name}: shared_p1={inter1} drifted_p1={drift1} shared_p2={inter2} drifted_p2={drift2}  (permute twins should drift P2; color-cap zeros drift both)"
			));
		}
	}
	lines.join("\n")
}

#[derive(Clone, Debug)]
pub struct ReuseCheck {
	pub ok: bool,
	pub reasons: Vec<String>,
}

/// Stage 3 may reuse Stage 1 `simple` cells only when rules, deals, agent
/// Can this Stage 1 `simple` log stand in for Stage 3 `capture-simple` × single?
pub fn eligible_stage1_simple(logs: &[GameLog]) -> ReuseCheck {
	let mut reasons = Vec::new();
	let spec = CellSpec::stage1("simple");
	let report = validate_cell(logs, &spec);
	if !report.ok {
		reasons.push(report.summary_line());
	}
	for (i, log) in logs.iter().enumerate() {
		if log.turn_mode.as_deref().unwrap_or("single") != "single" {
			reasons.push(format!("index {i}: turn_mode {:?}", log.turn_mode));
		}
		if !log.p1_search.contains("profile=exactplay")
			|| !log.p2_search.contains("profile=exactplay")
		{
			reasons.push(format!("index {i}: search {} / {}", log.p1_search, log.p2_search));
		}
		if log.budget_nodes != Some(LIGHT_NODES) || log.budget_iters != Some(LIGHT_ITERS) {
			reasons.push(format!(
				"index {i}: budget {:?}/{:?} want {LIGHT_NODES}/{LIGHT_ITERS}",
				log.budget_nodes, log.budget_iters
			));
		}
		if log.p1 != "minimax" || log.p2 != "minimax" {
			reasons.push(format!("index {i}: seats {} vs {}", log.p1, log.p2));
		}
	}
	ReuseCheck { ok: reasons.is_empty(), reasons }
}

pub fn reuse_stage1_simple(stage1: &[GameLog], candidate: &[GameLog], sample: usize) -> ReuseCheck {
	let mut reasons = Vec::new();
	if stage1.len() != candidate.len() {
		reasons.push(format!("n {} vs {}", stage1.len(), candidate.len()));
	}
	let n = stage1.len().min(candidate.len());
	for i in 0..n {
		let a = &stage1[i];
		let b = &candidate[i];
		if a.seed != b.seed {
			reasons.push(format!("index {i}: seed {} vs {}", a.seed, b.seed));
		}
		if a.p1_search != b.p1_search || a.p2_search != b.p2_search {
			reasons.push(format!(
				"index {i}: search {}/{} vs {}/{}",
				a.p1_search, a.p2_search, b.p1_search, b.p2_search
			));
		}
		if a.budget_nodes != b.budget_nodes || a.budget_iters != b.budget_iters {
			reasons.push(format!("index {i}: budget mismatch"));
		}
		if a.p1_collection_fp != b.p1_collection_fp || a.p2_collection_fp != b.p2_collection_fp {
			reasons.push(format!("index {i}: collection fingerprint drift"));
		}
		if a.rules != b.rules {
			reasons.push(format!("index {i}: rules differ"));
		}
		if a.turn_mode.as_deref().unwrap_or("single") != "single"
			|| b.turn_mode.as_deref().unwrap_or("single") != "single"
		{
			reasons.push(format!("index {i}: turn_mode not single"));
		}
	}
	let step = if sample == 0 || n == 0 { 1 } else { (n / sample).max(1) };
	let mut k = 0;
	let mut i = 0;
	while i < n && k < sample.max(1) {
		if stage1[i].actions.len() != candidate[i].actions.len() {
			reasons.push(format!(
				"seed {}: action count {} vs {}",
				stage1[i].seed,
				stage1[i].actions.len(),
				candidate[i].actions.len()
			));
		} else {
			for (t, (aa, bb)) in
				stage1[i].actions.iter().zip(candidate[i].actions.iter()).enumerate()
			{
				if aa.kind != bb.kind
					|| aa.from != bb.from
					|| aa.to != bb.to
					|| aa.bench_index != bb.bench_index
				{
					reasons.push(format!(
						"seed {} action {t}: {:?} vs {:?}",
						stage1[i].seed, aa.kind, bb.kind
					));
					break;
				}
			}
		}
		k += 1;
		i += step;
	}
	ReuseCheck { ok: reasons.is_empty(), reasons }
}

pub use crate::h2h_pattern::{
	diagnose_cell, diagnose_cell_forks, filter_block, fork_sample_seeds, log_is_pattern,
	pattern_comparison_table, PatternDiagnostics, PatternSummary, FORK_SEEDS_PER_BLOCK,
};

pub fn render_validation(report: &ValidationReport) -> String {
	let mut lines = vec![
		report.summary_line(),
		seed_block_note().to_string(),
		format!(
			"# fingerprints p1_unique={} p2_unique={}",
			report.fingerprint_p1.len(),
			report.fingerprint_p2.len()
		),
	];
	if !report.missing_seeds.is_empty() {
		lines.push(format!("# missing_seeds={:?}", report.missing_seeds));
	}
	if !report.extra_seeds.is_empty() {
		lines.push(format!("# extra_seeds={:?}", report.extra_seeds));
	}
	if !report.duplicate_seeds.is_empty() {
		lines.push(format!("# duplicate_seeds={:?}", report.duplicate_seeds));
	}
	for e in &report.schema_errors {
		lines.push(format!("# schema {e}"));
	}
	for e in &report.replay_errors {
		lines.push(format!("# replay {e}"));
	}
	lines.join("\n")
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::ai::{Actor, Searcher};
	use crate::bench_log::{self, GameLog, RulesLog};
	use crate::game::{Action, ChannelMode, GameStatus, Player, RuleSet};
	use rand::rngs::StdRng;
	use rand::SeedableRng;
	use std::time::Duration;

	#[test]
	fn seed_blocks_are_two_ranges_not_seat_swaps() {
		let seeds = expected_seeds(300, 75, 2);
		assert_eq!(seeds.len(), 150);
		assert_eq!(seeds[0], 300);
		assert_eq!(seeds[74], 374);
		assert_eq!(seeds[75], 10_300);
		assert_eq!(seeds[149], 10_374);
		let unique: BTreeSet<_> = seeds.iter().copied().collect();
		assert_eq!(unique.len(), 150);
		assert!(!seeds.contains(&375));
		assert!(seed_block_note().contains("not 75 verified seat swaps"));
	}

	#[test]
	fn schema_rejects_empty_pairing() {
		let game = crate::game::Game::new(RuleSet::capture_e(), 11);
		let mut log = GameLog::begin(1, "", "minimax", "minimax", 0, "default", &game);
		log.finish(&game, None);
		assert!(schema_check(&log).is_err());
	}

	fn short_log(seed: u64) -> GameLog {
		let mut game = crate::game::Game::new(RuleSet::capture_e(), seed);
		let mut log =
			GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &game);
		log.p1_search = "exactplay".into();
		log.p2_search = "exactplay".into();
		log.budget_nodes = Some(64);
		log.budget_iters = Some(6);
		let mut rng = StdRng::seed_from_u64(bench_log::search_rng_seed(seed));
		let mut s1 = Searcher::new();
		for _ in 0..6 {
			if game.status().is_over() {
				break;
			}
			let action = s1.choose(&game, Actor::Greedy, &mut rng, Duration::from_millis(1));
			let piece = bench_log::piece_for_action(&game, action);
			let partner = bench_log::partner_for_action(&game, action);
			let outcome = game.apply(action).expect("greedy applies");
			log.push_action_partner(action, piece, partner, &outcome, &game);
		}
		log.finish(&game, bench_log::low_value_of(&game));
		log
	}

	#[test]
	fn replay_round_trip_two_seeds() {
		for seed in [300u64, 301] {
			let log = short_log(seed);
			schema_check(&log).expect("schema");
			let check = replay_and_check(&log).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
			assert_eq!(check.seed, seed);
			assert!(log.p1_collection_fp.is_some());
			assert!(log.draft.is_some());
			let json = bench_log::encode_jsonl(std::slice::from_ref(&log)).unwrap();
			let back = bench_log::decode_jsonl(&json).unwrap();
			assert_eq!(back.len(), 1);
			replay_and_check(&back[0]).unwrap();
		}
	}

	#[test]
	fn summary_wdl_and_denominators() {
		let a = short_log(300);
		let b = short_log(301);
		let sum = summarize("legacy", &[a, b]);
		assert_eq!(sum.n, 2);
		assert_eq!(sum.p1_wins + sum.draws + sum.p2_wins, 2);
		let text = sum.render();
		assert!(text.contains("denominator"));
		assert!(text.contains("P1_W-D-L"));
		let table = comparison_table(&[("legacy", &sum)]);
		assert!(table.contains("| legacy |"));
		let fp = compare_fingerprints(&[("legacy", &sum), ("legacy_perm", &sum)]);
		assert!(fp.contains("shared_p2="));
		assert!(fp.contains("drifted_p2="));
	}

	#[test]
	fn validate_smoke_cell_accepts_matching_seeds() {
		let logs = vec![short_log(300), short_log(301), short_log(10300), short_log(10301)];
		let spec = CellSpec::smoke("legacy");
		let report = validate_cell(&logs, &spec);
		assert!(report.ok, "{}", report.summary_line());
		assert_eq!(report.unique_seeds, 4);
	}

	#[test]
	fn validate_detects_missing_second_block() {
		let logs = vec![short_log(300), short_log(301)];
		let spec = CellSpec::smoke("legacy");
		let report = validate_cell(&logs, &spec);
		assert!(!report.ok);
		assert!(report.missing_seeds.contains(&10_300));
		assert!(report.missing_seeds.contains(&10_301));
	}

	#[test]
	fn reuse_check_requires_matching_actions() {
		let a = vec![short_log(300)];
		let mut b = a.clone();
		let ok = reuse_stage1_simple(&a, &b, 1);
		assert!(ok.ok, "{:?}", ok.reasons);
		b[0].budget_nodes = Some(1);
		let bad = reuse_stage1_simple(&a, &b, 1);
		assert!(!bad.ok);
	}

	#[test]
	fn zugzwang_interface_does_not_treat_forced_or_unknown_as_zugzwang() {
		assert!(ZugzwangCall::ForcedMoveOnly.label().contains("not zugzwang"));
		assert!(ZugzwangCall::Unknown.label().contains("unknown"));
		assert!(ZugzwangCall::Confirmed.label().contains("zugzwang"));
	}

	#[test]
	fn eligible_simple_rejects_short_wrong_budget_logs() {
		let logs = vec![short_log(300)];
		let check = eligible_stage1_simple(&logs);
		assert!(!check.ok);
		assert!(check.reasons.iter().any(|r| r.contains("budget") || r.contains("n=")));
	}

	#[test]
	fn fingerprint_is_stable_and_order_independent() {
		let log = short_log(300);
		let setup = log.setup.as_ref().unwrap();
		let mut reversed = setup.p1_deck.clone();
		reversed.reverse();
		assert_eq!(collection_fingerprint(&setup.p1_deck), collection_fingerprint(&reversed));
	}

	#[test]
	fn gzip_jsonl_round_trip_replays() {
		let log = short_log(300);
		let gz = bench_log::encode_jsonl_gz(std::slice::from_ref(&log)).unwrap();
		let back = bench_log::decode_jsonl_gz(&gz).unwrap();
		assert_eq!(back.len(), 1);
		replay_and_check(&back[0]).unwrap();
		assert_eq!(back[0].turn_mode.as_deref(), None);
		assert!(back[0].p1_collection_fp.is_some());
		assert!(back[0].draft.is_some());
		let json = bench_log::encode_jsonl(&back).unwrap();
		assert!(!json.contains("search_ms"), "{json}");
		assert!(!json.contains("turn_mode"), "{json}");
	}

	#[test]
	fn pass_action_compiles_against_engine() {
		// Quiet-turn accounting treats PASS as an action, not a completed
		// player-turn by itself under two-phase (#128).
		let _ = Action::Pass;
		let _ = Player::One;
		let st = GameStatus::InProgress;
		assert!(!st.is_over());
	}

	#[test]
	fn channel_mode_parse_extremum_and_color_cap_to_rules() {
		assert_eq!(ChannelMode::parse("extremum").unwrap(), ChannelMode::Extremum);
		assert_eq!(ChannelMode::parse("extreme").unwrap(), ChannelMode::Extremum);
		let mut r = RuleSet::capture_e();
		r.channel_mode = ChannelMode::parse("extremum").unwrap();
		r.bench_color_ring_cap = 5;
		let log = RulesLog::from_rules(r);
		let back = log.to_rules().unwrap();
		assert_eq!(back.channel_mode, ChannelMode::Extremum);
		assert_eq!(back.bench_color_ring_cap, 5);
		let ejson = serde_json::to_string(&RulesLog::from_rules(RuleSet::capture_e())).unwrap();
		assert!(!ejson.contains("bench_color_ring_cap"), "{ejson}");
		let missing: RulesLog = serde_json::from_str(&ejson).unwrap();
		assert_eq!(missing.to_rules().unwrap().bench_color_ring_cap, 0);
		assert_eq!(missing.to_rules().unwrap().channel_mode, ChannelMode::Additive);
	}

	#[test]
	fn setup_draft_feeds_summary_once_without_game_log_draft() {
		let mut game = crate::game::Game::new(RuleSet::capture_simple(), 300);
		let mut log =
			GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &game);
		let draft = log.setup.as_ref().and_then(|s| s.draft).expect("SetupLog.draft from #126");
		assert!(draft.p1.ring_sum > 0 || draft.p2.ring_sum > 0);
		let mut rng = StdRng::seed_from_u64(bench_log::search_rng_seed(300));
		let mut s1 = Searcher::new();
		for _ in 0..4 {
			if game.status().is_over() {
				break;
			}
			let action = s1.choose(&game, Actor::Greedy, &mut rng, Duration::from_millis(1));
			let piece = bench_log::piece_for_action(&game, action);
			let partner = bench_log::partner_for_action(&game, action);
			let outcome = game.apply(action).expect("greedy applies");
			log.push_action_partner(action, piece, partner, &outcome, &game);
		}
		log.finish(&game, bench_log::low_value_of(&game));
		let sum = summarize("simple", std::slice::from_ref(&log));
		assert_eq!(sum.bench_n, 2);
		assert_eq!(
			sum.singles + sum.doubles + sum.triples,
			draft.p1.singles
				+ draft.p1.doubles
				+ draft.p1.triples
				+ draft.p2.singles
				+ draft.p2.doubles
				+ draft.p2.triples
		);
		assert_eq!(sum.pick_failures, draft.pick_failures);
		assert_eq!(sum.resamples, draft.collection_resamples);
		assert_eq!(sum.repairs, draft.collection_repairs);
		assert_eq!(sum.extend_repairs, draft.extend_repairs);
		let text = sum.render();
		assert!(text.contains("SetupLog.draft"));
		assert!(text.contains("tie_freq"));
		replay_and_check(&log).expect("replay");
	}

	#[test]
	fn two_phase_summary_and_replay() {
		use crate::game::{Action, Player, TileColor, TurnMode};
		let mut game = crate::game::Game::empty(RuleSet::capture_simple());
		game.set_turn_mode(TurnMode::TwoPhase);
		game.force_post_opening();
		let p2 = game.board().team_spawns(1)[0];
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.place_tile(p2, opp);
		let from = game.board().team_spawns(0)[0];
		let mover = game.alloc_tile(Player::One, TileColor::Blue, 1, 1);
		game.place_tile(from, mover);
		game.pad_above_low_value();
		game.set_current(Player::One);
		let dests = game.legal_destinations(from);
		assert!(!dests.is_empty());
		let mut log = GameLog::begin(1, "two-phase", "greedy", "greedy", 0, "default", &game);
		log.p1_search = "exactplay".into();
		log.p2_search = "exactplay".into();
		log.budget_nodes = Some(64);
		log.budget_iters = Some(6);
		let action = Action::Move { from, to: dests[0] };
		let piece = bench_log::piece_for_action(&game, action);
		let outcome = game.apply(action).unwrap();
		log.push_action_partner(action, piece, None, &outcome, &game);
		log.finish(&game, bench_log::low_value_of(&game));
		assert_eq!(log.turn_mode.as_deref(), Some("two-phase"));
		assert_eq!(log.actions[0].phase.as_deref(), Some("skip-prep"));
		assert!(log.actions[0].turn_id.is_some());
		let json = bench_log::encode_jsonl(std::slice::from_ref(&log)).unwrap();
		assert!(json.contains("two-phase"), "{json}");
		let sum = summarize("two-phase-cell", std::slice::from_ref(&log));
		assert!(sum.two_phase.present);
		assert_eq!(sum.two_phase.skip, 1);
		assert!(sum.render().contains("prep_wins="));
		assert!(sum.render().contains("actions_per_turn="));
	}
}
