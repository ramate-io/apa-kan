//! H2H simplified + Pattern Maker diagnostics: replay validation, seed-block
//! checks, per-cell summaries, fingerprint comparison, Stage 1→3 reuse, and
//! `#139` pattern / fork analysis.

use std::fs;
use std::path::{Path, PathBuf};

use apa_kan::h2h::{
	self, compare_fingerprints, comparison_table, diagnose_cell_forks, filter_block, load_logs,
	render_validation, reuse_stage1_simple, summarize, validate_cell, CellSpec, CellSummary,
};

fn main() {
	match run(std::env::args().skip(1)) {
		Ok(()) => {}
		Err(err) => {
			eprintln!("{err}\n\n{}", usage());
			std::process::exit(1);
		}
	}
}

fn usage() -> &'static str {
	"Usage: apa-kan-h2h <command> [OPTIONS]\n\
	 \n\
	 Commands:\n\
	   validate --log <jsonl[.gz]> [--cell NAME] [--games 75] [--seed 300] [--pairings 2]\n\
	                         Replay every game through the engine; check the 150 unique\n\
	                         seed blocks (300–374 and 10300–10374 for the defaults).\n\
	   summary  --log <jsonl[.gz]> [--cell NAME] [--out PATH]\n\
	                         Per-cell metrics with documented denominators.\n\
	   compare  --dir <cells-dir> [--out PATH]\n\
	                         Load each */games.jsonl.gz under DIR, summarize, compare.\n\
	   fingerprints --log A [--against B]\n\
	                         Print collection fingerprints; report color-cap drift.\n\
	   reuse-check --stage1 PATH [--candidate PATH] [--sample 8]\n\
	                         Eligibility of a Stage 1 simple cell, or action-for-action\n\
	                         match against a Stage 3 candidate. Reuse only if this PASSes.\n\
	   seeds    [--seed 300] [--games 75] [--pairings 2]\n\
	                         Print the expected seed list and the two-block note.\n\
	   pattern  --log <jsonl[.gz]> [--cell NAME] [--games 75] [--seed 300] [--pairings 2]\n\
	            [--block 0|1] [--out PATH]\n\
	                         Pattern Maker diagnostics: fortress, defense, Soft Must Add,\n\
	                         hold/double, quiet-vs-threat, reconstructed from replay when\n\
	                         #134/#137/#138 fields are absent.\n\
	   forks    --log <jsonl[.gz]> [--cell NAME] [--games 75] [--seed 300] [--pairings 2]\n\
	            [--per-block 5] [--out PATH]\n\
	                         First-threat complete legal-response analyzer (first N seeds\n\
	                         of each 300–374 / 10300–10374 block). Classes: two geometric\n\
	                         gaps, legal double threat, unavoidable fork; report coverage.\n\
	 \n\
	 Long H2H runs stay out of CI. See apa-kan/game/benchmark_results/h2h_simplified/README.md\n\
	 and apa-kan/game/benchmark_results/pattern_maker/README.md.\n"
}

struct Args {
	cmd: String,
	log: Option<PathBuf>,
	against: Option<PathBuf>,
	dir: Option<PathBuf>,
	out: Option<PathBuf>,
	cell: String,
	games: u32,
	seed: u64,
	pairings: u32,
	stage1: Option<PathBuf>,
	candidate: Option<PathBuf>,
	sample: usize,
	block: Option<u32>,
	per_block: usize,
}

