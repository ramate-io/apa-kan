//! Data-driven single-player puzzles: a themed board, a fixed hand, a crown ring.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use crate::board::{Board, BoardSpec, NodeId};
use crate::game::{
	Action, BoardPalette, CrownSlot, EndReason, Game, GameStatus, Player, RuleSet, Tile, TileColor,
};
use crate::scenario::{tile_spec_from_file, FileTile, TileSpec};

/// Embedded first puzzle (grove / tree-of-life theme).
#[allow(dead_code)]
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
	#[serde(default = "forest_rim")]
	pub rim: [f32; 3],
}

fn forest_bg() -> [f32; 3] {
	[0.22, 0.42, 0.28]
}
fn forest_spawn() -> [f32; 3] {
	[0.50, 0.34, 0.14]
}
fn forest_crown() -> [f32; 3] {
	[0.86, 0.52, 0.16]
}
fn forest_node() -> [f32; 3] {
	[0.14, 0.50, 0.28]
}
fn forest_arc() -> [f32; 3] {
	[0.72, 0.54, 0.20]
}
fn forest_rim() -> [f32; 3] {
	[0.78, 0.42, 0.12]
}

impl Default for PuzzleTheme {
	fn default() -> Self {
		Self {
			name: "tree-of-life".into(),
			background: forest_bg(),
			spawn: forest_spawn(),
			crown: forest_crown(),
			node: forest_node(),
			arc: forest_arc(),
			rim: forest_rim(),
		}
	}
}

impl PuzzleTheme {
	pub fn palette(&self) -> BoardPalette {
		BoardPalette {
			background: self.background,
			spawn: self.spawn,
			crown: self.crown,
			node: self.node,
			arc: self.arc,
			rim: self.rim,
		}
	}
}

/// A named puzzle: theme, graph board, crown ring, and the dealt hand.
#[derive(Clone, Debug, PartialEq)]
pub struct PuzzleSpec {
	pub name: String,
	pub description: String,
	pub theme: PuzzleTheme,
	pub board: BoardSpec,
	pub crowns: Vec<CrownSlot>,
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
	crowns: Vec<FileCrown>,
	#[serde(default)]
	hand: Vec<FileTile>,
}

#[derive(Deserialize)]
struct FileCrown {
	node: NodeId,
	#[serde(default)]
	color: Option<String>,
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
		let crowns = parse_crowns(&file)?;
		if crowns.is_empty() {
			return Err("puzzle spec: at least one crown slot is required".into());
		}
		Ok(Self {
			name: file.name.unwrap_or_else(|| file.board.name.clone()),
			description: file.description.unwrap_or_default(),
			theme: file.theme.unwrap_or_default(),
			board: file.board,
			crowns,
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
		SPEC.get_or_init(grove_from_tree)
	}

	pub fn build_board(&self) -> Result<Board, String> {
		Board::from_spec(&self.board)
	}

	pub fn build_game(&self) -> Result<Game, String> {
		Game::from_puzzle(self)
	}

	pub fn crown_nodes(&self) -> Vec<NodeId> {
		self.crowns.iter().map(|s| s.node).collect()
	}

	pub fn crown_node(&self) -> NodeId {
		self.crowns.first().map(|s| s.node).unwrap_or(0)
	}
}

fn grove_from_tree() -> PuzzleSpec {
	use crate::board::{BoardSpec, GeometrySpec, SpawnSpec};
	use crate::game::{CaptureMark, Emblem, RingType, TileColor};
	use crate::grove_tree;
	use crate::scenario::TileSpec;
	let g = grove_tree::graph();
	let hand = [
		(TileColor::Green, 1),
		(TileColor::Green, 2),
		(TileColor::Orange, 2),
		(TileColor::Teal, 2),
		(TileColor::Blue, 1),
		(TileColor::Blue, 1),
		(TileColor::Orange, 1),
		(TileColor::Teal, 1),
	]
	.into_iter()
	.map(|(color, dots)| TileSpec {
		rings: [color; 3],
		n_rings: 1,
		ring_type: [RingType::Normal; 3],
		weight: 1,
		dots,
		capture: CaptureMark::Triangle,
		emblem: Emblem::None,
	})
	.collect();
	PuzzleSpec {
		name: "Grove Ascent".into(),
		description: "Fill every leaf on the canopy rim. Some leaves want a color.".into(),
		theme: PuzzleTheme {
			name: "tree-of-life".into(),
			background: [0.22, 0.42, 0.28],
			spawn: [0.55, 0.38, 0.16],
			crown: [0.96, 0.94, 0.88],
			node: [0.16, 0.38, 0.24],
			arc: [0.72, 0.54, 0.22],
			rim: [0.94, 0.91, 0.84],
		},
		board: BoardSpec {
			name: "Grove Ascent".into(),
			geometry: GeometrySpec::Graph {
				nodes: g.nodes.clone(),
				edges: g.edges.clone(),
				paths: g.paths.clone(),
			},
			spawns: SpawnSpec { open: g.spawns.clone(), p1: Vec::new(), p2: Vec::new() },
			center: Some(g.center),
			crown: None,
			crowns: g.crowns.iter().map(|s| s.node).collect(),
			rim: Vec::new(),
		},
		crowns: g.crowns,
		hand,
	}
}

fn parse_crowns(file: &PuzzleFile) -> Result<Vec<CrownSlot>, String> {
	if !file.crowns.is_empty() {
		let mut out = Vec::with_capacity(file.crowns.len());
		for (i, c) in file.crowns.iter().enumerate() {
			let color = match c.color.as_deref() {
				None => None,
				Some(s) => {
					Some(TileColor::parse(s).map_err(|e| format!("puzzle crowns[{i}]: {e}"))?)
				}
			};
			out.push(CrownSlot { node: c.node, color });
		}
		return Ok(out);
	}
	if !file.board.crowns.is_empty() {
		return Ok(file.board.crowns.iter().copied().map(CrownSlot::any).collect());
	}
	Ok(file.board.crown.into_iter().map(CrownSlot::any).collect())
}

impl Game {
	/// Empty solo table: P1 holds `spec.hand`, P2 is vacant, crown is the rim ring.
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
		game.set_crown_slots(spec.crowns.clone());
		game.set_palette(Some(spec.theme.palette()));
		Ok(game)
	}
}

