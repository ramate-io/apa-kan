//! Exercise a fresh unprivileged signer against an Ododo release.
//! With CHECK_RESTART=1, wait for a service restart and verify account persistence.
#[path = "../src/client.rs"]
#[allow(dead_code)]
mod client;

use apa_kan_account::auth::{AuthChallengePayload, AuthChallengeResponse};
use apa_kan_account::crypto::{generate_keypair, sign_bytes, Seed};
use apa_kan_account::id::AccountId;
use apa_kan_tx::{TxPayload, TxSigner, GENESIS_PREV};
use serde_json::Value;
impl client::Api {
	/// Registers `seed`'s account with a signed `account.register` transaction
	/// on `POST /v1/tx` (a no-op when the account already exists).
	pub async fn ensure_account(&self, seed: &Seed) -> Result<String, String> {
		let signer = TxSigner::from_seed(seed);
		let account_id = signer.account().to_hex();
		let existing = self
			.http
			.get(format!("{}/v1/accounts/{account_id}", self.root))
			.send()
			.await
			.map_err(|e| e.to_string())?;
		if existing.status().is_success() {
			return Ok(account_id);
		}
		if existing.status() != reqwest::StatusCode::NOT_FOUND {
			return Err("could not check disposable account".into());
		}
		let info: Value = self
			.http
			.get(format!("{}/v1/ledger", self.root))
			.send()
			.await
			.map_err(|e| e.to_string())?
			.json()
			.await
			.map_err(|e| e.to_string())?;
		let chain = info["chain"].as_str().ok_or("ledger info has no chain")?;
		let tx = signer
			.sign(
				chain,
				&format!("account/{account_id}"),
				0,
				GENESIS_PREV,
				TxPayload::AccountRegister { label: "admin".into() },
			)
			.map_err(|e| e.to_string())?;
		let resp = self
			.http
			.post(format!("{}/v1/tx", self.root))
			.json(&tx)
			.send()
			.await
			.map_err(|e| e.to_string())?;
		if resp.status() == 409 || resp.status().is_success() {
			return Ok(account_id);
		}
		Err(format!("register account: {}", resp.status()))
	}

	pub async fn sign_in(
		&self,
		seed: &Seed,
		linked: Option<&str>,
	) -> Result<(String, String, AccountId, bool), String> {
		let (sk, vk) = generate_keypair(seed);
		let key_id = AccountId::from_genesis_vk(&vk);
		let account_id = match linked.map(str::trim).filter(|id| !id.is_empty()) {
			Some(id) => AccountId::from_hex(id).map_err(|_| "Invalid public account ID.")?.to_hex(),
			None => key_id.to_hex(),
		};
		let challenge = self
			.http
			.post(format!("{}/v1/auth/challenge", self.root))
			.json(&serde_json::json!({
				"account_id": account_id,
				"vk_hex": hex::encode(&vk.0),
			}))
			.send()
			.await
			.map_err(|e| e.to_string())?;
		let challenge = client::response_json(challenge).await?;
		let payload: AuthChallengePayload =
			serde_json::from_value(challenge["payload"].clone()).map_err(|e| e.to_string())?;
		if payload.account_id.to_hex() != account_id
			|| payload.vk != vk
			|| payload.domain != apa_kan_account::envelope::DOMAIN_AUTH_CHALLENGE
		{
			return Err("The sign-in challenge does not match this account.".into());
		}
		let id = payload.message_id().map_err(|e| e.to_string())?;
		let response = AuthChallengeResponse { payload, signature: sign_bytes(&sk, &id) };
		let session: Value = self
			.http
			.post(format!("{}/v1/auth/session", self.root))
			.json(&response)
			.send()
			.await
			.map_err(|e| e.to_string())?
			.json()
			.await
			.map_err(|e| e.to_string())?;
		let token = session["token"].as_str().ok_or("no token")?.to_string();
		let elevated = session["access"]["elevated"].as_bool().unwrap_or(false);
		Ok((account_id, token, key_id, elevated))
	}
}

use std::time::Duration;

#[tokio::main]
async fn main() {
	let root = match std::env::var("ODODO_ENV").as_deref() {
		Ok("staging") => "https://api.staging.ododo.org",
		Ok("production") => "https://api.ododo.org",
		_ => panic!("Select staging or production"),
	};
	let api = client::Api::new(root.into());
	let seed = Seed::random();
	let created = api.ensure_account(&seed).await.expect("register disposable player");
	let (id, token, _, elevated) = api.sign_in(&seed, None).await.expect("sign in");
	assert_eq!(created, id);
	assert!(!elevated, "a new player was given admin rights");
	let http = reqwest::Client::new();
	let me = || http.get(format!("{root}/v1/auth/me")).bearer_auth(&token);
	assert_eq!(me().send().await.unwrap().status(), 200);
	let denied = http
		.get(format!("{root}/v1/admin/characters"))
		.bearer_auth(&token)
		.send()
		.await
		.unwrap();
	assert_eq!(denied.status(), 403);
	println!("Player signed in. Admin access denied. Public account {id}");
	if std::env::var("CHECK_RESTART").as_deref() == Ok("1") {
		for _ in 0..120 {
			tokio::time::sleep(Duration::from_secs(5)).await;
			if me().send().await.is_ok_and(|response| response.status() == 401) {
				let profile = http.get(format!("{root}/v1/accounts/{id}")).send().await.unwrap();
				assert_eq!(profile.status(), 200);
				let (after, _, _, privileged) =
					api.sign_in(&seed, None).await.expect("sign in again");
				assert_eq!(after, id);
				assert!(!privileged);
				println!(
					"Restart invalidated old session. Profile persisted and login succeeded again."
				);
				return;
			}
		}
		panic!("Session still present after ten minutes");
	}
}
