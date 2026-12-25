#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use apa_kan_account::Seed;
use apa_kan_store::{sqlite::SqliteStore, Clock, FakeClock};
use apa_kan_tx::{TxSigner, GENESIS_PREV};
use std::{path::PathBuf, sync::Arc};

struct Fixture {
	dir: PathBuf,
	state: AppState,
	clock: FakeClock,
}

impl Drop for Fixture {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.dir);
	}
}

const ADDRESS: &str = "test+player@example.invalid";

impl Fixture {
	async fn new() -> Fixture {
		let dir = std::env::temp_dir().join(random_id());
		let mail = PrivateMail::test_sink(&dir.join("private.db"), dir.clone()).await.unwrap();
		let clock = FakeClock::new(1700000000);
		let store = SqliteStore::connect_in_memory().await.unwrap();
		let state = AppState::new(Arc::new(store), Arc::new(clock.clone()), Arc::new(mail));
		Fixture { dir, state, clock }
	}

	async fn player(&self) -> TxSigner {
		let who = TxSigner::from_seed(&Seed::random());
		let tx = who
			.sign(
				self.state.accounts.chain(),
				&account_stream(&who.account()),
				0,
				GENESIS_PREV,
				TxPayload::AccountRegister { label: String::new() },
			)
			.unwrap();
		self.state.accounts.submit(tx).await.unwrap();
		who
	}

	async fn intent(&self, who: &TxSigner, operation: &str, challenge: &str) -> SignedTx {
		let account = self.state.accounts.state(&who.account()).await.unwrap().unwrap();
		who.sign(
			self.state.accounts.chain(),
			&account_stream(&who.account()),
			account.next_seq,
			&account.head,
			TxPayload::AccountEmailIntent {
				operation: operation.to_string(),
				challenge: challenge.to_string(),
			},
		)
		.unwrap()
	}

	async fn start(
		&self,
		who: &TxSigner,
		address: &str,
		enroll: bool,
	) -> Result<String, StatusCode> {
		let intent = if enroll { Some(self.intent(who, "request", address).await) } else { None };
		let Json(reply) = start(
			State(self.state.clone()),
			None,
			Json(Start { email: address.to_string(), vk: who.verifying_key().clone(), intent }),
		)
		.await?;
		assert_eq!(reply.as_object().unwrap().len(), 2);
		Ok(reply["id"].as_str().unwrap().to_string())
	}

	async fn read(&self, id: &str) -> String {
		let mail = service(&self.state).unwrap();
		for _ in 0..200 {
			let delivered: bool = mail_db!(mail, |db| query_scalar(
				&mail.sql("SELECT delivered<>0 FROM public.ododo_private_requests WHERE id=$1")
			)
			.bind(id)
			.fetch_one(db)
			.await)
			.unwrap();
			if delivered {
				let data = std::fs::read(self.dir.join(format!("{id}.json"))).unwrap();
				return serde_json::from_slice::<Value>(&data).unwrap()["code"]
					.as_str()
					.unwrap()
					.to_string();
			}
			tokio::time::sleep(Duration::from_millis(10)).await;
		}
		panic!("no mail delivered")
	}

	async fn verify(&self, who: &TxSigner, id: &str, code: &str) -> Reply {
		verify(
			State(self.state.clone()),
			Json(Verify { id: id.into(), code: code.into(), vk: who.verifying_key().clone() }),
		)
		.await
	}

	async fn commit(&self, who: &TxSigner, operation: &str, challenge: &str) -> Reply {
		let intent = self.intent(who, operation, challenge).await;
		commit(State(self.state.clone()), Json(Commit { intent })).await
	}

	async fn enroll(&self, who: &TxSigner, address: &str) {
		let request = self.start(who, address, true).await.unwrap();
		let code = self.read(&request).await;
		let _ = self.verify(who, &request, &code).await.unwrap();
		assert!(self.verify(who, &request, &code).await.is_err());
		assert!(self.commit(who, "recover", &request).await.is_err());
		let result = self.commit(who, "enroll", &request).await.unwrap();
		assert_eq!(result["recovery_opt_in"], true);
		assert!(!result.to_string().contains(address));
		assert!(self.commit(who, "enroll", &request).await.is_err());
	}
}

