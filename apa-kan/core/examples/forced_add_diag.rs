//! Replay capture / capture-forced-add H2H logs and report bind rate,
//! quiet stretches, center occupancy, ADD dest rings, and repetition.
//!
//! ```text
//! cargo run --release --no-default-features -p apa-kan-core --example forced_add_diag -- \
//!   capture apa-kan/game/benchmark_results/capture_forced_add/h2h_capture_mm.jsonl.gz \
//!   forced  apa-kan/game/benchmark_results/capture_forced_add/h2h_forced_add_mm.jsonl.gz
//! ```
use apa_kan_core::ai::visible_hash;
use apa_kan_core::bench_log::decode_jsonl_gz;
use apa_kan_core::game::{Action, Game};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Default)]
struct Cell {
	n: u64,
	p1: u64,
	draw: u64,
	p2: u64,
	turns: Vec<u32>,
	ends: HashMap<String, u64>,
	opp_caps: Vec<u64>,
	self_caps: Vec<u64>,
	claims: Vec<u64>,
	recovers: Vec<u64>,
	adds: Vec<u64>,
	moves: Vec<u64>,
	swaps: Vec<u64>,
	quiet: Vec<u32>,
	bind_plies: u64,
	would_bind_plies: u64,
	total_plies: u64,
	bound_self_cap: u64,
	bound_opp_cap: u64,
	bound_clean: u64,
	center_occ_plies: u64,
	control_tiles: u64,
	board_tiles: u64,
	add_spawn: u64,
	add_inner: u64,
	add_outer: u64,
	bound_add_spawn: u64,
	bound_add_inner: u64,
	bound_add_outer: u64,
	diamond_free: [u64; 5],
	bind_run_max: Vec<u32>,
	max_rep: Vec<u32>,
	rep_ge3: u64,
}

fn median(xs: &mut [u32]) -> f64 {
	if xs.is_empty() {
		return 0.0;
	}
	xs.sort_unstable();
	let n = xs.len();
	if n % 2 == 1 {
		xs[n / 2] as f64
	} else {
		(xs[n / 2 - 1] as f64 + xs[n / 2] as f64) / 2.0
	}
}

fn mean_u32(xs: &[u32]) -> f64 {
	if xs.is_empty() {
		0.0
	} else {
		xs.iter().map(|&x| x as f64).sum::<f64>() / xs.len() as f64
	}
}

fn mean_u64(xs: &[u64]) -> f64 {
	if xs.is_empty() {
		0.0
	} else {
		xs.iter().map(|&x| x as f64).sum::<f64>() / xs.len() as f64
	}
}

fn ring_of(game: &Game, node: u8) -> &'static str {
	if node == game.board().center() {
		"center"
	} else if game.board().inner_ring().contains(&node) {
		"inner"
	} else if game.board().spawns().contains(&node) {
		"spawn"
	} else {
		"outer"
	}
}

