//! Two independent Rosette 8 positions, each resolved by the live rules.
use super::*;
use crate::characters::CharacterId;
use crate::game::{
	Action as Move, CaptureMark, EndReason, Game, GameStatus, Player,
	Player::{One, Two},
	RuleSet, TileColor,
	TileColor::*,
};

const OPEN: Move = Move::Add { bench_index: 0, node: 18 };
const SWAP: Move = Move::Swap { from: 0, to: 1 };
const REPLY: Move = Move::Add { bench_index: 0, node: 7 };

fn tile(g: &mut Game, owner: Player, rings: &[TileColor], name: &str) -> Tile {
	g.alloc_rings(owner, rings, rings.len() as u8, 1)
		.with_capture(CaptureMark::Dot)
		.with_character(CharacterId::parse(name).unwrap_or_else(CharacterId::faceless))
}

fn opening() -> Game {
	let mut g = Game::empty(RuleSet::default());
	let squib = tile(&mut g, One, &[Green], "squib");
	let cadredl = tile(&mut g, Two, &[LavenderPink], "cadredl");
	g.set_bench(One, vec![squib]);
	g.set_bench(Two, vec![cadredl]);
	g
}

/// The midgame is a fresh snapshot. Derive the previous player's pending
/// masks from occupancy, then give ivory the single reply.
fn pending() -> Game {
	let mut g = opening();
	g.force_post_opening();
	g.set_bench(One, vec![]);
	for (node, owner, rings, name) in [
		(0, One, &[Green][..], "squib"),
		(2, One, &[Green], "tissen"),
		(3, One, &[Green, Orange], "harteld"),
		(5, One, &[Green], "waking-rose"),
		(6, One, &[Green], "captain"),
		(1, Two, &[Blue, Green, Orange], "zaster"),
		(18, Two, &[Green, Orange], "captain"),
		(20, Two, &[Orange, Green], "westerlit"),
		(21, Two, &[Green, Orange], "springfall"),
		(23, Two, &[Green], "tissen"),
	] {
		let piece = tile(&mut g, owner, rings, name);
		g.place_tile(node, piece);
	}
	g.set_current(Two);
	g.refresh_pattern_from_board();
	g.set_current(One);
	g
}

fn marked(g: &Game) -> Vec<u8> {
	g.pattern_hold()
		.and_then(|h| h.masks.first())
		.map(|m| m.nodes())
		.unwrap_or_default()
}

#[allow(clippy::expect_used)]
fn switched() -> Game {
	let mut g = pending();
	g.apply(SWAP).expect("the practice swap is legal");
	g
}

pub(super) fn lesson(step: usize) -> Lesson {
	let g = match step {
		0 => opening(),
		1 => pending(),
		_ => switched(),
	};
	let mut view = Lesson {
		sites: crate::pattern_cards::mini_nodes(1., 1.)
			.into_iter()
			.map(|(_, x, y)| (x, y))
			.collect(),
		pieces: g.tiles().collect(),
		hand: g.bench(One).to_vec(),
		..Lesson::default()
	};
	match step {
		0 => {
			view.title = "Start at home";
			view.task = "With both decks ready, take turns adding three tiles each, one per turn while legal.\n\nPick Squib and add it to the outlined home site.";
			view.hint = "Pick the green tile. Look for the outline just below the center.";
			view.success = "At home you can’t score a pattern. For defense, add circles to rings. Diamond pressure must exceed that total to capture.";
			view.gold = g.team_spawn_zone(One).to_vec();
			view.outline = vec![18];
		}
		1 => {
			view.title = "Break their Seed";
			view.task = "A Seed links three neighboring inner sites through two shoulders. Your rival wins if they keep all five marked sites.\n\nSwap the outlined ivory tile with the charcoal tile to its right.";
			view.hint =
				"Choose Squib in the center, then tap the charcoal tile directly to the right.";
			view.success = "That swap broke their Seed. The tile you moved now joins your other four tiles in a Seed of your own.";
			view.gold = marked(&g);
			view.outline = vec![0];
		}
		_ => {
			view.title = "Hold for one reply";
			view.task = "You need to keep these same five sites through the rival’s next action.";
			view.hint = "Play their reply. Watch the five outlined sites as your rival adds a tile at home.";
			view.success = "You still own all five marked sites, so you win. Any of the three patterns can win this way.";
			view.outline = marked(&g);
		}
	}
	view
}

