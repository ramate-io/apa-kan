//! Replay-only diagnostics. A pending Hold belongs to one completed claiming
//! turn, regardless of how many of its masks survive the reply.
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

use crate::bench_log::{self, GameLog};
use crate::h2h::{self, LIMIT};
use crate::{bits_to_nodes, Action, EndReason, Game, GameStatus, PatternMask, Player, RuleSet};

#[derive(Default, Serialize)]
pub struct Metrics {
	pub seed: u64,
	pub turns: u32,
	pub winner: Option<u8>,
	pub reason: String,
	pub families: Vec<String>,
	pub hits: Vec<String>,
	pub collections: [String; 2],
	pub masks: String,
	pub eligible: [usize; 2],
	pub claims: usize,
	pub answered: usize,
	pub broken: usize,
	pub breakable: usize,
	pub no_reply: usize,
	pub occupancy: Vec<usize>,
	pub outside: Vec<usize>,
	pub moves_available: usize,
	pub move_options: usize,
	pub free_turns: usize,
	pub moves_played: usize,
	pub unsupported: usize,
	pub owned: usize,
	pub shared_positions: usize,
	pub shared_cores: usize,
	pub legal_shared_positions: usize,
	pub legal_shared_cores: usize,
	pub repeated_starts: usize,
	pub max_no_removal: usize,
	pub captures: usize,
	pub self_captures: usize,
	pub depth_sum: usize,
	pub depth_zero: usize,
	pub truncated: u32,
	pub nodes: u64,
	pub locked: Option<Value>,
}

/// A core is a fully owned triple in eligible masks of different families.
/// Verify distinct legal actions that *actually arm* those masks (a reply
/// remains available). Geometry alone need not imply a legal continuation.
fn shared_cores(game: &Game, m: &mut Metrics) -> Vec<Value> {
	let p = game.current_player();
	let occ = game.pattern_occupancy(p);
	let mut cores = BTreeMap::<u32, BTreeSet<_>>::new();
	for mask in game.pattern_set().into_iter().flat_map(|set| set.masks(p)) {
		let sites = bits_to_nodes(mask.bits & occ);
		for i in 0..sites.len() {
			for j in i + 1..sites.len() {
				for k in j + 1..sites.len() {
					let triple = crate::nodes_to_bits(&[sites[i], sites[j], sites[k]]);
					cores.entry(triple).or_default().insert(mask.family.id());
				}
			}
		}
	}
	cores.retain(|_, families| families.len() > 1);
	if cores.is_empty() {
		return Vec::new();
	}
	m.shared_positions += 1;
	m.shared_cores += cores.len();
	let finishes = game.pattern_legal_finishes();
	let mut verified = false;
	let mut rows = Vec::new();
	for (triple, families) in cores {
		let options: Vec<_> =
			finishes.iter().filter(|(_, mask)| mask.bits & triple == triple).collect();
		let pair = options.iter().find_map(|a| {
			options.iter().find(|b| a.0 != b.0 && a.1.family != b.1.family).map(|b| [a, b])
		});
		if pair.is_some() {
			m.legal_shared_cores += 1;
			verified = true;
		}
		let witnesses=pair.map(|pair|pair.map(|(action,mask)|json!({"action":format!("{action:?}"),"family":mask.family.id(),"sites":mask.nodes()})));
		rows.push(json!({"sites":bits_to_nodes(triple),"families":families,"witnesses":witnesses}));
	}
	m.legal_shared_positions += usize::from(verified);
	rows
}

fn lockout(game: &Game) -> Value {
	let p = game.current_player();
	let home = game.team_spawn_zone(p);
	let open: Vec<_> = home.iter().copied().filter(|&n| game.tile_at(n).is_none()).collect();
	let add = if game.bench(p).is_empty() {
		"empty_bench"
	} else if open.is_empty() {
		"home_full"
	} else if open
		.iter()
		.all(|&n| (0..game.bench(p).len()).all(|i| game.add_is_banned_suicide(i, n)))
	{
		"suicide"
	} else {
		"other"
	};
	let mut blockers = BTreeMap::new();
	for (node, tile) in game.tiles().filter(|(_, t)| t.owner == p) {
		let cause = if !game.move_is_supported(node, tile) {
			"unsupported"
		} else if game.destinations(node).is_empty() {
			"no_path"
		} else {
			"restricted"
		};
		*blockers.entry(cause).or_insert(0) += 1;
	}
	json!({"player":p.index()+1,"add":add,"bench":game.bench(p).len(),"move":blockers,"fifo":game.graveyard(p).len(),"home_open":open})
}

