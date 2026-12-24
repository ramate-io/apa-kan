//! Settings hooks for the native game. Browser recovery runs in
//! web/account/passkey.js, directly from a DOM gesture before the game
//! takes its signer. No browser secret is ever printed by the game.

use crate::identity;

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
		println!("Ododo recovery phrase: {phrase}");
		"Recovery phrase printed to the terminal. Restore with APAKAN_RECOVERY_PHRASE.".into()
	}
}