fn defend(p: &mut Practice, node: u8) {
	let mut g = pending();
	if g.tile_at(node).is_some_and(|t| t.owner == One) {
		p.selected = Some(Action::Site(node));
		p.feedback = "";
		return;
	}
	let Some(Action::Site(from)) = p.selected else {
		p.feedback = "Choose an ivory tile first. It’s your turn to break their Seed.";
		return;
	};
	let action = if g.tile_at(node).is_some() {
		Move::Swap { from, to: node }
	} else {
		Move::Move { from, to: node }
	};
	if g.apply(action).is_err() {
		p.feedback = "To swap, start with a single plain ring next to the rival.";
	} else if g.status() == (GameStatus::Won { winner: Two, reason: EndReason::PatternHold }) {
		// Discard the losing branch. The visible board remains ready for retry.
		p.selected = None;
		p.feedback = "They’d keep all five sites and win. Try swapping to the right.";
	} else if action != SWAP {
		p.feedback = "That also breaks their Seed. Swap from the outlined site to make your own.";
	} else if g.pattern_hold().is_some_and(|h| h.player == One) {
		p.phase = 1;
		p.selected = None;
		p.lesson.pieces = g.tiles().collect();
		p.lesson.gold.retain(|&n| n != 1);
		p.lesson.outline = vec![1];
		p.feedback = "Their four marked tiles no longer form a Seed. Look at your new formation.";
	}
}

