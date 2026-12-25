//! Presentation-only ink, medallions and marks. The engine's frozen RGB
//! values also feed character assignment, so the two palettes live here.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;

use super::{camera, handle_click, refresh_view, DynamicView, PlayState, Preferences};
use crate::characters::CharacterId;
use crate::game::{CaptureMark, Player, Tile, TileColor};
use crate::visual;

const ATLAS: &[u8] = include_bytes!("../../assets/character-atlas.png");
const COLUMNS: usize = 5;
const CELL: f32 = 160.0;

#[derive(Resource)]
pub(super) struct TileArt {
	atlas: Option<Handle<Image>>,
	pub(super) characters: bool,
	pub(super) solo: bool,
}

pub(super) fn plugin(app: &mut App) {
	// Decode once, including on WASM where there is no assets directory.
	let atlas = match image::load_from_memory_with_format(ATLAS, image::ImageFormat::Png) {
		Ok(img) => Some(app.world_mut().resource_mut::<Assets<Image>>().add(Image::from_dynamic(
			img,
			true,
			RenderAssetUsages::RENDER_WORLD,
		))),
		Err(err) => {
			warn!("Cannot decode character atlas: {err}");
			None
		}
	};
	app.insert_resource(TileArt { atlas, characters: false, solo: false })
		.add_systems(Update, sync_art.after(handle_click).before(refresh_view));
}

fn sync_art(prefs: Res<Preferences>, play: Res<PlayState>, mut art: ResMut<TileArt>) {
	let solo = play.game.rules().solo;
	let characters = prefs.characters && art.atlas.is_some() && !solo;
	if (characters, solo) != (art.characters, art.solo) {
		art.characters = characters;
		art.solo = solo;
	}
}

// assets/pack-characters.sh omits the first (faceless) manifest entry.
fn portrait_rect(id: CharacterId) -> Option<Rect> {
	let i = id.index()?.checked_sub(1)?;
	let min = Vec2::new((i % COLUMNS) as f32, (i / COLUMNS) as f32) * CELL;
	Some(Rect::from_corners(min, min + Vec2::splat(CELL)))
}

impl TileArt {
	pub(super) fn detail(&self) -> Self {
		Self { atlas: self.atlas.clone(), solo: false, characters: self.atlas.is_some() }
	}

	pub(super) fn portrait(&self, commands: &mut Commands, pos: Vec2, tile: Tile, radius: f32) {
		let (Some(atlas), Some(rect)) = (&self.atlas, portrait_rect(tile.character)) else {
			return;
		};
		let e = commands
			.spawn((
				DynamicView,
				Sprite {
					image: atlas.clone(),
					rect: Some(rect),
					custom_size: Some(Vec2::splat(2.0 * radius)),
					..default()
				},
				Transform::from_translation(pos.extend(visual::Z_TILE + 0.1)),
			))
			.id();
		camera::attach_view(commands, e);
	}

	pub(super) fn ring(&self, player: Player, color: TileColor) -> Color {
		if self.solo {
			super::rgb(visual::tile_rgb(color))
		} else {
			pigment(color, player == Player::Two)
		}
	}
}

pub(super) fn owner(player: Player) -> Color {
	match player {
		Player::One => Color::WHITE,
		Player::Two => Color::srgb_u8(23, 47, 43),
	}
}

pub(super) fn rim(player: Player) -> Color {
	match player {
		Player::One => Color::srgb_u8(22, 47, 43),
		Player::Two => Color::srgb_u8(23, 44, 44),
	}
}

pub(crate) fn pigment(color: TileColor, dark: bool) -> Color {
	let [r, g, b] = pigment_rgb(color, dark);
	Color::srgb_u8(r, g, b)
}

pub(crate) use crate::visual::ring_rgb as pigment_rgb;

#[derive(Clone, Copy)]
pub(super) struct ArcInk {
	pub(super) solo: bool,
	pub(super) one_ended: bool,
}

impl ArcInk {
	pub(super) fn color(self, color: TileColor) -> Color {
		if self.solo {
			return super::rgb(visual::tile_rgb(color));
		}
		// A bright ring has a dark separator. A line on bare paper
		// needs a deeper shade of the same hue to stay legible.
		let [r, g, b] = match color {
			TileColor::Green => [57, 107, 0],
			TileColor::Blue => [34, 60, 193],
			TileColor::Orange => [178, 71, 0],
			TileColor::LavenderPink => [161, 11, 138],
			TileColor::Teal => [0, 109, 122],
			TileColor::Maroon => [120, 14, 43],
		};
		let ink = Srgba::rgb_u8(r, g, b);
		// Keep the depth pass opaque. Lighten open-ended paths toward the
		// paper without making overlapping strokes show through one another.
		if self.one_ended {
			ink.mix(&Srgba::rgb_u8(250, 248, 239), 0.20).into()
		} else {
			ink.into()
		}
	}
}