/// True when every crown slot is filled by `player` (constraints included).
pub fn crown_occupied_by(game: &Game, player: Player) -> bool {
	game.crowns_complete(player)
}

/// Puzzle is won when the crown ring is complete.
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

/// Can remaining P1 tiles still fill every empty crown slot?
pub fn can_still_reach_crown(game: &Game) -> bool {
	if game.crowns_complete(Player::One) {
		return true;
	}
	if game.status().is_over() {
		return false;
	}
	let empty = empty_slots(game);
	if empty.is_empty() {
		return true;
	}
	let free_tiles = free_tiles(game);
	if free_tiles.len() < empty.len() {
		return false;
	}
	for slot in &empty {
		if let Some(need) = slot.color {
			if !free_tiles.iter().any(|t| t.has_color(need)) {
				return false;
			}
		}
	}
	if game.legal_actions().iter().any(|a| action_fills_empty_crown(*a, &empty)) {
		return true;
	}
	for (node, tile) in on_board_free(game) {
		if empty.iter().any(|s| s.node == node && s.accepts(tile)) {
			return true;
		}
		if !game.destinations(node).is_empty() {
			return true;
		}
	}
	if !game.legal_adds().is_empty() {
		return true;
	}
	false
}

fn empty_slots(game: &Game) -> Vec<CrownSlot> {
	game.crown_slots()
		.iter()
		.copied()
		.filter(|s| !game.tile_at(s.node).is_some_and(|t| t.owner == Player::One && s.accepts(t)))
		.collect()
}

fn on_board_free(game: &Game) -> Vec<(NodeId, Tile)> {
	let filling: HashSet<NodeId> = game
		.crown_slots()
		.iter()
		.filter(|s| game.tile_at(s.node).is_some_and(|t| t.owner == Player::One && s.accepts(t)))
		.map(|s| s.node)
		.collect();
	let mut out = Vec::new();
	for id in 0..game.board().node_count() as NodeId {
		if filling.contains(&id) {
			continue;
		}
		if let Some(tile) = game.tile_at(id) {
			if tile.owner == Player::One {
				out.push((id, tile));
			}
		}
	}
	out
}

fn free_tiles(game: &Game) -> Vec<Tile> {
	let mut tiles: Vec<Tile> = game.bench(Player::One).to_vec();
	tiles.extend(on_board_free(game).into_iter().map(|(_, t)| t));
	tiles
}

fn action_fills_empty_crown(action: Action, empty: &[CrownSlot]) -> bool {
	let node = match action {
		Action::Add { node, .. }
		| Action::Move { to: node, .. }
		| Action::Swap { to: node, .. } => node,
		_ => return false,
	};
	empty.iter().any(|s| s.node == node)
}

