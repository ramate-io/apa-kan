use apa_kan_account::auth::{AuthChallengePayload, AuthChallengeResponse};
use apa_kan_account::crypto::{generate_keypair, sign_bytes, Seed};
use apa_kan_account::id::AccountId;
use apa_kan_tx::{TxPayload, TxSigner, GENESIS_PREV};
use reqwest::multipart;
use serde_json::Value;

#[derive(Clone)]
pub struct Api {
	pub root: String,
	http: reqwest::Client,
}

async fn response_json(response: reqwest::Response) -> Result<Value, String> {
	let status = response.status();
	if status.is_success() {
		return response.json().await.map_err(|e| e.to_string());
	}
	if status.is_client_error() {
		let message = response.text().await.unwrap_or_default();
		if !message.is_empty() {
			return Err(message.chars().take(240).collect());
		}
	}
	Err(format!("The game server returned {status}."))
}

impl Api {
	pub fn new(root: String) -> Self {
		Self { root, http: reqwest::Client::new() }
	}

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
			None => self.ensure_account(seed).await?,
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
		let challenge = response_json(challenge).await?;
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

	pub async fn get(&self, token: &str, path: &str) -> Result<Value, String> {
		let response = self
			.http
			.get(format!("{}{path}", self.root))
			.header("Authorization", format!("Bearer {token}"))
			.send()
			.await
			.map_err(|e| e.to_string())?;
		response_json(response).await
	}

	pub async fn send_json(
		&self,
		token: &str,
		method: reqwest::Method,
		path: &str,
		body: &Value,
	) -> Result<Value, String> {
		let resp = self
			.http
			.request(method, format!("{}{path}", self.root))
			.header("Authorization", format!("Bearer {token}"))
			.json(body)
			.send()
			.await
			.map_err(|e| e.to_string())?;
		response_json(resp).await
	}

	pub async fn upload_png(&self, token: &str, id: &str, bytes: Vec<u8>) -> Result<Value, String> {
		let part = multipart::Part::bytes(bytes)
			.file_name("character.png")
			.mime_str("image/png")
			.map_err(|e| e.to_string())?;
		let form = multipart::Form::new().part("image", part);
		let response = self
			.http
			.put(format!("{}/v1/admin/characters/{id}/image", self.root))
			.header("Authorization", format!("Bearer {token}"))
			.multipart(form)
			.send()
			.await
			.map_err(|e| e.to_string())?;
		response_json(response).await
	}
}
