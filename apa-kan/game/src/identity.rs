//! This game's signer. Native startup uses the configured file or phrase.
//! On web the account shell resolves storage, unlock and authorization
//! before launching Bevy. One handoff fixes the signer for the lifetime
//! of this client. Switching accounts starts a fresh client.

use std::sync::{Arc, OnceLock, RwLock};

use apa_kan_account::{AccountId, Seed};
use apa_kan_tx::TxSigner;

/// How the key is stored on this device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Protection {
	/// Automatic access (local wrapping key on web, optional file on native).
	Plain,
	/// Wrapped under a passkey (hex credential id).
	Passkey { credential_id: String },
}

struct Inner {
	account: AccountId,
	seed: Option<[u8; 32]>,
	signer: Option<Arc<TxSigner>>,
	protection: Protection,
}

fn parse_seed(hex_seed: &str) -> Option<Seed> {
	let bytes: [u8; 32] = hex::decode(hex_seed.trim()).ok()?.try_into().ok()?;
	Some(Seed::from_bytes(bytes))
}

fn unlocked(seed: Seed, account: Option<AccountId>, protection: Protection) -> Inner {
	let signer = match account {
		Some(a) => TxSigner::for_account(&seed, a),
		None => TxSigner::from_seed(&seed),
	};
	Inner {
		account: signer.account(),
		seed: Some(seed.0),
		signer: Some(Arc::new(signer)),
		protection,
	}
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
	web_sys::window().and_then(|w| w.local_storage().ok().flatten())
}

/// Read a local-storage item (web) — `None` elsewhere.
pub fn local_get(key: &str) -> Option<String> {
	#[cfg(target_arch = "wasm32")]
	{
		storage().and_then(|s| s.get_item(key).ok().flatten())
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		let _ = key;
		None
	}
}

/// Write (`Some`) or remove (`None`) a local-storage item (web only).
pub fn local_set(key: &str, value: Option<&str>) {
	#[cfg(target_arch = "wasm32")]
	if let Some(s) = storage() {
		let _ = match value {
			Some(v) => s.set_item(key, v),
			None => s.remove_item(key),
		};
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		let _ = (key, value);
	}
}

#[cfg(any(target_arch = "wasm32", test))]
fn web_identity(json: &str) -> Option<Inner> {
	#[derive(serde::Deserialize)]
	struct Handoff {
		seed: String,
		account: String,
		vk: String,
		credential_id: Option<String>,
	}
	let data: Handoff = serde_json::from_str(json).ok()?;
	let account = AccountId::from_hex(&data.account).ok()?;
	let protection = match data.credential_id {
		Some(credential_id) => Protection::Passkey { credential_id },
		None => Protection::Plain,
	};
	let inner = unlocked(parse_seed(&data.seed)?, Some(account), protection);
	let vk = inner.signer.as_ref()?.verifying_key();
	(hex::encode(vk.as_slice()) == data.vk).then_some(inner)
}

fn load() -> Inner {
	#[cfg(target_arch = "wasm32")]
	{
		use wasm_bindgen::prelude::*;

		#[wasm_bindgen]
		extern "C" {
			#[wasm_bindgen(catch, js_namespace = globalThis, js_name = __apakanTakeIdentity)]
			fn take_identity() -> Result<JsValue, JsValue>;
		}

		take_identity()
			.ok()
			.and_then(|v| v.as_string())
			.and_then(|s| web_identity(&s))
			.unwrap_or_else(|| Inner {
				// Offline play has no identity. Never manufacture a guest for a missing key.
				account: AccountId::from_bytes([0; 32]),
				seed: None,
				signer: None,
				protection: Protection::Plain,
			})
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		let path = std::env::var_os("APAKAN_KEY_FILE").map(std::path::PathBuf::from);
		let from_phrase = std::env::var("APAKAN_RECOVERY_PHRASE")
			.ok()
			.filter(|p| !p.trim().is_empty())
			.and_then(|p| match apa_kan_account::phrase_to_seed(&p) {
				Ok(s) => Some(s),
				Err(e) => {
					eprintln!("APAKAN_RECOVERY_PHRASE ignored: {e}");
					None
				}
			});
		let seed = from_phrase
			.or_else(|| {
				path.as_ref()
					.and_then(|p| std::fs::read_to_string(p).ok())
					.and_then(|v| parse_seed(&v))
			})
			.unwrap_or_else(Seed::random);
		if let Some(p) = path {
			let _ = std::fs::write(p, hex::encode(seed.0));
		}
		unlocked(seed, None, Protection::Plain)
	}
}

