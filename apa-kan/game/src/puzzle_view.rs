//! Shared artwork for the interactive board, tile inspector and PNG exports.
use crate::{
	game::{CaptureMark, Game, RingType, Tile},
	puzzle::opponents::Kind,
	tree_art::{self, ArtPoly},
	visual::{self, ViewLayout},
};

pub(crate) fn art(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	if !game.rules().solo {
		Vec::new()
	} else if game.board().name() == "Crown Ascent" {
		tree_art::world_polygons(layout)
	} else {
		crate::puzzle_art::world_polygons(layout, game)
	}
}

#[cfg(feature = "desktop")]
pub(crate) fn role(game: &Game, tile: Tile) -> Option<Kind> {
	if tile.owner == crate::game::Player::One {
		return None;
	}
	game.tiles()
		.find(|(_, t)| t.id == tile.id)
		.and_then(|(id, _)| game.opponent_kind(id))
}

type Layer = (Vec<[f32; 2]>, [f32; 3]);

fn disc(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
	(0..40)
		.map(|i| {
			let (s, c) = (std::f32::consts::TAU * i as f32 / 40.).sin_cos();
			[x + r * c, y + r * s]
		})
		.collect()
}

/// These boards have more than a board unit between neighboring
/// nodes. Use that space to keep three rings readable at fit zoom.
pub(crate) fn size_tiles(layout: &mut ViewLayout, game: &Game) {
	if game.rules().solo
		&& game.board().name() != "Crown Ascent"
		&& crate::puzzle_catalog::by_name(game.board().name()).is_some()
	{
		layout.tile_radius = layout.scale * 0.345;
	}
}

// Sample both edges as filled, concentric silhouettes. Rotational symmetry
// keeps the centroid inside every fan triangle used by the mesh renderer.
fn radial(samples: usize, radius: impl Fn(usize, f32) -> f32) -> Vec<[f32; 2]> {
	(0..samples)
		.map(|i| {
			let theta = std::f32::consts::TAU * i as f32 / samples as f32;
			let r = radius(i, theta);
			let (s, c) = theta.sin_cos();
			[r * c, r * s]
		})
		.collect()
}

fn rim(kind: RingType, radius: f32, width: f32, side: f32) -> Vec<[f32; 2]> {
	let center = radius - width * 0.5;
	match kind {
		RingType::Normal => disc(0., 0., if side > 0. { radius } else { radius - width }),
		RingType::Zag => radial(2 * visual::TILE_ZAG_TEETH as usize, |i, _| {
			let tooth = if i % 2 == 0 { 0.34 } else { -0.34 };
			center + width * (tooth + side * 0.32)
		}),
		RingType::Bead => radial(14 * 10, |i, _| {
			center + side * width * visual::bead_half_width_at(i as f64, 10., 0.64, 0.1) as f32
		}),
		RingType::Braid => {
			radial(96, |_, theta| center + width * (0.35 * (4. * theta).sin() + side * 0.31))
		}
	}
}

// Two waves exchange places eight times. Each half of the weave uses
// three silhouettes: first color, second color, then the paper or backing.
// Taper the receding thread as it passes under the advancing one.
fn braid_pair(
	layers: &mut Vec<Layer>,
	colors: [[f32; 3]; 2],
	center: f32,
	width: f32,
	paper: [f32; 3],
	back: [f32; 3],
) {
	for side in [1., -1.] {
		for (layer, ink) in [colors[0], colors[1], if side > 0. { paper } else { back }]
			.into_iter()
			.enumerate()
		{
			let points = radial(128, |_, theta| {
				let (wave, slope) = (4. * theta + std::f32::consts::PI / 32.).sin_cos();
				let offset = 0.80 * wave.abs();
				let mut outer = side * offset + 0.42;
				let mut inner = side * offset - 0.42;
				if side * wave * slope < 0. {
					if side > 0. {
						inner = (0.42 - offset * 0.65).clamp(inner, outer);
					} else {
						outer = (offset * 0.65 - 0.42).clamp(inner, outer);
					}
				}
				let edge =
					if layer == 0 || (layer == 1 && side * wave < 0.) { outer } else { inner };
				center + width * edge
			});
			layers.push((points, ink));
		}
	}
}

// Solo pieces use one common ring palette. Only the center denotes a
// guardian or patrol, so a hand tile keeps its color after placement.
fn ring_ink(color: crate::game::TileColor) -> [f32; 3] {
	visual::ring_rgb(color, false).map(|v| f32::from(v) / 255.)
}

