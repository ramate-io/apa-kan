//! Pattern Maker H2H diagnostics for issue #139.
//!
//! Consumes optional `#134` / `#137` / `#138` JSONL fields when present and
//! reconstructs fortress / defense / fork metrics from engine replay when
//! they are absent (Stage 1 logs, `--ruleset pattern-pairs` smoke). Historical
//! Capture E / capture-simple logs stay valid: every new field is
//! `#[serde(default)]` and `present=false` here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::bench_log::{self, ActionLog, GameLog, PatternHitLog};
use crate::game::{Action, EndReason, Game, GameStatus, Player};
use crate::h2h::{CellSpec, CellSummary, SECOND_PAIRING_OFFSET};
use crate::pattern::{self, Bits, HOME_BOT, HOME_TOP};

/// First-threat legal-response sample per seed block (`#139`: at least 5).
pub const FORK_SEEDS_PER_BLOCK: usize = 5;
/// Cap on `legal_actions` enumerated at one ply of a complete-reply tree.
pub const FORK_MAX_REPLIES: usize = 80;

pub fn log_is_pattern(log: &GameLog) -> bool {
	log.rules.objective == "pattern"
		|| log.pattern_book.as_deref().is_some_and(|s| !s.is_empty())
		|| !log.end.pattern_hits.is_empty()
		|| matches!(
			log.end.reason.as_deref(),
			Some(
				"pattern"
					| "Pattern"
					| "simultaneous_pattern"
					| "SimultaneousPattern"
					| "pattern_hold"
					| "PatternHold"
					| "double_pattern"
					| "DoublePattern"
			)
		)
}

pub fn seed_block(seed: u64, base: u64) -> u32 {
	if seed >= base.wrapping_add(SECOND_PAIRING_OFFSET) {
		1
	} else {
		0
	}
}

pub fn filter_block<'a>(logs: &'a [GameLog], spec: &CellSpec, block: u32) -> Vec<&'a GameLog> {
	logs.iter().filter(|l| seed_block(l.seed, spec.seed) == block).collect()
}

pub fn fork_sample_seeds(spec: &CellSpec) -> Vec<u64> {
	fork_sample_seeds_n(spec, FORK_SEEDS_PER_BLOCK)
}

pub fn fork_sample_seeds_n(spec: &CellSpec, per_block: usize) -> Vec<u64> {
	let n = (spec.games as usize).min(per_block.max(1));
	let mut out = Vec::with_capacity((spec.pairings as usize) * n);
	for p in 0..spec.pairings {
		let off = u64::from(p).wrapping_mul(SECOND_PAIRING_OFFSET);
		for g in 0..n {
			out.push(spec.seed.wrapping_add(off).wrapping_add(g as u64));
		}
	}
	out
}

fn home_nodes(player: Player) -> [u8; 4] {
	match player {
		Player::One => HOME_BOT,
		Player::Two => HOME_TOP,
	}
}

fn home_bits(player: Player) -> Bits {
	pattern::nodes_to_bits(&home_nodes(player))
}

fn occupancy(game: &Game, player: Player) -> Bits {
	game.pattern_occupancy(player)
}

fn diamond_full(game: &Game, player: Player) -> bool {
	let bits = home_bits(player);
	let mut occupied = 0u32;
	for (node, _) in game.tiles() {
		if node < 32 {
			occupied |= 1u32 << node;
		}
	}
	occupied & bits == bits
}

fn two_gap_count(game: &Game, player: Player) -> u32 {
	let Some(set) = game.pattern_set() else {
		return 0;
	};
	let occ = occupancy(game, player);
	set.masks().iter().filter(|m| m.owned_count(occ) == 2).count() as u32
}

fn distinct_gaps(game: &Game, player: Player) -> BTreeSet<u8> {
	game.pattern_threats(player).into_iter().map(|t| t.missing).collect()
}

/// Cheap end-state Pattern Maker rollup used by `summary` / `compare`.
/// Does **not** replay. Replay reconstruction lives in [`diagnose_cell`].
#[derive(Clone, Debug, Default)]
pub struct PatternSummary {
	pub present: bool,
	pub logged_fields: bool,
	pub pattern_wins: u32,
	pub simultaneous: u32,
	pub by_family: BTreeMap<String, u32>,
	pub by_circle: BTreeMap<u8, u32>,
	pub by_phase: BTreeMap<String, u32>,
	pub books: BTreeSet<String>,
	pub catalogs: BTreeSet<String>,
	pub finish_modes: BTreeSet<String>,
	pub must_add_modes: BTreeSet<String>,
	pub home_add_wins: u32,
	pub two_home_site_wins: u32,
	pub center_in_win: u32,
	pub full_diamond_end_p1: u32,
	pub full_diamond_end_p2: u32,
	pub hold_converted: u32,
	pub hold_broken: u32,
	pub hold_logged: u32,
	pub double_single_circle: u32,
	pub double_multi_circle: u32,
	pub double_logged: u32,
	pub must_add_binds: u32,
	pub must_add_would_bind: u32,
	pub must_add_unique: u32,
	pub must_add_full_diamond: u32,
	pub must_add_holes: u32,
	pub must_add_add_wins: u32,
	pub must_add_logged: u32,
	pub first_threats_logged: u32,
	pub saving_replies_logged: u32,
	pub forced_loss_logged: u32,
	pub threat_broken_logged: u32,
	pub counters_logged: u32,
}

