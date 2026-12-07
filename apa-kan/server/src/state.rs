use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use apa_kan_account::auth::AuthChallengePayload;
use apa_kan_store::{Clock, Store};

use crate::games::GameHost;
use crate::mailer::Mailer;
use crate::session::SessionStore;

#[derive(Clone)]
pub struct AppState {
	pub store: Arc<dyn Store>,
	pub clock: Arc<dyn Clock>,
	pub mailer: Arc<dyn Mailer>,
	pub sessions: Arc<SessionStore>,
	pub challenges: Arc<Mutex<HashMap<String, AuthChallengePayload>>>,
	pub bootstrap_admin: Option<String>,
	pub allow_first_admin: bool,
	pub games: Arc<GameHost>,
}

impl AppState {
	pub fn new(store: Arc<dyn Store>, clock: Arc<dyn Clock>, mailer: Arc<dyn Mailer>) -> Self {
		let games =
			GameHost::default().with_keys(Arc::new(crate::games::AccountStoreKeys(store.clone())));
		Self {
			store,
			clock,
			mailer,
			sessions: Arc::new(SessionStore::new()),
			challenges: Arc::new(Mutex::new(HashMap::new())),
			bootstrap_admin: std::env::var("APA_KAN_ADMIN_ACCOUNT").ok(),
			allow_first_admin: std::env::var("APA_KAN_ALLOW_FIRST_ADMIN")
				.map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
				.unwrap_or(true),
			games: Arc::new(games),
		}
	}

	/// Swap in a game host (e.g. one over a durable ledger). Pair it with
	/// [`AppState::account_keys`] so admission sees registered accounts.
	pub fn with_games(mut self, games: GameHost) -> Self {
		self.games = Arc::new(games);
		self
	}

	/// Key directory over this state's account store.
	pub fn account_keys(&self) -> Arc<dyn crate::games::KeyDirectory> {
		Arc::new(crate::games::AccountStoreKeys(self.store.clone()))
	}

	pub fn service(&self) -> crate::service::AccountService {
		crate::service::AccountService::new(
			self.store.clone(),
			self.clock.clone(),
			self.mailer.clone(),
		)
	}
}
