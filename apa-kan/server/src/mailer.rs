//! Delivery adapters and the host's private mail database. Deliberately
//! separate from account views, public streams and the account projection.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::json;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

#[async_trait]
pub trait Mailer: Send + Sync {
	fn private(&self) -> Option<&PrivateMail> {
		None
	}
	async fn notify(&self, reference: &str, event: &str) {
		if let Some(mail) = self.private() {
			if mail.notice(reference, event, &random_id()).await.is_err() {
				tracing::warn!(event, "account notification delivery failed");
			}
		}
	}
}

#[derive(Clone, Default)]
pub struct FakeMailer {}
impl Mailer for FakeMailer {}

pub struct NoopMailer;
impl Mailer for NoopMailer {}

enum Transport {
	File(PathBuf),
	Resend { client: reqwest::Client, from: String, key: String },
}

pub struct PrivateMail {
	pub(crate) db: SqlitePool,
	pub(crate) secret: [u8; 32],
	transport: Transport,
}
impl Mailer for PrivateMail {
	fn private(&self) -> Option<&PrivateMail> {
		Some(self)
	}
}

pub(crate) fn random_id() -> String {
	hex::encode(rand::random::<[u8; 32]>())
}

fn required(key: &str) -> Result<String, String> {
	std::env::var(key)
		.ok()
		.filter(|s| !s.trim().is_empty() && !s.contains(['\r', '\n']))
		.ok_or_else(|| format!("missing or invalid {key}"))
}

pub async fn configured() -> Result<Arc<dyn Mailer>, String> {
	let transport = match std::env::var("APAKAN_MAIL_MODE").as_deref() {
		Err(std::env::VarError::NotPresent) | Ok("disabled") => {
			tracing::info!("recovery email disabled");
			return Ok(Arc::new(NoopMailer));
		}
		Ok("file") => Transport::File(PathBuf::from(required("APAKAN_MAILBOX")?)),
		Ok("resend") => {
			let from = required("APAKAN_MAIL_FROM")?;
			if !crate::email::valid_address(&from) {
				return Err("APAKAN_MAIL_FROM must be a bare address".into());
			}
			let client = reqwest::Client::builder()
				.https_only(true)
				.redirect(reqwest::redirect::Policy::none())
				.timeout(Duration::from_secs(6))
				.build()
				.map_err(|_| "mail transport unavailable")?;
			Transport::Resend { client, from, key: required("APAKAN_RESEND_KEY")? }
		}
		_ => return Err("invalid APAKAN_MAIL_MODE".into()),
	};
	let secret = hex::decode(required("APAKAN_MAIL_SECRET")?)
		.ok()
		.and_then(|v| v.try_into().ok())
		.ok_or("APAKAN_MAIL_SECRET must be 32 random bytes as hex")?;
	let path = required("APAKAN_MAIL_DB")?;
	let mail = PrivateMail::open(Path::new(&path), secret, transport).await?;
	Ok(Arc::new(mail))
}

impl PrivateMail {
	async fn open(path: &Path, secret: [u8; 32], transport: Transport) -> Result<Self, String> {
		if let Transport::File(dir) = &transport {
			std::fs::create_dir_all(dir).map_err(|_| "cannot create test mailbox")?;
		}
		// SQLite otherwise creates a private-address file using the caller's
		// umask. Pre-create it owner-only on Unix before opening the pool.
		#[cfg(unix)]
		{
			use std::os::unix::fs::OpenOptionsExt;
			std::fs::OpenOptions::new()
				.write(true)
				.create(true)
				.truncate(false)
				.mode(0o600)
				.open(path)
				.map_err(|_| "cannot create private mail database")?;
		}
		let db = SqlitePoolOptions::new()
			.max_connections(1)
			.connect_with(SqliteConnectOptions::new().filename(path).create_if_missing(true))
			.await
			.map_err(|_| "cannot open private mail database")?;
		sqlx::raw_sql(include_str!("email.sql"))
			.execute(&db)
			.await
			.map_err(|_| "cannot initialize private mail database")?;
		Ok(Self { db, secret, transport })
	}

	#[cfg(test)]
	pub(crate) async fn test_sink(path: &Path, dir: PathBuf) -> Result<Self, String> {
		Self::open(path, [5; 32], Transport::File(dir)).await
	}

