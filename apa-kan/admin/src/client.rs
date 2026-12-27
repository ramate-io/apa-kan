use reqwest::multipart;
use serde_json::Value;

#[derive(Clone)]
pub struct Api {
	pub root: String,
	pub(crate) http: reqwest::Client,
}

pub(crate) async fn response_json(response: reqwest::Response) -> Result<Value, String> {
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
