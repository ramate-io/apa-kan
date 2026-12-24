//! Bot players: random, greedy one-ply, ID alpha-beta, and PUCT/RAVE MCTS.

mod eval;
mod mcts;
mod minimax;
#[cfg(test)]
mod pattern_tests;
mod search_config;
mod search_move;

use std::time::Duration;

use web_time::Instant;

use rand::Rng;

#[cfg(test)]
use crate::game::RuleSet;
use crate::game::{Action, Game};

pub use eval::{evaluate, evaluate_with, terminal_score, WIN};
pub use search_config::SearchConfig;
use search_move::{apply_move, legal_search_moves, SearchMove};

/// Fixed search limits for automatic setup. The lighter limits below are
/// used by the Developed work-budget regression tests.
pub const CALIBRATED_NODES_PER_MOVE: u64 = 132_000;

pub const CALIBRATED_ITERS_PER_MOVE: u32 = 2_600;

pub const LIGHT_NODES_PER_MOVE: u64 = 33_000;
pub const LIGHT_ITERS_PER_MOVE: u32 = 650;

/// How a search is bounded. Work budgets replay identically; time budgets do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchLimit {
	Time(Duration),
	Work { nodes: u64, iters: u32 },
}

impl SearchLimit {
	pub fn time_ms(ms: u64) -> Self {
		Self::Time(Duration::from_millis(ms))
	}

	pub fn work(nodes: u64, iters: u32) -> Self {
		Self::Work { nodes, iters }
	}

	pub fn calibrated() -> Self {
		Self::Work { nodes: CALIBRATED_NODES_PER_MOVE, iters: CALIBRATED_ITERS_PER_MOVE }
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
	Human,
	Random,
	Greedy,
	Minimax,
	Mcts,
}

impl Actor {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"human" => Ok(Actor::Human),
			"random" => Ok(Actor::Random),
			"greedy" => Ok(Actor::Greedy),
			"minimax" => Ok(Actor::Minimax),
			"mcts" => Ok(Actor::Mcts),
			other => {
				Err(format!("unknown actor '{other}' (expected human|random|greedy|minimax|mcts)"))
			}
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Actor::Human => "human",
			Actor::Random => "random",
			Actor::Greedy => "greedy",
			Actor::Minimax => "minimax",
			Actor::Mcts => "mcts",
		}
	}

	pub fn is_human(self) -> bool {
		matches!(self, Actor::Human)
	}

	pub fn thinks(self) -> bool {
		matches!(self, Actor::Minimax | Actor::Mcts)
	}
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SearchStats {
	/// Last fully completed iterative-deepening depth (minimax). Per move.
	pub depth: u8,
	/// MCTS iterations this move (not cumulative).
	pub iterations: u32,
	pub nodes: u64,
	/// Deepest MCTS tree node from the root this move (root = 0).
	pub mcts_max_depth: u8,
	/// Visit-weighted mean MCTS node depth this move, excluding the root.
	/// Factored ADD plies (choose-tile) are not counted.
	pub mcts_avg_depth: f32,
	/// Shannon entropy (nats) of the root visit distribution.
	pub root_entropy: f32,
	/// `exp(root_entropy)` — 1 if all visits on one move, ~legal if uniform.
	pub root_eff_branch: f32,
	/// Fraction of root visits on the most-visited child.
	pub root_top1_share: f32,
	/// Root children whose Q is within `1/sqrt(n_best)` of the best Q.
	pub root_near_best_q: u16,
	/// Max Q − min Q among the 10 most-visited root children.
	pub root_q_spread_top10: f32,
	/// Fraction of iteration checkpoints whose best move matches the final pick.
	pub root_best_stability: f32,
	/// Legal real moves at the root (not factored).
	pub root_legal: u16,
	/// Root value of the last fully completed ID iteration (side to move).
	pub score: i32,
}

struct HistoryTable {
	moves: Vec<i32>,
	adds: Vec<i32>,
	swaps: Vec<i32>,
}

impl HistoryTable {
	pub fn new() -> Self {
		Self {
			moves: vec![0; 32 * 32],
			adds: vec![0; crate::game::KIND_COUNT * 2 * 32],
			swaps: vec![0; 32 * 32],
		}
	}

