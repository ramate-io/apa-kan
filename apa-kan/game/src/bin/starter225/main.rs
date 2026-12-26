//! #225–226 research only. All four cells consume the same immutable production draft.
use apa_kan::ai::{
	Actor, SearchConfig, SearchLimit, SearchStats, Searcher, LIGHT_ITERS_PER_MOVE,
	LIGHT_NODES_PER_MOVE,
};
use apa_kan::bench_log::{self, GameLog, SetupLog};
use apa_kan::deck::{PickStrategy, SetupConfig};
use apa_kan::game::{study::Cell, Game, RuleSet};
use rand::{rngs::StdRng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::{error::Error, fs};

const LIMIT: SearchLimit =
	SearchLimit::Work { nodes: LIGHT_NODES_PER_MOVE, iters: LIGHT_ITERS_PER_MOVE };
type Result<T> = std::result::Result<T, Box<dyn Error>>;

mod setup;
use setup::Spec;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
	spec: Spec,
	cell: Cell,
	log: GameLog,
}
fn main() -> Result<()> {
	let args: Vec<_> = std::env::args().skip(1).collect();
	let [cmd, spec, tail @ ..] = args.as_slice() else {
		return Err("command and spec required".into());
	};
	let spec: Spec = serde_json::from_str(spec)?;
	let rules = RuleSet::default();
	if cmd == "draft" && tail.is_empty() {
		let (picked, effort) = apa_kan::deck::study_pick(&rules, &spec.config(), || {
			spec.decks(&rules).expect("pre-registered deck")
		});
		assert_eq!(effort.pools, [spec.size, spec.size, spec.size - 7, spec.size - 7]);
		eprintln!("{}", serde_json::to_string(&effort)?);
		let draft = SetupLog::from_record(&picked);
		spec.check(&draft, &rules, false)?;
		println!("{}", serde_json::to_string(&draft)?);
		return Ok(());
	}
	let [path, tail @ ..] = tail else { return Err("missing draft".into()) };
	let draft: SetupLog = serde_json::from_slice(&fs::read(path)?)?;
	if cmd == "static" {
		let d = spec.check(&draft, &rules, true)?;
		println!("{}", serde_json::to_string(&SetupLog::from_record(&d))?);
		return Ok(());
	}
	let [name, tail @ ..] = tail else { return Err("missing treatment".into()) };
	let cell: Cell = serde_json::from_value(name.clone().into())?;
	if cell != Cell::C && (spec.size != 27 || spec.profile != "natural") {
		return Err("treatment outside control cohort".into());
	}
	let mut game = Game::from_setup_record(rules, spec.play, spec.check(&draft, &rules, false)?);
	game.study(cell);
	let raw = match (cmd.as_str(), tail) {
		("play", []) => None,
		("replay" | "audit" | "legal", [record]) => Some(fs::read_to_string(record)?),
		_ => return Err("invalid operation".into()),
	};
	let input: Option<Record> = raw.as_deref().map(serde_json::from_str).transpose()?;
	let out = serde_json::to_string(&run(game, cell, spec, input.as_ref(), cmd)?)?;
	if let Some(expected) = raw {
		if expected.trim_end() != out {
			return Err("strict replay mismatch".into());
		}
	}
	if cmd != "audit" && cmd != "legal" {
		println!("{out}");
	}
	Ok(())
}
fn run(
	mut game: Game,
	cell: Cell,
	spec: Spec,
	input: Option<&Record>,
	cmd: &str,
) -> Result<Record> {
	let mut log =
		GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", &game);
	log.budget_nodes = Some(LIGHT_NODES_PER_MOVE);
	log.budget_iters = Some(LIGHT_ITERS_PER_MOVE);
	log.p1_search = SearchConfig::exactplay().label();
	log.p2_search = log.p1_search.clone();
	if let Some(r) = input {
		if r.cell != cell
			|| r.spec != spec
			|| r.log.seed != log.seed
			|| r.log.setup != log.setup
			|| r.log.opening != log.opening
		{
			return Err("wrong replay identity or setup".into());
		}
	}
	let mut searchers = [(); 2].map(|_| Searcher::with_config(SearchConfig::exactplay()));
	let mut rng = StdRng::seed_from_u64(log.search_rng_seed);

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
		if cmd == "legal" {
			println!("{:?}", game.legal_actions());
		}
		if cmd == "audit" {
			println!("{}", game.audit(action)?);
		}
		let piece = bench_log::piece_for_action(&game, action);
		let partner = bench_log::partner_for_action(&game, action);
		let outcome = game.apply(action)?;

		if input.is_none() {
			for observer in &mut searchers {
				observer.advance(&game)
			}
		}
		log.push_action_with_search_partner(action, piece, partner, &outcome, &game, stats);
		log.actions.last_mut().unwrap().search_truncated = stats.nodes >= LIGHT_NODES_PER_MOVE;
	}
	log.finish(&game, None);

	Ok(Record { cell, spec, log })
}
