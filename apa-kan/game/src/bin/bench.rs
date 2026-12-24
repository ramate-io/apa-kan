//! Frozen one-pairing Pattern Maker benchmark. Analysis runs only in replay.
use apa_kan::ai::{Actor, SearchConfig, Searcher};
use apa_kan::bench_log::{self, GameLog};
use apa_kan::game::RuleSet;
use apa_kan::h2h::{self, Batch, LIMIT};
use rand::{rngs::StdRng, SeedableRng};
use std::sync::Mutex;

fn main() {
	if let Err(e) = run() {
		eprintln!("{e}\nusage: apa-kan-bench {} [--jobs N] --games-log PATH.jsonl[.gz]\nExactplay minimax, mixed same-deck search draft, SUM zags, {}, no depth probe",h2h::OPTIONS,LIMIT.label());
		std::process::exit(1);
	}
}

fn run() -> Result<(), String> {
	let batch = Batch::parse(std::env::args().skip(1), false)?;
	let logs = run_parallel(batch.jobs, batch.seeds().collect(), |seed| play(batch.rules, seed))
		.into_iter()
		.collect::<Result<Vec<_>, _>>()?;
	let bytes = if bench_log::path_is_gzip(&batch.log) {
		bench_log::encode_jsonl_gz(&logs)?
	} else {
		bench_log::encode_jsonl(&logs)?.into_bytes()
	};
	std::fs::write(&batch.log, bytes).map_err(|e| format!("{}: {e}", batch.log.display()))
}

fn play(rules: RuleSet, seed: u64) -> Result<GameLog, String> {
	let mut game = h2h::deal(rules, seed)?;
	let mut log = h2h::begin(&game);
	let mut searchers = [(); 2].map(|_| Searcher::with_config(SearchConfig::exactplay()));
	let mut rng = StdRng::seed_from_u64(log.search_rng_seed);
	while !game.status().is_over() {
		if log.actions.len() >= rules.turn_limit as usize {
			return Err("turn limit not enforced".into());
		}
		let searcher = &mut searchers[game.current_player().index()];
		let action = searcher.choose_with(&game, Actor::Minimax, &mut rng, LIMIT);
		let piece = bench_log::piece_for_action(&game, action);
		let partner = bench_log::partner_for_action(&game, action);
		let stats = searcher.stats();
		let outcome = game.apply(action).map_err(|e| format!("seed {seed}: {action:?}: {e}"))?;
		for observer in &mut searchers {
			observer.advance(&game);
		}
		log.push_action_with_search_partner(action, piece, partner, &outcome, &game, stats);
		if let Some(a) = log.actions.last_mut() {
			a.search_truncated = LIMIT.nodes().is_some_and(|n| stats.nodes >= n);
		}
	}
	log.finish(&game, None);
	Ok(log)
}
fn run_parallel<T, R, F>(jobs: usize, items: Vec<T>, f: F) -> Vec<R>
where
	T: Send,
	R: Send,
	F: Fn(T) -> R + Sync,
{
	let n = items.len();
	if n == 0 {
		return Vec::new();
	}
	let jobs = jobs.max(1).min(n);
	if jobs == 1 {
		return items.into_iter().map(f).collect();
	}
	let queue = Mutex::new(items.into_iter().enumerate().collect::<Vec<(usize, T)>>());
	let slots: Vec<Mutex<Option<R>>> = (0..n).map(|_| Mutex::new(None)).collect();
	std::thread::scope(|scope| {
		for _ in 0..jobs {
			scope.spawn(|| loop {
				let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop();
				let Some((i, item)) = next else {
					break;
				};
				let r = f(item);
				*slots[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
			});
		}
	});
	slots
		.into_iter()
		.map(|slot| {
			slot.into_inner().unwrap_or_else(|e| e.into_inner()).unwrap_or_else(|| {
				eprintln!("parallel job produced no result");
				std::process::exit(1);
			})
		})
		.collect()
}
