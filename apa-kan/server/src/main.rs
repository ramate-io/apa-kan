use std::net::SocketAddr;
use std::sync::Arc;

use apa_kan_server::accounts::operator_from_env;
use apa_kan_server::admin;
use apa_kan_server::api;
use apa_kan_server::games::{chain_id_from_env, ledger_url_from_env, DEFAULT_MAX_GAMES};
use apa_kan_server::state::AppState;
use apa_kan_server::{email, mailer};
use apa_kan_store::sqlite::SqliteStore;
use apa_kan_store::{Store, SystemClock};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();

	let database_url = std::env::var("APA_KAN_DATABASE_URL").unwrap_or_else(|_| {
		format!("sqlite:{}", std::env::temp_dir().join("apa-kan-server.db").display())
	});
	#[cfg(feature = "postgres")]
	let managed = std::env::var("K_SERVICE").as_deref() == Ok("ododo-server")
		|| std::env::var("ODODO_MANAGED_SCHEMA").as_deref() == Ok("1");
	#[cfg(feature = "postgres")]
	if managed {
		if ledger_url_from_env() != database_url {
			return Err("managed ledger and platform must share one database".into());
		}
		apa_kan_server::migrations::check(&database_url).await?;
	}
	let store: Arc<dyn Store> =
		if database_url.starts_with("postgres://") || database_url.starts_with("postgresql://") {
			#[cfg(feature = "postgres")]
			{
				use apa_kan_store::postgres::PostgresStore;
				if managed {
					Arc::new(PostgresStore::connect_existing(&database_url).await?)
				} else {
					Arc::new(PostgresStore::connect(&database_url).await?)
				}
			}
			#[cfg(not(feature = "postgres"))]
			{
				return Err("postgres feature disabled".into());
			}
		} else {
			let path = database_url.strip_prefix("sqlite:").unwrap_or(&database_url);
			Arc::new(SqliteStore::connect_file(path).await?)
		};
	#[cfg(feature = "postgres")]
	let ledger: Arc<dyn apa_kan_ledger::LedgerStore> = if managed {
		Arc::new(apa_kan_ledger::postgres::PostgresLedger::connect_existing(&database_url).await?)
	} else {
		apa_kan_ledger::connect(&ledger_url_from_env()).await?
	};
	#[cfg(not(feature = "postgres"))]
	let ledger = apa_kan_ledger::connect(&ledger_url_from_env()).await?;
	let chain = chain_id_from_env();
	tracing::info!(backend = ledger.backend(), %chain, "ledger ready");
	let operator = operator_from_env()?;
	tracing::info!(operator = %operator.account().to_hex(), "operator account");
	let mut state = AppState::with_ledger(
		store,
		Arc::new(SystemClock),
		mailer::configured().await?,
		ledger,
		&chain,
		Some(operator),
		DEFAULT_MAX_GAMES,
	);
	admin::seed_if_needed(&state).await?;

	if let Some(config) = apa_kan_server::shop_config::Config::load().await {
		state.shop = Arc::new(apa_kan_server::payments::Payments::from_config(config).await);
		Arc::get_mut(&mut state.games)
			.expect("game host not shared")
			.set_shop_scope(state.shop.scope().to_owned(), state.store.clone());
		let worker = state.clone();
		tokio::spawn(async move {
			loop {
				apa_kan_server::payments::reconcile(&worker).await;
				tokio::time::sleep(std::time::Duration::from_secs(300)).await;
			}
		});
	} else {
		tracing::warn!("Payments disabled: missing or inconsistent configuration");
	}
	email::start_notifications(state.clone());
	let app = api::router(state);

	let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
	let addr = SocketAddr::from(([0, 0, 0, 0], port));
	let listener = TcpListener::bind(addr).await?;
	tracing::info!(%addr, "apa-kan-server listening");
	axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await?;
	Ok(())
}
