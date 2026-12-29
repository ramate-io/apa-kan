//! Local display preferences. Nothing here changes a deck, turn or server transaction.
use crate::visual::{RimStyle, RingPalette};
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Preferences {
	pub characters: bool,
	pub rim_style: RimStyle,
	pub palette: RingPalette,
}
const CHARACTERS: &str = "apakan.characters.v1";
const PALETTE: &str = "ododo.palette.v1";
const RIMS: &str = "apakan.rims.v1";

#[cfg(not(target_arch = "wasm32"))]
fn path(key: &str) -> Option<std::path::PathBuf> {
	let dir = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| {
		std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
	})?;
	Some(dir.join("apa-kan").join(key))
}

pub(super) fn read(key: &str) -> Option<String> {
	#[cfg(target_arch = "wasm32")]
	return crate::identity::local_get(key);
	#[cfg(not(target_arch = "wasm32"))]
	std::fs::read_to_string(path(key)?).ok()
}

pub(super) fn write(key: &str, value: &str) {
	#[cfg(target_arch = "wasm32")]
	crate::identity::local_set(key, Some(value));
	#[cfg(not(target_arch = "wasm32"))]
	if let Some(p) = path(key) {
		if let Some(dir) = p.parent() {
			let _ = std::fs::create_dir_all(dir);
		}
		if let Err(err) = std::fs::write(p, value) {
			warn!("Cannot save display preferences: {err}");
		}
	}
}

impl Preferences {
	fn from_storage(characters: Option<&str>, rims: Option<&str>, palette: Option<&str>) -> Self {
		Self {
			palette: RingPalette::from_label(palette.unwrap_or_default()),
			characters: characters != Some("false"),
			rim_style: if rims == Some("split") { RimStyle::Split } else { RimStyle::Nested },
		}
	}

	pub(super) fn rim_name(&self) -> &'static str {
		match self.rim_style {
			RimStyle::Nested => "nested",
			RimStyle::Split => "split",
		}
	}
}

impl Default for Preferences {
	fn default() -> Self {
		Self::from_storage(
			read(CHARACTERS).as_deref(),
			read(RIMS).as_deref(),
			read(PALETTE).as_deref(),
		)
	}
}

pub(super) fn save(prefs: Res<Preferences>) {
	if !prefs.is_changed() || prefs.is_added() {
		return;
	}
	write(CHARACTERS, if prefs.characters { "true" } else { "false" });
	write(RIMS, prefs.rim_name());
	write(PALETTE, prefs.palette.label());
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn old_character_setting_and_unknown_rims_preserve_nested_bands() {
		for rims in [None, Some("future")] {
			let prefs = Preferences::from_storage(Some("false"), rims, None);
			assert_eq!(prefs.palette, RingPalette::Mosaic);
			assert!(!prefs.characters);
			assert_eq!(prefs.rim_style, RimStyle::Nested);
		}
	}

	#[test]
	fn rim_choice_round_trips_independently_of_character_display() {
		for rim_style in [RimStyle::Nested, RimStyle::Split] {
			for characters in [true, false] {
				for palette in RingPalette::ALL {
					let prefs = Preferences { characters, rim_style, palette };
					let read = Preferences::from_storage(
						Some(&characters.to_string()),
						Some(prefs.rim_name()),
						Some(prefs.palette.label()),
					);
					assert_eq!(read.characters, characters);
					assert_eq!(read.rim_style, rim_style);
					assert_eq!(read.palette, palette);
				}
			}
		}
	}
}
