//! Frozen Pattern Maker experiment. Both tools construct their own expectation
//! from the requested cell. The replay never infers the cell from a recording.
use std::path::{Path, PathBuf};

use crate::ai::{SearchConfig, SearchLimit};
use crate::bench_log::{self, GameLog, SetupLog};
use crate::deck::{self, PickStrategy, SetupConfig};
use crate::game::{color_drift_zero, EdgeChannels, RingType, Tile, TileColor, ZagMismatchCount};
use crate::{CaptureRule, Game, PatternBook, Player, RuleSet};

pub const LIMIT: SearchLimit = SearchLimit::Work { nodes: 33_000, iters: 650 };
pub const OPTIONS:&str = "--book classic|developed --capture additive|extremum|reduced-extremum --palette standard|permute --seed N [--games N]";

#[derive(Debug)]
pub struct Batch {
	pub rules: RuleSet,
	pub seed: u64,
	pub games: u32,
	pub jobs: usize,
	pub log: PathBuf,
	pub trace: Option<PathBuf>,
}

impl Batch {
	pub fn parse(mut args: impl Iterator<Item = String>, validate: bool) -> Result<Self, String> {
		let mut options = std::collections::BTreeMap::new();
		while let Some(flag) = args.next() {
			let arg = args.next().ok_or_else(|| format!("missing value after {flag}"))?;
			if options.insert(flag.clone(), arg).is_some() {
				return Err(format!("duplicate {flag}"));
			}
		}
		let mut take = |flag: &str| options.remove(flag).ok_or_else(|| format!("missing {flag}"));
		let book = PatternBook::parse(&take("--book")?)?;
		let capture = CaptureRule::parse(&take("--capture")?)?;
		let mut rules = RuleSet::pattern_maker(book, capture);
		rules.mirror_palette = match take("--palette")?.as_str() {
			"standard" => false,
			"permute" => true,
			_ => return Err("expected standard|permute".into()),
		};
		let seed: u64 = take("--seed")?.parse().map_err(|_| "bad seed")?;
		let log = PathBuf::from(take(if validate { "--log" } else { "--games-log" })?);
		let games = options
			.remove("--games")
			.unwrap_or_else(|| "1".into())
			.parse::<u32>()
			.map_err(|_| "bad games")?;
		let (jobs, trace) = if validate {
			(1, options.remove("--trace").map(PathBuf::from))
		} else {
			(
				options
					.remove("--jobs")
					.unwrap_or_else(|| "1".into())
					.parse::<usize>()
					.map_err(|_| "bad jobs")?,
				None,
			)
		};
		if jobs == 0 || games == 0 || seed.checked_add(u64::from(games) - 1).is_none() {
			return Err("invalid jobs or seed range".into());
		}
		if !options.is_empty() {
			return Err(format!("unsupported flags: {:?}", options.keys()));
		}
		if trace.as_ref() == Some(&log) {
			return Err("trace and log must be different files".into());
		}
		Ok(Self { rules, seed, games, jobs, log, trace })
	}
	pub fn seeds(&self) -> impl Iterator<Item = u64> + '_ {
		(0..self.games).map(|i| self.seed + u64::from(i))
	}
}

/// Reconstruct the search draft as well as the randomized collections. This
/// keeps replay independent of stored picks without rerunning minimax games.
pub fn deal(rules: RuleSet, seed: u64) -> Result<Game, String> {
	let setup = SetupConfig {
		pick: PickStrategy::Search,
		limit: LIMIT,
		p1_search: SearchConfig::exactplay(),
		p2_search: SearchConfig::exactplay(),
		..SetupConfig::same_deck()
	};
	let game = Game::start_with(rules, seed, None, setup)?;
	check_rules(&game, rules)?;
	let record = game.setup_record().ok_or("no draft")?;
	for player in [Player::One, Player::Two] {
		let i = player.index();
		let bench = game.bench(player);
		if record.decks[i].len() != 27
			|| record.pick7[i].len() != 7
			|| record.extend[i].len() != 4
			|| deck::ring_sum(bench) > 17
			|| deck::max_color_rings(bench) > 5
			|| [
				deck::zag_ring_count(bench),
				deck::braid_ring_count(bench),
				deck::bead_ring_count(bench),
			]
			.into_iter()
			.any(|n| n > 6)
		{
			return Err(format!("invalid draft for {player:?}"));
		}
	}
	Ok(game)
}