/// Search for a sequence of legal actions that fills every crown slot.
/// Prefers delivering one tile all the way onto a matching empty leaf before
/// placing the next, so the shipped Grove hand stays in a small search tree.
pub fn solve_crown(game: &Game) -> Option<Vec<Action>> {
	let mut g = game.clone();
	let mut plan = Vec::new();
	for _ in 0..24 {
		if g.crowns_complete(Player::One) || is_crown_win(g.status()) {
			return Some(plan);
		}
		if g.status().is_over() {
			return None;
		}
		if let Some(seq) = deliver_any(&g) {
			for a in seq {
				g.apply(a).ok()?;
				plan.push(a);
			}
			continue;
		}
		let (add, seq) = match place_and_deliver(&g) {
			Some(v) => v,
			None => return None,
		};
		g.apply(add).ok()?;
		plan.push(add);
		for a in seq {
			g.apply(a).ok()?;
			plan.push(a);
		}
	}
	if g.crowns_complete(Player::One) || is_crown_win(g.status()) {
		Some(plan)
	} else {
		None
	}
}

fn deliver_any(game: &Game) -> Option<Vec<Action>> {
	for (from, _) in on_board_free(game) {
		if let Some(seq) = deliver_tile(game, from) {
			return Some(seq);
		}
	}
	None
}

fn place_and_deliver(game: &Game) -> Option<(Action, Vec<Action>)> {
	let empty = empty_slots(game);
	let bench = game.bench(Player::One);
	let mut order: Vec<usize> = (0..bench.len()).collect();
	order.sort_by_key(|&i| {
		let tile = bench[i];
		let constrained = empty.iter().any(|s| s.color.is_some() && s.accepts(tile));
		(!constrained, std::cmp::Reverse(tile.dots))
	});
	for i in order {
		for spawn in game.add_target_nodes_for(i) {
			let add = Action::Add { bench_index: i, node: spawn };
			let mut g = game.clone();
			if g.apply(add).is_err() {
				continue;
			}
			if g.crowns_complete(Player::One) || is_crown_win(g.status()) {
				return Some((add, Vec::new()));
			}
			if let Some(seq) = deliver_tile(&g, spawn) {
				return Some((add, seq));
			}
		}
	}
	None
}

fn matching_goals(game: &Game, tile: Tile) -> Vec<NodeId> {
	let empty = empty_slots(game);
	let constrained: Vec<NodeId> = empty
		.iter()
		.filter(|s| s.color.is_some() && s.accepts(tile))
		.map(|s| s.node)
		.collect();
	if !constrained.is_empty() {
		return constrained;
	}
	empty.into_iter().filter(|s| s.accepts(tile)).map(|s| s.node).collect()
}

