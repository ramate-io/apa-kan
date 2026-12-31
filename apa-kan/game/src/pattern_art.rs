//! Background illustrations for the two path puzzles. The sockets and all
//! playable lines are drawn by puzzle_art on top of these layers.
use crate::{
	game::Game,
	puzzle_art::{ellipse, offset, petal},
	tree_art::ArtPoly,
	visual::ViewLayout,
};
use std::f64::consts::{PI, TAU};

const GOLD: [f32; 3] = [1., 0.73, 0.37];
const CREAM: [f32; 3] = [1., 0.94, 0.74];
const O: [f64; 2] = [0., 0.];

pub fn world_polygons(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	match game.board().name() {
		"Moon Bridge" => moon(layout),
		"Firefly Ring" => firefly(layout),
		_ => Vec::new(),
	}
}

fn moon(l: &ViewLayout) -> Vec<ArtPoly> {
	let mut sky = ArtPoly::new([0.21, 0.22, 0.39], -2.9);
	let mut glow = ArtPoly::new([0.43, 0.31, 0.44], -2.8);
	let mut dusk = ArtPoly::new([0.73, 0.43, 0.40], -2.7);
	let mut moon = ArtPoly::new(CREAM, -2.6);
	let mut peaks = ArtPoly::new([0.30, 0.27, 0.42], -2.5);
	let mut sea = ArtPoly::new([0.08, 0.18, 0.29], -2.4);
	let mut ripple = ArtPoly::new([0.15, 0.34, 0.42], -2.3);
	let mut reflection = ArtPoly::new([0.58, 0.45, 0.36], -2.2);
	let mut ink = ArtPoly::new([0.09, 0.10, 0.22], -2.1);
	let mut red = ArtPoly::new([0.76, 0.30, 0.22], -2.);
	let mut gold = ArtPoly::new(GOLD, -1.9);
	let mut light = ArtPoly::new(CREAM, -1.8);
	// Shift the medallion above the centerline to leave room for the hand.
	const LIFT: f64 = 0.22;
	const R: f64 = 4.62;
	let circle = |start: f64, end: f64, r: f64| {
		let n = crate::visual::circle_segments(r as f32 * l.scale * l.pixel_ratio);
		(0..=n)
			.map(|i| offset([0., LIFT], start + (end - start) * f64::from(i) / f64::from(n), r))
			.collect::<Vec<_>>()
	};
	sky.fill(l, &circle(0., TAU, R));
	glow.fill(l, &circle(0., PI, 4.25));
	let orb = [0., 2.75];
	for (layer, r) in [(&mut glow, 1.71), (&mut dusk, 1.41), (&mut moon, 1.18)] {
		layer.fill(l, &ellipse(l, orb, 0., r, r));
	}
	moon.line(l, &ellipse(l, orb, 0., 1.51, 1.51), 0.018, 0.018);
	for s in [-1., 1.] {
		for (x, y, w) in
			[(1.44, 2.37, 0.83), (1.98, 2.52, 0.49), (2.53, 1.91, 0.96), (1.16, 2.06, 0.59)]
		{
			dusk.fill(l, &ellipse(l, [x * s, y], 0., w, 0.046));
		}
		for (x, y) in
			[(1.78, 3.45), (2.69, 2.78), (1.16, 4.17), (3.55, 2.36), (2.36, 3.32), (2.09, 2.96)]
		{
			moon.disc(l, [s * x, y], 0.03);
		}
		peaks.fill(
			l,
			&[
				[0., 0.],
				[0., 0.69],
				[s * 1.41, 1.46],
				[s * 1.87, 1.21],
				[s * 2.95, 2.21],
				[s * 4.45, 0.75],
				[s * 4.59, 0.],
			],
		);
		let x = 3.82 * s;
		ink.fill(l, &[[x - 0.52, 0.95], [x - 0.39, -0.52], [x + 0.39, -0.52], [x + 0.52, 0.95]]);
		red.fill(l, &[[x - 0.43, 0.89], [x - 0.34, -0.43], [x + 0.34, -0.43], [x + 0.43, 0.89]]);
		for d in [-1., 1.] {
			gold.line(l, &[[x + d * 0.44, 0.93], [x + d * 0.32, -0.47]], 0.031, 0.031);
			light.line(l, &[[x + d * 0.25, 0.89], [x + d * 0.18, -0.43]], 0.072, 0.049);
		}
		for (y, w) in [(0.91, 0.68), (1.36, 0.52)] {
			let roof = [
				[x - w, y + 0.13],
				[x - w * 0.65, y + 0.16],
				[x, y + 0.53],
				[x + w * 0.65, y + 0.16],
				[x + w, y + 0.13],
				[x + w * 0.68, y],
				[x - w * 0.68, y],
			];
			ink.fill(l, &roof);
			gold.line(l, &roof[..5], 0.048, 0.048);
			red.line(l, &roof[5..], 0.069, 0.069);
		}
		gold.disc(l, [x, 1.97], 0.077);
		gold.line(l, &[[x - 0.42, -0.47], [x + 0.42, -0.47]], 0.056, 0.056);
		gold.line(l, &[[x, -0.47], [x, -1.05]], 0.025, 0.025);
		gold.disc(l, [x, -0.82], 0.093);
		red.line(l, &[[x, -0.94], [x, -1.49]], 0.086, 0.21);
	}
	let horizon = (LIFT / R).asin();
	sea.fill(l, &circle(PI + horizon, TAU - horizon, R));
	for i in 1..24 {
		let y = -0.18 * i as f64;
		let bound = ((R - 0.04).powi(2) - (y - LIFT).powi(2)).sqrt();
		let w = 0.21 + 0.83 * ((i * 7) % 11) as f64 / 11.;
		reflection.fill(l, &ellipse(l, [0.16 * (i as f64 * 2.).sin(), y], 0., w, 0.033));
		for j in -4..=4 {
			let x = j as f64 * 1.11 + 0.52 * (i % 2) as f64;
			if x.abs() + 0.44 < bound {
				let span = 0.16 + ((i * 19 + j * 7) as f64).sin().abs() * 0.28;
				ripple.fill(l, &ellipse(l, [x, y], 0., span, 0.025));
			}
		}
	}
	gold.line(l, &circle(0., TAU, R + 0.02), 0.025, 0.025);
	vec![sky, glow, dusk, moon, peaks, sea, ripple, reflection, ink, red, gold, light]
}