fn check_rules(game: &Game, rules: RuleSet) -> Result<(), String> {
	if *game.rules() != rules
		|| rules.turn_limit != 200
		|| rules.actions_per_turn != 1
		|| !rules.identical_bags
		|| rules.deck_size != 27
		|| rules.bag_size != 11
		|| rules.zag_numer == 0
		|| rules.zag_mismatch != ZagMismatchCount::Sum
		|| rules.ring_count_weights.label() != "10,3,1"
		|| rules.color_drift != color_drift_zero()
		|| rules.bench_ring_cap != 17
		|| rules.bench_color_ring_cap != 5
		|| !game.graveyard_is_shared()
		|| !game.team_opening_forces_add()
	{
		return Err("effective Pattern Maker rules differ from frozen protocol".into());
	}
	// Probe actual directed contacts, including the neutral 0/0 support case.
	let reduced = rules.capture_rule == CaptureRule::ReducedExtremum;
	let cost = i32::from(!reduced);
	for kind in [RingType::Normal, RingType::Braid] {
		let tile = |id, color| Tile::with_typed_rings(id, Player::One, &[(color, kind)], 1, 1);
		let edge =
			EdgeChannels::between(tile(1, TileColor::Green), tile(2, TileColor::Blue), &rules);
		if edge.resolved(rules.capture_rule) != (0, cost) || edge.supports() != reduced {
			return Err(format!("wrong failure cost or support for {kind:?}: {edge:?}"));
		}
	}
	let a = Tile::with_typed_rings(
		1,
		Player::One,
		&[(TileColor::Orange, RingType::Normal), (TileColor::Blue, RingType::Braid)],
		2,
		1,
	);
	let b = Tile::with_typed_rings(2, Player::One, &[(TileColor::Green, RingType::Braid)], 1, 1);
	let combined = match rules.capture_rule {
		CaptureRule::Additive => (0, 2),
		CaptureRule::Extremum => (0, 1),
		CaptureRule::ReducedExtremum => (0, 0),
	};
	if game.edge_score(a, b) != combined {
		return Err("wrong contact aggregation".into());
	}
	let set = game.pattern_set().ok_or("missing book")?;
	let book = rules.pattern_book.ok_or("missing rule book")?;
	let families = book.families();
	let counts = match book {
		PatternBook::Classic => [28, 12, 5, 10, 4, 5],
		PatternBook::Developed => [24, 12, 5, 5, 4, 5],
	};
	for (p, home) in [(Player::One, [17, 18, 19, 20]), (Player::Two, [5, 6, 7, 8])] {
		if game.team_opening_adds_owed(p) != 3
			|| home.iter().any(|n| !game.team_spawn_zone(p).contains(n))
			|| set
				.masks(p)
				.iter()
				.any(|m| !families.contains(&m.family) || home.iter().any(|&node| m.contains(node)))
			|| families
				.iter()
				.zip(counts)
				.any(|(&f, n)| set.masks(p).iter().filter(|m| m.family == f).count() != n)
		{
			return Err(format!("wrong opening, home or eligible masks for {p:?}"));
		}
	}
	Ok(())
}

pub fn begin(game: &Game) -> GameLog {
	let mut log = GameLog::begin(1, "minimax vs minimax", "minimax", "minimax", 0, "default", game);
	log.budget_nodes = LIMIT.nodes();
	log.budget_iters = LIMIT.iters();
	log.p1_search = SearchConfig::exactplay().label();
	log.p2_search = log.p1_search.clone();
	log
}

/// Return a clean opening and log for recomputing all deterministic fields.
pub fn validate_opening(
	log: &GameLog,
	rules: RuleSet,
	seed: u64,
) -> Result<(Game, GameLog), String> {
	if log.seed != seed || log.rules.to_rules()? != rules {
		return Err(format!("unexpected seed or rules, wanted {seed}"));
	}
	let game = deal(rules, seed)?;
	if log.setup != SetupLog::from_game(&game) {
		return Err("regenerated collections or draft disagree".into());
	}
	let expected = begin(&game);
	Ok((game, expected))
}

pub fn load_logs(path: &Path) -> Result<Vec<GameLog>, String> {
	let bytes =
		std::fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
	if bench_log::path_is_gzip(path) {
		bench_log::decode_jsonl_gz(&bytes)
	} else {
		let text = String::from_utf8(bytes)
			.map_err(|e| format!("{} is not utf-8: {e}", path.display()))?;
		bench_log::decode_jsonl(&text)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn all_effective_cells_and_schema_round_trip() -> Result<(), String> {
		for book in [PatternBook::Classic, PatternBook::Developed] {
			for capture in CaptureRule::ALL {
				for permute in [false, true] {
					let mut rules = RuleSet::pattern_maker(book, capture);
					rules.mirror_palette = permute;
					let game = Game::new(rules, 80300);
					check_rules(&game, rules)?;
					let log = begin(&game);
					let replayed = bench_log::start_from_log(&log)?;
					bench_log::assert_same_terminal(&game, &replayed)?;
					assert_eq!(*replayed.rules(), rules);
					let mut invalid = log;
					invalid.rules.turn_limit = 199;
					assert!(bench_log::start_from_log(&invalid).is_err());
					invalid.rules.turn_limit = 200;
					invalid.pattern_masks_fp = Some("wrong".into());
					assert!(bench_log::start_from_log(&invalid).is_err());
				}
			}
		}
		Ok(())
	}

	#[test]
	fn seed_prefix_and_rejected_overrides() -> Result<(), String> {
		let parse = |extra: &str| {
			Batch::parse(format!("--book developed --capture extremum --palette permute --seed 60300 --games 3 --games-log g.gz {extra}").split_whitespace().map(String::from),false)
		};
		let batch = parse("--jobs 2")?;
		assert_eq!(batch.seeds().collect::<Vec<_>>(), [60300, 60301, 60302]);
		assert!(batch.rules.mirror_palette);
		assert!(parse("--games 2").is_err());
		assert!(parse("--budget nodes:20").is_err());
		assert!(parse("--jobs 0").is_err());
		Ok(())
	}
}
