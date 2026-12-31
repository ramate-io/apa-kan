//! Data-driven single-player puzzles: a themed board, a fixed hand, a goal.

pub mod crown;
pub mod opponents;
mod pattern;
pub use pattern::Goal;

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use crate::board::{Board, BoardSpec, NodeId};
use crate::game::{
	Action, BoardPalette, CrownSlot, EndReason, Game, GameStatus, Player, RuleSet, Tile, TileColor,
};
use crate::scenario::{tile_spec_from_file, FileTile, TileSpec};

/// Embedded first puzzle (grove / tree-of-life theme).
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

/// A named puzzle: theme, graph board, goal, and the dealt hand.
#[derive(Clone, Debug, PartialEq)]
pub struct PuzzleSpec {
	pub name: String,
	pub description: String,
	/// Target number of player actions. Exceeding par never ends play.
	pub par: Option<u32>,
	pub theme: PuzzleTheme,
	pub board: BoardSpec,
	pub goal: Goal,
	pub crowns: Vec<CrownSlot>,
	pub hand: Vec<TileSpec>,
	pub opponents: Vec<opponents::Opponent>,
}

#[derive(Deserialize)]
struct PuzzleFile {
	#[serde(default)]
	name: Option<String>,
	#[serde(default)]
	description: Option<String>,
	par: Option<u32>,
	#[serde(default)]
	theme: Option<PuzzleTheme>,
	board: PuzzleBoard,
	#[serde(default)]
	goal: Goal,
	#[serde(default)]
	crowns: Vec<FileCrown>,
	#[serde(default)]
	hand: Vec<FileTile>,
	#[serde(default)]
	opponents: Vec<opponents::Opponent>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PuzzleBoard {
	Explicit(Box<BoardSpec>),
	Named(String),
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
		let (board, crowns) = match file.board {
			PuzzleBoard::Explicit(board) => {
				let crowns = parse_crowns(&board, &file.crowns)?;
				(*board, crowns)
			}
			PuzzleBoard::Named(name) if name == "grove" => {
				if !file.crowns.is_empty() {
					return Err("the Grove illustration defines its own crown slots".into());
				}
				grove_board()
			}
			PuzzleBoard::Named(name) => return Err(format!("unknown puzzle board {name}")),
		};
		if file.goal != Goal::Crown {
			if !crowns.is_empty() || board.crown.is_some() || !board.crowns.is_empty() {
				return Err("pattern puzzles cannot have crown slots".into());
			}
			let min = if let Goal::Bridge { ends: [a, b] } = file.goal {
				if a == b || usize::from(a.max(b)) >= Board::from_spec(&board)?.node_count() {
					return Err("bridge needs two distinct board nodes".into());
				}
				2
			} else {
				3
			};
			if !(min..=8).contains(&hand.len()) {
				return Err(format!("pattern puzzles need {min} to 8 tiles"));
			}
		} else if crowns.is_empty() {
			return Err("puzzle spec: at least one crown slot is required".into());
		}
		Ok(Self {
			name: file.name.unwrap_or_else(|| board.name.clone()),
			description: file.description.unwrap_or_default(),
			par: file.par,
			goal: file.goal,
			theme: file.theme.unwrap_or_default(),
			board,
			crowns,
			hand,
			opponents: file.opponents,
		})
	}

	pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
		let text =
			std::fs::read_to_string(path).map_err(|e| format!("puzzle {}: {e}", path.display()))?;
		Self::from_toml_str(&text)
	}

	/// Built-in puzzle slug (including historical Grove aliases) or a TOML path.
	pub fn load(name_or_path: &str) -> Result<Self, String> {
		let key = name_or_path.trim();
		let source = match key.to_ascii_lowercase().as_str() {
			"" | "crown" | "crown-ascent" | "grove" | "grove-ascent" | "default" => {
				return Ok(Self::grove().clone());
			}
			"petal" | "the-first-petal" => include_str!("../puzzles/petal.toml"),
			"roads" | "two-roads" => include_str!("../puzzles/roads.toml"),
			"helping" | "a-helping-hand" => include_str!("../puzzles/helping.toml"),
			"company" | "strange-company" => include_str!("../puzzles/company.toml"),
			"narrows" | "thorn-narrows" => include_str!("../puzzles/narrows.toml"),
			"morning" | "morning-dew" => include_str!("../puzzles/morning.toml"),
			"moon-pass" => include_str!("../puzzles/moon-pass.toml"),
			"trading" | "trading-places" => include_str!("../puzzles/trading.toml"),
			"threads" | "loose-threads" => include_str!("../puzzles/threads.toml"),
			"sisters" | "three-sisters" => include_str!("../puzzles/sisters.toml"),
			"bond" | "the-stronger-bond" => include_str!("../puzzles/bond.toml"),
			"night-garden" | "the-night-garden" => include_str!("../puzzles/night-garden.toml"),
			"sprout" => include_str!("../puzzles/sprout.toml"),
			"stones" | "stepping-stones" => include_str!("../puzzles/stones.toml"),
			"fork" | "the-fork" => include_str!("../puzzles/fork.toml"),
			"colors" | "two-colors" => include_str!("../puzzles/colors.toml"),
			"crossing" | "blue-crossing" => include_str!("../puzzles/crossing.toml"),
			"beside" | "side-by-side" => include_str!("../puzzles/beside.toml"),
			"exchange" | "change-places" => include_str!("../puzzles/exchange.toml"),
			"thorn" | "thorn-path" => include_str!("../puzzles/thorn.toml"),
			"dew" | "dewdrop" => include_str!("../puzzles/dew.toml"),
			"weave" | "woven-bridge" => include_str!("../puzzles/weave.toml"),
			"bloom" | "first-bloom" => include_str!("../puzzles/bloom.toml"),
			"twin" | "twin-buds" => include_str!("../puzzles/twin.toml"),
			"brook" | "lantern-brook" => include_str!("../puzzles/brook.toml"),
			"ford" | "heron-ford" => include_str!("../puzzles/ford.toml"),
			"fan" | "sun-fan" => include_str!("../puzzles/fan.toml"),
			"halo" | "star-halo" => include_str!("../puzzles/halo.toml"),
			"loop" | "firefly-ring" => include_str!("../puzzles/loop.toml"),
			"bridge" | "moon-bridge" => include_str!("../puzzles/bridge.toml"),
			"delta" | "lily-delta" => include_str!("../puzzles/delta.toml"),
			"plume" | "peacock-court" => include_str!("../puzzles/plume.toml"),
			_ => return Self::from_file(std::path::Path::new(key)),
		};
		Self::from_toml_str(source)
	}

	pub fn grove() -> &'static PuzzleSpec {
		static SPEC: OnceLock<PuzzleSpec> = OnceLock::new();
		SPEC.get_or_init(|| {
			#[allow(clippy::expect_used)]
			Self::from_toml_str(GROVE_TOML).expect("embedded Grove puzzle parses")
		})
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

fn grove_board() -> (BoardSpec, Vec<CrownSlot>) {
	use crate::board::{GeometrySpec, SpawnSpec};
	let g = crate::grove_tree::graph();
	let board = BoardSpec {
		name: "Crown Ascent".into(),
		geometry: GeometrySpec::Graph { nodes: g.nodes, edges: g.edges, paths: g.paths },
		spawns: SpawnSpec { open: g.spawns, p1: Vec::new(), p2: Vec::new() },
		center: Some(g.center),
		crown: None,
		crowns: g.crowns.iter().map(|s| s.node).collect(),
		rim: Vec::new(),
	};
	(board, g.crowns)
}

