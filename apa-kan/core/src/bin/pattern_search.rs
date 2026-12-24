//! Offline #135 computational pattern search.
//!
//! Analysis-only: does not change live rules, presets, or #125/#126/#127 play.

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	if args.iter().any(|a| a == "-h" || a == "--help") {
		println!("{}", apa_kan_core::pattern_search::usage());
		return;
	}
	let cfg = match apa_kan_core::pattern_search::parse_args(args) {
		Ok(c) => c,
		Err(e) => {
			eprintln!("{e}");
			std::process::exit(2);
		}
	};
	if let Err(e) = apa_kan_core::pattern_search::run(cfg) {
		eprintln!("pattern search failed: {e}");
		std::process::exit(1);
	}
}
