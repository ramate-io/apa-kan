//! Opposing pieces in solo puzzles. Their tiles participate in edge scoring
//! and pass-through just like ordinary dark tiles. Only the patrol may move them.
use std::cmp::Reverse;
use std::collections::VecDeque;

use serde::Deserialize;

use crate::board::NodeId;
use crate::game::{
	Action, CaptureMark, Game, Player, Removal, RingType, TileColor, MAX_COLOR_RINGS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
	Fixed,
	Bot,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opponent {
	pub kind: Kind,
	pub node: NodeId,
	#[serde(alias = "color", deserialize_with = "ring_list")]
	pub colors: Vec<String>,
	pub capture: Option<String>,
	#[serde(default)]
	pub zags: Vec<String>,
	#[serde(default)]
	pub beads: Vec<String>,
	pub emblem: Option<String>,
	#[serde(default = "one")]
	pub dots: u8,
	/// Allowed positions, including the starting node. Empty means unrestricted.
	#[serde(default)]
	pub patrol: Vec<NodeId>,
}

// Keep solo files written with the original single-color field playable.
fn ring_list<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
	#[derive(Deserialize)]
	#[serde(untagged)]
	enum Rings {
		Single(String),
		Multiple(Vec<String>),
	}
	Ok(match Rings::deserialize(d)? {
		Rings::Single(c) => vec![c],
		Rings::Multiple(cs) => cs,
	})
}

fn one() -> u8 {
	1
}

#[derive(Clone, Debug)]
struct Guard {
	tile_id: u32,
	kind: Kind,
	patrol: Vec<NodeId>,
	previous: Option<NodeId>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Opposition {
	guards: Vec<Guard>,
	moves: Vec<(NodeId, NodeId)>,
}

pub(super) fn install(game: &mut Game, pieces: &[Opponent]) -> Result<(), String> {
	if pieces.is_empty() {
		return Ok(());
	}
	if !game.rules().solo {
		return Err("puzzle opponents require solo play".into());
	}
	let mut state = Opposition::default();
	for (index, piece) in pieces.iter().enumerate() {
		let node = piece.node;
		let valid = |n: NodeId| (n as usize) < game.board().node_count() && !game.is_crown_node(n);
		let err = |msg: &str| format!("puzzle opponents[{index}]: {msg}");
		if !valid(node) || game.board().spawns().contains(&node) || game.tile_at(node).is_some() {
			return Err(err("expected a vacant, non-spawn, non-crown starting node"));
		}
		if !(1..=3).contains(&piece.dots) || (piece.kind == Kind::Bot && piece.dots != 1) {
			return Err(err("fixed pieces need 1–3 dots and bots need one dot"));
		}
		if !piece.patrol.is_empty()
			&& (piece.kind != Kind::Bot
				|| !piece.patrol.contains(&node)
				|| !piece.patrol.iter().copied().all(valid))
		{
			return Err(err("a patrol must include the bot and only non-crown board nodes"));
		}
		if !(1..=MAX_COLOR_RINGS as usize).contains(&piece.colors.len()) {
			return Err(err("expected 1–3 ring colors"));
		}
		let mut parts = piece
			.colors
			.iter()
			.map(|c| TileColor::parse(c).map(|color| (color, RingType::Normal)))
			.collect::<Result<Vec<_>, _>>()
			.map_err(|msg| err(&msg))?;
		for (names, ring) in [(&piece.zags, RingType::Zag), (&piece.beads, RingType::Bead)] {
			for name in names {
				let color = TileColor::parse(name).map_err(|msg| err(&msg))?;
				if !parts.iter().any(|&(c, _)| c == color) {
					return Err(err("marked color missing from tile"));
				}
				for (c, kind) in &mut parts {
					if *c == color {
						if *kind != RingType::Normal && *kind != ring {
							return Err(err("conflicting ring types"));
						}
						*kind = ring;
					}
				}
			}
		}
		let emblem = crate::game::Emblem::parse(piece.emblem.as_deref().unwrap_or("none"))
			.map_err(|msg| err(&msg))?;
		let capture = piece
			.capture
			.as_deref()
			.map(CaptureMark::parse)
			.transpose()
			.map_err(|msg| err(&msg))?
			.unwrap_or_default();
		let tile = game
			.alloc_typed_rings(Player::Two, &parts, parts.len() as u8, piece.dots)
			.with_capture(capture)
			.with_emblem(emblem);
		game.place_tile(node, tile);
		state.guards.push(Guard {
			tile_id: tile.id,
			kind: piece.kind,
			patrol: piece.patrol.clone(),
			previous: None,
		});
	}
	game.opponents = Some(Box::new(state));
	Ok(())
}

impl Game {
	pub fn opponent_kind(&self, node: NodeId) -> Option<Kind> {
		let state = self.opponents.as_ref()?;
		let tile = self.tile_at(node)?;
		state.guards.iter().find(|g| g.tile_id == tile.id).map(|g| g.kind)
	}