	fn add_ix(kind: u32, node: u8) -> usize {
		let base = (kind & 0xFFFF) as usize;
		let mark = ((kind >> 16) & 1) as usize;
		(base * 2 + mark) * 32 + node as usize
	}

	pub fn get(&self, mv: SearchMove) -> i32 {
		match mv {
			SearchMove::Move { from, to } => self.moves[from as usize * 32 + to as usize],
			SearchMove::Add { kind, node } => self.adds[Self::add_ix(kind, node)],
			SearchMove::Swap { from, to } => self.swaps[from as usize * 32 + to as usize],
			SearchMove::Recover | SearchMove::Pass => 0,
		}
	}

	pub fn bump(&mut self, mv: SearchMove, depth: u8) {
		let inc = i32::from(depth) * i32::from(depth);
		match mv {
			SearchMove::Move { from, to } => {
				let slot = &mut self.moves[from as usize * 32 + to as usize];
				*slot = (*slot + inc).min(20_000);
			}
			SearchMove::Add { kind, node } => {
				let slot = &mut self.adds[Self::add_ix(kind, node)];
				*slot = (*slot + inc).min(20_000);
			}
			SearchMove::Swap { from, to } => {
				let slot = &mut self.swaps[from as usize * 32 + to as usize];
				*slot = (*slot + inc).min(20_000);
			}
			SearchMove::Recover | SearchMove::Pass => {}
		}
	}
}

struct SliceJob {
	hash: u64,
	actor: Actor,
	started: Instant,
	nodes: u64,
	iters: u32,
	last: Option<Action>,
}

/// Persistent searcher: TT, killers, MCTS tree reuse, repetition list.
pub struct Searcher {
	minimax: minimax::MinimaxState,
	mcts: Option<mcts::MctsTree>,
	played_hashes: Vec<u64>,
	stats: SearchStats,
	last_move: Option<SearchMove>,
	config: SearchConfig,
	slice: Option<SliceJob>,
}

impl Default for Searcher {
	fn default() -> Self {
		Self::new()
	}
}

impl Searcher {
	pub fn new() -> Self {
		Self::with_config(SearchConfig::default())
	}

	pub fn with_config(config: SearchConfig) -> Self {
		Self {
			minimax: minimax::MinimaxState::with_config(config),
			mcts: None,
			played_hashes: Vec::new(),
			stats: SearchStats::default(),
			last_move: None,
			config,
			slice: None,
		}
	}

	pub fn stats(&self) -> SearchStats {
		self.stats
	}

	pub fn observe(&mut self, game: &Game) {
		let h = game.repetition_hash();
		if self.played_hashes.last().copied() != Some(h) {
			self.played_hashes.push(h);
		}
	}

	/// Walk trees to `game` (after an action was applied).
	pub fn advance(&mut self, game: &Game) {
		self.observe(game);
		self.slice = None;
		self.minimax.clear_ponder();
		mcts::advance(&mut self.mcts, game, self.config);
	}

	pub fn choose(
		&mut self,
		game: &Game,
		actor: Actor,
		rng: &mut impl Rng,
		think: Duration,
	) -> Action {
		self.choose_with(game, actor, rng, SearchLimit::Time(think))
	}

	pub fn choose_with(
		&mut self,
		game: &Game,
		actor: Actor,
		rng: &mut impl Rng,
		limit: SearchLimit,
	) -> Action {
		self.slice = None;
		self.minimax.clear_ponder();
		self.choose_inner(game, actor, rng, limit, None)
	}

