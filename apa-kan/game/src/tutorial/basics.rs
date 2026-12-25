//! These graphs teach one operation at a time. Whole-match win and opening
//! checks only belong to the separate Rosette exercise.
use super::*;
use crate::board::Board;
use crate::game::{
	Action as Play, CaptureDest, CaptureMark, Game, Player, RingType, RuleSet, TileColor,
};
use apa_kan_core::characters::CharacterId;
use Player::{One, Two};
use TileColor::{Blue, Green, Orange, Teal};

fn tile(name: &str, id: u32, colors: &[TileColor], dots: u8) -> Tile {
	let mut t = Tile::with_rings(id, One, colors, 1, dots).with_capture(CaptureMark::Dot);
	t.character = CharacterId::parse(name).unwrap_or_else(CharacterId::faceless);
	t
}

pub(super) fn lesson(step: usize) -> Lesson {
	let hart = tile("harteld", 2, &[Green, Orange], 2);
	let squib = tile("squib", 4, &[Green], 1);
	let rival = Tile { owner: Two, ..tile("captain", 5, &[Blue], 1) };
	match step {
		0 => Lesson {
			title: "How far can it go?",
			task: "Count the marks at the bottom. Each dot or triangle means one \
				step.\n\nHow many steps can Harteld take?",
			hint: "Look below the portrait. Count the dark dots at the bottom.",
			success: "Two dots mean two steps. The portrait is a name you can remember. \
				The back shows who owns it. The rings show its colors.",
			hand: vec![hart],
			..Default::default()
		},
		1 => Lesson {
			title: "Join both colors",
			task: "Two sites joined by a line are neighbors.\n\nPick a tile that \
				matches both neighbors. Then tap the gold site.",
			hint: "Look for a green ring and an orange ring on the same tile.",
			success: "Both links match. Green joins the left neighbor and orange joins \
				the right.",
			sites: vec![(0.15, 0.38), (0.5, 0.38), (0.85, 0.38)],
			edges: vec![(0, 1), (1, 2)],
			gold: vec![1],
			pieces: vec![(0, squib), (2, tile("springfall", 5, &[Orange], 1))],
			hand: vec![
				tile("waking-rose", 1, &[Green, Blue], 1),
				hart,
				tile("captain", 3, &[Orange, Blue], 1),
			],
			..Default::default()
		},
		2 => {
			let choice = |name, id, color, zag| {
				let mut t = tile(name, id, &[Orange, color], 1).with_capture(CaptureMark::Triangle);
				t.ring_type[1] = RingType::from_zag(zag);
				t
			};
			Lesson {
				title: "Take the blue tile",
				task: "A zigzag hits its own color on a neighbor.\n\nWhich \
				tile takes the rival and stays on the board?",
				hint: "Look for a blue zigzag. Two rings can withstand one hit.",
				success: "Your two-ring tile stays. The rival’s single ring falls. Your \
				triangle sends it to the discard pile.",
				sites: vec![(0.15, 0.16), (0.5, 0.16), (0.85, 0.16), (0.30, 0.64), (0.70, 0.64)],
				edges: vec![(0, 1), (1, 2), (2, 4), (4, 3), (3, 0)],
				gold: vec![3],
				pieces: vec![(4, rival)],
				hand: vec![
					choice("hartish", 1, Blue, false),
					choice("melets", 2, Green, true),
					choice("tissen", 3, Blue, true),
				],
				..Default::default()
			}
		}
		3 => Lesson {
			title: "Walk two steps",
			task: "Use all the marks and land on an empty site.\n\nMove Harteld to the \
				gold flag.",
			hint: "One ring needs no help. Pass the fork and finish at the flag.",
			success: "Two dots, two steps. Wait two actions before returning to the site you left.",
			sites: vec![(0.14, 0.5), (0.42, 0.5), (0.67, 0.17), (0.87, 0.5), (0.67, 0.83)],
			edges: vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 1)],
			pieces: vec![(0, tile("harteld", 2, &[Green], 2))],
			gold: vec![2],
			..Default::default()
		},
		4 => Lesson {
			title: "Find the helper",
			task: "A two-ring tile needs a matching or tied \
				friendly neighbor to move.\n\nWhich two-ring tile can move to gold?",
			hint: "Check each starting site. Which tile has a green neighbor?",
			success: "Check support where a tile starts each move. One, two and three \
				rings need zero, one and two different friendly neighbors that \
				match or tie.",
			sites: vec![
				(0.16, 0.67),
				(0.16, 0.29),
				(0.5, 0.14),
				(0.84, 0.29),
				(0.84, 0.67),
				(0.5, 0.86),
			],
			edges: vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0)],
			gold: vec![2],
			pieces: vec![
				(0, squib),
				(1, Tile { dots: 1, ..hart }),
				(3, tile("tissen", 3, &[Blue, Teal], 1)),
			],
			..Default::default()
		},
		_ => Lesson {
			title: "Trade places",
			task: "A tile with one plain ring can swap with a neighbor. \
				Puzzle guardians and patrols are immune.\n\nTap the ivory tile, then its charcoal \
				neighbor.",
			hint: "Start with the ivory tile on the left.",
			success: "Both tiles keep their owners. Neither can return to its starting site \
				for two actions.",
			sites: vec![(0.10, 0.62), (0.36, 0.62), (0.64, 0.62), (0.90, 0.62), (0.5, 0.22)],
			edges: vec![(0, 1), (1, 2), (2, 3), (1, 4), (2, 4)],
			pieces: vec![(1, squib), (2, rival)],
			..Default::default()
		},
	}
}

