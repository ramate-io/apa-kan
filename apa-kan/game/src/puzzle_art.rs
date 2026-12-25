//! Painted puzzle backgrounds. The board owns the paths, goals and sockets so
//! that a level edit moves the corresponding parts of the illustration too.
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::{
	game::Game,
	grove_tree::{leaf_polygon, Leaf},
	tree_art::ArtPoly,
	visual::ViewLayout,
};

type Point = [f64; 2];
const GOLD: [f32; 3] = [0.95, 0.72, 0.36];
const CREAM: [f32; 3] = [1., 0.93, 0.75];
const INK: [f32; 3] = [0.04, 0.10, 0.19];

pub(super) fn offset([x, y]: Point, a: f64, r: f64) -> Point {
	[x + a.cos() * r, y + a.sin() * r]
}

pub(super) fn petal(center: Point, angle: f64, length: f64, width: f64) -> Vec<Point> {
	leaf_polygon(&Leaf { center, angle, length, width, crown: false })
}

pub(super) fn ellipse(center: Point, angle: f64, rx: f64, ry: f64) -> Vec<Point> {
	(0..=40)
		.map(|i| {
			let (s, c) = (TAU * i as f64 / 40.).sin_cos();
			offset(offset(center, angle, rx * c), angle + FRAC_PI_2, ry * s)
		})
		.collect()
}

pub fn world_polygons(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	let board = game.board();
	let mut art = match board.name() {
		"Lily Delta" => lilies(layout, game),
		"Peacock Court" => peacock(layout, game),
		"Moon Bridge" | "Firefly Ring" => crate::pattern_art::world_polygons(layout, game),
		_ => return Vec::new(),
	};
	let pattern = game.puzzle_goal() != crate::puzzle::Goal::Crown;
	let mut glow = ArtPoly::new([0.29, 0.96, 0.76], -0.35);
	let mut backing = ArtPoly::new(INK, -0.4);
	let mut trace = ArtPoly::new(
		if board.name() == "Lily Delta" { [0.23, 0.56, 0.56] } else { [0.65, 0.41, 0.25] },
		-0.3,
	);
	let mut ring = ArtPoly::new(INK, 0.2);
	let mut socket = ArtPoly::new(CREAM, 0.25);
	let mut gold = ArtPoly::new(GOLD, 0.25);
	let mut well = ArtPoly::new(INK, 0.3);
	for arc in board.arcs() {
		let path = arc.sample(12);
		if pattern && game.linked(arc.from, arc.to) {
			backing.line(layout, &path, 0.196, 0.196);
			glow.line(layout, &path, 0.157, 0.157);
		} else {
			backing.line(layout, &path, 0.109, 0.109);
		}
		trace.line(layout, &path, 0.066, 0.066);
	}
	for (id, &center) in board.positions().iter().enumerate() {
		if matches!(game.puzzle_goal(),crate::puzzle::Goal::Bridge{ends} if ends.contains(&(id as u8)))
		{
			ring.disc(layout, center, 0.446);
			socket.disc(layout, center, 0.409);
			well.disc(layout, center, 0.37);
		} else if board.is_spawn(id as u8) {
			ring.disc(layout, center, 0.208);
			gold.disc(layout, center, 0.175);
			well.disc(layout, center, 0.137);
		} else if board.crowns().contains(&(id as u8)) {
			ring.disc(layout, center, 0.23);
		} else {
			ring.disc(layout, center, 0.128);
			socket.disc(layout, center, 0.096);
		}
	}
	if pattern {
		art.push(glow);
	}
	art.extend([backing, trace, ring, socket, gold, well]);
	art
}

