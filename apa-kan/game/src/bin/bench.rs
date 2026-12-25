//! #210 research only. All four cells consume the same immutable production draft.
use apa_kan::ai::{
	Actor, SearchConfig, SearchLimit, SearchStats, Searcher, LIGHT_ITERS_PER_MOVE,
	LIGHT_NODES_PER_MOVE,
};
use apa_kan::bench_log::{self, GameLog, SetupLog};
use apa_kan::deck::{PickStrategy, SetupConfig};
use apa_kan::game::{
	study::{Cell, Decision},
	EndReason, Game, GameStatus, RuleSet,
};
use rand::{rngs::StdRng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::{error::Error, fs};

const LIMIT: SearchLimit =
	SearchLimit::Work { nodes: LIGHT_NODES_PER_MOVE, iters: LIGHT_ITERS_PER_MOVE };
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
	cell: Cell,
	palette: String,
	log: GameLog,
	telemetry: Vec<Decision>,
	lock: Option<Decision>,
}

fn main() -> Result<()> {
	let args: Vec<_> = std::env::args().skip(1).collect();
	let [cmd, seed, palette, more @ ..] = args.as_slice() else {
		return Err("command seed palette [draft cell [record]]".into());
	};
	let seed = seed.parse::<u64>()?;
	let mut rules = RuleSet::default();
	rules.mirror_palette = match palette.as_str() {
		"standard" => false,
		"permuted" => true,
		_ => return Err("bad palette".into()),
	};
	let setup = SetupConfig {
		pick: PickStrategy::Search,
		limit: LIMIT,
		p1_search: SearchConfig::exactplay(),
		p2_search: SearchConfig::exactplay(),
		..SetupConfig::default()
	};
	if cmd == "draft" && more.is_empty() {
		let game = Game::new_with_setup(rules, seed, setup);
		let draft = SetupLog::from_game(&game).ok_or("missing draft")?;
		draft.to_validated_record(&rules)?;
		println!("{}", serde_json::to_string(&draft)?);
		return Ok(());
	}
	let [path, name, tail @ ..] = more else {
		return Err("missing draft and cell".into());
	};
	let cell = match name.as_str() {
		"C" => Cell::C,
		"D" => Cell::D,
		"E" => Cell::E,
		"F" => Cell::F,
		_ => return Err("unknown cell".into()),
	};
	let draft: SetupLog = serde_json::from_slice(&fs::read(path)?)?;
	let picks = draft.to_validated_record(&rules)?;
	if picks.deck_seed != setup.deck_seed(seed) || picks.strategy != PickStrategy::Search {
		return Err("wrong draft identity".into());
	}
	let mut game = Game::from_setup_record(rules, seed, picks);
	game.study_cell(cell);
	let raw = match (cmd.as_str(), tail) {
		("play", []) => None,
		("replay", [record]) => Some(fs::read_to_string(record)?),
		_ => return Err("invalid operation".into()),
	};
	let input: Option<Record> = raw.as_deref().map(serde_json::from_str).transpose()?;
	let result = run(game, cell, palette, input.as_ref())?;
	let out = serde_json::to_string(&result)?;
	if let Some(expected) = raw {
		// Compare both JSON documents the same way, avoiding an extra float conversion.
		if serde_json::from_str::<serde_json::Value>(&expected)?
			!= serde_json::from_str::<serde_json::Value>(&out)?
		{
			let i = expected.bytes().zip(out.bytes()).take_while(|(a, b)| a == b).count();
			return Err(format!("replay diverged at byte {i}").into());
		}
	}
	println!("{out}");
	Ok(())
}

fn run(mut game: Game, cell: Cell, palette: &str, input: Option<&Record>) -> Result<Record> {
	let mut log =
		GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &game);
	log.budget_nodes = Some(LIGHT_NODES_PER_MOVE);
	log.budget_iters = Some(LIGHT_ITERS_PER_MOVE);
	log.p1_search = SearchConfig::exactplay().label();
	log.p2_search = log.p1_search.clone();
	if let Some(r) = input {
		if r.cell != cell
			|| r.palette != palette
			|| r.log.seed != log.seed
			|| r.log.setup != log.setup
			|| r.log.opening != log.opening
		{
			return Err("wrong replay identity or setup".into());
		}
	}
	let mut searchers = [(); 2].map(|_| Searcher::with_config(SearchConfig::exactplay()));
	let mut rng = StdRng::seed_from_u64(log.search_rng_seed);
	let mut telemetry = Vec::new();
	while !game.status().is_over() {
		let i = log.actions.len();
		if i >= game.rules().turn_limit as usize {
			return Err("turn limit not enforced".into());
		}
		let (action, stats) = if let Some(r) = input {
			let a = r.log.actions.get(i).ok_or("truncated recording")?;
			// Minimax counters are recorded observations. Replay validates actions and all derived state without searching.
			if a.search_nodes > LIGHT_NODES_PER_MOVE || a.search_iters != 0 {
				return Err("out of budget".into());
			}
			(
				a.to_action()?,
				SearchStats {
					nodes: a.search_nodes,
					depth: a.mm_depth,
					root_legal: a.root_legal,
					..Default::default()
				},
			)
		} else {
			let searcher = &mut searchers[game.current_player().index()];
			let a = searcher.choose_with(&game, Actor::Minimax, &mut rng, LIMIT);
			(a, searcher.stats())
		};
		if !game.legal_actions().contains(&action) {
			return Err(format!("illegal action {action:?} at {i}").into());
		}
		let decision = game.study_decision(Some(action))?;
		let piece = bench_log::piece_for_action(&game, action);
		let partner = bench_log::partner_for_action(&game, action);
		let outcome = game.apply(action)?;
		decision.verify_removals(cell, &outcome)?;
		telemetry.push(decision);
		if input.is_none() {
			for observer in &mut searchers {
				observer.advance(&game)
			}
		}
		log.push_action_with_search_partner(action, piece, partner, &outcome, &game, stats);
		log.actions.last_mut().unwrap().search_truncated = stats.nodes >= LIGHT_NODES_PER_MOVE;
	}
	log.finish(&game, None);
	let lock = if matches!(game.status(), GameStatus::Won { reason: EndReason::LockedOut, .. }) {
		Some(game.study_decision(None)?)
	} else {
		None
	};
	Ok(Record { cell, palette: palette.into(), log, telemetry, lock })
}
