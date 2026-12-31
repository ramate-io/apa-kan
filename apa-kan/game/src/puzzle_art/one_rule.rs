//! Painted vignettes for the learning playlists. Branches follow the actual arcs;
//! every socket and the live link outlines are drawn by the shared foreground.
use super::*;

pub(super) fn paint(l: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	let board = game.board();
	let (ground, foliage, accent) = match board.name() {
		"Blue Crossing" => ([0.04, 0.23, 0.36], [0.09, 0.40, 0.51], [0.37, 0.85, 0.78]),
		"A Helping Hand" | "Side by Side" => {
			([0.13, 0.29, 0.22], [0.30, 0.54, 0.32], [0.99, 0.56, 0.26])
		}
		"Trading Places" | "Change Places" => {
			([0.27, 0.12, 0.29], [0.44, 0.24, 0.44], [0.96, 0.42, 0.56])
		}
		"Thorn Narrows" | "Thorn Path" => {
			([0.30, 0.10, 0.17], [0.56, 0.24, 0.25], [0.94, 0.32, 0.36])
		}
		"Morning Dew" | "Dewdrop" => ([0.045, 0.26, 0.26], [0.12, 0.46, 0.38], [0.32, 0.78, 0.95]),
		"Loose Threads" | "Woven Bridge" => {
			([0.12, 0.13, 0.32], [0.24, 0.30, 0.54], [0.94, 0.32, 0.32])
		}
		"Strange Company" => ([0.08, 0.22, 0.29], [0.17, 0.41, 0.43], [0.94, 0.57, 0.25]),
		"Three Sisters" => ([0.23, 0.11, 0.24], [0.49, 0.23, 0.37], [0.96, 0.47, 0.57]),
		"The Stronger Bond" => ([0.04, 0.19, 0.23], [0.09, 0.38, 0.39], [0.96, 0.66, 0.28]),
		"Moon Pass" | "The Night Garden" => {
			([0.046, 0.105, 0.24], [0.115, 0.24, 0.36], [0.89, 0.32, 0.27])
		}
		_ => return Vec::new(),
	};
	let mut field = ArtPoly::new(ground, -2.95);
	let mut leaves = ArtPoly::new(foliage, -2.85);
	let mut veins = ArtPoly::new(ground, -2.75);
	let mut ink = ArtPoly::new(INK, -2.65);
	let mut silk = ArtPoly::new(accent, -2.55);
	let mut gold = ArtPoly::new(GOLD, -2.45);
	let mut moon = None;
	let mut ivory = ArtPoly::new(CREAM, -2.35);

	let mut flowers = board.crowns();

	// A scalloped border of alternating seeds and paired leaflets.
	field.disc(l, [0., 0.], 4.55);
	for r in [4.28, 4.56] {
		leaves.line(l, &ellipse(l, [0., 0.], 0., r, r), 0.028, 0.028);
	}
	for i in 0..28 {
		let a = TAU * i as f64 / 28.;
		let p = offset([0., 0.], a, 4.42);
		gold.disc(l, p, 0.045);
		for sign in [-1., 1.] {
			let tip = offset(p, a + sign * FRAC_PI_2, 0.16);
			leaves.fill(l, &petal(tip, a + sign * 1.61, 0.33, 0.078));
		}
	}

	match board.name() {
		"Blue Crossing" => {
			// Two dragonflies skim concentric rings on opposite banks.
			for sign in [-1., 1.] {
				let pool = [-2.16 * sign, 1.54 * sign];
				for r in [0.62, 1., 1.34, 1.51] {
					leaves.line(l, &ellipse(l, pool, 0., r, r * 0.43), 0.032, 0.032);
				}
				let thorax = [-1.48 * sign, 2.28 * sign];
				let axis = 0.27 + if sign < 0. { PI } else { 0. };
				for side in [-1., 1.] {
					for angle in [1.27, 1.87] {
						let a = axis + side * angle;
						ink.fill(l, &petal(thorax, a, 1.34, 0.20));
						silk.fill(l, &petal(thorax, a, 1.28, 0.15));
						ivory.line(l, &[thorax, offset(thorax, a, 1.16)], 0.033, 0.);
					}
				}
				for i in 0..8 {
					gold.disc(l, offset(thorax, axis, -0.165 * i as f64), 0.113 - 0.007 * i as f64);
				}
				ink.disc(l, offset(thorax, axis, 0.16), 0.18);
				for a in [-0.5, 0.5] {
					ivory.disc(l, offset(thorax, axis + a, 0.245), 0.052);
				}
			}
		}
		"The Night Garden" | "Loose Threads" | "Woven Bridge" => {
			// Hanging lanterns and a woven reflection beneath the arch.
			for row in 0..3 {
				let y = -1.12 - 0.56 * row as f64;
				let width = (4.12_f64.powi(2) - (y - 0.25).powi(2)).sqrt();
				for s in [-1., 1.] {
					let path: Vec<_> = (0..=64)
						.map(|i| {
							let x = width * (i as f64 / 32. - 1.);
							[x, y + 0.19 * s * (3.4 * x).sin()]
						})
						.collect();
					leaves.line(l, &path, 0.086, 0.086);
				}
			}
			for i in 0..56 {
				let a = 2.4 * i as f64;
				let p = offset([0., 0.], a, 2.8 + 1.25 * ((i * 13) % 17) as f64 / 17.);
				if p[1] > 1.35 {
					ivory.disc(l, p, 0.042);
				}
			}
			let goal = game.puzzle_goal();
			let lanterns = match &goal {
				crate::puzzle::Goal::Bridge { ends } => ends.as_slice(),
				crate::puzzle::Goal::Crown => {
					flowers = &[];
					board.crowns()
				}
				_ => return Vec::new(),
			};
			for &id in lanterns {
				let [x, y] = board.position(id);
				let p = [x, y];
				ink.fill(l, &ellipse(l, p, 0., 0.93, 1.23));
				silk.fill(l, &ellipse(l, p, 0., 0.85, 1.14));
				for r in [0.34, 0.64] {
					gold.line(l, &ellipse(l, p, 0., r, 1.11), 0.028, 0.028);
				}
				for s in [-1., 1.] {
					let cap = y + s * 1.06;
					ink.line(l, &[[x - 0.54, cap], [x + 0.54, cap]], 0.21, 0.21);
					gold.line(l, &[[x - 0.47, cap], [x + 0.47, cap]], 0.052, 0.052);
				}
				gold.line(l, &[[x, y + 1.14], [x, 2.69]], 0.042, 0.042);
				gold.disc(l, [x, y - 1.33], 0.135);
				silk.line(l, &[[x, y - 1.45], [x, y - 2.04]], 0.092, 0.33);
			}
		}
		_ => {
			// Leaves and thorns grow from the stems, below the path outlines.
			for arc in board.arcs() {
				let path = arc.sample(12);
				for (i, s) in [(3, 1.), (6, -1.), (8, 1.)] {
					let [x, y] = path[i];
					let a = (path[i + 1][1] - y).atan2(path[i + 1][0] - x) + s * 1.16;
					if board.name() == "Thorn Narrows"
						|| (board.name() == "Thorn Path" && (arc.from == 1 || arc.to == 1))
					{
						leaves.fill(l, &[path[i - 1], offset([x, y], a, 0.59), path[i + 1]]);
					} else {
						leaves.fill(l, &petal([x, y], a, 1.15, 0.28));
						veins.line(l, &[[x, y], offset([x, y], a, 1.06)], 0.079, 0.);
					}
				}
			}
			match board.name() {
				"Morning Dew" | "Dewdrop" => {
					// Pointed water drop on a folded leaf.
					let p = [-0.15, 0.56];
					leaves.fill(l, &petal([-0.83, -0.5], 0.24, 1.82, 0.43));
					veins.line(l, &[[-0.83, -0.5], [0.93, -0.07]], 0.075, 0.);
					for (layer, r) in [(&mut ink, 0.68), (&mut silk, 0.61)] {
						layer.disc(l, p, r);
						layer.fill(
							l,
							&[
								offset(p, 0.44, r),
								offset(p, PI - 0.44, r),
								offset(p, FRAC_PI_2, 2.24 * r),
							],
						);
					}
					ivory.fill(l, &ellipse(l, [-0.39, 0.69], -0.37, 0.073, 0.18));
					ivory.disc(l, [-0.43, 0.41], 0.056);
				}
				"Thorn Narrows" | "Thorn Path" => {
					// A curled rose at the heart of the bramble.
					let p = [0.32, -0.11];
					for i in 0..7 {
						let a = TAU * i as f64 / 7.;
						ink.fill(l, &ellipse(l, offset(p, a, 0.60), a, 0.51, 0.38));
						silk.fill(l, &ellipse(l, offset(p, a, 0.60), a, 0.47, 0.34));
					}
					let spiral: Vec<_> = (0..=52)
						.map(|i| offset(p, i as f64 * 0.24, 0.035 + i as f64 * 0.012))
						.collect();
					gold.line(l, &spiral, 0.10, 0.028);
				}
				"Moon Pass" => {
					// A thin crescent over the ridge, clear of the central crossing.
					let mut sky = ArtPoly::new(ground, -2.3);
					ivory.disc(l, [-1.92, 2.14], 0.86);
					sky.disc(l, [-1.61, 2.32], 0.77);
					ivory.fill(l, &ellipse(l, [2.18, 1.77], 0., 0.06, 0.2));
					ivory.fill(l, &ellipse(l, [2.18, 1.77], 0., 0.2, 0.06));
					moon = Some(sky);
				}
				"Strange Company" | "Three Sisters" | "The Stronger Bond" => {
					for side in [-1., 1.] {
						for i in 0..4 {
							let a = FRAC_PI_2 + side * (0.43 + 0.15 * i as f64);
							let tip = offset([0., 0.], a, 3.82);
							leaves.fill(l, &petal(tip, a + PI + side * 0.5, 0.8, 0.17));
							gold.disc(l, tip, 0.068);
						}
					}
				}
				_ => {
					// Matched orange wings over the two shoots, or a pink
					// moth crossing between the two starts.
					let p = if matches!(board.name(), "A Helping Hand" | "Side by Side") {
						[0., 1.05]
					} else {
						[-0.96, -1.97]
					};
					for s in [-1., 1.] {
						for (angle, length, width) in [(0.89, 1.44, 0.44), (2.12, 1.07, 0.31)] {
							let a = FRAC_PI_2 + s * angle;
							ink.fill(l, &petal(p, a, length, width));
							silk.fill(l, &petal(p, a, length - 0.08, width - 0.08));
							gold.fill(l, &petal(p, a, length * 0.67, width * 0.4));
							ivory.disc(l, offset(p, a, length * 0.7), 0.072);
						}
						let tip = offset(p, FRAC_PI_2 + s * 0.34, 0.78);
						gold.line(l, &[p, tip], 0.027, 0.021);
						gold.disc(l, tip, 0.046);
					}
					gold.fill(l, &ellipse(l, p, 0., 0.084, 0.56));
				}
			}
		}
	}
	for &node in flowers {
		let p = board.position(node);
		for i in 0..9 {
			let a = i as f64 * TAU / 9.;
			ink.fill(l, &petal(p, a, 1.07, 0.29));
			silk.fill(l, &petal(p, a, 1., 0.24));
			ivory.fill(l, &petal(p, a, 0.79, 0.09));
			gold.disc(l, offset(p, a + PI / 9., 0.61), 0.066);
		}
		gold.disc(l, p, 0.36);
	}
	let mut art = vec![field, leaves, veins, ink, silk, gold, ivory];
	art.extend(moon);
	art
}
