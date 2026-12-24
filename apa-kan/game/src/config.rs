//! Fail-closed CLI parsing. Unknown arguments print usage and exit 1.

#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
use std::env;
use std::path::PathBuf;
use std::process;
use std::time::Duration;

use crate::ai::{Actor, SearchConfig};
use crate::clock::TimeControl;
use crate::deck::{DeckArchetype, PickStrategy, SetupConfig, DECK_SIZE_DEFAULT, DECK_SIZE_MAX};
use crate::game::{
	color_drift_diagonal, BlockerBlocks, CaptureMode, ChannelMode, EmblemWeights, EndgameRule,
	HopWeightCmp, MustAdd, Objective, PassThroughRingCmp, PathConstraint, PatternFinish,
	RingCountWeights,
	RuleSet, SamePieceTwice, SwapMode, TurnMode, ZagMismatchCount, BAG_SIZE,
};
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
	/// `--turn-mode single|two-phase`. Default `single` keeps live play and
	/// Stage 1 JSONL unchanged.
	pub turn_mode: TurnMode,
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
			turn_mode: TurnMode::Single,
		}
	}
}

impl GameConfig {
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
		let mut same_deck = None;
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
				"--deck-seed" => {
					cfg.setup.deck_seed =
						Some(parse_u64("--deck-seed", &require_value("--deck-seed", it.next())?)?);
				}
				"--deck-noise" => {
					let n = parse_u64("--deck-noise", &require_value("--deck-noise", it.next())?)?;
					if n > 100 {
						return Err("invalid --deck-noise (expected 0..100 percent)".into());
					}
					cfg.setup.deck_noise = n as u8;
				}
				"--pick" => {
					cfg.setup.pick = PickStrategy::parse(&require_value("--pick", it.next())?)?;
				}
				"--p1-deck" => {
					cfg.setup.p1_deck =
						DeckArchetype::parse(&require_value("--p1-deck", it.next())?)?;
				}
				"--p2-deck" => {
					cfg.setup.p2_deck =
						DeckArchetype::parse(&require_value("--p2-deck", it.next())?)?;
				}
				"--same-deck" => {
					same_deck =
						Some(parse_bool("--same-deck", &require_value("--same-deck", it.next())?)?);
				}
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
				"--actions" => {
					let n = parse_u64("--actions", &require_value("--actions", it.next())?)?;
					if n == 0 || n > 8 {
						return Err("invalid --actions (expected 1..8)".into());
					}
					cfg.rules.actions_per_turn = n as u8;
				}
				"--turn-limit" => {
					let n = parse_u64("--turn-limit", &require_value("--turn-limit", it.next())?)?;
					if n == 0 {
						return Err("invalid --turn-limit (expected >= 1)".into());
					}
					cfg.rules.turn_limit = n as u32;
				}
				"--turn-mode" => {
					cfg.turn_mode = TurnMode::parse(&require_value("--turn-mode", it.next())?)?;
				}
				other => {
					if apply_rule_flag(&mut cfg.rules, other, &mut it)? {
						continue;
					}
					return Err(format!("unknown argument '{other}'"));
				}
			}
		}
		if same_deck == Some(true) {
			cfg.rules.identical_bags = true;
			cfg.rules.deck_size = DECK_SIZE_DEFAULT as u8;
			cfg.setup.apply_same_deck();
		} else if same_deck == Some(false) {
			cfg.rules.identical_bags = false;
		}
		validate_rule_flags(&cfg.rules)?;
		if cfg.rules.pattern_book_random {
			crate::pattern_catalog::resolve_pattern_book(&mut cfg.rules, cfg.seed);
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

fn parse_i64(flag: &str, value: &str) -> Result<i64, String> {
	value.parse::<i64>().map_err(|_| format!("invalid {flag} '{value}'"))
}

fn parse_bool(flag: &str, value: &str) -> Result<bool, String> {
	match value.to_ascii_lowercase().as_str() {
		"on" | "true" | "1" | "yes" => Ok(true),
		"off" | "false" | "0" | "no" => Ok(false),
		other => Err(format!("invalid {flag} '{other}' (expected on|off)")),
	}
}

fn parse_opening(value: &str) -> Result<bool, String> {
	match value.to_ascii_lowercase().as_str() {
		"2-2-1-1" | "2211" | "double" | "on" | "true" | "yes" => Ok(true),
		"1-1-1-1" | "1111" | "single" | "off" | "false" | "no" => Ok(false),
		other => Err(format!("invalid --opening '{other}' (expected 2-2-1-1|1-1-1-1, or on|off)")),
	}
}

fn parse_u32(flag: &str, value: &str) -> Result<u32, String> {
	let n = parse_u64(flag, value)?;
	if n < 320 || n > 7680 {
		return Err(format!("invalid {flag} '{value}' (expected 320..7680)"));
	}
	u32::try_from(n).map_err(|_| format!("invalid {flag} '{value}'"))
}

/// Apply a RuleSet CLI flag. Returns `Ok(true)` if `arg` was consumed.
pub fn apply_rule_flag<I, S>(rules: &mut RuleSet, arg: &str, it: &mut I) -> Result<bool, String>
where
	I: Iterator<Item = S>,
	S: AsRef<str>,
{
	match arg {
		"--no-moves-loses" => {
			rules.no_moves_loses = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--center-hold-win"
		| "--center-hold-n"
		| "--petal-majority-win"
		| "--petal-majority-n"
		| "--control-hold-turns"
		| "--insufficient-tiles-loss"
		| "--extra-convert-mode"
		| "--extra-swap-mode"
		| "--center-mismatch"
		| "--extra-turn-action"
		| "--braid-scoring"
		| "--bead-scoring"
		| "--independent-channels"
		| "--score-unique-neighbors"
		| "--link-once"
		| "--braid-fail-mismatch" => {
			let _ = it.next();
			return Err(removed_rule_flag(arg));
		}
		"--channel-mode" => {
			rules.channel_mode = ChannelMode::parse(&require_value(arg, it.next())?)?;
		}
		"--no-same-piece-twice" => {
			rules.no_same_piece_twice = SamePieceTwice::parse(&require_value(arg, it.next())?)?;
		}
		"--color-restricted-hops" => {
			rules.color_restricted_hops = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--counted-pass-through" => {
			rules.counted_pass_through = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--graph-hops" => {
			rules.counted_pass_through = !parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--pass-through-ring-cmp" => {
			rules.pass_through_ring_cmp =
				PassThroughRingCmp::parse(&require_value(arg, it.next())?)?;
		}
		"--hop-weight-cmp" => {
			rules.hop_weight_cmp = HopWeightCmp::parse(&require_value(arg, it.next())?)?;
		}
		"--control-win" => {
			rules.control_win = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--control-n" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n == 0 || n > 9 {
				return Err("invalid --control-n (expected 1..9)".into());
			}
			rules.control_n = n as u8;
		}
		"--endgame-rule" => {
			rules.endgame_rule = EndgameRule::parse(&require_value(arg, it.next())?)?;
		}
		"--cascade-turn-gain" => {
			rules.cascade_turn_gain = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--cascade-winner-swap" => {
			rules.cascade_winner_swap = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--ratchet-cascade" => {
			rules.ratchet_cascade = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--opening-double" => {
			rules.opening_double = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--opening" => {
			rules.opening_double = parse_opening(&require_value(arg, it.next())?)?;
		}
		"--objective" => {
			rules.objective = Objective::parse(&require_value(arg, it.next())?)?;
		}
		"--pattern-finish" => {
			rules.pattern_finish = PatternFinish::parse(&require_value(arg, it.next())?)?;
		}
		"--score-target" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n == 0 || n > 64 {
				return Err("invalid --score-target (expected 1..64)".into());
			}
			rules.score_target = n as u8;
		}
		"--ruleset" => {
			rules.apply_preset(crate::game::RulesetPreset::parse(&require_value(arg, it.next())?)?);
		}
		"--majority-spawn-bonus"
		| "--majority-spawn-set"
		| "--capture-cascade"
		| "--capture-to-capturer" => {
			return Err(format!(
				"{arg} was removed with the capture-score simplification; use --ruleset capture-b"
			));
		}
		"--unlimited-spawn" => {
			rules.unlimited_spawn = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--graveyard" => {
			rules.graveyard = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--mark-capture-routing" => {
			rules.mark_capture_routing =
				crate::game::MarkCaptureRouting::parse(&require_value(arg, it.next())?)?;
		}
		"--repetition-ends" => {
			rules.repetition_ends = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--team-spawn" => {
			rules.team_spawn = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--team-spawn-far" => {
			rules.team_spawn_far = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--team-opening-adds" => {
			rules.team_opening_adds = require_value(arg, it.next())?
				.parse()
				.map_err(|e| format!("invalid --team-opening-adds: {e}"))?;
		}
		"--move-support" => {
			rules.move_support = crate::game::MoveSupport::parse(&require_value(arg, it.next())?)?;
		}
		"--match-gain" => {
			rules.match_gain = crate::game::MatchGain::parse(&require_value(arg, it.next())?)?;
		}
		"--bench-ring-cap" => {
			rules.bench_ring_cap = require_value(arg, it.next())?
				.parse()
				.map_err(|e| format!("invalid --bench-ring-cap: {e}"))?;
		}
		"--bench-color-ring-cap" => {
			rules.bench_color_ring_cap = require_value(arg, it.next())?
				.parse()
				.map_err(|e| format!("invalid --bench-color-ring-cap: {e}"))?;
		}
		"--bench-cost-cap" => {
			let _ = it.next();
			return Err(
				"--bench-cost-cap was not ported: capture-simple has no cost cap (issue #126)"
					.into(),
			);
		}
		"--mirror-palette" => {
			let v = require_value(arg, it.next())?;
			rules.mirror_palette = match v.as_str() {
				"permute" | "on" => true,
				"off" => false,
				_ => return Err(format!("invalid --mirror-palette '{v}' (expected off|permute)")),
			};
		}
		"--surround-flip" => {
			rules.surround_flip = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--no-suicide-add" => {
			rules.no_suicide_add = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--strict-suicide-add" => {
			rules.strict_suicide_add = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--no-return-turns" => {
			rules.no_return_turns = require_value(arg, it.next())?
				.parse()
				.map_err(|e| format!("invalid --no-return-turns: {e}"))?;
		}
		"--self-capture-penalty" => {
			rules.self_capture_penalty =
				crate::game::SelfCapturePenalty::parse(&require_value(arg, it.next())?)?;
		}
		"--no-immediate-return" => {
			rules.no_immediate_return = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--must-add" => {
			rules.must_add = MustAdd::parse(&require_value(arg, it.next())?)?;
		}
		"--starting-bench" | "--starting-tokens" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n == 0 || n > BAG_SIZE as u64 {
				return Err(format!(
					"invalid {arg} (expected 1..{BAG_SIZE} spawn tokens, independent of deck size)"
				));
			}
			rules.starting_bench_size = n as u8;
		}
		"--bag-size" | "--deck-size" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n == 0 || n > DECK_SIZE_MAX as u64 {
				return Err(format!(
					"invalid {arg} (expected 1..{DECK_SIZE_MAX} collection tiles, default {DECK_SIZE_DEFAULT})"
				));
			}
			rules.deck_size = n as u8;
		}
		"--self-capture-budget" => {
			rules.self_capture_budget = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--max-rings" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n == 0 || n > 3 {
				return Err("invalid --max-rings (expected 1..3)".into());
			}
			rules.max_rings = n as u8;
		}
		"--zag-chance" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n > 7 {
				return Err("invalid --zag-chance (expected 0..7, k/7)".into());
			}
			rules.zag_numer = n as u8;
		}
		"--zags" => {
			let on = parse_bool(arg, &require_value(arg, it.next())?)?;
			rules.zag_numer = if on { crate::game::ZAG_NUMER_DEFAULT } else { 0 };
		}
		"--braid-chance" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n > 7 {
				return Err("invalid --braid-chance (expected 0..7, k/7)".into());
			}
			rules.braid_numer = n as u8;
		}
		"--braids" => {
			let on = parse_bool(arg, &require_value(arg, it.next())?)?;
			rules.braid_numer = if on { crate::game::BRAID_NUMER_DEFAULT } else { 0 };
		}
		"--bead-chance" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n > 7 {
				return Err("invalid --bead-chance (expected 0..7, k/7)".into());
			}
			rules.bead_numer = n as u8;
		}
		"--ring-count-weights" => {
			rules.ring_count_weights = RingCountWeights::parse(&require_value(arg, it.next())?)?;
		}
		"--color-drift" => {
			let n = parse_i64(arg, &require_value(arg, it.next())?)?;
			if !(-10_000..=10_000).contains(&n) {
				return Err(
					"invalid --color-drift (expected -10000..10000, RFC ColorPass.drift diagonal)"
						.into(),
				);
			}
			rules.color_drift = color_drift_diagonal(n as i32);
		}
		"--identical-bags" => {
			rules.identical_bags = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--capture-mode" => {
			rules.capture_mode = CaptureMode::parse(&require_value(arg, it.next())?)?;
		}
		"--singles-swap" | "--swap-mode" => {
			rules.swap_mode = SwapMode::parse_cli(&require_value(arg, it.next())?)?;
		}
		"--dot-chance" => {
			let n = parse_u64(arg, &require_value(arg, it.next())?)?;
			if n > 100 {
				return Err("invalid --dot-chance (expected 0..100 percent)".into());
			}
			rules.dot_percent = n as u8;
		}
		"--emblem-weights" => {
			rules.emblem_weights = EmblemWeights::parse(&require_value(arg, it.next())?)?;
		}
		"--emblems" => {
			let on = parse_bool(arg, &require_value(arg, it.next())?)?;
			rules.emblem_weights = if on { EmblemWeights::default() } else { EmblemWeights::off() };
		}
		"--blocker-blocks" => {
			rules.blocker_blocks = BlockerBlocks::parse(&require_value(arg, it.next())?)?;
		}
		"--zag-mismatch" => {
			rules.zag_mismatch = ZagMismatchCount::parse(&require_value(arg, it.next())?)?;
		}
		"--single-braids" => {
			rules.allow_single_braids = parse_bool(arg, &require_value(arg, it.next())?)?;
		}
		"--path-constraint" => {
			rules.path_constraint = PathConstraint::parse(&require_value(arg, it.next())?)?;
		}
		"--no-repeated-edge" => {
			rules.path_constraint = match parse_bool(arg, &require_value(arg, it.next())?)? {
				true => match rules.path_constraint {
					PathConstraint::NoNodeRevisit | PathConstraint::Both => PathConstraint::Both,
					PathConstraint::NoEdgeRevisit => PathConstraint::NoEdgeRevisit,
				},
				false => PathConstraint::NoNodeRevisit,
			};
		}
		"--pattern-book" => {
			let raw = require_value(arg, it.next())?;
			match crate::pattern_catalog::PatternBook::parse_spec(&raw)? {
				crate::pattern_catalog::PatternBookSpec::Random => {
					if rules.pattern_book.is_none() {
						rules.apply_preset(crate::game::RulesetPreset::PatternBook);
					}
					rules.pattern_book_random = true;
				}
				crate::pattern_catalog::PatternBookSpec::Explicit(book) => {
					if rules.pattern_book.is_none() {
						rules.apply_preset(crate::game::RulesetPreset::PatternBook);
					}
					rules.pattern_book = Some(book);
					rules.pattern_book_random = false;
				}
			}
		}
		_ => return Ok(false),
	}
	Ok(true)
}