#[allow(clippy::expect_used)]
pub(super) fn setup(l: &Lesson, step: usize) -> Game {
	let xy = l.sites.iter().map(|&(x, y)| [f64::from(x), f64::from(y)]).collect::<Vec<_>>();
	let edges = l.edges.iter().map(|&(a, b)| [a, b]).collect::<Vec<_>>();
	let board = Board::from_graph("Lesson", &xy, &edges, 0)
		.expect("fixed teaching graph")
		.with_team_spawns([l.gold.clone(), vec![]]);
	// The one-ring fork uses a real solo turn. The other exercises use
	// the same movement rules in small Pattern Maker positions.
	let mut game = Game::empty_on(
		board.into(),
		if step == 3 { RuleSet::puzzle() } else { RuleSet::pattern_maker() },
	);
	for &(id, t) in &l.pieces {
		game.place_tile(id, t);
	}
	game.set_bench(One, l.hand.clone());
	game
}

pub(super) fn play(p: &mut Practice, a: Action) {
	use Action::{Answer, Hand, Site};
	if p.step == 0 {
		if a == Answer(p.lesson.hand[0].dots) {
			p.solve();
		} else {
			p.feedback = "Try counting just the dark marks along the bottom.";
		}
		return;
	}
	if p.phase == 1 {
		p.lesson.pieces.retain(|(id, _)| *id != 4);
		p.lesson.path.clear();
		p.solve();
		return;
	}
	if let Hand(i) = a {
		if (i as usize) < p.lesson.hand.len() {
			p.selected = Some(a);
		}
		return;
	}
	let Site(to) = a else { return };
	if usize::from(to) >= p.lesson.sites.len() {
		return;
	}
	let g = setup(&p.lesson, p.step);
	if p.step < 3 {
		place(p, &g, to);
	} else {
		move_or_swap(p, g, to);
	}
}

fn place(p: &mut Practice, g: &Game, to: u8) {
	use Action::Hand;
	let Some(Hand(i)) = p.selected else {
		p.feedback = "Choose a tile below the board first.";
		return;
	};
	if !p.lesson.gold.contains(&to) {
		p.feedback = "Place the new tile on gold.";
		return;
	}
	let Ok((placed, removed)) =
		g.practice_interaction(Play::Add { bench_index: i as usize, node: to })
	else {
		p.feedback = "Try a different tile.";
		return;
	};
	let Some(t) = placed.tile_at(to) else { return };
	if p.step == 1 {
		for (id, neighbor) in &p.lesson.pieces {
			if placed.edge_score(t, *neighbor).0 == 0 {
				p.feedback = if *id == 0 {
					"The left neighbor needs a green ring."
				} else {
					"The right neighbor needs an orange ring."
				};
				return;
			}
		}
		p.lesson.path = vec![0, 1, 2];
		p.solve();
	} else {
		if removed.len() != 1 || removed[0].node != 4 || removed[0].dest != CaptureDest::Discard {
			p.feedback = if t.ring_is_zag(1) {
				"Green zigzags hit green. The rival has blue."
			} else {
				"Plain blue matches. Look for a zigzag that hits blue."
			};
			return;
		}
		p.lesson.path = vec![3, 4];
		p.phase = 1;
		p.feedback = "One hit each. Your tile has two rings. The rival has only one.";
	}
	p.lesson.pieces = placed.tiles().collect();
	p.lesson.gold.clear();
	p.lesson.hand.clear();
	p.selected = None;
}

fn move_or_swap(p: &mut Practice, g: Game, to: u8) {
	use Action::Site;
	if let Some(t) = g.tile_at(to) {
		if t.owner == One {
			if !g.move_is_supported(to, t) {
				p.feedback = "B has no friendly neighbor. Check the other starting site.";
				p.selected = None;
				return;
			}
			if p.step == 4 && t.n_rings != 2 {
				p.feedback = "That single ring can help a neighbor. Pick a two-ring tile.";
				return;
			}
			p.selected = Some(Site(to));
			return;
		}
	}
	let Some(Site(from)) = p.selected else {
		p.feedback = "Tap the ivory tile first.";
		return;
	};
	if p.step == 3 {
		if g.move_path(from, to).is_none() {
			p.feedback = "Use exactly two steps to reach an empty site.";
			return;
		}
		if to != 2 {
			p.feedback = "That route works too. This time, aim for the gold flag.";
			return;
		}
	} else if to != 2 {
		p.feedback = if p.step == 4 {
			"Try landing on gold."
		} else {
			"Choose the neighboring charcoal tile."
		};
		return;
	}
	let action = if p.step == 5 { Play::Swap { from, to } } else { Play::Move { from, to } };
	let result = if p.step == 3 {
		let mut solo = g;
		solo.apply(action).map(|_| solo)
	} else {
		g.practice_interaction(action).map(|(board, _)| board)
	};
	if let Ok(placed) = result {
		p.lesson.pieces = placed.tiles().collect();
		p.lesson.gold.clear();
		p.lesson.path = if p.step == 3 { vec![0, 1, 2] } else { vec![from, to] };
		p.solve();
	} else {
		p.feedback = "Check the starting tile and the destination.";
	}
}

#[cfg(test)]
mod tests;