	/// Run up to `slice` of wall time, then return to the caller.
	///
	/// Live clients (especially wasm) call this once per frame so bot search
	/// does not freeze the UI. `None` means keep pumping; `Some` is the move.
	/// Use [`Self::choose_with`] for a complete blocking search.
	///
	/// **Why not a web worker?** `wasm32-unknown-unknown` has no threads
	/// without `atomics` + `SharedArrayBuffer` (COOP/COEP). The minimax TT is
	/// too large to clone into a worker each ply. Time-sliced search reuses
	/// the same [`Searcher`] (TT + MCTS tree) on the animation frame.
	pub fn think_slice(
		&mut self,
		game: &Game,
		actor: Actor,
		rng: &mut impl Rng,
		limit: SearchLimit,
		slice: Duration,
	) -> Option<Action> {
		if !actor.thinks() {
			return Some(self.choose_with(game, actor, rng, limit));
		}
		self.observe(game);
		let hash = search_hash(game);
		let fresh = self.slice.as_ref().is_none_or(|j| j.hash != hash || j.actor != actor);
		if fresh {
			self.minimax.clear_ponder();
			self.slice = Some(SliceJob {
				hash,
				actor,
				started: Instant::now(),
				nodes: 0,
				iters: 0,
				last: None,
			});
		}
		let (started, nodes_done, iters_done, last) = {
			let job = self.slice.as_ref()?;
			(job.started, job.nodes, job.iters, job.last)
		};
		let inner_limit = match limit {
			SearchLimit::Time(total) => {
				let remaining = total.saturating_sub(started.elapsed());
				if remaining.is_zero() {
					self.slice = None;
					return last;
				}
				SearchLimit::Time(remaining.min(slice))
			}
			SearchLimit::Work { nodes, iters } => {
				let rem_n = nodes.saturating_sub(nodes_done);
				let rem_i = iters.saturating_sub(iters_done);
				let mcts_done = matches!(actor, Actor::Mcts) && rem_i == 0;
				let mm_done = !matches!(actor, Actor::Mcts) && rem_n == 0;
				if mcts_done || mm_done {
					self.slice = None;
					return last;
				}
				SearchLimit::Work { nodes: rem_n.max(1), iters: rem_i.max(1) }
			}
		};
		let yield_at = Some(Instant::now() + slice);
		let action = self.choose_inner(game, actor, rng, inner_limit, yield_at);
		let stats = self.stats;
		if let Some(job) = self.slice.as_mut() {
			job.nodes = job.nodes.saturating_add(stats.nodes);
			job.iters = job.iters.saturating_add(stats.iterations);
			job.last = Some(action);
		}
		let done = match limit {
			SearchLimit::Time(total) => {
				self.slice.as_ref().is_some_and(|j| j.started.elapsed() >= total)
			}
			SearchLimit::Work { nodes, iters } => self.slice.as_ref().is_some_and(|j| {
				(actor.thinks() && matches!(actor, Actor::Mcts) && j.iters >= iters)
					|| (!matches!(actor, Actor::Mcts) && j.nodes >= nodes)
			}),
		};
		if done {
			self.slice = None;
			Some(action)
		} else {
			None
		}
	}

	fn choose_inner(
		&mut self,
		game: &Game,
		actor: Actor,
		rng: &mut impl Rng,
		limit: SearchLimit,
		yield_at: Option<Instant>,
	) -> Action {
		self.observe(game);

		self.stats = SearchStats::default();
		let legal = game.legal_actions();
		if legal.is_empty() {
			return Action::Pass;
		}
		let action = match actor {
			Actor::Human => legal[0],
			Actor::Random => {
				let turns = legal_search_moves(game);
				if turns.is_empty() {
					legal[rng.gen_range(0..legal.len())]
				} else {
					let turn = turns[rng.gen_range(0..turns.len())];
					turn.to_action(game).unwrap_or(legal[0])
				}
			}
			Actor::Greedy => {
				let turn = greedy_turn(game, rng, &self.played_hashes);
				turn.to_action(game).unwrap_or(legal[0])
			}
			Actor::Minimax => {
				let (action, stats) =
					minimax::search(&mut self.minimax, game, rng, limit, yield_at);
				self.stats = stats;
				action
			}
			Actor::Mcts => {
				let (action, stats) = match yield_at {
					None => mcts::search(
						&mut self.mcts,
						game,
						&self.played_hashes,
						self.last_move,
						rng,
						limit,
						self.config,
					),
					Some(_) => mcts::search_with_yield(
						&mut self.mcts,
						game,
						&self.played_hashes,
						self.last_move,
						rng,
						limit,
						self.config,
						yield_at,
					),
				};
				self.stats = stats;
				action
			}
		};
		let action = if legal.contains(&action) { action } else { legal[0] };
		self.last_move = SearchMove::from_action(game, action);
		action
	}
}

