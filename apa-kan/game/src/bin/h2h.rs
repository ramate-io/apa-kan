//! Reconstruct and check a frozen batch, then emit replay-only diagnostics.
use apa_kan::h2h::{self, Batch};
use apa_kan::h2h_pattern;
use std::io::Write;
fn main() {
	if let Err(e) = run() {
		eprintln!(
			"{e}\nusage: apa-kan-h2h validate {} --log PATH.jsonl[.gz] [--trace PATH.jsonl]",
			h2h::OPTIONS
		);
		std::process::exit(1);
	}
}
fn run() -> Result<(), String> {
	let mut args = std::env::args().skip(1);
	if args.next().as_deref() != Some("validate") {
		return Err("expected validate".into());
	}
	let batch = Batch::parse(args, true)?;
	let logs = h2h::load_logs(&batch.log)?;
	if logs.len() != batch.games as usize {
		return Err(format!("expected {} games, got {}", batch.games, logs.len()));
	}
	let mut trace = Vec::new();
	let mut results = Vec::new();
	for (seed, log) in batch.seeds().zip(&logs) {
		let writer = batch.trace.as_ref().map(|_| &mut trace as &mut dyn Write);
		let result = h2h_pattern::validate(log, batch.rules, seed, writer)
			.map_err(|e| format!("seed {seed}: {e}"))?;
		results.push(serde_json::to_string(&result).map_err(|e| e.to_string())?);
	}
	if let Some(path) = batch.trace {
		std::fs::write(path, trace).map_err(|e| e.to_string())?;
	}
	println!("{}", results.join("\n"));
	Ok(())
}
