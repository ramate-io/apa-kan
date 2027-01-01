//! These graphs teach one operation at a time. Whole-match win and opening
//! checks only belong to the separate Rosette exercise.
use super::*;
use crate::board::Board;
use crate::game::{
	Action as Play, CaptureMark, CrownSlot, Game, Player, RingType, RuleSet, TileColor,
};
use apa_kan_core::characters::CharacterId;
use Player::{One, Two};
use TileColor::{Blue, Green, Orange, Teal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Basic {
	First,
	Walk,
	Owner,
	Marks,
	Open,
	Crossing,
	Blocked,
	Helper,
	Tie,
	Pair,
	Route,
	Chain,
	Swap,
	Match,
	Join,
	Miss,
	Capture,
	Resist,
	Trade,
	Cancel,
	Bead,
	Braid,
}
use Basic::*;
mod contacts;
pub(crate) use contacts::Contact;

pub(super) const STEPS: &[Basic] = &[
	First, Walk, Owner, Marks, Open, Crossing, Blocked, Helper, Tie, Pair, Route, Chain, Swap,
	Match, Join, Miss, Capture, Resist, Trade, Cancel, Bead, Braid,
];

impl Basic {
	pub(crate) fn index(self) -> usize {
		STEPS.iter().position(|&s| s == self).unwrap_or_default()
	}

	fn chapter_name(self) -> &'static str {
		match self {
			First | Walk | Owner => "First moves",
			Marks | Open | Crossing | Blocked => "Paths",
			Helper | Tie | Pair | Route | Chain => "Helpers",
			Swap => "Trading places",
			Match | Join | Miss => "Plain links",
			Capture | Resist | Trade | Cancel => "Pressure",
			Bead | Braid => "Beads and braids",
		}
	}

	pub(crate) fn chapter(self) -> (&'static str, usize, usize) {
		let name = self.chapter_name();
		let mut steps = STEPS.iter().filter(|s| s.chapter_name() == name);
		let len = steps.clone().count();
		(name, steps.position(|&s| s == self).unwrap_or_default(), len)
	}
}

fn flower(node: u8, color: TileColor) -> CrownSlot {
	CrownSlot { node, color: Some(color) }
}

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
		First => Lesson {
			title: "One step",
			task: "Tap the ivory tile.\n\nMove to the flower.",
			hint: "Tap the tile on the left, then the green flower in the middle.",
			success: "One mark, one step. Your green ring matches the flower.",
			sites: vec![(0.17,0.58), (0.50,0.37), (0.83,0.58)],
			edges: vec![(0,1),(1,2)],
			pieces: vec![(0,squib)],
			flowers: vec![flower(1,Green)],
			path: vec![0,1],
			..Default::default()
		},
		Owner => Lesson {
			title: "Find your color",
			task: "Ivory is yours. Charcoal belongs to your rival.\n\nMove your tile to its matching flower.",
			hint: "Choose the ivory tile below. Match its green ring to the green center.",
			success: "You matched the green ring to its flower. Try a real puzzle, or keep learning here.",
			sites: vec![(0.20,0.25), (0.20,0.67), (0.78,0.25), (0.78,0.67)],
			edges: vec![(0,1),(1,2),(1,3),(0,2)],
			pieces: vec![(0, Tile { owner: Two, id: 1, ..squib }), (1, squib)],
			flowers: vec![flower(2,Green), flower(3,Orange)],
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
		Miss | Capture | Resist | Trade | Cancel | Bead | Braid => contacts::lesson(exercise),
		Walk => Lesson {
			title: "Two steps",
			task: "This tile has two marks.\n\nLand exactly two steps away on either flower.",
			hint: "Tap the tile, then a flower. The fork counts as the first step.",
			success: "Each line counts once. Both branches lead to a green flower.",
			sites: vec![(0.14,0.50),(0.46,0.50),(0.79,0.22),(0.93,0.50),(0.79,0.78)],
			edges: vec![(0,1),(1,2),(2,3),(3,4),(4,1)],
			pieces: vec![(0,tile("harteld",2,&[Green],2))],
			flowers: vec![flower(2,Green),flower(4,Green)],
			..Default::default()
		},
		Open | Crossing | Blocked => {
			let mut l = Lesson {
				title: "An open path",
				task: "Move two steps to the green flower.",
				hint: "Follow the upper path. Pass the middle site and finish on green.",
				success: "One step to the middle, one more to the flower.",
				sites: vec![(0.15,0.5),(0.48,0.25),(0.83,0.25),(0.48,0.75),(0.83,0.75)],
				edges: vec![(0,1),(1,2),(0,3),(3,4),(2,4)],
				flowers: vec![flower(2,Green)],
				pieces: vec![(0,tile("harteld",2,&[Green],2))],
				..Default::default()
			};
			if exercise != Open {
				l.title = "Through a tile";
				l.task = "The middle tile shares your plain green ring.\n\nReach the same flower.";
				l.hint = "Pass through the green tile. Finish on an empty site.";
				l.success = "The tile in the middle counts as one step. Your second step lands on the flower.";
				l.pieces.push((1,Tile { owner: Two, ..squib }));
			}
			if exercise == Blocked {
				l.title = "A blocked path";
				l.task = "One ring changed color.\n\nReach a green flower in two steps.";
				l.hint = "The blue ring blocks the upper path. Look for another way.";
				l.success = "Blue and green share no plain color. The open path still works.";
				l.pieces[1].1 = rival;
				l.flowers.push(flower(4,Green));
			}
			l
		}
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
			task: "One plain ring can start a swap.\n\nSwap your two neighboring tiles.",
			hint: "Start with the single green ring, then tap the double ring.",
			success: "Both stay yours. Neither can return for two actions. Fixed puzzle guardians can’t swap.",
			sites: vec![(0.10, 0.54), (0.36, 0.54), (0.64, 0.54), (0.90, 0.54), (0.5, 0.18)],
			edges: vec![(0, 1), (1, 2), (2, 3), (1, 4), (2, 4)],
			pieces: vec![(1,squib),(2,hart)],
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
		if let Some(result) = p.contact.take() {
			p.lesson.pieces.retain(|(id, _)| !result.removed.contains(id));
			p.lesson.outline = result.removed;
		}
		p.lesson.path.clear();
		p.solve();
		return;
	}
	if let Hand(i) = a {
		if (i as usize) < p.lesson.hand.len() {
			p.selected = Some(a);
			p.contact = None;
		}
		return;
	}
	let Site(to) = a else { return };
	if usize::from(to) >= p.lesson.sites.len() {
		return;
	}
	if matches!(exercise, First | Walk | Owner | Open | Crossing | Blocked) {
		walk(p, to, exercise);
		return;
	}
	if exercise == Chain {
		chain(p, to);
		return;
	}
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	match exercise {
		Match | Join | Miss | Capture | Resist | Trade | Cancel | Bead | Braid => place(p, &g, to),
		_ => move_or_swap(p, g, to, exercise),
	}
}