/// Draw the same rings and centered stride marks on all standard pieces.
/// The backing shows allegiance. Emblems retain their regular renderer.
pub(crate) fn face(tile: Tile, role: Option<Kind>) -> Option<Vec<Layer>> {
	let n = tile.ring_strokes();
	if !tile.emblem.is_none() {
		return None;
	}
	let pearl = [1., 0.978, 0.902];
	let (back, ink) = match role {
		Some(Kind::Fixed) => ([0.065, 0.105, 0.15], pearl),
		Some(Kind::Bot) => ([0.66, 0.08, 0.25], pearl),
		None => (pearl, [0.054, 0.167, 0.166]),
	};
	// Keep a dark gap even between repeated colors.
	let band = visual::SEPARATOR.map(|v| f32::from(v) / 255.);
	let (width, gap) = match n {
		1 => (0.18, 0.),
		2 => (0.148, 0.078),
		_ => (0.115, 0.057),
	};
	let mut layers = vec![(disc(0., 0., 1.), pearl)];
	let mut i = 0;
	while i < n {
		let radius = 0.928 - f32::from(i) * (width + gap);
		let color = ring_ink(tile.stroke_color(i));
		let kind = tile.stroke_type(i);
		if kind == RingType::Braid && i + 1 < n && tile.stroke_type(i + 1) == RingType::Braid {
			let colors = [color, ring_ink(tile.stroke_color(i + 1))];
			braid_pair(
				&mut layers,
				colors,
				radius - width - gap * 0.5,
				width,
				band,
				if i + 2 == n { back } else { band },
			);
			i += 2;
		} else {
			layers.push((rim(kind, radius, width, 1.), color));
			layers.push((rim(kind, radius, width, -1.), if i + 1 == n { back } else { band }));
			i += 1;
		}
	}
	let count = visual::capture_mark_count(tile);
	// Only the longest stride needs narrower marks on a crowded face.
	let shaped = tile.stroke_type(n - 1) != RingType::Normal;
	let scale = match (n, count) {
		(3, 3) if shaped => 0.65,
		(2, 3) if shaped => 0.77,
		(3, 3) => 0.73,
		(2, 3) => 0.88,
		_ => 1.,
	};
	for i in 0..count {
		let x = (f32::from(i) - f32::from(count - 1) * 0.5) * 0.42 * scale;
		let mark = match tile.capture {
			CaptureMark::Triangle => vec![
				[x, 0.22 * scale],
				[x - 0.19 * scale, -0.145 * scale],
				[x + 0.19 * scale, -0.145 * scale],
			],
			CaptureMark::Dot => disc(x, 0., 0.163 * scale),
		};
		layers.push((mark, ink));
	}
	Some(layers)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::{Player, TileColor};

	#[test]
	fn every_backing_preserves_all_rings_and_stride_marks() -> Result<(), String> {
		let colors = [TileColor::Green, TileColor::Orange, TileColor::Blue];
		for count in 1..=3 {
			for dots in 1..=3 {
				for mark in [CaptureMark::Triangle, CaptureMark::Dot] {
					let tile =
						Tile::with_rings(1, Player::One, &colors[..count], count as u8, dots)
							.with_capture(mark);
					let player = face(tile, None).ok_or("missing player face")?;
					let guard = face(tile, Some(Kind::Fixed)).ok_or("missing guard face")?;
					let bot = face(tile, Some(Kind::Bot)).ok_or("missing bot face")?;
					let center = 2 * count;
					assert_eq!(player.len(), center + 1 + dots as usize);
					assert_ne!(guard[center].1, bot[center].1);
					for other in [&guard, &bot] {
						assert_ne!(player[center].1, other[center].1);
						assert_eq!(player[..center], other[..center]);
						assert_eq!(player.len(), other.len());
						for (a, b) in player.iter().zip(other) {
							assert_eq!(a.0, b.0);
						}
						for (poly, ink) in &other[center + 1..] {
							assert_ne!(ink, &other[center].1);
							assert!(poly.iter().all(|p| p[0].hypot(p[1]) < other[center].0[0][0]));
						}
					}
				}
			}
		}
		Ok(())
	}

	#[test]
	fn shaped_rings_keep_their_colors_backing_and_clear_center() -> Result<(), String> {
		use RingType::{Bead, Braid, Normal, Zag};
		for kinds in [[Normal, Bead], [Zag, Normal], [Normal, Braid], [Braid, Braid]] {
			let parts = [(TileColor::Blue, kinds[0]), (TileColor::Teal, kinds[1])];
			let tile = Tile::with_typed_rings(1, Player::One, &parts, 2, 3);
			let player = face(tile, None).ok_or("missing player face")?;
			let center = player.len() - 4;
			assert!(center <= 6);
			for (color, _) in parts {
				assert!(player[..center].iter().any(|(_, ink)| *ink == ring_ink(color)));
			}
			// A centroid fan must wind consistently even at the valleys
			// between beads, teeth, or crossings.
			for (poly, _) in &player[..=center] {
				for [o, a, b] in visual::polygon_triangles(poly) {
					assert!((a[0] - o[0]) * (b[1] - o[1]) > (a[1] - o[1]) * (b[0] - o[0]));
				}
			}
			let clear = player[center].0.iter().map(|p| p[0].hypot(p[1])).fold(1., f32::min);
			for role in [Kind::Fixed, Kind::Bot] {
				let other = face(tile, Some(role)).ok_or("missing opposing face")?;
				assert_eq!(player[..center], other[..center]);
				assert_ne!(player[center].1, other[center].1);
				for (poly, ink) in &other[center + 1..] {
					assert_ne!(*ink, other[center].1);
					assert!(poly.iter().all(|p| p[0].hypot(p[1]) < clear));
				}
			}
		}
		Ok(())
	}
}
