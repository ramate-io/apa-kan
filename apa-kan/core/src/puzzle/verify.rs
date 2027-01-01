//! Exhaustive proofs for the introductory tracks. Test-only, through par.
#![allow(clippy::unwrap_used)]

use super::*;
use std::collections::HashMap;

mod course;
mod first_steps;
mod one_rule;

fn add(bench_index: usize, node: NodeId) -> Action {
	Action::Add { bench_index, node }
}

fn mv(from: NodeId, to: NodeId) -> Action {
	Action::Move { from, to }
}

fn swap(from: NodeId, to: NodeId) -> Action {
	Action::Swap { from, to }
}

fn game(key: &str) -> Game {
	PuzzleSpec::load(key).unwrap().build_game().unwrap()
}

// Compare actual positions, not just a hash or the set of occupied goals.
// A captured tile may be back in hand while its return window still runs.
// These boards have no patrol memory, opening debt or timeouts through par.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Position {
	tiles: Vec<(NodeId, Tile)>,
	hands: [Vec<Tile>; 2],
	left: Vec<(u32, NodeId, u32)>,
	player: Player,
	over: bool,
	won: bool,
}

impl From<&Game> for Position {
	fn from(g: &Game) -> Self {
		Self {
			tiles: g.tiles().collect(),
			hands: [Player::One, Player::Two].map(|p| g.bench(p).to_vec()),
			left: g.left_node_records().collect(),
			player: g.current_player(),
			over: g.status().is_over(),
			won: is_puzzle_win(g.status()),
		}
	}
}

fn successors(g: &Game) -> impl Iterator<Item = (Action, Game)> + '_ {
	g.legal_actions().into_iter().map(|a| {
		assert!(matches!(
			a,
			Action::Add { .. } | Action::Move { .. } | Action::Swap { .. } | Action::Claim { .. }
		));
		let mut child = g.clone();
		child.apply(a).unwrap();
		(a, child)
	})
}

// Expand a position just once at its earliest depth. Keep *all* shortest
// prefixes reaching it at that depth, including either initiator of a SWAP.
fn verify(key: &str, route: &[Action]) -> Vec<Vec<Action>> {
	let spec = PuzzleSpec::load(key).unwrap();
	let mut witness = game(key);
	assert_eq!(spec.par, Some(route.len() as u32));
	assert!(route.len() < witness.rules().turn_limit as usize);
	assert!(spec.opponents.iter().all(|o| o.kind == opponents::Kind::Fixed));
	let initial = Position::from(&witness);
	let mut layer = HashMap::from([(initial, (witness.clone(), vec![Vec::new()]))]);
	let mut seen = HashSet::new();
	let mut raw = Vec::new();
	let mut choices = Vec::new();
	for &action in route {
		let options: Vec<_> = successors(&witness).collect();
		raw.push(options.len());
		choices.push(options.iter().map(|(_, g)| Position::from(g)).collect::<HashSet<_>>().len());
		witness = options
			.into_iter()
			.find(|(a, _)| *a == action)
			.unwrap_or_else(|| panic!("{key}: illegal {action:?}"))
			.1;

		seen.extend(layer.keys().cloned());
		let mut next = HashMap::new();
		for (position, (g, paths)) in layer {
			assert!(!position.won, "{key}: shorter solution {:?}", paths[0]);
			for (a, child) in successors(&g) {
				let p = Position::from(&child);
				if !seen.contains(&p) {
					let (_, routes) = next.entry(p).or_insert_with(|| (child, Vec::new()));
					routes.extend(paths.iter().map(|path| {
						let mut extended = path.clone();
						extended.push(a);
						extended
					}));
				}
			}
		}
		layer = next;
	}
	let states = seen.len() + layer.len();
	let wins: Vec<_> = layer
		.into_iter()
		.filter(|(p, _)| p.won)
		.flat_map(|(_, (_, paths))| paths)
		.collect();
	assert!(is_puzzle_win(witness.status()) && wins.iter().any(|p| p == route), "{key}");
	println!(
		"{key}: sites={} hand={} par={} shortest={} raw={raw:?} choices={choices:?} forks={} states={states}",
		witness.board().node_count(), spec.hand.len(), route.len(), wins.len(),
		choices.iter().filter(|&&n| n > 1).count()
	);
	wins
}

fn can_finish(g: &Game, remaining: u32) -> bool {
	is_puzzle_win(g.status())
		|| (remaining > 0 && successors(g).any(|(_, next)| can_finish(&next, remaining - 1)))
}

#[test]
fn peacock_patrol_tips_a_tied_single_over_defense() {
	let mut g = game("plume");
	g.apply(add(4, 1)).unwrap();
	g.apply(add(1, 0)).unwrap();
	let green = g.bench(Player::One)[0];
	let result = g.apply(add(0, 3)).unwrap();
	assert_eq!(g.last_bot_moves(), &[(17, 10)]);
	let r = &result.removals[0];
	assert_eq!((r.tile, r.node, r.matches, r.mismatches), (green, 3, 1, 2));
	assert!(g.bench(Player::One).contains(&green));
}
