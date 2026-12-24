//! Small WebAssembly entrypoint for the hosted play signing worker. The
//! worker has no Bevy startup, networking, key storage or ambient identity.
fn main() {}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn sign_move(secret: &mut [u8], body: &str, expected: &str) -> Result<String, JsValue> {
	use apa_kan_account::Seed;
	use apa_kan_tx::{game_id_of, PreparedTx, TxPayload, TxSigner};

	let seed = Seed::from_bytes(secret.try_into().map_err(|_| JsValue::NULL)?);
	secret.fill(0);
	let job = PreparedTx::from_body(serde_json::from_str(body).map_err(|_| JsValue::NULL)?)
		.map_err(|_| JsValue::NULL)?;
	if hex::encode(job.id()) != expected
		|| game_id_of(&job.body().stream).is_none()
		|| !matches!(job.body().payload, TxPayload::GameMove { .. })
	{
		return Err(JsValue::NULL);
	}
	let key = TxSigner::for_account(&seed, job.body().signer);
	let signed = key.sign_prepared(job).map_err(|_| JsValue::NULL)?;
	serde_json::to_string(&signed.sig).map_err(|_| JsValue::NULL)
}