/// Cross-field RuleSet checks that cannot run inside a single flag parse.
pub fn validate_rule_flags(_rules: &RuleSet) -> Result<(), String> {
	Ok(())
}

fn removed_rule_flag(arg: &str) -> String {
	format!(
		"{arg} was removed: the locked ruleset is ratchet reward (flips anywhere after the second ratchet) + 2-2-1-1 opening on the 4:3:1 additive braid-only-exact package. Use --cascade-winner-swap off and/or --opening-double off to compare."
	)
}

pub fn usage() -> &'static str {
	"Usage: apa-kan [OPTIONS]\n\
	 \n\
	 Options:\n\
	   --bot1 <human|random|greedy|minimax|minimax-legacy|mcts>  Player 1, light (default: human)\n\
	   --bot2 <human|random|greedy|minimax|minimax-legacy|mcts>  Player 2, dark (default: greedy)\n\
	   --search-profile <exactplay|enhanced|classic|plain|tactical|positional|explorative|deep_mcts|counterplay>\n\
	                                              Search preset (default: exactplay; aliases: playtest, default, aggressive, cautious, explore, deep, focused, contest)\n\
	   --bot-config <path.toml>                   Load a SearchConfig TOML (missing keys = enhanced tree, eval_margin_scale 100)\n\
	   --list-search-profiles                     Print named presets and their labels\n\
	   --search <k=v,...>                         Overlay any knob: ordering, tt, lmr, pvs, q-depth, pw, puct,\n\
	                                              priors, pw-order, reuse, mcts-tt, factored, leaf, solver, threads,\n\
	                                              eval-margin, eval-capture-score, ...\n\
	   --search-threads <1..32>                   MCTS root-parallel trees (default: 1; 1 keeps benches deterministic)\n\
	   --games-log <path|off>                     Per-game JSONL (default: $XDG_DATA_HOME/apa-kan/logs or ~/.local/share/apa-kan/logs)\n\
	   --no-games-log                             Disable play JSONL (on by default; also APA_KAN_GAME_LOG=off)\n\
	   --public-url <url>                         Public origin for share links (also APAKAN_PUBLIC_URL)\n\
	   --api-url <url>                            Platform API base for /game/<id> (also APAKAN_API_URL)\n\
	   --seed <u64>                               Deal/shuffle seed (default: 1)\n\
	   --deck-seed <u64>                          Collection generation seed (default: --seed)\n\
	   --deck-noise <0..100>                      Resample that percent of a mirrored collection (default: 0)\n\
	   --pick <heuristic|search|greedy>           Bench 7+4 picker (default: heuristic)\n\
	   --p1-deck <mixed|braid|bead|crescent|zs|emblem|blocker|rosette>  P1 collection archetype (default: mixed)\n\
	   --p2-deck <mixed|braid|bead|crescent|zs|emblem|blocker|rosette>  P2 collection archetype (default: mixed)\n\
	   --same-deck <on|off>                       Identical 27-tile start for both players (default: on)\n\
	   --identical-bags <on|off>                  Mirror collections when archetypes match (default: on)\n\
	   --think-ms <n>                             Bot think time in ms (default: 80)\n\
	   --delay-ms <n>                             Delay between bot moves (default: 350)\n\
	   --actions <1..8>                           Actions per turn (default: 1)\n\
	   --turn-limit <n>                           Safety-net draw (default: 200)\n\
	   --turn-mode <single|two-phase>             Player-turn structure (default: single)\n\
	   --must-add <off|soft>                      Soft Must Add: surviving home ADD is compulsory after opening (default: off)\n\
	   --width <px>                               Window width (default: 1280)\n\
	   --height <px>                              Window height (default: 900)\n\
	   --shell / --no-shell                       Bevy home + H2H lobby (web/mobile default: on)\n\
	   --time-control <5+0|2+1|off>               Fischer clock; off is unclocked (default: off)\n\
	   --screenshot <path>                        Capture a mid-game board PNG and exit\n\
	   --from-start                               With --screenshot, capture the opening deal\n\
	   --skip-setup                               Skip the human bench draft; pick both benches like a bot game\n\
	   --scenario <name|path>                     Opening deck (default|same|complementary|...)\n\
	   --list-scenarios                           Print builtin deck scenarios\n\
	   --no-moves-loses <on|off>                  No ADD/MOVE/SWAP/CLAIM/CONVERT loses (default: on)\n\
	   --no-same-piece-twice <off|always|when-deck-empty>\n\
	                                              Repeat-piece rule (default: off)\n\
	   --color-restricted-hops <on|off>           Hop only own color (default: on; hops off by default)\n\
	   --hop-weight-cmp <lt|le>                   Color-hop weight compare (default: le)\n\
	   --counted-pass-through <on|off>            Pass through occupied tiles at 1/step (default: on)\n\
	   --graph-hops <on|off>                      Restore graph hops (alias: counted-pass-through off)\n\
	   --pass-through-ring-cmp <ge|gt>            Pass-through ring gate (default: ge)\n\
	   --control-win <on|off>                     Center+inner-ring control win (default: on)\n\
	   --control-n <1..9>                         Control-set occupancy cap (default: 5)\n\
	   --endgame-rule <control-cascade|low-value>  One-way ratchet 5→2 with max material, then low-value at ≤1 (default: control-cascade)\n\
	   --cascade-turn-gain <on|off>               Extra turn for the material leader on a non-winning cascade drop when the ratchet reward is off (default: on)\n\
	   --cascade-winner-swap <on|off>             After a ratchet, next move to the winner (higher entering material, then tokens); first reward SWAP, second+ also CONVERT (default: on)\n\
	   --ratchet-cascade <on|off>                 Count non-winning control-cascade drops as ratchets when --cascade-winner-swap is on (default: on)\n\
	   --opening-double <on|off>                  2-2-1-1 opening: P1 two actions, P2 two, then singles (default: on)\n\
	   --opening <2-2-1-1|1-1-1-1>                Alias for --opening-double on|off\n\
	   --objective <control|capture-score|pattern> Win condition (default: control). capture-score: 1 point per opponent capture, no control wins. pattern: two disjoint pairs on one printed circle, or a public three-card book under --ruleset pattern-book\n\
	   --pattern-finish <instant|hold|double>     Pattern terminal: instant (#133), one-reply hold, or two distinct masks at once. Default instant. Does not change live defaults.\n\
	   --ruleset <control|capture-b|capture-c|capture-d|capture-e|capture-f1|capture-f2|capture-simple|pattern-pairs|pattern-book>    One-switch preset. capture-b = capture-score, target 5, unlimited spawn, 1-1-1-1 opening, graveyard, mark routing B, no-immediate-return, repetition-ends. capture-c = capture-b + team spawn, ring weights 10,3,1, move-support matched, match-gain minus-rings, bench-ring-cap 17, surround-flip, no-suicide-add. capture-d = capture-c + strict-suicide-add, mark-capture-routing shared, no-return-turns 2. capture-e (alias capture, capture-score; the default capture game) = capture-d with mark-capture-routing e. capture-f1 / capture-f2 = capture-d with mark-capture-routing f1 / f2. capture-simple = capture-e + channel-mode extremum + bench-color-ring-cap 5 (draft only; RECOVER may exceed). pattern-pairs = capture-simple with the two-pairs printed-circle objective (no capture-score victory). pattern-book = pattern-pairs with three public cards (default crescent,twins,constellation). Later flags override (default: control)\n\
	   --pattern-book <a,b,c|random>              Three canonical cards for --ruleset pattern-book (default: crescent,twins,constellation). random draws uniformly from the 35 unordered triples using a stream derived from --seed (does not perturb the deal). IDs are sorted; unknown, repeated, or equivalent cards (e.g. cross=constellation) are rejected.\n\
	   --score-target <1..64>                     First-to-N captures under capture-score (default: 6; capture-b: 5)\n\
	   --unlimited-spawn <on|off>                 Captures return to the owner; ADD does not spend tokens (default: off)\n\
	   --graveyard <on|off>                       Captures go to a graveyard; RECOVER (one action) returns the oldest to the bench (default: off)\n\
	   --mark-capture-routing <off|b|shared|e|f1|f2>      Acting tile's mark routes captures. b: dots soak to your graveyard; triangle self-capture -> their graveyard, opponent capture -> your hand. shared: one graveyard for both; triangle opponent capture -> shared, self-capture -> your hand; dot self-capture -> shared, opponent capture -> your hand. e: triangle opponent discard / self -> shared; dot opponent -> shared / self discard. f1: all self-captures discarded; triangle opponent -> shared, dot opponent discarded. f2: all self-captures discarded; triangle opponent discarded, dot opponent -> shared. CLAIM has no acting tile and routes as triangle (Pass and RECOVER never capture). RECOVER takes the oldest shared tile. Discarded opponent captures still score. (default: off)\n\
	   --repetition-ends <on|off>                 3-fold repetition of the visible position ends the game on capture score (default: off)\n\
	   --self-capture-penalty <off|always|match-point>  Self-captured tiles award opponent points (default: off)\n\
	   --team-spawn <on|off>                      Each team ADDs only on its own spawn zone (board spec spawns.p1/p2); first ADDs forced (default: off)\n\
	   --team-opening-adds <n>                    Forced opening ADDs per player under --team-spawn (default: 3)\n\
	   --team-spawn-far <on|off>                  Legacy seating: each team spawns on the other side's zone (pre-fix logs; default: off)\n\
	   --move-support <off|matched|matched-any>   MOVE needs 1 + matched neighbors >= rings (default: off)\n\
	   --match-gain <flat|minus-rings>            Matches defend only beyond ring count under minus-rings (default: flat)\n\
	   --bench-ring-cap <n>                       Max total rings on the picked 11-tile bench, 0 = off (default: 0)\n\
	   --bench-color-ring-cap <n>                 Max rings of any one color on the picked 11-tile bench, 0 = unlimited (default: 0). Emblems consume no color slots. Draft only.\n\
	   --mirror-palette <off|permute>             P2's mirrored collection gets permuted colors (default: off)\n\
	   --surround-flip <on|off>                   A tile with every neighbor enemy-held flips owner (default: off)\n\
	   --no-suicide-add <on|off>                  ADD that only loses the added tile is illegal (default: off)\n\
	   --strict-suicide-add <on|off>              ADD whose added tile dies is illegal unless it also removes an enemy tile (default: off)\n\
	   --no-return-turns <0..255>                 A tile that left a node by MOVE/SWAP (either side, swap partner too) cannot be put back there for N turns (plies); 2 = the opponent's reply and your next turn (default: 0 = off)\n\
	   --no-immediate-return <on|off>             a tile may not move straight back to the node it left on its own last move (default: off)\n\
	   --starting-tokens <1..27>                  Opening spawn tokens (default: 7; alias --starting-bench)\n\
	   --deck-size <1..27>                        Collection size per player (default: 27; alias --bag-size)\n\
	   --self-capture-budget <on|off>             Own-tile capture earns budget (default: on)\n\
	   --max-rings <1..3>                         Distinct rings per tile (default: 3)\n\
	   --zag-chance <0..7>                        Each ring is a zag with k/7 chance (default: 1)\n\
	   --zags <on|off>                            Alias for --zag-chance 1 or 0 (default: on)\n\
	   --braid-chance <0..7>                      A piece forms a braid with k/7 chance (default: 1)\n\
	   --braids <on|off>                          Alias for --braid-chance 1 or 0 (default: on)\n\
	   --bead-chance <0..7>                       Bead light-election weight (default: 1; 0 disables)\n\
	   --single-braids <on|off>                   Lone heavies (incl. 1-ring) become 1-slot braids (default: on; same heavy coin, no extra roll)\n\
	   --ring-count-weights <s,d,t>               Singles:doubles:triples generation weights (default: 4,3,1)\n\
	   --color-drift <n>                          RFC ColorPass.drift diagonal (default 160; 0 restores uniqueness)\n\
	   --capture-mode <local-claim|cascade>       Local ADD/MOVE/SWAP captures + Claim (default: local-claim; cascade = PR #70)\n\
	   --singles-swap <on|off|normal-only>        Adjacent singles-swap (default: normal-only = 1-ring normals only; on = any 1-ring; off disables; alias --swap-mode)\n\
	   --dot-chance <0..100>                      Generated tiles that are dots (rest triangles; default: 50)\n\
	   --emblem-weights <none,crescent,zs[,blocker,rosette]>\n\
	                                              Emblem generation weights (default: 200,1,1,1,1)\n\
	   --emblems <on|off>                         Alias for default weights or 1,0,0,0,0 (skip RNG)\n\
	   --blocker-blocks <traversal|pass|hop|off>  What Blocker stops as a MOVE intermediate (default: traversal)\n\
	   --zag-mismatch <sum|max>                   Zag edge count (default: sum)\n\
	   --channel-mode <additive|independent-max|extremum>\n\
	                                              How channels combine (default: additive). extremum keeps one winning effect per contact (or none on a tie); independent-max is JSONL/research\n\
	   --path-constraint <no-node-revisit|no-edge-revisit|both>\n\
	                                              MOVE path uniqueness (default: no-edge-revisit)\n\
	   --no-repeated-edge <on|off>                Alias for path-constraint edge/node\n\
	   -h, --help                                 Print help\n"
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{BAG_SIZE_DEFAULT, SCORE_TARGET_DEFAULT};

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
		assert_eq!(cfg.turn_mode, crate::game::TurnMode::Single);
	}

	#[test]
	fn parses_turn_mode_two_phase() {
		let cfg = GameConfig::parse(["--turn-mode", "two-phase"]).unwrap();
		assert_eq!(cfg.turn_mode, crate::game::TurnMode::TwoPhase);
		assert_eq!(
			GameConfig::parse(["--turn-mode", "single"]).unwrap().turn_mode,
			crate::game::TurnMode::Single
		);
		assert!(GameConfig::parse(["--turn-mode", "triple"]).is_err());
	}

	#[test]
	fn parses_must_add_soft_default_off() {
		assert_eq!(
			GameConfig::parse(Vec::<&str>::new()).unwrap().rules.must_add,
			crate::game::MustAdd::Off
		);
		let cfg = GameConfig::parse(["--ruleset", "pattern-pairs", "--must-add", "soft"]).unwrap();
		assert_eq!(cfg.rules.must_add, crate::game::MustAdd::Soft);
		assert_eq!(cfg.rules, {
			let mut r = crate::game::RuleSet::pattern_pairs();
			r.must_add = crate::game::MustAdd::Soft;
			r
		});
		assert_eq!(
			GameConfig::parse(["--must-add", "off"]).unwrap().rules.must_add,
			crate::game::MustAdd::Off
		);
		assert!(GameConfig::parse(["--must-add", "hard"]).is_err());
		let two = GameConfig::parse([
			"--ruleset",
			"pattern-pairs",
			"--turn-mode",
			"two-phase",
			"--must-add",
			"soft",
		])
		.unwrap();
		assert_eq!(two.turn_mode, crate::game::TurnMode::TwoPhase);
		assert_eq!(two.rules.must_add, crate::game::MustAdd::Soft);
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
		assert!(!GameConfig::parse(["--ruleset", "capture-d"]).unwrap().skip_setup);
	}

	#[test]
	fn parses_screenshot_from_start() {
		let cfg = GameConfig::parse(["--screenshot", "out.png", "--from-start"]).unwrap();
		assert_eq!(cfg.screenshot.as_deref(), Some(std::path::Path::new("out.png")));
		assert!(cfg.screenshot_from_start);
		assert!(!GameConfig::parse(["--screenshot", "out.png"]).unwrap().screenshot_from_start);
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
	fn parses_stall_rule_flags() {
		let cfg = GameConfig::parse([
			"--no-moves-loses",
			"off",
			"--no-same-piece-twice",
			"always",
			"--color-restricted-hops",
			"on",
			"--hop-weight-cmp",
			"le",
			"--path-constraint",
			"both",
			"--turn-limit",
			"50",
		])
		.unwrap();
		assert!(!cfg.rules.no_moves_loses);
		assert!(!cfg.rules.center_hold_win);
		assert_eq!(cfg.rules.center_hold_n, 5);
		assert_eq!(cfg.rules.no_same_piece_twice, SamePieceTwice::Always);
		assert!(cfg.rules.color_restricted_hops);
		assert_eq!(cfg.rules.hop_weight_cmp, HopWeightCmp::Le);
		assert_eq!(cfg.rules.path_constraint, PathConstraint::Both);
		assert_eq!(cfg.rules.turn_limit, 50);
	}

	#[test]
	fn parses_control_flags() {
		let cfg = GameConfig::parse(["--control-win", "on", "--control-n", "5"]).unwrap();
		assert!(cfg.rules.control_win);
		assert_eq!(cfg.rules.control_n, 5);
		assert_eq!(cfg.rules.control_hold_turns, 1);
		assert!(!cfg.rules.center_hold_win);
	}

	#[test]
	fn parses_endgame_rule() {
		let cascade = GameConfig::parse(["--endgame-rule", "control-cascade"]).unwrap();
		assert_eq!(cascade.rules.endgame_rule, crate::game::EndgameRule::ControlCascade);
		let baseline = GameConfig::parse(["--endgame-rule", "low-value"]).unwrap();
		assert_eq!(baseline.rules.endgame_rule, crate::game::EndgameRule::LowValue);
		assert!(GameConfig::parse(["--endgame-rule", "sudden-death"]).is_err());
	}

	#[test]
	fn parses_cascade_turn_gain() {
		let on = GameConfig::parse(["--cascade-turn-gain", "on"]).unwrap();
		assert!(on.rules.cascade_turn_gain);
		let off = GameConfig::parse(["--cascade-turn-gain", "off"]).unwrap();
		assert!(!off.rules.cascade_turn_gain);
		assert!(GameConfig::parse(["--cascade-turn-gain", "maybe"]).is_err());
	}

	#[test]
	fn parses_cascade_winner_swap_and_opening() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert!(def.rules.cascade_winner_swap);
		assert!(def.rules.ratchet_cascade);
		assert!(def.rules.opening_double);
		let on = GameConfig::parse(["--cascade-winner-swap", "on"]).unwrap();
		assert!(on.rules.cascade_winner_swap);
		assert!(on.rules.ratchet_cascade);
		let off = GameConfig::parse(["--cascade-winner-swap", "off"]).unwrap();
		assert!(!off.rules.cascade_winner_swap);
		let no_cas = GameConfig::parse(["--ratchet-cascade", "off"]).unwrap();
		assert!(!no_cas.rules.ratchet_cascade);
		assert!(GameConfig::parse(["--cascade-winner-swap", "maybe"]).is_err());
		let err = GameConfig::parse(["--extra-turn-action", "swap"]).unwrap_err();
		assert!(err.contains("removed"), "{err}");
		let err = GameConfig::parse(["--extra-convert-mode", "any"]).unwrap_err();
		assert!(err.contains("removed"), "{err}");
		let err = GameConfig::parse(["--center-mismatch", "on"]).unwrap_err();
		assert!(err.contains("removed"), "{err}");
		let open = GameConfig::parse(["--opening-double", "on"]).unwrap();
		assert!(open.rules.opening_double);
		let alias = GameConfig::parse(["--opening", "2-2-1-1"]).unwrap();
		assert!(alias.rules.opening_double);
		let singles = GameConfig::parse(["--opening", "1-1-1-1"]).unwrap();
		assert!(!singles.rules.opening_double);
		assert!(GameConfig::parse(["--opening", "3-3-1-1"]).is_err());
		assert!(GameConfig::parse(["--opening-double", "maybe"]).is_err());
	}

	#[test]
	fn stall_rule_defaults_match_ruleset() {
		let cfg = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(cfg.rules, RuleSet::default());
		assert!(cfg.rules.no_moves_loses);
		assert!(!cfg.rules.center_hold_win);
		assert_eq!(cfg.rules.center_hold_n, 5);
		assert_eq!(cfg.rules.no_same_piece_twice, SamePieceTwice::Off);
		assert!(cfg.rules.color_restricted_hops);
		assert_eq!(cfg.rules.hop_weight_cmp, HopWeightCmp::Le);
		assert!(!cfg.rules.petal_majority_win);
		assert_eq!(cfg.rules.petal_majority_n, 1);
		assert!(cfg.rules.control_win);
		assert_eq!(cfg.rules.control_n, 5);
		assert_eq!(cfg.rules.control_hold_turns, 1);
		assert_eq!(cfg.rules.endgame_rule, crate::game::EndgameRule::ControlCascade);
		assert!(cfg.rules.cascade_turn_gain);
		assert!(cfg.rules.cascade_winner_swap);
		assert!(cfg.rules.ratchet_cascade);
		assert!(cfg.rules.opening_double);
		assert_eq!(cfg.rules.insufficient_tiles_loss, crate::game::InsufficientTilesLoss::Off);
		assert_eq!(cfg.rules.starting_bench_size, 7);
		assert_eq!(cfg.rules.bag_size, crate::game::BAG_SIZE_DEFAULT as u8);
		assert_eq!(cfg.rules.deck_size, DECK_SIZE_DEFAULT as u8);
		assert_eq!(cfg.setup.pick, PickStrategy::Heuristic);
		assert_eq!(cfg.setup.deck_noise, 0);
		assert!(cfg.rules.self_capture_budget);
		assert_eq!(cfg.rules.max_rings, 3);
		assert_eq!(cfg.rules.zag_numer, 1);
		assert_eq!(cfg.rules.ring_count_weights, crate::game::LIVE_RING_COUNT_WEIGHTS);
		assert_eq!(
			cfg.rules.color_drift,
			crate::game::color_drift_diagonal(crate::game::COLOR_DRIFT_DEFAULT)
		);
		assert_eq!(cfg.rules.braid_numer, 1);
		assert_eq!(cfg.rules.bead_numer, 1);
		assert_eq!(cfg.rules.bead_scoring, crate::game::BeadScoring::Independent);
		assert_eq!(cfg.rules.braid_scoring, crate::game::BraidScoring::BraidOnlyExact);
		assert!(cfg.rules.allow_single_braids);
		assert!(!cfg.rules.score_unique_neighbors);
		assert_eq!(cfg.rules.channel_mode, crate::game::ChannelMode::Additive);
		assert_eq!(cfg.rules.capture_mode, crate::game::CaptureMode::LocalClaim);
		assert_eq!(cfg.setup.p1_deck, crate::deck::DeckArchetype::Mixed);
		assert_eq!(cfg.setup.p2_deck, crate::deck::DeckArchetype::Mixed);
		assert_eq!(cfg.rules.dot_percent, crate::game::DOT_PERCENT_DEFAULT);
		assert_eq!(cfg.rules.emblem_weights, crate::game::EmblemWeights::default());
		assert_eq!(cfg.rules.path_constraint, PathConstraint::NoEdgeRevisit);
		assert!(cfg.rules.counted_pass_through);
		assert_eq!(cfg.rules.pass_through_ring_cmp, PassThroughRingCmp::Ge);
		assert_eq!(cfg.rules.zag_mismatch, crate::game::ZagMismatchCount::Sum);
		assert_eq!(cfg.rules.braid_fail_mismatch, crate::game::BraidFailMismatch::One);
		assert_eq!(cfg.rules.swap_mode, crate::game::SwapMode::NormalOnly);
		assert!(cfg.rules.cascade_winner_swap);
		assert!(cfg.rules.opening_double);
		assert_eq!(cfg.rules.objective, crate::game::Objective::Control);
		assert_eq!(cfg.rules.score_target, SCORE_TARGET_DEFAULT);
		assert!(!cfg.rules.unlimited_spawn);
	}

	#[test]
	fn parses_capture_score_objective_and_toggles() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(def.rules.objective, crate::game::Objective::Control);
		let score = GameConfig::parse([
			"--objective",
			"capture-score",
			"--score-target",
			"8",
			"--unlimited-spawn",
			"on",
		])
		.unwrap();
		assert_eq!(score.rules.objective, crate::game::Objective::CaptureScore);
		assert_eq!(score.rules.score_target, 8);
		for gone in [
			"--majority-spawn-bonus",
			"--majority-spawn-set",
			"--capture-cascade",
			"--capture-to-capturer",
		] {
			let err = GameConfig::parse([gone, "on"]).unwrap_err();
			assert!(err.contains("removed"), "{err}");
		}
		assert!(GameConfig::parse(["--mark-capture-routing", "a"])
			.unwrap_err()
			.contains("removed"));
		assert!(score.rules.unlimited_spawn);
		assert!(score.rules.control_win, "control_win flag is unchanged; logic ignores it");
		assert!(!score.rules.control_wins_active());
		let alias = GameConfig::parse(["--objective", "score"]).unwrap();
		assert_eq!(alias.rules.objective, crate::game::Objective::CaptureScore);
		assert!(GameConfig::parse(["--objective", "points"]).is_err());
		assert!(GameConfig::parse(["--score-target", "0"]).is_err());
	}

	#[test]
	fn ruleset_capture_b_is_one_switch() {
		let b = GameConfig::parse(["--ruleset", "capture-b"]).unwrap();
		assert_eq!(b.rules, RuleSet::capture_b());
		assert_eq!(b.rules.objective, crate::game::Objective::CaptureScore);
		assert_eq!(b.rules.score_target, 5);
		assert!(b.rules.unlimited_spawn && b.rules.graveyard);
		assert!(!b.rules.opening_double);
		assert_eq!(b.rules.mark_capture_routing, crate::game::MarkCaptureRouting::B);
		assert!(b.rules.no_immediate_return && b.rules.repetition_ends);
		let tweak =
			GameConfig::parse(["--ruleset", "capture-b", "--repetition-ends", "off"]).unwrap();
		assert!(!tweak.rules.repetition_ends, "later flags override the preset");
		let back = GameConfig::parse(["--ruleset", "capture-b", "--ruleset", "control"]).unwrap();
		assert_eq!(back.rules, RuleSet::default());
		assert!(GameConfig::parse(["--ruleset", "mode-a"]).is_err());
	}

	#[test]
	fn ruleset_capture_c_and_new_toggles_parse() {
		let c = GameConfig::parse(["--ruleset", "capture"]).unwrap();
		assert_eq!(c.rules, RuleSet::capture_e(), "capture = capture-e (t310u)");
		let d = GameConfig::parse(["--ruleset", "capture-d"]).unwrap();
		assert_eq!(d.rules, RuleSet::capture_d(), "capture-d stays explicit");
		let c = GameConfig::parse(["--ruleset", "capture-c"]).unwrap();
		assert_eq!(c.rules, RuleSet::capture_c());
		let t = GameConfig::parse([
			"--ruleset",
			"capture-c",
			"--strict-suicide-add",
			"on",
			"--no-return-turns",
			"2",
			"--mark-capture-routing",
			"shared",
		])
		.unwrap();
		assert!(t.rules.strict_suicide_add);
		assert_eq!(t.rules.no_return_turns, 2);
		assert_eq!(t.rules.mark_capture_routing, crate::game::MarkCaptureRouting::Shared);
		assert!(GameConfig::parse(["--no-return-turns", "x"]).is_err());
	}

	#[test]
	fn ruleset_capture_e_and_f_parse() {
		let e = GameConfig::parse(["--ruleset", "capture-e"]).unwrap();
		assert_eq!(e.rules, crate::game::RuleSet::capture_e());
		assert_eq!(e.rules.mark_capture_routing, crate::game::MarkCaptureRouting::E);
		let f1 = GameConfig::parse(["--ruleset", "capture-f1"]).unwrap();
		assert_eq!(f1.rules, crate::game::RuleSet::capture_f1());
		let f2 = GameConfig::parse(["--mark-capture-routing", "f2"]).unwrap();
		assert_eq!(f2.rules.mark_capture_routing, crate::game::MarkCaptureRouting::F2);
		let tweak =
			GameConfig::parse(["--ruleset", "capture-d", "--mark-capture-routing", "e"]).unwrap();
		assert_eq!(tweak.rules, crate::game::RuleSet::capture_e(), "later flag overrides routing");
		let ext =
			GameConfig::parse(["--ruleset", "capture-e", "--channel-mode", "extremum"]).unwrap();
		assert_eq!(ext.rules.channel_mode, crate::game::ChannelMode::Extremum);
		assert_eq!(ext.rules.mark_capture_routing, crate::game::MarkCaptureRouting::E);
		assert_eq!(ext.rules.score_target, crate::game::CAPTURE_B_SCORE_TARGET);
		assert_eq!(ext.rules.objective, crate::game::Objective::CaptureScore);
		let mut expect = crate::game::RuleSet::capture_e();
		expect.channel_mode = crate::game::ChannelMode::Extremum;
		assert_eq!(ext.rules, expect, "extremum is the only capture-e field that changes");
	}

	#[test]
	fn ruleset_capture_simple_and_color_cap_parse() {
		let s = GameConfig::parse(["--ruleset", "capture-simple"]).unwrap();
		assert_eq!(s.rules, crate::game::RuleSet::capture_simple());
		assert_eq!(s.rules.channel_mode, crate::game::ChannelMode::Extremum);
		assert_eq!(s.rules.bench_color_ring_cap, crate::game::CAPTURE_SIMPLE_COLOR_RING_CAP);
		assert_eq!(s.rules.bench_ring_cap, crate::game::CAPTURE_C_BENCH_RING_CAP);
		assert_eq!(s.rules.mark_capture_routing, crate::game::MarkCaptureRouting::E);
		let e = GameConfig::parse(["--ruleset", "capture-e"]).unwrap();
		assert_eq!(e.rules, crate::game::RuleSet::capture_e());
		assert_eq!(e.rules.channel_mode, crate::game::ChannelMode::Additive);
		assert_eq!(e.rules.bench_color_ring_cap, 0);
		let deck = GameConfig::parse([
			"--ruleset",
			"capture-e",
			"--bench-color-ring-cap",
			"5",
			"--bench-ring-cap",
			"17",
		])
		.unwrap();
		assert_eq!(deck.rules.bench_color_ring_cap, 5);
		assert_eq!(deck.rules.bench_ring_cap, 17);
		assert_eq!(deck.rules.channel_mode, crate::game::ChannelMode::Additive);
		let zero =
			GameConfig::parse(["--ruleset", "capture-simple", "--bench-color-ring-cap", "0"])
				.unwrap();
		assert_eq!(zero.rules.bench_color_ring_cap, 0);
		assert_eq!(zero.rules.channel_mode, crate::game::ChannelMode::Extremum);
		let back =
			GameConfig::parse(["--ruleset", "capture-simple", "--ruleset", "capture-e"]).unwrap();
		assert_eq!(back.rules, crate::game::RuleSet::capture_e(), "later preset resets simple");
		assert!(GameConfig::parse(["--bench-cost-cap", "22"]).unwrap_err().contains("cost cap"));
	}

	#[test]
	fn ruleset_pattern_pairs_is_capture_simple_with_pattern_objective() {
		let cfg = GameConfig::parse(["--ruleset", "pattern-pairs"]).unwrap();
		assert_eq!(cfg.rules, crate::game::RuleSet::pattern_pairs());
		assert_eq!(cfg.rules.objective, crate::game::Objective::Pattern);
		assert!(!cfg.rules.is_capture_score());
		assert_eq!(cfg.turn_mode, crate::game::TurnMode::Single);
		assert_eq!(cfg.rules.channel_mode, crate::game::ChannelMode::Extremum);
		assert_eq!(cfg.rules.pattern_finish, crate::game::PatternFinish::Instant);
		let two =
			GameConfig::parse(["--ruleset", "pattern-pairs", "--turn-mode", "two-phase"]).unwrap();
		assert_eq!(two.turn_mode, crate::game::TurnMode::TwoPhase);
		assert_eq!(two.rules, crate::game::RuleSet::pattern_pairs());
		let hold =
			GameConfig::parse(["--ruleset", "pattern-pairs", "--pattern-finish", "hold"]).unwrap();
		assert_eq!(hold.rules.pattern_finish, crate::game::PatternFinish::Hold);
		assert_eq!(hold.turn_mode, crate::game::TurnMode::Single);
		let dbl = GameConfig::parse([
			"--ruleset",
			"pattern-pairs",
			"--pattern-finish",
			"double",
			"--turn-mode",
			"two-phase",
		])
		.unwrap();
		assert_eq!(dbl.rules.pattern_finish, crate::game::PatternFinish::Double);
		assert_eq!(dbl.turn_mode, crate::game::TurnMode::TwoPhase);
		let back = GameConfig::parse(["--ruleset", "pattern-pairs", "--ruleset", "capture-simple"])
			.unwrap();
		assert_eq!(back.rules, crate::game::RuleSet::capture_simple());
		assert_eq!(crate::game::RuleSet::default().objective, crate::game::Objective::Control);
		assert_eq!(
			crate::game::RuleSet::capture_e().objective,
			crate::game::Objective::CaptureScore
		);
		assert_eq!(
			crate::game::RuleSet::pattern_pairs().pattern_finish,
			crate::game::PatternFinish::Instant
		);
	}

	#[test]
	fn ruleset_pattern_book_default_and_overrides() {
		use crate::pattern_catalog::PatternBook;
		let cfg = GameConfig::parse(["--ruleset", "pattern-book"]).unwrap();
		assert_eq!(cfg.rules, crate::game::RuleSet::pattern_book());
		assert_eq!(cfg.rules.objective, crate::game::Objective::Pattern);
		assert_eq!(cfg.rules.pattern_book.unwrap().id(), "constellation,crescent,twins");
		assert!(!cfg.rules.pattern_book_random);
		let shuffled = GameConfig::parse([
			"--ruleset",
			"pattern-book",
			"--pattern-book",
			"twins,crescent,constellation",
		])
		.unwrap();
		assert_eq!(shuffled.rules.pattern_book.unwrap(), PatternBook::default_book());
		let chall = GameConfig::parse([
			"--ruleset",
			"pattern-book",
			"--pattern-book",
			"bridge,constellation,wheel",
		])
		.unwrap();
		assert_eq!(chall.rules.pattern_book.unwrap(), PatternBook::challenger());
		let rnd = GameConfig::parse([
			"--ruleset",
			"pattern-book",
			"--pattern-book",
			"random",
			"--seed",
			"1",
		])
		.unwrap();
		assert!(!rnd.rules.pattern_book_random, "UI parse freezes random before draft");
		assert_eq!(rnd.rules.pattern_book.unwrap(), crate::pattern_catalog::select_random_book(1));
		assert!(GameConfig::parse([
			"--ruleset",
			"pattern-book",
			"--pattern-book",
			"crescent,twins"
		])
		.is_err());
		let alias = GameConfig::parse([
			"--ruleset",
			"pattern-book",
			"--pattern-book",
			"crescent,twins,cross",
		])
		.unwrap();
		assert_eq!(alias.rules.pattern_book.unwrap(), PatternBook::default_book());
		assert!(GameConfig::parse([
			"--ruleset",
			"pattern-book",
			"--pattern-book",
			"crescent,constellation,cross"
		])
		.is_err());
		assert!(GameConfig::parse([
			"--ruleset",
			"pattern-book",
			"--pattern-book",
			"moon,twins,crown"
		])
		.is_err());
		let back =
			GameConfig::parse(["--ruleset", "pattern-book", "--ruleset", "pattern-pairs"]).unwrap();
		assert_eq!(back.rules, crate::game::RuleSet::pattern_pairs());
		assert!(back.rules.pattern_book.is_none());
	}

	#[test]
	fn parses_self_capture_penalty() {
		let def = GameConfig::parse(["--ruleset", "capture-b"]).unwrap();
		assert_eq!(def.rules.self_capture_penalty, crate::game::SelfCapturePenalty::Off);
		let mp =
			GameConfig::parse(["--ruleset", "capture-b", "--self-capture-penalty", "match-point"])
				.unwrap();
		assert_eq!(mp.rules.self_capture_penalty, crate::game::SelfCapturePenalty::MatchPoint);
		assert!(GameConfig::parse(["--self-capture-penalty", "sometimes"]).is_err());
	}

	#[test]
	fn parses_zag_mismatch() {
		let sum = GameConfig::parse(["--zag-mismatch", "sum"]).unwrap();
		assert_eq!(sum.rules.zag_mismatch, crate::game::ZagMismatchCount::Sum);
		let max = GameConfig::parse(["--zag-mismatch", "max"]).unwrap();
		assert_eq!(max.rules.zag_mismatch, crate::game::ZagMismatchCount::Max);
		let err = GameConfig::parse(["--zag-mismatch", "collapsed"]).unwrap_err();
		assert!(err.contains("zag-mismatch"));
		let err = GameConfig::parse(["--zag-mismatch", "directional"]).unwrap_err();
		assert!(err.contains("zag-mismatch"));
	}

	#[test]
	fn parses_single_braids_and_rejects_removed_scoring_flags() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(def.rules.braid_scoring, crate::game::BraidScoring::BraidOnlyExact);
		assert!(!def.rules.score_unique_neighbors);
		assert!(def.rules.allow_single_braids);
		let gone = GameConfig::parse(["--braid-exact", "on"]).unwrap_err();
		assert!(gone.contains("unknown argument") || gone.contains("--braid-exact"), "{gone}");
		let err = GameConfig::parse(["--braid-scoring", "braid-only-match"]).unwrap_err();
		assert!(err.contains("removed"), "{err}");
		let singles = GameConfig::parse(["--single-braids", "off"]).unwrap();
		assert!(!singles.rules.allow_single_braids);
		let once = GameConfig::parse(["--link-once", "on"]).unwrap_err();
		assert!(once.contains("removed"), "{once}");
		let fail = GameConfig::parse(["--braid-fail-mismatch", "sum"]).unwrap_err();
		assert!(fail.contains("removed"), "{fail}");
	}

	#[test]
	fn parses_counted_pass_through() {
		let on = GameConfig::parse(["--counted-pass-through", "on"]).unwrap();
		assert!(on.rules.counted_pass_through);
		let off = GameConfig::parse(["--counted-pass-through", "off"]).unwrap();
		assert!(!off.rules.counted_pass_through);
	}

	#[test]
	fn parses_graph_hops() {
		let on = GameConfig::parse(["--graph-hops", "on"]).unwrap();
		assert!(!on.rules.counted_pass_through);
		let off = GameConfig::parse(["--graph-hops", "off"]).unwrap();
		assert!(off.rules.counted_pass_through);
	}

	#[test]
	fn parses_pass_through_ring_cmp() {
		let ge = GameConfig::parse(["--pass-through-ring-cmp", "ge"]).unwrap();
		assert_eq!(ge.rules.pass_through_ring_cmp, PassThroughRingCmp::Ge);
		let gt = GameConfig::parse(["--pass-through-ring-cmp", "gt"]).unwrap();
		assert_eq!(gt.rules.pass_through_ring_cmp, PassThroughRingCmp::Gt);
		let err = GameConfig::parse(["--pass-through-ring-cmp", "le"]).unwrap_err();
		assert!(err.contains("pass-through-ring-cmp"));
	}

	#[test]
	fn parses_max_rings() {
		let cfg = GameConfig::parse(["--max-rings", "1"]).unwrap();
		assert_eq!(cfg.rules.max_rings, 1);
		let err = GameConfig::parse(["--max-rings", "4"]).unwrap_err();
		assert!(err.contains("max-rings"));
	}

	#[test]
	fn parses_zag_flags() {
		let off = GameConfig::parse(["--zags", "off"]).unwrap();
		assert_eq!(off.rules.zag_numer, 0);
		let chance = GameConfig::parse(["--zag-chance", "0"]).unwrap();
		assert_eq!(chance.rules.zag_numer, 0);
		let on = GameConfig::parse(["--zags", "on"]).unwrap();
		assert_eq!(on.rules.zag_numer, 1);
		let err = GameConfig::parse(["--zag-chance", "8"]).unwrap_err();
		assert!(err.contains("zag-chance"));
	}

	#[test]
	fn parses_braid_flags() {
		let off = GameConfig::parse(["--braids", "off"]).unwrap();
		assert_eq!(off.rules.braid_numer, 0);
		let chance = GameConfig::parse(["--braid-chance", "0"]).unwrap();
		assert_eq!(chance.rules.braid_numer, 0);
		let on = GameConfig::parse(["--braids", "on"]).unwrap();
		assert_eq!(on.rules.braid_numer, 1);
		let three = GameConfig::parse(["--braid-chance", "3"]).unwrap();
		assert_eq!(three.rules.braid_numer, 3);
		let err = GameConfig::parse(["--braid-chance", "8"]).unwrap_err();
		assert!(err.contains("braid-chance"));
	}

	#[test]
	fn parses_bead_flags() {
		let chance = GameConfig::parse(["--bead-chance", "0"]).unwrap();
		assert_eq!(chance.rules.bead_numer, 0);
		let three = GameConfig::parse(["--bead-chance", "3"]).unwrap();
		assert_eq!(three.rules.bead_numer, 3);
		let err = GameConfig::parse(["--bead-chance", "8"]).unwrap_err();
		assert!(err.contains("bead-chance"));
		let gone = GameConfig::parse(["--beads", "off"]).unwrap_err();
		assert!(gone.contains("--beads") || gone.contains("unknown"), "{gone}");
	}

	#[test]
	fn parses_deck_archetypes_and_rejects_removed_channel_flags() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(def.rules.bead_scoring, crate::game::BeadScoring::Independent);
		assert_eq!(def.rules.channel_mode, crate::game::ChannelMode::Additive);
		let err = GameConfig::parse(["--bead-scoring", "shared"]).unwrap_err();
		assert!(err.contains("removed"), "{err}");
		let err = GameConfig::parse(["--independent-channels", "on"]).unwrap_err();
		assert!(err.contains("removed"), "{err}");
		let max = GameConfig::parse(["--channel-mode", "independent-max"]).unwrap();
		assert_eq!(max.rules.channel_mode, crate::game::ChannelMode::IndependentMax);
		let ext = GameConfig::parse(["--channel-mode", "extremum"]).unwrap();
		assert_eq!(ext.rules.channel_mode, crate::game::ChannelMode::Extremum);
		let add = GameConfig::parse(["--channel-mode", "additive"]).unwrap();
		assert_eq!(add.rules.channel_mode, crate::game::ChannelMode::Additive);
		assert!(GameConfig::parse(["--channel-mode", "stacked"])
			.unwrap_err()
			.contains("channel-mode"));
		let decks = GameConfig::parse(["--p1-deck", "braid", "--p2-deck", "bead"]).unwrap();
		assert_eq!(decks.setup.p1_deck, crate::deck::DeckArchetype::BraidHeavy);
		assert_eq!(decks.setup.p2_deck, crate::deck::DeckArchetype::BeadHeavy);
	}

	#[test]
	fn parses_same_deck() {
		let on = GameConfig::parse(["--same-deck", "on"]).unwrap();
		assert!(on.rules.identical_bags);
		assert_eq!(on.rules.deck_size as usize, DECK_SIZE_DEFAULT);
		assert_eq!(on.setup.deck_noise, 0);
		assert_eq!(on.setup.p1_deck, crate::deck::DeckArchetype::Mixed);
		assert_eq!(on.setup.p2_deck, crate::deck::DeckArchetype::Mixed);
		let off = GameConfig::parse(["--same-deck", "off"]).unwrap();
		assert!(!off.rules.identical_bags);
		let bags = GameConfig::parse(["--identical-bags", "off"]).unwrap();
		assert!(!bags.rules.identical_bags);
	}

	#[test]
	fn parses_ring_count_weights() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(def.rules.ring_count_weights, crate::game::LIVE_RING_COUNT_WEIGHTS);
		let custom = GameConfig::parse(["--ring-count-weights", "1,2,3"]).unwrap();
		assert_eq!(custom.rules.ring_count_weights.singles, 1);
		assert_eq!(custom.rules.ring_count_weights.doubles, 2);
		assert_eq!(custom.rules.ring_count_weights.triples, 3);
		let err = GameConfig::parse(["--ring-count-weights", "0,0,0"]).unwrap_err();
		assert!(err.contains("ring-count-weights"));
	}

	#[test]
	fn parses_color_drift_as_rfc_diagonal() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(
			def.rules.color_drift,
			crate::game::color_drift_diagonal(crate::game::COLOR_DRIFT_DEFAULT)
		);
		let forty = GameConfig::parse(["--color-drift", "40"]).unwrap();
		assert_eq!(forty.rules.color_drift, crate::game::color_drift_diagonal(40));
		assert_eq!(crate::game::color_drift_diagonal_value(forty.rules.color_drift), Some(40));
		let err = GameConfig::parse(["--color-drift", "nope"]).unwrap_err();
		assert!(err.contains("color-drift"));
	}

	#[test]
	fn parses_capture_mode() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(def.rules.capture_mode, crate::game::CaptureMode::LocalClaim);
		let local = GameConfig::parse(["--capture-mode", "local-claim"]).unwrap();
		assert_eq!(local.rules.capture_mode, crate::game::CaptureMode::LocalClaim);
		let cascade = GameConfig::parse(["--capture-mode", "cascade"]).unwrap();
		assert_eq!(cascade.rules.capture_mode, crate::game::CaptureMode::Cascade);
		let err = GameConfig::parse(["--capture-mode", "explode"]).unwrap_err();
		assert!(err.contains("capture-mode"));
	}

	#[test]
	fn parses_singles_swap() {
		let def = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(def.rules.swap_mode, crate::game::SwapMode::NormalOnly);
		let off = GameConfig::parse(["--singles-swap", "off"]).unwrap();
		assert_eq!(off.rules.swap_mode, crate::game::SwapMode::Off);
		let on = GameConfig::parse(["--swap-mode", "on"]).unwrap();
		assert_eq!(on.rules.swap_mode, crate::game::SwapMode::On);
		let adj = GameConfig::parse(["--singles-swap", "adjacent-any"]).unwrap();
		assert_eq!(adj.rules.swap_mode, crate::game::SwapMode::On);
		let normal = GameConfig::parse(["--singles-swap", "normal-only"]).unwrap();
		assert_eq!(normal.rules.swap_mode, crate::game::SwapMode::NormalOnly);
		let err = GameConfig::parse(["--singles-swap", "any"]).unwrap_err();
		assert!(err.contains("singles-swap"));
		let gone = GameConfig::parse(["--swap-no-immediate-back", "on"]).unwrap_err();
		assert!(gone.contains("unknown argument"));
	}

	#[test]
	fn parses_starting_bench() {
		let cfg = GameConfig::parse(["--starting-bench", "5"]).unwrap();
		assert_eq!(cfg.rules.starting_bench_size, 5);
		let err = GameConfig::parse(["--starting-bench", "28"]).unwrap_err();
		assert!(err.contains("starting-bench"));
	}

	#[test]
	fn parses_bag_size() {
		let default = GameConfig::parse([] as [&str; 0]).unwrap();
		assert_eq!(default.rules.bag_size, BAG_SIZE_DEFAULT as u8);
		assert_eq!(default.rules.deck_size, DECK_SIZE_DEFAULT as u8);
		let eleven = GameConfig::parse(["--bag-size", "11"]).unwrap();
		assert_eq!(eleven.rules.deck_size, 11);
		assert_eq!(eleven.rules.bag_size, BAG_SIZE_DEFAULT as u8);
		assert_eq!(eleven.rules.starting_bench_size, 7);
		let full = GameConfig::parse(["--bag-size", "27"]).unwrap();
		assert_eq!(full.rules.deck_size, BAG_SIZE as u8);
		assert_eq!(full.rules.bag_size, BAG_SIZE_DEFAULT as u8);
		let err = GameConfig::parse(["--bag-size", "28"]).unwrap_err();
		assert!(err.contains("bag-size"));
		assert!(err.contains("default 27"), "{err}");
		let err = GameConfig::parse(["--bag-size", "0"]).unwrap_err();
		assert!(err.contains("bag-size"));
	}

	#[test]
	fn tokens_are_independent_of_deck_size() {
		let small = GameConfig::parse(["--bag-size", "5"]).unwrap();
		assert_eq!(small.rules.deck_size, 5);
		assert_eq!(small.rules.starting_bench_size, 7);
		let extra = GameConfig::parse(["--deck-size", "11", "--starting-tokens", "12"]).unwrap();
		assert_eq!(extra.rules.deck_size, 11);
		assert_eq!(extra.rules.starting_bench_size, 12);
		let ok = GameConfig::parse(["--bag-size", "11", "--starting-bench", "7"]).unwrap();
		assert_eq!(ok.rules.deck_size, 11);
		assert_eq!(ok.rules.starting_bench_size, 7);
		let dealt = GameConfig::parse(["--bag-size", "7", "--starting-bench", "7"]).unwrap();
		assert_eq!(dealt.rules.deck_size, 7);
	}

	#[test]
	fn parses_starting_tokens_and_deck_size_aliases() {
		let tokens = GameConfig::parse(["--starting-tokens", "5"]).unwrap();
		assert_eq!(tokens.rules.starting_bench_size, 5);
		let deck = GameConfig::parse(["--deck-size", "13"]).unwrap();
		assert_eq!(deck.rules.deck_size, 13);
		assert_eq!(deck.rules.bag_size, BAG_SIZE_DEFAULT as u8);
	}

	#[test]
	fn parses_deck_seed_noise_and_pick() {
		let cfg = GameConfig::parse([
			"--seed",
			"3",
			"--deck-seed",
			"99",
			"--deck-noise",
			"40",
			"--pick",
			"search",
		])
		.unwrap();
		assert_eq!(cfg.seed, 3);
		assert_eq!(cfg.setup.deck_seed, Some(99));
		assert_eq!(cfg.setup.deck_noise, 40);
		assert_eq!(cfg.setup.pick, PickStrategy::Search);
		let inherit = GameConfig::parse(["--seed", "8"]).unwrap();
		assert_eq!(inherit.setup.deck_seed, Some(8));
		let err = GameConfig::parse(["--pick", "random"]).unwrap_err();
		assert!(err.contains("--pick") || err.contains("unknown"));
		let err = GameConfig::parse(["--deck-noise", "101"]).unwrap_err();
		assert!(err.contains("deck-noise"));
	}

	#[test]
	fn parses_self_capture_budget() {
		let on = GameConfig::parse(["--self-capture-budget", "on"]).unwrap();
		assert!(on.rules.self_capture_budget);
		let off = GameConfig::parse(["--self-capture-budget", "off"]).unwrap();
		assert!(!off.rules.self_capture_budget);
	}

	#[test]
	fn parses_dot_chance() {
		let cfg = GameConfig::parse(["--dot-chance", "0"]).unwrap();
		assert_eq!(cfg.rules.dot_percent, 0);
		let cfg = GameConfig::parse(["--dot-chance", "100"]).unwrap();
		assert_eq!(cfg.rules.dot_percent, 100);
		let err = GameConfig::parse(["--dot-chance", "101"]).unwrap_err();
		assert!(err.contains("dot-chance"));
	}

	#[test]
	fn parses_emblem_weights() {
		let cfg = GameConfig::parse(["--emblem-weights", "1,20,0"]).unwrap();
		assert_eq!(cfg.rules.emblem_weights.none, 1);
		assert_eq!(cfg.rules.emblem_weights.crescent, 20);
		assert_eq!(cfg.rules.emblem_weights.zs, 0);
		assert_eq!(cfg.rules.emblem_weights.blocker, 0);
		assert_eq!(cfg.rules.emblem_weights.rosette, 0);
		let five = GameConfig::parse(["--emblem-weights", "200,1,1,1,1"]).unwrap();
		assert_eq!(five.rules.emblem_weights, crate::game::EmblemWeights::default());
		let off = GameConfig::parse(["--emblems", "off"]).unwrap();
		assert_eq!(off.rules.emblem_weights, crate::game::EmblemWeights::off());
		let on = GameConfig::parse(["--emblems", "on"]).unwrap();
		assert_eq!(on.rules.emblem_weights, crate::game::EmblemWeights::default());
		let err = GameConfig::parse(["--emblem-weights", "0,0,0"]).unwrap_err();
		assert!(err.contains("emblem-weights"));
		let err = GameConfig::parse(["--emblem-weights", "0,0,0,0,0"]).unwrap_err();
		assert!(err.contains("emblem-weights"));
		let decks = GameConfig::parse(["--p1-deck", "blocker", "--p2-deck", "rosette"]).unwrap();
		assert_eq!(decks.setup.p1_deck, crate::deck::DeckArchetype::Blocker);
		assert_eq!(decks.setup.p2_deck, crate::deck::DeckArchetype::Rosette);
		let blocks = GameConfig::parse(["--blocker-blocks", "off"]).unwrap();
		assert_eq!(blocks.rules.blocker_blocks, crate::game::BlockerBlocks::Off);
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
