//! Check completed recordings against the authoritative engine.
use apa_kan::bench_log;
fn main() -> Result<(), String> {
	let mut args = std::env::args().skip(1);
	let path =
		std::path::PathBuf::from(args.next().ok_or("usage: apa-kan-analyze PATH.jsonl[.gz]")?);
	if args.next().is_some() {
		return Err("expected one log file".into());
	}
	let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
	let logs = if bench_log::path_is_gzip(&path) {
		bench_log::decode_jsonl_gz(&bytes)?
	} else {
		bench_log::decode_jsonl(std::str::from_utf8(&bytes).map_err(|e| e.to_string())?)?
	};
	if logs.is_empty() {
		return Err("no games".into());
	}
	for log in logs {
		let game = bench_log::replay(&log)?;
		if !game.status().is_over() {
			return Err("incomplete game".into());
		}
		bench_log::assert_same_terminal_status_and_board(&log, &game)?;
		println!("seed {} · {} actions · {:?}", log.seed, log.actions.len(), game.status());
	}
	Ok(())
}
