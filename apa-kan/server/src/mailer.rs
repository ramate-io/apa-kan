//! Delivery adapters and the host's private mail database. Deliberately
//! separate from account views, public streams and the account projection.
use std::borrow::Cow;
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

pub(crate) enum MailDb {
	Local(SqlitePool),
	#[cfg(feature = "postgres")]
	Postgres(sqlx::PgPool),
}

// Share the statements and transaction boundaries across both drivers. The
// concrete result rows remain checked by SQLx without enabling a third driver.
macro_rules! mail_db {
	($mail:expr, |$db:ident| $body:expr) => {
		match &$mail.db {
			$crate::mailer::MailDb::Local($db) => $body,
			#[cfg(feature = "postgres")]
			$crate::mailer::MailDb::Postgres($db) => $body,
		}
	};
}
pub(crate) use mail_db;

pub struct PrivateMail {
	pub(crate) db: MailDb,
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

fn credential(hosted: bool, key: &str, file: &str) -> Result<String, String> {
	if !hosted {
		return required(key);
	}
	std::fs::read_to_string(format!("/var/run/ododo/{file}/value"))
		.ok()
		.filter(|s| !s.trim().is_empty() && s.trim() == s && !s.contains(['\r', '\n']))
		.ok_or_else(|| format!("missing or invalid {file} mount"))
}

pub async fn configured() -> Result<Arc<dyn Mailer>, String> {
	let hosted = std::env::var_os("K_SERVICE").is_some();
	// Older revisions must still start when the new mounts are provisioned before cutover.
	let mode = if hosted { "ODODO_HOSTED_MAIL" } else { "APAKAN_MAIL_MODE" };
	let transport = match std::env::var(mode).as_deref() {
		Err(std::env::VarError::NotPresent) | Ok("disabled") => {
			tracing::info!("recovery email disabled");
			return Ok(Arc::new(NoopMailer));
		}
		Ok("file") if !hosted => Transport::File(PathBuf::from(required("APAKAN_MAILBOX")?)),
		Ok("resend") => {
			let from = required("APAKAN_MAIL_FROM")?;
			if !crate::email::valid_address(&from)
				|| from.to_ascii_lowercase().ends_with("@resend.dev")
			{
				return Err("APAKAN_MAIL_FROM must be a bare address on a verified domain".into());
			}
			let client = reqwest::Client::builder()
				.https_only(true)
				.redirect(reqwest::redirect::Policy::none())
				.timeout(Duration::from_secs(6))
				.build()
				.map_err(|_| "mail transport unavailable")?;
			Transport::Resend {
				client,
				from,
				key: credential(hosted, "APAKAN_RESEND_KEY", "resend-key")?,
			}
		}
		_ => return Err("invalid recovery mail mode".into()),
	};
	let secret = hex::decode(credential(hosted, "APAKAN_MAIL_SECRET", "mail-secret")?)
		.ok()
		.and_then(|v| v.try_into().ok())
		.ok_or("APAKAN_MAIL_SECRET must be 32 random bytes as hex")?;
	if matches!(transport, Transport::Resend { .. }) {
		let url = std::env::var("APA_KAN_DATABASE_URL").unwrap_or_default();
		if url.starts_with("postgres://") || url.starts_with("postgresql://") {
			#[cfg(feature = "postgres")]
			return Ok(Arc::new(PrivateMail::postgres(&url, secret, transport).await?));
			#[cfg(not(feature = "postgres"))]
			return Err("PostgreSQL mail unavailable".into());
		}
	}
	if hosted {
		return Err("Hosted recovery requires PostgreSQL and Resend".into());
	}
	let path = required("APAKAN_MAIL_DB")?;
	let mail = PrivateMail::open(Path::new(&path), secret, transport).await?;
	Ok(Arc::new(mail))
}

impl PrivateMail {
	// Keep existing local SQLite files readable without rewriting them.
	pub(crate) fn sql(&self, statement: &'static str) -> Cow<'static, str> {
		match &self.db {
			MailDb::Local(_) => Cow::Owned(statement.replace("public.ododo_private_", "")),
			#[cfg(feature = "postgres")]
			MailDb::Postgres(_) => Cow::Borrowed(statement),
		}
	}

	pub(crate) fn shared(&self) -> bool {
		!matches!(&self.db, MailDb::Local(_))
	}

	#[cfg(feature = "postgres")]
	async fn postgres(url: &str, secret: [u8; 32], transport: Transport) -> Result<Self, String> {
		let db = sqlx::postgres::PgPoolOptions::new()
			.max_connections(2)
			.acquire_timeout(Duration::from_secs(5))
			.connect(url)
			.await
			.map_err(|_| "cannot open private mail storage")?;
		// The migration job owns DDL. Never bootstrap tables from a serving instance.
		sqlx::query("SELECT id FROM public.ododo_private_requests LIMIT 0")
			.execute(&db)
			.await
			.map_err(|_| "private mail migration missing")?;
		Ok(Self { db: MailDb::Postgres(db), secret, transport })
	}

	#[cfg(all(test, feature = "postgres"))]
	pub(crate) async fn postgres_sink(url: &str, dir: PathBuf) -> Result<Self, String> {
		std::fs::create_dir_all(&dir).map_err(|_| "cannot create test mailbox")?;
		Self::postgres(url, [5; 32], Transport::File(dir)).await
	}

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
		Ok(Self { db: MailDb::Local(db), secret, transport })
	}

	#[cfg(test)]
	pub(crate) async fn test_sink(path: &Path, dir: PathBuf) -> Result<Self, String> {
		Self::open(path, [5; 32], Transport::File(dir)).await
	}

	pub(crate) async fn address(&self, reference: &str) -> Result<String, ()> {
		mail_db!(self, |db| sqlx::query_scalar(
			&self.sql("SELECT address FROM public.ododo_private_contacts WHERE reference=$1")
		)
		.bind(reference)
		.fetch_one(db)
		.await
		.map_err(|_| ()))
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
			Some(value) => format!("Your Ododo code to {event} is {value}. It expires in ten minutes. Enter it only in the browser where you requested it. Never share this code. If you did not request it, ignore this email."),
			None => format!("Ododo account security update: {event}. Open account settings to review authorized keys and pending requests. If this was unexpected, use an active device to reject any pending recovery immediately."),
		};
		let body = json!({"to":[to],"from":from,"subject":"Ododo account security","text":text});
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
