//! Optional short lessons. Keep the old course indices and saved steps stable.
use super::*;
use crate::characters::CharacterId;
use crate::{
	deck,
	game::{
		Action as Play,
		Emblem::*,
		Game,
		Player::{self, One, Two},
		RingType::{self, *},
		RuleSet,
		TileColor::{self, *},
	},
};

fn tile(id: u32, owner: Player, rings: &[(TileColor, RingType)]) -> Tile {
	let name = ["captain", "harteld", "squib", "tissen"][id as usize % 4];
	Tile::with_typed_rings(id, owner, rings, rings.len() as u8, 1)
		.with_character(CharacterId::parse(name).unwrap_or_else(CharacterId::faceless))
}
fn draft() -> Vec<Tile> {
	(0..10)
		.map(|i| {
			let colors = [Green, Blue, Orange, Teal, Maroon, LavenderPink];
			let rings =
				[(colors[i % 6], Normal), (colors[(i + 1) % 6], Normal), (LavenderPink, Normal)];
			tile(i as u32 + 10, One, &rings[..if i == 0 { 3 } else { 2 }])
		})
		.collect()
}

pub(super) fn lesson(step: usize) -> Lesson {
	let pair = [(Blue, Normal), (Green, Normal)];
	let mut l = Lesson { sites: vec![(0.28, 0.46), (0.72, 0.46)], ..Lesson::default() };
	match step {
		0 => {
			l.title = "One point left";
			l.task="Build an eleven-tile deck. Your first ten cost 21 of 22 points with 10 of 22 movement. A Rosette saves one point.\n\nTap the tile that fits the last slot.";
			l.hint = "Count the rings, then subtract one for the Rosette.";
			l.success =
				"Two rings minus one for the Rosette. You spent exactly 22 points on eleven tiles.";
			l.pieces =
				vec![(0, tile(1, One, &pair)), (1, tile(2, One, &pair).with_emblem(Rosette))];
		}
		1 => {
			l.title = "Recover a tile";
			l.task="The graveyard is shared. Recover takes the oldest tile and spends your turn.\n\nTap the tile you’ll get.";
			l.hint = "Look at the left end of the queue. The old owner doesn’t matter.";
			l.success =
				"The oldest tile is now yours. You can add it from your bench on a later turn.";
			l.pieces = vec![(0, tile(2, Two, &pair)), (1, tile(3, One, &[(Orange, Normal)]))];
		}
		_ => {
			l.edges = vec![(0, 1)];
			l.gold = vec![0];
			let neighbor = match step {
				2 => {
					l.title = "Complete the braid";
					l.task="A braid needs every color in its twist.\n\nChoose a tile and tap gold to match both blue and green.";
					l.hint = "Blue alone can’t complete this braid.";
					l.success = "Both colors match. This braid gives a link worth two.";
					l.hand = vec![
						tile(0, One, &[(Blue, Normal), (Orange, Normal)]),
						tile(1, One, &pair),
					];
					tile(2, One, &[(Blue, Braid), (Green, Braid)])
				}
				3 => {
					l.title = "Match the bead";
					l.task="An unmatched bead adds pressure. Equal match and pressure cancel.\n\nMake a positive link on gold.";
					l.hint = "Both have green. Only one also matches the blue bead.";
					l.success =
						"The blue bead is satisfied. The plain green match gives +1 defense.";
					l.hand = vec![
						tile(1, One, &pair),
						tile(0, One, &[(Green, Normal), (Orange, Normal)]),
					];
					tile(3, One, &[(Blue, Bead), (Green, Normal)])
				}
				_ => {
					l.title = "A double edge";
					l.task="Carving adds one hit to both tiles when a zigzag hits.\n\nPlace a tile on gold that takes the rival and survives.";
					l.hint = "Both take three hits. Choose the tile with three rings.";
					l.success =
						"Two blue zigzags and Carving deal three hits. Your three rings survive the tie.";
					l.hand = vec![
						tile(1, One, &pair),
						tile(0, One, &[(Blue, Normal), (Teal, Normal), (Maroon, Normal)]),
					];
					tile(3, Two, &[(Blue, Zag), (Blue, Zag)]).with_emblem(TwoZagZs)
				}
			};
			l.pieces = vec![(1, neighbor)];
		}
	}
	l
}
pub(super) fn play(p: &mut Practice, a: Action) {
	if let Action::Hand(i) = a {
		if usize::from(i) < p.lesson.hand.len() {
			p.selected = Some(a);
		}
		return;
	}
	let Action::Site(site @ 0..=1) = a else { return };
	match p.step {
		0 => {
			let mut picked = draft();
			picked.push(p.lesson.pieces[site as usize].1);
			if deck::validate_draft(&RuleSet::default(), &picked, &[]).is_err() {
				p.feedback = "That would cost 23 points. Look for a discount.";
				return;
			}
			p.lesson.outline = vec![site];
		}
		1 => {
			let mut g = Game::empty(RuleSet::default());
			g.force_post_opening();
			for &(_, t) in &p.lesson.pieces {
				g.push_graveyard_for_test(t.owner, t);
			}
			g.set_bench(Two, vec![tile(9, Two, &[(Green, Normal)])]);
			if g.apply(Play::Recover).is_err() {
				return;
			}
			let Some(&t) = g.bench(One).last() else { return };
			if t.id != p.lesson.pieces[site as usize].1.id {
				p.feedback = "That tile arrived second. Recover always takes the oldest.";
				return;
			}
			p.lesson.pieces[0].1 = t;
			p.lesson.outline = vec![0];
		}
		_ => {
			let Some(Action::Hand(i)) = p.selected else {
				p.feedback = "Choose a tile first.";
				return;
			};
			if site != 0 {
				p.feedback = "Tap the empty gold site.";
				return;
			}
			let g = super::basics::setup(&p.lesson, RuleSet::pattern_maker());
			let Ok((placed, removed)) =
				g.practice_interaction(Play::Add { bench_index: i as usize, node: site })
			else {
				p.feedback = "Try another tile.";
				return;
			};
			let Some(t) = placed.tile_at(site) else { return };
			let neighbor = p.lesson.pieces[0].1;
			if p.step == 4 {
				if removed.len() != 1 || removed[0].node != 1 {
					p.feedback = "Three hits remove both tiles. Try three rings.";
					return;
				}
				p.lesson.pieces.clear();
			} else if placed.edge_score(t, neighbor).0 < if p.step == 2 { 2 } else { 1 } {
				p.feedback = if p.step == 2 {
					"The twist also needs green."
				} else {
					"Green matches, but the blue bead cancels it."
				};
				return;
			}
			p.lesson.pieces.push((site, t));
			p.lesson.hand.clear();
			p.lesson.gold.clear();
		}
	}
	p.solve();
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn all_tactics_accept_a_retry_and_use_the_live_rules() {
		assert_eq!(deck::bench_cost(&draft()), 21);
		for (step, right) in [1, 0, 1, 0, 1].into_iter().enumerate() {
			let mut p = Practice::new(Course::Tactics, step);
			for i in [1 - right, right] {
				if step < 2 {
					p.input(Action::Site(i));
				} else {
					p.input(Action::Hand(i));
					p.input(Action::Site(0));
				}
				assert_eq!(p.solved, i == right, "step {step} {:?}", p.feedback);
				assert_eq!(p.feedback.is_empty(), p.solved);
			}
			if step == 1 {
				assert_eq!(p.lesson.pieces[0].1.owner, One);
			}
		}
	}
}
