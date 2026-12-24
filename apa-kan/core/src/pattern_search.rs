//! Offline #135 search: rank the 35 catalog triples, discover novel 4-node
//! families, and freeze one challenger from Stage 1 seed block 300–374 only.
//!
//! Held-out block 10300–10374 is scored after the freeze and never changes it.
//! Pattern Maker H2H results are not consulted (none exist on this SHA).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::bench_log::{self, GameLog};
use crate::board::{Board, NodeId};
use crate::game::{Game, GameStatus, Player};
use crate::h2h;
use crate::pattern_catalog::{
	all_pairs_distance, all_triples, bits_to_array4, bits_to_nodes, board_automorphisms,
	canonical_bits, home_bot_bits, home_top_bits, map_bits, mask_pairwise_stats, nodes_to_bits,
	p1_home_bits, p2_home_bits, printed_circle_cycles, Bits, Catalog, Family, PatternMask, Triple,
	CATALOG_VERSION, DEFAULT_TRIPLE, HOME_BOT, HOME_TOP, RING_I, RING_O, RING_S,
};

pub const SELECT_LO: u64 = 300;
pub const SELECT_HI: u64 = 374;
pub const HOLDOUT_LO: u64 = 10_300;
pub const HOLDOUT_HI: u64 = 10_374;

const N_NODES: usize = 25;

/// Explicit selection weights. More masks is not treated as better.
#[derive(Clone, Copy, Debug)]
pub struct ScoreWeights {
	pub shared_prep: f64,
	pub anti_fortress: f64,
	pub balance: f64,
	pub one_away: f64,
	pub readability: f64,
	pub coverage: f64,
	pub diversity: f64,
	pub overlap_penalty: f64,
	pub early_penalty: f64,
	pub two_gap: f64,
}

impl Default for ScoreWeights {
	fn default() -> Self {
		Self {
			shared_prep: 1.5,
			anti_fortress: 3.5,
			balance: 1.5,
			one_away: 1.0,
			readability: 1.2,
			coverage: 0.6,
			diversity: 1.0,
			overlap_penalty: 1.0,
			early_penalty: 1.5,
			two_gap: 0.3,
		}
	}
}

#[derive(Clone, Debug)]
pub struct OccupancySnap {
	pub seed: u64,
	pub game: u32,
	pub pairing_index: u32,
	pub action_i: u32,
	pub turn: u32,
	pub occ: [Bits; 2],
	pub to_move: u8,
	pub over: bool,
}

#[derive(Clone, Debug)]
pub struct BlockReplay {
	pub label: String,
	pub lo: u64,
	pub hi: u64,
	pub games: usize,
	pub actions: usize,
	pub snaps: Vec<OccupancySnap>,
	pub game_meta: Vec<GameMeta>,
}

#[derive(Clone, Debug)]
pub struct GameMeta {
	pub seed: u64,
	pub game: u32,
	pub pairing_index: u32,
	pub turns: u32,
	pub actions: usize,
}

fn occupancy(game: &Game) -> [Bits; 2] {
	let mut o = [0u32; 2];
	for (node, tile) in game.tiles() {
		o[tile.owner.index()] |= 1u32 << node;
	}
	o
}

fn snap_of(log: &GameLog, game: &Game, action_i: u32, turn: u32) -> OccupancySnap {
	OccupancySnap {
		seed: log.seed,
		game: log.game,
		pairing_index: log.pairing_index.unwrap_or(0),
		action_i,
		turn,
		occ: occupancy(game),
		to_move: match game.current_player() {
			Player::One => 1,
			Player::Two => 2,
		},
		over: game.status().is_over(),
	}
}

/// Replay every logged action and record post-resolution occupancy.
pub fn replay_block(
	logs: &[GameLog],
	lo: u64,
	hi: u64,
	label: &str,
) -> Result<BlockReplay, String> {
	let mut snaps = Vec::new();
	let mut game_meta = Vec::new();
	let mut actions = 0usize;
	for log in logs {
		if log.seed < lo || log.seed > hi {
			continue;
		}
		let mut game = bench_log::start_from_log(log)?;
		snaps.push(snap_of(log, &game, 0, 0));
		for (i, act) in log.actions.iter().enumerate() {
			let action =
				act.to_action().map_err(|e| format!("seed {} action {i}: {e}", log.seed))?;
			game.apply(action)
				.map_err(|e| format!("seed {} action {i} apply: {e}", log.seed))?;
			snaps.push(snap_of(log, &game, (i + 1) as u32, act.turn));
			actions += 1;
		}
		game_meta.push(GameMeta {
			seed: log.seed,
			game: log.game,
			pairing_index: log.pairing_index.unwrap_or(0),
			turns: log.turns,
			actions: log.actions.len(),
		});
	}
	game_meta.sort_by_key(|g| g.seed);
	Ok(BlockReplay {
		label: label.to_string(),
		lo,
		hi,
		games: game_meta.len(),
		actions,
		snaps,
		game_meta,
	})
}

