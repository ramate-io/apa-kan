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

/// Draw in unit-radius local coordinates, with y increasing up. Complex
/// authored tiles keep the regular renderer for their extra ring effects.
pub(crate) fn face(tile: Tile, role: Option<Kind>) -> Option<Vec<Layer>> {
	if tile.ring_strokes() != 1
		|| tile.ring_type_at(0) != RingType::Normal
		|| !tile.emblem.is_none()
	{
		return None;
	}
	let ink = [0.054, 0.167, 0.166];
	let pearl = [1., 0.978, 0.902];
	let brass = [1., 0.80, 0.41];
	let ground = match role {
		Some(Kind::Fixed) => [0.103, 0.123, 0.243],
		Some(Kind::Bot) => [0.309, 0.089, 0.213],
		None => pearl,
	};
	let mut layers = vec![
		(disc(0., 0., 1.), if role.is_some() { brass } else { pearl }),
		(disc(0., 0., 0.92), visual::tile_rgb(tile.primary())),
		(disc(0., 0., 0.74), ground),
	];
	match role {
		Some(Kind::Fixed) => {
			layers.extend([
				(disc(0., 0.23, 0.33), brass),
				(disc(0., 0.23, 0.17), ground),
				(
					vec![
						[-0.42, 0.14],
						[0.42, 0.14],
						[0.42, -0.35],
						[0.32, -0.45],
						[-0.32, -0.45],
						[-0.42, -0.35],
					],
					brass,
				),
				(disc(0., -0.12, 0.106), ground),
				(vec![[0., -0.09], [-0.08, -0.31], [0.08, -0.31]], ground),
			]);
		}
		Some(Kind::Bot) => {
			for y in [0.56, 0.12] {
				layers.push((
					vec![
						[-0.46, y - 0.32],
						[0., y],
						[0.46, y - 0.32],
						[0.46, y - 0.6],
						[0., y - 0.28],
						[-0.46, y - 0.6],
					],
					pearl,
				));
			}
		}
		None => {
			let count = visual::capture_mark_count(tile);
			for i in 0..count {
				let x = (i as f32 - (count - 1) as f32 * 0.5) * 0.42;
				let mark = match tile.capture {
					CaptureMark::Triangle => {
						vec![[x, 0.22], [x - 0.193, -0.145], [x + 0.193, -0.145]]
					}
					_ => disc(x, 0., 0.161),
				};
				layers.push((mark, ink));
			}
		}
	}
	Some(layers)
}
