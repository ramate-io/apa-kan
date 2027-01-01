//! Hold the resolved contact on screen before showing simultaneous removals.
//! A wrong attempt keeps the same preview and hand for another try.
use super::*;
use crate::game::Removal;

#[derive(Clone, Debug)]
pub(crate) struct Contact {
	pub effect: (i32, i32),
	pub tied: bool,
	/// Defense and total pressure for the left and right endpoints.
	pub scores: [(i32, i32); 2],
	pub removed: Vec<u8>,
}

pub(super) fn lesson(exercise: Basic) -> Lesson {
	let mut neighbor = Tile { owner: Two, ..tile("captain", 5, &[Blue], 1) };
	let mut l = Lesson {
		sites: vec![(0.13, 0.14), (0.50, 0.14), (0.87, 0.14), (0.26, 0.58), (0.74, 0.58)],
		edges: vec![(0, 1), (1, 2), (2, 4), (4, 3), (3, 0)],
		gold: vec![3],
		..Default::default()
	};
	let plain = tile("hartish", 1, &[Orange, Blue], 1).with_capture(CaptureMark::Triangle);
	let miss = tile("melets", 2, &[Orange, Green], 1).with_capture(CaptureMark::Triangle);
	match exercise {
		Miss => {
			l.title = "A harmless miss";
			l.task = "Place a tile on gold that shares no color with the blue tile.";
			l.hint = "Look for two plain rings without blue.";
			l.success = "In puzzles a plain miss adds no pressure. In head-to-head it adds one.";
			l.hand = vec![miss, plain];
		}
		Capture | Resist | Trade | Cancel => {
			let choice = |name, id, color, zag| {
				let mut t = if exercise == Trade {
					tile(name, id, &[color], 1)
				} else {
					tile(name, id, &[Orange, color], 1)
				}
				.with_capture(CaptureMark::Triangle);
				t.ring_type[usize::from(t.n_rings) - 1] = RingType::from_zag(zag);
				t
			};
			l.hand = vec![
				choice("hartish", 1, Blue, false),
				choice("melets", 2, Green, true),
				choice("tissen", 3, Blue, true),
			];
			l.hint = "Find a zigzag the same color as the rival’s plain blue ring.";
			match exercise {
				Capture => {
					l.title = "Take the blue tile";
					l.task = "A zigzag hits its own color on a neighbor.\n\nPlace a tile on gold that takes the rival and survives.";
					l.success = "Your double stays. The single falls. Your triangle sends the rival to the discard pile.";
				}
				Resist => {
					l.title = "One more ring";
					l.task = "The rival gained a second ring.\n\nTry the same hit on gold.";
					l.success = "Both doubles survive one hit. In puzzles defense is the higher of ring count and total match.";
					neighbor = Tile { owner: Two, ..tile("captain", 5, &[Blue, Teal], 1) };
				}
				Trade => {
					l.title = "A double loss";
					l.task = "Both tiles now have one ring.\n\nMake a hit that removes both.";
					l.success = "Both fell together. A hit can take your tile too.";
				}
				_ => {
					l.title = "An even tie";
					l.task = "Place a tile that matches one color and hits the other.";
					l.hint = "Match the plain orange ring and hit blue.";
					l.success = "The strongest match and hit tie. No link or pressure here. A friendly tie can still help a move.";
					neighbor = Tile { owner: Two, ..tile("captain", 5, &[Blue, Orange], 1) };
				}
			}
		}
		Bead | Braid => {
			neighbor = tile("squib", 5, &[Blue, Green], 1);
			l.hand = vec![plain, tile("harteld", 2, &[Green, Blue], 1)];
			if exercise == Bead {
				neighbor.ring_type[1] = RingType::Bead;
				// No plain match on a miss, so the bead's pressure is visible.
				l.hand[0] = tile("hartish", 1, &[Orange, Teal], 1);
				l.title = "Match the bead";
				l.task =
					"An unmatched bead adds pressure.\n\nMake a positive link with the green bead.";
				l.hint = "The bead needs green on the other tile.";
				l.success = "The green bead matches. Equal matches on one contact count once.";
			} else {
				// Use two braids here. A plain blue ring would create its
				// own positive contact even with an incomplete braid.
				neighbor.ring_type[..2].fill(RingType::Braid);
				for candidate in &mut l.hand {
					candidate.ring_type[..2].fill(RingType::Braid);
				}
				l.title = "Complete the braid";
				l.task = "A braid needs its full set of colors.\n\nMake a positive link on gold.";
				l.hint = "Find both blue and green on the same tile.";
				l.success =
					"Both colors complete a link worth two. Only positive links build a bridge.";
			}
		}
		_ => unreachable!(),
	}
	l.pieces = vec![(4, neighbor)];
	l
}

pub(super) fn resolve(p: &mut Practice, placed: &Game, removals: Vec<Removal>) -> bool {
	let (Some(tile), Some(neighbor)) = (placed.tile_at(3), placed.tile_at(4)) else { return false };
	let (Some(left), Some(right)) = (placed.tile_score(3), placed.tile_score(4)) else {
		return false;
	};
	let channels = placed.edge_channels(tile, neighbor);
	let effect = placed.edge_score(tile, neighbor);
	let tied = channels.match_candidates() > 0 && effect == (0, 0);
	let gone = |id| removals.iter().any(|r| r.node == id);
	let hit = effect.1 > 0;
	let correct = match p.basic() {
		Some(Miss) => effect == (0, 0) && !tied,
		Some(Capture) => hit && gone(4) && !gone(3),
		Some(Resist) => hit && removals.is_empty(),
		Some(Trade) => hit && gone(3) && gone(4),
		Some(Cancel) => tied,
		Some(Bead) => channels.bead_match > 0 && effect.0 > 0,
		Some(Braid) => channels.braid_match > 0 && effect.0 > 0,
		_ => return false,
	};
	p.contact = Some(Contact {
		effect,
		tied,
		scores: [left, right],
		removed: removals.into_iter().map(|r| r.node).collect(),
	});
	if !correct {
		p.feedback = match p.basic() {
			Some(Miss) => "Plain blue makes a link. Try a tile with no blue.",
			Some(Bead) => "No green for the bead. Both tiles take one hit.",
			Some(Braid) => {
				"Blue alone leaves the braid incomplete. In puzzles this adds no pressure."
			}
			Some(Cancel) => "Orange matches but nothing hits blue. Try a blue zigzag.",
			_ if tile.zag_ring_count() > 0 => "Green zigzags hit green. The rival has blue.",
			_ => "Plain blue matches. Look for a zigzag that hits blue.",
		};
		return false;
	}
	p.lesson.path = vec![3, 4];
	if hit {
		p.phase = 1;
		p.feedback = match p.basic() {
			Some(Resist) => "One hit each. Neither reaches two defense. Both stay.",
			Some(Trade) => "Both take one hit. Each reaches its defense at the same time.",
			_ => "One hit each. In puzzles a tile falls when pressure reaches its defense.",
		};
	} else {
		p.solve();
	}
	true
}