	/// Steps taken in response to the last accepted action, in resolution order.
	pub fn last_bot_moves(&self) -> &[(NodeId, NodeId)] {
		self.opponents.as_ref().map_or(&[], |state| state.moves.as_slice())
	}

	/// Bots resolve in the order specified in the puzzle. A later bot sees
	/// the updated occupancy and captures of every earlier bot.
	pub(crate) fn advance_patrols(&mut self, removals: &mut Vec<Removal>) {
		let Some(state) = self.opponents.as_mut() else { return };
		state.moves.clear();
		let n = state.guards.len();
		if self.status().is_over() {
			return;
		}
		for i in 0..n {
			let step = self.opponents.as_ref().and_then(|s| s.guards[i].step(self));
			let Some((from, to)) = step else { continue };
			let Some(tile) = self.clear_tile(from) else { continue };
			self.place_tile(to, tile);
			if let Some(state) = self.opponents.as_mut() {
				state.guards[i].previous = Some(from);
				state.moves.push((from, to));
			}
			for mut rem in self.collect_captures_for(Action::Move { from, to }) {
				self.return_to_puzzle_hand(&mut rem);
				removals.push(rem);
			}
		}
	}
}

impl Guard {
	/// Prefer captures, then the shortest graph distance to a human tile.
	/// Avoid retracing a step on ties, then take the lowest node number.
	fn step(&self, game: &Game) -> Option<(NodeId, NodeId)> {
		if self.kind == Kind::Fixed {
			return None;
		}
		let (from, tile) = game.tiles().find(|(_, t)| t.id == self.tile_id)?;
		let distances = player_distances(game);
		let mut trial = game.clone();
		trial.clear_tile(from);
		game.board()
			.neighbors(from)
			.iter()
			.copied()
			.filter(|&to| {
				game.tile_at(to).is_none()
					&& !game.is_crown_node(to)
					&& (self.patrol.is_empty() || self.patrol.contains(&to))
			})
			.max_by_key(|&to| {
				trial.place_tile(to, tile);
				let captures = trial.collect_captures_for(Action::Move { from, to }).len();
				trial.clear_tile(to);
				(captures, Reverse(distances[to as usize]), Some(to) != self.previous, Reverse(to))
			})
			.map(|to| (from, to))
	}
}

fn player_distances(game: &Game) -> Vec<usize> {
	let mut distances = vec![usize::MAX; game.board().node_count()];
	let mut queue = VecDeque::new();
	for (node, tile) in game.tiles() {
		if tile.owner == Player::One {
			distances[node as usize] = 0;
			queue.push_back(node);
		}
	}
	while let Some(node) = queue.pop_front() {
		for &next in game.board().neighbors(node) {
			if distances[next as usize] == usize::MAX {
				distances[next as usize] = distances[node as usize] + 1;
				queue.push_back(next);
			}
		}
	}
	distances
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]

	use super::*;
	use crate::game::{CaptureDest, EndReason, GameStatus};
	use crate::puzzle::PuzzleSpec;

