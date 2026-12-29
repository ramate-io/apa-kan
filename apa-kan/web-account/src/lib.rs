//! Small, Bevy-independent bindings for the player account entry screen.
//! Keep canonicalization, signing, and backup formats in the shared Rust crates.
use apa_kan_account::{AccountId, PasskeyWrappedSeed, Seed};
use apa_kan_tx::{account_stream, TxSigner};
use wasm_bindgen::prelude::*;

type Result<T> = std::result::Result<T, JsError>;

fn bytes(s: &str) -> Result<[u8; 32]> {
	let mut b = [0; 32];
	hex::decode_to_slice(s, &mut b).map_err(|_| JsError::new("Invalid key length or encoding."))?;
	Ok(b)
}

fn key(seed: &str, account: &str) -> Result<TxSigner> {
	Ok(TxSigner::for_account(&Seed::from_bytes(bytes(seed)?), AccountId::from_hex(account)?))
}

#[wasm_bindgen]
pub fn public_key(seed: &str) -> Result<String> {
	let key = TxSigner::from_seed(&Seed::from_bytes(bytes(seed)?));
	Ok(serde_json::json!({"account":key.account().to_hex(),"vk":key.verifying_key()}).to_string())
}

#[wasm_bindgen]
pub fn sign(
	seed: &str,
	account: &str,
	chain: &str,
	seq: u64,
	prev: &str,
	payload: &str,
) -> Result<String> {
	let signer = key(seed, account)?;
	let tx = signer.sign(
		chain,
		&account_stream(&signer.account()),
		seq,
		prev,
		serde_json::from_str(payload)?,
	)?;
	Ok(serde_json::to_string(&tx)?)
}

/// Sign only the server's account challenge for this key. The full signing
/// material stays in the account module, outside the Shop UI.
#[wasm_bindgen]
pub fn challenge(seed: &str, account: &str, issued: &str) -> Result<String> {
	use apa_kan_account::auth::{AuthChallengePayload, AuthChallengeResponse};
	use apa_kan_account::crypto::{generate_keypair, sign_bytes};
	use apa_kan_account::envelope::DOMAIN_AUTH_CHALLENGE;

	let payload: AuthChallengePayload = serde_json::from_str(issued)?;
	let (sk, vk) = generate_keypair(&Seed::from_bytes(bytes(seed)?));
	if payload.account_id != AccountId::from_hex(account)?
		|| payload.vk != vk
		|| payload.domain != DOMAIN_AUTH_CHALLENGE
	{
		return Err(JsError::new("Check the account and signing key."));
	}
	let signature = sign_bytes(&sk, &payload.message_id()?);
	Ok(serde_json::to_string(&AuthChallengeResponse { payload, signature })?)
}

/// Preview a personal deck using exactly the same rules and indexed slots
/// as a signed hosted seat. This is not proof of ownership.
#[wasm_bindgen]
pub fn personal_deck(account: &str, replacements: &str) -> Result<String> {
	let seed = apa_kan_tx::starter_seed(AccountId::from_hex(account)?);
	let slots = serde_json::from_str(replacements)?;
	let [mine, _] = apa_kan_tx::owned_decks(&Default::default(), [seed, seed], &[slots, vec![]])
		.map_err(|reason| JsError::new(&reason))?;
	let tiles = mine
		.iter()
		.map(|tile| {
			let rings = tile
				.ring_colors()
				.iter()
				.enumerate()
				.map(|(i, color)| {
					let kind = tile.ring_type_at(i);
					if kind.is_normal() {
						color.name().to_string()
					} else {
						format!("{} {}", color.name(), kind.name())
					}
				})
				.collect::<Vec<_>>()
				.join(" · ");
			let emblem =
				if tile.emblem.is_none() { "no emblem" } else { tile.emblem.display_name() };
			let suffix = if tile.dots == 1 { "" } else { "s" };
			let mark = format!("{} {}{suffix} · {emblem}", tile.dots, tile.capture.name());
			serde_json::json!({
				"character": tile.character.as_str(),
				"cost": tile.cost(),
				"rings": rings,
				"mark": mark,
			})
		})
		.collect::<Vec<_>>();
	Ok(serde_json::to_string(&tiles)?)
}

