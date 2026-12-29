//! Display choices only. The generator keeps using the original TileColor values.
use apa_kan_core::game::TileColor;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum RingPalette {
	#[default]
	Mosaic,
	Bright,
	Orchid,
	Fresco,
}

impl RingPalette {
	pub const ALL: [Self; 4] = [Self::Mosaic, Self::Bright, Self::Orchid, Self::Fresco];

	pub fn label(self) -> &'static str {
		match self {
			Self::Mosaic => "Mosaic",
			Self::Bright => "Bright",
			Self::Orchid => "Orchid",
			Self::Fresco => "Fresco",
		}
	}

	pub fn from_label(label: &str) -> Self {
		Self::ALL
			.into_iter()
			.find(|p| p.label().eq_ignore_ascii_case(label))
			.unwrap_or_default()
	}

	// Indexed by TileColor's stable slot. Both owners and the contact between
	// them use exactly the same ink, independently of the piece backing.
	fn swatch(self, color: TileColor) -> (u32, &'static str) {
		let swatches = match self {
			Self::Mosaic => [
				(0x009154, "emerald"),
				(0x1b5fff, "lapis"),
				(0xffc800, "gold"),
				(0xd010d5, "magenta"),
				(0x54d5ff, "sky"),
				(0xff3f16, "vermilion"),
			],
			Self::Bright => [
				(0x76ee12, "green"),
				(0x375cff, "blue"),
				(0xff9b00, "orange"),
				(0xf54cff, "pink"),
				(0x00c6e4, "cyan"),
				(0xe21142, "crimson"),
			],
			Self::Orchid => [
				(0x93f200, "lime"),
				(0x7b38ff, "violet"),
				(0xff79eb, "pink"),
				(0xff950e, "orange"),
				(0x00bdc6, "teal"),
				(0xd30044, "ruby"),
			],
			Self::Fresco => [
				(0x5cdaa3, "mint"),
				(0xaf375d, "berry"),
				(0xf5bf2b, "gold"),
				(0x2577a1, "blue"),
				(0xf46721, "orange"),
				(0xa783f2, "lilac"),
			],
		};
		swatches[color as usize]
	}

	pub fn name(self, color: TileColor) -> &'static str {
		self.swatch(color).1
	}

	pub fn rgb(self, color: TileColor) -> [u8; 3] {
		let [_, r, g, b] = self.swatch(color).0.to_be_bytes();
		[r, g, b]
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn stable_palette_choices_have_six_distinct_swatches() {
		assert_eq!(RingPalette::from_label("unknown"), RingPalette::Mosaic);
		assert_eq!(RingPalette::default().rgb(TileColor::Green), [0, 145, 84]);
		assert_eq!(crate::DARK_BACK, [23, 47, 43]);
		for palette in RingPalette::ALL {
			assert_eq!(RingPalette::from_label(palette.label()), palette);
			for (i, c) in TileColor::ALL.into_iter().enumerate() {
				assert_eq!(i, c as usize);
				for &other in &TileColor::ALL[..i] {
					assert_ne!(palette.rgb(c), palette.rgb(other));
					assert_ne!(palette.name(c), palette.name(other));
				}
			}
		}
	}
}