fn parse<I, S>(args: I) -> Result<Args, String>
where
	I: IntoIterator<Item = S>,
	S: AsRef<str>,
{
	let mut it = args.into_iter();
	let cmd = it
		.next()
		.map(|s| s.as_ref().to_string())
		.ok_or_else(|| "missing command".to_string())?;
	if cmd == "-h" || cmd == "--help" {
		print!("{}", usage());
		std::process::exit(0);
	}
	let mut cfg = Args {
		cmd,
		log: None,
		against: None,
		dir: None,
		out: None,
		cell: "cell".into(),
		games: h2h::DEFAULT_GAMES_PER_PAIRING,
		seed: h2h::DEFAULT_SEED,
		pairings: h2h::DEFAULT_PAIRINGS,
		stage1: None,
		candidate: None,
		sample: 8,
		block: None,
		per_block: h2h::FORK_SEEDS_PER_BLOCK,
	};
	while let Some(raw) = it.next() {
		let arg = raw.as_ref();
		match arg {
			"-h" | "--help" => {
				print!("{}", usage());
				std::process::exit(0);
			}
			"--log" => cfg.log = Some(PathBuf::from(need("--log", it.next())?)),
			"--against" => cfg.against = Some(PathBuf::from(need("--against", it.next())?)),
			"--dir" => cfg.dir = Some(PathBuf::from(need("--dir", it.next())?)),
			"--out" => cfg.out = Some(PathBuf::from(need("--out", it.next())?)),
			"--cell" => cfg.cell = need("--cell", it.next())?,
			"--games" => cfg.games = parse_u32("--games", &need("--games", it.next())?)?,
			"--seed" => cfg.seed = parse_u64("--seed", &need("--seed", it.next())?)?,
			"--pairings" => {
				cfg.pairings = parse_u32("--pairings", &need("--pairings", it.next())?)?
			}
			"--stage1" => cfg.stage1 = Some(PathBuf::from(need("--stage1", it.next())?)),
			"--candidate" => cfg.candidate = Some(PathBuf::from(need("--candidate", it.next())?)),
			"--sample" => {
				cfg.sample = parse_u32("--sample", &need("--sample", it.next())?)? as usize
			}
			"--block" => cfg.block = Some(parse_u32("--block", &need("--block", it.next())?)?),
			"--per-block" => {
				cfg.per_block = parse_u32("--per-block", &need("--per-block", it.next())?)? as usize
			}
			other => return Err(format!("unknown argument '{other}'")),
		}
	}
	Ok(cfg)
}

fn need(flag: &str, v: Option<impl AsRef<str>>) -> Result<String, String> {
	v.map(|s| s.as_ref().to_string())
		.ok_or_else(|| format!("{flag} requires a value"))
}

fn parse_u32(flag: &str, s: &str) -> Result<u32, String> {
	s.parse().map_err(|_| format!("invalid {flag}"))
}

fn parse_u64(flag: &str, s: &str) -> Result<u64, String> {
	s.parse().map_err(|_| format!("invalid {flag}"))
}

fn write_out(path: Option<&Path>, body: &str) -> Result<(), String> {
	if let Some(path) = path {
		if let Some(parent) = path.parent() {
			if !parent.as_os_str().is_empty() {
				fs::create_dir_all(parent)
					.map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
			}
		}
		fs::write(path, body).map_err(|e| format!("failed to write {}: {e}", path.display()))?;
		println!("wrote {}", path.display());
	} else {
		print!("{body}");
		if !body.ends_with('\n') {
			println!();
		}
	}
	Ok(())
}

