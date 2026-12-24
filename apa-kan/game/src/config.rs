//! Fail-closed CLI parsing. Unknown arguments print usage and exit 1.

#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
use std::env;
use std::path::PathBuf;
use std::process;
use std::time::Duration;

use crate::ai::{Actor, SearchConfig};
use crate::camera::CameraConfig;
use crate::clock::TimeControl;
use crate::deck::{PickStrategy, SetupConfig};
use crate::game::{CaptureRule, RuleSet};
use crate::pattern_catalog::PatternBook;
use crate::puzzle::PuzzleSpec;
use crate::scenario::Scenario;

#[derive(Clone, Debug)]
pub struct GameConfig {
	pub bot1: Actor,
	pub bot2: Actor,
	pub seed: u64,
	pub think: Duration,
	pub delay: Duration,
	pub screenshot: Option<PathBuf>,
	/// When set with `--screenshot`, capture `Game::start` (opening deal)
	/// instead of the mid-game fixture.
	pub screenshot_from_start: bool,
	/// Seconds to wait before capturing `--screenshot` (puzzle intro frames).
	pub screenshot_wait: f32,
	/// Skip the interactive 7+4 bench draft even with a human seat: both
	/// benches are picked like a bot game (`--pick`). `--skip-setup`.
	pub skip_setup: bool,
	pub width: u32,
	pub height: u32,
	pub rules: RuleSet,
	pub scenario: Option<Scenario>,
	pub setup: SetupConfig,
	pub search: SearchConfig,
	/// Bevy home / H2H lobby instead of jumping into a match.
	pub show_shell: bool,
	/// Optional Fischer clock. `None` is today's unclocked default.
	pub time_control: Option<TimeControl>,
	/// Deep-link match id (`/game/<id>` or `apakan://game/<id>`).
	pub match_id: Option<String>,
	/// Explicit play-log path (`--games-log`). `None` means the documented default.
	pub games_log: Option<PathBuf>,
	/// `--no-games-log` / `APA_KAN_GAME_LOG=off`.
	pub games_log_off: bool,
	/// `--public-url` / `--api-url` overrides. See [`crate::host`].
	pub host: crate::host::HostOverrides,
	/// Solo puzzle (`--mode puzzle` / `--puzzle`). `None` is H2H.
	pub puzzle: Option<PuzzleSpec>,
	/// Pan/zoom speeds and clamps (`assets/camera.toml`, `--camera-config`).
	pub camera: CameraConfig,
}

impl Default for GameConfig {
	fn default() -> Self {
		Self {
			bot1: Actor::Human,
			bot2: Actor::Greedy,
			seed: 1,
			think: Duration::from_millis(80),
			delay: Duration::from_millis(350),
			screenshot: None,
			screenshot_from_start: false,
			screenshot_wait: 4.0,
			skip_setup: false,
			width: 1280,
			height: 900,
			rules: RuleSet::default(),
			scenario: None,
			setup: SetupConfig::default(),
			search: SearchConfig::default(),
			show_shell: cfg!(any(target_arch = "wasm32", target_os = "android", target_os = "ios")),
			time_control: None,
			match_id: None,
			games_log: None,
			games_log_off: false,
			host: crate::host::HostOverrides::default(),
			puzzle: None,
			camera: CameraConfig::default(),
		}
	}
}

impl GameConfig {
	/// Load a puzzle board + hand and switch to the solo crown ruleset.
	pub fn apply_puzzle(&mut self, name_or_path: &str) -> Result<(), String> {
		self.puzzle = Some(PuzzleSpec::load(name_or_path)?);
		self.rules = RuleSet::puzzle();
		self.skip_setup = true;
		self.bot1 = Actor::Human;
		self.bot2 = Actor::Human;
		self.show_shell = false;
		Ok(())
	}

	pub fn from_args() -> Self {
		#[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
		{
			let mut cfg = Self::default();
			cfg.show_shell = true;
			cfg.games_log_off = true;
			return cfg;
		}
		#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
		{
			match Self::parse(env::args().skip(1)) {
				Ok(cfg) => cfg,
				Err(err) => {
					eprintln!("{err}\n\n{}", usage());
					process::exit(1);
				}
			}
		}
	}