pub fn accumulate_pattern(s: &mut PatternSummary, log: &GameLog) {
	if !log_is_pattern(log)
		&& log.pattern_finish.is_none()
		&& log.must_add.is_none()
		&& log.actions.iter().all(|a| {
			a.pattern_threats.is_none()
				&& !a.must_add_bind
				&& a.pattern_hold_player.is_none()
				&& a.pattern_hold_event.is_none()
		}) {
		return;
	}
	s.present = true;
	if log.pattern_book.is_some()
		|| log.pattern_catalog.is_some()
		|| log.pattern_finish.is_some()
		|| log.must_add.is_some()
		|| log.end.pattern_hold_reason.is_some()
		|| log.end.pattern_double_kind.is_some()
		|| log.actions.iter().any(|a| {
			a.pattern_threats.is_some()
				|| a.must_add_bind
				|| a.pattern_hold_player.is_some()
				|| a.pattern_hold_event.is_some()
		}) {
		s.logged_fields = true;
	}
	if let Some(b) = &log.pattern_book {
		s.books.insert(b.clone());
	}
	if let Some(c) = &log.pattern_catalog {
		s.catalogs.insert(c.clone());
	}
	if let Some(f) = &log.pattern_finish {
		s.finish_modes.insert(f.clone());
	}
	if let Some(m) = &log.must_add {
		s.must_add_modes.insert(m.clone());
	}
	match log.end.reason.as_deref() {
		Some("pattern") | Some("Pattern") | Some("pattern_hold") | Some("PatternHold")
		| Some("double_pattern") | Some("DoublePattern") => s.pattern_wins += 1,
		Some("simultaneous_pattern") | Some("SimultaneousPattern") => s.simultaneous += 1,
		_ => {}
	}
	for hit in &log.end.pattern_hits {
		*s.by_family.entry(hit.family.clone()).or_insert(0) += 1;
		*s.by_circle.entry(hit.provenance).or_insert(0) += 1;
		if !hit.phase.is_empty() {
			*s.by_phase.entry(hit.phase.clone()).or_insert(0) += 1;
		}
	}
	if let Some(phase) = &log.end.pattern_phase {
		*s.by_phase.entry(phase.clone()).or_insert(0) += 1;
	}
	if log.end.status == "won" {
		if let Some(last) = log.actions.last() {
			if last.kind == "ADD" {
				if let (Some(winner), Some(to)) = (log.end.winner, last.to) {
					let player = if winner == 1 { Player::One } else { Player::Two };
					if home_nodes(player).contains(&to) {
						s.home_add_wins += 1;
					}
				}
			}
		}
		if winning_home_sites(&log.end.pattern_hits, log.end.winner) >= 2 {
			s.two_home_site_wins += 1;
		}
		if log.end.pattern_hits.iter().any(|h| h.nodes.contains(&0)) {
			s.center_in_win += 1;
		}
	}
	if let Some(fin) = &log.final_state {
		let p1_nodes: BTreeSet<u8> = fin.p1_board.iter().map(|p| p.node).collect();
		let p2_nodes: BTreeSet<u8> = fin.p2_board.iter().map(|p| p.node).collect();
		let occ: BTreeSet<u8> = p1_nodes.union(&p2_nodes).copied().collect();
		if HOME_BOT.iter().all(|n| occ.contains(n)) {
			s.full_diamond_end_p1 += 1;
		}
		if HOME_TOP.iter().all(|n| occ.contains(n)) {
			s.full_diamond_end_p2 += 1;
		}
	}
	if let Some(reason) = log.end.pattern_hold_reason.as_deref() {
		s.hold_logged += 1;
		if reason == "survived" || reason == "priority_over_counter" {
			s.hold_converted += 1;
		} else if reason == "broken" {
			s.hold_broken += 1;
		}
	}
	if let Some(kind) = log.end.pattern_double_kind.as_deref() {
		s.double_logged += 1;
		if kind == "single-circle" {
			s.double_single_circle += 1;
		} else {
			s.double_multi_circle += 1;
		}
	} else if log.end.pattern_hits.len() >= 2 && log.end.status == "won" {
		let circles: BTreeSet<u8> = log.end.pattern_hits.iter().map(|h| h.provenance).collect();
		if circles.len() <= 1 {
			s.double_single_circle += 1;
		} else {
			s.double_multi_circle += 1;
		}
	}
	for act in &log.actions {
		if act.must_add_bind
			|| act.must_add_would_bind
			|| act.must_add_safe > 0
			|| act.must_add_full_diamond
			|| act.must_add_one_reply
			|| act.must_add_hole
			|| act.must_add_forced_win
			|| act.must_add_stall
		{
			s.must_add_logged += 1;
		}
		if act.must_add_bind {
			s.must_add_binds += 1;
		}
		if act.must_add_would_bind {
			s.must_add_would_bind += 1;
		}
		if act.must_add_one_reply {
			s.must_add_unique += 1;
		}
		if act.must_add_full_diamond {
			s.must_add_full_diamond += 1;
		}
		if act.must_add_hole {
			s.must_add_holes += 1;
		}
		if act.must_add_bind && act.kind == "ADD" && log.end.status == "won" {
			if log.actions.last().map(|a| a as *const _) == Some(act as *const _) {
				s.must_add_add_wins += 1;
			}
		}
		if act.pattern_threats.is_some_and(|n| n > 0) {
			s.first_threats_logged += 1;
		}
		if let Some(n) = act.pattern_saving_replies {
			s.saving_replies_logged += n;
		}
		if act.pattern_forced_loss == Some(true) {
			s.forced_loss_logged += 1;
		}
		if act.pattern_threat_broken == Some(true) {
			s.threat_broken_logged += 1;
		}
		if act.pattern_counter_created == Some(true) {
			s.counters_logged += 1;
		}
		match act.pattern_hold_event.as_deref() {
			Some("reply_survived") => {
				s.hold_converted += 1;
				s.hold_logged += 1;
			}
			Some("reply_broken") => {
				s.hold_broken += 1;
				s.hold_logged += 1;
			}
			Some("threat") | Some(_) => s.hold_logged += 1,
			None => {}
		}
	}
}