fn run<I, S>(args: I) -> Result<(), String>
where
	I: IntoIterator<Item = S>,
	S: AsRef<str>,
{
	let cfg = parse(args)?;
	match cfg.cmd.as_str() {
		"validate" => {
			let path = cfg.log.as_ref().ok_or("--log is required")?;
			let logs = load_logs(path)?;
			let spec = CellSpec {
				name: cfg.cell.clone(),
				games: cfg.games,
				seed: cfg.seed,
				pairings: cfg.pairings,
				expect_replay: true,
			};
			let report = validate_cell(&logs, &spec);
			let body = render_validation(&report) + "\n";
			write_out(cfg.out.as_deref(), &body)?;
			if !report.ok {
				return Err(report.summary_line());
			}
			Ok(())
		}
		"summary" => {
			let path = cfg.log.as_ref().ok_or("--log is required")?;
			let logs = load_logs(path)?;
			let spec = CellSpec {
				name: cfg.cell.clone(),
				games: cfg.games,
				seed: cfg.seed,
				pairings: cfg.pairings,
				expect_replay: false,
			};
			let body = if let Some(block) = cfg.block {
				let filtered: Vec<_> =
					filter_block(&logs, &spec, block).into_iter().cloned().collect();
				summarize(&format!("{}-block{block}", cfg.cell), &filtered).render()
			} else {
				summarize(&cfg.cell, &logs).render()
			};
			write_out(cfg.out.as_deref(), &(body + "\n"))?;
			Ok(())
		}
		"compare" => {
			let dir = cfg.dir.as_ref().ok_or("--dir is required")?;
			let mut cells: Vec<(String, CellSummary, Vec<apa_kan::bench_log::GameLog>)> =
				Vec::new();
			let mut entries: Vec<_> = fs::read_dir(dir)
				.map_err(|e| format!("{}: {e}", dir.display()))?
				.filter_map(|e| e.ok())
				.filter(|e| e.path().is_dir())
				.collect();
			entries.sort_by_key(|e| e.file_name());
			for ent in entries {
				let name = ent.file_name().to_string_lossy().into_owned();
				let log_path = find_games_log(&ent.path())?;
				let logs = load_logs(&log_path)?;
				let sum = summarize(&name, &logs);
				cells.push((name, sum, logs));
			}
			if cells.is_empty() {
				return Err(format!("no cell directories under {}", dir.display()));
			}
			let refs: Vec<(&str, &CellSummary)> =
				cells.iter().map(|(n, s, _)| (n.as_str(), s)).collect();
			let mut body = comparison_table(&refs);
			body.push('\n');
			body.push_str(&compare_fingerprints(&refs));
			body.push('\n');
			for (name, sum, _) in &cells {
				body.push('\n');
				body.push_str(&sum.render());
				body.push('\n');
				let _ = name;
			}
			write_out(cfg.out.as_deref(), &body)?;
			Ok(())
		}
		"fingerprints" => {
			let path = cfg.log.as_ref().ok_or("--log is required")?;
			let a = load_logs(path)?;
			let sa = summarize(&cfg.cell, &a);
			let mut body = compare_fingerprints(&[("a", &sa)]);
			if let Some(b_path) = cfg.against.as_ref() {
				let b = load_logs(b_path)?;
				let sb = summarize("b", &b);
				body = compare_fingerprints(&[("a", &sa), ("b", &sb)]);
			}
			write_out(cfg.out.as_deref(), &(body + "\n"))?;
			Ok(())
		}
		"reuse-check" => {
			let s1 = cfg.stage1.as_ref().ok_or("--stage1 is required")?;
			let a = load_logs(s1)?;
			let check = if let Some(cand) = cfg.candidate.as_ref() {
				let b = load_logs(cand)?;
				reuse_stage1_simple(&a, &b, cfg.sample)
			} else {
				h2h::eligible_stage1_simple(&a)
			};
			let mut body = if check.ok {
				"PASS reuse Stage 1 simple cells\n".to_string()
			} else {
				"FAIL reuse Stage 1 simple cells\n".to_string()
			};
			for r in &check.reasons {
				body.push_str(&format!("# {r}\n"));
			}
			write_out(cfg.out.as_deref(), &body)?;
			if !check.ok {
				return Err("reuse-check failed".into());
			}
			Ok(())
		}
		"pattern" | "forks" => {
			let path = cfg.log.as_ref().ok_or("--log is required")?;
			let logs = load_logs(path)?;
			let spec = CellSpec {
				name: cfg.cell.clone(),
				games: cfg.games,
				seed: cfg.seed,
				pairings: cfg.pairings,
				expect_replay: true,
			};
			let owned: Vec<_> = if let Some(block) = cfg.block {
				filter_block(&logs, &spec, block).into_iter().cloned().collect()
			} else {
				logs
			};
			let diag = diagnose_cell_forks(&cfg.cell, &owned, &spec, cfg.per_block);
			let body = if cfg.cmd == "forks" { diag.forks.render() } else { diag.render() };
			write_out(cfg.out.as_deref(), &(body + "\n"))?;
			if !diag.replay_errors.is_empty() {
				return Err(format!(
					"{} replay errors in pattern diagnostics",
					diag.replay_errors.len()
				));
			}
			Ok(())
		}
		"seeds" => {
			let seeds = h2h::expected_seeds(cfg.seed, cfg.games, cfg.pairings);
			let mut body = format!(
				"# {} seeds from --seed {} --games {} --pairings {}\n# {}\n",
				seeds.len(),
				cfg.seed,
				cfg.games,
				cfg.pairings,
				h2h::seed_block_note()
			);
			for s in seeds {
				body.push_str(&format!("{s}\n"));
			}
			write_out(cfg.out.as_deref(), &body)?;
			Ok(())
		}
		other => Err(format!("unknown command '{other}'")),
	}
}

fn find_games_log(dir: &Path) -> Result<PathBuf, String> {
	for name in ["games.jsonl.gz", "h2h.jsonl.gz", "games.jsonl"] {
		let p = dir.join(name);
		if p.exists() {
			return Ok(p);
		}
	}
	let mut found = Vec::new();
	if let Ok(rd) = fs::read_dir(dir) {
		for ent in rd.flatten() {
			let p = ent.path();
			if p.extension().is_some_and(|e| e == "gz" || e == "jsonl") {
				found.push(p);
			}
		}
	}
	if found.len() == 1 {
		return Ok(found.remove(0));
	}
	Err(format!("{}: expected games.jsonl.gz (or a single *.jsonl.gz)", dir.display()))
}
