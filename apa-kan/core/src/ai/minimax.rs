//! Iterative-deepening alpha-beta with optional TT, killers/history, LMR, PVS,
//! and quiescence. Levers live on [`super::SearchConfig`].

use web_time::Instant;

use rand::Rng;

use crate::game::{Action, Game, Player};

use super::eval::{evaluate_with, terminal_score, WIN};
use super::search_move::{apply_move, legal_search_moves, PatternOrder, SearchMove};
use super::{count_repeats, search_hash, HistoryTable, SearchConfig, SearchLimit, SearchStats};

enum Stop {
	Time(Instant),
	Nodes(u64),
}

pub const MAX_PLY: usize = 48;

#[derive(Clone, Copy)]
enum Bound {
	Exact = 0,
	Lower = 1,
	Upper = 2,
}

#[derive(Clone, Copy, Default)]
struct TTEntry {
	hash: u64,
	score: i32,
	depth: u8,
	flag: u8,
	kind: u16,
	a: u8,
	b: u8,
}

struct TranspositionTable {
	entries: Vec<TTEntry>,
	mask: usize,
}

impl TranspositionTable {
	pub fn with_bits(bits: u8) -> Self {
		let bits = bits.clamp(12, 22);
		let n = 1usize << bits;
		Self { entries: vec![TTEntry::default(); n], mask: n - 1 }
	}

	fn probe(&self, hash: u64) -> Option<&TTEntry> {
		let e = &self.entries[hash as usize & self.mask];
		if e.hash == hash {
			Some(e)
		} else {
			None
		}
	}

	fn store(&mut self, hash: u64, depth: u8, score: i32, flag: Bound, best: Option<SearchMove>) {
		let slot = hash as usize & self.mask;
		let cur = &self.entries[slot];
		if cur.hash == hash && cur.depth > depth {
			return;
		}
		let (kind, a, b) = best.map(SearchMove::pack).unwrap_or((u16::MAX - 2, 0, 0));
		self.entries[slot] = TTEntry { hash, score, depth, flag: flag as u8, kind, a, b };
	}
}

pub struct MinimaxState {
	tt: TranspositionTable,
	killers: [[Option<SearchMove>; 2]; MAX_PLY],
	history: HistoryTable,
	config: SearchConfig,
	/// Position key of an in-progress ID search so a later slice can resume.
	ponder_hash: u64,
	ponder_depth: u8,
	ponder_best: Option<SearchMove>,
	ponder_nodes: u64,
}

impl MinimaxState {
	pub fn with_config(config: SearchConfig) -> Self {
		Self {
			tt: TranspositionTable::with_bits(config.tt_bits),
			killers: [[None; 2]; MAX_PLY],
			history: HistoryTable::new(),
			config,
			ponder_hash: 0,
			ponder_depth: 0,
			ponder_best: None,
			ponder_nodes: 0,
		}
	}

	pub fn clear_ponder(&mut self) {
		self.ponder_hash = 0;
		self.ponder_depth = 0;
		self.ponder_best = None;
		self.ponder_nodes = 0;
	}
}

struct Ctx<'a> {
	stop: Stop,
	/// Optional extra wall-clock yield so a live client can return to the
	/// frame loop before `stop` is exhausted (wasm must not freeze the tab).
	yield_at: Option<Instant>,
	abort: bool,
	nodes: u64,
	tt: &'a mut TranspositionTable,
	killers: &'a mut [[Option<SearchMove>; 2]; MAX_PLY],
	history: &'a mut HistoryTable,
	config: SearchConfig,
}

impl Ctx<'_> {
	fn yield_hit(&self) -> bool {
		self.yield_at.is_some_and(|t| Instant::now() >= t)
	}

	fn over_budget(&self) -> bool {
		if self.abort {
			return true;
		}
		if self.yield_hit() {
			return true;
		}
		match self.stop {
			Stop::Time(deadline) => Instant::now() >= deadline,
			Stop::Nodes(max) => self.nodes >= max,
		}
	}

	fn exhausted(&mut self) -> bool {
		self.nodes += 1;
		if self.abort {
			return true;
		}
		let hit = match self.stop {
			Stop::Time(deadline) => self.nodes % 64 == 0 && Instant::now() >= deadline,
			Stop::Nodes(max) => self.nodes >= max,
		};
		let yielded = !hit && self.nodes % 64 == 0 && self.yield_hit();
		if hit || yielded {
			self.abort = true;
		}
		self.abort
	}
}

