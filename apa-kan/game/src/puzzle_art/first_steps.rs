//! Miniature gardens. Grow stems, stones and blossoms from the
//! playable graph so the shared foreground can always trace the route.
use super::*;

pub(super) fn paint(
	l: &ViewLayout,
	game: &Game,
	palette: crate::visual::RingPalette,
) -> Vec<ArtPoly> {
	let board = game.board();
	let (soil, foliage) = match board.name() {
		"The First Petal" | "Sprout" => ([0.055, 0.26, 0.23], [0.18, 0.58, 0.38]),
		"Two Roads" | "Stepping Stones" => ([0.045, 0.19, 0.32], [0.13, 0.47, 0.49]),
		"The Fork" => ([0.22, 0.14, 0.32], [0.47, 0.29, 0.54]),
		_ => ([0.26, 0.13, 0.20], [0.26, 0.48, 0.43]),
	};
	let mut field = ArtPoly::new(soil, -3.);
	let mut shadow = ArtPoly::new(INK, -2.9);
	let mut leaf = ArtPoly::new(foliage, -2.8);
	let mut vein = ArtPoly::new(GOLD, -2.7);
	let mut ivory = ArtPoly::new(CREAM, -2.6);
	field.disc(l, [0., 0.], 3.85);
	for r in [3.79, 3.91] {
		leaf.line(l, &ellipse(l, [0., 0.], 0., r, r), 0.025, 0.025);
	}
	for i in 0..32 {
		let a = i as f64 * TAU / 32.;
		vein.disc(l, offset([0., 0.], a, 3.85), if i % 4 == 0 { 0.065 } else { 0.028 });
	}

	// A tapered midrib and two pairs of side veins on the larger leaves.
	let mut blade = |base: Point, a: f64, length: f64| {
		shadow.fill(l, &petal(base, a, length + 0.06, 0.23 * length));
		leaf.fill(l, &petal(base, a, length, 0.2 * length));
		vein.line(l, &[base, offset(base, a, 0.87 * length)], 0.035, 0.);
		if length > 1.2 {
			for t in [0.16, 0.39] {
				let p = offset(base, a, length * t);
				for side in [-0.55, 0.55] {
					vein.line(l, &[p, offset(p, a + side, 0.32 * length)], 0.016, 0.);
				}
			}
		}
	};
	match board.name() {
		"The First Petal" => {
			for arc in board.arcs() {
				let stem = arc.sample(12);
				blade(stem[4], 2.56, 1.61);
				blade(stem[7], 0.24, 1.26);
			}
		}
		"Sprout" => {
			let Some(arc) = board.arcs().first() else { return Vec::new() };
			let stem = arc.sample(12);
			blade(stem[4], 0.35, 2.88);
			blade(stem[6], PI - 0.49, 2.44);
			blade(stem[2], PI - 0.18, 1.42);
			blade(stem[8], 0.46, 1.34);
			if let Some(&tip) = board.positions().get(2) {
				for i in 0..3 {
					blade(tip, 0.08 + i as f64 * 0.96, 0.89);
				}
			}
		}
		"Two Roads" | "Stepping Stones" => {
			// Cattails on the far bank and three flat, reflected river stones.
			for x in [-2.72, -2.14, -1.55] {
				let p = [x, 0.58];
				blade(p, 1.14, 1.34);
				blade(p, 1.95, 0.86);
			}
			for p in [[1.97, -1.96], [2.54, -1.57]] {
				blade(p, 1.05, 0.94);
				blade(p, 2.02, 0.76);
			}
			for &p in board.positions() {
				for r in [0.94, 1.19] {
					leaf.line(l, &ellipse(l, p, 0., r, r * 0.42), 0.019, 0.019);
				}
				shadow.fill(l, &ellipse(l, p, 0., 0.84, 0.55));
				leaf.fill(l, &ellipse(l, [p[0], p[1] + 0.10], 0., 0.79, 0.48));
				ivory.line(
					l,
					&[offset(p, 2.61, 0.67), offset(p, 2.10, 0.53), offset(p, 1.62, 0.50)],
					0.035,
					0.,
				);
			}
		}
		"The Fork" => {
			// The high branch wraps around a fern. Keep its fronds well
			// inside the two routes, leaving every white socket visible.
			for i in 0..6 {
				let t = i as f64 / 5.;
				for side in [-1., 1.] {
					blade(
						[0., -1.81 + t * 2.42],
						FRAC_PI_2 + side * (1.18 - t * 0.43),
						1.49 - 0.68 * t * t,
					);
				}
			}
			vein.line(l, &[[0., -1.98], [0., 1.19]], 0.061, 0.014);
		}
		_ => {
			// Two sweeping sprays with a butterfly between the flowers.
			for (arc, side) in board.arcs().iter().zip([-1., 1.]) {
				let stem = arc.sample(12);
				blade(stem[3], FRAC_PI_2 - side * 1.33, 1.58);
				blade(stem[6], FRAC_PI_2 + side * 0.76, 1.33);
				blade(stem[7], FRAC_PI_2 - side * 0.83, 1.52);
			}
			let p = [0., 1.52];
			for side in [-1., 1.] {
				for (turn, len) in [(0.78, 1.55), (2.42, 1.12)] {
					let a = FRAC_PI_2 + side * turn;
					vein.fill(l, &petal(p, a, len, 0.27 * len));
					ivory.fill(l, &petal(p, a, len * 0.84, 0.14 * len));
				}
				ivory.line(l, &[p, offset(p, FRAC_PI_2 + side * 0.37, 0.84)], 0.048, 0.);
			}
			ivory.fill(l, &ellipse(l, p, 0., 0.10, 0.49));
		}
	}

	let mut art = vec![field, shadow, leaf, vein, ivory];
	for &id in board.crowns() {
		let p = board.position(id);
		let hue = game
			.crown_required_color(id)
			.map_or(foliage, |c| palette.rgb(c).map(|v| f32::from(v) / 255.));
		let mut outline = ArtPoly::new(INK, -2.5);
		let mut petals = ArtPoly::new(CREAM, -2.4);
		let mut pollen = ArtPoly::new(hue, -2.3);
		for i in 0..9 {
			let a = i as f64 * TAU / 9.;
			outline.fill(l, &petal(p, a, 1.04, 0.28));
			petals.fill(l, &petal(p, a, 0.97, 0.227));
			pollen.fill(l, &petal(p, a, 0.8, 0.098));
		}
		outline.disc(l, p, 0.46);
		petals.disc(l, p, 0.398);
		pollen.disc(l, p, 0.34);
		art.extend([outline, petals, pollen]);
	}
	art
}
