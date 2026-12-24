//! A signing job can only return a result to the session that started it.
//! Dropping Pending discards late completions, including after a game change.
use std::sync::{
	mpsc::{sync_channel, Receiver, TryRecvError},
	Arc, Mutex, Weak,
};

use apa_kan_tx::{PreparedTx, SignedTx, TxPayload, TxSigner};

use crate::identity;

type Completion = Result<SignedTx, String>;

pub(super) struct Pending {
	key: Weak<TxSigner>,
	result: Mutex<Receiver<Completion>>,
}

impl Pending {
	pub(super) fn poll(&mut self) -> Option<Completion> {
		if !identity::signer().is_some_and(|key| self.key.ptr_eq(&Arc::downgrade(&key))) {
			return Some(Err("Signing key changed or locked".into()));
		}
		match self.result.get_mut().ok()?.try_recv() {
			Ok(result) => Some(result),
			Err(TryRecvError::Empty) => None,
			Err(TryRecvError::Disconnected) => Some(Err("Signing worker stopped".into())),
		}
	}
}

pub(super) fn start(job: PreparedTx) -> Result<Pending, String> {
	let signer = identity::signer().ok_or("Signing key locked")?;
	let body = job.body();
	if signer.account() != body.signer
		|| signer.verifying_key() != &body.signer_vk
		|| !matches!(body.payload, TxPayload::GameMove { .. })
		|| apa_kan_tx::game_id_of(&body.stream).is_none()
	{
		return Err("Move does not match the signing account or game".into());
	}
	let (done, result) = sync_channel(1);
	let pending = Pending { key: Arc::downgrade(&signer), result: Mutex::new(result) };
	#[cfg(not(target_arch = "wasm32"))]
	std::thread::Builder::new()
		.name("apa-kan-sign".into())
		.spawn(move || {
			let _ = done.send(signer.sign_prepared(job).map_err(|e| e.to_string()));
		})
		.map_err(|e| e.to_string())?;

	#[cfg(target_arch = "wasm32")]
	{
		use wasm_bindgen::prelude::*;
		use wasm_bindgen_futures::{spawn_local, JsFuture};

		#[wasm_bindgen(module = "/web/sign.js")]
		extern "C" {
			#[wasm_bindgen(js_name = signMove, catch)]
			fn sign_move(seed: &[u8], body: &str, id: &str) -> Result<js_sys::Promise, JsValue>;
		}
		let seed = identity::seed().ok_or("Signing key locked")?;
		let serialized = serde_json::to_string(body).map_err(|e| e.to_string())?;
		let promise = sign_move(&seed.0, &serialized, &hex::encode(job.id()))
			.map_err(|_| "Cannot start signing worker")?;
		spawn_local(async move {
			let result = JsFuture::from(promise)
				.await
				.ok()
				.and_then(|v| v.as_string())
				.and_then(|v| serde_json::from_str(&v).ok())
				.map(|sig| SignedTx { body: job.body().clone(), sig })
				.ok_or_else(|| "Move signing failed".to_string());
			let _ = done.send(result);
		});
	}

	Ok(pending)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;
	use apa_kan_account::Seed;
	use apa_kan_view::ActionWire;
	use std::time::{Duration, Instant};

	#[test]
	fn pending_returns_the_prepared_id_and_rejects_identity_changes() {
		let signer = identity::signer().unwrap();
		let job = signer
			.prepare(
				"test",
				"game/worker",
				3,
				&"1a".repeat(32),
				TxPayload::GameMove { action: ActionWire::Pass },
			)
			.unwrap();
		let mut pending = start(job.clone()).unwrap();
		let limit = Instant::now() + Duration::from_secs(5);
		let signed = loop {
			if let Some(result) = pending.poll() {
				break result.unwrap();
			}
			assert!(Instant::now() < limit);
			std::thread::sleep(Duration::from_millis(1));
		};
		assert_eq!(&signed.body, job.body());
		assert_eq!(apa_kan_tx::verify_self_contained(&signed, "test").unwrap(), job.id());
		// Simulate a previous account without mutating the shared device identity.
		let wrong = Arc::new(TxSigner::from_seed(&Seed::random()));
		pending.key = Arc::downgrade(&wrong);
		assert_eq!(pending.poll(), Some(Err("Signing key changed or locked".into())));
	}
}
