//! Adapt the shared contact renderer to the live Bevy meshes.
use super::art;
use crate::visual;
use bevy::prelude::*;
use visual::contact::Surface;
pub(crate) use visual::contact::{draw, Style};

impl visual::contact::Ink for Color {
	fn ring(color: crate::game::TileColor, solo: bool, preview: bool) -> Self {
		if solo {
			return art::pigment(color, true);
		}
		let [r, g, b] = visual::contact::paper_rgb(color, preview);
		Color::srgb_u8(r, g, b)
	}
	fn marker(solo: bool) -> Self {
		if solo {
			Color::srgb_u8(255, 247, 220)
		} else {
			Color::srgb_u8(38, 76, 68)
		}
	}
}
pub(super) struct World<'a, 'w, 's>(
	pub &'a mut Commands<'w, 's>,
	pub &'a mut Assets<Mesh>,
	pub &'a mut Assets<ColorMaterial>,
	/// Fade only unrelated edges while a tile is selected.
	pub f32,
);
impl Surface<Color> for World<'_, '_, '_> {
	fn stroke(&mut self, pts: &[[f64; 2]], width: f32, color: Color, z: f32) {
		super::spawn_stroke(self.0, self.1, self.2, pts, width, color.with_alpha(self.3), z);
	}
	fn triangles(&mut self, tris: &[[[f32; 2]; 3]], color: Color, z: f32) {
		super::spawn_filled_tris(self.0, self.1, self.2, tris, color.with_alpha(self.3), z);
	}
}
