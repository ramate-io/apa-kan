use apa_kan_core::game::{Action, EndReason, Game, GameStatus, Player};
use serde_json::json;
fn line(g: &Game) -> Vec<serde_json::Value> {
	let mut frontier = vec![(g.clone(), vec![])];
	for _ in 0..35 {
		let mut seen = std::collections::HashSet::new();
		let mut candidates = vec![];
		for (game, path) in frontier {
			for a in game.legal_actions() {
				let m = match a {
					Action::Add { bench_index: i, node: n } => {
						json!(["add", i, n, game.bench(game.current_player()).len()])
					}
					Action::Move { from, to } => json!(["move", from, to]),
					Action::Swap { from, to } => json!(["swap", from, to]),
					_ => continue,
				};
				let mut next = game.clone();
				next.apply(a).unwrap();
				if !seen.insert(next.repetition_hash()) {
					continue;
				}
				let mut full = path.clone();
				full.push(m);
				if matches!(next.status(), GameStatus::Won { reason: EndReason::PatternHold, .. }) {
					return full;
				}
				if next.status().is_over() {
					continue;
				}
				let score = [Player::One, Player::Two].map(|p| {
					let b = next.pattern_occupancy(p);
					let masks = next.pattern_set().unwrap().masks(p);
					let best = masks
						.iter()
						.map(|m| {
							((m.bits & b).count_ones() as i32) * 4 - m.bits.count_ones() as i32
						})
						.max()
						.unwrap();
					let sum =
						masks.iter().map(|m| (m.bits & b).count_ones().pow(2)).sum::<u32>() as i32;
					800 * best + sum + 15 * b.count_ones() as i32
				});
				let v = if next.pattern_hold().is_some() {
					1000000
				} else {
					score[0].max(score[1]) * 10 + score[0] + score[1]
				};
				candidates.push((v, next, full));
			}
		}
		candidates.sort_by_key(|c| -c.0);
		frontier = candidates.into_iter().take(45).map(|(_, g, p)| (g, p)).collect();
	}
	panic!("no line")
}
fn main() {
	let mut args = std::env::args().skip(1);
	let entries: Vec<apa_kan_tx::live::CommittedTx> =
		serde_json::from_slice(&std::fs::read(args.next().unwrap()).unwrap()).unwrap();
	let txs: Vec<_> = entries.into_iter().map(|e| e.tx).collect();
	let view: serde_json::Value =
		serde_json::from_slice(&std::fs::read(args.next().unwrap()).unwrap()).unwrap();
	let state = apa_kan_tx::game::replay(view["ledger"]["chain"].as_str().unwrap(), &txs)
		.unwrap()
		.unwrap();
	assert_eq!(serde_json::to_value(state.view()).unwrap(), view);
	assert_eq!(view["v"], 5);
	let game = state.game.unwrap();
	let order = game.setup_record().unwrap();
	let seeds = order.starter_seeds.unwrap();
	let rev = apa_kan_core::deck::starter_decks(game.rules(), [seeds[1], seeds[0]]);
	for i in 0..2 {
		assert_eq!(order.decks[i].len(), 27);
		assert_eq!(order.pick7[i].len(), 7);
		assert_eq!(order.extend[i].len(), 4);
		for (&a, &b) in order.decks[i].iter().zip(&rev[1 - i]) {
			assert_eq!(a, apa_kan_core::game::Tile { owner: a.owner, ..b });
		}
	}
	let route = if args.next().is_some() { line(&game) } else { vec![] };
	println!(
		"{}",
		json!({"moves":game.turn_count(),"nodes":game.board().positions(),"path":route,"status":format!("{:?}",game.status()),"hold":game.pattern_hold().filter(|_|!game.status().is_over()).map(|h|h.masks.iter().map(|m|m.nodes()).collect::<Vec<_>>()),"fifo":game.graveyard(Player::One).len(),"head":view["ledger"]["head"]})
	);
}