#[wasm_bindgen]
pub fn proof(seed: &str, account: &str, chain: &str) -> Result<String> {
	let signer = key(seed, account)?;
	Ok(hex::encode(signer.link_proof(chain, &signer.account()).0))
}

#[wasm_bindgen]
pub fn phrase(seed: &str) -> Result<String> {
	Ok(apa_kan_account::seed_to_phrase(&Seed::from_bytes(bytes(seed)?)))
}

#[wasm_bindgen]
pub fn from_phrase(words: &str) -> Result<String> {
	apa_kan_account::phrase_to_seed(words)
		.map(|s| hex::encode(s.0))
		.map_err(|_| JsError::new("Check all 24 words and their order."))
}

#[wasm_bindgen]
pub fn prf_input() -> Vec<u8> {
	apa_kan_account::prf_input().to_vec()
}

#[wasm_bindgen]
pub fn wrap(seed: &str, account: &str, credential: &str, prf: &str) -> Result<String> {
	let wrapped = apa_kan_account::wrap_seed(
		&Seed::from_bytes(bytes(seed)?),
		&bytes(prf)?,
		&AccountId::from_hex(account)?,
		&hex::decode(credential)?,
		rand::random(),
		rand::random(),
	);
	wrapped.validate()?;
	Ok(serde_json::to_string(&wrapped)?)
}

#[wasm_bindgen]
pub fn unwrap(wrapped: &str, account: &str, prf: &str) -> Result<String> {
	let wrapped: PasskeyWrappedSeed = serde_json::from_str(wrapped)?;
	Ok(hex::encode(wrapped.unwrap_seed(&bytes(prf)?, &AccountId::from_hex(account)?)?.0))
}

#[wasm_bindgen]
pub fn access(account: &str, credential: &str, prf: &str) -> Result<String> {
	Ok(hex::encode(apa_kan_account::access_key(
		&bytes(prf)?,
		&AccountId::from_hex(account)?,
		&hex::decode(credential)?,
	)))
}

#[wasm_bindgen]
pub fn qr(url: &str) -> Result<String> {
	Ok(qrcode::QrCode::new(url)?.render::<qrcode::render::svg::Color>().build())
}

/// Exercise the actual hosted move envelope from the browser without UI
/// automation tied to canvas coordinates. Absent from shipping builds.
#[cfg(feature = "acceptance")]
#[wasm_bindgen]
pub fn game_tx(
	seed: &str,
	account: &str,
	chain: &str,
	stream: &str,
	seq: u64,
	prev: &str,
	action: &str,
) -> Result<String> {
	use apa_kan_tx::{deal_salt, seed_commitment, TxPayload};
	let salt = deal_salt(&bytes(seed)?, stream);
	let payload = match action {
		"create" => TxPayload::GameCreateV3 {
			manual_bench: false,
			seat: 1,
			label: "Test".into(),
			seed_commit: seed_commitment(stream, &salt),
			preview_pk: None,
		},
		"join" => TxPayload::GameJoin { label: "Opponent".into(), preview_pk: None },
		"reveal" => TxPayload::GameReveal { salt: hex::encode(salt) },
		_ => TxPayload::GameMove { action: serde_json::from_str(action)? },
	};
	Ok(serde_json::to_string(&key(seed, account)?.sign(chain, stream, seq, prev, payload)?)?)
}

/// Only the roles stream is valid on the admin review screen.
#[wasm_bindgen]
pub fn sign_access(seed: &str, account: &str, review: &str) -> Result<String> {
	use apa_kan_tx::{TxPayload, ROLES_STREAM};
	let r: serde_json::Value = serde_json::from_str(review)?;
	let payload = serde_json::from_value(r["payload"].clone())?;
	if !matches!(payload, TxPayload::GrantPrivilege { .. } | TxPayload::RevokePrivilege { .. }) {
		return Err(JsError::new("Invalid access review."));
	}
	let tx = key(seed, account)?.sign(
		r["chain"].as_str().ok_or_else(|| JsError::new("Missing chain."))?,
		ROLES_STREAM,
		r["seq"].as_u64().ok_or_else(|| JsError::new("Missing sequence."))?,
		r["head"].as_str().ok_or_else(|| JsError::new("Missing head."))?,
		payload,
	)?;
	Ok(serde_json::to_string(&tx)?)
}
