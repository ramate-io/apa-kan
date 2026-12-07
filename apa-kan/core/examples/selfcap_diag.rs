//! Classify self-captures in existing H2H JSONL logs (read-only replay).
//!
//! For each logged self-capture, replay the position and sort the move as
//! forced (no clean non-Pass alternative), collateral (also captures an
//! opponent tile), or preferred (pure self-capture with a clean alternative).
//!
//! ```text
//! cargo run --release --no-default-features -p apa-kan-core --example selfcap_diag -- \
//!   [--search-nodes 4000] \
//!   d apa-kan/game/benchmark_results/team_spawn/h2h_cc_all_mm.jsonl.gz \
//!   f1 apa-kan/game/benchmark_results/capture_routing/h2h_cf1_mm.jsonl.gz
//! ```
use apa_kan_core::ai::{evaluate_with, Actor, SearchConfig, SearchLimit, Searcher};
use apa_kan_core::bench_log::decode_jsonl_gz;
use apa_kan_core::game::{Action, CaptureDest, Game, Player};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Default, Clone)]
struct Tallies {
	self_actions: u64,
	forced: u64,
	collateral: u64,
	preferred: u64,
	preferred_leaf_likes: u64, // static eval of chosen >= best clean
	preferred_leaf_dislikes: u64,
	// preferred split by dest and kind
	pref_kind: BTreeMap<&'static str, u64>,
	pref_dest: BTreeMap<String, u64>,
	pref_eval_deltas: Vec<i32>,
	forced_kind: BTreeMap<&'static str, u64>,
	collat_kind: BTreeMap<&'static str, u64>,
}

struct Sample {
	cell: String,
	seed: u64,
	ply: usize,
	turn: u32,
	player: Player,
	kind: String,
	dest: String,
	n_self: usize,
	n_opp: usize,
	class: String,
	legal: usize,
	clean_nonpass: usize,
	ev_chosen: i32,
	ev_best_clean: Option<i32>,
	ev_delta: Option<i32>,
	best_clean: Option<String>,
	budget_before: usize,
	bench_before: usize,
	search_chosen: Option<i32>,
	search_clean: Option<i32>,
}

fn kind_name(a: &Action) -> &'static str {
	match a {
		Action::Add { .. } => "ADD",
		Action::Move { .. } => "MOVE",
		Action::Swap { .. } => "SWAP",
		Action::Claim { .. } => "CLAIM",
		Action::Recover => "RECOVER",
		Action::Pass => "PASS",
		_ => "OTHER",
	}
}

fn dest_name(d: CaptureDest) -> String {
	format!("{d:?}")
}

fn self_opp_counts(player: Player, out: &apa_kan_core::game::ActionOutcome) -> (usize, usize) {
	let mut sc = 0;
	let mut oc = 0;
	for r in &out.removals {
		if r.tile.owner == player {
			sc += 1;
		} else {
			oc += 1;
		}
	}
	(sc, oc)
}