pub fn search(
	state: &mut MinimaxState,
	game: &Game,
	rng: &mut impl Rng,
	limit: SearchLimit,
	yield_at: Option<Instant>,
) -> (Action, SearchStats) {
	let legal = legal_search_moves(game);
	let fallback = legal
		.first()
		.and_then(|m| m.to_action(game))
		.or_else(|| game.legal_actions().into_iter().next())
		.unwrap_or(Action::Pass);
	if legal.is_empty() {
		return (Action::Pass, SearchStats::default());
	}

	let stop = match limit {
		SearchLimit::Time(d) => Stop::Time(Instant::now() + d),
		SearchLimit::Work { nodes, .. } => Stop::Nodes(nodes),
	};
	let hash = search_hash(game);
	let resume = state.ponder_hash == hash && state.ponder_best.is_some();
	let mut ctx = Ctx {
		stop,
		yield_at,
		abort: false,
		nodes: if resume { state.ponder_nodes } else { 0 },
		tt: &mut state.tt,
		killers: &mut state.killers,
		history: &mut state.history,
		config: state.config,
	};

	let me = game.current_player();
	let mut best_move = match state.ponder_best {
		Some(mv) if resume => mv,
		_ => legal[rng.gen_range(0..legal.len())],
	};
	let mut completed_depth = if resume { state.ponder_depth } else { 0u8 };
	let mut completed_score = 0i32;
	let start_depth = completed_depth.saturating_add(1).max(1);

	for depth in start_depth..=16 {
		if ctx.over_budget() {
			break;
		}
		ctx.abort = false;
		let mut ordered = legal.clone();
		if ctx.config.move_ordering {
			order_root(&mut ctx, game, &mut ordered, Some(best_move));
		} else {
			for i in (1..ordered.len()).rev() {
				ordered.swap(i, rng.gen_range(0..=i));
			}
		}
		let mut alpha = -WIN;
		let beta = WIN;
		let mut best = -WIN - 1;
		let mut pick = best_move;
		let mut completed = true;
		for (i, &mv) in ordered.iter().enumerate() {
			if ctx.exhausted() {
				completed = false;
				break;
			}
			let Some((mut child, capture)) = child_pos(game, mv) else {
				continue;
			};
			let score = search_child(
				&mut child,
				me,
				depth.saturating_sub(1),
				alpha,
				beta,
				1,
				i,
				capture,
				&mut ctx,
			);
			if ctx.abort {
				completed = false;
				break;
			}
			if score > best {
				best = score;
				pick = mv;
			}
			if best > alpha {
				alpha = best;
			}
		}
		if completed && !ctx.abort {
			best_move = pick;
			completed_depth = depth;
			completed_score = best;
		} else {
			break;
		}
	}

	state.ponder_hash = hash;
	state.ponder_depth = completed_depth;
	state.ponder_best = Some(best_move);
	state.ponder_nodes = ctx.nodes;

	let action = best_move.to_action(game).unwrap_or(fallback);
	let stats = SearchStats {
		depth: completed_depth,
		nodes: ctx.nodes,
		score: completed_score,
		..SearchStats::default()
	};
	(action, stats)
}

fn child_pos(game: &Game, mv: SearchMove) -> Option<(Game, bool)> {
	let mut child = game.clone();
	let out = apply_move(&mut child, mv).ok()?;
	let tactical = game.pattern_hold().is_some()
		|| child.pattern_hold().is_some()
		|| !out.removals.is_empty()
		|| !out.flips.is_empty()
		|| out.draws > 0;
	Some((child, tactical))
}

fn order_root(ctx: &mut Ctx<'_>, game: &Game, moves: &mut [SearchMove], pv: Option<SearchMove>) {
	if !ctx.config.move_ordering {
		return;
	}
	order_moves(game, moves, pv, 0, ctx.killers, ctx.history, ctx.config);
}