	pub(crate) async fn address(&self, reference: &str) -> Result<String, ()> {
		sqlx::query_scalar("SELECT address FROM contacts WHERE reference=?")
			.bind(reference)
			.fetch_one(&self.db)
			.await
			.map_err(|_| ())
	}

	pub(crate) async fn notice(&self, reference: &str, event: &str, id: &str) -> Result<(), ()> {
		let to = self.address(reference).await?;
		self.deliver(id, &to, event, None).await
	}

	/// Never log provider responses (they can echo the request). Retries
	/// always use the same provider idempotency key and identical message.
	pub(crate) async fn deliver(
		&self,
		id: &str,
		to: &str,
		event: &str,
		code: Option<&str>,
	) -> Result<(), ()> {
		let (client, from, key) = match &self.transport {
			Transport::File(dir) => {
				let file = dir.join(format!("{id}.json"));
				let data = json!({"to":to, "event":event, "code":code});
				return tokio::task::spawn_blocking(move || {
					let mut opts = std::fs::OpenOptions::new();
					opts.write(true).create_new(true);
					#[cfg(unix)]
					{
						use std::os::unix::fs::OpenOptionsExt;
						opts.mode(0o600);
					}
					match opts.open(&file) {
						Ok(mut f) => f
							.write_all(data.to_string().as_bytes())
							.and_then(|_| f.sync_all())
							.map_err(|_| ()),
						Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
						Err(_) => Err(()),
					}
				})
				.await
				.map_err(|_| ())?;
			}
			Transport::Resend { client, from, key } => (client, from, key),
		};
		let event = match event {
			"enroll" => "enable a recovery address",
			"recover" => "start a 72-hour account recovery",
			"approved" => "an active key approved the new device and kept previous keys active",
			"cancelled" => "account recovery cancelled",
			"completed" => "account recovery completed and previous keys revoked",
			other => other,
		};
		let text = match code {
			Some(value) => format!("Your Apa Kan code to {event} is {value}. It expires in ten minutes. Enter it only in the browser where you requested it. Never share this code. If you did not request it, ignore this email."),
			None => format!("Apa Kan account security update: {event}. Open account settings to review authorized keys and pending requests. If this was unexpected, use an active device to reject any pending recovery immediately."),
		};
		let body = json!({"to":[to],"from":from,"subject":"Apa Kan account security","text":text});
		send_resend(client, "https://api.resend.com/emails", key, id, &body).await
	}
}

async fn send_resend(
	client: &reqwest::Client,
	endpoint: &str,
	key: &str,
	id: &str,
	body: &serde_json::Value,
) -> Result<(), ()> {
	for delay in [0, 500, 1500] {
		tokio::time::sleep(Duration::from_millis(delay)).await;
		let response = client
			.post(endpoint)
			.bearer_auth(key)
			.header("Idempotency-Key", id)
			.json(body)
			.send()
			.await;
		if let Ok(response) = response {
			let status = response.status();
			if status.is_success() {
				return Ok(());
			}
			if status.as_u16() != 429 && !status.is_server_error() {
				break;
			}
		}
	}
	Err(())
}

#[cfg(test)]
#[tokio::test]
#[allow(clippy::unwrap_used)]
async fn email_resend_retries_with_one_idempotency_key_on_loopback() {
	use axum::{
		http::{HeaderMap, StatusCode},
		routing::post,
		Json, Router,
	};
	use std::sync::atomic::{AtomicUsize, Ordering};
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	let endpoint = format!("http://{}/emails", listener.local_addr().unwrap());
	let calls = Arc::new(AtomicUsize::new(0));
	let count = calls.clone();
	let route = post(move |headers: HeaderMap, Json(body): Json<serde_json::Value>| async move {
		assert_eq!(headers["Idempotency-Key"], "one-test-message");
		assert_eq!(headers["Authorization"], "Bearer synthetic");
		assert_eq!(body["to"][0], "test@example.invalid");
		if count.fetch_add(1, Ordering::SeqCst) == 0 {
			StatusCode::TOO_MANY_REQUESTS
		} else {
			StatusCode::OK
		}
	});
	let app = Router::new().route("/emails", route);
	let host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
	let client = reqwest::Client::builder().no_proxy().build().unwrap();
	send_resend(
		&client,
		&endpoint,
		"synthetic",
		"one-test-message",
		&json!({"to":["test@example.invalid"]}),
	)
	.await
	.unwrap();
	assert_eq!(calls.load(Ordering::SeqCst), 2);
	host.abort();
}
