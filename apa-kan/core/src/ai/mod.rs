//! Bot players: random, greedy one-ply, ID alpha-beta, and PUCT/RAVE MCTS.

mod eval;
mod mcts;
mod minimax;
mod search_config;
mod search_move;
mod zobrist;

use std::time::Duration;

use web_time::Instant;

use rand::Rng;

use crate::game::{Action, Game, Player, RuleSet};

pub use eval::{evaluate, evaluate_with, terminal_score, WIN};
pub use search_config::SearchConfig;
pub use search_move::{
	apply_search_turn, cheap_order, legal_search_moves, legal_search_turns, order_fit_features,
	OrderFitFeatures, SearchMove, SearchTurn,
};
pub use zobrist::{hash as visible_hash, occupancy_hash};

/// Mean minimax nodes per move at 1000 ms, single-threaded, release, this VM.
///
/// Measured 2026-11-14 with `apa-kan-bench --calibrate --think-ms 1000 --seed 1`
/// (3 games × 16 moves, minimax vs MCTS): n=24, mean=131781, min=46720,
/// max=248256, mean completed ID depth=3.58. Rounded to 132000.
/// Documented in `apa-kan/game/benchmark_results/README.md`.
pub const CALIBRATED_NODES_PER_MOVE: u64 = 132_000;

/// Mean MCTS iterations per move at 1000 ms, single-threaded, release, this VM.
/// Same calibrate run: n=24, mean=2635, min=1327, max=3961. Rounded to 2600.
pub const CALIBRATED_ITERS_PER_MOVE: u32 = 2_600;

/// Light work budget used by locked-ruleset sanity / exactplay H2H cells
/// (`nodes:33000,iters:650` ≈ 250 ms at the calibrated rate).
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

	pub fn is_work(self) -> bool {
		matches!(self, Self::Work { .. })
	}

	pub fn think_ms(self) -> u64 {
		match self {
			Self::Time(d) => d.as_millis() as u64,
			Self::Work { .. } => 0,
		}
	}

	pub fn nodes(self) -> Option<u64> {
		match self {
			Self::Work { nodes, .. } => Some(nodes),
			Self::Time(_) => None,
		}
	}

	pub fn iters(self) -> Option<u32> {
		match self {
			Self::Work { iters, .. } => Some(iters),
			Self::Time(_) => None,
		}
	}

	pub fn label(self) -> String {
		match self {
			Self::Time(d) => format!("think_ms={}", d.as_millis()),
			Self::Work { nodes, iters } => format!("budget=nodes:{nodes},iters:{iters}"),
		}
	}
}

use eval::evaluate as eval_pos;
use search_move::legal_search_moves as search_moves;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
	Human,
	Random,
	Greedy,
	Minimax,
	MinimaxLegacy,
	Mcts,
}

impl Actor {
	pub fn parse(s: &str) -> Result<Self, String> {
		match s.to_ascii_lowercase().as_str() {
			"human" => Ok(Actor::Human),
			"random" => Ok(Actor::Random),
			"greedy" => Ok(Actor::Greedy),
			"minimax" => Ok(Actor::Minimax),
			"minimax-legacy" | "minimax_legacy" | "old-minimax" => Ok(Actor::MinimaxLegacy),
			"mcts" => Ok(Actor::Mcts),
			other => Err(format!(
					"unknown actor '{other}' (expected human|random|greedy|minimax|minimax-legacy|mcts)"
				)),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Actor::Human => "human",
			Actor::Random => "random",
			Actor::Greedy => "greedy",
			Actor::Minimax => "minimax",
			Actor::MinimaxLegacy => "minimax-legacy",
			Actor::Mcts => "mcts",
		}
	}

	pub fn is_human(self) -> bool {
		matches!(self, Actor::Human)
	}

