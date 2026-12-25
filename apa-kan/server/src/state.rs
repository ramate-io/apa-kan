use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use apa_kan_account::auth::AuthChallengePayload;
use apa_kan_account::Seed;
use apa_kan_ledger::LedgerStore;
use apa_kan_store::{Clock, Store};
use apa_kan_tx::TxSigner;

use crate::accounts::{AccountHost, AccountKeys};
use crate::games::{GameHost, DEFAULT_CHAIN_ID, DEFAULT_MAX_GAMES};
use crate::mailer::Mailer;
use crate::service::AccountService;
use crate::session::SessionStore;

#[derive(Clone)]
pub struct AppState {
	pub store: Arc<dyn Store>,
	pub shop: Arc<crate::payments::Payments>,
	pub clock: Arc<dyn Clock>,
	pub mailer: Arc<dyn Mailer>,
	pub sessions: Arc<SessionStore>,
	pub challenges: Arc<Mutex<HashMap<String, AuthChallengePayload>>>,
	pub bootstrap_admin: Option<String>,
	pub allow_first_admin: bool,
	pub games: Arc<GameHost>,
	pub accounts: Arc<AccountHost>,
}

impl AppState {
	/// In-memory ledger on the default chain with a throwaway operator key
	/// (tests and local experiments).
	pub fn new(store: Arc<dyn Store>, clock: Arc<dyn Clock>, mailer: Arc<dyn Mailer>) -> Self {
		Self::with_ledger(
			store,
			clock,
			mailer,
			Arc::new(apa_kan_ledger::memory::MemoryLedger::default()),
			DEFAULT_CHAIN_ID,
			Some(TxSigner::from_seed(&Seed::random())),
			DEFAULT_MAX_GAMES,
		)
	}

	/// Games and accounts on one ledger and chain. `operator` signs recovery
	/// challenges and administers roles; `None` turns email recovery off.
	pub fn with_ledger(
		store: Arc<dyn Store>,
		clock: Arc<dyn Clock>,
		mailer: Arc<dyn Mailer>,
		ledger: Arc<dyn LedgerStore>,
		chain: &str,
		operator: Option<TxSigner>,
		max_games: usize,
	) -> Self {
		let projection = Arc::new(AccountService::new(store.clone(), clock.clone()));
		let accounts = Arc::new(
			AccountHost::new(ledger.clone(), chain, operator, clock.clone(), mailer.clone())
				.with_projection(projection),
		);
		let games =
			GameHost::new(ledger, Arc::new(AccountKeys(accounts.clone())), chain, max_games);
		Self {
			shop: Arc::new(crate::payments::Payments::disabled()),
			store,
			clock,
			mailer,
			sessions: Arc::new(SessionStore::new()),
			challenges: Arc::new(Mutex::new(HashMap::new())),
			bootstrap_admin: std::env::var("APA_KAN_ADMIN_ACCOUNT").ok(),
			allow_first_admin: std::env::var("APA_KAN_ALLOW_FIRST_ADMIN")
				.map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
				.unwrap_or(false),
			games: Arc::new(games),
			accounts,
		}
	}

	pub fn service(&self) -> AccountService {
		AccountService::new(self.store.clone(), self.clock.clone())
	}
}