pub(super) fn play(p: &mut Practice, a: Action) {
	use Action::{Hand, Next, Reply, Site};
	match (p.step, a) {
		(0, Hand(0)) => {
			p.selected = Some(a);
			p.feedback = "";
		}
		(0, Site(node)) => {
			let mut g = opening();
			let action = Move::Add { bench_index: 0, node };
			if p.selected != Some(Hand(0)) {
				p.feedback = "Choose Squib from your hand first.";
			} else if g.apply(action).is_err() {
				p.feedback = "New tiles start on your gold home sites.";
			} else if action != OPEN {
				p.feedback = "That home site works too. Aim for the one with the outline.";
			} else {
				p.lesson.pieces = g.tiles().collect();
				p.lesson.hand.clear();
				p.solve();
			}
		}
		(1, Next) if p.phase == 1 => {
			p.phase = 0;
			p.lesson.gold.clear();
			p.lesson.outline = marked(&switched());
			p.solve();
		}
		(1, Site(node)) if p.phase == 0 => defend(p, node),
		(2, Reply) if !p.solved => {
			let mut g = switched();
			if g.apply(REPLY).is_ok()
				&& g.status() == (GameStatus::Won { winner: One, reason: EndReason::PatternHold })
			{
				p.lesson.pieces = g.tiles().collect();
				p.solve();
			}
		}
		_ => {}
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	use crate::pattern::Family;

	#[test]
	fn opening_and_home_ids() {
		let mut g = opening();
		assert_eq!(g.board().name(), "rosette-8");
		assert_eq!(g.team_spawn_zone(One), [17, 18, 19, 20]);
		assert_eq!(g.add_target_nodes(), g.team_spawn_zone(One));
		for side in [One, Two] {
			assert_eq!(g.team_opening_adds_owed(side), 3);
		}
		g.apply(OPEN).unwrap();
		assert_eq!(g.tile_at(18).unwrap().character.as_str(), "squib");
		assert_eq!(g.status(), GameStatus::InProgress);
		assert_eq!(g.current_player(), Two);
		assert_eq!(g.team_opening_adds_owed(One), 2);
		let view = lesson(0);
		assert_eq!(view.sites.len(), 25);
		assert!((view.sites[0].0 - 0.5).abs() < 1e-5);
		assert!(view.sites[18].1 > view.sites[0].1);
		assert!(view.sites[7].1 < view.sites[0].1);
	}

	#[test]
	fn pending_hold_changes_hands_then_survives() {
		let mut g = pending();
		assert_eq!(g.status(), GameStatus::InProgress);
		assert_eq!(g.current_player(), One);
		assert_eq!(g.pattern_hold().unwrap().player, Two);
		assert_eq!(g.pattern_hold().unwrap().masks.len(), 1);
		assert_eq!(g.pattern_hold().unwrap().masks[0].family, Family::Seed);
		assert_eq!(marked(&g), [1, 18, 20, 21, 23]);
		assert!(g.pattern_complete_masks(One).is_empty());
		assert!(g.overwhelmed_nodes().is_empty());
		assert!(g.surrounded_nodes().is_empty());
		for side in [One, Two] {
			assert_eq!(g.team_opening_adds_owed(side), 0);
			let mut check = g.clone();
			check.set_current(side);
			assert!(!check.legal_actions().is_empty());
		}
		let original = (g.tile_at(0), g.tile_at(1));
		assert!(g.legal_actions().contains(&SWAP));
		let outcome = g.apply(SWAP).unwrap();
		assert!(outcome.removals.is_empty() && outcome.flips.is_empty());
		assert_eq!((g.tile_at(1), g.tile_at(0)), original);
		// Charcoal lost site 1 and its Seed. Only
		// the acting player can arm a new Hold on this turn.
		assert!(!g.pattern_complete_masks(Two).iter().any(|m| m.family == Family::Seed));
		assert_eq!(g.pattern_hold().unwrap().player, One);
		assert_eq!(g.pattern_hold().unwrap().masks.len(), 1);
		assert_eq!(g.pattern_hold().unwrap().masks[0].family, Family::Seed);
		assert_eq!(marked(&g), [1, 2, 3, 5, 6]);
		assert_eq!(g.status(), GameStatus::InProgress);
		assert_eq!(g.current_player(), Two);
		assert!(g.legal_actions().contains(&REPLY));
		let outcome = g.apply(REPLY).unwrap();
		assert!(outcome.removals.is_empty() && outcome.flips.is_empty());
		assert_eq!(g.turn_count(), 2);
		assert_eq!(g.tile_at(7).unwrap().character.as_str(), "cadredl");
		assert_eq!(g.status(), GameStatus::Won { winner: One, reason: EndReason::PatternHold });
		assert_eq!(g.pattern_report().unwrap().hits[0].mask.nodes(), [1, 2, 3, 5, 6]);
	}

	#[test]
	fn alternate_home_and_single_scripted_reply() {
		let mut p = Practice::new(Course::Duel, 0);
		p.input(Action::Hand(0));
		p.input(Action::Site(19));
		assert!(p.feedback.contains("works too"));
		assert!(!p.solved && p.lesson.pieces.is_empty());
		p.input(Action::Site(18));
		assert!(p.solved && p.lesson.hand.is_empty());
		assert_eq!(p.lesson.pieces[0].0, 18);

		let mut p = Practice::new(Course::Duel, 2);
		assert!(!p.solved);
		p.input(Action::Reply);
		assert!(p.solved);
		let solved = p.lesson.pieces.clone();
		assert_eq!(solved.len(), 11);
		assert!(solved.iter().any(|(id, tile)| *id == 7 && tile.owner == Two));
		p.input(Action::Reply);
		assert_eq!(p.lesson.pieces, solved);
		assert_eq!(p.lesson.outline, [1, 2, 3, 5, 6]);
	}

	#[test]
	fn ineffective_move_loses_but_a_retry_is_clean() {
		let mut g = pending();
		g.apply(Move::Move { from: 0, to: 9 }).unwrap();
		assert_eq!(g.status(), GameStatus::Won { winner: Two, reason: EndReason::PatternHold });
		assert_eq!(g.pattern_report().unwrap().hits[0].mask.nodes(), [1, 18, 20, 21, 23]);
		let mut p = Practice::new(Course::Duel, 1);
		let before = p.lesson.pieces.clone();
		p.input(Action::Site(0));
		p.input(Action::Site(9));
		assert!(p.feedback.contains("win"));
		p.input(Action::Site(2));
		p.input(Action::Site(1));
		assert!(p.feedback.contains("also breaks"));
		assert_eq!(p.lesson.pieces, before);
		assert!(!p.solved);
		p.input(Action::Site(0));
		p.input(Action::Site(1));
		assert_eq!(p.phase, 1);
		assert_eq!(p.lesson.gold, [18, 20, 21, 23]);
		p.input(Action::Next);
		assert!(p.solved);
		assert_eq!(p.lesson.outline, [1, 2, 3, 5, 6]);
		assert_eq!(p.lesson.pieces, lesson(2).pieces);
	}
}