#[derive(Clone, Debug, Serialize)]
pub struct TripleStatic {
	pub id: String,
	pub families: Vec<String>,
	pub unique_masks: usize,
	pub family_mask_sum: usize,
	pub overlap: usize,
	pub overlap_ratio: f64,
	pub center_masks: usize,
	pub max_home: u32,
	pub mean_home: f64,
	pub mean_diameter: f64,
	pub mean_pairwise: f64,
	pub node_coverage: Vec<u32>,
	pub coverage_evenness: f64,
	pub rotation_closed: bool,
	pub shared_2_setups: u32,
	pub branching_2_setups: u32,
	pub shared_prep_rate: f64,
	pub three_single_finish: u32,
	pub three_multi_finish: u32,
	pub three_dead: u32,
	pub readability_mean: f64,
	pub jaccard_from_default: f64,
	pub distinct_from_default: usize,
	pub is_default: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TripleReplay {
	pub id: String,
	pub games: usize,
	pub games_with_completion: u32,
	pub completion_rate: f64,
	pub p1_first: u32,
	pub p2_first: u32,
	pub simultaneous: u32,
	pub balance: f64,
	pub mean_first_turn: f64,
	pub median_first_turn: f64,
	pub early12: u32,
	pub early20: u32,
	pub early12_rate: f64,
	pub home2_finishes: u32,
	pub home1_finishes: u32,
	pub home0_finishes: u32,
	pub fortress_share: f64,
	pub one_away_positions: u32,
	pub one_away_rate: f64,
	pub two_gap_positions: u32,
	pub two_gap_rate: f64,
	pub family_first: BTreeMap<String, u32>,
	pub p1_home2: u32,
	pub p2_home2: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct TripleScore {
	pub id: String,
	pub score: f64,
	pub components: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TripleRow {
	pub rank: usize,
	pub id: String,
	pub score: f64,
	pub stat: TripleStatic,
	pub replay: TripleReplay,
	pub legal: LegalTripleSummary,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct LegalTripleSummary {
	pub evidence: String,
	pub positions_sampled: u32,
	pub legal_immediate_wins: u32,
	pub legal_double_immediate: u32,
	pub geometric_double_threats: u32,
	pub forced_forks: u32,
	pub false_forks: u32,
	pub unknown_forks: u32,
	pub saving_replies_positions: u32,
}

#[derive(Clone, Debug)]
pub struct ScoredTriple {
	pub triple: Triple,
	pub stat: TripleStatic,
	pub replay: TripleReplay,
	pub score: TripleScore,
	pub legal: LegalTripleSummary,
}

fn subset_masks<'a>(cat: &'a Catalog, t: Triple) -> Vec<&'a PatternMask> {
	let set: BTreeSet<Family> = t.families.into_iter().collect();
	cat.masks().iter().filter(|m| set.contains(&m.family)).collect()
}

fn three_subsets(bits: Bits) -> [Bits; 4] {
	let n = bits_to_nodes(bits);
	debug_assert_eq!(n.len(), 4);
	[bits & !(1u32 << n[0]), bits & !(1u32 << n[1]), bits & !(1u32 << n[2]), bits & !(1u32 << n[3])]
}

fn two_subsets(bits: Bits) -> [Bits; 6] {
	let n = bits_to_nodes(bits);
	debug_assert_eq!(n.len(), 4);
	let mut out = [0u32; 6];
	let mut w = 0;
	for i in 0..4 {
		for j in (i + 1)..4 {
			out[w] = (1u32 << n[i]) | (1u32 << n[j]);
			w += 1;
		}
	}
	out
}

pub fn triple_static(cat: &Catalog, board: &Board, t: Triple) -> TripleStatic {
	let masks = subset_masks(cat, t);
	let unique: BTreeSet<Bits> = masks.iter().map(|m| m.bits).collect();
	let family_mask_sum: usize = t.families.iter().map(|f| cat.family_count(*f)).sum();
	let overlap = family_mask_sum.saturating_sub(unique.len());
	let dist = all_pairs_distance(board);
	let mut node_coverage = vec![0u32; N_NODES];
	let mut home_sum = 0u32;
	let mut diam_sum = 0.0;
	let mut pair_sum = 0.0;
	let mut center = 0usize;
	for m in &masks {
		if m.contains_center() {
			center += 1;
		}
		home_sum += m.max_home_count();
		if let Some(nodes) = bits_to_array4(m.bits) {
			let (diam, mean) = mask_pairwise_stats(nodes, &dist);
			diam_sum += f64::from(diam);
			pair_sum += mean;
		}
		for n in m.nodes {
			node_coverage[n as usize] += 1;
		}
	}
	let n = masks.len().max(1) as f64;
	let mean_cov = node_coverage.iter().map(|&c| f64::from(c)).sum::<f64>() / 25.0;
	let var = node_coverage
		.iter()
		.map(|&c| {
			let d = f64::from(c) - mean_cov;
			d * d
		})
		.sum::<f64>()
		/ 25.0;
	let std = var.sqrt();
	let coverage_evenness = 1.0 / (1.0 + std / (mean_cov + 1e-9));

	let maps = board_automorphisms(board).unwrap_or_default();
	let rot = maps.iter().take(8);
	let mut rotation_closed = !maps.is_empty();
	for map in rot {
		for &bits in &unique {
			if !unique.contains(&map_bits(bits, map)) {
				rotation_closed = false;
				break;
			}
		}
		if !rotation_closed {
			break;
		}
	}

	let mut two_to_fams: BTreeMap<Bits, BTreeSet<Family>> = BTreeMap::new();
	let mut three_to_masks: BTreeMap<Bits, BTreeSet<Bits>> = BTreeMap::new();
	for m in &masks {
		for s in two_subsets(m.bits) {
			two_to_fams.entry(s).or_default().insert(m.family);
		}
		for s in three_subsets(m.bits) {
			three_to_masks.entry(s).or_default().insert(m.bits);
		}
	}
	let shared_2 = two_to_fams.len() as u32;
	let branching_2 = two_to_fams.values().filter(|f| f.len() >= 2).count() as u32;
	let shared_prep_rate =
		if shared_2 == 0 { 0.0 } else { f64::from(branching_2) / f64::from(shared_2) };
	let three_single = three_to_masks.values().filter(|m| m.len() == 1).count() as u32;
	let three_multi = three_to_masks.values().filter(|m| m.len() >= 2).count() as u32;
	// Dead 3-subsets among nodes that appear in the union: not enumerated exhaustively
	// (C(25,3) is large and most 3-sets are unrelated). Report 3-sets that appear in
	// at least one mask, split single vs multi. `three_dead` stays 0 here and is
	// documented as "not a whole-board count".
	TripleStatic {
		id: t.id(),
		families: t.families.iter().map(|f| f.id().to_string()).collect(),
		unique_masks: unique.len(),
		family_mask_sum,
		overlap,
		overlap_ratio: if family_mask_sum == 0 {
			0.0
		} else {
			overlap as f64 / family_mask_sum as f64
		},
		center_masks: center,
		max_home: masks.iter().map(|m| m.max_home_count()).max().unwrap_or(0),
		mean_home: f64::from(home_sum) / n,
		mean_diameter: diam_sum / n,
		mean_pairwise: pair_sum / n,
		node_coverage,
		coverage_evenness,
		rotation_closed,
		shared_2_setups: shared_2,
		branching_2_setups: branching_2,
		shared_prep_rate,
		three_single_finish: three_single,
		three_multi_finish: three_multi,
		three_dead: 0,
		readability_mean: t.readability_mean(),
		jaccard_from_default: t.jaccard_distance_from_default(),
		distinct_from_default: t.distinct_from_default_count(),
		is_default: t.is_default(),
	}
}

fn owned_count(mask: Bits, occ: Bits) -> u32 {
	(mask & occ).count_ones()
}

pub fn triple_replay(cat: &Catalog, board: &Board, t: Triple, block: &BlockReplay) -> TripleReplay {
	let masks = subset_masks(cat, t);
	let p1h = p1_home_bits(board);
	let p2h = p2_home_bits(board);
	let mut games_with = 0u32;
	let mut p1_first = 0u32;
	let mut p2_first = 0u32;
	let mut simultaneous = 0u32;
	let mut first_turns: Vec<u32> = Vec::new();
	let mut early12 = 0u32;
	let mut early20 = 0u32;
	let mut home2 = 0u32;
	let mut home1 = 0u32;
	let mut home0 = 0u32;
	let mut p1_home2 = 0u32;
	let mut p2_home2 = 0u32;
	let mut family_first: BTreeMap<String, u32> = BTreeMap::new();
	let mut one_away_pos = 0u32;
	let mut two_gap_pos = 0u32;
	let positions = block.snaps.len().max(1) as f64;

	let mut by_game: BTreeMap<u64, Vec<&OccupancySnap>> = BTreeMap::new();
	for s in &block.snaps {
		by_game.entry(s.seed).or_default().push(s);
	}

	for snaps in by_game.values() {
		let mut seen = false;
		for s in snaps {
			let mut p_complete = [false; 2];
			let mut p_home = [0u32; 2];
			let mut p_fam: [Option<Family>; 2] = [None, None];
			let mut one = false;
			let mut two = false;
			for m in &masks {
				for p in 0..2 {
					let k = owned_count(m.bits, s.occ[p]);
					if k == 4 {
						p_complete[p] = true;
						if p_fam[p].is_none() {
							p_fam[p] = Some(m.family);
						}
						let own_home = if p == 0 { p1h } else { p2h };
						p_home[p] = p_home[p].max((m.bits & own_home).count_ones());
					} else if k == 3 {
						one = true;
					} else if k == 2 {
						two = true;
					}
				}
			}
			if one {
				one_away_pos += 1;
			}
			if two {
				two_gap_pos += 1;
			}
			if seen {
				continue;
			}
			if p_complete[0] || p_complete[1] {
				seen = true;
				games_with += 1;
				first_turns.push(s.turn);
				if s.turn > 0 && s.turn <= 12 {
					early12 += 1;
				}
				if s.turn > 0 && s.turn <= 20 {
					early20 += 1;
				}
				match (p_complete[0], p_complete[1]) {
					(true, true) => simultaneous += 1,
					(true, false) => {
						p1_first += 1;
						if let Some(f) = p_fam[0] {
							*family_first.entry(f.id().to_string()).or_default() += 1;
						}
						match p_home[0] {
							2 => {
								home2 += 1;
								p1_home2 += 1;
							}
							1 => home1 += 1,
							_ => home0 += 1,
						}
					}
					(false, true) => {
						p2_first += 1;
						if let Some(f) = p_fam[1] {
							*family_first.entry(f.id().to_string()).or_default() += 1;
						}
						match p_home[1] {
							2 => {
								home2 += 1;
								p2_home2 += 1;
							}
							1 => home1 += 1,
							_ => home0 += 1,
						}
					}
					_ => {}
				}
			}
		}
	}

	let decided = p1_first + p2_first;
	let balance = if decided == 0 {
		1.0
	} else {
		1.0 - (f64::from(p1_first) - f64::from(p2_first)).abs() / f64::from(decided)
	};
	let nfin = (home0 + home1 + home2).max(1);
	let mut turns_sorted = first_turns.clone();
	turns_sorted.sort_unstable();
	let median =
		if turns_sorted.is_empty() { 0.0 } else { turns_sorted[turns_sorted.len() / 2] as f64 };
	let mean = if first_turns.is_empty() {
		0.0
	} else {
		f64::from(first_turns.iter().copied().sum::<u32>()) / first_turns.len() as f64
	};
	let games = by_game.len().max(1);
	TripleReplay {
		id: t.id(),
		games: by_game.len(),
		games_with_completion: games_with,
		completion_rate: f64::from(games_with) / games as f64,
		p1_first,
		p2_first,
		simultaneous,
		balance,
		mean_first_turn: mean,
		median_first_turn: median,
		early12,
		early20,
		early12_rate: f64::from(early12) / games as f64,
		home2_finishes: home2,
		home1_finishes: home1,
		home0_finishes: home0,
		fortress_share: f64::from(home2) / f64::from(nfin),
		one_away_positions: one_away_pos,
		one_away_rate: f64::from(one_away_pos) / positions,
		two_gap_positions: two_gap_pos,
		two_gap_rate: f64::from(two_gap_pos) / positions,
		family_first,
		p1_home2,
		p2_home2,
	}
}

pub fn score_triple(stat: &TripleStatic, replay: &TripleReplay, w: ScoreWeights) -> TripleScore {
	let mut components = BTreeMap::new();
	let shared = stat.shared_prep_rate;
	let anti_f = 1.0 - replay.fortress_share;
	let bal = replay.balance;
	let one = replay.one_away_rate.min(0.5) / 0.5;
	let read = stat.readability_mean / 5.0;
	let cov = stat.coverage_evenness;
	let div = stat.jaccard_from_default;
	let overlap_pen = stat.overlap_ratio;
	let early_pen = replay.early12_rate.min(0.5) / 0.5;
	let two = replay.two_gap_rate.min(0.8) / 0.8;
	components.insert("shared_prep".into(), shared);
	components.insert("anti_fortress".into(), anti_f);
	components.insert("balance".into(), bal);
	components.insert("one_away".into(), one);
	components.insert("readability".into(), read);
	components.insert("coverage".into(), cov);
	components.insert("diversity".into(), div);
	components.insert("overlap_ratio".into(), overlap_pen);
	components.insert("early12_rate".into(), early_pen);
	components.insert("two_gap".into(), two);
	let score = w.shared_prep * shared
		+ w.anti_fortress * anti_f
		+ w.balance * bal
		+ w.one_away * one
		+ w.readability * read
		+ w.coverage * cov
		+ w.diversity * div
		+ w.two_gap * two
		- w.overlap_penalty * overlap_pen
		- w.early_penalty * early_pen;
	TripleScore { id: stat.id.clone(), score, components }
}

/// Rank 35 triples. `replay` must be the **selection** block (300–374).
pub fn rank_triples(
	cat: &Catalog,
	board: &Board,
	block: &BlockReplay,
	w: ScoreWeights,
) -> Vec<ScoredTriple> {
	let mut rows = Vec::with_capacity(35);
	for t in all_triples() {
		let stat = triple_static(cat, board, t);
		let replay = triple_replay(cat, board, t, block);
		let sc = score_triple(&stat, &replay, w);
		rows.push(ScoredTriple {
			triple: t,
			stat,
			replay,
			score: sc,
			legal: LegalTripleSummary::default(),
		});
	}
	rows.sort_by(|a, b| {
		b.score
			.score
			.partial_cmp(&a.score.score)
			.unwrap_or(std::cmp::Ordering::Equal)
			.then_with(|| a.triple.id().cmp(&b.triple.id()))
	});
	rows
}

/// Freeze one non-default challenger from already-ranked 300–374 rows.
///
/// #135 asks for a book that does **not** reward home fortresses. When replay
/// evidence exists, drop any challenger whose fortress share is not materially
/// below the default book's. Then prefer replacing at least two default cards
/// if the score is within 0.15 of the best remaining candidate.
pub fn freeze_challenger(ranked: &[ScoredTriple]) -> Result<&ScoredTriple, String> {
	let default_fortress = ranked
		.iter()
		.find(|r| r.triple.is_default())
		.map(|r| r.replay.fortress_share)
		.unwrap_or(1.0);
	let use_fortress_gate = default_fortress >= 0.05;
	let non_def: Vec<usize> = ranked
		.iter()
		.enumerate()
		.filter(|(_, r)| {
			if r.triple.is_default() {
				return false;
			}
			if use_fortress_gate {
				r.replay.fortress_share + 0.05 < default_fortress
			} else {
				true
			}
		})
		.map(|(i, _)| i)
		.collect();
	let best_i = *non_def
		.first()
		.ok_or_else(|| "no non-default triples passed the anti-fortress gate".to_string())?;
	let threshold = ranked[best_i].score.score - 0.15;
	let mut pick_i = best_i;
	for &i in &non_def {
		if ranked[i].score.score < threshold {
			break;
		}
		let cand = &ranked[i];
		let pick = &ranked[pick_i];
		if cand.triple.distinct_from_default_count() > pick.triple.distinct_from_default_count()
			|| (cand.triple.distinct_from_default_count()
				== pick.triple.distinct_from_default_count()
				&& cand.replay.fortress_share < pick.replay.fortress_share)
		{
			pick_i = i;
		}
	}
	if ranked[pick_i].triple.is_default() {
		return Err("refusing to freeze the default book".into());
	}
	Ok(&ranked[pick_i])
}

#[derive(Clone, Debug, Serialize)]
pub struct LegalExample {
	pub kind: String,
	pub evidence: String,
	pub seed: u64,
	pub turn: u32,
	pub action_i: u32,
	pub to_move: u8,
	pub note: String,
	pub ascii: String,
}

#[derive(Clone, Debug)]
pub struct LegalReport {
	pub by_triple: BTreeMap<String, LegalTripleSummary>,
	pub examples: Vec<LegalExample>,
	pub games_sampled: u32,
	pub positions_sampled: u32,
	pub seeds: Vec<u64>,
}

fn completes(masks: &[&PatternMask], occ: Bits) -> Vec<(Family, Bits)> {
	masks
		.iter()
		.filter(|m| occ & m.bits == m.bits)
		.map(|m| (m.family, m.bits))
		.collect()
}

fn one_aways(masks: &[&PatternMask], occ: Bits) -> Vec<(Family, Bits, NodeId)> {
	let mut out = Vec::new();
	for m in masks {
		if owned_count(m.bits, occ) == 3 {
			let missing = m.bits & !occ;
			if missing.count_ones() == 1 {
				let node = missing.trailing_zeros() as NodeId;
				out.push((m.family, m.bits, node));
			}
		}
	}
	out
}

/// Legal completions / forks on a documented sample of 300–374 games.
///
/// Immediate completions are engine-verified (`Game::legal_actions` + `apply`).
/// 2-gap one-action finishes are also checked that way. Forced-fork 2-ply is
/// only attempted when a geometric double 1-away exists for the player who is
/// *not* to move; remaining cases stay `unknown`.
pub fn legal_sample(
	logs: &[GameLog],
	cat: &Catalog,
	board: &Board,
	triples: &[Triple],
	seeds: &BTreeSet<u64>,
	fork_max: usize,
) -> Result<LegalReport, String> {
	let _ = board;
	let triple_masks: Vec<(String, Vec<&PatternMask>)> =
		triples.iter().map(|t| (t.id(), subset_masks(cat, *t))).collect();
	let mut by_triple: BTreeMap<String, LegalTripleSummary> = BTreeMap::new();
	for (id, _) in &triple_masks {
		by_triple.insert(
			id.clone(),
			LegalTripleSummary { evidence: "legal-sample".into(), ..LegalTripleSummary::default() },
		);
	}
	let mut examples = Vec::new();
	let mut games_sampled = 0u32;
	let mut positions_sampled = 0u32;
	let mut forks_checked = 0usize;

	for log in logs {
		if !seeds.contains(&log.seed) {
			continue;
		}
		games_sampled += 1;
		let mut game = bench_log::start_from_log(log)?;
		for (i, act) in log.actions.iter().enumerate() {
			if game.status().is_over() {
				break;
			}
			positions_sampled += 1;
			let occ_before = occupancy(&game);
			let to_move = game.current_player();
			let legal = game.legal_actions();
			let mut after_list: Vec<([Bits; 2], GameStatus)> = Vec::with_capacity(legal.len());
			for &a in &legal {
				let mut g = game.clone();
				if g.apply(a).is_err() {
					continue;
				}
				after_list.push((occupancy(&g), g.status()));
			}

			for (ti, (id, masks)) in triple_masks.iter().enumerate() {
				let Some(summary) = by_triple.get_mut(id) else {
					continue;
				};
				summary.positions_sampled += 1;
				let mover = to_move.index();
				let mut mover_wins = BTreeSet::new();
				for (after, _status) in &after_list {
					for (f, bits) in completes(masks, after[mover]) {
						if owned_count(bits, occ_before[mover]) < 4 {
							mover_wins.insert((f, bits));
						}
					}
				}
				if !mover_wins.is_empty() {
					summary.legal_immediate_wins += 1;
				}
				if mover_wins.len() >= 2 {
					summary.legal_double_immediate += 1;
					if examples.len() < 12 {
						examples.push(LegalExample {
							kind: "legal_double_immediate".into(),
							evidence: "legal".into(),
							seed: log.seed,
							turn: act.turn,
							action_i: (i + 1) as u32,
							to_move: to_move.index() as u8 + 1,
							note: format!(
								"side-to-move has {} distinct legal pattern completions on {id}",
								mover_wins.len()
							),
							ascii: ascii_occ(game.board(), occ_before),
						});
					}
				}

				let defender = to_move;
				let attacker = defender.other();
				let a_idx = attacker.index();
				let threats = one_aways(masks, occ_before[a_idx]);
				let distinct_missing: BTreeSet<NodeId> = threats.iter().map(|t| t.2).collect();
				if distinct_missing.len() >= 2 {
					summary.geometric_double_threats += 1;
					// 2-ply is expensive: spend the whole budget on the first triple
					// (the frozen challenger, when the caller puts it first).
					if ti == 0 && forks_checked < fork_max {
						forks_checked += 1;
						// 2-ply: every defender reply, then attacker legal completions.
						let mut saving = 0u32;
						let mut still_win = 0u32;
						let mut def_win = 0u32;
						for &reply in &legal {
							let mut g = game.clone();
							if g.apply(reply).is_err() {
								continue;
							}
							let occ_mid = occupancy(&g);
							if !completes(masks, occ_mid[defender.index()]).is_empty() {
								def_win += 1;
								continue;
							}
							if g.status().is_over() {
								saving += 1;
								continue;
							}
							let replies2 = g.legal_actions();
							let mut att_can = false;
							for &a2 in &replies2 {
								let mut g2 = g.clone();
								if g2.apply(a2).is_err() {
									continue;
								}
								if !completes(masks, occupancy(&g2)[a_idx]).is_empty() {
									att_can = true;
									break;
								}
							}
							if att_can {
								still_win += 1;
							} else {
								saving += 1;
							}
						}
						let n_replies = saving + still_win + def_win;
						if n_replies == 0 {
							summary.unknown_forks += 1;
						} else if def_win == 0
							&& saving == 0 && still_win == n_replies
							&& n_replies > 0
						{
							summary.forced_forks += 1;
							if examples.iter().filter(|e| e.kind == "forced_fork").count() < 3 {
								examples.push(LegalExample {
									kind: "forced_fork".into(),
									evidence: "legal-2ply".into(),
									seed: log.seed,
									turn: act.turn,
									action_i: (i + 1) as u32,
									to_move: to_move.index() as u8 + 1,
									note: format!(
										"attacker P{} has {} distinct 1-away sites; all {n_replies} replies leave an immediate win on {id}",
										a_idx + 1,
										distinct_missing.len()
									),
									ascii: ascii_occ(game.board(), occ_before),
								});
							}
						} else {
							summary.false_forks += 1;
							summary.saving_replies_positions += 1;
							if examples.iter().filter(|e| e.kind == "false_fork").count() < 3 {
								examples.push(LegalExample {
									kind: "false_fork".into(),
									evidence: "legal-2ply".into(),
									seed: log.seed,
									turn: act.turn,
									action_i: (i + 1) as u32,
									to_move: to_move.index() as u8 + 1,
									note: format!(
										"geometric double 1-away on {id} but {saving} saving replies / {def_win} defensive completions of {n_replies}"
									),
									ascii: ascii_occ(game.board(), occ_before),
								});
							}
						}
					} else {
						summary.unknown_forks += 1;
					}
				}
			}
			let action =
				act.to_action().map_err(|e| format!("seed {} action {i}: {e}", log.seed))?;
			game.apply(action)
				.map_err(|e| format!("seed {} action {i} apply: {e}", log.seed))?;
		}
	}

	Ok(LegalReport {
		by_triple,
		examples,
		games_sampled,
		positions_sampled,
		seeds: seeds.iter().copied().collect(),
	})
}

#[derive(Clone, Debug, Serialize)]
pub struct NovelFamily {
	pub canonical: Vec<u8>,
	pub canonical_bits: u32,
	pub orbit_size: usize,
	pub home_rejected: bool,
	pub contains_center: bool,
	pub compactness: f64,
	pub diameter: u8,
	pub ring_class: String,
	pub readability: f64,
	pub trigger_games: u32,
	pub trigger_rate: f64,
	pub near_miss_games: u32,
	pub catalog_family: Option<String>,
	pub catalog_3subset_overlap: f64,
	pub score: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DiscoveryReport {
	pub n_c25_4: usize,
	pub n_c24_4: usize,
	pub n_with_center: usize,
	pub n_orbits_all: usize,
	pub n_orbits_no_center: usize,
	pub n_orbits_home_rejected: usize,
	pub n_orbits_surviving: usize,
	pub automorphism_count: usize,
	pub automorphism_note: String,
	pub families: Vec<NovelFamily>,
}

fn ring_class(bits: Bits, cycles: &[Vec<NodeId>]) -> String {
	let nodes = bits_to_nodes(bits);
	let is_ring = |ring: &[NodeId]| nodes.iter().all(|n| ring.contains(n));
	if is_ring(&RING_I) {
		return "inner-ring".into();
	}
	if is_ring(&RING_S) {
		return "spawn-ring".into();
	}
	if is_ring(&RING_O) {
		return "outer-ring".into();
	}
	if cycles.iter().any(|c| nodes.iter().all(|n| c.contains(n))) {
		return "printed-circle".into();
	}
	let ni = nodes.iter().filter(|n| RING_I.contains(n)).count();
	let no = nodes.iter().filter(|n| RING_O.contains(n)).count();
	let ns = nodes.iter().filter(|n| RING_S.contains(n)).count();
	if ni == 2 && no == 2 {
		return "two-spoke".into();
	}
	if no == 3 && ni == 1 {
		return "crown-like".into();
	}
	if ns + no + ni == 4 {
		return "mixed-rings".into();
	}
	"mixed".into()
}

fn class_readability(class: &str, diameter: u8) -> f64 {
	let base = match class {
		"inner-ring" | "spawn-ring" | "outer-ring" | "printed-circle" => 5.0,
		"two-spoke" | "crown-like" => 4.0,
		"mixed-rings" => 2.5,
		_ => 1.5,
	};
	if diameter >= 4 {
		f64::max(base - 1.5, 1.0)
	} else {
		base
	}
}

pub fn discover(
	cat: &Catalog,
	board: &Board,
	select: &BlockReplay,
) -> Result<DiscoveryReport, String> {
	let maps = board_automorphisms(board)?;
	let dist = all_pairs_distance(board);
	let cycles = printed_circle_cycles(board);
	let top = home_top_bits();
	let bot = home_bot_bits();
	let catalog_bits: BTreeMap<Bits, Family> =
		cat.masks().iter().map(|m| (m.bits, m.family)).collect();
	let catalog_threes: BTreeSet<Bits> =
		cat.masks().iter().flat_map(|m| three_subsets(m.bits)).collect();

	let mut n_c25 = 0usize;
	let mut n_c24 = 0usize;
	let mut n_center = 0usize;
	let mut canon_no_center: BTreeMap<Bits, BTreeSet<Bits>> = BTreeMap::new();
	let mut canon_all: BTreeSet<Bits> = BTreeSet::new();

	for a in 0u8..25 {
		for b in (a + 1)..25 {
			for c in (b + 1)..25 {
				for d in (c + 1)..25 {
					n_c25 += 1;
					let bits = (1u32 << a) | (1u32 << b) | (1u32 << c) | (1u32 << d);
					canon_all.insert(canonical_bits(bits, &maps));
					if bits & 1 != 0 {
						n_center += 1;
						continue;
					}
					n_c24 += 1;
					let key = canonical_bits(bits, &maps);
					canon_no_center.entry(key).or_default().insert(bits);
				}
			}
		}
	}

	let mut n_home_rej = 0usize;
	let mut families = Vec::new();
	for (canon, orbit) in &canon_no_center {
		let home_rej =
			orbit.iter().any(|&b| (b & top).count_ones() > 2 || (b & bot).count_ones() > 2);
		if home_rej {
			n_home_rej += 1;
		}
		let Some(nodes) = bits_to_array4(*canon) else {
			continue;
		};
		let (diameter, compactness) = mask_pairwise_stats(nodes, &dist);
		let class = ring_class(*canon, &cycles);
		let readability = class_readability(&class, diameter);
		let catalog_family = catalog_bits
			.get(canon)
			.or_else(|| orbit.iter().find_map(|b| catalog_bits.get(b)));
		let threes = three_subsets(*canon);
		let overlap3 = threes.iter().filter(|s| catalog_threes.contains(s)).count() as f64 / 4.0;

		let mut trigger_games = 0u32;
		let mut near_games = 0u32;
		if !select.snaps.is_empty() {
			let mut by_game: BTreeMap<u64, (bool, bool)> = BTreeMap::new();
			for s in &select.snaps {
				let e = by_game.entry(s.seed).or_insert((false, false));
				for p in 0..2 {
					let k = orbit.iter().map(|&m| owned_count(m, s.occ[p])).max().unwrap_or(0);
					if k >= 4 {
						e.0 = true;
					}
					if k == 3 {
						e.1 = true;
					}
				}
			}
			for (full, near) in by_game.values() {
				if *full {
					trigger_games += 1;
				}
				if *near {
					near_games += 1;
				}
			}
		}
		let games = select.game_meta.len().max(1) as f64;
		let trigger_rate = f64::from(trigger_games) / games;
		let score = readability / 5.0 * 2.0
			+ (1.0 / (1.0 + compactness)) * 1.5
			+ trigger_rate * 1.5
			+ overlap3 * 0.5
			+ if catalog_family.is_some() { 0.0 } else { 0.4 }
			- if home_rej { 5.0 } else { 0.0 };
		families.push(NovelFamily {
			canonical: nodes.to_vec(),
			canonical_bits: *canon,
			orbit_size: orbit.len(),
			home_rejected: home_rej,
			contains_center: false,
			compactness,
			diameter,
			ring_class: class,
			readability,
			trigger_games,
			trigger_rate,
			near_miss_games: near_games,
			catalog_family: catalog_family.map(|f| f.id().to_string()),
			catalog_3subset_overlap: overlap3,
			score,
		});
	}

	families.sort_by(|a, b| {
		b.score
			.partial_cmp(&a.score)
			.unwrap_or(std::cmp::Ordering::Equal)
			.then_with(|| a.canonical.cmp(&b.canonical))
	});

	Ok(DiscoveryReport {
		n_c25_4: n_c25,
		n_c24_4: n_c24,
		n_with_center: n_center,
		n_orbits_all: canon_all.len(),
		n_orbits_no_center: canon_no_center.len(),
		n_orbits_home_rejected: n_home_rej,
		n_orbits_surviving: canon_no_center.len() - n_home_rej,
		automorphism_count: maps.len(),
		automorphism_note: "16 maps = 8 rotations of 45° plus 8 reflections (octagonal dihedral). Issue #135 says D4 while specifying eight rotations and their reflections; this is that group.".into(),
		families,
	})
}

pub fn ascii_occ(board: &Board, occ: [Bits; 2]) -> String {
	ascii_bits(board, occ[0], occ[1], 0)
}

pub fn ascii_bits(board: &Board, p1: Bits, p2: Bits, highlight: Bits) -> String {
	const W: i32 = 21;
	const H: i32 = 13;
	let mut grid = vec![vec!['.'; W as usize]; H as usize];
	for id in 0..25u8 {
		let p = board.position(id);
		let col = ((p[0] + 1.85) / 3.7 * (W - 1) as f64).round() as i32;
		let row = ((1.85 - p[1]) / 3.7 * (H - 1) as f64).round() as i32;
		let col = col.clamp(0, W - 1);
		let row = row.clamp(0, H - 1);
		let ch = if highlight & (1u32 << id) != 0 {
			'*'
		} else if p1 & (1u32 << id) != 0 {
			'1'
		} else if p2 & (1u32 << id) != 0 {
			'2'
		} else if id == 0 {
			'o'
		} else {
			'.'
		};
		grid[row as usize][col as usize] = ch;
	}
	let mut out = String::new();
	for r in 0..H {
		for c in 0..W {
			out.push(grid[r as usize][c as usize]);
		}
		out.push('\n');
	}
	out.push_str("legend: o=center *=pattern 1=P1 2=P2  ids ");
	for id in 0..25u8 {
		out.push_str(&format!("{id} "));
	}
	out.push('\n');
	out
}

pub fn mask_svg(board: &Board, bits: Bits, title: &str) -> String {
	let mut s = String::new();
	s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
	s.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 420 460\" width=\"420\" height=\"460\">\n");
	s.push_str("<rect width=\"420\" height=\"460\" fill=\"#111\"/>\n");
	s.push_str(&format!(
		"<text x=\"210\" y=\"28\" text-anchor=\"middle\" fill=\"#eee\" font-size=\"14\" font-family=\"sans-serif\">{}</text>\n",
		xml_escape(title)
	));
	let map = |p: [f64; 2]| -> (f64, f64) { (210.0 + p[0] * 95.0, 240.0 - p[1] * 95.0) };
	for c in board.circles() {
		let (cx, cy) = map(c.center);
		s.push_str(&format!(
			"<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" fill=\"none\" stroke=\"#333\" stroke-width=\"1\"/>\n",
			c.radius * 95.0
		));
	}
	for &n in &HOME_TOP {
		let (x, y) = map(board.position(n));
		s.push_str(&format!(
			"<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"16\" fill=\"#1b3a2f\" stroke=\"#2e6\" stroke-width=\"1\"/>\n"
		));
	}
	for &n in &HOME_BOT {
		let (x, y) = map(board.position(n));
		s.push_str(&format!(
			"<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"16\" fill=\"#3a2f1b\" stroke=\"#ea6\" stroke-width=\"1\"/>\n"
		));
	}
	for id in 0..25u8 {
		let (x, y) = map(board.position(id));
		let hit = bits & (1u32 << id) != 0;
		let (fill, r) = if hit { ("#f4d35e", 11.0) } else { ("#555", 7.0) };
		s.push_str(&format!(
			"<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r}\" fill=\"{fill}\" stroke=\"#eee\" stroke-width=\"1\"/>\n"
		));
		let fill_t = if hit { "#111" } else { "#ccc" };
		s.push_str(&format!(
			"<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"{fill_t}\" font-size=\"9\" font-family=\"sans-serif\">{id}</text>\n",
			y + 3.5
		));
	}
	s.push_str("</svg>\n");
	s
}

fn xml_escape(s: &str) -> String {
	s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[derive(Clone, Debug)]
pub struct RunConfig {
	pub games: PathBuf,
	pub out: PathBuf,
	pub legal_max_games: usize,
	pub fork_max: usize,
	pub skip_legal: bool,
}

impl Default for RunConfig {
	fn default() -> Self {
		Self {
			games: PathBuf::from(
				"apa-kan/game/benchmark_results/h2h_simplified/stage1/simple/games.jsonl.gz",
			),
			out: PathBuf::from("apa-kan/game/benchmark_results/pattern_maker/search_135"),
			legal_max_games: 16,
			fork_max: 80,
			skip_legal: false,
		}
	}
}

pub fn parse_args<I, S>(args: I) -> Result<RunConfig, String>
where
	I: IntoIterator<Item = S>,
	S: AsRef<str>,
{
	let mut cfg = RunConfig::default();
	let mut it = args.into_iter();
	while let Some(a) = it.next() {
		match a.as_ref() {
			"--games" => {
				cfg.games = PathBuf::from(it.next().ok_or("--games needs a path")?.as_ref());
			}
			"--out" => {
				cfg.out = PathBuf::from(it.next().ok_or("--out needs a path")?.as_ref());
			}
			"--legal-max-games" => {
				cfg.legal_max_games = it
					.next()
					.ok_or("--legal-max-games needs n")?
					.as_ref()
					.parse()
					.map_err(|e| format!("--legal-max-games: {e}"))?;
			}
			"--fork-max" => {
				cfg.fork_max = it
					.next()
					.ok_or("--fork-max needs n")?
					.as_ref()
					.parse()
					.map_err(|e| format!("--fork-max: {e}"))?;
			}
			"--skip-legal" => cfg.skip_legal = true,
			"-h" | "--help" => return Err(usage().into()),
			other => return Err(format!("unknown arg {other}\n{}", usage())),
		}
	}
	Ok(cfg)
}

pub fn usage() -> &'static str {
	"apa-kan-pattern-search — offline #135 pattern-book search\n\
	 \n\
	   --games <games.jsonl.gz>   Stage 1 simple log (default: h2h_simplified/stage1/simple)\n\
	   --out <dir>                Artifact directory (default: pattern_maker/search_135)\n\
	   --legal-max-games <n>      Replay+legal_actions games from 300–374 (default: 16)\n\
	   --fork-max <n>             Max 2-ply fork checks (default: 80)\n\
	   --skip-legal               Geometric + discovery only\n\
	 \n\
	 Selection uses seeds 300–374 only. Block 10300–10374 is held-out.\n\
	 Does not change live rules, presets, or #125/#126/#127 behaviour."
}

fn write_file(path: &Path, body: impl AsRef<[u8]>) -> Result<(), String> {
	if let Some(parent) = path.parent() {
		fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
	}
	fs::write(path, body).map_err(|e| format!("write {}: {e}", path.display()))
}

fn csv_escape(s: &str) -> String {
	if s.contains([',', '"', '\n']) {
		format!("\"{}\"", s.replace('"', "\"\""))
	} else {
		s.to_string()
	}
}

pub fn write_artifacts(
	cfg: &RunConfig,
	board: &Board,
	cat: &Catalog,
	select_rows: &[ScoredTriple],
	holdout_rows: &[ScoredTriple],
	frozen: &ScoredTriple,
	discovery: &DiscoveryReport,
	legal: Option<&LegalReport>,
	select: &BlockReplay,
	holdout: &BlockReplay,
) -> Result<(), String> {
	let out = &cfg.out;
	fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;

	let mut ranking = String::from(
		"rank,id,score,unique_masks,overlap,shared_prep_rate,fortress_share,balance,completion_rate,early12_rate,one_away_rate,two_gap_rate,readability,distinct_from_default,is_default,p1_first,p2_first,mean_first_turn,legal_immediate,forced_forks,false_forks,unknown_forks\n",
	);
	for (i, r) in select_rows.iter().enumerate() {
		ranking.push_str(&format!(
			"{},{},{:.6},{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.2},{},{},{},{},{:.2},{},{},{},{}\n",
			i + 1,
			csv_escape(&r.triple.id()),
			r.score.score,
			r.stat.unique_masks,
			r.stat.overlap,
			r.stat.shared_prep_rate,
			r.replay.fortress_share,
			r.replay.balance,
			r.replay.completion_rate,
			r.replay.early12_rate,
			r.replay.one_away_rate,
			r.replay.two_gap_rate,
			r.stat.readability_mean,
			r.stat.distinct_from_default,
			r.stat.is_default,
			r.replay.p1_first,
			r.replay.p2_first,
			r.replay.mean_first_turn,
			r.legal.legal_immediate_wins,
			r.legal.forced_forks,
			r.legal.false_forks,
			r.legal.unknown_forks,
		));
	}
	write_file(&out.join("triples_ranking.csv"), ranking)?;

	let hold_json = serde_json::json!({
		"block": format!("{}-{}", holdout.lo, holdout.hi),
		"games": holdout.games,
		"actions": holdout.actions,
		"selection_frozen_before_this_block": true,
		"triples": holdout_rows.iter().map(|r| serde_json::json!({
			"id": r.triple.id(),
			"stat": r.stat,
			"replay": r.replay,
		})).collect::<Vec<_>>(),
	});
	write_file(
		&out.join("triples_10300_10374.json"),
		serde_json::to_vec_pretty(&hold_json).map_err(|e| e.to_string())?,
	)?;

	let sel_json = serde_json::json!({
		"block": format!("{}-{}", select.lo, select.hi),
		"games": select.games,
		"actions": select.actions,
		"used_for_selection": true,
		"weights": {
			"shared_prep": ScoreWeights::default().shared_prep,
			"anti_fortress": ScoreWeights::default().anti_fortress,
			"balance": ScoreWeights::default().balance,
			"one_away": ScoreWeights::default().one_away,
			"readability": ScoreWeights::default().readability,
			"coverage": ScoreWeights::default().coverage,
			"diversity": ScoreWeights::default().diversity,
			"overlap_penalty": ScoreWeights::default().overlap_penalty,
			"early_penalty": ScoreWeights::default().early_penalty,
			"two_gap": ScoreWeights::default().two_gap,
		},
		"triples": select_rows.iter().enumerate().map(|(i, r)| serde_json::json!({
			"rank": i + 1,
			"id": r.triple.id(),
			"score": r.score.score,
			"components": r.score.components,
			"stat": r.stat,
			"replay": r.replay,
			"legal": r.legal,
		})).collect::<Vec<_>>(),
	});
	write_file(
		&out.join("triples_300_374.json"),
		serde_json::to_vec_pretty(&sel_json).map_err(|e| e.to_string())?,
	)?;

	let mut novel_csv = String::from(
		"rank,canonical,orbit_size,home_rejected,ring_class,readability,diameter,compactness,trigger_rate,near_miss_games,catalog_family,catalog_3subset_overlap,score\n",
	);
	let surviving: Vec<&NovelFamily> = discovery
		.families
		.iter()
		.filter(|f| !f.home_rejected && f.catalog_family.is_none())
		.collect();
	for (i, f) in surviving.iter().take(80).enumerate() {
		let nodes = f.canonical.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("-");
		novel_csv.push_str(&format!(
			"{},{},{},{},{},{:.2},{},{:.3},{:.4},{},{},{:.3},{:.4}\n",
			i + 1,
			nodes,
			f.orbit_size,
			f.home_rejected,
			f.ring_class,
			f.readability,
			f.diameter,
			f.compactness,
			f.trigger_rate,
			f.near_miss_games,
			f.catalog_family.clone().unwrap_or_else(|| "-".into()),
			f.catalog_3subset_overlap,
			f.score,
		));
	}
	write_file(&out.join("novel_families.csv"), novel_csv)?;
	write_file(
		&out.join("discovery.json"),
		serde_json::to_vec_pretty(&serde_json::json!({
			"n_c25_4": discovery.n_c25_4,
			"n_c24_4": discovery.n_c24_4,
			"n_with_center": discovery.n_with_center,
			"n_orbits_all": discovery.n_orbits_all,
			"n_orbits_no_center": discovery.n_orbits_no_center,
			"n_orbits_home_rejected": discovery.n_orbits_home_rejected,
			"n_orbits_surviving": discovery.n_orbits_surviving,
			"automorphism_count": discovery.automorphism_count,
			"automorphism_note": discovery.automorphism_note,
			"top_novel": surviving.iter().take(16).collect::<Vec<_>>(),
		}))
		.map_err(|e| e.to_string())?,
	)?;

	let diagrams = out.join("diagrams");
	if diagrams.exists() {
		fs::remove_dir_all(&diagrams).map_err(|e| format!("clear {}: {e}", diagrams.display()))?;
	}
	fs::create_dir_all(&diagrams).map_err(|e| e.to_string())?;
	for f in Family::ALL {
		let m = cat.family_masks(f).next().ok_or_else(|| format!("{} empty", f.id()))?;
		write_file(
			&diagrams.join(format!("family_{}.svg", f.id())),
			mask_svg(board, m.bits, &format!("{} — {}", f.id(), f.instruction())),
		)?;
	}
	for fam in frozen.triple.families {
		let m = cat.family_masks(fam).next().ok_or_else(|| format!("{} empty", fam.id()))?;
		write_file(
			&diagrams.join(format!("challenger_{}.svg", fam.id())),
			mask_svg(
				board,
				m.bits,
				&format!("frozen challenger card {} — {}", fam.id(), fam.instruction()),
			),
		)?;
	}
	for (i, fam) in surviving.iter().take(8).enumerate() {
		let bits = nodes_to_bits(&fam.canonical.iter().map(|&n| n as NodeId).collect::<Vec<_>>());
		write_file(
			&diagrams.join(format!("novel_{:02}.svg", i + 1)),
			mask_svg(
				board,
				bits,
				&format!(
					"novel {} {} orbit={} {}",
					i + 1,
					fam.canonical.iter().map(ToString::to_string).collect::<Vec<_>>().join("-"),
					fam.orbit_size,
					fam.ring_class
				),
			),
		)?;
	}

	if let Some(legal) = legal {
		write_file(
			&out.join("legal_examples.json"),
			serde_json::to_vec_pretty(&serde_json::json!({
				"games_sampled": legal.games_sampled,
				"positions_sampled": legal.positions_sampled,
				"seeds": legal.seeds,
				"examples": legal.examples,
				"note": "Immediate completions and 2-ply forks used Game::legal_actions. Geometric 2-gap / 1-away counts on the full block remain geometric-only unless listed here.",
			}))
			.map_err(|e| e.to_string())?,
		)?;
	}

	let hold_of = |id: &str| holdout_rows.iter().find(|r| r.triple.id() == id);
	let frozen_hold = hold_of(&frozen.triple.id());
	let cli =
		format!("--ruleset pattern-book --turn-mode single --pattern-book {}", frozen.triple.id());
	let frozen_json = serde_json::json!({
		"catalog_version": CATALOG_VERSION,
		"triple": frozen.triple.families.iter().map(|f| f.id()).collect::<Vec<_>>(),
		"canonical_id": frozen.triple.id(),
		"cli": cli,
		"selected_on_block": "300-374",
		"held_out_block": "10300-10374",
		"default_triple": DEFAULT_TRIPLE.iter().map(|f| f.id()).collect::<Vec<_>>(),
		"default_canonical_id": Triple::default_book().id(),
		"distinct_from_default": frozen.stat.distinct_from_default,
		"score_300_374": frozen.score.score,
		"components_300_374": frozen.score.components,
		"replay_300_374": frozen.replay,
		"replay_10300_10374": frozen_hold.map(|r| &r.replay),
		"legal_300_374_sample": frozen.legal,
		"selection_rubric": {
			"exclude_default": true,
			"prefer_at_least_two_cards_different_within_0.15_score": true,
			"fortress_share_must_be_below_default_minus_0.05": true,
			"weights": "see triples_300_374.json",
			"pattern_maker_h2h_inspected": false,
		},
		"justification": format!(
			"Frozen from Stage 1 simple retrospective occupancy on seeds 300–374 only ({} games, {} actions). \
			 Default book {} is excluded. This triple scores {:.3} with fortress_share={:.3}, shared_prep_rate={:.3}, \
			 balance={:.3}, unique_masks={}, replacing {} default cards. Held-out 10300–10374 was scored after the freeze.",
			select.games,
			select.actions,
			Triple::default_book().id(),
			frozen.score.score,
			frozen.replay.fortress_share,
			frozen.stat.shared_prep_rate,
			frozen.replay.balance,
			frozen.stat.unique_masks,
			frozen.stat.distinct_from_default
		),
	});
	write_file(
		&out.join("frozen_challenger.json"),
		serde_json::to_vec_pretty(&frozen_json).map_err(|e| e.to_string())?,
	)?;

	write_file(
		&out.join("REPORT.md"),
		render_report(
			select_rows,
			holdout_rows,
			frozen,
			discovery,
			legal,
			select,
			holdout,
			surviving.as_slice(),
		),
	)?;

	let man = format!(
		"catalog_version={CATALOG_VERSION}\nselect_block={SELECT_LO}-{SELECT_HI}\nholdout_block={HOLDOUT_LO}-{HOLDOUT_HI}\nfrozen={}\ncli={cli}\ngames_log={}\n",
		frozen.triple.id(),
		cfg.games.display()
	);
	write_file(&out.join("MANIFEST.txt"), man)?;
	Ok(())
}

fn render_report(
	select_rows: &[ScoredTriple],
	holdout_rows: &[ScoredTriple],
	frozen: &ScoredTriple,
	discovery: &DiscoveryReport,
	legal: Option<&LegalReport>,
	select: &BlockReplay,
	holdout: &BlockReplay,
	novel: &[&NovelFamily],
) -> String {
	let cat = Catalog::get();
	let mut s = String::new();
	s.push_str("# Pattern Maker 3 — computational search (#135)\n\n");
	s.push_str("Offline analysis PR. **No live rule, preset, or #125/#126/#127 change.**\n\n");
	s.push_str(&format!("Catalog `{CATALOG_VERSION}`. Board `rosette-8`, center `0`.\n\n"));
	s.push_str("## Reproduction\n\n```text\n");
	s.push_str("cargo test -p apa-kan-core --lib pattern_\n");
	s.push_str("cargo fmt --check -- apa-kan/core/src/pattern_catalog.rs apa-kan/core/src/pattern_search.rs apa-kan/core/src/bin/pattern_search.rs apa-kan/core/src/lib.rs\n");
	s.push_str("cargo run -p apa-kan-core --bin apa-kan-pattern-search --release -- \\\n");
	s.push_str(
		"  --games apa-kan/game/benchmark_results/h2h_simplified/stage1/simple/games.jsonl.gz \\\n",
	);
	s.push_str("  --out apa-kan/game/benchmark_results/pattern_maker/search_135 \\\n");
	s.push_str("  --legal-max-games 16 --fork-max 80\n");
	s.push_str("```\n\n");
	s.push_str("Selection block **300–374** only. Held-out **10300–10374** is reported after the freeze. Pattern Maker H2H was not inspected.\n\n");

	s.push_str("## Catalog counts (#134)\n\n");
	s.push_str("| Family | Masks | Unique running |\n|---|---:|---:|\n");
	let mut run = 0usize;
	for f in Family::ALL {
		run += cat.family_count(f);
		s.push_str(&format!("| `{}` | {} | {run} |\n", f.id(), cat.family_count(f)));
	}
	s.push_str(&format!(
		"\n**{} unique masks** across seven families (disjoint). Default `{}` union = **{}**. Crescent+twins = **72** (#133 baseline). Cross ⊂ constellation.\n\n",
		cat.unique_count(),
		Triple::default_book().id(),
		cat.default_triple_union().len()
	));
	s.push_str("Home diamonds: live engine P1 `{17,18,19,20}` (bottom), P2 `{5,6,7,8}` (top). Issue #135’s parenthetical P1/P2 labels are inverted relative to `rosette-8.toml`; the node sets are the same. Every catalog mask has **no center** and **≤2** sites in either diamond.\n\n");
	s.push_str("I = `[1,3,6,9,12,16,18,21]`, O = `[24,4,7,10,13,15,19,22]`, S = `[2,5,8,11,14,17,20,23]`.\n\n");

	s.push_str("## Ranking (block 300–374)\n\n");
	s.push_str(&format!(
		"Games {} · actions {} · {} triples.\n\n",
		select.games,
		select.actions,
		select_rows.len()
	));
	s.push_str("### Top 10\n\n");
	s.push_str("| Rank | Triple | Score | Masks | Fortress | Balance | Complete | 1-away | Distinct vs default |\n|---:|---|---:|---:|---:|---:|---:|---:|---:|\n");
	for (i, r) in select_rows.iter().take(10).enumerate() {
		s.push_str(&format!(
			"| {} | `{}` | {:.3} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {} |\n",
			i + 1,
			r.triple.id(),
			r.score.score,
			r.stat.unique_masks,
			r.replay.fortress_share,
			r.replay.balance,
			r.replay.completion_rate,
			r.replay.one_away_rate,
			r.stat.distinct_from_default
		));
	}
	s.push_str("\n### Bottom 5\n\n");
	s.push_str(
		"| Rank | Triple | Score | Masks | Fortress | Complete |\n|---:|---|---:|---:|---:|---:|\n",
	);
	let n = select_rows.len();
	for (i, r) in select_rows.iter().enumerate().skip(n.saturating_sub(5)) {
		s.push_str(&format!(
			"| {} | `{}` | {:.3} | {} | {:.3} | {:.3} |\n",
			i + 1,
			r.triple.id(),
			r.score.score,
			r.stat.unique_masks,
			r.replay.fortress_share,
			r.replay.completion_rate
		));
	}

	s.push_str("\n## Held-out 10300–10374 (not used for selection)\n\n");
	s.push_str(&format!("Games {} · actions {}.\n\n", holdout.games, holdout.actions));
	s.push_str("Same top-10 / bottom-5 **ids** as selected ranking, with this block’s retrospective rates:\n\n");
	s.push_str("| Triple | Complete 300–374 | Complete holdout | Fortress 300–374 | Fortress holdout | Balance holdout |\n|---|---:|---:|---:|---:|---:|\n");
	let hold_map: BTreeMap<String, &ScoredTriple> =
		holdout_rows.iter().map(|r| (r.triple.id(), r)).collect();
	for r in select_rows.iter().take(10).chain(select_rows.iter().rev().take(5)) {
		if let Some(h) = hold_map.get(&r.triple.id()) {
			s.push_str(&format!(
				"| `{}` | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} |\n",
				r.triple.id(),
				r.replay.completion_rate,
				h.replay.completion_rate,
				r.replay.fortress_share,
				h.replay.fortress_share,
				h.replay.balance
			));
		}
	}

	s.push_str("\n## Frozen challenger\n\n");
	s.push_str(&format!(
		"**`{}`** for #139 config 8:\n\n```text\n--ruleset pattern-book --turn-mode single --pattern-book {}\n```\n\n",
		frozen.triple.id(),
		frozen.triple.id()
	));
	s.push_str(&format!(
		"Score {:.3} on 300–374. Unique masks {}. Fortress share {:.3}. Shared-prep rate {:.3}. P1/P2 first {}/{}. Distinct from default: {} cards. Readability mean {:.1}. Legal sample on this book: {} immediate wins, {} legal double-immediate, {} forced forks, {} false forks, {} unknown (2-ply cap).\n\n",
		frozen.score.score,
		frozen.stat.unique_masks,
		frozen.replay.fortress_share,
		frozen.stat.shared_prep_rate,
		frozen.replay.p1_first,
		frozen.replay.p2_first,
		frozen.stat.distinct_from_default,
		frozen.stat.readability_mean,
		frozen.legal.legal_immediate_wins,
		frozen.legal.legal_double_immediate,
		frozen.legal.forced_forks,
		frozen.legal.false_forks,
		frozen.legal.unknown_forks
	));
	if let Some(h) = hold_map.get(&frozen.triple.id()) {
		s.push_str(&format!(
			"Held-out (after freeze): completion {:.3}, fortress {:.3}, balance {:.3}, P1/P2 first {}/{}.\n\n",
			h.replay.completion_rate,
			h.replay.fortress_share,
			h.replay.balance,
			h.replay.p1_first,
			h.replay.p2_first
		));
	}
	s.push_str("Why this over alternatives: default `constellation,crescent,twins` is excluded. #135 asks for a book that does not reward home fortresses, so any challenger whose 300–374 fortress share is not at least 0.05 below the default is dropped (crescent+twins books sit at ~0.90 because incidental home-adjacent occupancy completes those cards). Among the remaining, take the best score, then prefer replacing **two or more** default cards if within 0.15, then lower fortress share. Weights put anti-fortress above raw shared-prep so a smaller, less automatic book can win.\n\n");
	s.push_str("Failure modes: Stage 1 bots were playing capture-simple, not the pattern objective, so completion rates are **incidental occupancy**. Geometric 1-away/2-gap counts are not legal forced wins. Home-diamond max occupancy is ≤2 by construction, so a pure fortress four-in-home is impossible; `fortress_share` is the fraction of first incidental completions that still use **two** own-home sites.\n\n");

	s.push_str("## Geometric vs legal evidence\n\n");
	s.push_str("- **Geometric 1-away / 2-gap / full mask**: occupancy subset tests on every post-resolution snapshot. Cheap and complete for both seed blocks.\n");
	s.push_str("- **Legal completion / forced fork**: `Game::legal_actions` + `apply` on a documented sample of 300–374 games. Immediate legal completions are counted for all 35 triples. 2-ply forced-fork checks spend the fork budget on the **frozen challenger** only. A forced fork requires two distinct 1-away sites for the player *not* to move, and every checked legal reply still leaves an immediate attacker completion, with no defensive pattern occupancy win. Anything not checked is `unknown` / `geometric-only`.\n");
	s.push_str("- Capture-simple endings (score/lockout) are **not** pattern wins; occupancy is scored independently.\n\n");
	if let Some(legal) = legal {
		s.push_str(&format!(
			"Legal sample: {} games (seeds {:?}), {} positions, fork cap documented in `legal_examples.json`.\n\n",
			legal.games_sampled, legal.seeds, legal.positions_sampled
		));
		if legal.examples.is_empty() {
			s.push_str("No legal double-immediate / forced-fork / false-fork examples were stored (none found in the sample, or skip-legal).\n\n");
		} else {
			s.push_str("Examples (frozen book first; see `legal_examples.json`):\n\n");
			let fid = frozen.triple.id();
			let mut ordered: Vec<&LegalExample> =
				legal.examples.iter().filter(|e| e.note.contains(&fid)).collect();
			ordered.extend(legal.examples.iter().filter(|e| !e.note.contains(&fid)));
			for e in ordered.into_iter().take(8) {
				s.push_str(&format!(
					"- `{}` [{}] seed {} turn {} — {}\n",
					e.kind, e.evidence, e.seed, e.turn, e.note
				));
			}
			s.push('\n');
		}
	} else {
		s.push_str("Legal sample skipped (`--skip-legal`). All threat/fork figures are geometric-only.\n\n");
	}

	s.push_str("## Discovery C(25,4)\n\n");
	s.push_str(&format!(
		"- C(25,4) = **{}** (expected 12650)\n- with center 0: **{}** (expected 2024)\n- C(24,4) = **{}** (expected 10626)\n- D8 orbits (no center): **{}**\n- orbits rejected (some placement >2 in a home diamond): **{}**\n- surviving orbits: **{}**\n- automorphisms: {} — {}\n\n",
		discovery.n_c25_4,
		discovery.n_with_center,
		discovery.n_c24_4,
		discovery.n_orbits_no_center,
		discovery.n_orbits_home_rejected,
		discovery.n_orbits_surviving,
		discovery.automorphism_count,
		discovery.automorphism_note
	));
	s.push_str("Top novel 4-piece families (surviving, not already a catalog card):\n\n");
	s.push_str("| # | Nodes | Orbit | Class | Read | Diam | Trigger 300–374 | Score |\n|---:|---|---:|---|---:|---:|---:|---:|\n");
	for (i, f) in novel.iter().take(12).enumerate() {
		s.push_str(&format!(
			"| {} | `{}` | {} | {} | {:.1} | {} | {:.3} | {:.3} |\n",
			i + 1,
			f.canonical.iter().map(ToString::to_string).collect::<Vec<_>>().join(","),
			f.orbit_size,
			f.ring_class,
			f.readability,
			f.diameter,
			f.trigger_rate,
			f.score
		));
	}
	s.push_str("\nDiagrams: `diagrams/novel_01.svg` … and catalog / challenger cards. Newly discovered shapes are **recommendations only** — the live catalog is unchanged.\n\n");

	s.push_str("## What this does *not* claim\n\n");
	s.push_str("- Bots were not searching the pattern objective.\n");
	s.push_str("- Full legal move-search of every 1-away on all 150 games was not attempted; the sample is documented.\n");
	s.push_str("- No Pattern Maker H2H cell was run or peeked at.\n");
	s.push_str("- Nothing was merged to `main` or `cursor/stage1-integration-a22e`.\n");
	s
}

pub fn run(cfg: RunConfig) -> Result<(), String> {
	eprintln!("#135 pattern search  catalog={CATALOG_VERSION}");
	eprintln!("games {}", cfg.games.display());
	let logs = h2h::load_logs(&cfg.games)?;
	eprintln!("loaded {} games", logs.len());
	let board = Board::rosette_8();
	let cat = Catalog::get();
	if cat.unique_count() != 114 {
		return Err(format!("catalog unique {} != 114", cat.unique_count()));
	}

	eprintln!("replaying select {}–{} …", SELECT_LO, SELECT_HI);
	let select = replay_block(&logs, SELECT_LO, SELECT_HI, "300-374")?;
	eprintln!("  {} games, {} actions, {} snaps", select.games, select.actions, select.snaps.len());
	if select.games == 0 {
		return Err("no games in selection block 300–374".into());
	}

	eprintln!("ranking 35 triples on 300–374 (geometric) …");
	let mut select_rows = rank_triples(cat, &board, &select, ScoreWeights::default());

	let frozen_id;
	{
		let frozen = freeze_challenger(&select_rows)?;
		frozen_id = frozen.triple.id();
		eprintln!(
			"FROZEN challenger {}  score={:.3}  (before holdout and before any Pattern Maker H2H)",
			frozen_id, frozen.score.score
		);
	}

	eprintln!("replaying holdout {}–{} …", HOLDOUT_LO, HOLDOUT_HI);
	let holdout = replay_block(&logs, HOLDOUT_LO, HOLDOUT_HI, "10300-10374")?;
	eprintln!("  {} games, {} actions", holdout.games, holdout.actions);
	let mut holdout_rows = Vec::new();
	for t in all_triples() {
		let stat = triple_static(cat, &board, t);
		let replay = triple_replay(cat, &board, t, &holdout);
		let sc = score_triple(&stat, &replay, ScoreWeights::default());
		holdout_rows.push(ScoredTriple {
			triple: t,
			stat,
			replay,
			score: sc,
			legal: LegalTripleSummary {
				evidence: "not-used-for-selection".into(),
				..LegalTripleSummary::default()
			},
		});
	}

	eprintln!("discovery C(25,4) …");
	let discovery = discover(cat, &board, &select)?;
	eprintln!(
		"  orbits no-center {}  home-rejected {}  surviving {}",
		discovery.n_orbits_no_center,
		discovery.n_orbits_home_rejected,
		discovery.n_orbits_surviving
	);

	let mut legal_report = None;
	if !cfg.skip_legal {
		let mut seeds: BTreeSet<u64> = select.game_meta.iter().map(|g| g.seed).collect();
		let keep: Vec<u64> = seeds.iter().copied().take(cfg.legal_max_games).collect();
		seeds = keep.into_iter().collect();
		eprintln!("legal sample {} games from 300–374, fork_max={} …", seeds.len(), cfg.fork_max);
		let frozen_t = Triple::parse(&frozen_id)?;
		let mut triples = vec![frozen_t, Triple::default_book()];
		for t in all_triples() {
			if t != frozen_t && !t.is_default() {
				triples.push(t);
			}
		}
		let report = legal_sample(&logs, cat, &board, &triples, &seeds, cfg.fork_max)?;
		for row in &mut select_rows {
			if let Some(sum) = report.by_triple.get(&row.triple.id()) {
				row.legal = sum.clone();
			}
		}
		eprintln!("  positions {}  examples {}", report.positions_sampled, report.examples.len());
		legal_report = Some(report);
	} else {
		for row in &mut select_rows {
			row.legal.evidence = "geometric-only".into();
		}
	}

	let frozen = select_rows
		.iter()
		.find(|r| r.triple.id() == frozen_id)
		.ok_or_else(|| "frozen triple missing after legal merge".to_string())?;
	if frozen.triple.is_default() {
		return Err("frozen triple collapsed to default".into());
	}

	write_artifacts(
		&cfg,
		&board,
		cat,
		&select_rows,
		&holdout_rows,
		frozen,
		&discovery,
		legal_report.as_ref(),
		&select,
		&holdout,
	)?;
	eprintln!("wrote {}", cfg.out.display());
	Ok(())
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;

	#[test]
	fn combinations_and_seed_blocks() {
		assert_eq!(all_triples().len(), 35);
		assert_eq!(SELECT_HI - SELECT_LO + 1, 75);
		assert_eq!(HOLDOUT_HI - HOLDOUT_LO + 1, 75);
		assert_ne!(Triple::default_book().id(), "crescent,twins,constellation");
		assert_eq!(
			Triple::parse("crescent,twins,constellation").unwrap().id(),
			"constellation,crescent,twins"
		);
	}

	#[test]
	fn freeze_never_returns_default() {
		let board = Board::rosette_8();
		let cat = Catalog::get();
		let empty = BlockReplay {
			label: "empty".into(),
			lo: SELECT_LO,
			hi: SELECT_HI,
			games: 0,
			actions: 0,
			snaps: vec![],
			game_meta: vec![],
		};
		let ranked = rank_triples(cat, &board, &empty, ScoreWeights::default());
		assert_eq!(ranked.len(), 35);
		let frozen = freeze_challenger(&ranked).unwrap();
		assert!(!frozen.triple.is_default());
		assert_ne!(frozen.triple.id(), Triple::default_book().id());
	}

	#[test]
	fn discovery_counts_match_combinatorics() {
		let board = Board::rosette_8();
		let cat = Catalog::get();
		let empty = BlockReplay {
			label: "empty".into(),
			lo: SELECT_LO,
			hi: SELECT_HI,
			games: 0,
			actions: 0,
			snaps: vec![],
			game_meta: vec![],
		};
		let d = discover(cat, &board, &empty).unwrap();
		assert_eq!(d.n_c25_4, 12_650);
		assert_eq!(d.n_c24_4, 10_626);
		assert_eq!(d.n_with_center, 2_024);
		assert_eq!(d.automorphism_count, 16);
		assert_eq!(d.n_orbits_no_center, d.n_orbits_home_rejected + d.n_orbits_surviving);
		assert!(d.n_orbits_surviving > 0);
		assert!(d.n_orbits_home_rejected > 0);
		let catalog_hits = d.families.iter().filter(|f| f.catalog_family.is_some()).count();
		assert!(catalog_hits >= 7, "each published family should appear as at least one orbit");
	}

	#[test]
	fn occupancy_bits_round_trip() {
		let mut occ = 0u32;
		for &n in &[5u8, 6, 7, 8] {
			occ |= 1 << n;
		}
		assert_eq!(occ, home_top_bits());
		assert_eq!(owned_count(occ, occ), 4);
		assert_eq!(owned_count(occ, home_bot_bits()), 0);
	}
}