fn analyze(path: &PathBuf) -> Result<Cell, String> {
	let bytes = fs::read(path).map_err(|e| format!("{path:?}: {e}"))?;
	let games = decode_jsonl_gz(&bytes)?;
	let mut c = Cell::default();
	c.n = games.len() as u64;
	for log in &games {
		match log.end.status.as_str() {
			"won" if log.end.winner == Some(1) => c.p1 += 1,
			"won" if log.end.winner == Some(2) => c.p2 += 1,
			_ => c.draw += 1,
		}
		*c.ends.entry(log.end.reason.clone().unwrap_or_else(|| "?".into())).or_default() += 1;
		c.turns.push(log.turns);
		let mut game = apa_kan_core::bench_log::start_from_log(log)?;
		let center = game.board().center();
		let inner: Vec<u8> = game.board().inner_ring().to_vec();
		let mut opp = 0u64;
		let mut slf = 0u64;
		let mut claims = 0u64;
		let mut rec = 0u64;
		let mut adds = 0u64;
		let mut moves = 0u64;
		let mut swaps = 0u64;
		let mut quiet_run = 0u32;
		let mut quiet_max = 0u32;
		let mut hashes: HashMap<u64, u32> = HashMap::new();
		let mut bind_run = 0u32;
		let mut bind_run_max = 0u32;
		for act in &log.actions {
			c.total_plies += 1;
			let action = act.to_action()?;
			let would = !game.legal_adds().is_empty();
			if would {
				c.would_bind_plies += 1;
			}
			let binds = game.forced_add_binds();
			if binds {
				c.bind_plies += 1;
				bind_run += 1;
				bind_run_max = bind_run_max.max(bind_run);
			} else {
				bind_run = 0;
			}
			let stm = game.current_player();
			let free = game.add_spawns(stm).iter().filter(|&&n| game.tile_at(n).is_none()).count();
			c.diamond_free[free.min(4)] += 1;
			if game.tile_at(center).is_some() {
				c.center_occ_plies += 1;
			}
			for (node, _) in game.tiles() {
				c.board_tiles += 1;
				if node == center || inner.contains(&node) {
					c.control_tiles += 1;
				}
			}
			*hashes.entry(visible_hash(&game)).or_default() += 1;
			let outcome =
				game.apply(action).map_err(|e| format!("seed {} apply: {e}", log.seed))?;
			let n_opp = outcome.removals.iter().filter(|r| r.tile.owner != outcome.player).count();
			let n_self = outcome.removals.iter().filter(|r| r.tile.owner == outcome.player).count();
			opp += n_opp as u64;
			slf += n_self as u64;
			let is_claim = matches!(action, Action::Claim { .. });
			if is_claim {
				claims += 1;
			}
			match action {
				Action::Add { node, .. } => {
					adds += 1;
					let ring = ring_of(&game, node);
					match ring {
						"spawn" => c.add_spawn += 1,
						"inner" => c.add_inner += 1,
						_ => c.add_outer += 1,
					}
					if would {
						match ring {
							"spawn" => c.bound_add_spawn += 1,
							"inner" => c.bound_add_inner += 1,
							_ => c.bound_add_outer += 1,
						}
						if n_opp > 0 {
							c.bound_opp_cap += 1;
						} else if n_self > 0 {
							c.bound_self_cap += 1;
						} else {
							c.bound_clean += 1;
						}
					}
				}
				Action::Move { .. } => moves += 1,
				Action::Swap { .. } => swaps += 1,
				Action::Recover => rec += 1,
				_ => {}
			}
			if n_opp + n_self == 0 && !is_claim {
				quiet_run += 1;
				quiet_max = quiet_max.max(quiet_run);
			} else {
				quiet_run = 0;
			}
		}
		c.opp_caps.push(opp);
		c.self_caps.push(slf);
		c.claims.push(claims);
		c.recovers.push(rec);
		c.adds.push(adds);
		c.moves.push(moves);
		c.swaps.push(swaps);
		c.quiet.push(quiet_max);
		c.bind_run_max.push(bind_run_max);
		let max_h = hashes.values().copied().max().unwrap_or(0);
		c.max_rep.push(max_h);
		if max_h >= 3 {
			c.rep_ge3 += 1;
		}
	}
	Ok(c)
}