/// Minimal faces have an uninterrupted bottom rim. The emblem keeps a
/// separate top slot, including when the center shows capture marks.
pub(super) fn notches(tile: Tile, characters: bool) -> Vec<(f32, f32)> {
	use std::f32::consts::FRAC_PI_2;
	let mut result = Vec::with_capacity(2);
	if characters {
		let count = visual::capture_mark_count(tile);
		let width = 32.0 + 25.0 * f32::from(count - 1);
		result.push((-FRAC_PI_2, width.to_radians()));
	}
	if !tile.emblem.is_none() {
		result.push((FRAC_PI_2, 44_f32.to_radians()));
	}
	result
}

/// Capture marks keep their true kind and count in either location.
pub(super) fn mark(tile: Tile, pos: Vec2, radius: f32, i: u8, on_rim: bool) -> Vec<[f32; 2]> {
	let triangle = tile.capture == CaptureMark::Triangle;
	let offset = f32::from(i) - f32::from(visual::capture_mark_count(tile) - 1) * 0.5;
	let unit = radius / 35.0 * if !on_rim && tile.ring_strokes() == 3 { 0.90 } else { 1.0 };
	let (center, right, up) = if on_rim {
		let angle = (25.0 * offset).to_radians();
		let up = Vec2::new(-angle.sin(), angle.cos());
		(pos - up * (29.0 * unit), Vec2::new(up.y, -up.x), up)
	} else {
		let spacing = if triangle { 13.3 } else { 12.3 };
		(pos + Vec2::X * (offset * spacing * unit), Vec2::X, Vec2::Y)
	};
	if triangle {
		let half = unit * if on_rim { 4.9 } else { 5.6 };
		let base = center - up * (half * 0.78);
		return vec![
			(center + up * (half * 1.1)).to_array(),
			(base - right * half).to_array(),
			(base + right * half).to_array(),
		];
	}
	let r = unit * if on_rim { 4.0 } else { 4.75 };
	(0..visual::TILE_MARK_DOT_SAMPLES)
		.map(|j| {
			let angle = std::f32::consts::TAU * j as f32 / visual::TILE_MARK_DOT_SAMPLES as f32;
			(center + Vec2::from_angle(angle) * r).to_array()
		})
		.collect()
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	use crate::characters::CharacterLibrary;
	use crate::game::Emblem;

	#[test]
	fn all_fifteen_color_pairs_keep_distinct_rings_on_both_backings() {
		for owner in [Player::One, Player::Two] {
			let dark = owner == Player::Two;
			let draw = visual::TileRingDraw::medallion(91., dark);
			let mut pairs = 0;
			for (i, a) in TileColor::ALL.into_iter().enumerate() {
				for &b in &TileColor::ALL[i + 1..] {
					let tile = Tile::with_rings(3, owner, &[a, b], 2, 2);
					let face = crate::render::menu_face(tile, None, true);
					let on_right = |d: f32| {
						let pixel = face.get_pixel(96 + d.round() as u32, 96).0;
						[pixel[0], pixel[1], pixel[2]]
					};
					let r = draw.ring_radius(91., 0);
					assert_eq!(on_right(r), pigment_rgb(a, dark));
					assert_eq!(on_right(r - draw.gap), pigment_rgb(b, dark));
					assert_ne!(on_right(r), on_right(r - draw.gap));
					assert_eq!(on_right(r - draw.gap * 0.5), visual::SEPARATOR);
					pairs += 1;
				}
			}
			assert_eq!(pairs, 15);
		}
	}

	#[test]
	fn atlas_has_a_frame_for_each_painted_id() {
		let catalog = CharacterLibrary::load().unwrap();
		let img = image::load_from_memory(ATLAS).unwrap();
		assert_eq!(img.width(), COLUMNS as u32 * CELL as u32);
		assert_eq!(img.height(), (catalog.len() - 1).div_ceil(COLUMNS) as u32 * CELL as u32);
		for ch in catalog.all() {
			let frame = portrait_rect(catalog.id_of(&ch.id).unwrap());
			assert_eq!(ch.has_art(), frame.is_some());
			if let Some(rect) = frame {
				assert!(rect.max.y <= img.height() as f32);
			}
		}
	}

	#[test]
	fn minimal_mode_only_opens_the_emblem_slot() {
		let tile = Tile::with_rings(1, Player::One, &[TileColor::Blue], 1, 3);
		assert!(notches(tile, false).is_empty());
		assert_eq!(notches(tile, true).len(), 1);
		let moon = tile.with_emblem(Emblem::CrescentMoon);
		assert_eq!(notches(moon, false).len(), 1);
		assert_eq!(notches(moon, true).len(), 2);
		for i in 0..3 {
			for rim in [true, false] {
				for p in mark(moon, Vec2::ZERO, 35.0, i, rim) {
					assert!(Vec2::from_array(p).length() < if rim { 35.0 } else { 20.0 });
				}
			}
		}
	}
}