	pub fn parse<I, S>(args: I) -> Result<Self, String>
	where
		I: IntoIterator<Item = S>,
		S: AsRef<str>,
	{
		let mut cfg = Self::default();
		let (mut book, mut capture) = (None, None);
		let mut permuted = false;
		let mut games_log_cli = false;
		let mut it = args.into_iter();
		while let Some(raw) = it.next() {
			let arg = raw.as_ref();
			match arg {
				"-h" | "--help" => {
					print!("{}", usage());
					process::exit(0);
				}
				"--bot1" => {
					cfg.bot1 = Actor::parse(&require_value("--bot1", it.next())?)?;
				}
				"--bot2" => {
					cfg.bot2 = Actor::parse(&require_value("--bot2", it.next())?)?;
				}
				"--seed" => {
					cfg.seed = parse_u64("--seed", &require_value("--seed", it.next())?)?;
				}
				"--book" => book = Some(PatternBook::parse(&require_value(arg, it.next())?)?),
				"--capture" => capture = Some(CaptureRule::parse(&require_value(arg, it.next())?)?),
				"--permute-p2" => permuted = true,
				"--think-ms" => {
					let ms = parse_u64("--think-ms", &require_value("--think-ms", it.next())?)?;
					cfg.think = Duration::from_millis(ms);
				}
				"--delay-ms" => {
					let ms = parse_u64("--delay-ms", &require_value("--delay-ms", it.next())?)?;
					cfg.delay = Duration::from_millis(ms);
				}
				"--screenshot" => {
					cfg.screenshot = Some(PathBuf::from(require_value("--screenshot", it.next())?));
				}
				"--from-start" => {
					cfg.screenshot_from_start = true;
				}
				"--screenshot-wait" => {
					cfg.screenshot_wait = parse_f32(
						"--screenshot-wait",
						&require_value("--screenshot-wait", it.next())?,
					)?;
				}
				"--skip-setup" => {
					cfg.skip_setup = true;
				}
				"--scenario" => {
					cfg.scenario = Some(Scenario::load(&require_value("--scenario", it.next())?)?);
				}
				"--list-scenarios" => {
					print!("{}", Scenario::list_text());
					process::exit(0);
				}
				"--width" => {
					cfg.width = parse_u32("--width", &require_value("--width", it.next())?)?;
				}
				"--height" => {
					cfg.height = parse_u32("--height", &require_value("--height", it.next())?)?;
				}
				"--shell" => {
					cfg.show_shell = true;
				}
				"--no-shell" => {
					cfg.show_shell = false;
				}
				"--time-control" => {
					let raw = require_value("--time-control", it.next())?;
					if raw.eq_ignore_ascii_case("off") || raw.eq_ignore_ascii_case("none") {
						cfg.time_control = None;
					} else {
						cfg.time_control = Some(TimeControl::parse(&raw)?);
					}
				}
				"--search-profile" => {
					cfg.search = SearchConfig::parse_profile(&require_value(
						"--search-profile",
						it.next(),
					)?)?;
				}
				"--bot-config" => {
					let path = PathBuf::from(require_value("--bot-config", it.next())?);
					cfg.search = SearchConfig::load_path(&path)?;
				}
				"--list-search-profiles" => {
					print!("{}", SearchConfig::list_text());
					process::exit(0);
				}
				"--search" => {
					cfg.search = cfg.search.with_spec(&require_value("--search", it.next())?)?;
				}
				"--games-log" => {
					games_log_cli = true;
					let v = require_value("--games-log", it.next())?;
					match v.trim().to_ascii_lowercase().as_str() {
						"off" | "none" | "false" | "0" | "no" => cfg.games_log_off = true,
						_ => {
							cfg.games_log_off = false;
							cfg.games_log = Some(PathBuf::from(v));
						}
					}
				}
				"--public-url" => {
					cfg.host.public_url = Some(require_value("--public-url", it.next())?);
				}
				"--api-url" => {
					cfg.host.api_url = Some(require_value("--api-url", it.next())?);
				}
				"--no-games-log" => {
					games_log_cli = true;
					cfg.games_log_off = true;
				}
				"--search-threads" => {
					let n = parse_u64(
						"--search-threads",
						&require_value("--search-threads", it.next())?,
					)?;
					if n == 0 || n > 32 {
						return Err("invalid --search-threads (expected 1..32)".into());
					}
					cfg.search = cfg.search.with_threads(n as u8);
				}
				"--mode" => {
					let v = require_value("--mode", it.next())?;
					match v.to_ascii_lowercase().as_str() {
						"puzzle" | "crown" => cfg.apply_puzzle("grove")?,
						"h2h" | "head-to-head" | "control" => {
							cfg.puzzle = None;
							if cfg.rules.solo {
								cfg.rules = RuleSet::default();
							}
						}
						other => {
							return Err(format!("unknown --mode '{other}' (expected puzzle|h2h)"));
						}
					}
				}
				"--puzzle" => {
					cfg.apply_puzzle(&require_value("--puzzle", it.next())?)?;
				}
				"--camera-config" => {
					let path = require_value("--camera-config", it.next())?;
					let text = std::fs::read_to_string(&path)
						.map_err(|e| format!("camera config {path}: {e}"))?;
					cfg.camera = CameraConfig::from_toml_str(&text)?;
				}
				other => return Err(format!("unknown argument '{other}'")),
			}
		}
		match (book, capture) {
			(None, None) if !permuted => {}
			(Some(book), Some(capture)) => {
				if cfg.puzzle.is_some()
					|| cfg.scenario.is_some()
					|| cfg.show_shell
					|| cfg.match_id.is_some()
				{
					return Err(
						"Pattern Maker requires a local match without scenario overrides".into()
					);
				}
				cfg.rules = RuleSet::pattern_maker(book, capture);
				cfg.rules.mirror_palette = permuted;
				cfg.setup = SetupConfig::same_deck();
				cfg.setup.pick = PickStrategy::Search;
				cfg.setup.limit = crate::h2h::LIMIT;
			}
			_ => return Err("Pattern Maker requires both --book and --capture".into()),
		}
		if cfg.setup.deck_seed.is_none() {
			cfg.setup.deck_seed = Some(cfg.seed);
		}
		cfg.setup.p1_search = cfg.search;
		cfg.setup.p2_search = cfg.search;
		if !games_log_cli {
			crate::play_log::apply_env(&mut cfg.games_log_off, &mut cfg.games_log);
		}
		Ok(cfg)
	}

