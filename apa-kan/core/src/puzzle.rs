//! Data-driven single-player puzzles: a themed board, a fixed hand, a crown.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use crate::board::{Board, BoardSpec, NodeId};
use crate::game::{Action, EndReason, Game, GameStatus, Player, RuleSet, Tile};
use crate::scenario::{tile_spec_from_file, FileTile, TileSpec};

/// Embedded first puzzle (grove / forest theme).
pub const GROVE_TOML: &str = include_str!("../puzzles/grove.toml");

/// Palette + display name for a puzzle board.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PuzzleTheme {
	pub name: String,
	#[serde(default = "forest_bg")]
	pub background: [f32; 3],
	#[serde(default = "forest_spawn")]
	pub spawn: [f32; 3],
	#[serde(default = "forest_crown")]
	pub crown: [f32; 3],
	#[serde(default = "forest_node")]
	pub node: [f32; 3],
	#[serde(default = "forest_arc")]
	pub arc: [f32; 3],
}

fn forest_bg() -> [f32; 3] {
	[0.06, 0.09, 0.06]
}
fn forest_spawn() -> [f32; 3] {
	[0.55, 0.70, 0.30]
}
fn forest_crown() -> [f32; 3] {
	[0.93, 0.78, 0.22]
}
fn forest_node() -> [f32; 3] {
	[0.30, 0.40, 0.24]
}
fn forest_arc() -> [f32; 3] {
	[0.36, 0.46, 0.30]
}

impl Default for PuzzleTheme {
	fn default() -> Self {
		Self {
			name: "forest".into(),
			background: forest_bg(),
			spawn: forest_spawn(),
			crown: forest_crown(),
			node: forest_node(),
			arc: forest_arc(),
		}
	}
}

/// A named puzzle: theme, graph board, and the dealt hand.
#[derive(Clone, Debug, PartialEq)]
pub struct PuzzleSpec {
	pub name: String,
	pub description: String,
	pub theme: PuzzleTheme,
	pub board: BoardSpec,
	pub hand: Vec<TileSpec>,
}

#[derive(Deserialize)]
struct PuzzleFile {
	#[serde(default)]
	name: Option<String>,
	#[serde(default)]
	description: Option<String>,
	#[serde(default)]
	theme: Option<PuzzleTheme>,
	board: BoardSpec,
	#[serde(default)]
	hand: Vec<FileTile>,
}

impl PuzzleSpec {
	pub fn from_toml_str(text: &str) -> Result<Self, String> {
		let file: PuzzleFile = toml::from_str(text).map_err(|e| format!("puzzle spec: {e}"))?;
		if file.hand.is_empty() {
			return Err("puzzle spec: hand is empty".into());
		}
		let mut hand = Vec::with_capacity(file.hand.len());
		for (i, tile) in file.hand.iter().enumerate() {
			hand.push(tile_spec_from_file(tile).map_err(|e| format!("puzzle hand[{i}]: {e}"))?);
		}
		if file.board.crown.is_none() {
			return Err("puzzle spec: board.crown is required".into());
		}
		Ok(Self {
			name: file.name.unwrap_or_else(|| file.board.name.clone()),
			description: file.description.unwrap_or_default(),
			theme: file.theme.unwrap_or_default(),
			board: file.board,
			hand,
		})
	}

	pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
		let text =
			std::fs::read_to_string(path).map_err(|e| format!("puzzle {}: {e}", path.display()))?;
		Self::from_toml_str(&text)
	}

	/// Builtin `grove` / `grove-ascent`, or a filesystem path.
	pub fn load(name_or_path: &str) -> Result<Self, String> {
		let key = name_or_path.trim();
		if key.is_empty()
			|| key.eq_ignore_ascii_case("grove")
			|| key.eq_ignore_ascii_case("grove-ascent")
			|| key.eq_ignore_ascii_case("default")
		{
			return Ok(Self::grove().clone());
		}
		Self::from_file(std::path::Path::new(key))
	}

	pub fn grove() -> &'static PuzzleSpec {
		static SPEC: OnceLock<PuzzleSpec> = OnceLock::new();
		SPEC.get_or_init(|| {
			#[allow(clippy::expect_used)]
			PuzzleSpec::from_toml_str(GROVE_TOML).expect("embedded grove puzzle parses")
		})
	}

	pub fn build_board(&self) -> Result<Board, String> {
		Board::from_spec(&self.board)
	}

	pub fn build_game(&self) -> Result<Game, String> {
		Game::from_puzzle(self)
	}

	pub fn crown_node(&self) -> NodeId {
		self.board.crown.unwrap_or(0)
	}
}

