//! Non-secret local preferences, with a session fallback for denied storage.
use std::collections::BTreeMap;

#[cfg(not(target_arch = "wasm32"))]
fn storage_path(key: &str) -> Option<std::path::PathBuf> {
	let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| {
		std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share"))
	})?;
	Some(base.join("apa-kan").join(format!("{key}.json")))
}

// Only failed writes use session memory. A denied browser may still allow
// reading a stale preference, so prefer these newer results on the same key.
pub(super) static FALLBACK: std::sync::Mutex<BTreeMap<String, String>> =
	std::sync::Mutex::new(BTreeMap::new());

pub(super) fn read(key: &str) -> Option<String> {
	if let Some(raw) = FALLBACK.lock().ok().and_then(|cache| cache.get(key).cloned()) {
		return Some(raw);
	}
	#[cfg(target_arch = "wasm32")]
	let raw = crate::identity::local_get(key);
	#[cfg(not(target_arch = "wasm32"))]
	let raw = storage_path(key).and_then(|path| std::fs::read_to_string(path).ok());
	raw
}

pub(super) fn write(key: &str, raw: &str) -> bool {
	#[cfg(target_arch = "wasm32")]
	let saved = {
		crate::identity::local_set(key, Some(raw));
		crate::identity::local_get(key).as_deref() == Some(raw)
	};
	#[cfg(not(target_arch = "wasm32"))]
	let saved = !cfg!(test)
		&& storage_path(key).is_some_and(|path| {
			path.parent().is_some_and(|dir| {
				std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, raw)).is_ok()
			})
		});
	if let Ok(mut cache) = FALLBACK.lock() {
		if saved {
			cache.remove(key);
		} else {
			cache.insert(key.to_string(), raw.to_string());
		}
	}
	saved
}

pub(super) fn remove(key: &str) {
	if let Ok(mut cache) = FALLBACK.lock() {
		cache.remove(key);
	}
	#[cfg(target_arch = "wasm32")]
	crate::identity::local_set(key, None);
	#[cfg(all(not(test), not(target_arch = "wasm32")))]
	if let Some(path) = storage_path(key) {
		let _ = std::fs::remove_file(path);
	}
}

pub(super) fn guest() -> bool {
	cfg!(not(target_arch = "wasm32"))
		&& std::env::var_os("APAKAN_KEY_FILE").is_none()
		&& std::env::var_os("APAKAN_RECOVERY_PHRASE").is_none()
}
