//! A private Crown Ascent board. Use the same loader, legal actions and win
//! condition as the real deal, without registering the exercise in the menu.
use super::*;
use crate::game::{Action as Play, CaptureMark, Game, Player, TileColor};
use crate::puzzle::{is_crown_win, PuzzleSpec};
use apa_kan_core::characters::CharacterId;
use std::sync::OnceLock;

const ADD: Play = Play::Add { bench_index: 0, node: 0 };

#[allow(clippy::expect_used)]
fn spec() -> &'static PuzzleSpec {
	static SPEC: OnceLock<PuzzleSpec> = OnceLock::new();
	SPEC.get_or_init(|| {
		PuzzleSpec::from_toml_str(
			r#"
par = 2
[board]
name = "Practice tree"
crowns = [2, 4]
[board.geometry]
kind = "graph"
nodes = [[0.50, 0.82], [0.34, 0.53], [0.20, 0.23], [0.66, 0.53], [0.80, 0.23]]
edges = [[0, 1], [1, 2], [0, 3], [3, 4]]
[board.spawns]
open = [0]

[[crowns]]
node = 2
color = "green"
[[crowns]]
node = 4
color = "orange"

[[hand]]
colors = ["green"]
dots = 2
capture = "dot"
"#,
		)
		.expect("embedded practice tree parses")
	})
}

#[allow(clippy::expect_used)]
fn position(step: usize) -> Game {
	let mut game = spec().build_game().expect("valid practice tree");
	let squib = game.bench(Player::One)[0]
		.with_character(CharacterId::parse("squib").expect("bundled Squib"));
	game.set_bench(Player::One, vec![squib]);
	let orange = game
		.alloc_tile(Player::One, TileColor::Orange, 1, 2)
		.with_character(CharacterId::parse("springfall").expect("bundled Springfall"))
		.with_capture(CaptureMark::Dot);
	game.place_tile(4, orange);
	if step == 1 {
		game.apply(ADD).expect("the gold root is a legal start");
	}
	game
}

pub(super) fn lesson(step: usize) -> Lesson {
	let game = position(step);
	let board = game.board();
	let mut view = Lesson {
		sites: board.positions().iter().map(|&[x, y]| (x as f32, y as f32)).collect(),
		edges: board.arcs().iter().map(|a| (a.from, a.to)).collect(),
		hand: game.bench(Player::One).to_vec(),
		pieces: game.tiles().collect(),
		outline: board.crowns().to_vec(),
		..Lesson::default()
	};
	if step == 0 {
		view.title = "Start at the root";
		view.task = "One leaf is already filled. In Crown Ascent, any ring on your tile can \
			match the color of a leaf.\n\nChoose the green tile and place it on the gold root.";
		view.hint = "Select Squib, then tap the gold site at the bottom.";
		view.success = "Placing a tile uses one action. The green leaf is two steps away.";
		view.gold = vec![0];
	} else {
		view.title = "Reach the last leaf";
		view.task = "Both leaves must be filled at the same time. The two dots on your tile \
			give you exactly two steps.";
		view.hint = "Choose Squib at the root. Count up the left branch to the green leaf.";
		view.success = "Both leaves are full. Two actions, right on par. Par is a target. \
			You can always keep going past it.";
		view.gold = vec![2];
	}
	view
}