fn firefly(l: &ViewLayout) -> Vec<ArtPoly> {
	let mut shade = ArtPoly::new([0.055, 0.21, 0.21], -2.9);
	let mut leaf = ArtPoly::new([0.10, 0.32, 0.29], -2.8);
	let mut vein = ArtPoly::new([0.24, 0.46, 0.36], -2.7);
	let mut bud = ArtPoly::new([0.80, 0.40, 0.28], -2.6);
	let mut halo = ArtPoly::new([0.32, 0.44, 0.23], -2.5);
	let mut wing = ArtPoly::new([0.40, 0.79, 0.65], -2.4);
	let mut inlay = ArtPoly::new([0.095, 0.45, 0.41], -2.3);
	let mut trim = ArtPoly::new(GOLD, -2.25);
	let mut ink = ArtPoly::new([0.04, 0.14, 0.17], -2.2);
	let mut gold = ArtPoly::new(GOLD, -2.1);
	let mut light = ArtPoly::new(CREAM, -2.);
	shade.fill(l, &ellipse(l, O, 0., 4.64, 4.64));
	for i in 0..6 {
		let a = i as f64 * TAU / 6.;
		for s in [-1., 1.] {
			for (r, b, w) in [(3.14, 0.38, 0.34), (3.44, 0.22, 0.26), (3.63, 0.072, 0.19)] {
				let root = offset(O, a + s * b, r);
				let dir = a + s * (b - 0.22);
				let blade = petal(root, dir, 1.23, w);
				leaf.fill(l, &blade);
				vein.line(l, &blade, 0.026, 0.026);
				vein.line(l, &[root, offset(root, dir, 1.15)], 0.044, 0.006);
			}
			let flower = offset(O, a + s * 0.32, 4.46);
			for j in -1..=1 {
				bud.fill(l, &petal(flower, a + j as f64 * 0.65, 0.38, 0.095));
			}
			gold.disc(l, flower, 0.069);
		}
		vein.fill(l, &petal(offset(O, a + PI / 6., 1.57), a + PI / 6., 1.74, 0.42));
	}
	let bulb = [0., -0.67];
	for (layer, r) in [(&mut leaf, 0.87), (&mut halo, 0.65)] {
		layer.fill(l, &ellipse(l, bulb, 0., r, r));
	}
	for s in [-1., 1.] {
		for (a, len, width) in [(0.62, 1.56, 0.38), (-0.39, 1.22, 0.31)] {
			let dir = if s > 0. { a } else { PI - a };
			let blade = petal(offset([0., 0.13], dir, 0.22), dir, len - 0.22, width);
			wing.fill(l, &blade);
			trim.line(l, &blade, 0.032, 0.032);
			inlay.fill(l, &petal(offset([0., 0.13], dir, 0.33), dir, len * 0.65, width * 0.66));
			trim.line(l, &[[0., 0.13], offset([0., 0.13], dir, len * 0.89)], 0.022, 0.008);
		}
		trim.line(l, &[[0., 0.55], [0.21 * s, 0.98], [0.39 * s, 1.11]], 0.034, 0.019);
		light.disc(l, [0.39 * s, 1.11], 0.055);
		for (x, y) in [(0.77, 1.19), (0.62, -0.89), (1.28, -0.59), (0.22, -1.33)] {
			gold.disc(l, [x * s, y], 0.039);
		}
	}
	ink.fill(l, &ellipse(l, O, 0., 0.26, 0.61));
	ink.disc(l, [0., 0.51], 0.23);
	gold.line(l, &ellipse(l, [0., 0.51], 0., 0.21, 0.21), 0.029, 0.029);
	gold.fill(l, &ellipse(l, bulb, 0., 0.26, 0.43));
	light.fill(l, &ellipse(l, bulb, 0., 0.18, 0.34));
	for y in [-0.16, 0.05, 0.26] {
		gold.line(l, &[[-0.22, y], [0., y - 0.09], [0.22, y]], 0.036, 0.036);
	}
	vec![shade, leaf, vein, bud, halo, wing, inlay, trim, ink, gold, light]
}
