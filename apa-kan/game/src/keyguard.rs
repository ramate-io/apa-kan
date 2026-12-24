//! Settings hooks for the native game. Browser recovery runs in
//! web/account/passkey.js, directly from a DOM gesture before the game
//! takes its signer. No browser secret is ever printed by the game.

use crate::host::HostConfig;
use crate::identity;

pub const FIRST_GAME_PROMPT: &str = "Manage backups in Account settings.";

// Web setup offers backup explicitly. It must not prompt after a match.
pub fn should_prompt() -> bool {
	false
}

pub fn mark_prompted() {}

pub fn drain_notices() -> Vec<String> {
	Vec::new()
}

pub fn revision() -> u64 {
	0
}

pub fn passkey_supported() -> bool {
	false
}

pub fn status_line() -> String {
	if identity::is_locked() {
		return "Playing offline. Open Account settings for online access.".into();
	}
	let account = identity::account_hex();
	format!("Account {}… · ML-DSA-65", &account[..12])
}

pub fn show_phrase() -> String {
	#[cfg(target_arch = "wasm32")]
	{
		"Open Account settings to manage recovery.".into()
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		let Some(seed) = identity::seed() else {
			return "Unlock the account first.".into();
		};
		let phrase = apa_kan_account::seed_to_phrase(&seed);
		println!("Apa Kan recovery phrase: {phrase}");
		"Recovery phrase printed to the terminal. Restore with APAKAN_RECOVERY_PHRASE.".into()
	}
}

pub fn restore_from_phrase(_: &HostConfig) -> String {
	"Set APAKAN_RECOVERY_PHRASE and restart to restore on desktop.".into()
}

pub fn protect(_: &HostConfig) -> String {
	"Open Account settings in the web app to use a passkey.".into()
}

pub fn unlock(host: &HostConfig) -> String {
	protect(host)
}

pub fn restore_with_passkey(host: &HostConfig) -> String {
	protect(host)
}
