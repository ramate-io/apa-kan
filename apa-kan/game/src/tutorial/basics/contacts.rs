//! Hold the resolved contact on screen before showing simultaneous removals.
//! A wrong attempt keeps the same preview and hand for another try.
use super::*;
use crate::game::{Emblem, Removal};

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
			l.title = "A plain miss";
			l.task = "Place a tile on gold that shares no color with the blue tile.";
			l.hint = "Look for two plain rings without blue.";
			l.success = "One pressure ties one defense. Both stay. A plain miss between friendly tiles can still support a move.";
			l.hand = vec![miss, plain];
		}
		Capture | Resist | Trade | Cancel => {
			// The plain tile constructor deduplicates colors. Keep both zag slots.
			let mut attack = Tile::with_typed_rings(3, One, &[(Blue, RingType::Zag); 2], 2, 1)
				.with_capture(CaptureMark::Triangle);
			attack.character = CharacterId::parse("tissen").unwrap_or_else(CharacterId::faceless);
			if exercise == Cancel {
				attack.rings[0] = Orange;
				attack.ring_type[0] = RingType::Normal;
			}
			if exercise == Trade {
				attack.emblem = Emblem::TwoZagZs;
			}
			let mut green = miss;
			green.ring_type[1] = RingType::Zag;
			l.hand = vec![plain, green, attack];
			l.hint = "Look for two blue zigzags on the same tile.";
			match exercise {
				Capture => {
					l.title = "Take the blue tile";
					l.task = "The same single faces two hits this time.\n\nPlace a tile that takes it and stays.";
					l.success = "Two pressure beats one defense. Your double survives the tie. Your triangle discards the rival.";
				}
				Resist => {
					l.title = "Crescent Moon";
					l.task = "The single gained a crescent.\n\nTry the same two hits on gold.";
					l.success = "With exactly one occupied neighbor the crescent adds one defense. Two pressure ties two defense.";
					neighbor.emblem = Emblem::CrescentMoon;
				}
				Trade => {
					l.title = "A double loss";
					l.task =
						"Carving adds one hit when a zag hits.\n\nPlace a tile that removes both.";
					l.success = "Both fall together. Only a capturing MOVE gains one temporary defense. ADD and SWAP get none.";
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
				l.title = "Match the bead";
				l.task =
					"An unmatched bead adds pressure.\n\nSatisfy the green bead and make a plain match.";
				l.hint = "The bead needs green on the other tile.";
				l.success =
					"Green clears the bead penalty. The plain blue match supplies one defense.";
			} else {
				// Compare two braids so no plain match cancels the pressure.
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
		Some(Miss) => effect == (0, 1) && removals.is_empty(),
		Some(Capture) => hit && gone(4) && !gone(3),
		Some(Resist) => effect == (0, 2) && removals.is_empty(),
		Some(Trade) => hit && gone(3) && gone(4),
		Some(Cancel) => tied,
		Some(Bead) => channels.bead_mismatch == 0 && effect.0 > 0,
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
			Some(Bead) => "The unmatched bead’s hit cancels the blue match.",
			Some(Braid) => "Blue alone leaves the braid incomplete. Each tile takes one pressure.",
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
			Some(Miss) => "A plain miss adds one pressure. A tile falls only above its defense.",
			Some(Resist) => "One ring plus the crescent gives the single two defense.",
			Some(Trade) => "Both take three hits. Check both totals before removing either tile.",
			_ => "Two blue zags hit blue. Both take two pressure. Only the single falls.",
		};
	} else {
		p.solve();
	}
	true
}