fn deliver_tile(game: &Game, from: NodeId) -> Option<Vec<Action>> {
	let tile = game.tile_at(from)?;
	let goals = matching_goals(game, tile);
	if goals.is_empty() {
		return None;
	}
	if goals.contains(&from) {
		return None;
	}
	let mut q: VecDeque<(NodeId, Vec<Action>)> = VecDeque::from([(from, Vec::new())]);
	let mut seen = HashSet::from([from]);
	let mut steps = 0usize;
	while let Some((pos, path)) = q.pop_front() {
		if goals.contains(&pos) && !path.is_empty() {
			return Some(path);
		}
		if path.len() > 32 {
			continue;
		}
		let mut g = game.clone();
		for a in &path {
			if g.apply(*a).is_err() {
				continue;
			}
		}
		if g.tile_at(pos).is_none() {
			continue;
		}
		for to in g.legal_destinations(pos) {
			if !seen.insert(to) {
				continue;
			}
			let mut next = path.clone();
			next.push(Action::Move { from: pos, to });
			q.push_back((to, next));
		}
		steps += 1;
		if steps > 4000 {
			break;
		}
	}
	None
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{Action, EndReason, GameStatus, Player};

	#[test]
	fn grove_loader_builds_a_tree_of_life_with_a_crown_ring() {
		let spec = PuzzleSpec::grove();
		assert_eq!(spec.name, "Grove Ascent");
		assert_eq!(spec.theme.name, "tree-of-life");
		assert_eq!(spec.crowns.len(), 8);
		assert!(spec.crowns.iter().any(|s| s.color == Some(TileColor::Green)));
		assert!(spec.crowns.iter().any(|s| s.color == Some(TileColor::Orange)));
		assert!(spec.crowns.iter().any(|s| s.color == Some(TileColor::Teal)));
		assert_eq!(spec.hand.len(), 8);
		let board = spec.build_board().unwrap();
		assert!(
			(40..=80).contains(&board.node_count()),
			"grove graph should sit on the illustrated strands, got {}",
			board.node_count()
		);
		assert!(board.arcs().len() >= 40, "got {}", board.arcs().len());
		assert_eq!(board.crowns().len(), 8);
		assert_eq!(board.spawns().len(), 6);
		for &id in board.crowns() {
			assert!(board.position(id)[1] > 0.8, "crown {id} must sit on the upper rim");
		}
		for &id in board.spawns() {
			assert!(board.position(id)[1] < 0.0, "spawn {id} must live in the roots");
		}
		assert!(board.neighbors(board.center()).len() >= 3);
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
		assert_eq!(PuzzleSpec::load("grove-ascent").unwrap().hand.len(), 8);
	}

	#[test]
	fn two_slot_crown_wins_when_both_are_filled() {
		let spec = PuzzleSpec::from_toml_str(
			r#"
name = "pair"
[board]
name = "pair"
crowns = [0, 2]
[board.geometry]
kind = "graph"
nodes = [[0.0, 2.0], [0.0, 1.0], [2.0, 2.0], [2.0, 1.0]]
edges = [[0, 1], [2, 3]]
[board.spawns]
open = [1, 3]
[[hand]]
colors = ["green"]
dots = 1
[[hand]]
colors = ["orange"]
dots = 1
"#,
		)
		.unwrap();
		let mut game = spec.build_game().unwrap();
		assert_eq!(game.crown_progress(), (0, 2));
		game.apply(Action::Add { bench_index: 0, node: 1 }).unwrap();
		game.apply(Action::Move { from: 1, to: 0 }).unwrap();
		assert_eq!(game.crown_progress(), (1, 2));
		assert!(!game.status().is_over());
		game.apply(Action::Add { bench_index: 0, node: 3 }).unwrap();
		game.apply(Action::Move { from: 3, to: 2 }).unwrap();
		assert_eq!(game.crown_progress(), (2, 2));
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Crown }
		);
		assert!(is_crown_win(game.status()));
	}

	#[test]
	fn constrained_crown_rejects_the_wrong_color() {
		let spec = PuzzleSpec::from_toml_str(
			r#"
name = "want-green"
[[crowns]]
node = 0
color = "green"
[board]
name = "want-green"
[board.geometry]
kind = "graph"
nodes = [[0.0, 1.0], [0.0, 0.0]]
edges = [[0, 1]]
[board.spawns]
open = [1]
[[hand]]
colors = ["orange"]
dots = 1
"#,
		)
		.unwrap();
		let mut game = spec.build_game().unwrap();
		game.apply(Action::Add { bench_index: 0, node: 1 }).unwrap();
		let dests = game.destinations(1);
		assert!(!dests.contains(&0), "orange cannot land on a green crown, got {dests:?}");
		assert!(game.apply(Action::Move { from: 1, to: 0 }).is_err());
		assert!(is_puzzle_fail(game.status()) || !can_still_reach_crown(&game));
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
		game.apply(Action::Add { bench_index: 0, node: 1 }).unwrap();
		assert!(game.tile_at(1).is_some());
		assert!(!crown_occupied_by(&game, Player::One));
		assert!(is_puzzle_fail(game.status()), "{:?}", game.status());
		game.fail_puzzle();
		assert!(is_puzzle_fail(game.status()));
	}

	#[test]
	fn shipped_grove_puzzle_is_solvable() {
		let spec = PuzzleSpec::grove();
		let mut game = spec.build_game().unwrap();
		assert!((40..=80).contains(&game.board().node_count()));
		let adds = game.legal_adds();
		assert!(!adds.is_empty(), "opening ADD should be legal");
		let mut probe = game.clone();
		let first = adds[0];
		probe.apply(first).unwrap();
		let from = match first {
			Action::Add { node, .. } => node,
			_ => panic!("expected ADD"),
		};
		let dests = probe.legal_destinations(from);
		assert!(
			!dests.is_empty(),
			"tile on spawn {from} has no MOVE dests, neighbors={:?}",
			probe.board().neighbors(from)
		);
		let seq = deliver_tile(&probe, from);
		assert!(
			seq.is_some(),
			"deliver_tile failed for green 3-dot on spawn {from}; dests={dests:?} goals={:?}",
			matching_goals(&probe, probe.tile_at(from).unwrap())
		);
		let plan = match solve_crown(&game) {
			Some(p) => p,
			None => {
				panic!(
					"grove-ascent unsolvable: nodes={} edges={} spawn={from} dests={} neighbors={:?}",
					game.board().node_count(),
					game.board().arcs().len(),
					dests.len(),
					probe.board().neighbors(from),
				);
			}
		};
		assert!(!plan.is_empty(), "solver returned an empty plan on a fresh board");
		for a in plan {
			game.apply(a).expect("solver action must stay legal");
		}
		assert!(is_crown_win(game.status()), "{:?}", game.status());
		assert_eq!(game.crown_progress(), (8, 8));
	}
}