fn snapshot(game: &Game, m: &mut Metrics) {
	m.occupancy.push(game.tiles().count());
	m.outside
		.push(game.tiles().filter(|(n, t)| !game.team_spawn_zone(t.owner).contains(n)).count());
}

fn check_masks(game: &Game, player: Player, before: &[PatternMask]) -> Result<(), String> {
	let surviving: Vec<_> = before
		.iter()
		.filter(|mask| mask.is_subset_of(game.pattern_occupancy(player.other())))
		.copied()
		.collect();
	if !surviving.is_empty() {
		let report = game.pattern_report().ok_or("surviving Hold missing report")?;
		let winner = player.other();
		if game.status() != (GameStatus::Won { winner, reason: EndReason::PatternHold })
			|| report.winner != Some(winner)
			|| report.hits.iter().any(|h| h.player != winner)
			|| !report.hits.iter().map(|h| h.mask).eq(surviving)
		{
			return Err("winner or surviving masks differ".into());
		}
	} else {
		if game.pattern_report().is_some()
			|| matches!(game.status(), GameStatus::Won { reason: EndReason::PatternHold, .. })
		{
			return Err("Hold without a surviving mask".into());
		}
		if !matches!(
			game.status(),
			GameStatus::Won { reason: EndReason::Elimination, .. }
				| GameStatus::Draw { reason: EndReason::Elimination }
		) {
			let expected = game.pattern_complete_masks(player);
			if game.pattern_hold().is_some_and(|h| h.player != player)
				|| game.pattern_hold().map_or(&[][..], |h| h.masks.as_slice()) != expected
			{
				return Err("pending masks differ from complete masks".into());
			}
		}
	}
	Ok(())
}