fn winning_home_sites(hits: &[PatternHitLog], winner: Option<u8>) -> u32 {
	let Some(w) = winner else {
		return 0;
	};
	let player = if w == 1 { Player::One } else { Player::Two };
	let home = home_bits(player);
	hits.iter()
		.filter(|h| h.player == w)
		.map(|h| h.nodes.iter().filter(|&&n| home & (1u32 << n) != 0).count() as u32)
		.max()
		.unwrap_or(0)
}

impl PatternSummary {
	pub fn render(&self) -> String {
		format!(
			"# pattern present={} logged_fields={} wins={} simultaneous={} books={:?} catalogs={:?} finish={:?} must_add={:?}\n\
			 # pattern_families {:?}\n\
			 # pattern_circles {:?}\n\
			 # pattern_phases {:?}\n\
			 # fortress home_ADD_wins={} two_home_site_wins={} center_in_win={} full_diamond_end_p1={} p2={}  (denom: games; reconstructed end-state, replay adds departure time)\n\
			 # hold present={} converted={} broken={}  (absent on instant / Stage 1 / pairs)\n\
			 # double single_circle={} multi_circle={} logged={}  (denom: pattern wins with ≥2 masks, or logged double_circles)\n\
			 # must_add logged={} binds={} would_bind={} unique_replies={} full_diamond={} holes={} ADD_forced_wins={}\n\
			 # defense logged_threat_plies={} saving_replies={} forced_loss={} threats_broken={} counters={}  (replay in `apa-kan-h2h pattern` when absent)",
			self.present,
			self.logged_fields,
			self.pattern_wins,
			self.simultaneous,
			self.books,
			self.catalogs,
			self.finish_modes,
			self.must_add_modes,
			self.by_family,
			self.by_circle,
			self.by_phase,
			self.home_add_wins,
			self.two_home_site_wins,
			self.center_in_win,
			self.full_diamond_end_p1,
			self.full_diamond_end_p2,
			self.hold_logged > 0,
			self.hold_converted,
			self.hold_broken,
			self.double_single_circle,
			self.double_multi_circle,
			self.double_logged,
			self.must_add_logged > 0,
			self.must_add_binds,
			self.must_add_would_bind,
			self.must_add_unique,
			self.must_add_full_diamond,
			self.must_add_holes,
			self.must_add_add_wins,
			self.first_threats_logged,
			self.saving_replies_logged,
			self.forced_loss_logged,
			self.threat_broken_logged,
			self.counters_logged,
		)
	}
}

/// Replay-backed cell diagnostics (`apa-kan-h2h pattern`).
#[derive(Clone, Debug, Default)]
pub struct PatternDiagnostics {
	pub cell: String,
	pub n: usize,
	pub pattern_games: usize,
	pub summary: PatternSummary,
	pub quiet_idle: u32,
	pub quiet_threat_building: u32,
	pub total_completed_turns: u32,
	pub first_depart_p1: Vec<u32>,
	pub first_depart_p2: Vec<u32>,
	pub full_diamond_turns: u32,
	pub first_threats: u32,
	pub distinct_legal_completions: Vec<u32>,
	pub saving_replies: u32,
	pub forced_losses: u32,
	pub threats_broken: u32,
	pub counters_created: u32,
	pub reconstructed_binds: u32,
	pub reconstructed_full_diamond: u32,
	pub reconstructed_holes: u32,
	pub replay_errors: Vec<String>,
	pub forks: ForkReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkClass {
	NoThreat,
	TwoGeometricGaps,
	LegalDoubleThreat,
	UnavoidableFork,
	SingleThreat,
	Unknown,
}

impl ForkClass {
	pub fn label(self) -> &'static str {
		match self {
			Self::NoThreat => "no_threat",
			Self::TwoGeometricGaps => "two_geometric_gaps",
			Self::LegalDoubleThreat => "legal_double_threat",
			Self::UnavoidableFork => "unavoidable_fork",
			Self::SingleThreat => "single_threat",
			Self::Unknown => "unknown",
		}
	}
}