fn parse_crowns(board: &BoardSpec, entries: &[FileCrown]) -> Result<Vec<CrownSlot>, String> {
	if !entries.is_empty() {
		let mut out = Vec::with_capacity(entries.len());
		for (i, c) in entries.iter().enumerate() {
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
	if !board.crowns.is_empty() {
		return Ok(board.crowns.iter().copied().map(CrownSlot::any).collect());
	}
	Ok(board.crown.into_iter().map(CrownSlot::any).collect())
}

impl Game {
	/// Deal the human hand, set goal colors and place any authored opponents.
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
		game.puzzle_goal = spec.goal;
		game.set_crown_slots(spec.crowns.clone());
		game.set_palette(Some(spec.theme.palette()));
		opponents::install(&mut game, &spec.opponents)?;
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

pub fn is_puzzle_win(status: GameStatus) -> bool {
	is_crown_win(status) || matches!(status, GameStatus::Won { reason: EndReason::Pattern, .. })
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

/// Conservative lockout check. A tile on a wildcard goal may still be
/// needed elsewhere, so consider the whole hand and every occupied goal.
pub fn can_still_reach_crown(game: &Game) -> bool {
	if is_puzzle_win(game.status()) {
		return true;
	}
	if game.crowns_complete(Player::One) {
		return true;
	}
	if game.status().is_over() {
		return false;
	}
	let mut available = game.bench(Player::One).to_vec();
	available.extend(game.tiles().filter_map(|(_, t)| (t.owner == Player::One).then_some(t)));
	if game.puzzle_goal() != Goal::Crown
		&& available.len() < game.rules().starting_bench_size as usize
	{
		return false;
	}
	let slots = game.crown_slots();
	if available.len() < slots.len()
		|| slots.iter().any(|slot| !available.iter().any(|&t| slot.accepts(t)))
	{
		return false;
	}
	!game.legal_adds().is_empty()
		|| !game.legal_moves().is_empty()
		|| !game.legal_swaps().is_empty()
		|| !game.legal_claims().is_empty()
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

/// Search for a sequence of legal actions that fills every crown slot.
/// Schedule the shipped climbs together. Fall back to independent delivery
/// for custom puzzles and positions already in progress.
pub fn solve_crown(game: &Game) -> Option<Vec<Action>> {
	if game.puzzle_goal() != Goal::Crown {
		return None;
	}
	if let Some(plan) = crown::coordinated_ascent(game) {
		return Some(plan);
	}
	let mut g = game.clone();
	let mut plan = Vec::new();
	for _ in 0..24 {
		if g.crowns_complete(Player::One) || is_crown_win(g.status()) {
			return Some(plan);
		}
		if g.status().is_over() {
			return None;
		}
		let seq = deliver_any(&g).or_else(|| place_and_deliver(&g))?;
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

fn place_and_deliver(game: &Game) -> Option<Vec<Action>> {
	let empty = empty_slots(game);
	let bench = game.bench(Player::One);
	let mut order: Vec<usize> = (0..bench.len()).collect();
	order.sort_by_key(|&i| {
		let tile = bench[i];
		let constrained = empty.iter().any(|s| s.color.is_some() && s.accepts(tile));
		(!constrained, tile.dots)
	});
	for i in order {
		let goals = matching_goals(game, bench[i]);
		// Try all roots at the same depth so a short route from the far
		// side of the tree wins over a long climb from the first root.
		let starts = game
			.add_target_nodes_for(i)
			.into_iter()
			.map(|node| (node, vec![Action::Add { bench_index: i, node }]));
		if let Some(path) = route_to_leaf(game, &goals, starts) {
			return Some(path);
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
	route_to_leaf(game, &goals, [(from, Vec::new())])
}

fn route_to_leaf(
	game: &Game,
	goals: &[NodeId],
	starts: impl IntoIterator<Item = (NodeId, Vec<Action>)>,
) -> Option<Vec<Action>> {
	if goals.is_empty() {
		return None;
	}
	let mut q: VecDeque<_> = starts.into_iter().collect();
	let mut seen = HashSet::new();
	while let Some((pos, path)) = q.pop_front() {
		if seen.contains(&pos) {
			continue;
		}
		let mut g = game.clone();
		if path.iter().any(|&a| g.apply(a).is_err()) {
			continue;
		}
		if !g.tile_at(pos).is_some_and(|tile| tile.owner == Player::One) {
			continue;
		}
		seen.insert(pos);
		if goals.contains(&pos) && !path.is_empty() {
			return Some(path);
		}
		for to in g.legal_destinations(pos) {
			if !seen.contains(&to) {
				let mut next = path.clone();
				next.push(Action::Move { from: pos, to });
				q.push_back((to, next));
			}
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
		assert_eq!(spec.name, "Crown Ascent");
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
	fn grove_preset_rejects_unknown_boards_and_custom_crowns() {
		let unknown = GROVE_TOML.replace("board = \"grove\"", "board = \"tree\"");
		assert!(PuzzleSpec::from_toml_str(&unknown)
			.unwrap_err()
			.contains("unknown puzzle board"));
		let custom = format!("{GROVE_TOML}\n[[crowns]]\nnode = 1");
		assert!(PuzzleSpec::from_toml_str(&custom).unwrap_err().contains("crown slots"));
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
	fn wildcard_goal_can_be_vacated_for_another_color() {
		let mut spec = PuzzleSpec::grove().clone();
		spec.crowns.truncate(2);
		spec.crowns[0].color = None;
		spec.crowns[1].color = Some(TileColor::Green);
		spec.hand.truncate(2);
		let mut game = spec.build_game().unwrap();
		let green = game.bench(Player::One)[0];
		game.set_bench(Player::One, vec![game.bench(Player::One)[1]]);
		game.place_tile(spec.crowns[0].node, green);
		assert!(can_still_reach_crown(&game));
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

#[cfg(test)]
mod minimum;
#[cfg(test)]
mod verify;