pub(super) fn play(p: &mut Practice, a: Action) {
	use Action::{Hand, Site};
	let placing = p.step == 0;
	let source = if placing { Hand(0) } else { Site(0) };
	if a == source {
		p.selected = Some(source);
		p.feedback = "";
		return;
	}
	let Site(node) = a else { return };
	if usize::from(node) >= p.lesson.sites.len() {
		return;
	}
	if p.selected != Some(source) {
		p.feedback = if placing {
			"New tiles start on gold. Choose the green tile first."
		} else {
			"Leave the orange leaf filled. Choose Squib at the root first."
		};
		return;
	}
	let mut game = position(p.step);
	let action =
		if placing { Play::Add { bench_index: 0, node } } else { Play::Move { from: 0, to: node } };
	if game.apply(action).is_err() {
		p.feedback = if placing {
			"A new tile starts on the gold root."
		} else if node == 4 {
			"The orange leaf is already filled. Look for a green leaf."
		} else {
			"That’s just one step. Follow the left branch for two steps."
		};
		return;
	}
	if !placing && !is_crown_win(game.status()) {
		p.feedback = "Aim for the green leaf so both leaves are filled together.";
		return;
	}
	p.lesson.hand = game.bench(Player::One).to_vec();
	p.lesson.pieces = game.tiles().collect();
	if !placing {
		p.lesson.path = vec![0, 1, 2];
	}
	p.solve();
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::GameStatus;
	use Action::{Hand, Site};

	const WALK: Play = Play::Move { from: 0, to: 2 };

	#[test]
	fn two_actions_win_only_when_both_leaves_match() -> Result<(), String> {
		let mut game = position(0);
		let orange = game.tile_at(4);
		assert!(game.rules().solo);
		assert_ne!(game.board().name(), PuzzleSpec::grove().board.name);
		assert_eq!(game.board().spawns(), &[0]);
		assert_eq!(game.crown_progress(), (1, 2));
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.legal_adds(), [ADD]);
		assert_eq!(game.bench(Player::One)[0].character.as_str(), "squib");
		assert_eq!(game.bench(Player::One)[0].dots, 2);
		assert_eq!(game.bench(Player::One)[0].capture, CaptureMark::Dot);
		game.apply(ADD)?;
		assert_eq!(game.turn_count(), 1);
		assert_eq!(game.crown_progress(), (1, 2));
		assert_eq!(game.status(), GameStatus::InProgress);
		assert_eq!(game.legal_destinations(0), [2]);
		assert_eq!(game.move_path(0, 2), Some(vec![0, 1]));
		game.apply(WALK)?;
		assert_eq!(game.crown_progress(), (2, 2));
		assert_eq!(game.tile_at(4), orange);
		assert!(is_crown_win(game.status()));
		assert_eq!(spec().par, Some(Course::Puzzle.len() as u32));
		Ok(())
	}

	#[test]
	fn second_ring_matches_the_leaf_but_needs_support_to_move() -> Result<(), String> {
		let mut game = position(0);
		let tile = game.alloc_rings(Player::One, &[TileColor::Blue, TileColor::Green], 1, 2);
		let green = game.crown_slots()[0];
		assert_eq!(green.node, 2);
		assert!(!green.accepts(game.alloc_tile(Player::One, TileColor::Blue, 1, 2)));
		assert!(green.accepts(tile));
		game.set_bench(Player::One, vec![tile]);
		let mut stranded = game.clone();
		stranded.apply(ADD)?;
		assert!(stranded.legal_destinations(0).is_empty());
		assert!(stranded.apply(WALK).is_err());
		let helper = game.alloc_tile(Player::One, TileColor::Blue, 1, 1);
		game.place_tile(3, helper);
		game.apply(ADD)?;
		game.apply(WALK)?;
		assert!(is_crown_win(game.status()));
		Ok(())
	}

	#[test]
	fn wrong_taps_spend_nothing_and_retry_rebuilds_the_root() {
		let mut add = Practice::new(Course::Puzzle, 0);
		add.input(Site(2));
		assert!(add.feedback.contains("gold"));
		add.input(Hand(0));
		add.input(Site(2));
		assert!(!add.solved);
		assert_eq!(add.lesson.hand.len(), 1);
		assert_eq!(add.lesson.pieces.len(), 1);
		add.input(Site(0));
		assert!(add.solved && add.lesson.hand.is_empty());
		let mut walk = Practice::new(Course::Puzzle, 1);
		assert_eq!(walk.lesson.pieces, add.lesson.pieces);
		walk.input(Site(0));
		for site in [1, 3, 4] {
			walk.input(Site(site));
			assert_eq!(walk.lesson.pieces, add.lesson.pieces);
			assert!(!walk.feedback.is_empty() && !walk.solved);
		}
		walk.input(Site(2));
		assert!(walk.solved);
		assert_eq!(walk.lesson.path, [0, 1, 2]);
		let retry = Practice::new(Course::Puzzle, 1);
		assert_eq!(retry.lesson.pieces, add.lesson.pieces);
		assert!(!retry.solved && retry.selected.is_none() && retry.lesson.path.is_empty());
	}
}