	pub fn actor(&self, player: crate::game::Player) -> Actor {
		match player {
			crate::game::Player::One => self.bot1,
			crate::game::Player::Two => self.bot2,
		}
	}
}

fn require_value(flag: &str, value: Option<impl AsRef<str>>) -> Result<String, String> {
	match value {
		Some(v) => Ok(v.as_ref().to_string()),
		None => Err(format!("missing value for {flag}")),
	}
}

fn parse_u64(flag: &str, value: &str) -> Result<u64, String> {
	value.parse::<u64>().map_err(|_| format!("invalid {flag} '{value}'"))
}

fn parse_f32(flag: &str, value: &str) -> Result<f32, String> {
	value.parse::<f32>().map_err(|_| format!("invalid {flag} '{value}'"))
}

fn parse_u32(flag: &str, value: &str) -> Result<u32, String> {
	let n = parse_u64(flag, value)?;
	if n < 320 || n > 7680 {
		return Err(format!("invalid {flag} '{value}' (expected 320..7680)"));
	}
	u32::try_from(n).map_err(|_| format!("invalid {flag} '{value}'"))
}

pub fn usage() -> &'static str {
	"apa-kan [--bot1 human|greedy|minimax|mcts] [--bot2 ACTOR] [--seed N]
  Local Pattern Maker: --book classic|developed --capture additive|extremum|reduced-extremum
  Options: --permute-p2 --skip-setup --time-control off|5+0|2+1 --think-ms N --delay-ms N
  Search: --search-profile NAME --search SPEC --bot-config PATH --search-threads N --list-search-profiles
  Display: --width PX --height PX --screenshot PATH --from-start
  Logs: --games-log PATH --no-games-log
  Solo: --puzzle NAME --camera-config PATH --screenshot-wait SECONDS
  App: --shell --no-shell --public-url URL --api-url URL --scenario NAME --list-scenarios"
}
#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;

	#[test]
	fn parses_bot_flags() {
		let cfg =
			GameConfig::parse(["--bot1", "mcts", "--bot2", "minimax", "--seed", "42"]).unwrap();
		assert_eq!(cfg.bot1, Actor::Mcts);
		assert_eq!(cfg.bot2, Actor::Minimax);
		assert_eq!(cfg.seed, 42);
		assert_eq!(cfg.search, SearchConfig::exactplay());
	}

	#[test]
	fn parses_shell_and_time_control() {
		let shell = GameConfig::parse(["--shell", "--time-control", "2+1"]).unwrap();
		assert!(shell.show_shell);
		assert_eq!(shell.time_control, Some(TimeControl::TwoPlusOne));
		let off = GameConfig::parse(["--no-shell", "--time-control", "off"]).unwrap();
		assert!(!off.show_shell);
		assert_eq!(off.time_control, None);
	}

	#[test]
	fn parses_search_profile_and_spec() {
		let cfg = GameConfig::parse([
			"--search-profile",
			"classic",
			"--search",
			"lmr=on,pvs=on",
			"--search-threads",
			"4",
		])
		.unwrap();
		assert!(cfg.search.transposition);
		assert!(cfg.search.lmr && cfg.search.pvs);
		assert_eq!(cfg.search.mcts_root_threads, 4);
		// classic + LMR + PVS is the enhanced preset (PW stays off). Threads
		// are ignored when naming the profile.
		assert_eq!(cfg.search.profile_name(), "enhanced");
		let custom =
			GameConfig::parse(["--search-profile", "classic", "--search", "pw=on"]).unwrap();
		assert_eq!(custom.search.profile_name(), "custom");
	}

	#[test]
	fn parses_personality_profiles() {
		let cfg = GameConfig::parse(["--search-profile", "tactical"]).unwrap();
		assert_eq!(cfg.search, SearchConfig::tactical());
		let cfg = GameConfig::parse(["--search-profile", "aggressive"]).unwrap();
		assert_eq!(cfg.search.profile_name(), "tactical");
		let cfg = GameConfig::parse(["--search-profile", "positional"]).unwrap();
		assert_eq!(cfg.search, SearchConfig::positional());
		let cfg = GameConfig::parse(["--search-profile", "explorative"]).unwrap();
		assert!(cfg.search.mcts_progressive_widening);
		assert_eq!(cfg.search.profile_name(), "explorative");
		let cfg = GameConfig::parse(["--search-profile", "deep"]).unwrap();
		assert_eq!(cfg.search, SearchConfig::deep_mcts());
		assert_eq!(cfg.search.profile_name(), "deep_mcts");
		let cfg = GameConfig::parse(["--search-profile", "counterplay"]).unwrap();
		assert_eq!(cfg.search, SearchConfig::counterplay());
		assert_eq!(cfg.search.profile_name(), "counterplay");
		let cfg = GameConfig::parse(["--search-profile", "exactplay"]).unwrap();
		assert_eq!(cfg.search, SearchConfig::exactplay());
		assert_eq!(cfg.search.profile_name(), "exactplay");
		assert_eq!(cfg.setup.p1_search, cfg.search);
		assert_eq!(cfg.setup.p2_search, cfg.search);
	}

	#[test]
	fn parses_games_log_flags() {
		let cfg = GameConfig::parse(["--no-games-log"]).unwrap();
		assert!(cfg.games_log_off);
		let cfg = GameConfig::parse(["--games-log", "/tmp/play.jsonl"]).unwrap();
		assert!(!cfg.games_log_off);
		assert_eq!(cfg.games_log, Some(PathBuf::from("/tmp/play.jsonl")));
		let cfg = GameConfig::parse(["--games-log", "off"]).unwrap();
		assert!(cfg.games_log_off);
	}

	#[test]
	fn parses_host_flags() {
		let cfg = GameConfig::parse([
			"--public-url",
			"https://play.example",
			"--api-url",
			"http://127.0.0.1:8787",
		])
		.unwrap();
		assert_eq!(cfg.host.public_url.as_deref(), Some("https://play.example"));
		assert_eq!(cfg.host.api_url.as_deref(), Some("http://127.0.0.1:8787"));
		assert!(GameConfig::parse(["--api-url"]).is_err());
	}

	#[test]
	fn default_search_profile_is_exactplay() {
		let cfg = GameConfig::parse(Vec::<&str>::new()).unwrap();
		assert_eq!(cfg.search, SearchConfig::exactplay());
		assert_eq!(cfg.setup.p1_search, SearchConfig::exactplay());
		assert!(!cfg.games_log_off);
		assert!(!cfg.rules.is_pattern());
	}

	#[test]
	fn parses_bot_config_toml() {
		let path = format!("{}/bots/tactical.toml", env!("CARGO_MANIFEST_DIR"));
		let cfg = GameConfig::parse(["--bot-config", &path]).unwrap();
		assert_eq!(cfg.search, SearchConfig::tactical());
		assert_eq!(cfg.search.profile_name(), "tactical");
	}

	#[test]
	fn unknown_arg_is_an_error() {
		let err = GameConfig::parse(["--bot3", "human"]).unwrap_err();
		assert!(err.contains("unknown argument"));
	}

	#[test]
	fn parses_skip_setup() {
		assert!(GameConfig::parse(["--skip-setup"]).unwrap().skip_setup);
		assert!(
			!GameConfig::parse(["--book", "classic", "--capture", "additive"])
				.unwrap()
				.skip_setup
		);
	}

	#[test]
	fn parses_puzzle_mode() {
		let cfg = GameConfig::parse(["--mode", "puzzle"]).unwrap();
		assert!(cfg.rules.solo);
		assert!(cfg.skip_setup);
		assert!(cfg.bot2.is_human());
		assert_eq!(cfg.puzzle.as_ref().map(|p| p.name.as_str()), Some("Crown Ascent"));
		let named = GameConfig::parse(["--puzzle", "grove"]).unwrap();
		assert!(named.rules.solo);
		assert_eq!(
			GameConfig::parse(["--mode", "puzzle"])
				.unwrap()
				.puzzle
				.as_ref()
				.unwrap()
				.hand
				.len(),
			8
		);
	}

	#[test]
	fn parses_screenshot_from_start() {
		let cfg = GameConfig::parse(["--screenshot", "out.png", "--from-start"]).unwrap();
		assert_eq!(cfg.screenshot.as_deref(), Some(std::path::Path::new("out.png")));
		assert!(cfg.screenshot_from_start);
		assert!(!GameConfig::parse(["--screenshot", "out.png"]).unwrap().screenshot_from_start);
	}

	#[test]
	fn parses_screenshot_wait() {
		let cfg = GameConfig::parse([
			"--screenshot",
			"out.png",
			"--screenshot-wait",
			"0.4",
			"--from-start",
		])
		.unwrap();
		assert!((cfg.screenshot_wait - 0.4).abs() < f32::EPSILON);
		assert!(
			(GameConfig::parse(["--screenshot", "out.png"]).unwrap().screenshot_wait - 4.0).abs()
				< f32::EPSILON
		);
	}

	#[test]
	fn unknown_actor_is_an_error() {
		let err = GameConfig::parse(["--bot1", "ore"]).unwrap_err();
		assert!(err.contains("unknown actor"));
	}

	#[test]
	fn missing_value_is_an_error() {
		let err = GameConfig::parse(["--bot2"]).unwrap_err();
		assert!(err.contains("missing value"));
	}

	#[test]
	fn glued_unknown_flag_errors() {
		let err = GameConfig::parse(["--bot1human"]).unwrap_err();
		assert!(err.contains("unknown argument"));
	}

	#[test]
	fn local_games_are_explicit_and_fixed() {
		assert!(!GameConfig::parse(["--seed", "1"]).unwrap().rules.is_pattern());
		for book in ["classic", "developed"] {
			for capture in ["additive", "extremum", "reduced-extremum"] {
				let cfg = GameConfig::parse(["--capture", capture, "--book", book, "--permute-p2"])
					.unwrap();
				assert_eq!(cfg.rules.pattern_book.unwrap().id(), book);
				assert_eq!(cfg.rules.capture_rule.id(), capture);
				assert!(cfg.rules.mirror_palette && cfg.rules.identical_bags);
				assert_eq!(cfg.setup.pick, PickStrategy::Search);
			}
		}
		for args in [
			["--turn-mode", "two-phase"],
			["--book", "classic"],
			["--pattern-finish", "instant"],
			["--ruleset", "capture-e"],
		] {
			assert!(GameConfig::parse(args).is_err());
		}
	}
	#[test]
	fn parses_window_size() {
		let cfg = GameConfig::parse(["--width", "1920", "--height", "1080"]).unwrap();
		assert_eq!(cfg.width, 1920);
		assert_eq!(cfg.height, 1080);
	}

	#[test]
	fn parses_scenario() {
		let cfg = GameConfig::parse(["--scenario", "complementary"]).unwrap();
		let s = cfg.scenario.expect("scenario");
		assert_eq!(s.name, "complementary");
		assert!(s.complementary.is_some());
		let err = GameConfig::parse(["--scenario", "nope"]).unwrap_err();
		assert!(err.contains("unknown scenario"), "{err}");
	}
}