	const BOARD: &str = r#"
[board]
name = "Fork"
crowns = [2]
[board.geometry]
kind = "graph"
nodes = [[0, 0], [1, 0], [2, 0], [1, 2], [2, 2], [0, 2]]
edges = [[0, 1], [1, 2], [0, 5], [5, 3], [3, 4], [4, 2], [3, 2]]
[board.spawns]
open = [0]
[[hand]]
colors = ["green"]
dots = 2
[[hand]]
colors = ["orange"]
dots = 1
"#;
	const ADD: Action = Action::Add { node: 0, bench_index: 0 };
	const FINISH: Action = Action::Move { from: 0, to: 2 };

	fn build(pieces: &str) -> Result<Game, String> {
		PuzzleSpec::from_toml_str(&format!("{BOARD}\n{pieces}"))?.build_game()
	}

	#[test]
	fn one_hit_ties_a_single_against_fixed_and_patrolling_guards() {
		for piece in ["kind = 'fixed'\nnode = 1", "kind = 'bot'\nnode = 3\npatrol = [3,4,5]"] {
			let mut g =
				build(&format!("[[opponents]]\n{piece}\ncolor = 'green'\nzags = ['green']"))
					.unwrap();
			assert!(g.apply(ADD).unwrap().removals.is_empty());
			assert_eq!(g.tile_score(0), Some((1, 1)));
			assert_eq!(g.bench(Player::One).len(), 1);
		}
	}

