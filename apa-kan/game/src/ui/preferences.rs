//! Local display preference. Nothing here changes a deck, turn or server transaction.
use bevy::prelude::*;
#[derive(Resource)]
pub(crate) struct Preferences {
	pub characters: bool,
}
const KEY: &str = "apakan.characters.v1";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
	web_sys::window()?.local_storage().ok()?
}

#[cfg(not(target_arch = "wasm32"))]
fn path() -> Option<std::path::PathBuf> {
	let dir = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| {
		std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
	})?;
	Some(dir.join("apa-kan").join(KEY))
}
impl Default for Preferences {
	fn default() -> Self {
		#[cfg(target_arch = "wasm32")]
		let value = storage().and_then(|s| s.get_item(KEY).ok().flatten());
		#[cfg(not(target_arch = "wasm32"))]
		let value = path().and_then(|p| std::fs::read_to_string(p).ok());
		Self { characters: value.as_deref() != Some("false") }
	}
}
pub(super) fn save(prefs: Res<Preferences>) {
	if !prefs.is_changed() || prefs.is_added() {
		return;
	}
	let value = prefs.characters.to_string();
	#[cfg(target_arch = "wasm32")]
	if let Some(s) = storage() {
		let _ = s.set_item(KEY, &value);
	}
	#[cfg(not(target_arch = "wasm32"))]
	if let Some(p) = path() {
		if let Some(dir) = p.parent() {
			let _ = std::fs::create_dir_all(dir);
		}
		if let Err(err) = std::fs::write(p, value) {
			warn!("Cannot save display preferences: {err}");
		}
	}
}