fn lilies(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	let mut pond = ArtPoly::new([0.063, 0.24, 0.31], -2.8);
	let mut waves = ArtPoly::new([0.12, 0.34, 0.40], -2.7);
	let mut shine = ArtPoly::new([0.23, 0.54, 0.55], -2.6);
	let mut pad = ArtPoly::new([0.11, 0.41, 0.39], -2.5);
	let mut jade = ArtPoly::new([0.19, 0.53, 0.45], -2.4);
	let mut veins = ArtPoly::new([0.46, 0.73, 0.56], -2.3);
	let mut shadow = ArtPoly::new([0.035, 0.20, 0.23], -2.2);
	let mut pink = ArtPoly::new([0.79, 0.38, 0.47], -2.1);
	let mut rose = ArtPoly::new([1., 0.64, 0.65], -2.);
	let mut blush = ArtPoly::new([1., 0.83, 0.75], -1.9);
	let mut pearl = ArtPoly::new([1., 0.96, 0.84], -1.8);
	let mut pollen = ArtPoly::new(GOLD, -1.7);
	pond.fill(layout, &ellipse([0., 0.], 0., 4.5, 4.5));
	for r in [4.49, 4.58] {
		waves.line(layout, &ellipse([0., 0.], 0., r, r), 0.024, 0.024);
	}
	// Ripples break into little horizontal slivers of reflected light.
	for i in 0..36 {
		let y = i as f64 * 0.227 - 3.98;
		let reach = (4.42_f64.powi(2) - y * y).sqrt();
		for j in 0..3 {
			let phase = (i * 31 + j * 7) as f64;
			let x = reach * (phase.cos() * 0.23 + 0.64 * (j as f64 - 1.));
			let length = (0.35 + 0.24 * (phase * 7.).sin()).min(reach - x.abs());
			waves.line(layout, &[[x - length, y], [x + length, y]], 0.033, 0.);
		}
	}
	for (i, (p, r, a)) in [
		([-3.16, 2.58], 0.93, 0.3),
		([-2.36, 3.54], 0.46, 1.3),
		([-4.04, 1.24], 0.64, -1.4),
		([-4., 0.28], 0.33, 0.9),
		([0., 3.54], 0.81, 1.1),
		([0.24, 2.65], 0.35, 2.5),
		([2.50, 3.31], 0.69, 1.7),
		([3.47, 2.18], 0.97, -0.7),
		([4.25, 0.94], 0.32, 0.4),
		([-3.48, -1.78], 0.78, 2.7),
		([-3.33, -2.65], 0.46, 1.4),
		([-2.51, -3.34], 0.42, -1.1),
		([-0.16, -3.98], 0.44, -2.2),
		([0.48, -4.05], 0.24, 0.45),
		([3.70, -1.06], 0.51, 0.9),
		([3.51, -1.90], 0.36, 2.),
		([2.73, -2.96], 0.79, 2.8),
		([-1.88, 0.97], 0.43, 0.9),
		([1.87, -1.5], 0.39, -0.4),
	]
	.into_iter()
	.enumerate()
	{
		shine.line(layout, &ellipse(p, 0., 1.16 * r, 0.95 * r), 0.015, 0.015);
		let leaf = if i % 3 == 0 { &mut jade } else { &mut pad };
		let point =
			|angle: f64, s: f64| [p[0] + r * s * angle.cos(), p[1] + r * s * 0.83 * angle.sin()];
		for j in 0..20 {
			let start = a + 0.21 + (TAU - 0.42) * j as f64 / 20.;
			let end = start + (TAU - 0.42) / 20.;
			leaf.fill(layout, &[p, point(start, 1.), point(end, 1.)]);
			if j % 4 == 0 {
				veins.line(layout, &[p, point(start, 0.87)], 0.025, 0.);
			}
		}
		veins.disc(layout, point(a + 0.86, 0.61), 0.056 * r);
	}
	for &id in game.board().crowns() {
		let p = game.board().position(id);
		for i in 0..8 {
			let a = i as f64 * TAU / 8.;
			shadow.fill(layout, &petal(p, a, 0.85, 0.214));
			pink.fill(layout, &petal(p, a, 0.819, 0.179));
			rose.fill(layout, &petal(p, a, 0.728, 0.107));
			let b = a + PI / 8.;
			blush.fill(layout, &petal(p, b, 0.669, 0.154));
			pearl.fill(layout, &petal(p, b, 0.577, 0.096));
			pollen.disc(layout, offset(p, a, 0.325), 0.035);
		}
		pollen.disc(layout, p, 0.268);
	}
	vec![pond, waves, shine, pad, jade, veins, shadow, pink, rose, blush, pearl, pollen]
}