	#[test]
	fn fixed_pieces_apply_pressure_and_allow_matching_pass_through() {
		let mut game = build(
			r#"
[[opponents]]
kind = "fixed"
colors = ["green", "orange", "orange"]
zags = ["orange"]
node = 1
"#,
		)
		.unwrap();
		let guard = game.tile_at(1).unwrap();
		assert_eq!(guard.owner, Player::Two);
		assert_eq!(game.opponent_kind(1), Some(Kind::Fixed));
		assert!(game.bench(Player::One).iter().all(|t| t.id != guard.id));

		let outcome = game.apply(Action::Add { node: 0, bench_index: 1 }).unwrap();
		assert_eq!(outcome.removals.len(), 1);
		assert_eq!(outcome.removals[0].node, 0);
		assert_eq!(outcome.removals[0].dest, CaptureDest::Owner);
		assert_eq!(game.bench(Player::One).len(), 2);
		assert_eq!(game.tile_at(1), Some(guard));

		game.apply(ADD).unwrap();
		for action in [
			Action::Swap { from: 0, to: 1 },
			Action::Move { from: 1, to: 2 },
			Action::Claim { node: 1 },
			Action::Convert { node: 1 },
		] {
			assert!(!game.legal_actions().contains(&action));
			assert!(game.apply(action).is_err());
		}
		assert!(game.legal_destinations(0).contains(&2));
		game.apply(FINISH).unwrap();
		assert_eq!(game.tile_at(1), Some(guard));
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Crown }
		);
	}

	#[test]
	fn patrol_intercepts_deterministically_and_does_not_move_on_errors() {
		let mut game = build(
			r#"
[[opponents]]
kind = "bot"
colors = ["green", "green"]
zags = ["green"]
node = 3
patrol = [3, 4, 5]
"#,
		)
		.unwrap();
		let mut replay = game.clone();
		let bot = game.tile_at(3);
		let outcome = game.apply(ADD).unwrap();
		replay.apply(ADD).unwrap();
		assert_eq!(game.last_bot_moves(), &[(3, 5)]);
		assert_eq!(game.last_bot_moves(), replay.last_bot_moves());
		assert_eq!(game.opponent_kind(3), None);
		assert_eq!(game.opponent_kind(5), Some(Kind::Bot));
		assert_eq!(game.tile_at(5), bot);
		assert_eq!(outcome.removals.len(), 1);
		assert_eq!(outcome.removals[0].dest, CaptureDest::Owner);
		assert_eq!(game.bench(Player::One).len(), 2);
		assert_eq!(game.current_player(), Player::One);
		assert_eq!(game.status(), GameStatus::InProgress);
		assert!(game.apply(Action::Move { from: 5, to: 3 }).is_err());
		assert_eq!(game.last_bot_moves(), &[(3, 5)]);
		assert_eq!(game.tile_at(5), bot);
		game.apply(ADD).unwrap();
		assert_eq!(game.last_bot_moves(), &[(5, 3)]);
		assert_eq!(game.tile_at(3), bot);
	}

	#[test]
	fn winning_action_stops_patrol_and_clears_its_last_step() {
		let mut game = build(
			r#"
[[opponents]]
kind = "bot"
color = "green"
node = 3
"#,
		)
		.unwrap();
		game.apply(ADD).unwrap();
		assert_eq!(game.last_bot_moves(), &[(3, 5)]);
		assert!(game.apply(Action::Swap { from: 0, to: 5 }).is_err());
		game.apply(FINISH).unwrap();
		assert!(game.status().is_over());
		assert!(game.last_bot_moves().is_empty());
		assert!(game.apply(ADD).is_err());
		assert_eq!(game.opponent_kind(5), Some(Kind::Bot));
	}

	#[test]
	fn patrols_wait_when_all_neighbors_are_occupied_or_crowns() {
		let mut game = build(
			r#"
[[opponents]]
kind = "bot"
color = "green"
node = 4
[[opponents]]
kind = "bot"
color = "green"
node = 3
patrol = [3, 5]
"#,
		)
		.unwrap();
		game.apply(ADD).unwrap();
		assert_eq!(game.last_bot_moves(), &[(3, 5)]);
		assert_eq!(game.opponent_kind(4), Some(Kind::Bot));
		assert_eq!(game.opponent_kind(5), Some(Kind::Bot));
		assert_eq!(game.tile_at(2), None);
	}

	#[test]
	fn patrol_keeps_its_rings_and_mark_when_it_moves() {
		let mut game = build(
			r#"
[[opponents]]
kind = "bot"
node = 3
colors = ["blue", "orange", "blue"]
capture = "dot"
patrol = [3, 5]
"#,
		)
		.unwrap();
		let original = game.tile_at(3).unwrap();
		assert_eq!(original.ring_colors(), &[TileColor::Blue, TileColor::Orange, TileColor::Blue]);
		assert_eq!(original.weight, 3);
		assert_eq!(original.capture, CaptureMark::Dot);
		game.apply(ADD).unwrap();
		assert_eq!(game.tile_at(5), Some(original));
	}

	#[test]
	fn invalid_ring_lists_and_marks_are_rejected() {
		for spec in [
			"colors = []",
			"color = 'green'\nbeads = ['blue']",
			"color = 'green'\nbeads = ['green']\nzags = ['green']",
			"color = 'green'\nzags = ['orange']",
			"color = 'green'\nemblem = 'unknown'",
			"colors = ['blue', 'green', 'blue', 'teal']",
			"colors = ['blue', 'unknown']",
			"colors = ['green']\ncapture = 'key'",
			"color = 'green'\ncolors = ['blue']",
		] {
			assert!(
				build(&format!("[[opponents]]\nkind = 'fixed'\nnode = 1\n{spec}")).is_err(),
				"{spec}"
			);
		}
	}

	#[test]
	fn invalid_pieces_are_rejected_before_play() {
		let piece = "[[opponents]]\nkind = 'bot'\ncolor = 'blue'\nnode = ";
		for bad in [
			"0",
			"2",
			"99",
			"3\ndots = 2",
			"3\npatrol = [3, 2]",
			"3\npatrol = [4, 5]",
			"3\npatrol = [3, 98]",
			"3\n[[opponents]]\nkind = 'fixed'\ncolor = 'green'\nnode = 3",
		] {
			assert!(build(&format!("{piece}{bad}")).is_err(), "{bad}");
		}
	}
}