fn state() -> &'static RwLock<Inner> {
	static S: OnceLock<RwLock<Inner>> = OnceLock::new();
	S.get_or_init(|| RwLock::new(load()))
}

fn read<T>(f: impl FnOnce(&Inner) -> T) -> T {
	match state().read() {
		Ok(g) => f(&g),
		Err(p) => f(&p.into_inner()),
	}
}

/// The signer for this device, or `None` while a passkey-protected key is
/// locked.
pub fn signer() -> Option<Arc<TxSigner>> {
	read(|i| i.signer.clone())
}

/// This device's account (known even while locked).
pub fn account() -> AccountId {
	read(|i| i.account)
}

/// Hex of [`account`].
pub fn account_hex() -> String {
	account().to_hex()
}

/// The seed, while unlocked (for the recovery phrase and passkey wrapping).
pub fn seed() -> Option<Seed> {
	read(|i| i.seed.map(Seed::from_bytes))
}

pub fn protection() -> Protection {
	read(|i| i.protection.clone())
}

pub fn is_locked() -> bool {
	read(|i| i.signer.is_none())
}

/// This device's deal salt for `stream` (see `apa_kan_tx::deal_salt`), while
/// unlocked.
pub fn deal_salt(stream: &str) -> Option<[u8; 32]> {
	read(|i| i.seed.map(|s| apa_kan_tx::deal_salt(&s, stream)))
}

/// This device's ephemeral X25519 preview key for `stream` (hex; see
/// `apa_kan_tx::preview`), while unlocked.
pub fn preview_pk(stream: &str) -> Option<String> {
	use apa_kan_tx::preview::{preview_public, preview_secret};
	read(|i| i.seed.map(|s| preview_public(&preview_secret(&s, stream))))
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]

	use super::*;

	#[test]
	fn web_handoff_checks_the_signer_and_preserves_a_linked_account() {
		let seed = Seed::from_bytes([17; 32]);
		let signer = TxSigner::from_seed(&seed);
		let account = AccountId::from_bytes([21; 32]);
		let mut json = serde_json::json!({
			"seed": hex::encode(seed.0), "account": account.to_hex(),
			"vk": signer.verifying_key(),
		});
		let linked = web_identity(&json.to_string()).unwrap().signer.unwrap();
		assert_eq!(linked.account(), account);
		assert_eq!(linked.verifying_key(), signer.verifying_key());
		json["seed"] = hex::encode([19; 32]).into();
		assert!(web_identity(&json.to_string()).is_none());
		assert!(web_identity("").is_none());
	}

	// The global identity is shared by every test in this binary, so these
	// exercise the pure parts only.
	#[test]
	fn unlocked_binds_signer_to_account() {
		let g = unlocked(Seed::from_bytes([42; 32]), None, Protection::Plain);
		assert_eq!(g.signer.as_ref().unwrap().account(), g.account);
		assert_eq!(g.account, TxSigner::from_seed(&Seed::from_bytes([42; 32])).account());
		// A linked key signs for its account, not its own genesis id.
		let other = AccountId::from_bytes([9; 32]);
		let l = unlocked(Seed::from_bytes([43; 32]), Some(other), Protection::Plain);
		assert_eq!(l.account, other);
		assert_eq!(l.signer.unwrap().account(), other);
		assert_eq!(parse_seed(&"07".repeat(32)).unwrap().0, [7; 32]);
		assert!(parse_seed("zz").is_none());
	}
}