fn negamax(
	game: &mut Game,
	depth: u8,
	mut alpha: i32,
	beta: i32,
	ply: usize,
	ctx: &mut Ctx<'_>,
) -> i32 {
	if ctx.exhausted() {
		return eval_now(game, ctx);
	}
	let me = game.current_player();
	if let Some(term) = terminal_score(game, me) {
		return term;
	}
	if ply >= MAX_PLY - 1 {
		return eval_now(game, ctx);
	}
	if depth == 0 {
		if ctx.config.quiescence {
			return quiesce(game, alpha, beta, 0, ply, ctx);
		}
		return eval_now(game, ctx);
	}

	let hash = search_hash(game);
	let mut tt_move = None;
	if ctx.config.transposition {
		if let Some(e) = ctx.tt.probe(hash) {
			if e.depth >= depth {
				let sc = e.score;
				match e.flag {
					x if x == Bound::Exact as u8 => {
						return sc;
					}
					x if x == Bound::Lower as u8 && sc >= beta => {
						return sc;
					}
					x if x == Bound::Upper as u8 && sc <= alpha => {
						return sc;
					}
					_ => {}
				}
			}
			tt_move = SearchMove::unpack(e.kind, e.a, e.b);
		}
	}

	let mut moves = legal_search_moves(game);
	if moves.is_empty() {
		return eval_now(game, ctx);
	}
	if ctx.config.move_ordering || tt_move.is_some() {
		order_moves(game, &mut moves, tt_move, ply, ctx.killers, ctx.history, ctx.config);
	}

	let mut best = -WIN;
	let mut best_mv = moves[0];
	let original_alpha = alpha;
	for (i, &mv) in moves.iter().enumerate() {
		if ctx.exhausted() {
			break;
		}
		let Some((mut child, capture)) = child_pos(game, mv) else {
			continue;
		};
		let score = search_child(
			&mut child,
			me,
			depth.saturating_sub(1),
			alpha,
			beta,
			ply + 1,
			i,
			capture,
			ctx,
		);
		if ctx.abort {
			break;
		}
		if score > best {
			best = score;
			best_mv = mv;
		}
		if best > alpha {
			alpha = best;
		}
		if alpha >= beta {
			if ctx.config.move_ordering {
				store_killer(ctx.killers, ply, mv);
				ctx.history.bump(mv, depth);
			}
			break;
		}
	}

	if !ctx.abort && ctx.config.transposition {
		let flag = if best <= original_alpha {
			Bound::Upper
		} else if best >= beta {
			Bound::Lower
		} else {
			Bound::Exact
		};
		ctx.tt.store(hash, depth, best, flag, Some(best_mv));
	}
	best
}

/// Search `child` from `mover`'s point of view, applying LMR / PVS according
/// to `ctx.config`. `child_depth` is the unreduced remaining depth.
fn search_child(
	child: &mut Game,
	mover: Player,
	child_depth: u8,
	alpha: i32,
	beta: i32,
	ply: usize,
	move_index: usize,
	capture: bool,
	ctx: &mut Ctx<'_>,
) -> i32 {
	if let Some(term) = terminal_score(child, mover) {
		return term;
	}

	let in_pv = move_index == 0;
	let mut depth = child_depth;
	// Skip the root ply by default: reducing late root moves burns the ID
	// budget on re-searches and dropped completed depth from 4 to 3 in the
	// ablation. `lmr_skip_root=off` opts back in.
	let reduce = ctx.config.lmr
		&& !in_pv
		&& !capture
		&& (!ctx.config.lmr_skip_root || ply > 1)
		&& child_depth >= ctx.config.lmr_min_depth
		&& move_index >= usize::from(ctx.config.lmr_move_skip);
	if reduce {
		depth = child_depth.saturating_sub(ctx.config.lmr_reduce.max(1));
		if move_index >= usize::from(ctx.config.lmr_late_move)
			&& child_depth >= ctx.config.lmr_late_depth
		{
			depth = child_depth.saturating_sub(ctx.config.lmr_late_reduce.max(1));
		}
	}

	// Game::apply handles terminal replies above. Every other Developed
	// action passes play to the opponent, including opening ADDs and RECOVER.
	let null_window = ctx.config.pvs && !in_pv;
	let search_alpha = if null_window { -alpha - 1 } else { -beta };
	let mut score = -negamax(child, depth, search_alpha, -alpha, ply, ctx);
	let reduced = depth < child_depth;
	if !ctx.abort && score > alpha && (reduced || (null_window && score < beta)) {
		score = -negamax(child, child_depth, -beta, -alpha, ply, ctx);
	}
	score
}

fn quiesce(
	game: &mut Game,
	mut alpha: i32,
	beta: i32,
	qply: u8,
	ply: usize,
	ctx: &mut Ctx<'_>,
) -> i32 {
	if ctx.exhausted() || ply >= MAX_PLY - 1 {
		return eval_now(game, ctx);
	}
	let me = game.current_player();
	if let Some(term) = terminal_score(game, me) {
		return term;
	}
	// A pending Hold forces one complete reply. No stand-pat cutoff,
	// capture cap, or target-square filter is valid for the defender.
	// Extend once at the horizon so the last searched claim gets a reply.
	let pending = game.pattern_hold().is_some();
	if qply > ctx.config.q_depth {
		return eval_now(game, ctx);
	}
	if !pending {
		let stand = eval_now(game, ctx);
		if qply == ctx.config.q_depth || stand >= beta {
			return stand;
		}
		alpha = alpha.max(stand);
	}

	let cap = if pending { usize::MAX } else { usize::from(ctx.config.q_capture_cap).max(1) };
	// Resolve lazily so cutoffs stop speculative applications. Only
	// accepted tactical children count against the work budget.
	let hints = PatternOrder::new(game);
	let mut moves = legal_search_moves(game);
	moves.retain(|&mv| hints.may_be_tactical(game, mv));
	moves.sort_by_cached_key(|&mv| -hints.score(game, mv));
	let children = moves.into_iter().filter_map(|mv| {
		let (child, tactical) = child_pos(game, mv)?;
		(tactical || child.status().is_over()).then_some(child)
	});
	for mut child in children.take(cap) {
		if ctx.exhausted() {
			break;
		}
		let score = if let Some(term) = terminal_score(&child, me) {
			term
		} else {
			-quiesce(&mut child, -beta, -alpha, qply + 1, ply + 1, ctx)
		};
		if ctx.abort {
			break;
		}
		if score > alpha {
			alpha = score;
		}
		if alpha >= beta {
			return alpha;
		}
	}
	alpha
}

