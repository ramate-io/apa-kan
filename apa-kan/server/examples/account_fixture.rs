//! Disposable, loopback-only browser fixture. Never reads the production
//! store, operator, provider or network configuration.
use apa_kan_server::{
	accounts::operator_from_env, api, email, games::DEFAULT_MAX_GAMES, mailer, AppState,
};
use apa_kan_store::{sqlite::SqliteStore, Clock};
use std::{net::SocketAddr, sync::Arc};

struct TestClock;
impl Clock for TestClock {
	fn now_unix(&self) -> i64 {
		std::fs::read_to_string("now")
			.expect("fixture clock")
			.trim()
			.parse()
			.expect("unix seconds")
	}
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	// The harness launches this process in a fresh private temporary directory.
	std::env::remove_var("APAKAN_OPERATOR_SEED");
	for (k, v) in [
		("APAKAN_OPERATOR_SEED_FILE", "fixture.seed"),
		("APAKAN_MAIL_MODE", "file"),
		("APAKAN_MAILBOX", "inbox"),
		("APAKAN_MAIL_DB", "mail.db"),
		("APAKAN_MAIL_SECRET", &"01".repeat(32)),
	] {
		std::env::set_var(k, v);
	}
	let host = AppState::with_ledger(
		Arc::new(SqliteStore::connect_file("store.db").await?),
		Arc::new(TestClock),
		mailer::configured().await?,
		apa_kan_ledger::connect("sqlite:ledger.db").await?,
		"browser-test",
		Some(operator_from_env()?),
		DEFAULT_MAX_GAMES,
	);
	email::start_notifications(host.clone());
	let port = std::env::var("FIXTURE_PORT").unwrap_or_else(|_| "3199".into()).parse::<u16>()?;
	let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
	axum::serve(listener, api::router(host).into_make_service_with_connect_info::<SocketAddr>())
		.await?;
	Ok(())
}