fn classify_cell(
	name: &str,
	path: &PathBuf,
	samples: &mut Vec<Sample>,
	want_pref: usize,
) -> Result<Tallies, String> {
	let bytes = fs::read(path).map_err(|e| format!("{path:?}: {e}"))?;
	let games = decode_jsonl_gz(&bytes)?;
	let cfg = SearchConfig::exactplay();
	let mut t = Tallies::default();
	let mut got_pref = 0usize;
	for log in &games {
		let mut game = apa_kan_core::bench_log::start_from_log(log)?;
		for (ply, act) in log.actions.iter().enumerate() {
			let action =
				act.to_action().map_err(|e| format!("seed {} ply {ply}: {e}", log.seed))?;
			let player = game.current_player();
			let legal = game.legal_actions();
			// Inspect each legal move's captures from this position.
			let mut clean_nonpass: Vec<(Action, Game, i32, usize, usize)> = Vec::new();
			let mut any_clean_nonpass = false;
			for mv in &legal {
				let mut child = game.clone();
				let Ok(out) = child.apply(*mv) else {
					continue;
				};
				let (sc, oc) = self_opp_counts(player, &out);
				if sc == 0 && !matches!(mv, Action::Pass) {
					any_clean_nonpass = true;
					let ev = evaluate_with(&child, player, 0, cfg);
					clean_nonpass.push((*mv, child, ev, sc, oc));
				}
			}
			// Apply the recorded action last (from the original position).
			let mut after = game.clone();
			let outcome = after
				.apply(action)
				.map_err(|e| format!("seed {} ply {ply} apply recorded: {e}", log.seed))?;
			let (n_self, n_opp) = self_opp_counts(player, &outcome);
			if n_self > 0 {
				t.self_actions += 1;
				let ev_chosen = evaluate_with(&after, player, 0, cfg);
				let best_clean = clean_nonpass.iter().max_by_key(|x| x.2);
				let ev_best = best_clean.map(|x| x.2);
				let ev_delta = ev_best.map(|b| ev_chosen - b);
				let dest = outcome
					.removals
					.iter()
					.find(|r| r.tile.owner == player)
					.map(|r| dest_name(r.dest))
					.unwrap_or_else(|| "?".into());
				let class = if !any_clean_nonpass {
					t.forced += 1;
					*t.forced_kind.entry(kind_name(&action)).or_default() += 1;
					"forced"
				} else if n_opp > 0 {
					t.collateral += 1;
					*t.collat_kind.entry(kind_name(&action)).or_default() += 1;
					"collateral"
				} else {
					t.preferred += 1;
					*t.pref_kind.entry(kind_name(&action)).or_default() += 1;
					*t.pref_dest.entry(dest.clone()).or_default() += 1;
					if let Some(d) = ev_delta {
						t.pref_eval_deltas.push(d);
						if d >= 0 {
							t.preferred_leaf_likes += 1;
						} else {
							t.preferred_leaf_dislikes += 1;
						}
					}
					"preferred"
				};
				// First few preferred in the cell, plus a later spread.
				let mid = t.preferred == 8 || t.preferred == 25 || t.preferred == 50;
				if class == "preferred" && (got_pref < want_pref || mid) && got_pref < want_pref + 4
				{
					samples.push(Sample {
						cell: name.to_string(),
						seed: log.seed,
						ply,
						turn: act.turn,
						player,
						kind: kind_name(&action).to_string(),
						dest,
						n_self,
						n_opp,
						class: class.to_string(),
						legal: legal.len(),
						clean_nonpass: clean_nonpass.len(),
						ev_chosen,
						ev_best_clean: ev_best,
						ev_delta,
						best_clean: best_clean.map(|x| format!("{:?} ev={}", x.0, x.2)),
						budget_before: game.budget(player),
						bench_before: game.bench(player).len(),
						search_chosen: None,
						search_clean: None,
					});
					got_pref += 1;
				}
				let _ = class;
			}
			game = after;
		}
	}
	Ok(t)
}

fn search_after(game: &Game, nodes: u64) -> i32 {
	let mut searcher = Searcher::with_config(SearchConfig::exactplay());
	let mut rng = StdRng::seed_from_u64(1);
	let _ = searcher.choose_with(game, Actor::Minimax, &mut rng, SearchLimit::work(nodes, 0));
	// stats.score is from the side to move at `game`.
	searcher.stats().score
}