fn greedy_turn(game: &Game, rng: &mut impl Rng, played: &[u64]) -> SearchMove {
	let turns = legal_search_moves(game);
	let me = game.current_player();
	let mut best_score = i32::MIN;
	let mut best: Vec<SearchMove> = Vec::new();
	for turn in turns {
		let mut child = game.clone();
		if apply_move(&mut child, turn).is_err() {
			continue;
		}
		let h = child.repetition_hash();
		let repeats = count_repeats(played, &[h], h);
		let score = evaluate(&child, me, repeats);
		if score > best_score {
			best_score = score;
			best.clear();
			best.push(turn);
		} else if score == best_score {
			best.push(turn);
		}
	}
	if best.is_empty() {
		return SearchMove::Pass;
	}
	best[rng.gen_range(0..best.len())]
}

/// The same position can have different futures at the turn cap or
/// with a different history of repeated positions. Keep these out of
/// the core repetition key but include them in search and tree reuse.
fn search_hash(game: &Game) -> u64 {
	let h = game.repetition_hash();
	game.position_history()
		.iter()
		.fold(h ^ mix_id(game.turn_count()), |acc, &item| {
			acc.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ item
		})
}

fn mix_id(id: u32) -> u64 {
	let mut x = u64::from(id).wrapping_add(0x9E37_79B9_7F4A_7C15);
	x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
	x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
	x ^ (x >> 31)
}