impl Game {
	/// Empty solo table: P1 holds `spec.hand`, P2 is vacant, crown is the board center.
	pub fn from_puzzle(spec: &PuzzleSpec) -> Result<Self, String> {
		let board = Arc::new(spec.build_board()?);
		let n = spec.hand.len().max(1) as u8;
		let mut rules = RuleSet::puzzle();
		rules.bag_size = n;
		rules.deck_size = n;
		rules.starting_bench_size = n;
		let mut game = Self::empty_on(board, rules);
		let mut tiles = Vec::with_capacity(spec.hand.len());
		for (i, spec) in spec.hand.iter().enumerate() {
			tiles.push(
				Tile::with_typed_rings(
					(i as u32) + 1,
					Player::One,
					&spec.parts(),
					spec.weight,
					spec.dots,
				)
				.with_capture(spec.capture)
				.with_emblem(spec.emblem),
			);
		}
		game.set_bench(Player::One, tiles);
		Ok(game)
	}
}

/// True when P1 occupies the crown node.
pub fn crown_occupied_by(game: &Game, player: Player) -> bool {
	game.tile_at(game.board().center()).map(|t| t.owner == player).unwrap_or(false)
}

/// Puzzle is won when the crown is occupied (after captures).
pub fn is_crown_win(status: GameStatus) -> bool {
	matches!(status, GameStatus::Won { reason: EndReason::Crown, .. })
}

/// Puzzle fail: lockout / explicit give-up / no remaining line to the crown.
pub fn is_puzzle_fail(status: GameStatus) -> bool {
	matches!(
		status,
		GameStatus::Won {
			winner: Player::Two,
			reason: EndReason::LockedOut | EndReason::PuzzleFail,
			..
		} | GameStatus::Won { reason: EndReason::PuzzleFail, .. }
	)
}

/// Can any remaining P1 tile (bench ADD onto a spawn, or on-board exact-step
/// walks) still land on the crown? Used to fail a stuck puzzle early.
pub fn can_still_reach_crown(game: &Game) -> bool {
	if crown_occupied_by(game, Player::One) {
		return true;
	}
	if game.status().is_over() {
		return false;
	}
	let crown = game.board().center();
	if game.legal_actions().iter().any(|a| action_lands_on_crown(*a, crown)) {
		return true;
	}
	for id in 0..game.board().node_count() as NodeId {
		let Some(tile) = game.tile_at(id) else {
			continue;
		};
		if tile.owner != Player::One {
			continue;
		}
		if reachable_exact(game, id, tile.dots, crown) {
			return true;
		}
	}
	for (i, tile) in game.bench(Player::One).iter().enumerate() {
		for spawn in game.add_target_nodes_for(i) {
			if spawn == crown || reachable_exact(game, spawn, tile.dots, crown) {
				return true;
			}
		}
	}
	false
}

fn action_lands_on_crown(action: Action, crown: NodeId) -> bool {
	match action {
		Action::Add { node, .. }
		| Action::Move { to: node, .. }
		| Action::Swap { to: node, .. } => node == crown,
		_ => false,
	}
}

/// Any number of exact-`dots` walks on the live board graph can land on `goal`.
fn reachable_exact(game: &Game, start: NodeId, dots: u8, goal: NodeId) -> bool {
	if start == goal {
		return true;
	}
	let steps = dots.max(1) as usize;
	let n = game.board().node_count();
	let mut seen = vec![false; n];
	let mut queue = std::collections::VecDeque::from([start]);
	seen[start as usize] = true;
	while let Some(node) = queue.pop_front() {
		if node == goal {
			return true;
		}
		for dest in destinations_exact(game, node, steps) {
			if !seen[dest as usize] {
				seen[dest as usize] = true;
				queue.push_back(dest);
			}
		}
	}
	false
}