/// Regenerate every deterministic log field. Minimax itself is not rerun:
/// depth and node counts are observations, while totals and truncation
/// (reaching the node budget) are recomputed.
pub fn validate(
	log: &GameLog,
	rules: RuleSet,
	seed: u64,
	mut trace: Option<&mut dyn std::io::Write>,
) -> Result<Metrics, String> {
	let (mut game, mut check) = h2h::validate_opening(log, rules, seed)?;
	let set = game.pattern_set().ok_or("missing pattern set")?;
	let mut m = Metrics {
		seed,
		turns: log.turns,
		winner: log.end.winner,
		reason: log.end.reason.clone().ok_or("no terminal reason")?,
		eligible: [Player::One, Player::Two].map(|p| set.masks(p).len()),
		masks: format!("{:016x}", set.identity()),
		..Metrics::default()
	};
	let mut starts = BTreeSet::new();
	let mut no_removal = 0;
	snapshot(&game, &mut m);
	for (i, rec) in log.actions.iter().enumerate() {
		let action = rec.to_action()?;
		let player = game.current_player();
		let legal = game.legal_actions();
		if !legal.contains(&action) {
			return Err(format!("action {} illegal: {action:?}", i + 1));
		}
		let forced = game.team_opening_forces_add();
		let mut moves = 0;
		for &a in &legal {
			if let Action::Move { from, .. } = a {
				let tile = game.tile_at(from).ok_or("MOVE from empty site")?;
				if game.support_count(from) + 1 < usize::from(tile.weight) {
					return Err("unsupported legal MOVE".into());
				}
				moves += 1;
			}
		}
		let unsupported: Vec<_> = game
			.tiles()
			.filter(|(n, t)| t.owner == player && !game.move_is_supported(*n, *t))
			.map(|(n, _)| n)
			.collect();
		if !forced {
			m.free_turns += 1;
			m.owned += game.board_count(player);
			m.unsupported += unsupported.len();
			m.moves_available += usize::from(moves > 0);
			m.move_options += moves;
		}
		let hash = game.repetition_hash();
		m.repeated_starts += usize::from(!starts.insert(hash));
		let cores = shared_cores(&game, &mut m);
		let before = game.pattern_hold().map(|h| h.masks.clone()).unwrap_or_default();
		let defenses = game.pattern_hold_break_actions();
		let piece = bench_log::piece_for_action(&game, action);
		let partner = bench_log::partner_for_action(&game, action);
		let outcome = game.apply(action).map_err(|e| format!("action {}: {e}", i + 1))?;
		if !game.last_turn_completed() || game.turn_count() as usize != i + 1 {
			return Err("incomplete player action".into());
		}
		check_masks(&game, player, &before)?;
		if !before.is_empty() {
			m.answered += 1;
			m.breakable += usize::from(!defenses.is_empty());
			let broken = game.pattern_report().is_none();
			if broken != defenses.contains(&action) {
				return Err("Hold defense mismatch".into());
			}
			m.broken += usize::from(broken);
		}
		if game.pattern_hold().is_some() {
			m.claims += 1;
			m.no_reply += usize::from(game.status().is_over());
		}
		check.push_action_partner(action, piece, partner, &outcome, &game);
		let rebuilt = check.actions.last_mut().ok_or("missing action")?;
		rebuilt.mm_depth = rec.mm_depth;
		rebuilt.search_nodes = rec.search_nodes;
		rebuilt.search_truncated = LIMIT.nodes().is_some_and(|n| rec.search_nodes >= n);
		if rebuilt != rec {
			return Err(format!("action {} diverges: {rebuilt:?} vs {rec:?}", i + 1));
		}
		m.depth_sum += usize::from(rec.mm_depth);
		m.depth_zero += usize::from(rec.mm_depth == 0);
		m.moves_played += usize::from(matches!(action, Action::Move { .. }));
		m.captures += usize::from(rec.capture);
		m.self_captures += usize::from(rec.self_capture);
		no_removal = if outcome.removals.is_empty() { no_removal + 1 } else { 0 };
		m.max_no_removal = m.max_no_removal.max(no_removal);
		snapshot(&game, &mut m);
		if let Some(writer) = trace.as_deref_mut() {
			let board: Vec<_> =
				game.tiles().map(|(node, t)| (node, t.owner.index() + 1, t.id)).collect();
			let row = json!({"seed":seed,"turn":i+1,"player":player.index()+1,"action":format!("{action:?}"),"legal":legal.len(),"moves":moves,"forced":forced,"unsupported":unsupported,"start_hash":format!("{hash:016x}"),"cores":cores,"breaks":defenses.len(),"break_example":defenses.first().map(|a|format!("{a:?}")),"reply":(!before.is_empty()).then_some(if game.pattern_report().is_some(){"held"}else{"broken"}),"after":board,"armed":rec.pattern_hold_masks,"captures":rec.captures,"flips":rec.flips,"fifo":game.graveyard(player).len(),"bench":[game.bench(Player::One).len(),game.bench(Player::Two).len()],"depth":rec.mm_depth});
			writeln!(writer, "{row}").map_err(|e| e.to_string())?;
		}
	}
	if !game.status().is_over() || m.claims != m.answered + m.no_reply {
		return Err("incomplete game or Hold".into());
	}
	check.finish(&game, None);
	bench_log::assert_same_terminal_status_and_board(log, &game)?;
	if (check.mm_depth_avg - log.mm_depth_avg).abs() < 1e-12 {
		check.mm_depth_avg = log.mm_depth_avg;
	}
	if &check != log {
		return Err(
			"recomputed log differs (check settings, fingerprints, search totals and draft)".into(),
		);
	}
	if m.reason == "locked_out" {
		m.locked = Some(lockout(&game));
	}
	m.hits = log.end.pattern_hits.iter().map(|hit| hit.family.clone()).collect();
	m.families = m.hits.clone();
	m.families.sort();
	m.families.dedup();
	m.collections = [
		log.p1_collection_fp.clone().ok_or("P1 fingerprint")?,
		log.p2_collection_fp.clone().ok_or("P2 fingerprint")?,
	];
	m.truncated = log.search_truncated;
	m.nodes = log.search_nodes_sum;
	Ok(m)
}