fn count_repeats(history: &[u64], path: &[u64], hash: u64) -> u16 {
	let n = history.iter().chain(path.iter()).filter(|&&h| h == hash).count();
	n.min(usize::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::RuleSet;
	use rand::rngs::StdRng;
	use rand::SeedableRng;
	use std::time::Duration;

	#[test]
	fn all_bots_can_play_a_short_game() {
		for actor in [Actor::Random, Actor::Greedy, Actor::Minimax, Actor::Mcts] {
			let mut game = Game::new(RuleSet::pattern_maker(), 9);
			let mut rng = StdRng::seed_from_u64(9);
			let mut searcher = Searcher::new();
			for _ in 0..8 {
				if game.status().is_over() {
					break;
				}
				let action =
					searcher.choose_with(&game, actor, &mut rng, SearchLimit::work(240, 8));
				assert!(game.apply(action).is_ok(), "{:?} failed on {:?}", actor, action);
				searcher.advance(&game);
			}
		}
	}

	#[test]
	fn actor_parse_rejects_unknown() {
		assert!(Actor::parse("ologbon").is_err());
		assert_eq!(Actor::parse("MINIMAX").unwrap(), Actor::Minimax);
	}

	#[test]
	fn work_budget_replays_the_same_minimax_move() {
		let game = Game::new(RuleSet::pattern_maker(), 11);
		let limit = SearchLimit::work(240, 8);
		let mut a = Searcher::new();
		let mut b = Searcher::new();
		let mut rng_a = StdRng::seed_from_u64(11);
		let mut rng_b = StdRng::seed_from_u64(11);
		let ma = a.choose_with(&game, Actor::Minimax, &mut rng_a, limit);
		let mb = b.choose_with(&game, Actor::Minimax, &mut rng_b, limit);
		assert_eq!(ma, mb);
		assert_eq!(a.stats().nodes, b.stats().nodes);
		assert_eq!(a.stats().depth, b.stats().depth);
		assert!(a.stats().nodes <= 240);
	}

	#[test]
	fn work_budget_replays_the_same_mcts_move() {
		let game = Game::new(RuleSet::pattern_maker(), 12);
		let limit = SearchLimit::work(80, 12);
		let mut a = Searcher::new();
		let mut b = Searcher::new();
		let mut rng_a = StdRng::seed_from_u64(12);
		let mut rng_b = StdRng::seed_from_u64(12);
		let ma = a.choose_with(&game, Actor::Mcts, &mut rng_a, limit);
		let mb = b.choose_with(&game, Actor::Mcts, &mut rng_b, limit);
		assert_eq!(ma, mb);
		assert_eq!(a.stats().iterations, b.stats().iterations);
		assert_eq!(a.stats().iterations, 12);
	}

	#[test]
	fn minimax_reports_completed_depth() {
		let game = Game::new(RuleSet::pattern_maker(), 2);
		let mut rng = StdRng::seed_from_u64(2);
		let mut searcher = Searcher::new();
		// Work, not wall time: cargo-core is debug and shares the runner with
		// generation tests, so 200ms often aborts before iterative-deepening
		// finishes depth 1. 8000 nodes is enough to complete that ply.
		let action =
			searcher.choose_with(&game, Actor::Minimax, &mut rng, SearchLimit::work(8_000, 8));
		assert!(game.legal_actions().contains(&action));
		assert!(
			searcher.stats().depth >= 1,
			"depth={} nodes={}",
			searcher.stats().depth,
			searcher.stats().nodes
		);
	}

	#[test]
	fn mcts_root_parallel_returns_a_legal_move() {
		let game = Game::new(RuleSet::pattern_maker(), 8);
		let mut cfg = SearchConfig::enhanced();
		cfg.mcts_root_threads = 2;
		let mut searcher = Searcher::with_config(cfg);
		let mut rng = StdRng::seed_from_u64(8);
		let action = searcher.choose_with(&game, Actor::Mcts, &mut rng, SearchLimit::work(80, 16));
		assert!(game.legal_actions().contains(&action));
		assert_eq!(searcher.stats().iterations, 16);
	}

	#[test]
	fn mcts_reports_tree_depth() {
		let game = Game::new(RuleSet::pattern_maker(), 8);
		let mut rng = StdRng::seed_from_u64(8);
		let mut searcher = Searcher::new();
		let _ = searcher.choose_with(&game, Actor::Mcts, &mut rng, SearchLimit::work(80, 24));
		let st = searcher.stats();
		assert!(st.mcts_max_depth >= 1, "expanded MCTS tree should have depth >= 1");
		assert!(st.mcts_avg_depth > 0.0);
		assert!(st.mcts_avg_depth <= f32::from(st.mcts_max_depth) + 1e-3);
		assert_eq!(st.depth, 0, "MCTS does not fill minimax completed-ID depth");
	}

	#[test]
	fn mcts_reports_iterations_per_move() {
		let mut game = Game::new(RuleSet::pattern_maker(), 8);
		let mut rng = StdRng::seed_from_u64(8);
		let mut searcher = Searcher::new();
		for iters in [8, 12] {
			let action =
				searcher.choose_with(&game, Actor::Mcts, &mut rng, SearchLimit::work(80, iters));
			assert_eq!(searcher.stats().iterations, iters);
			game.apply(action).unwrap();
			searcher.advance(&game);
		}
	}

	#[test]
	fn think_slice_work_budget_finishes_and_stays_legal() {
		let game = Game::new(RuleSet::pattern_maker(), 11);
		let limit = SearchLimit::work(240, 8);
		let mut searcher = Searcher::new();
		let mut rng = StdRng::seed_from_u64(11);
		let mut action = None;
		for _ in 0..8 {
			if let Some(a) = searcher.think_slice(
				&game,
				Actor::Minimax,
				&mut rng,
				limit,
				Duration::from_secs(30),
			) {
				action = Some(a);
				break;
			}
		}
		let action = action.expect("work budget should finish in one long slice");
		assert!(game.legal_actions().contains(&action));
	}

	#[test]
	fn think_slice_greedy_is_immediate() {
		let game = Game::new(RuleSet::pattern_maker(), 4);
		let mut searcher = Searcher::new();
		let mut rng = StdRng::seed_from_u64(4);
		let action = searcher.think_slice(
			&game,
			Actor::Greedy,
			&mut rng,
			SearchLimit::time_ms(80),
			Duration::from_millis(1),
		);
		assert!(action.is_some());
		assert!(game.legal_actions().contains(&action.unwrap()));
	}
}