	pub fn thinks(self) -> bool {
		matches!(self, Actor::Minimax | Actor::MinimaxLegacy | Actor::Mcts)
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

/// Alpha-beta accounting for one minimax call. Counters only; they do not
/// change move choice.
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchTrace {
	pub tt_probes: u64,
	pub tt_hits: u64,
	pub tt_cuts: u64,
	pub beta_cuts: u64,
	pub first_move_cuts: u64,
	pub lmr_reductions: u64,
	pub lmr_researches: u64,
	pub pvs_nulls: u64,
	pub pvs_researches: u64,
	pub q_nodes: u64,
	pub terminals: u64,
	pub terminal_wins: u64,
	pub terminal_losses: u64,
	pub terminal_draws: u64,
	pub same_side_children: u64,
	pub opening_children: u64,
	pub ratchet_children: u64,
	pub max_ply: u8,
	/// First ply (from root=1) that returned a win score for the side to move; 0 if none.
	pub first_win_ply: u8,
	pub first_loss_ply: u8,
}

pub struct HistoryTable {
	moves: Vec<i32>,
	adds: Vec<i32>,
	claims: Vec<i32>,
	swaps: Vec<i32>,
	converts: Vec<i32>,
}

impl HistoryTable {
	pub fn new() -> Self {
		Self {
			moves: vec![0; 32 * 32],
			adds: vec![0; crate::game::KIND_COUNT * 2 * 32],
			claims: vec![0; 32],
			swaps: vec![0; 32 * 32],
			converts: vec![0; 32],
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
			SearchMove::Claim { node } => self.claims[node as usize],
			SearchMove::Swap { from, to } => self.swaps[from as usize * 32 + to as usize],
			SearchMove::Convert { node } => self.converts[node as usize],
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
			SearchMove::Claim { node } => {
				let slot = &mut self.claims[node as usize];
				*slot = (*slot + inc).min(20_000);
			}
			SearchMove::Swap { from, to } => {
				let slot = &mut self.swaps[from as usize * 32 + to as usize];
				*slot = (*slot + inc).min(20_000);
			}
			SearchMove::Convert { node } => {
				let slot = &mut self.converts[node as usize];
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
	trace: SearchTrace,
	pv: Vec<Action>,
	config: SearchConfig,
	slice: Option<SliceJob>,
	/// Remaining main-phase MOVE/SWAP after a two-phase prep, so one search
	/// budget covers the whole player turn.
	pending: Option<SearchMove>,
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
			trace: SearchTrace::default(),
			pv: Vec::new(),
			config,
			slice: None,
			pending: None,
		}
	}

	pub fn stats(&self) -> SearchStats {
		self.stats
	}

	pub fn trace(&self) -> SearchTrace {
		self.trace
	}

	pub fn principal_variation(&self) -> &[Action] {
		&self.pv
	}

	/// Cap iterative deepening (1..=16). Used by the log-analyze tool.
	pub fn set_max_id_depth(&mut self, depth: u8) {
		self.minimax.max_id_depth = depth.clamp(1, 16);
	}

	pub fn observe(&mut self, game: &Game) {
		let h = zobrist::occupancy_hash(game);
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
	/// Blocking [`Self::choose_with`] is unchanged: benches and tests still
	/// run one complete search.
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
		if self.pending.is_some() {
			return Some(self.choose_inner(game, actor, rng, limit, None));
		}
		if !actor.thinks() {
			return Some(self.choose_with(game, actor, rng, limit));
		}
		self.observe(game);
		let hash = occupancy_hash(game);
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
		if let Some(pending) = self.pending.take() {
			if let Some(action) = pending.to_action(game) {
				if game.legal_actions().contains(&action) {
					self.stats = SearchStats::default();
					self.trace = SearchTrace::default();
					self.pv.clear();
					self.minimax.last_move = Some(SearchTurn::single(pending));
					return action;
				}
			}
		}
		self.stats = SearchStats::default();
		self.trace = SearchTrace::default();
		self.pv.clear();
		let legal = game.legal_actions();
		if legal.is_empty() {
			return Action::Pass;
		}
		let last_first = self.minimax.last_move.map(|t| t.first);
		let action = match actor {
			Actor::Human => legal[0],
			Actor::Random => {
				let turns = legal_search_turns(game);
				if turns.is_empty() {
					legal[rng.gen_range(0..legal.len())]
				} else {
					let turn = turns[rng.gen_range(0..turns.len())];
					self.pending = turn.second;
					turn.to_first_action(game).unwrap_or(legal[0])
				}
			}
			Actor::Greedy => {
				let turn = greedy_turn(game, rng, &self.played_hashes);
				self.pending = turn.second;
				turn.to_first_action(game).unwrap_or(legal[0])
			}
			Actor::Minimax | Actor::MinimaxLegacy => {
				self.minimax.legacy = actor == Actor::MinimaxLegacy;
				self.minimax.config = self.config;
				let (action, stats, trace, pv) = match yield_at {
					None => {
						minimax::search(&mut self.minimax, game, &self.played_hashes, rng, limit)
					}
					Some(_) => minimax::search_with_yield(
						&mut self.minimax,
						game,
						&self.played_hashes,
						rng,
						limit,
						yield_at,
					),
				};
				self.stats = stats;
				self.trace = trace;
				self.pv = pv;
				self.pending = self.minimax.ponder_best.and_then(|t| t.second);
				action
			}
			Actor::Mcts => {
				let (action, stats) = match yield_at {
					None => mcts::search(
						&mut self.mcts,
						game,
						&self.played_hashes,
						last_first,
						rng,
						limit,
						self.config,
					),
					Some(_) => mcts::search_with_yield(
						&mut self.mcts,
						game,
						&self.played_hashes,
						last_first,
						rng,
						limit,
						self.config,
						yield_at,
					),
				};
				self.stats = stats;
				if game.uses_composite_search() && action.is_prep() {
					let mut child = game.clone();
					if child.apply(action).is_ok() && !child.status().is_over() {
						self.pending = search_moves(&child).into_iter().find(|m| {
							matches!(m, SearchMove::Move { .. } | SearchMove::Swap { .. })
						});
					}
				}
				action
			}
		};
		let action = if game.legal_actions().contains(&action) {
			action
		} else {
			self.pending = None;
			legal[0]
		};
		if !(game.uses_composite_search() && action.is_prep()) {
			self.pending = None;
		}
		self.minimax.last_move = match action {
			Action::Move { from, to } => Some(SearchTurn::single(SearchMove::Move { from, to })),
			Action::Swap { from, to } => Some(SearchTurn::single(SearchMove::Swap { from, to })),
			Action::Convert { node } => Some(SearchTurn::single(SearchMove::Convert { node })),
			Action::Claim { node } => Some(SearchTurn::single(SearchMove::Claim { node })),
			Action::Recover => Some(SearchTurn::single(SearchMove::Recover)),
			Action::Add { .. } => Some(SearchTurn::single(SearchMove::from_action(game, action))),
			Action::Pass => None,
		};
		action
	}
}

pub fn choose(game: &Game, actor: Actor, rng: &mut impl Rng, think: Duration) -> Action {
	let mut searcher = Searcher::new();
	searcher.choose(game, actor, rng, think)
}

pub fn choose_with(game: &Game, actor: Actor, rng: &mut impl Rng, limit: SearchLimit) -> Action {
	let mut searcher = Searcher::new();
	searcher.choose_with(game, actor, rng, limit)
}

fn greedy_turn(game: &Game, rng: &mut impl Rng, played: &[u64]) -> SearchTurn {
	let turns = legal_search_turns(game);
	let me = game.current_player();
	let mut best_score = i32::MIN;
	let mut best: Vec<SearchTurn> = Vec::new();
	for turn in turns {
		let mut child = game.clone();
		if apply_search_turn(&mut child, turn).is_err() {
			continue;
		}
		let h = zobrist::occupancy_hash(&child);
		let repeats = count_repeats(played, &[h], h);
		let score = eval_pos(&child, me, repeats);
		if score > best_score {
			best_score = score;
			best.clear();
			best.push(turn);
		} else if score == best_score {
			best.push(turn);
		}
	}
	if best.is_empty() {
		return legal_search_turns(game)
			.into_iter()
			.next()
			.or_else(|| {
				game.legal_actions()
					.into_iter()
					.next()
					.map(|a| SearchTurn::single(SearchMove::from_action(game, a)))
			})
			.unwrap_or(SearchTurn::single(SearchMove::Pass));
	}
	best[rng.gen_range(0..best.len())]
}

pub fn count_repeats(history: &[u64], path: &[u64], hash: u64) -> u16 {
	let n = history.iter().chain(path.iter()).filter(|&&h| h == hash).count();
	n.min(usize::from(u16::MAX)) as u16
}

#[derive(Clone, Debug, Default)]
pub struct BranchingReport {
	pub add_n: u64,
	pub add_sum: u64,
	pub add_max: u32,
	pub move_n: u64,
	pub move_sum: u64,
	pub move_max: u32,
	pub claim_n: u64,
	pub claim_sum: u64,
	pub claim_max: u32,
	pub swap_n: u64,
	pub swap_sum: u64,
	pub swap_max: u32,
	pub convert_n: u64,
	pub convert_sum: u64,
	pub convert_max: u32,
	pub all_n: u64,
	pub all_sum: u64,
	pub all_max: u32,
	pub games: u32,
}

impl BranchingReport {
	pub fn add_avg(&self) -> f64 {
		if self.add_n == 0 {
			0.0
		} else {
			self.add_sum as f64 / self.add_n as f64
		}
	}

	pub fn move_avg(&self) -> f64 {
		if self.move_n == 0 {
			0.0
		} else {
			self.move_sum as f64 / self.move_n as f64
		}
	}

	pub fn claim_avg(&self) -> f64 {
		if self.claim_n == 0 {
			0.0
		} else {
			self.claim_sum as f64 / self.claim_n as f64
		}
	}

	pub fn swap_avg(&self) -> f64 {
		if self.swap_n == 0 {
			0.0
		} else {
			self.swap_sum as f64 / self.swap_n as f64
		}
	}

	pub fn convert_avg(&self) -> f64 {
		if self.convert_n == 0 {
			0.0
		} else {
			self.convert_sum as f64 / self.convert_n as f64
		}
	}

	pub fn all_avg(&self) -> f64 {
		if self.all_n == 0 {
			0.0
		} else {
			self.all_sum as f64 / self.all_n as f64
		}
	}

	fn record(&mut self, game: &Game) {
		let adds = game.legal_adds().len() as u32;
		let moves = game.legal_moves().len() as u32;
		let all = game.legal_actions().len() as u32;
		if adds > 0 {
			self.add_n += 1;
			self.add_sum += u64::from(adds);
			self.add_max = self.add_max.max(adds);
		}
		if moves > 0 {
			self.move_n += 1;
			self.move_sum += u64::from(moves);
			self.move_max = self.move_max.max(moves);
		}
		let claims = game.legal_claims().len() as u32;
		if claims > 0 {
			self.claim_n += 1;
			self.claim_sum += u64::from(claims);
			self.claim_max = self.claim_max.max(claims);
		}
		let swaps = game.legal_swaps().len() as u32;
		if swaps > 0 {
			self.swap_n += 1;
			self.swap_sum += u64::from(swaps);
			self.swap_max = self.swap_max.max(swaps);
		}
		let converts = game.legal_converts().len() as u32;
		if converts > 0 {
			self.convert_n += 1;
			self.convert_sum += u64::from(converts);
			self.convert_max = self.convert_max.max(converts);
		}
		self.all_n += 1;
		self.all_sum += u64::from(all);
		self.all_max = self.all_max.max(all);
	}
}

/// Average and max legal-action branching over real greedy/random games.
pub fn sample_branching(games: u32, seed: u64, rules: RuleSet) -> BranchingReport {
	sample_branching_on(games, seed, rules, None)
}

pub fn sample_branching_on(
	games: u32,
	seed: u64,
	rules: RuleSet,
	scenario: Option<&crate::scenario::Scenario>,
) -> BranchingReport {
	use rand::rngs::StdRng;
	use rand::SeedableRng;

	let mut report = BranchingReport { games, ..BranchingReport::default() };
	let pairings = [
		(Actor::Greedy, Actor::Random),
		(Actor::Random, Actor::Greedy),
		(Actor::Greedy, Actor::Greedy),
	];
	for n in 0..games.max(1) {
		let (p1, p2) = pairings[n as usize % pairings.len()];
		let seed = seed.wrapping_add(u64::from(n).wrapping_mul(997));
		let mut game = Game::start(rules, seed, scenario).unwrap_or_else(|e| {
			panic!("scenario deal failed: {e}");
		});
		let mut rng = StdRng::seed_from_u64(seed ^ 0xB4A7);
		let mut guard = 0u32;
		while !game.status().is_over() {
			report.record(&game);
			guard += 1;
			if guard > rules.turn_limit.saturating_mul(4) + 8 {
				break;
			}
			let actor = match game.current_player() {
				Player::One => p1,
				Player::Two => p2,
			};
			let action = choose(&game, actor, &mut rng, Duration::from_millis(1));
			if game.apply(action).is_err() {
				break;
			}
		}
	}
	report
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
	fn random_plays_a_legal_action() {
		let game = Game::new(RuleSet::default(), 3);
		let mut rng = StdRng::seed_from_u64(3);
		let action = choose(&game, Actor::Random, &mut rng, Duration::from_millis(1));
		let legal = game.legal_actions();
		assert!(legal.contains(&action));
	}

	#[test]
	fn greedy_prefers_something_legal() {
		let game = Game::new(RuleSet::default(), 4);
		let mut rng = StdRng::seed_from_u64(4);
		let action = choose(&game, Actor::Greedy, &mut rng, Duration::from_millis(1));
		assert!(game.legal_actions().contains(&action));
	}

	#[test]
	fn greedy_prefers_immediate_center_hold_win() {
		use crate::game::{Action, Player, TileColor};

		let mut rules = RuleSet::default();
		rules.center_hold_win = true;
		rules.center_hold_n = 1;
		rules.no_same_piece_twice = crate::game::SamePieceTwice::Off;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let from = game.board().neighbors(center).first().copied().expect("center has neighbors");
		let mover = game.alloc_tile(Player::One, TileColor::Blue, 3, 1);
		game.place_tile(from, mover);
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![opp]);
		game.pad_above_low_value();
		game.set_current(Player::One);
		assert!(game.legal_destinations(from).contains(&center));
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Greedy, &mut rng, Duration::from_millis(1));
		assert_eq!(action, Action::Move { from, to: center });
	}

	#[test]
	fn minimax_takes_immediate_center_hold_win() {
		use crate::game::{Action, Player, TileColor};

		let mut rules = RuleSet::default();
		rules.center_hold_win = true;
		rules.center_hold_n = 1;
		rules.no_same_piece_twice = crate::game::SamePieceTwice::Off;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let from = game.board().neighbors(center).first().copied().expect("center has neighbors");
		let mover = game.alloc_tile(Player::One, TileColor::Blue, 3, 1);
		game.place_tile(from, mover);
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![opp]);
		game.pad_above_low_value();
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		assert_eq!(action, Action::Move { from, to: center });
	}