fn peacock(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	let mut mantle = ArtPoly::new([0.1, 0.19, 0.31], -2.8);
	let mut barbs = ArtPoly::new([0.16, 0.33, 0.43], -2.7);
	let mut quill = ArtPoly::new([0.12, 0.245, 0.35], -2.6);
	let mut eyes = ArtPoly::new([0.12, 0.51, 0.51], -2.5);
	let mut stripe = ArtPoly::new([0.23, 0.78, 0.66], -2.4);
	let mut brass = ArtPoly::new(GOLD, -2.3);
	let mut indigo = ArtPoly::new([0.16, 0.23, 0.55], -2.2);
	let mut navy = ArtPoly::new(INK, -2.1);
	let base: Point = [0., -3.25];
	// The narrow secondary plumes peek out between the five jeweled eyes.
	for side in [-1., 1.] {
		for (x, y) in [(1.62, 4.28), (3.75, 2.46), (4.84, -0.71), (4.05, -2.61), (2.84, -3.87)] {
			let tip: Point = [x * side, y];
			let a = (y - base[1]).atan2(tip[0]);
			let r = tip[0].hypot(y - base[1]);
			mantle.fill(layout, &petal(offset(base, a, 0.15 * r), a, 0.85 * r, 0.55));
			barbs.fill(layout, &petal(offset(base, a, r - 1.82), a, 1.75, 0.33));
			quill.fill(layout, &petal(offset(base, a, r - 1.61), a, 1.25, 0.255));
			brass.line(layout, &[offset(tip, a, -1.4), offset(tip, a, -0.61)], 0., 0.037);
			brass.disc(layout, offset(tip, a, -0.57), 0.049);
			stripe.disc(layout, offset(tip, a, -0.74), 0.035);
		}
	}
	for &node in game.board().crowns() {
		let p = game.board().position(node);
		let a = (p[1] - base[1]).atan2(p[0]);
		let r = p[0].hypot(p[1] - base[1]);
		let start = offset(base, a, 0.16 * r);
		quill.fill(layout, &petal(start, a, r * 0.84 + 0.89, 0.98));
		// Alternating lashes follow the eye's long axis.
		for side in [-1., 1.] {
			for i in 0..9 {
				let d = 0.56 + i as f64 * 0.266;
				let from = offset(p, a, -d - 0.72);
				let to = offset(offset(p, a, -d), a + side * FRAC_PI_2, 1. - d * d * 0.038);
				eyes.line(layout, &[from, to], 0.072, 0.);
			}
		}
		eyes.fill(layout, &ellipse(offset(p, a, -0.25), a, 1.16, 0.85));
		stripe.fill(layout, &ellipse(offset(p, a, -0.15), a, 0.93, 0.66));
		brass.fill(layout, &ellipse(offset(p, a, -0.09), a, 0.72, 0.55));
		indigo.fill(layout, &ellipse(offset(p, a, -0.12), a, 0.63, 0.465));
		navy.fill(layout, &ellipse(offset(p, a, -0.06), a, 0.43, 0.345));
		for j in 0..7 {
			let theta = a + (j as f64 - 3.) * 0.261;
			brass.disc(layout, offset(p, theta, 0.799), if j == 3 { 0.047 } else { 0.024 });
		}
	}
	let mut art = vec![mantle, barbs, quill, eyes, stripe, brass, indigo, navy];
	bird(layout, &mut art);
	art
}

fn bird(layout: &ViewLayout, art: &mut Vec<ArtPoly>) {
	let mut crest = ArtPoly::new(GOLD, -1.9);
	let mut shade = ArtPoly::new([0.10, 0.24, 0.49], -1.8);
	let mut body = ArtPoly::new([0.06, 0.48, 0.59], -1.7);
	let mut sea = ArtPoly::new([0.20, 0.76, 0.71], -1.6);
	let mut wing = ArtPoly::new([0.1, 0.25, 0.48], -1.5);
	let mut accent = ArtPoly::new(CREAM, -1.4);
	let mut pupil = ArtPoly::new(INK, -1.3);
	let head = [-0.27, -1.68];
	let breast = [0., -3.17];
	for i in 0..3 {
		let a = 1.08 + i as f64 * 0.37;
		let tip = offset(head, a, 0.63);
		crest.line(layout, &[head, tip], 0.009, 0.028);
		crest.disc(layout, tip, 0.09);
		body.disc(layout, tip, 0.056);
	}
	crest.fill(layout, &[[-0.46, -1.59], [-0.96, -1.86], [-0.45, -1.83]]);
	let neck = [breast, [0.13, -2.58], [0.12, -2.32], [0.05, -2.14], [-0.15, -1.91], head];
	crest.fill(layout, &ellipse(breast, 0., 0.78, 1.027));
	crest.line(layout, &neck, 0.99, 0.48);
	crest.disc(layout, head, 0.366);
	shade.fill(layout, &ellipse(breast, 0., 0.737, 0.99));
	shade.line(layout, &neck, 0.89, 0.39);
	shade.disc(layout, head, 0.32);
	body.fill(layout, &ellipse([-0.1, -3.14], 0., 0.628, 0.935));
	body.line(layout, &neck, 0.81, 0.36);
	body.disc(layout, head, 0.295);
	sea.fill(layout, &petal([-0.2, -2.7], -FRAC_PI_2 + 0.14, 1.17, 0.30));
	for side in [-1., 1.] {
		let root = [side * 0.48, -2.83];
		for i in 0..3 {
			let a = -FRAC_PI_2 + side * (0.18 + i as f64 * 0.42);
			sea.fill(layout, &petal(root, a, 1.28, 0.224));
			wing.fill(layout, &petal(root, a, 1.20, 0.167));
			let tip = offset(root, a, 0.89);
			accent.line(layout, &[root, tip], 0., 0.023);
			accent.disc(layout, tip, 0.041);
		}
	}
	for i in 0..3 {
		let y = -2.94 - i as f64 * 0.25;
		accent.line(layout, &[[-0.18, y], [0., y - 0.12], [0.18, y]], 0.03, 0.03);
	}
	let eye = [-0.33, -1.646];
	accent.fill(layout, &petal([-0.52, -1.72], 0.34, 0.507, 0.128));
	pupil.disc(layout, eye, 0.083);
	art.extend([crest, shade, body, sea, wing, accent, pupil]);
}

