//! Reproducible, headless Developed match with a search draft and exactplay bots.
use apa_kan::ai::{Actor, SearchConfig, Searcher};
use apa_kan::ai::{SearchLimit, LIGHT_ITERS_PER_MOVE, LIGHT_NODES_PER_MOVE};
use apa_kan::bench_log::{self, GameLog};
use apa_kan::deck::{PickStrategy, SetupConfig};
use apa_kan::game::Game;
use apa_kan::game::RuleSet;
use rand::{rngs::StdRng, SeedableRng};

const LIMIT: SearchLimit =
	SearchLimit::Work { nodes: LIGHT_NODES_PER_MOVE, iters: LIGHT_ITERS_PER_MOVE };

fn main() -> Result<(), String> {
	let mut args = std::env::args().skip(1);
	let mut rules = RuleSet::default();
	let (mut seed, mut path) = (None, None);
	while let Some(arg) = args.next() {
		match arg.as_str() {
			"--seed" if seed.is_none() => {
				seed = Some(
					args.next().ok_or("missing seed")?.parse::<u64>().map_err(|_| "bad seed")?,
				)
			}
			"--games-log" if path.is_none() => {
				path = Some(std::path::PathBuf::from(args.next().ok_or("missing path")?))
			}
			"--permute-p2" => rules.mirror_palette = true,
			_ => {
				return Err(
					"usage: apa-kan-bench --seed N [--permute-p2] --games-log PATH.jsonl[.gz]"
						.into(),
				)
			}
		}
	}
	let path = path.ok_or("missing --games-log")?;
	let logs = [play(rules, seed.ok_or("missing --seed")?)?];
	let bytes = if bench_log::path_is_gzip(&path) {
		bench_log::encode_jsonl_gz(&logs)?
	} else {
		bench_log::encode_jsonl(&logs)?.into_bytes()
	};
	std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn play(rules: RuleSet, seed: u64) -> Result<GameLog, String> {
	let setup = SetupConfig {
		starter_seeds: Some(serde_json::from_str(&std::env::var("PAIR").unwrap()).unwrap()),
		pick: PickStrategy::Search,
		limit: LIMIT,
		p1_search: SearchConfig::exactplay(),
		p2_search: SearchConfig::exactplay(),
		..SetupConfig::default()
	};
	let mut game = Game::new_with_setup(rules, seed, setup);
	let mut log =
		GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &game);
	log.budget_nodes = Some(LIGHT_NODES_PER_MOVE);
	log.budget_iters = Some(LIGHT_ITERS_PER_MOVE);
	log.p1_search = SearchConfig::exactplay().label();
	log.p2_search = log.p1_search.clone();
	let mut searchers = [(); 2].map(|_| Searcher::with_config(SearchConfig::exactplay()));
	let mut rng = StdRng::seed_from_u64(log.search_rng_seed);
	while !game.status().is_over() {
		if log.actions.len() >= rules.turn_limit as usize {
			return Err("turn limit not enforced".into());
		}
		eprintln!("{:?}", game.legal_actions());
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
			a.search_truncated = stats.nodes >= LIGHT_NODES_PER_MOVE;
		}
	}
	log.finish(&game, None);
	bench_log::assert_same_terminal(&game, &bench_log::replay(&log)?)?;
	Ok(log)
}
