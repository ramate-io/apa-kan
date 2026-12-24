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

/// The pond and fan have more than a board unit between neighboring
/// nodes. Use that space to keep three rings readable at fit zoom.
pub(crate) fn size_tiles(layout: &mut ViewLayout, game: &Game) {
	if game.rules().solo && matches!(game.board().name(), "Lily Delta" | "Peacock Court") {
		layout.tile_radius = layout.scale * 0.345;
	}
}

/// Draw the same rings and centered stride marks on all standard pieces.
/// The backing shows allegiance. Special rings retain their regular renderer.
pub(crate) fn face(tile: Tile, role: Option<Kind>) -> Option<Vec<Layer>> {
	let n = tile.ring_strokes();
	if !tile.emblem.is_none() || (0..n).any(|k| tile.stroke_type(k) != RingType::Normal) {
		return None;
	}
	let pearl = [1., 0.978, 0.902];
	let (back, ink) = match role {
		Some(Kind::Fixed) => ([0.065, 0.105, 0.15], pearl),
		Some(Kind::Bot) => ([0.66, 0.08, 0.25], pearl),
		None => (pearl, [0.054, 0.167, 0.166]),
	};
	// Keep a narrow paper separation even between repeated colors.
	let (width, gap) = match n {
		1 => (0.18, 0.),
		2 => (0.148, 0.078),
		_ => (0.115, 0.057),
	};
	let mut layers = vec![(disc(0., 0., 1.), pearl)];
	for (i, &color) in tile.ring_colors().iter().enumerate() {
		let radius = 0.928 - i as f32 * (width + gap);
		layers.push((disc(0., 0., radius), visual::tile_rgb(color)));
		layers.push((
			disc(0., 0., radius - width),
			if i + 1 == usize::from(n) { back } else { pearl },
		));
	}
	let count = visual::capture_mark_count(tile);
	// Only the longest stride needs narrower marks on a crowded face.
	let scale = match (n, count) {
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
}