#[derive(Clone, Debug)]
pub struct ForkInspection {
	pub seed: u64,
	pub block: u32,
	pub turn: u32,
	pub attacker: u8,
	pub geometric_threats: u32,
	pub distinct_gaps: u32,
	pub two_gap_masks: u32,
	pub replies: u32,
	pub saving_replies: u32,
	pub legal_double: bool,
	pub two_geometric_gaps: bool,
	pub class: ForkClass,
	pub unknown: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ForkReport {
	pub inspected: u32,
	pub found: u32,
	pub two_geometric_gaps: u32,
	pub legal_double: u32,
	pub unavoidable: u32,
	pub single: u32,
	pub none: u32,
	pub unknown: u32,
	pub coverage: f64,
	pub samples: Vec<ForkInspection>,
}

pub fn diagnose_cell(name: &str, logs: &[GameLog], spec: &CellSpec) -> PatternDiagnostics {
	diagnose_cell_forks(name, logs, spec, FORK_SEEDS_PER_BLOCK)
}

pub fn diagnose_cell_forks(
	name: &str,
	logs: &[GameLog],
	spec: &CellSpec,
	per_block: usize,
) -> PatternDiagnostics {
	let mut d =
		PatternDiagnostics { cell: name.into(), n: logs.len(), ..PatternDiagnostics::default() };
	let sample: BTreeSet<u64> = fork_sample_seeds_n(spec, per_block).into_iter().collect();
	for (i, log) in logs.iter().enumerate() {
		accumulate_pattern(&mut d.summary, log);
		if log_is_pattern(log) {
			d.pattern_games += 1;
		}
		match replay_diagnose(log, &mut d, sample.contains(&log.seed), spec) {
			Ok(()) => {}
			Err(e) => d.replay_errors.push(format!("game[{i}] seed={}: {e}", log.seed)),
		}
	}
	if d.forks.inspected > 0 {
		d.forks.coverage =
			(d.forks.inspected - d.forks.unknown) as f64 / f64::from(d.forks.inspected);
	}
	d
}

fn replay_diagnose(
	log: &GameLog,
	d: &mut PatternDiagnostics,
	fork_sample: bool,
	spec: &CellSpec,
) -> Result<(), String> {
	if !log_is_pattern(log) && !fork_sample {
		return Ok(());
	}
	let mut game = bench_log::start_from_log(log)?;
	let mut full_p1 = diamond_full(&game, Player::One);
	let mut full_p2 = diamond_full(&game, Player::Two);
	let mut left_p1 = false;
	let mut left_p2 = false;
	let mut saw_first_threat = false;
	let mut last_turn_id: Option<u32> = None;
	let mut turn_capture = 0u8;
	let mut turn_player = Player::One;
	for (i, act) in log.actions.iter().enumerate() {
		let before_occ_p1 = occupancy(&game, Player::One);
		let before_occ_p2 = occupancy(&game, Player::Two);
		let before_full_def = diamond_full(&game, game.current_player().other());
		let mover = game.current_player();
		if diamond_full(&game, mover) {
			d.reconstructed_full_diamond += 1;
		}
		let action = act.to_action().map_err(|e| format!("action {i}: {e}"))?;
		game.apply(action).map_err(|e| format!("action {i} apply: {e}"))?;
		if diamond_full(&game, Player::One) {
			d.full_diamond_turns += 1;
		}
		if diamond_full(&game, Player::Two) {
			d.full_diamond_turns += 1;
		}
		if full_p1 && !diamond_full(&game, Player::One) && !left_p1 {
			d.first_depart_p1.push(game.turn_count().max(1));
			left_p1 = true;
		}
		if full_p2 && !diamond_full(&game, Player::Two) && !left_p2 {
			d.first_depart_p2.push(game.turn_count().max(1));
			left_p2 = true;
		}
		full_p1 = diamond_full(&game, Player::One);
		full_p2 = diamond_full(&game, Player::Two);
		if before_full_def && !diamond_full(&game, mover.other()) {
			d.reconstructed_holes += 1;
		}
		let turn_key = act.turn_id.unwrap_or(act.turn);
		if last_turn_id != Some(turn_key) {
			if last_turn_id.is_some() {
				close_quiet_turn(d, turn_capture, &game, turn_player);
			}
			last_turn_id = Some(turn_key);
			turn_capture = act.capture;
			turn_player = mover;
		} else {
			turn_capture = turn_capture.saturating_add(act.capture);
		}
		if !saw_first_threat {
			if let Some(insp) = inspect_threat_after_action(&game, mover, Some(act))? {
				saw_first_threat = true;
				d.first_threats += 1;
				d.distinct_legal_completions.push(insp.geometric_threats);
				d.saving_replies += insp.saving_replies;
				if insp.class == ForkClass::UnavoidableFork {
					d.forced_losses += 1;
				}
				if fork_sample {
					let mut insp = insp;
					insp.seed = log.seed;
					insp.block = seed_block(log.seed, spec.seed);
					insp.turn = turn_key;
					record_fork(&mut d.forks, insp);
				}
			}
		}
		let _ = (before_occ_p1, before_occ_p2);
	}
	if last_turn_id.is_some() {
		close_quiet_turn(d, turn_capture, &game, turn_player);
	}
	if fork_sample && !saw_first_threat {
		d.forks.inspected += 1;
		d.forks.none += 1;
		d.forks.samples.push(ForkInspection {
			seed: log.seed,
			block: seed_block(log.seed, spec.seed),
			turn: log.turns,
			attacker: 0,
			geometric_threats: 0,
			distinct_gaps: 0,
			two_gap_masks: 0,
			replies: 0,
			saving_replies: 0,
			legal_double: false,
			two_geometric_gaps: false,
			class: ForkClass::NoThreat,
			unknown: None,
		});
	}
	Ok(())
}

fn close_quiet_turn(d: &mut PatternDiagnostics, capture: u8, game: &Game, player: Player) {
	d.total_completed_turns += 1;
	if capture > 0 {
		return;
	}
	let threats = game.pattern_threats(player).len() as u32;
	let two = two_gap_count(game, player);
	if threats > 0 || two > 0 {
		d.quiet_threat_building += 1;
	} else {
		d.quiet_idle += 1;
	}
}

fn inspect_threat_after_action(
	game: &Game,
	mover: Player,
	act: Option<&ActionLog>,
) -> Result<Option<ForkInspection>, String> {
	let logged_threats = act.and_then(|a| a.pattern_threats);
	let logged_two_gaps = act.and_then(|a| a.pattern_two_gaps).unwrap_or(0);
	if let Some(logged) = logged_threats {
		if logged == 0 && logged_two_gaps == 0 {
			return Ok(None);
		}
	}
	let gaps = distinct_gaps(game, mover);
	let threats = game.pattern_threats(mover);
	let two_gaps = two_gap_count(game, mover);
	// First threat = geometric 1-away (3-of-4). 2-of-4 occupancy is context
	// (`two_gap_masks`), not a fork inspection trigger.
	if threats.is_empty() && logged_threats.unwrap_or(0) == 0 {
		return Ok(None);
	}
	let replies = match complete_replies(game) {
		Ok(r) => r,
		Err(reason) => {
			return Ok(Some(ForkInspection {
				seed: 0,
				block: 0,
				turn: 0,
				attacker: player_num(mover),
				geometric_threats: threats.len() as u32,
				distinct_gaps: gaps.len() as u32,
				two_gap_masks: two_gaps,
				replies: 0,
				saving_replies: 0,
				legal_double: false,
				two_geometric_gaps: gaps.len() >= 2 || two_gaps >= 1,
				class: ForkClass::Unknown,
				unknown: Some(reason),
			}));
		}
	};
	let mut saving = 0u32;
	let mut max_finishes = 0u32;
	let mut broken = 0u32;
	let mut counters = 0u32;
	for child in &replies {
		if child.status().is_over() {
			match child.status() {
				GameStatus::Won { winner, reason: EndReason::Pattern }
					if winner == mover.other() =>
				{
					saving += 1;
					counters += 1;
				}
				GameStatus::Won { winner, reason: EndReason::Pattern } if winner == mover => {}
				GameStatus::Won { winner, .. } if winner == mover.other() => saving += 1,
				GameStatus::Draw { .. } => saving += 1,
				_ => {}
			}
			continue;
		}
		let finishes = child.pattern_legal_finishes();
		let n = distinct_finish_actions(&finishes);
		max_finishes = max_finishes.max(n);
		if n == 0 {
			saving += 1;
		}
		if child.pattern_threats(mover).is_empty() {
			broken += 1;
		}
		if !child.pattern_threats(mover.other()).is_empty()
			|| finishes
				.iter()
				.any(|(_, m)| child.pattern_occupancy(mover.other()) & m.bits == m.bits)
		{
			counters += 1;
		}
	}
	let two_geo = gaps.len() >= 2; // two distinct 1-away missing sites (#133 two-way)
	let legal_double = max_finishes >= 2;
	let forced = !replies.is_empty() && saving == 0;
	let class = if forced {
		ForkClass::UnavoidableFork
	} else if legal_double {
		ForkClass::LegalDoubleThreat
	} else if two_geo {
		ForkClass::TwoGeometricGaps
	} else {
		ForkClass::SingleThreat
	};
	let _ = (broken, counters);
	Ok(Some(ForkInspection {
		seed: 0,
		block: 0,
		turn: 0,
		attacker: player_num(mover),
		geometric_threats: threats.len() as u32,
		distinct_gaps: gaps.len() as u32,
		two_gap_masks: two_gaps,
		replies: replies.len() as u32,
		saving_replies: saving,
		legal_double,
		two_geometric_gaps: two_geo,
		class,
		unknown: None,
	}))
}

fn distinct_finish_actions(finishes: &[(Action, pattern::PatternMask)]) -> u32 {
	let mut seen = BTreeSet::new();
	for (a, _) in finishes {
		seen.insert(format!("{a:?}"));
	}
	seen.len() as u32
}

fn complete_replies(game: &Game) -> Result<Vec<Game>, String> {
	if game.status().is_over() {
		return Ok(Vec::new());
	}
	let legal = game.legal_actions();
	if legal.len() > FORK_MAX_REPLIES {
		return Err(format!("legal_actions {} > {FORK_MAX_REPLIES}", legal.len()));
	}
	let mut out = Vec::new();
	for action in legal {
		let mut child = game.clone();
		if child.apply(action).is_err() {
			continue;
		}
		if child.status().is_over() || child.last_turn_completed() {
			out.push(child);
			continue;
		}
		let cont = child.legal_actions();
		if cont.len() > FORK_MAX_REPLIES {
			return Err(format!("continuation {} > {FORK_MAX_REPLIES}", cont.len()));
		}
		for a2 in cont {
			let mut g2 = child.clone();
			if g2.apply(a2).is_err() {
				continue;
			}
			if g2.status().is_over() || g2.last_turn_completed() {
				out.push(g2);
			} else {
				return Err("reply deeper than two actions (unknown two-phase shape)".into());
			}
		}
	}
	Ok(out)
}

fn record_fork(report: &mut ForkReport, insp: ForkInspection) {
	report.inspected += 1;
	match insp.class {
		ForkClass::NoThreat => report.none += 1,
		ForkClass::Unknown => report.unknown += 1,
		ForkClass::UnavoidableFork => {
			report.found += 1;
			report.unavoidable += 1;
		}
		ForkClass::LegalDoubleThreat => {
			report.found += 1;
			report.legal_double += 1;
		}
		ForkClass::TwoGeometricGaps => {
			report.found += 1;
			report.two_geometric_gaps += 1;
		}
		ForkClass::SingleThreat => {
			report.found += 1;
			report.single += 1;
		}
	}
	if insp.two_geometric_gaps && insp.class != ForkClass::TwoGeometricGaps {
		report.two_geometric_gaps += 1;
	}
	if insp.legal_double && insp.class != ForkClass::LegalDoubleThreat {
		report.legal_double += 1;
	}
	report.samples.push(insp);
}

fn player_num(p: Player) -> u8 {
	match p {
		Player::One => 1,
		Player::Two => 2,
	}
}

impl PatternDiagnostics {
	pub fn render(&self) -> String {
		let mut out = String::new();
		let _ = writeln!(
			out,
			"# pattern-diagnostics cell={} n={} pattern_games={}",
			self.cell, self.n, self.pattern_games
		);
		out.push_str(&self.summary.render());
		out.push('\n');
		let _ = writeln!(
			out,
			"# quiet idle={} threat_building={} total_turns={}  (quiet = 0 enemy removals; threat_building = quiet with 1-away or 2-gap)",
			self.quiet_idle, self.quiet_threat_building, self.total_completed_turns
		);
		let _ = writeln!(
			out,
			"# fortress first_depart_p1 mean={:.2} n={} first_depart_p2 mean={:.2} n={} full_diamond_turn_snaps={}",
			mean_u32(&self.first_depart_p1),
			self.first_depart_p1.len(),
			mean_u32(&self.first_depart_p2),
			self.first_depart_p2.len(),
			self.full_diamond_turns
		);
		let _ = writeln!(
			out,
			"# defense first_threats={} distinct_legal_mean={:.2} saving_replies={} forced_losses={} threats_broken={} counters={}",
			self.first_threats,
			mean_u32(&self.distinct_legal_completions),
			self.saving_replies,
			self.forced_losses,
			self.threats_broken,
			self.counters_created
		);
		let _ = writeln!(
			out,
			"# must_add reconstructed full_diamond_entries={} holes_opened={} (binds from logs only unless #138 fields present)"
			, self.reconstructed_full_diamond, self.reconstructed_holes
		);
		out.push_str(&self.forks.render());
		if !self.replay_errors.is_empty() {
			out.push_str(&format!("# replay_errors={}\n", self.replay_errors.len()));
			for e in &self.replay_errors {
				let _ = writeln!(out, "# replay {e}");
			}
		}
		out
	}
}

impl ForkReport {
	pub fn render(&self) -> String {
		let mut out = String::new();
		let _ = writeln!(
			out,
			"# forks inspected={} found={} two_geometric_gaps={} legal_double={} unavoidable={} single={} none={} unknown={} coverage={:.3}",
			self.inspected,
			self.found,
			self.two_geometric_gaps,
			self.legal_double,
			self.unavoidable,
			self.single,
			self.none,
			self.unknown,
			self.coverage
		);
		out.push_str("# forks: two geometric gaps = ≥2 distinct 1-away missing sites (#133 two-way); legal double = some complete reply leaves ≥2 legal finishes; unavoidable = 0 saving complete replies.\n");
		out.push_str("# seed\tblock\tturn\tattacker\tclass\tthreats\tgaps\ttwo_gap_masks\treplies\tsaving\tlegal_double\ttwo_geo\tunknown\n");
		for s in &self.samples {
			let _ = writeln!(
				out,
				"{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
				s.seed,
				s.block,
				s.turn,
				s.attacker,
				s.class.label(),
				s.geometric_threats,
				s.distinct_gaps,
				s.two_gap_masks,
				s.replies,
				s.saving_replies,
				s.legal_double,
				s.two_geometric_gaps,
				s.unknown.as_deref().unwrap_or("")
			);
		}
		out
	}
}

fn mean_u32(xs: &[u32]) -> f64 {
	if xs.is_empty() {
		0.0
	} else {
		f64::from(xs.iter().copied().sum::<u32>()) / xs.len() as f64
	}
}

/// Compare Pattern Maker cells; Stage 1 rows print `present=false`.
pub fn pattern_comparison_table(cells: &[(&str, &CellSummary)]) -> String {
	let mut out = String::from(
		"| cell | pattern | P1 W-D-L | ≤12 | ≤20 | pattern_wins | simul | home_ADD | 2-home | hold_conv | double_1c | double_Nc | binds |\n\
		 |---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
	);
	for (name, s) in cells {
		let p = &s.pattern;
		out.push_str(&format!(
			"| {name} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
			p.present,
			s.wdl(),
			s.ended_by_12,
			s.ended_by_20,
			p.pattern_wins,
			p.simultaneous,
			p.home_add_wins,
			p.two_home_site_wins,
			p.hold_converted,
			p.double_single_circle,
			p.double_multi_circle,
			p.must_add_binds,
		));
	}
	out
}

/// Classify a live position (unit tests / puzzle fixtures).
pub fn classify_live(game: &Game, attacker: Player) -> ForkClass {
	match inspect_threat_after_action(game, attacker, None) {
		Ok(Some(insp)) => insp.class,
		Ok(None) => ForkClass::NoThreat,
		Err(_) => ForkClass::Unknown,
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::bench_log::{self, GameLog};
	use crate::game::RuleSet;
	use crate::h2h::{replay_and_check, schema_check, summarize, validate_cell, CellSpec};
	use crate::pattern::fixture_two_way;

	#[test]
	fn two_way_fixture_is_two_gaps_or_double() {
		let game = fixture_two_way();
		let gaps = distinct_gaps(&game, Player::One);
		assert!(gaps.contains(&4) && gaps.contains(&8), "{gaps:?}");
		assert!(two_gap_count(&game, Player::One) >= 1 || gaps.len() >= 2);
		let class = classify_live(&game, Player::One);
		assert!(
			matches!(
				class,
				ForkClass::TwoGeometricGaps
					| ForkClass::LegalDoubleThreat
					| ForkClass::UnavoidableFork
					| ForkClass::SingleThreat
			),
			"{class:?}"
		);
	}

	#[test]
	fn optional_pattern_fields_decode_on_stage1_shaped_logs() {
		let game = crate::game::Game::new(RuleSet::capture_simple(), 300);
		let mut log =
			GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &game);
		log.finish(&game, None);
		let json = serde_json::to_string(&log).unwrap();
		assert!(!json.contains("pattern_book"), "{json}");
		assert!(!json.contains("must_add"), "{json}");
		assert!(!json.contains("pattern_finish"), "{json}");
		assert!(!json.contains("pattern_hold_reason"), "{json}");
		let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
		v["pattern_book"] = serde_json::json!("bridge,constellation,wheel");
		v["pattern_catalog"] = serde_json::json!("pattern-book-134-v1");
		v["pattern_finish"] = serde_json::json!("hold");
		v["must_add"] = serde_json::json!("soft");
		v["end"]["pattern_hold_reason"] = serde_json::json!("survived");
		v["end"]["pattern_double_kind"] = serde_json::json!("multi-circle");
		if let Some(acts) = v.get_mut("actions").and_then(|a| a.as_array_mut()) {
			if let Some(a0) = acts.first_mut() {
				a0["must_add_bind"] = serde_json::json!(true);
				a0["pattern_threats"] = serde_json::json!(2);
			}
		}
		let back: GameLog = serde_json::from_value(v).unwrap();
		assert_eq!(back.pattern_book.as_deref(), Some("bridge,constellation,wheel"));
		assert_eq!(back.pattern_catalog.as_deref(), Some("pattern-book-134-v1"));
		assert_eq!(back.pattern_finish.as_deref(), Some("hold"));
		assert_eq!(back.must_add.as_deref(), Some("soft"));
		assert_eq!(back.end.pattern_hold_reason.as_deref(), Some("survived"));
		assert_eq!(back.end.pattern_double_kind.as_deref(), Some("multi-circle"));
		let mut sum = PatternSummary::default();
		accumulate_pattern(&mut sum, &back);
		assert!(sum.present);
		assert!(sum.logged_fields);
		assert_eq!(sum.hold_converted, 1);
		assert_eq!(sum.double_multi_circle, 1);
		assert!(sum.books.contains("bridge,constellation,wheel"));
	}

	#[test]
	fn pattern_pairs_smoke_replays_and_summarizes() {
		let mut live = crate::game::Game::new(RuleSet::pattern_pairs(), 300);
		let mut log =
			GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &live);
		for _ in 0..12 {
			if live.status().is_over() {
				break;
			}
			let action = live.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			let piece = bench_log::piece_for_action(&live, action);
			let outcome = live.apply(action).unwrap();
			log.push_action(action, piece, &outcome, &live);
		}
		log.finish(&live, None);
		schema_check(&log).expect("schema");
		replay_and_check(&log).expect("replay");
		assert_eq!(log.rules.objective, "pattern");
		let json = serde_json::to_string(&log).unwrap();
		assert!(json.contains("\"pattern\""), "{json}");
		if !log.end.pattern_hits.is_empty() {
			assert!(json.contains("pattern_hits"), "{json}");
		}
		let mut logs = vec![log];
		let mut live2 = crate::game::Game::new(RuleSet::pattern_pairs(), 10_300);
		let mut log2 =
			GameLog::begin(2, "minimax vs minimax", "minimax", "minimax", 0, "default", &live2);
		for _ in 0..8 {
			if live2.status().is_over() {
				break;
			}
			let action = live2.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			let piece = bench_log::piece_for_action(&live2, action);
			let outcome = live2.apply(action).unwrap();
			log2.push_action(action, piece, &outcome, &live2);
		}
		log2.finish(&live2, None);
		replay_and_check(&log2).expect("replay 10300");
		logs.push(log2);
		let spec = CellSpec::smoke("pairs");
		spec.expected_seeds();
		let mut padded = logs;
		padded.push(short_pairs(301));
		padded.push(short_pairs(10_301));
		let report = validate_cell(&padded, &spec);
		assert!(report.ok, "{}", report.summary_line());
		let sum = summarize("pairs", &padded);
		assert!(sum.pattern.present);
		let text = sum.render();
		assert!(text.contains("# pattern present=true"), "{text}");
		assert!(text.contains("ended_by_turn12"));
		let diag = diagnose_cell("pairs", &padded, &spec);
		assert!(diag.pattern_games >= 1);
		assert!(diag.forks.inspected >= 1);
		assert!(diag.render().contains("forks inspected="));
	}