#[tokio::test]
async fn attempts_resend_expiry_and_restart() {
	let mut f = Fixture::new().await;
	let owner = f.player().await;
	let id = f.start(&owner, ADDRESS, true).await.unwrap();
	let code = f.read(&id).await;
	assert_eq!(code.len(), 8);
	let other = if code == "00000000" { "00000001" } else { "00000000" };
	for _ in 0..5 {
		assert!(f.verify(&owner, &id, other).await.is_err());
	}
	assert!(f.verify(&owner, &id, &code).await.is_err());
	assert_eq!(f.start(&owner, ADDRESS, true).await.unwrap_err(), StatusCode::TOO_MANY_REQUESTS);
	f.clock.advance_secs(RESEND);
	let old = f.start(&owner, ADDRESS, true).await.unwrap();
	let old_code = f.read(&old).await;
	f.clock.advance_secs(RESEND);
	let fresh = f.start(&owner, ADDRESS, true).await.unwrap();
	assert!(f.verify(&owner, &old, &old_code).await.is_err());
	let fresh_code = f.read(&fresh).await;
	f.clock.advance_secs(TTL);
	assert!(f.verify(&owner, &fresh, &fresh_code).await.is_err());
	let new_id = f.start(&owner, ADDRESS, true).await.unwrap();
	let mail = PrivateMail::test_sink(&f.dir.join("private.db"), f.dir.clone()).await.unwrap();
	let code = "00001234";
	let mac = code_mac(&mail, &new_id, code).unwrap().finalize().into_bytes();
	mail_db!(mail, |db| query(
		&mail.sql("UPDATE public.ododo_private_requests SET mac=$1 WHERE id=$2")
	)
	.bind(mac.as_slice())
	.bind(&new_id)
	.execute(db)
	.await
	.map(|_| ()))
	.unwrap();
	f.state.mailer = Arc::new(mail);
	let _ = f.verify(&owner, &new_id, code).await.unwrap();
}

#[tokio::test]
async fn change_removal_and_stale_challenges() {
	let f = Fixture::new().await;
	let owner = f.player().await;
	f.enroll(&owner, ADDRESS).await;
	let pending = TxSigner::for_account(&Seed::random(), owner.account());
	let stale = f.start(&pending, ADDRESS, false).await.unwrap();
	let code = f.read(&stale).await;
	let _ = f.verify(&pending, &stale, &code).await.unwrap();
	f.enroll(&owner, "other@example.invalid").await;
	assert!(f.commit(&pending, "recover", &stale).await.is_err());
	let status = f.commit(&owner, "status", "").await.unwrap();
	assert_eq!(status["masked"], "o•••@example.invalid");
	assert!(status["usable_at_unix"].as_i64().unwrap() > f.clock.now_unix());
	let _ = f.commit(&owner, "remove", "").await.unwrap();
	assert!(f.commit(&owner, "status", "").await.unwrap()["masked"].is_null());
}

#[tokio::test]
async fn multiple_accounts_require_inbox_and_selected_key() {
	let f = Fixture::new().await;
	let a = f.player().await;
	let b = f.player().await;
	f.enroll(&a, ADDRESS).await;
	f.enroll(&b, ADDRESS).await;
	let pending = TxSigner::for_account(&Seed::random(), b.account());
	let id = f.start(&pending, ADDRESS, false).await.unwrap();
	let code = f.read(&id).await;
	assert!(f.verify(&a, &id, &code).await.is_err());
	assert!(f.commit(&pending, "recover", &id).await.is_err());
	let result = f.verify(&pending, &id, &code).await.unwrap();
	assert_eq!(result["accounts"].as_array().unwrap().len(), 2);
	assert!(f.commit(&a, "recover", &id).await.is_err());
	let claim = f.commit(&pending, "recover", &id).await.unwrap();
	assert_eq!(claim["id"], b.account().to_hex());
	assert!(f.commit(&pending, "recover", &id).await.is_err());
	assert!(f.commit(&b, "remove", "").await.is_err());
	f.clock.advance_secs(72 * 3600);
	notifications(&f.state).await.unwrap();
	notifications(&f.state).await.unwrap();
	let delivered = std::fs::read_dir(&f.dir)
		.unwrap()
		.flatten()
		.filter(|e| e.path().extension().is_some_and(|s| s == "json"))
		.filter(|e| std::fs::read_to_string(e.path()).unwrap().contains("eligible"))
		.count();
	assert_eq!(delivered, 1);
}