fn main() {
	let args: Vec<String> = env::args().collect();
	// Optional: --search-nodes N (default 0 = skip). Keep small so we don't steal cf2.
	let mut search_nodes: u64 = 0;
	let mut i = 1;
	let mut pairs: Vec<(String, PathBuf)> = Vec::new();
	while i < args.len() {
		if args[i] == "--search-nodes" {
			search_nodes = args[i + 1].parse().expect("nodes");
			i += 2;
			continue;
		}
		if i + 1 < args.len() {
			pairs.push((args[i].clone(), PathBuf::from(&args[i + 1])));
			i += 2;
		} else {
			eprintln!("usage: selfcap_diag [--search-nodes N] NAME PATH [NAME PATH ...]");
			std::process::exit(2);
		}
	}
	let mut samples = Vec::new();
	for (name, path) in &pairs {
		eprintln!("classifying {name} from {} ...", path.display());
		match classify_cell(name, path, &mut samples, 3) {
			Ok(t) => {
				let n = t.self_actions.max(1);
				println!("## {name}");
				println!(
                    "self-capture actions {sa}  forced {f} ({fp:.1}%)  collateral {c} ({cp:.1}%)  preferred {p} ({pp:.1}%)",
                    sa = t.self_actions,
                    f = t.forced,
                    fp = 100.0 * t.forced as f64 / n as f64,
                    c = t.collateral,
                    cp = 100.0 * t.collateral as f64 / n as f64,
                    p = t.preferred,
                    pp = 100.0 * t.preferred as f64 / n as f64
                );
				println!("  forced by kind {:?}", t.forced_kind);
				println!("  collateral by kind {:?}", t.collat_kind);
				println!("  preferred by kind {:?} dest {:?}", t.pref_kind, t.pref_dest);
				println!(
					"  preferred leaf: likes {}  dislikes {}  (eval_chosen - eval_best_clean)",
					t.preferred_leaf_likes, t.preferred_leaf_dislikes
				);
				if !t.pref_eval_deltas.is_empty() {
					let mut ds = t.pref_eval_deltas.clone();
					ds.sort_unstable();
					let med = ds[ds.len() / 2];
					let mean = ds.iter().sum::<i32>() as f64 / ds.len() as f64;
					println!(
						"  preferred eval delta n={} mean={mean:.1} med={med} min={} max={}",
						ds.len(),
						ds[0],
						ds[ds.len() - 1]
					);
				}
				println!();
			}
			Err(e) => {
				eprintln!("ERROR {name}: {e}");
				std::process::exit(1);
			}
		}
	}
	if search_nodes > 0 {
		eprintln!("running {search_nodes}-node searches on {} samples ...", samples.len());
		for s in &mut samples {
			// Rebuild the position: a bit wasteful but samples are few.
			let path = pairs.iter().find(|(n, _)| n == &s.cell).unwrap().1.clone();
			let bytes = fs::read(&path).unwrap();
			let games = decode_jsonl_gz(&bytes).unwrap();
			let log = games.iter().find(|g| g.seed == s.seed).expect("seed");
			let mut game = apa_kan_core::bench_log::start_from_log(log).unwrap();
			for (ply, act) in log.actions.iter().enumerate() {
				if ply == s.ply {
					break;
				}
				let a = act.to_action().unwrap();
				game.apply(a).unwrap();
			}
			let recorded = log.actions[s.ply].to_action().unwrap();
			let mut after_ch = game.clone();
			after_ch.apply(recorded).unwrap();
			// Best clean from earlier classification: recompute.
			let player = game.current_player();
			let cfg = SearchConfig::exactplay();
			let mut best: Option<(Action, Game, i32)> = None;
			for mv in game.legal_actions() {
				if matches!(mv, Action::Pass) {
					continue;
				}
				let mut child = game.clone();
				let Ok(out) = child.apply(mv) else { continue };
				let (sc, _) = self_opp_counts(player, &out);
				if sc == 0 {
					let ev = evaluate_with(&child, player, 0, cfg);
					if best.as_ref().is_none_or(|b| ev > b.2) {
						best = Some((mv, child, ev));
					}
				}
			}
			// Search scores are from the side to move after the action.
			// Convert to mover's perspective.
			let sc_ch = search_after(&after_ch, search_nodes);
			let mover_ch = if after_ch.current_player() == player { sc_ch } else { -sc_ch };
			s.search_chosen = Some(mover_ch);
			if let Some((_, ref after_cl, _)) = best {
				let sc_cl = search_after(after_cl, search_nodes);
				let mover_cl = if after_cl.current_player() == player { sc_cl } else { -sc_cl };
				s.search_clean = Some(mover_cl);
			}
		}
	}
	println!("## samples");
	for s in &samples {
		println!(
            "{cell} seed={seed} ply={ply} turn={turn} {player:?} {kind} dest={dest} self={ns} opp={no} {class} legal={legal} clean={clean} ev_chosen={ev} ev_clean={evc:?} d={d:?} budget={b} bench={bn} search_chosen={sch:?} search_clean={scl:?} best={best}",
            cell = s.cell,
            seed = s.seed,
            ply = s.ply,
            turn = s.turn,
            player = s.player,
            kind = s.kind,
            dest = s.dest,
            ns = s.n_self,
            no = s.n_opp,
            class = s.class,
            legal = s.legal,
            clean = s.clean_nonpass,
            ev = s.ev_chosen,
            evc = s.ev_best_clean,
            d = s.ev_delta,
            b = s.budget_before,
            bn = s.bench_before,
            sch = s.search_chosen,
            scl = s.search_clean,
            best = s.best_clean.clone().unwrap_or_default(),
        );
	}
}