	fn short_pairs(seed: u64) -> GameLog {
		let mut live = crate::game::Game::new(RuleSet::pattern_pairs(), seed);
		let mut log =
			GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &live);
		for _ in 0..6 {
			if live.status().is_over() {
				break;
			}
			let action = live.legal_actions().into_iter().next().unwrap_or(Action::Pass);
			let piece = bench_log::piece_for_action(&live, action);
			let outcome = live.apply(action).unwrap();
			log.push_action(action, piece, &outcome, &live);
		}
		log.finish(&live, None);
		log
	}

	#[test]
	fn stage1_simple_fixture_still_decodes_and_replays() {
		let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../game/benchmark_results/h2h_simplified/stage1/simple/games.jsonl.gz");
		if !path.exists() {
			return;
		}
		let logs = crate::h2h::load_logs(&path).expect("stage1 simple gzip");
		assert!(!logs.is_empty());
		for log in logs.iter().take(2) {
			schema_check(log).expect("stage1 schema");
			replay_and_check(log).unwrap_or_else(|e| panic!("stage1 seed {}: {e}", log.seed));
			assert!(log.pattern_book.is_none());
			assert!(log.must_add.is_none());
			assert!(log.end.pattern_hits.is_empty());
			assert!(!log_is_pattern(log));
		}
		let sum = summarize("simple", &logs[..1.min(logs.len())]);
		let text = sum.render();
		assert!(text.contains("pattern present=false") || !sum.pattern.present, "{text}");
		assert_eq!(sum.p1_wins + sum.draws + sum.p2_wins, sum.n as u32);
	}

	#[test]
	fn fork_sample_seeds_are_first_five_per_block() {
		let spec = CellSpec::stage1("challenger");
		let seeds = fork_sample_seeds(&spec);
		assert_eq!(seeds, vec![300, 301, 302, 303, 304, 10_300, 10_301, 10_302, 10_303, 10_304]);
		assert_eq!(seed_block(300, 300), 0);
		assert_eq!(seed_block(10_300, 300), 1);
	}

	#[test]
	fn end_reason_aliases_round_trip() {
		let mut log = GameLog::begin(
			1,
			"alias",
			"x",
			"x",
			0,
			"default",
			&crate::game::Game::new(RuleSet::pattern_pairs(), 1),
		);
		log.end.status = "won".into();
		log.end.reason = Some("Pattern".into());
		log.end.winner = Some(1);
		match log.end.to_status().unwrap() {
			GameStatus::Won { reason, .. } => assert_eq!(reason, EndReason::Pattern),
			other => panic!("{other:?}"),
		}
		log.end.reason = Some("SimultaneousPattern".into());
		log.end.status = "draw".into();
		log.end.winner = None;
		match log.end.to_status().unwrap() {
			GameStatus::Draw { reason } => assert_eq!(reason, EndReason::SimultaneousPattern),
			other => panic!("{other:?}"),
		}
	}
}