fn destinations_exact(game: &Game, start: NodeId, steps: usize) -> Vec<NodeId> {
	let board = game.board();
	let n = board.node_count();
	let mut dist = vec![usize::MAX; n];
	let mut q = std::collections::VecDeque::from([start]);
	dist[start as usize] = 0;
	let mut out = Vec::new();
	while let Some(node) = q.pop_front() {
		let d = dist[node as usize];
		if d == steps {
			if node != start && game.tile_at(node).is_none() {
				out.push(node);
			}
			continue;
		}
		if d > steps {
			continue;
		}
		for &nb in board.neighbors(node) {
			if dist[nb as usize] != usize::MAX {
				continue;
			}
			if d + 1 < steps && game.tile_at(nb).is_some() {
				continue;
			}
			if d + 1 == steps && game.tile_at(nb).is_some() {
				continue;
			}
			dist[nb as usize] = d + 1;
			q.push_back(nb);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{Action, EndReason, GameStatus, Player};

	#[test]
	fn grove_loader_builds_a_tree_with_crown_and_hand() {
		let spec = PuzzleSpec::grove();
		assert_eq!(spec.theme.name, "forest");
		assert_eq!(spec.crown_node(), 0);
		assert_eq!(spec.hand.len(), 6);
		let board = spec.build_board().unwrap();
		assert_eq!(board.node_count(), 31, "31 nodes stay inside the MOVE bitset");
		assert_eq!(board.center(), 0);
		assert_eq!(board.spawns().len(), 7);
		assert!(board.spawns().contains(&24));
		assert!(board.neighbors(0).contains(&1));
		let mut node = 24u8;
		for expect in [18u8, 11, 5, 2, 1, 0] {
			assert!(
				board.neighbors(node).contains(&expect),
				"{node} should neighbor {expect}, have {:?}",
				board.neighbors(node)
			);
			node = expect;
		}
	}

	#[test]
	fn grove_rejects_an_empty_hand() {
		let err = PuzzleSpec::from_toml_str(
			r#"
name = "empty"
[board]
name = "x"
crown = 0
[board.geometry]
kind = "graph"
nodes = [[0.0, 0.0]]
edges = []
[board.spawns]
open = [0]
"#,
		)
		.unwrap_err();
		assert!(err.contains("hand"), "{err}");
	}

	#[test]
	fn load_grove_aliases() {
		assert_eq!(PuzzleSpec::load("grove").unwrap().name, PuzzleSpec::grove().name);
		assert_eq!(PuzzleSpec::load("grove-ascent").unwrap().hand.len(), 6);
	}

	#[test]
	fn three_dot_tile_reaches_the_crown() {
		let spec = PuzzleSpec::grove();
		let mut game = spec.build_game().unwrap();
		assert!(game.rules().solo);
		assert!(game.rules().objective.is_crown());
		assert_eq!(game.current_player(), Player::One);
		assert_eq!(game.bench(Player::One).len(), 6);
		assert!(game.bench(Player::Two).is_empty());

		game.apply(Action::Add { bench_index: 0, node: 24 }).unwrap();
		assert!(!game.status().is_over());
		assert_eq!(game.current_player(), Player::One, "solo does not pass the side");
		assert_eq!(game.tile_at(24).unwrap().dots, 3);

		game.apply(Action::Move { from: 24, to: 5 }).unwrap();
		assert_eq!(game.tile_at(5).map(|t| t.dots), Some(3));
		assert!(!game.status().is_over());

		game.apply(Action::Move { from: 5, to: 0 }).unwrap();
		assert!(crown_occupied_by(&game, Player::One));
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Crown }
		);
		assert!(is_crown_win(game.status()));
	}

	#[test]
	fn empty_hand_on_an_unreachable_stump_is_a_loss() {
		let spec = PuzzleSpec::from_toml_str(
			r#"
name = "stump"
description = "1-dot cannot cover distance 2 in exact steps from a dead spawn."
[theme]
name = "forest"
[board]
name = "stump"
crown = 0
[board.geometry]
kind = "graph"
nodes = [[0.0, 2.0], [0.0, 1.0], [0.0, 0.0]]
edges = [[0, 1], [1, 2]]
[board.spawns]
open = [2]
[[hand]]
colors = ["green"]
dots = 2
"#,
		)
		.unwrap();
		let mut game = spec.build_game().unwrap();
		assert!(can_still_reach_crown(&game), "ADD onto spawn then one 2-step MOVE");
		game.apply(Action::Add { bench_index: 0, node: 2 }).unwrap();
		assert!(can_still_reach_crown(&game));
		game.apply(Action::Move { from: 2, to: 0 }).unwrap();
		assert!(is_crown_win(game.status()));
	}

	#[test]
	fn lockout_with_empty_bench_fails_the_puzzle() {
		let spec = PuzzleSpec::from_toml_str(
			r#"
name = "locked"
[board]
name = "locked"
crown = 0
[board.geometry]
kind = "graph"
nodes = [[0.0, 1.0], [0.0, 0.0]]
edges = [[0, 1]]
[board.spawns]
open = [1]
[[hand]]
colors = ["orange"]
dots = 2
"#,
		)
		.unwrap();
		let mut game = spec.build_game().unwrap();
		// 2 exact steps from the only spawn cannot land on the adjacent crown.
		game.apply(Action::Add { bench_index: 0, node: 1 }).unwrap();
		assert!(game.tile_at(1).is_some());
		assert!(!crown_occupied_by(&game, Player::One));
		assert!(is_puzzle_fail(game.status()), "{:?}", game.status());
		game.fail_puzzle();
		assert!(is_puzzle_fail(game.status()));
	}
}