	#[test]
	fn minimax_completes_center_hold_instead_of_vacating() {
		use crate::game::{Action, EndReason, GameStatus, Player, TileColor};

		let mut rules = RuleSet::default();
		rules.center_hold_win = true;
		rules.center_hold_n = 5;
		rules.no_same_piece_twice = crate::game::SamePieceTwice::Off;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let occupant = game.alloc_tile(Player::One, TileColor::Blue, 3, 1);
		game.place_tile(center, occupant);
		let extra = game.alloc_tile(Player::One, TileColor::Green, 2, 1);
		game.set_bench(Player::One, vec![extra]);
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![opp]);
		game.pad_above_low_value();
		game.set_center_hold(Player::One, 4);
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		if let Action::Move { from, .. } = action {
			assert_ne!(from, center, "minimax vacated the center one hold from winning");
		}
		assert!(game.apply(action).is_ok());
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::CenterHold }
		);
	}

	#[test]
	fn minimax_takes_immediate_clean_capture() {
		use crate::game::{EndReason, GameStatus, Player, TileColor};

		let mut game = Game::empty(RuleSet::clean_capture());
		game.force_post_opening();
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		for (node, color) in [(nbs[0], TileColor::Green), (nbs[1], TileColor::Orange)] {
			let t = game.alloc_tile(Player::One, color, 3, 1);
			game.place_tile(node, t);
		}
		let weak = game.alloc_tile(Player::Two, TileColor::Blue, 1, 1);
		game.place_tile(spawn, weak);
		let far = game.board().spawns()[4];
		let t = game.alloc_tile(Player::Two, TileColor::Green, 3, 1);
		game.place_tile(far, t);
		assert!(game.is_overwhelmed(spawn));
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose_with(&game, Actor::Minimax, &mut rng, SearchLimit::work(8_000, 8));
		game.apply(action).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::CleanCapture },
			"minimax must take the immediate clean capture, chose {action:?}"
		);
	}

	#[test]
	fn minimax_takes_immediate_clean_breakthrough() {
		use crate::game::{EndReason, GameStatus, Player, TurnMode};

		for mode in [TurnMode::Single, TurnMode::TwoPhase] {
			let mut game = Game::empty(RuleSet::clean_breakthrough());
			game.set_turn_mode(mode);
			game.force_post_opening();
			let (from, to, _) =
				crate::breakthrough::seed_clean_breakthrough(&mut game, Player::One);
			game.set_bench(Player::One, Vec::new());
			game.set_bench(Player::Two, Vec::new());
			game.set_current(Player::One);
			assert!(
				game.legal_destinations(from).contains(&to),
				"seeded MOVE {from}->{to} must stay legal"
			);
			let mut rng = StdRng::seed_from_u64(1);
			let action = choose_with(&game, Actor::Minimax, &mut rng, SearchLimit::work(8_000, 8));
			game.apply(action).unwrap();
			if mode.is_two_phase() && !game.status().is_over() {
				let action2 =
					choose_with(&game, Actor::Minimax, &mut rng, SearchLimit::work(8_000, 8));
				game.apply(action2).unwrap();
			}
			assert_eq!(
				game.status(),
				GameStatus::Won { winner: Player::One, reason: EndReason::CleanBreakthrough },
				"minimax must take the immediate clean breakthrough in {mode:?}, status={:?} first={action:?}",
				game.status()
			);
		}
	}

	#[test]
	fn minimax_takes_the_tied_match_point_capture_under_capture_b() {
		use crate::game::{EndReason, GameStatus, Player, TileColor};

		let mut game = Game::empty(RuleSet::capture_b());
		let spawn = game.board().spawns()[0];
		let nbs = game.board().neighbors(spawn).to_vec();
		for (node, color) in [(nbs[0], TileColor::Green), (nbs[1], TileColor::Orange)] {
			let t = game.alloc_tile(Player::One, color, 3, 1);
			game.place_tile(node, t);
		}
		let weak = game.alloc_tile(Player::Two, TileColor::Blue, 1, 1);
		game.place_tile(spawn, weak);
		let far = game.board().spawns()[4];
		let t = game.alloc_tile(Player::Two, TileColor::Green, 3, 1);
		game.place_tile(far, t);
		assert!(game.is_overwhelmed(spawn));
		game.set_capture_score_for_test(Player::One, 4);
		game.set_capture_score_for_test(Player::Two, 4);
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		game.apply(action).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Score },
			"minimax must see the 4-4 capture as a win, chose {action:?}"
		);
	}

	#[test]
	fn minimax_takes_immediate_control_win() {
		use crate::game::{EndReason, GameStatus, Player, TileColor};

		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 1;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let inner = game.board().inner_ring().to_vec();
		// Same color: a blue center with four green inner neighbors is overwhelmed.
		let occupant = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(center, occupant);
		for &node in inner.iter().take(4) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		let extra = game.alloc_tile(Player::One, TileColor::Blue, 2, 1);
		game.set_bench(Player::One, vec![extra]);
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![opp]);
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		assert!(game.apply(action).is_ok());
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
	}

	#[test]
	fn minimax_takes_cascade_control_win_at_target_four() {
		use crate::game::{EndReason, EndgameRule, GameStatus, Player, TileColor};

		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.cascade_winner_swap = false;
		rules.center_hold_win = false;
		rules.control_win = true;
		rules.endgame_rule = EndgameRule::ControlCascade;
		rules.control_hold_turns = 1;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let inner = game.board().inner_ring().to_vec();
		let occupant = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(center, occupant);
		for &node in inner.iter().take(2) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		let land = inner[2];
		let from = game
			.board()
			.neighbors(land)
			.iter()
			.copied()
			.find(|&n| game.board().is_spawn(n) && game.tile_at(n).is_none())
			.expect("empty inner has a spawn neighbor");
		let mover = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(from, mover);
		game.set_budget_tokens(Player::One, Vec::new());
		// Keep P2 alive and away from P1's landing so the winning MOVE is
		// Control, not Elimination / LockedOut.
		let mut hot = std::collections::HashSet::new();
		for (node, tile) in game.tiles() {
			if tile.owner == Player::One {
				hot.insert(node);
				hot.extend(game.board().neighbors(node).iter().copied());
			}
		}
		hot.insert(land);
		hot.extend(game.board().neighbors(land).iter().copied());
		let p2_homes: Vec<_> = game
			.board()
			.spawns()
			.iter()
			.copied()
			.filter(|s| !hot.contains(s) && game.tile_at(*s).is_none())
			.take(2)
			.collect();
		assert!(p2_homes.len() >= 2, "need two distant spawns for P2, got {p2_homes:?}");
		for &s in &p2_homes {
			let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
			game.place_tile(s, opp);
		}
		game.set_budget_tokens(Player::Two, Vec::new());
		assert_eq!(game.max_material(), 4);
		assert_eq!(game.control_need(), 4);
		assert_eq!(game.control_count(Player::One), 3);
		assert!(game.is_alive(Player::Two));
		game.set_current(Player::One);
		assert!(
			game.legal_destinations(from).contains(&land),
			"winning MOVE {from}->{land} must be legal"
		);
		let mut probe = game.clone();
		probe.apply(Action::Move { from, to: land }).unwrap();
		assert_eq!(
			probe.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control },
			"forced winning MOVE must end the game"
		);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(250));
		assert!(game.apply(action).is_ok());
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control },
			"minimax should take the cascade control win, got {:?} after {action:?} (winning dest {from}->{land})",
			game.status()
		);
	}

	#[test]
	fn minimax_takes_cascade_turn_gain_extra_turn_win() {
		use crate::game::{EndReason, GameStatus, Player};

		let (mut game, extra, from, _land) = Game::cascade_turn_gain_forced_extra_win();
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		assert_eq!(
			action,
			crate::game::Action::Add { bench_index: 0, node: extra },
			"should ADD to drop and keep the extra turn"
		);
		assert!(game.apply(action).is_ok());
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.current_player(), Player::One);
		assert!(game.extra_turn_active());
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		match action {
			crate::game::Action::Move { from: src, .. } => {
				assert_eq!(src, from, "extra-turn MOVE should be the piece just ADDed");
			}
			other => panic!("expected MOVE from {from}, got {other:?}"),
		}
		assert!(game.apply(action).is_ok());
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
	}

	#[test]
	fn minimax_takes_immediate_cascade_drop_win() {
		use crate::game::{EndReason, GameStatus, Player};

		let (mut game, extra) = Game::cascade_unique_holder_drop_position(3);
		assert_eq!(game.control_need(), 5);
		assert_eq!(game.control_ratchet(), 5);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		assert_eq!(action, crate::game::Action::Claim { node: extra });
		assert!(game.apply(action).is_ok());
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
		assert!(game.control_win_immediate());
		assert_eq!(game.control_ratchet(), 4);
	}

	#[test]
	fn minimax_completes_control_hold_instead_of_vacating() {
		use crate::game::{EndReason, GameStatus, Player, TileColor};

		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.control_win = true;
		rules.control_n = 5;
		rules.control_hold_turns = 3;
		rules.no_same_piece_twice = crate::game::SamePieceTwice::Off;
		let mut game = Game::empty(rules);
		let center = game.board().center();
		let inner = game.board().inner_ring().to_vec();
		let occupant = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
		game.place_tile(center, occupant);
		for &node in inner.iter().take(4) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		let extra = game.alloc_tile(Player::One, TileColor::Blue, 2, 1);
		game.set_bench(Player::One, vec![extra]);
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![opp]);
		game.set_control_hold(Player::One, 2);
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose(&game, Actor::Minimax, &mut rng, Duration::from_millis(80));
		assert!(game.apply(action).is_ok());
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Control }
		);
	}

	#[test]
	fn minimax_takes_immediate_petal_majority_win() {
		use crate::game::{EndReason, GameStatus, Player, TileColor};

		let mut rules = RuleSet::default();
		rules.center_hold_win = false;
		rules.control_win = false;
		rules.petal_majority_win = true;
		rules.petal_majority_n = 1;
		let mut game = Game::empty(rules);
		let inner = game.board().inner_ring().to_vec();
		for &node in inner.iter().take(5) {
			let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(node, tile);
		}
		let extra = game.alloc_tile(Player::One, TileColor::Blue, 2, 1);
		game.set_bench(Player::One, vec![extra]);
		let opp = game.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		game.set_bench(Player::Two, vec![opp]);
		game.pad_above_low_value();
		game.set_current(Player::One);
		let mut rng = StdRng::seed_from_u64(1);
		let action = choose_with(&game, Actor::Minimax, &mut rng, SearchLimit::work(8_000, 8));
		assert!(game.apply(action).is_ok(), "chose {action:?}");
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::PetalMajority },
			"minimax must take the immediate petal majority, chose {action:?}"
		);
	}

	#[test]
	fn all_bots_can_play_a_short_game() {
		for actor in [Actor::Random, Actor::Greedy, Actor::Minimax, Actor::Mcts] {
			let mut game = Game::new(RuleSet::default(), 9);
			let mut rng = StdRng::seed_from_u64(9);
			let mut searcher = Searcher::new();
			for _ in 0..8 {
				if game.status().is_over() {
					break;
				}
				let action = searcher.choose(&game, actor, &mut rng, Duration::from_millis(12));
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
		let game = Game::new(RuleSet::default(), 11);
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
		let game = Game::new(RuleSet::default(), 12);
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
		let game = Game::new(RuleSet::default(), 2);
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
		let game = Game::new(RuleSet::default(), 8);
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
		let game = Game::new(RuleSet::default(), 8);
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
		let mut game = Game::new(RuleSet::default(), 8);
		let mut rng = StdRng::seed_from_u64(8);
		let mut searcher = Searcher::new();
		let _ = searcher.choose(&game, Actor::Mcts, &mut rng, Duration::from_millis(30));
		let first = searcher.stats().iterations;
		assert!(first >= 1);
		let action = searcher.choose(&game, Actor::Mcts, &mut rng, Duration::from_millis(30));
		assert!(game.apply(action).is_ok());
		searcher.advance(&game);
		let _ = searcher.choose(&game, Actor::Mcts, &mut rng, Duration::from_millis(30));
		let second = searcher.stats().iterations;
		assert!(second >= 1);
		assert!(
			second < first.saturating_mul(50) + 50,
			"iterations should be per-move, not a runaway cumulative ({first} then {second})"
		);
	}

	#[test]
	fn shuffle_bags_does_not_touch_the_public_bench() {
		let mut game = Game::new(RuleSet::default(), 1);
		assert_eq!(
			game.bag_len(Player::One),
			crate::game::BAG_SIZE - crate::game::BAG_SIZE_DEFAULT
		);
		let kinds =
			|g: &Game, p: Player| g.bench(p).iter().map(|t| t.kind_index()).collect::<Vec<_>>();
		let before = kinds(&game, Player::One);
		let mut rng = StdRng::seed_from_u64(99);
		game.shuffle_bags(&mut rng);
		assert_eq!(before, kinds(&game, Player::One));
		assert_eq!(
			game.bag_len(Player::One),
			crate::game::BAG_SIZE - crate::game::BAG_SIZE_DEFAULT
		);
	}

	#[test]
	fn shuffle_bags_preserves_legacy_hidden_remainder() {
		use crate::game::TileColor;
		let mut game = Game::empty(RuleSet::default());
		let leftovers: Vec<_> = (0..6)
			.map(|i| {
				game.alloc_tile(
					Player::One,
					if i % 2 == 0 { TileColor::Green } else { TileColor::Orange },
					1,
					1,
				)
			})
			.collect();
		game.set_bag(Player::One, leftovers);
		let kinds = |g: &Game, p: Player| {
			let mut v: Vec<_> = g.bag(p).iter().map(|t| t.kind_index()).collect();
			v.sort_unstable();
			v
		};
		let before = kinds(&game, Player::One);
		let mut rng = StdRng::seed_from_u64(99);
		game.shuffle_bags(&mut rng);
		assert_eq!(before, kinds(&game, Player::One));
		assert_eq!(game.bag_len(Player::One), 6);
	}

	#[test]
	fn branching_sample_sees_adds() {
		let report = sample_branching(2, 1, RuleSet::default());
		assert!(report.add_n > 0);
		assert!(report.add_max >= 8);
		assert!(report.all_avg() > 0.0);
	}

	#[test]
	fn think_slice_work_budget_finishes_and_stays_legal() {
		let game = Game::new(RuleSet::default(), 11);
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
		let game = Game::new(RuleSet::default(), 4);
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