fn eval_now(game: &Game, ctx: &Ctx<'_>) -> i32 {
	let history = game.position_history();
	let repeats = history.last().map_or(0, |&key| count_repeats(history, &[], key));
	evaluate_with(game, game.current_player(), repeats, ctx.config)
}

fn store_killer(killers: &mut [[Option<SearchMove>; 2]; MAX_PLY], ply: usize, mv: SearchMove) {
	if ply >= MAX_PLY {
		return;
	}
	if matches!(mv, SearchMove::Pass) {
		return;
	}
	if killers[ply][0] != Some(mv) {
		killers[ply][1] = killers[ply][0];
		killers[ply][0] = Some(mv);
	}
}

fn order_moves(
	game: &Game,
	moves: &mut [SearchMove],
	tt_move: Option<SearchMove>,
	ply: usize,
	killers: &[[Option<SearchMove>; 2]; MAX_PLY],
	history: &HistoryTable,
	config: SearchConfig,
) {
	if !config.move_ordering {
		if let Some(pv) = tt_move {
			if let Some(i) = moves.iter().position(|m| *m == pv) {
				moves.swap(0, i);
			}
		}
		return;
	}
	let hints = PatternOrder::new(game);
	moves.sort_by_cached_key(|mv| {
		let mut s = hints.score(game, *mv);
		if Some(*mv) == tt_move {
			s += config.order_tt_bonus;
		}
		if ply < MAX_PLY {
			if killers[ply][0] == Some(*mv) {
				s += config.order_killer_bonus;
			} else if killers[ply][1] == Some(*mv) {
				s += config.order_killer_bonus.saturating_sub(10_000);
			}
		}
		s += history.get(*mv);
		-s
	});
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::ai::pattern_tests::fixture;

	/// Exhaust all public actions, including every possible Hold reply.
	/// This reference has no move ordering, pruning or search move encoding.
	fn exhaustive(game: &Game, me: Player, depth: u8, config: SearchConfig) -> i32 {
		if depth == 0 || game.status().is_over() {
			let history = game.position_history();
			let repeats = history.iter().filter(|&&h| h == game.repetition_hash()).count();
			return evaluate_with(game, me, repeats as u16, config);
		}
		let scores = game.legal_actions().into_iter().map(|action| {
			let mut child = game.clone();
			child.apply(action).unwrap();
			exhaustive(&child, me, depth - 1, config)
		});
		if game.current_player() == me {
			scores.max().unwrap()
		} else {
			scores.min().unwrap()
		}
	}

	#[test]
	fn developed_alpha_beta_matches_exhaustive_replies() {
		// Same leaf weights and fixed horizon for both trees. The normal
		// quiescence extension is covered by the fixed-budget tactics tests.
		let cfg = SearchConfig { quiescence: false, ..SearchConfig::exactplay() };
		for game in [
			fixture(&[1, 3, 7], &[2, 6, 12]),
			fixture(&[0, 1, 3, 6, 9], &[2]),
			fixture(&[1, 3, 6, 9], &[12, 16, 18, 21]),
		] {
			let mut state = MinimaxState::with_config(cfg);
			let mut ctx = Ctx {
				stop: Stop::Nodes(u64::MAX),
				yield_at: None,
				abort: false,
				nodes: 0,
				tt: &mut state.tt,
				killers: &mut state.killers,
				history: &mut state.history,
				config: cfg,
			};
			for depth in 1..=3 {
				let expected = exhaustive(&game, game.current_player(), depth, cfg);
				let actual = negamax(&mut game.clone(), depth, -WIN, WIN, 0, &mut ctx);
				assert_eq!(actual, expected, "depth {depth}");
			}
		}
	}
}