fn fmt(name: &str, path: &PathBuf, c: &mut Cell) {
	println!("## {name}  {}  n={}", path.display(), c.n);
	println!(
		"P1 W-D-L {}-{}-{}  turns mean/med {:.1} / {:.1}  ends {:?}",
		c.p1,
		c.draw,
		c.p2,
		mean_u32(&c.turns),
		median(&mut c.turns),
		c.ends
	);
	println!(
		"opp-caps/g {:.2}  self-caps/g {:.2}  CLAIM/g {:.2}  RECOVER/g {:.2}  ADD/g {:.2}  MOVE/g {:.2}  SWAP/g {:.2}",
		mean_u64(&c.opp_caps),
		mean_u64(&c.self_caps),
		mean_u64(&c.claims),
		mean_u64(&c.recovers),
		mean_u64(&c.adds),
		mean_u64(&c.moves),
		mean_u64(&c.swaps)
	);
	let plies = c.total_plies.max(1) as f64;
	println!(
		"forced-add binds {:.1}% of plies ({}/{})  would-bind (legal ADD exists) {:.1}% ({}/{})",
		100.0 * c.bind_plies as f64 / plies,
		c.bind_plies,
		c.total_plies,
		100.0 * c.would_bind_plies as f64 / plies,
		c.would_bind_plies,
		c.total_plies
	);
	let bound_n = (c.bound_opp_cap + c.bound_self_cap + c.bound_clean).max(1);
	println!(
		"on bind-opportunity ADDs: clean {} ({:.1}%)  opp-cap {} ({:.1}%)  self-cap {} ({:.1}%)",
		c.bound_clean,
		100.0 * c.bound_clean as f64 / bound_n as f64,
		c.bound_opp_cap,
		100.0 * c.bound_opp_cap as f64 / bound_n as f64,
		c.bound_self_cap,
		100.0 * c.bound_self_cap as f64 / bound_n as f64
	);
	let add_n = (c.add_spawn + c.add_inner + c.add_outer).max(1);
	println!(
		"ADD dest ring: spawn {:.1}%  inner {:.1}%  outer {:.1}%",
		100.0 * c.add_spawn as f64 / add_n as f64,
		100.0 * c.add_inner as f64 / add_n as f64,
		100.0 * c.add_outer as f64 / add_n as f64
	);
	let badd = (c.bound_add_spawn + c.bound_add_inner + c.bound_add_outer).max(1);
	println!(
		"bind-opportunity ADD dest: spawn {:.1}%  inner {:.1}%  outer {:.1}%",
		100.0 * c.bound_add_spawn as f64 / badd as f64,
		100.0 * c.bound_add_inner as f64 / badd as f64,
		100.0 * c.bound_add_outer as f64 / badd as f64
	);
	let dsum = c.diamond_free.iter().sum::<u64>().max(1) as f64;
	println!(
		"STM diamond empty dests 0/1/2/3/4: {:.1}% / {:.1}% / {:.1}% / {:.1}% / {:.1}%",
		100.0 * c.diamond_free[0] as f64 / dsum,
		100.0 * c.diamond_free[1] as f64 / dsum,
		100.0 * c.diamond_free[2] as f64 / dsum,
		100.0 * c.diamond_free[3] as f64 / dsum,
		100.0 * c.diamond_free[4] as f64 / dsum
	);
	println!(
		"longest consecutive bind run mean/med {:.1} / {:.1}",
		mean_u32(&c.bind_run_max),
		median(&mut c.bind_run_max)
	);
	println!(
		"center occupied {:.1}% of plies  control-set share of occupied nodes {:.1}%",
		100.0 * c.center_occ_plies as f64 / plies,
		100.0 * c.control_tiles as f64 / c.board_tiles.max(1) as f64
	);
	let ge80 = c.quiet.iter().filter(|&&q| q >= 80).count();
	println!(
		"longest quiet stretch (no capture/claim) mean/med {:.1} / {:.1}; games ≥80: {ge80}",
		mean_u32(&c.quiet),
		median(&mut c.quiet)
	);
	println!(
		"repeated positions: games with any hash ≥3: {}  max-count mean/med {:.2} / {:.1}",
		c.rep_ge3,
		mean_u32(&c.max_rep),
		median(&mut c.max_rep)
	);
	println!();
}

fn main() {
	let args: Vec<String> = env::args().skip(1).collect();
	if args.len() < 2 || args.len() % 2 != 0 {
		eprintln!("usage: forced_add_diag <name> <file.jsonl.gz> ...");
		std::process::exit(2);
	}
	let mut i = 0;
	while i < args.len() {
		let name = &args[i];
		let path = PathBuf::from(&args[i + 1]);
		match analyze(&path) {
			Ok(mut c) => fmt(name, &path, &mut c),
			Err(e) => {
				eprintln!("ERROR {name}: {e}");
				std::process::exit(1);
			}
		}
		i += 2;
	}
}
