use std::net::SocketAddr;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use apa_kan_store::sqlite::SqliteStore;
use apa_kan_store::Store;

use crate::admin;
use crate::api;
use crate::games::GameHost;
use crate::mailer::Mailer;
use crate::state::AppState;
use apa_kan_store::Clock;

async fn test_state(
	clock: Arc<dyn Clock>,
	mailer: Arc<dyn Mailer>,
) -> Result<AppState, std::io::Error> {
	let sqlite = SqliteStore::connect_in_memory()
		.await
		.map_err(|e| std::io::Error::other(e.to_string()))?;
	let store: Arc<dyn Store> = Arc::new(sqlite);
	let mut state = AppState::new(store, clock, mailer);
	state.allow_first_admin = true;
	admin::seed_if_needed(&state)
		.await
		.map_err(|e| std::io::Error::other(e.to_string()))?;
	Ok(state)
}

pub async fn spawn_test_server(
	clock: Arc<dyn Clock>,
	mailer: Arc<dyn Mailer>,
) -> Result<(SocketAddr, JoinHandle<()>), std::io::Error> {
	serve(test_state(clock, mailer).await?).await
}

/// Like [`spawn_test_server`], with a caller-chosen game host (e.g. one over a
/// durable ledger, to exercise restarts). Its key directory is replaced by the
/// test server's account store.
pub async fn spawn_test_server_with_games(
	clock: Arc<dyn Clock>,
	mailer: Arc<dyn Mailer>,
	games: GameHost,
) -> Result<(SocketAddr, JoinHandle<()>), std::io::Error> {
	let state = test_state(clock, mailer).await?;
	let keys = state.account_keys();
	serve(state.with_games(games.with_keys(keys))).await
}

async fn serve(state: AppState) -> Result<(SocketAddr, JoinHandle<()>), std::io::Error> {
	let app = api::router(state);

	let listener = TcpListener::bind("127.0.0.1:0").await?;
	let addr = listener.local_addr()?;
	let handle = tokio::spawn(async move {
		axum::serve(listener, app).await.ok();
	});
	Ok((addr, handle))
}

pub fn base_url(addr: SocketAddr) -> String {
	format!("http://{addr}")
}
