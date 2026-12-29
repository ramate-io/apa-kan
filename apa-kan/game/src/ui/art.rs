//! Presentation-only ink, medallions and marks. The engine's frozen RGB
//! values also feed character assignment, so the two palettes live here.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;

use super::{camera, handle_click, refresh_view, DynamicView, PlayState, Preferences};
use crate::characters::CharacterId;
use crate::game::{Player, Tile, TileColor};
use crate::visual;

const ATLAS: &[u8] = include_bytes!("../../assets/character-atlas.png");
const COLUMNS: usize = 5;
const CELL: f32 = 160.0;

#[derive(Resource)]
pub(super) struct TileArt {
	atlas: Option<Handle<Image>>,
	pub(super) characters: bool,
	pub(super) rim_style: visual::RimStyle,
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
	app.insert_resource(TileArt { atlas, characters: false, rim_style: default(), solo: false })
		.add_systems(Update, sync_art.after(handle_click).before(refresh_view));
}

fn sync_art(prefs: Res<Preferences>, play: Res<PlayState>, mut art: ResMut<TileArt>) {
	let solo = play.game.rules().solo;
	let characters = prefs.characters && art.atlas.is_some() && !solo;
	if (characters, solo, prefs.rim_style) != (art.characters, art.solo, art.rim_style) {
		art.rim_style = prefs.rim_style;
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
		Self {
			atlas: self.atlas.clone(),
			rim_style: self.rim_style,
			solo: false,
			characters: self.atlas.is_some(),
		}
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
			pigment(color, false)
		} else {
			pigment(color, player == Player::Two)
		}
	}
}

pub(super) fn owner(player: Player) -> Color {
	match player {
		Player::One => Color::WHITE,
		Player::Two => {
			let [r, g, b] = visual::DARK_BACK;
			Color::srgb_u8(r, g, b)
		}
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

/// Minimal faces have an uninterrupted bottom rim. The emblem keeps a
/// separate top slot, including when the center shows capture marks.
pub(super) fn notches(tile: Tile, characters: bool) -> Vec<(f32, f32)> {
	visual::face_notches(tile, characters, visual::CAPTURE_DOWN_BEVY)
}

/// Capture marks keep their true kind and count in either location.
pub(super) fn mark(tile: Tile, pos: Vec2, radius: f32, i: u8, on_rim: bool) -> Vec<[f32; 2]> {
	visual::face_mark(tile, pos.to_array(), radius, i, on_rim, visual::CAPTURE_DOWN_BEVY)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	use crate::characters::CharacterLibrary;
	use crate::game::Emblem;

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