#[cfg(test)]
mod tests {
	use crate::{
		game::Action,
		puzzle::{is_puzzle_win, PuzzleSpec},
	};

	// ADD uses the current bench index. Routes deliberately interleave
	// moves so helpers can accompany double and triple rings.
	fn add(bench_index: usize, node: u8) -> Action {
		Action::Add { bench_index, node }
	}
	fn step(from: u8, to: u8) -> Action {
		Action::Move { from, to }
	}

	fn play_to_par(level: &str, actions: &[Action]) -> Result<(), String> {
		let puzzle = PuzzleSpec::load(level)?;
		let mut game = puzzle.build_game()?;
		for (i, &action) in actions.iter().enumerate() {
			game.apply(action)
				.map_err(|e| format!("{level} turn {} {action:?}: {e}", i + 1))?;
			if level == "plume" && !game.status().is_over() {
				assert_eq!(game.last_bot_moves().len(), 1);
			}
		}
		assert!(is_puzzle_win(game.status()));
		assert_eq!(puzzle.par, Some(actions.len() as u32));
		Ok(())
	}

	#[test]
	fn lily_delta_guardians_admit_different_single_rings() -> Result<(), String> {
		let puzzle = PuzzleSpec::load("delta")?;
		for (i, source, from, through, to) in [(1, 0, 5, 9, 14), (2, 1, 8, 13, 17)] {
			let mut game = puzzle.build_game()?;
			game.apply(add(i, source))?;
			game.apply(step(source, from))?;
			assert!(game.legal_destinations(from).contains(&to));
			assert!(!game.legal_swap_partners(from).contains(&through));
			game.apply(step(from, to))?;
			assert!(game.opponent_kind(through).is_some());
		}
		Ok(())
	}

	#[test]
	fn lily_delta_crosses_the_western_guardian() -> Result<(), String> {
		play_to_par(
			"delta",
			&[
				add(3, 3),
				add(1, 0),
				step(3, 12),
				step(0, 5),
				step(5, 14),
				step(14, 22),
				add(0, 3),
				step(3, 10),
				step(10, 18),
				step(18, 21),
				add(0, 0),
				step(0, 7),
				step(12, 20),
				step(7, 16),
				step(20, 24),
				step(16, 23),
			],
		)
	}

	#[test]
	fn peacock_court_crosses_the_patrol() -> Result<(), String> {
		play_to_par(
			"plume",
			&[
				add(1, 0),
				add(2, 1),
				add(0, 2),
				step(0, 13),
				step(2, 6),
				step(13, 24),
				step(6, 23),
				add(0, 2),
				step(2, 8),
				step(8, 15),
				step(15, 20),
				step(20, 25),
				add(0, 5),
				step(1, 11),
				step(11, 26),
				step(5, 12),
				step(12, 19),
				step(19, 27),
			],
		)
	}

	#[test]
	fn moon_bridge_reaches_both_lanterns_at_par() -> Result<(), String> {
		play_to_par(
			"bridge",
			&[
				add(0, 9),
				add(1, 11),
				step(11, 8),
				step(8, 3),
				step(3, 0),
				add(2, 12),
				add(1, 11),
				step(9, 2),
				add(0, 9),
				step(12, 7),
				step(11, 5),
				step(9, 1),
			],
		)
	}

	#[test]
	fn firefly_ring_closes_around_the_light_at_par() -> Result<(), String> {
		play_to_par(
			"loop",
			&[
				add(3, 11),
				add(0, 8),
				add(3, 16),
				step(8, 3),
				add(0, 8),
				step(8, 5),
				step(11, 6),
				add(0, 8),
				step(3, 2),
				step(8, 3),
				add(0, 8),
				step(16, 17),
				step(17, 1),
			],
		)
	}
}
