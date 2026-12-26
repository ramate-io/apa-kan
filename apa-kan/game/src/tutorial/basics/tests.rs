use super::*;
use Action::{Answer, Hand, Hint, Next, Site};

fn practice(step: usize) -> Practice {
	Practice::new(Course::Basics, step)
}

#[test]
fn harteld_counts_dots_and_preserves_the_tile_after_a_wrong_choice() {
	let mut p = practice(0);
	let harteld = p.lesson.hand[0];
	assert_eq!(harteld.character.as_str(), "harteld");
	assert_eq!((harteld.owner, harteld.dots, harteld.capture), (One, 2, CaptureMark::Dot));
	assert_eq!(&harteld.rings[..2], &[Green, Orange]);
	for value in [1, 3] {
		p.input(Answer(value));
		assert!(!p.solved && p.feedback.contains("bottom"));
		assert_eq!(p.lesson.hand, [harteld]);
	}
	p.input(Hint);
	assert!(p.hint && !p.lesson.hint.is_empty());
	p.input(Answer(2));
	assert!(p.solved && !p.hint);
}

#[test]
fn only_harteld_connects_both_neighbors() -> Result<(), String> {
	let mut p = practice(3);
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	for (index, left, right, missing) in [(0, 1, 0, "orange"), (2, 0, 1, "green"), (1, 1, 1, "")] {
		let tile = p.lesson.hand[index];
		let (placed, _) = g.practice_interaction(Play::Add { bench_index: index, node: 1 })?;
		assert_eq!(placed.edge_score(tile, p.lesson.pieces[0].1).0, left);
		assert_eq!(placed.edge_score(tile, p.lesson.pieces[1].1).0, right);
		p.input(Hand(index as u8));
		p.input(Site(1));
		if index == 1 {
			assert!(p.solved && p.lesson.hand.is_empty());
			assert_eq!(p.lesson.path, [0, 1, 2]);
			assert_eq!(p.lesson.pieces, placed.tiles().collect::<Vec<_>>());
		} else {
			assert!(!p.solved && p.feedback.contains(missing));
			assert_eq!(p.lesson.hand, g.bench(One));
			assert_eq!(p.lesson.pieces, g.tiles().collect::<Vec<_>>());
		}
	}
	Ok(())
}

#[test]
fn only_the_blue_zag_takes_the_rival_and_shows_both_hits_before_discard() -> Result<(), String> {
	let mut p = practice(4);
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	let tissen = p.lesson.hand[2];
	assert_eq!(tissen.character.as_str(), "tissen");
	for index in 0..3 {
		let (placed, casualties) =
			g.practice_interaction(Play::Add { bench_index: index, node: 3 })?;
		assert!(placed.surrounded_nodes().is_empty());
		p.input(Hand(index as u8));
		p.input(Site(3));
		assert!(!p.solved);
		if index < 2 {
			assert!(casualties.is_empty());
			assert_eq!(p.phase, 0);
			assert_eq!(p.lesson.hand.len(), 3);
			assert!(p.feedback.contains(if index == 0 { "matches" } else { "Green" }));
			continue;
		}
		assert_eq!(placed.tile_effective_weight(3), Some(1));
		assert_eq!(placed.tile_effective_weight(4), Some(1));
		assert_eq!(placed.overwhelmed_nodes(), [4]);
		assert_eq!(casualties.len(), 1);
		assert_eq!(casualties[0].node, 4);
		assert_eq!(casualties[0].dest, CaptureDest::Discard);
		assert_eq!(p.phase, 1);
		assert_eq!(p.lesson.path, [3, 4]);
		assert_eq!(p.lesson.pieces, placed.tiles().collect::<Vec<_>>());
		p.input(Next);
		assert!(p.solved);
		assert_eq!(p.lesson.pieces, [(3, tissen)]);
	}
	Ok(())
}

#[test]
fn two_step_fork_has_two_legal_destinations_but_only_one_flag() -> Result<(), String> {
	let mut p = practice(5);
	let g = setup(&p.lesson, RuleSet::puzzle());
	assert_eq!(g.legal_destinations(0), [2, 4]);
	for to in [2, 4] {
		let mut branch = g.clone();
		branch.apply(Play::Move { from: 0, to })?;
		assert_eq!(branch.tile_at(to), g.tile_at(0));
	}
	p.input(Site(0));
	p.input(Site(1));
	assert!(!p.solved && p.feedback.contains("two steps"));
	p.input(Site(4));
	assert!(!p.solved && p.feedback.contains("works too"));
	p.input(Site(2));
	assert!(p.solved);
	assert_eq!(p.lesson.path, [0, 1, 2]);
	assert_eq!(p.lesson.pieces, [(2, lesson(5).pieces[0].1)]);
	Ok(())
}

#[test]
fn both_can_reach_gold_but_only_a_has_starting_support() {
	let mut p = practice(6);
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	for (site, supported) in [(1, true), (3, false)] {
		assert!(g.destinations(site).contains(&2));
		assert_eq!(g.legal_destinations(site).contains(&2), supported);
		assert_eq!(g.practice_interaction(Play::Move { from: site, to: 2 }).is_ok(), supported);
	}
	p.input(Site(3));
	assert!(p.selected.is_none() && p.feedback.contains("neighbor"));
	p.input(Site(1));
	p.input(Site(2));
	assert!(p.solved);
	assert_eq!(p.lesson.path, [1, 2]);
	assert_eq!(setup(&p.lesson, RuleSet::pattern_maker()).tile_at(2), g.tile_at(1));
}

