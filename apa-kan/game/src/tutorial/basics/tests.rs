use super::*;
use crate::game::CaptureDest;
use Action::{Answer, Hand, Hint, Next, Site};

fn practice(step: usize) -> Practice {
	Practice::new(Course::Basics, step)
}

#[test]
fn harteld_counts_dots_and_preserves_the_tile_after_a_wrong_choice() {
	let mut p = practice(Marks.index());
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
	let mut p = practice(Join.index());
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
	let mut p = practice(Capture.index());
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
		assert_eq!(placed.tile_effective_weight(3), Some(2));
		assert_eq!(placed.tile_effective_weight(4), Some(2));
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
fn two_step_fork_accepts_and_traces_both_routes() -> Result<(), String> {
	let mut p = practice(Walk.index());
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
	for to in [2, 4] {
		let mut branch = p.clone();
		branch.input(Site(to));
		assert!(branch.solved);
		assert_eq!(branch.lesson.path, [0, 1, to]);
		assert_eq!(branch.lesson.pieces, [(to, g.tile_at(0).unwrap())]);
	}
	Ok(())
}

#[test]
fn both_can_reach_gold_but_only_a_has_starting_support() {
	let mut p = practice(Helper.index());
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
	let mut p = practice(Swap.index());
	p.lesson.sites.push((0.5, 0.08));
	p.lesson.edges.push((4, 5));
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	let ivory = p.lesson.pieces[0].1;
	let partner = p.lesson.pieces[1].1;
	assert_eq!((ivory.owner, partner.owner), (One, One));
	assert!(g.practice_interaction(Play::Swap { from: 2, to: 1 }).is_err());
	let (swapped, removed) = g.practice_interaction(Play::Swap { from: 1, to: 2 })?;
	assert!(removed.is_empty() && swapped.surrounded_nodes().is_empty());
	assert_eq!(swapped.tile_at(1), Some(partner));
	assert_eq!(swapped.tile_at(2), Some(ivory));
	assert!(swapped.practice_interaction(Play::Swap { from: 2, to: 1 }).is_err());
	let (first, _) = swapped.practice_interaction(Play::Move { from: 2, to: 4 })?;
	let (second, _) = first.practice_interaction(Play::Move { from: 4, to: 5 })?;
	for (board, banned) in [(&swapped, true), (&first, true), (&second, false)] {
		assert_eq!(board.no_return_blocks(ivory.id, 1), banned);
		assert_eq!(board.no_return_blocks(partner.id, 2), banned);
	}
	p.input(Site(2));
	assert!(!p.solved && p.selected.is_none());
	p.input(Site(1));
	p.input(Site(2));
	assert!(p.solved);
	assert_eq!(p.lesson.pieces, [(1, partner), (2, ivory)]);
	Ok(())
}

#[test]
fn same_character_and_rings_can_belong_to_opposite_sides() {
	let mut p = practice(Owner.index());
	let [(a, rival), (b, ours)] = p.lesson.pieces[..] else { panic!("expected two tiles") };
	assert_eq!(rival.character, ours.character);
	assert_eq!(rival.rings, ours.rings);
	assert_eq!((rival.owner, ours.owner), (Two, One));
	p.input(Site(a));
	assert!(!p.solved && p.feedback.contains("Charcoal"));
	p.input(Site(b));
	assert!(!p.solved);
	p.input(Site(3));
	assert!(!p.solved && p.feedback.contains("orange"));
	assert_eq!(p.selected, Some(Site(b)));
	p.input(Site(2));
	assert!(p.offers_first_steps());
}

#[test]
fn one_green_ring_connects_the_first_link() {
	let mut p = practice(Match.index());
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
		(Tie.index(), 3, 1, 1, "green hit", vec![3, 2]),
		(Pair.index(), 1, 3, 2, "one neighbor", vec![1, 2]),
		(Route.index(), 1, 3, 1, "rival", vec![1, 6, 2]),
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
		if step == Route.index() {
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
	let mut p = practice(Chain.index());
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

#[test]
fn start_with_one_move_then_cross_empty_compatible_and_blocked_paths() {
	for (exercise, wrong, why, goal, path) in [
		(First, 2, "one line", 1, vec![0, 1]),
		(Open, 1, "two steps", 2, vec![0, 1, 2]),
		(Crossing, 1, "one step", 2, vec![0, 1, 2]),
		(Blocked, 2, "blocks", 4, vec![0, 3, 4]),
	] {
		let mut p = practice(exercise.index());
		let g = setup(&p.lesson, RuleSet::pattern_maker());
		assert!(!g.legal_destinations(0).contains(&wrong));
		assert!(g.legal_destinations(0).contains(&goal));
		p.input(Site(0));
		p.input(Site(wrong));
		assert!(!p.solved && p.feedback.contains(why), "{exercise:?}: {}", p.feedback);
		assert_eq!(p.selected, Some(Site(0)));
		p.input(Site(goal));
		assert!(p.solved, "{exercise:?}: {}", p.feedback);
		assert_eq!(p.lesson.path, path);
	}
}

#[test]
fn compare_each_contact_and_show_both_endpoint_scores_before_removal() {
	for (exercise, wrong, why, right, effect, scores, removed) in [
		(Miss, 1, "link", 0, (0, 1), [(2, 1), (1, 1)], vec![]),
		(Capture, 0, "matches", 2, (0, 2), [(2, 2), (1, 2)], vec![4]),
		(Resist, 0, "matches", 2, (0, 2), [(2, 2), (2, 2)], vec![]),
		(Trade, 0, "matches", 2, (0, 3), [(2, 3), (1, 3)], vec![3, 4]),
		(Cancel, 0, "nothing hits", 2, (0, 0), [(2, 0), (2, 0)], vec![]),
		(Bead, 0, "hit", 1, (1, 0), [(3, 0), (3, 0)], vec![]),
		(Braid, 0, "incomplete", 1, (2, 0), [(4, 0), (4, 0)], vec![]),
	] {
		let mut p = practice(exercise.index());
		let before = p.lesson.pieces.clone();
		p.input(Hand(wrong));
		p.input(Site(3));
		assert!(!p.solved && p.feedback.contains(why), "{exercise:?}: {}", p.feedback);
		assert_eq!(p.lesson.pieces, before);
		assert_eq!(p.selected, Some(Hand(wrong)));
		assert_eq!(p.phase, 0);
		let preview = p.contact.as_ref().unwrap();
		assert!(preview.removed.is_empty());
		if exercise == Bead {
			assert_eq!(preview.effect, (0, 0));
		} else if exercise == Braid {
			assert_eq!(preview.effect, (0, 1));
		}
		p.input(Hand(right));
		assert!(p.contact.is_none());
		p.input(Site(3));
		let result = p.contact.as_ref().unwrap();
		assert_eq!(result.tied, exercise == Cancel);
		assert_eq!(result.effect, effect, "{exercise:?}");
		assert_eq!(result.scores, scores, "{exercise:?}");
		assert_eq!(p.lesson.pieces.len(), 2);
		if effect.1 > 0 {
			assert_eq!(p.phase, 1);
			assert!(!p.solved);
			p.input(Next);
		}
		assert!(p.solved, "{exercise:?}: {}", p.feedback);
		assert_eq!(p.lesson.pieces.len(), 2 - removed.len());
		for node in removed {
			assert!(!p.lesson.pieces.iter().any(|(id, _)| *id == node));
		}
	}
}
