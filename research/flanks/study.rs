//! One deterministic exactplay game, or verify its legal indices and events from stdin.
use apa_kan_core::{
	ai::{Actor, SearchConfig, SearchLimit, Searcher},
	bench_log::TileLog,
	deck::{validate_draft, SetupConfig},
	game::{Game, GameStatus, Player, RuleSet},
	pattern::{Family, PatternMask},
};
use rand::{rngs::StdRng, SeedableRng};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn book() -> &'static str {
	static BOOK: std::sync::OnceLock<String> = std::sync::OnceLock::new();
	BOOK.get_or_init(|| std::env::var("STUDY_BOOK").unwrap_or_else(|_| "arc".into()))
}

fn name(f: Family) -> &'static str {
	match f {
		Family::Arc if matches!(book(), "quartet" | "trident") => "bow",
		Family::Diamond if matches!(book(), "quartet" | "trident") => "bulb",
		Family::DoubleTriangle if book() == "trident" => "trident",
		Family::DoubleTriangle => "flanks",
		Family::Arc => book(),
		_ => f.id(),
	}
}

fn shape(m: PatternMask) -> Value {
	json!([name(m.family), m.nodes()])
}

fn main() {
	let args: Vec<_> = std::env::args().collect();
	if args[1] == "inventory" {
		let mut rng = StdRng::seed_from_u64(args[2].parse().unwrap());
		let mut next = 1;
		let pool: Vec<_> = (0..4096)
			.map(|_| {
				TileLog::from_tile(apa_kan_core::game::sample_tile_from_rules(
					Player::One,
					&RuleSet::pattern_maker(),
					&mut next,
					&mut rng,
				))
			})
			.collect();
		println!("{}", json!(pool));
		return;
	}
	let seed: u64 = args[1].parse().unwrap();
	let swapped = args[2].parse::<bool>().unwrap();
	let saved: Option<Value> =
		(args.len() == 4).then(|| serde_json::from_reader(std::io::stdin()).unwrap());
	let inspect = args.get(3).is_some_and(|arg| arg == "inspect");
	let mut frames = Vec::new();
	let audit = inspect && std::env::var_os("STUDY_CAPTURE_AUDIT").is_some();
	let rules = RuleSet::pattern_maker();
	assert!(rules.j7());
	assert_eq!((rules.bench_ring_cap, rules.bench_movement_cap), (22, 22));
	let setup =
		SetupConfig { starter_seeds: Some([seed, seed + 1]), ..SetupConfig::for_seed(seed) };
	let dealt = Game::new_with_setup(rules, seed, setup);
	let mut record = dealt.setup_record().unwrap().clone();
	let constructed = std::env::var_os("STUDY_HANDS");
	if let Some(path) = &constructed {
		let hands: [Vec<TileLog>; 2] =
			serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
		let mut ids = BTreeSet::new();
		for (i, hand) in hands.iter().enumerate() {
			let tiles: Vec<_> = hand
				.iter()
				.map(|log| {
					let tile = log.to_tile().unwrap();
					assert_eq!(tile.owner.index(), i);
					assert!(ids.insert(tile.id));
					assert_eq!(&TileLog::from_tile(tile), log);
					tile
				})
				.collect();
			assert_eq!(tiles.len(), 11);
			record.pick7[i] = tiles[..7].to_vec();
			record.extend[i] = tiles[7..].to_vec();
			record.decks[i] = tiles;
		}
		record.starter_seeds = None;
	}
	if swapped {
		for pair in [&mut record.decks, &mut record.pick7, &mut record.extend] {
			pair.swap(0, 1);
			for p in [Player::One, Player::Two] {
				for t in &mut pair[p.index()] {
					t.owner = p;
				}
			}
		}
		record.starter_seeds = record.starter_seeds.map(|[a, b]| [b, a]);
	}
	let mut g = Game::from_setup_record(rules, seed, record);
	let flanks = std::env::var_os("STUDY_FLANKS").is_some();
	let expected = match (flanks, book()) {
		(true, "arc") => 5,
		(false, "arc") => 14,
		(false, "quartet" | "trident") => 5,
		(false, "scythe" | "rim" | "cudgel") => 10,
		_ => panic!("invalid study book"),
	};
	let hands = [Player::One, Player::Two].map(|p| {
		let masks = g.pattern_set().unwrap().masks(p);
		let total = match book() {
			"quartet" => 20,
			"trident" => 24,
			_ => 16 + expected,
		};
		assert_eq!(masks.len(), total);
		let target = if flanks { Family::DoubleTriangle } else { Family::Arc };
		assert_eq!(masks.iter().filter(|m| m.family == target).count(), expected);
		assert_eq!(g.bench(p).len(), 11);
		validate_draft(&rules, g.bench(p), &[]).unwrap();
		g.bench(p).iter().copied().map(TileLog::from_tile).collect::<Vec<_>>()
	});
	if std::env::var_os("STUDY_CHECK").is_some() {
		println!("{}", json!(hands));
		return;
	}
	let mut bots = [(); 2].map(|_| Searcher::with_config(SearchConfig::exactplay()));
	let mut rng = StdRng::seed_from_u64(seed);
	let mut turns = vec![];
	while !g.status().is_over() {
		assert!(turns.len() < rules.turn_limit as usize);
		let p = g.current_player();
		let legal = g.legal_actions();
		let idx = match &saved {
			Some(log) => log["turns"][turns.len()]["idx"].as_u64().unwrap() as usize,
			None => {
				let a = bots[p.index()].choose_with(
					&g,
					Actor::Minimax,
					&mut rng,
					SearchLimit::Work { nodes: 33000, iters: 650 },
				);
				legal.iter().position(|&x| x == a).unwrap()
			}
		};
		let finishes = g.pattern_legal_finishes();
		let offers: BTreeSet<_> = finishes.iter().map(|(_, m)| name(m.family)).collect();
		if inspect {
			// Count replies separately for each specific claim, even in a fork.
			let lines: Vec<_> = finishes
				.iter()
				.map(|&(action, m)| {
					let mut child = g.clone();
					child.apply(action).unwrap();
					let replies = child.legal_actions();
					let breaks = replies
						.iter()
						.filter(|&&reply| {
							let mut end = child.clone();
							end.apply(reply).unwrap();
							!m.is_subset_of(end.pattern_occupancy(p))
						})
						.count();
					json!({"action":format!("{action:?}"),"mask":shape(m),"breaks":breaks,"replies":replies.len()})
				})
				.collect();
			let occ = [Player::One, Player::Two].map(|side| g.pattern_occupancy(side));
			frames.push(json!({"occ":occ,"lines":lines}));
		}
		let near: BTreeSet<_> = g.pattern_threats(p).iter().map(|t| name(t.mask.family)).collect();
		let a = legal[idx];
		if audit {
			let mut options = vec![];
			for (index, &action) in legal.iter().enumerate() {
				let mut child = g.clone();
				let outcome = child.apply(action).unwrap();
				let nodes: Vec<_> =
					outcome.removals.iter().filter(|r| r.tile.owner != p).map(|r| r.node).collect();
				if !nodes.is_empty() {
					options.push(json!([index, nodes, child.pattern_occupancy(p)]));
				}
			}
			frames.last_mut().unwrap()["captures"] = json!(options);
		}
		let outcome = g.apply(a).unwrap();
		if audit {
			frames.last_mut().unwrap()["after"] =
				json!([Player::One, Player::Two].map(|side| g.pattern_occupancy(side)));
		}
		for bot in &mut bots {
			bot.advance(&g);
		}
		let armed: Vec<_> = g
			.pattern_hold()
			.into_iter()
			.flat_map(|h| h.masks.iter().copied().map(shape))
			.collect();
		turns.push(json!({"p":p.index()+1,"idx":idx,"action":format!("{a:?}"),"legal":legal.len(),
            "near":near,"offers":offers,"armed":armed,"state":g.repetition_hash(),
            "captures":outcome.removals.iter().filter(|r|r.tile.owner!=p).count(),
            "gains":outcome.flips.iter().filter(|f|f.to_owner==p).count()}));
	}
	let (winner, reason) = match g.status() {
		GameStatus::Won { winner, reason } => (winner.index() + 1, reason),
		GameStatus::Draw { reason } => (0, reason),
		_ => unreachable!(),
	};
	let hits: Vec<_> = g
		.pattern_report()
		.into_iter()
		.flat_map(|r| r.hits.iter().map(|h| shape(h.mask)))
		.collect();
	let mut result = json!({"seed":seed,"swapped":swapped,"flanks":flanks,"hands":hands,
        "turns":turns,"winner":winner,"reason":format!("{reason:?}"),"hits":hits});
	if book() != "arc" {
		result["book"] = json!(book());
	}
	if let Some(log) = saved {
		assert_eq!(result, log);
		if inspect {
			let masks = [Player::One, Player::Two].map(|side| {
				g.pattern_set()
					.unwrap()
					.masks(side)
					.iter()
					.copied()
					.map(shape)
					.collect::<Vec<_>>()
			});
			let centers: Vec<_> = g.board().circles().iter().map(|c| c.center).collect();
			println!(
				"{}",
				json!({"frames":frames,"masks":masks,"positions":g.board().positions(),"circles":centers})
			);
		}
	} else {
		println!("{result}");
	}
}