#[tokio::test]
async fn unavailable_transport_does_not_verify_or_leak_membership() {
	let mut f = Fixture::new().await;
	let owner = f.player().await;
	let dir = f.dir.join("sink");
	let mail = PrivateMail::test_sink(&f.dir.join("private.db"), dir.clone()).await.unwrap();
	f.state.mailer = Arc::new(mail);
	std::fs::remove_dir(dir).unwrap();
	assert_eq!(f.start(&owner, ADDRESS, true).await.unwrap_err(), UNAVAILABLE);
	assert!(f.start(&owner, ADDRESS, false).await.is_ok());
	f.state.mailer = Arc::new(crate::mailer::NoopMailer);
	assert_eq!(f.start(&owner, ADDRESS, false).await.unwrap_err(), UNAVAILABLE);
	assert_eq!(f.commit(&owner, "status", "").await.unwrap()["enabled"], false);
}

/// Called only from the migration runner's fresh disposable database test.
/// Independent pools simulate requests moving between serving revisions.
#[cfg(feature = "postgres")]
pub(crate) async fn postgres_roundtrip(url: &str) {
	let mut primary = Fixture::new().await;
	let open = || PrivateMail::postgres_sink(url, primary.dir.clone());
	primary.state.mailer = Arc::new(open().await.unwrap());
	let mut other = Fixture::new().await;
	other.state = primary.state.clone();
	other.state.mailer = Arc::new(open().await.unwrap());
	let owner = Box::new(primary.player().await);
	let (a, b) =
		tokio::join!(primary.start(&owner, ADDRESS, true), other.start(&owner, ADDRESS, true));
	let id = match (a, b) {
		(Ok(id), Err(StatusCode::TOO_MANY_REQUESTS))
		| (Err(StatusCode::TOO_MANY_REQUESTS), Ok(id)) => id,
		_ => panic!("concurrent enrollment was not serialized"),
	};
	let code = primary.read(&id).await;
	let (a, b) = tokio::join!(primary.verify(&owner, &id, &code), other.verify(&owner, &id, &code));
	assert_ne!(a.is_ok(), b.is_ok());
	let result = other.commit(&owner, "enroll", &id).await.unwrap();
	assert_eq!(result["recovery_opt_in"], true);
	assert!(!result.to_string().contains(ADDRESS));
	primary.state.mailer = Arc::new(open().await.unwrap());
	let status = primary.commit(&owner, "status", "").await.unwrap();
	assert_eq!(status["masked"], "t•••@example.invalid");
	let pending = Box::new(TxSigner::for_account(&Seed::random(), owner.account()));
	let id = other.start(&pending, ADDRESS, false).await.unwrap();
	let code = primary.read(&id).await;
	let _ = primary.verify(&pending, &id, &code).await.unwrap();
	let claim = other.commit(&pending, "recover", &id).await.unwrap();
	assert_eq!(claim["id"], owner.account().to_hex());
	assert!(primary.commit(&pending, "recover", &id).await.is_err());
	primary.clock.advance_secs(72 * 3600);
	primary.state.mailer = Arc::new(open().await.unwrap());
	let (a, b) = tokio::join!(notifications(&primary.state), notifications(&other.state));
	a.unwrap();
	b.unwrap();
	let count = std::fs::read_dir(&primary.dir)
		.unwrap()
		.flatten()
		.filter(|e| e.path().extension().is_some_and(|s| s == "json"))
		.filter(|e| std::fs::read_to_string(e.path()).unwrap().contains("eligible"))
		.count();
	assert_eq!(count, 1);
}