#[test]
fn swap_keeps_owners_and_blocks_both_returns_for_two_actions() -> Result<(), String> {
	let mut p = practice(10);
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	let ivory = p.lesson.pieces[0].1;
	let charcoal = p.lesson.pieces[1].1;
	assert_eq!((ivory.owner, charcoal.owner), (One, Two));
	assert!(g.practice_interaction(Play::Swap { from: 2, to: 1 }).is_err());
	let (swapped, removed) = g.practice_interaction(Play::Swap { from: 1, to: 2 })?;
	assert!(removed.is_empty() && swapped.surrounded_nodes().is_empty());
	assert_eq!(swapped.tile_at(1), Some(charcoal));
	assert_eq!(swapped.tile_at(2), Some(ivory));
	assert!(swapped.practice_interaction(Play::Swap { from: 2, to: 1 }).is_err());
	let mut reply = swapped.clone();
	reply.set_current(Two);
	let (mut first, _) = reply.practice_interaction(Play::Move { from: 1, to: 0 })?;
	first.set_current(One);
	let (second, _) = first.practice_interaction(Play::Move { from: 2, to: 3 })?;
	for (board, banned) in [(&swapped, true), (&first, true), (&second, false)] {
		assert_eq!(board.no_return_blocks(ivory.id, 1), banned);
		assert_eq!(board.no_return_blocks(charcoal.id, 2), banned);
	}
	p.input(Site(2));
	assert!(!p.solved && p.selected.is_none());
	p.input(Site(1));
	p.input(Site(2));
	assert!(p.solved);
	assert_eq!(p.lesson.pieces, [(1, charcoal), (2, ivory)]);
	Ok(())
}

#[test]
fn same_character_and_rings_can_belong_to_opposite_sides() {
	let mut p = practice(1);
	let [(a, rival), (b, ours)] = p.lesson.pieces[..] else { panic!("expected two tiles") };
	assert_eq!(rival.character, ours.character);
	assert_eq!(rival.rings, ours.rings);
	assert_eq!((rival.owner, ours.owner), (Two, One));
	p.input(Site(a));
	assert!(!p.solved && p.feedback.contains("Charcoal"));
	p.input(Site(b));
	assert!(p.solved);
	assert_eq!(p.lesson.outline, [b]);
}

#[test]
fn one_green_ring_connects_the_first_link() {
	let mut p = practice(2);
	let before = p.lesson.pieces.clone();
	p.input(Hand(0));
	p.input(Site(1));
	assert!(!p.solved && p.feedback.contains("green"));
	assert_eq!(p.lesson.pieces, before);
	p.input(Hand(1));
	p.input(Site(1));
	assert!(p.solved);
	assert_eq!(p.lesson.path, [0, 1]);
}

#[test]
fn movement_challenges_count_friendly_neighbors_and_trace_the_entire_move() -> Result<(), String> {
	for (step, from, other, helpers, reason, path) in [
		(7, 3, 1, 1, "green hit", vec![3, 2]),
		(8, 1, 3, 2, "one neighbor", vec![1, 2]),
		(9, 1, 3, 1, "rival", vec![1, 6, 2]),
	] {
		let mut p = practice(step);
		let g = setup(&p.lesson, RuleSet::pattern_maker());
		assert_eq!(g.support_count(from), helpers);
		assert_eq!(g.support_count(other), helpers - 1);
		assert!(g.destinations(other).contains(&2));
		assert!(!g.legal_destinations(other).contains(&2));
		assert!(g.legal_destinations(from).contains(&2));
		let (board, removed) = g.practice_interaction(Play::Move { from, to: 2 })?;
		assert!(removed.is_empty(), "step {step}: {removed:?}");
		p.input(Site(other));
		assert!(p.selected.is_none() && p.feedback.contains(reason));
		p.input(Site(from));
		if step == 9 {
			p.input(Site(6));
			assert!(!p.solved && p.feedback.contains("two steps"));
		}
		assert_eq!(p.lesson.pieces, g.tiles().collect::<Vec<_>>());
		p.input(Site(2));
		assert!(p.solved);
		assert_eq!(p.lesson.path, path);
		assert_eq!(p.lesson.pieces, board.tiles().collect::<Vec<_>>());
	}
	Ok(())
}

#[test]
fn chain_needs_fresh_support_after_the_first_hop() -> Result<(), String> {
	let mut p = practice(11);
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	p.input(Site(5));
	assert!(p.selected.is_none());
	p.input(Site(0));
	p.input(Site(1));
	assert!(p.chain.as_ref().unwrap().tile_at(0).is_some());
	p.input(Site(2));
	let (first, _) = g.practice_interaction(Play::Move { from: 0, to: 2 })?;
	assert_eq!(p.lesson.pieces, first.tiles().collect::<Vec<_>>());
	assert!(first.practice_interaction(Play::Move { from: 2, to: 4 }).is_err());
	p.input(Site(2));
	assert!(p.selected.is_none() && p.feedback.contains("no helper"));
	p.input(Site(4));
	assert!(!p.solved && p.lesson.gold == [6]);
	p.input(Site(5));
	p.input(Site(6));
	let (second, _) = first.practice_interaction(Play::Move { from: 5, to: 6 })?;
	assert_eq!(p.lesson.pieces, second.tiles().collect::<Vec<_>>());
	assert!(p.chain.as_ref().unwrap().no_return_blocks(g.tile_at(0).unwrap().id, 0));
	assert!(!p.solved && p.lesson.gold == [4]);
	p.input(Site(2));
	p.input(Site(4));
	let (end, _) = second.practice_interaction(Play::Move { from: 2, to: 4 })?;
	assert!(p.solved && p.lesson.gold.is_empty());
	assert_eq!(p.lesson.pieces, end.tiles().collect::<Vec<_>>());
	assert_eq!(p.lesson.path, [2, 3, 4]);
	Ok(())
}
