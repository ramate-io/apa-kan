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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Basic {
	Marks,
	Owner,
	Match,
	Join,
	Capture,
	Walk,
	Helper,
	Tie,
	Pair,
	Route,
	Swap,
	Chain,
}
use Basic::*;
pub(super) const STEPS: &[Basic] =
	&[Marks, Owner, Match, Join, Capture, Walk, Helper, Tie, Pair, Route, Swap, Chain];

fn tile(name: &str, id: u32, colors: &[TileColor], dots: u8) -> Tile {
	let mut t = Tile::with_rings(id, One, colors, 1, dots).with_capture(CaptureMark::Dot);
	t.character = CharacterId::parse(name).unwrap_or_else(CharacterId::faceless);
	t
}

pub(super) fn lesson(step: usize) -> Lesson {
	let hart = tile("harteld", 2, &[Green, Orange], 2);
	let squib = tile("squib", 4, &[Green], 1);
	let rival = Tile { owner: Two, ..tile("captain", 5, &[Blue], 1) };
	let exercise = STEPS[step];
	match exercise {
		Marks => Lesson {
			title: "How far can it go?",
			task: "Count the marks at the bottom. Each dot or triangle means one \
				step.\n\nHow many steps can Harteld take?",
			hint: "Look below the portrait. Count the dark dots at the bottom.",
			success: "Two dots mean exactly two steps. Triangles count the same way.",
			hand: vec![hart],
			..Default::default()
		},
		Owner => Lesson {
			title: "Whose tile is it?",
			task: "Your tiles have ivory backs. Your rival’s have charcoal backs.\n\nTap \
				your tile.",
			hint: "Look inside the green rings. Find the light background.",
			success: "Same rings, same face. The ivory back marks the one you control.",
			sites: vec![(0.28, 0.4), (0.72, 0.4)],
			pieces: vec![(0, Tile { owner: Two, id: 1, ..hart }), (1, hart)],
			..Default::default()
		},
		Match => Lesson {
			title: "Match one ring",
			task: "Lines join neighbors. Plain rings match by color.\n\nPick a tile and tap \
				gold to match green.",
			hint: "Find the green ring on one of the two tiles below.",
			success: "The green line grew thicker. Just one shared color makes a match.",
			sites: vec![(0.28, 0.38), (0.72, 0.38)],
			edges: vec![(0, 1)],
			gold: vec![1],
			pieces: vec![(0, squib)],
			hand: vec![tile("captain", 3, &[Orange, Blue], 1), hart],
			..Default::default()
		},
		Join => Lesson {
			title: "Join both colors",
			task: "Now gold has two neighbors.\n\nPick a tile that matches both. Then tap gold.",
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
		Capture => {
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
		Walk => Lesson {
			title: "Walk two steps",
			task: "One ring can move alone. Count one line per dot to an empty \
				site.\n\nMove Harteld to the gold flag.",
			hint: "One ring needs no help. Pass the fork and finish at the flag.",
			success: "Two dots, two steps. Wait two actions before returning to the site \
				you left.",
			sites: vec![(0.14, 0.5), (0.42, 0.5), (0.67, 0.17), (0.87, 0.5), (0.67, 0.83)],
			edges: vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 1)],
			pieces: vec![(0, tile("harteld", 2, &[Green], 2))],
			gold: vec![2],
			..Default::default()
		},
		Helper | Tie | Pair | Route => {
			let mut l = Lesson {
				title: "Find the helper",
				task: "A two-ring tile needs one friendly neighbor that matches or ties \
					where it starts.\n\nMove A or B to gold.",
				hint: "Check the starting sites. Which tile has a green neighbor?",
				success: "A’s green neighbor helped it leave. The helper stays behind.",
				sites: vec![
					(0.16, 0.67),
					(0.16, 0.29),
					(0.5, 0.16),
					(0.84, 0.29),
					(0.84, 0.67),
					(0.5, 0.84),
				],
				edges: vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0)],
				gold: vec![2],
				pieces: vec![
					(0, squib),
					(1, Tile { dots: 1, ..hart }),
					(3, tile("tissen", 3, &[Blue, Teal], 1)),
				],
				..Default::default()
			};
			match exercise {
				Tie => {
					l.title = "Check the link";
					l.task = "A zigzag hits each tile. A matching ring can tie the \
						hit.\n\nWhich tile can move to gold?";
					l.hint = "Look for a shared plain ring alongside the zigzag. A tie \
						still gives support.";
					l.success = "B’s teal match ties the blue hit. A takes a green hit with \
						no match.";
					let mut left = tile("captain", 5, &[Blue, Green], 1);
					let mut right = tile("melets", 6, &[Teal, Blue], 1);
					left.ring_type[1] = RingType::Zag;
					right.ring_type[1] = RingType::Zag;
					l.pieces[0].1 = left;
					l.pieces.push((4, right));
				}
				Pair => {
					l.title = "Count the helpers";
					l.task = "Three rings need two different helpers.\n\nMove the \
						three-ring tile with enough support to gold.";
					l.hint = "Count neighboring tiles, even if one neighbor matches twice.";
					l.success = "A has two helpers, green and orange. B shares two colors \
						with just one tile.";
					l.sites[5] = (0.50, 0.69);
					l.edges = vec![(0, 1), (1, 2), (2, 3), (3, 4), (1, 5)];
					l.pieces = vec![
						(0, squib),
						(1, tile("harteld", 2, &[Green, Orange, Blue], 1)),
						(3, tile("tissen", 3, &[Blue, Teal, Green], 1)),
						(4, tile("captain", 5, &[Blue, Teal], 1)),
						(5, tile("springfall", 6, &[Orange], 1)),
					];
				}
				Route => {
					l.title = "Plan two steps";
					l.task = "A and B each have two rings and two dots. Only a friendly \
						tile can help.\n\nWhich can reach the flag?";
					l.hint = "Compare the backs below A and B. Count two steps through the \
						middle.";
					l.success = "A left its green helper and crossed the middle. B’s blue \
						match belongs to your rival.";
					l.sites[5] = (0.5, 0.74);
					l.sites.push((0.5, 0.45));
					l.edges = vec![(0, 1), (1, 6), (6, 2), (6, 3), (3, 4), (4, 5), (5, 0)];
					l.pieces = vec![
						(0, squib),
						(1, hart),
						(3, tile("tissen", 3, &[Blue, Teal], 2)),
						(4, rival),
					];
				}
				_ => {}
			}
			l
		}
		Chain => Lesson {
			title: "Chain two hops",
			task: "Harteld has two dots and a green helper. Each hop takes a separate move.\n\nMove Harteld two steps to the middle flag.",
			hint: "Tap the two-ring tile. Follow the upper path to the gold flag.",
			success: "Two hops, three moves. Bringing the helper along let Harteld move again.",
			sites: vec![(0.12,0.36),(0.31,0.13),(0.5,0.36),(0.69,0.13),(0.88,0.36),(0.12,0.78),(0.5,0.78)],
			edges: vec![(0,1),(1,2),(2,3),(3,4),(0,5),(5,6),(6,2)],
			gold: vec![2],
			pieces: vec![(0,hart),(5,squib)],
			..Default::default()
		},
		Swap => Lesson {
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
pub(super) fn setup(l: &Lesson, rules: RuleSet) -> Game {
	let xy = l.sites.iter().map(|&(x, y)| [f64::from(x), f64::from(y)]).collect::<Vec<_>>();
	let edges = l.edges.iter().map(|&(a, b)| [a, b]).collect::<Vec<_>>();
	let board = Board::from_graph("Lesson", &xy, &edges, 0)
		.expect("fixed teaching graph")
		.with_team_spawns([l.gold.clone(), vec![]]);
	let mut game = Game::empty_on(board.into(), rules);
	for &(id, t) in &l.pieces {
		game.place_tile(id, t);
	}
	game.set_bench(One, l.hand.clone());
	game
}

pub(super) fn play(p: &mut Practice, a: Action) {
	use Action::{Answer, Hand, Site};
	let exercise = STEPS[p.step];
	if exercise == Marks {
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
	if exercise == Owner {
		if p.lesson.pieces.iter().any(|(id, t)| *id == to && t.owner == One) {
			p.lesson.outline = vec![to];
			p.solve();
		} else {
			p.feedback = "Charcoal belongs to your rival. Look for an ivory back.";
		}
		return;
	}
	// The one-ring fork uses a solo turn. Other boards use Pattern Maker positions.
	let rules = if exercise == Walk { RuleSet::puzzle() } else { RuleSet::pattern_maker() };
	if exercise == Chain {
		chain(p, to);
		return;
	}
	let g = setup(&p.lesson, rules);
	match exercise {
		Match | Join | Capture => place(p, &g, to),
		_ => move_or_swap(p, g, to, exercise),
	}
}

fn chain(p: &mut Practice, to: u8) {
	use Action::Site;
	let g = p
		.chain
		.get_or_insert_with(|| Box::new(setup(&p.lesson, RuleSet::pattern_maker())));
	let (start, goal) = match p.chain_moves {
		0 => (0, 2),
		1 => (5, 6),
		_ => (2, 4),
	};
	if let Some(tile) = g.tile_at(to) {
		p.selected = None;
		if !g.move_is_supported(to, tile) {
			p.feedback = "Harteld has no helper here. Move the green tile alongside it first.";
		} else if to != start {
			p.feedback = "The helper is in place. Move Harteld along the upper path.";
		} else {
			p.selected = Some(Site(to));
		}
		return;
	}
	if p.selected != Some(Site(start)) {
		p.feedback = if start == 5 {
			"Choose the green helper first."
		} else {
			"Choose the two-ring tile first."
		};
		return;
	}
	if to != goal {
		p.feedback = if start == 5 {
			"Move one step along the lower path to gold."
		} else {
			"Count two steps along the upper path to the flag."
		};
		return;
	}
	let Ok((moved, _)) = g.practice_interaction(Play::Move { from: start, to }) else {
		p.feedback = "Check the support at the start of this move.";
		return;
	};
	**g = moved;
	p.lesson.pieces = g.tiles().collect();
	p.chain_moves += 1;
	p.selected = None;
	p.hint = false;
	p.lesson.gold.clear();
	match goal {
		2 => {
			p.lesson.gold.push(6);
			p.lesson.path = vec![5, 6];
			p.lesson.task = "Harteld landed too far from its helper to move again.\n\nMove the green helper one step to gold.";
			p.lesson.hint = "Tap the single green ring, then the spot just below Harteld.";
		}
		6 => {
			p.lesson.gold.push(4);
			p.lesson.path = vec![2, 3, 4];
			p.lesson.task = "The green link is back. Harteld has support again.\n\nHop two steps to the last flag.";
			p.lesson.hint = "Tap Harteld in the middle, then the flag on the right.";
		}
		_ => p.solve(),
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
	if p.basic() != Some(Capture) {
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
		p.lesson.path = if p.basic() == Some(Join) { vec![0, 1, 2] } else { vec![0, 1] };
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

fn move_or_swap(p: &mut Practice, g: Game, to: u8, exercise: Basic) {
	use Action::Site;
	if let Some(t) = g.tile_at(to) {
		if t.owner == One {
			p.selected = None;
			if matches!(exercise, Helper | Tie | Pair | Route) && !matches!(to, 1 | 3) {
				p.feedback = "That tile is a helper. Choose A or B.";
				return;
			}
			if !g.move_is_supported(to, t) {
				p.feedback = match exercise {
					Tie => "A takes a green hit. Look for a plain match that ties a hit.",
					Pair => "B has just one neighbor. Two shared colors still count as one helper.",
					Route => "B matches blue, but a rival can’t help. Check A’s neighbor.",
					_ => "B has no friendly neighbor. Check the other starting site.",
				};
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
	if matches!(exercise, Walk | Route) {
		if g.move_path(from, to).is_none() {
			p.feedback = "Use exactly two steps to reach an empty site.";
			return;
		}
		if !p.lesson.gold.contains(&to) {
			p.feedback = "That route works too. This time, aim for the gold flag.";
			return;
		}
	} else if exercise != Swap && !p.lesson.gold.contains(&to) {
		p.feedback = "Try landing on gold.";
		return;
	} else if exercise == Swap && g.tile_at(to).is_none() {
		p.feedback = "Choose the neighboring charcoal tile.";
		return;
	}
	let action = if exercise == Swap { Play::Swap { from, to } } else { Play::Move { from, to } };
	let result = if exercise == Walk {
		let mut solo = g;
		solo.apply(action).map(|_| solo)
	} else {
		g.practice_interaction(action).map(|(board, _)| board)
	};
	if let Ok(placed) = result {
		p.lesson.pieces = placed.tiles().collect();
		p.lesson.gold.clear();
		p.lesson.path = match exercise {
			Walk => vec![from, 1, to],
			Route => vec![from, 6, to],
			_ => vec![from, to],
		};
		p.solve();
	} else {
		p.feedback = "Check the starting tile and the destination.";
	}
}

#[cfg(test)]
mod tests;