// Ask the same path finder as the game which edges to trace. A flower is
// a real color goal even when the lesson offers several correct landings.
fn walk(p: &mut Practice, to: u8, exercise: Basic) {
	use Action::Site;
	let g = setup(&p.lesson, RuleSet::pattern_maker());
	p.lesson.outline.clear();
	if let Some(t) = g.tile_at(to) {
		if t.owner == One {
			p.selected = Some(Site(to));
		} else {
			p.lesson.outline.push(to);
			p.feedback = match exercise {
				Crossing => "The tile in the middle counts as one step. Finish on an empty site.",
				Blocked => "This blue ring shares no plain color with green. Try the other path.",
				_ => "Charcoal belongs to your rival. Look for an ivory back.",
			};
		}
		return;
	}
	let Some(Site(from)) = p.selected else {
		p.feedback = "Tap the ivory tile first.";
		return;
	};
	let Some(arcs) = g.move_path(from, to) else {
		p.lesson.outline.push(to);
		p.feedback = match exercise {
			First | Owner => "One mark lets you travel just one line.",
			Blocked if to == 2 => {
				p.lesson.outline = vec![1];
				"Blue blocks this crossing. You need a shared plain color."
			}
			_ => "Two marks mean exactly two steps. Count one line per step.",
		};
		return;
	};
	let Ok((moved, _)) = g.practice_interaction(Play::Move { from, to }) else {
		p.feedback = "Choose an empty destination.";
		return;
	};
	let Some(tile) = moved.tile_at(to) else { return };
	if !p.lesson.flowers.iter().any(|slot| slot.node == to && slot.accepts(tile)) {
		p.lesson.outline.push(to);
		p.feedback = if exercise == Owner {
			"That flower is orange. Your ring is green."
		} else {
			"That move works. This time, land on the flower."
		};
		return;
	}
	let mut node = from;
	p.lesson.path = vec![from];
	for index in arcs {
		let arc = &g.board().arcs()[index];
		node = if arc.from == node { arc.to } else { arc.from };
		p.lesson.path.push(node);
	}
	p.lesson.pieces = moved.tiles().collect();
	p.solve();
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
	if matches!(p.basic(), Some(Match | Join)) {
		p.lesson.outline.clear();
		for (id, neighbor) in &p.lesson.pieces {
			if placed.edge_score(t, *neighbor).0 == 0 {
				p.lesson.outline.push(*id);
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
	} else if !contacts::resolve(p, &placed, removed) {
		return;
	}
	p.lesson.pieces = placed.tiles().collect();
	p.lesson.gold.clear();
	p.lesson.hand.clear();
	p.selected = None;
}

fn move_or_swap(p: &mut Practice, g: Game, to: u8, exercise: Basic) {
	use Action::Site;
	p.lesson.outline.clear();
	if let Some(t) = g.tile_at(to) {
		if exercise == Swap {
			if p.selected.is_none() {
				if g.legal_swap_partners(to).is_empty() {
					p.lesson.outline.push(to);
					p.feedback = "Two rings can receive a swap. Start it with a single plain ring.";
				} else {
					p.selected = Some(Site(to));
				}
				return;
			}
		} else if t.owner == One {
			if !matches!(to, 1 | 3) {
				p.feedback = "That tile is a helper. Choose A or B.";
				return;
			}
			if !g.move_is_supported(to, t) {
				p.lesson.outline.push(to);
				p.feedback = match exercise {
					Tie => "A takes a green hit. Look for a plain match that ties a hit.",
					Pair => "B has just one neighbor. Two shared colors still count as one helper.",
					Route => "B matches blue, but a rival can’t help. Check A’s neighbor.",
					_ => "B needs a friendly neighbor beside it before it leaves.",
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
	if exercise == Route {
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
	} else if exercise == Swap && !g.legal_swap_partners(from).contains(&to) {
		p.feedback = "Choose another friendly tile next to yours.";
		return;
	}
	let action = if exercise == Swap { Play::Swap { from, to } } else { Play::Move { from, to } };
	let result = g.practice_interaction(action).map(|(board, _)| board);
	if let Ok(placed) = result {
		p.lesson.pieces = placed.tiles().collect();
		p.lesson.gold.clear();
		p.lesson.path = match exercise {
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
