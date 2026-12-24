//! Browser worker probe for packaging/scripts/test-sign-worker.py. No Bevy,
//! live accounts, browser storage or networked games.
fn main() {}

#[cfg(any(test, target_arch = "wasm32"))]
#[path = "../src/remote/sign.rs"]
mod sign;

#[cfg(any(test, target_arch = "wasm32"))]
mod identity {
	use apa_kan_account::Seed;
	use apa_kan_tx::TxSigner;
	use std::sync::{Arc, OnceLock};

	pub fn signer() -> Option<Arc<TxSigner>> {
		static KEY: OnceLock<Arc<TxSigner>> = OnceLock::new();
		Some(
			KEY.get_or_init(|| Arc::new(TxSigner::from_seed(&Seed::from_bytes([17; 32]))))
				.clone(),
		)
	}

	#[cfg(target_arch = "wasm32")]
	pub fn seed() -> Option<Seed> {
		Some(Seed::from_bytes([17; 32]))
	}
}

#[cfg(target_arch = "wasm32")]
mod wasm {
	use super::{identity, sign};
	use apa_kan_account::Seed;
	use apa_kan_tx::{verify_self_contained, PreparedTx, SignedTx, TxPayload, TxSigner};
	use apa_kan_view::ActionWire;
	use wasm_bindgen::prelude::*;

	#[wasm_bindgen]
	pub struct Probe {
		id: [u8; 32],
		prepared: Option<PreparedTx>,
		pending: Option<sign::Pending>,
		signed: Option<SignedTx>,
	}

	#[wasm_bindgen]
	impl Probe {
		#[wasm_bindgen(constructor)]
		pub fn new(n: u32, wrong_key: bool) -> Result<Probe, String> {
			let key = if wrong_key {
				std::sync::Arc::new(TxSigner::from_seed(&Seed::from_bytes([18; 32])))
			} else {
				identity::signer().ok_or("no test identity")?
			};
			let job = key
				.prepare(
					"test",
					"game/worker",
					3 + u64::from(n),
					&"1a".repeat(32),
					TxPayload::GameMove { action: ActionWire::Pass },
				)
				.map_err(|e| e.to_string())?;
			Ok(Self { id: job.id(), prepared: Some(job), pending: None, signed: None })
		}

		pub fn start(&mut self) -> Result<(), String> {
			self.pending = Some(sign::start(self.prepared.take().ok_or("already started")?)?);
			Ok(())
		}

		pub fn poll(&mut self) -> Result<bool, String> {
			self.signed = self.pending.as_mut().ok_or("no job")?.poll().transpose()?;
			Ok(self.signed.is_some())
		}

		pub fn verify(&self) -> bool {
			self.signed.as_ref().and_then(|tx| verify_self_contained(tx, "test").ok())
				== Some(self.id)
		}
	}
}
