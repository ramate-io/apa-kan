//! Account host: `account/<id>` and `admin/roles` streams on the same ledger
//! and envelope as games.
//!
//! - Every account change is a signed transaction (`account.*`); reads are
//!   views folded from the stream. The fold is the key directory for game
//!   admission ([`AccountKeys`]).
//! - Verified email: the private mail service checks an inbox code and
//!   passes the player's signed intent to the operator for countersigning.
//!   Only opaque references, key proofs and host time enter the ledger.
//!   Approval, rejection and completion then use ordinary signed writes.
//! - Registration projects into the account store (starter tiles, default
//!   rating) after commit; the store is a projection, not an authority.
//! - Raw account transactions are not served: `account.set_email` carries the
//!   address. Views show only `email_set`.

use std::sync::Arc;

use apa_kan_account::crypto::VerifyingKeyBytes;
use apa_kan_account::{AccountId, AuthorizedKeyStatus, Seed};
use apa_kan_ledger::LedgerStore;
use apa_kan_store::Clock;
use apa_kan_tx::admin::Privilege;
use apa_kan_tx::envelope::EmailIntentProof;
use apa_kan_tx::{
	account_id_of, account_stream, admin_topic_of, admit, AccountRules, AccountState, KeyStatus,
	RolesState, SignedTx, TxError, TxPayload, TxReceipt, TxResponse, TxSigner, GENESIS_PREV,
	ROLES_STREAM, ROLES_TOPIC,
};
use apa_kan_view::{AccountView, RolesView};
use async_trait::async_trait;

use crate::games::KeyDirectory;
use crate::mailer::Mailer;
use crate::streams::{host_err, verify, Machine, Streams};

/// [`Machine`] for `account/<id>` streams.
pub struct AccountMachine(pub AccountRules);

impl Machine for AccountMachine {
	type State = AccountState;

	fn head(s: &AccountState) -> (u64, &str) {
		(s.next_seq, s.head.as_str())
	}

	fn apply(
		&self,
		state: Option<&AccountState>,
		tx: &SignedTx,
		id: &[u8; 32],
		now: Option<i64>,
	) -> Result<(AccountState, TxReceipt), TxError> {
		// Admission only. Historical streams still verify and replay exactly.
		// Old claims can be cancelled by an active key but never completed.
		if now.is_some()
			&& matches!(
				tx.body.payload,
				TxPayload::AccountSetEmail { .. }
					| TxPayload::AccountRecoveryRequest { .. }
					| TxPayload::AccountRecoveryChallenge { .. }
					| TxPayload::AccountRecoveryConfirm { .. }
					| TxPayload::AccountRecoveryFinish
			) {
			return Err(TxError::Rejected { reason: "legacy email recovery is disabled".into() });
		}
		AccountState::apply(&self.0, state, tx, id, now)
	}
}

/// [`Machine`] for `admin/roles`.
pub struct RolesMachine(pub AccountRules);

impl Machine for RolesMachine {
	type State = RolesState;

	fn head(s: &RolesState) -> (u64, &str) {
		(s.next_seq, s.head.as_str())
	}

	fn apply(
		&self,
		state: Option<&RolesState>,
		tx: &SignedTx,
		id: &[u8; 32],
		now: Option<i64>,
	) -> Result<(RolesState, TxReceipt), TxError> {
		RolesState::apply_at(&self.0, state, tx, id, now)
	}
}

/// Account projection and catalog checks outside the ledger.
#[async_trait]
pub trait Projection: Send + Sync {
	/// `account.register` committed for `id`.
	async fn registered(&self, id: AccountId, genesis_vk: VerifyingKeyBytes) -> Result<(), String>;

	/// Admission only. Never consult the mutable catalog during replay.
	async fn character_exists(&self, _id: &str) -> Result<bool, String> {
		Ok(false)
	}
}

pub struct NoProjection;

#[async_trait]
impl Projection for NoProjection {
	async fn registered(&self, _: AccountId, _: VerifyingKeyBytes) -> Result<(), String> {
		Ok(())
	}
}

/// Operator key from the environment: `APAKAN_OPERATOR_SEED` (64 hex), else
/// the seed file `APAKAN_OPERATOR_SEED_FILE` (default
/// `$TMP/apa-kan-operator.seed`), created with a random seed on first run.
/// The operator account must stay stable for a chain: its challenges are in
/// the ledger and only replay under the same operator.
pub fn operator_from_env() -> Result<TxSigner, String> {
	let parse = |s: &str| -> Option<Seed> {
		let b: [u8; 32] = hex::decode(s.trim()).ok()?.try_into().ok()?;
		Some(Seed::from_bytes(b))
	};
	if let Some(v) = std::env::var("APAKAN_OPERATOR_SEED").ok().filter(|v| !v.trim().is_empty()) {
		return parse(&v)
			.map(|s| TxSigner::from_seed(&s))
			.ok_or_else(|| "APAKAN_OPERATOR_SEED must be 64 hex chars".into());
	}
	let path = std::env::var_os("APAKAN_OPERATOR_SEED_FILE")
		.map(std::path::PathBuf::from)
		.unwrap_or_else(|| std::env::temp_dir().join("apa-kan-operator.seed"));
	if let Ok(text) = std::fs::read_to_string(&path) {
		return parse(&text)
			.map(|s| TxSigner::from_seed(&s))
			.ok_or_else(|| format!("{} is not a 64-hex seed", path.display()));
	}
	let seed = Seed::random();
	std::fs::write(&path, hex::encode(seed.0)).map_err(|e| format!("{}: {e}", path.display()))?;
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
	}
	Ok(TxSigner::from_seed(&seed))
}

pub struct AccountHost {
	accounts: Streams<AccountMachine>,
	roles: Streams<RolesMachine>,
	rules: AccountRules,
	operator: Option<Arc<TxSigner>>,
	clock: Arc<dyn Clock>,
	mailer: Arc<dyn Mailer>,
	projection: Arc<dyn Projection>,
}

impl AccountHost {
	pub fn new(
		ledger: Arc<dyn LedgerStore>,
		chain: impl Into<String>,
		operator: Option<TxSigner>,
		clock: Arc<dyn Clock>,
		mailer: Arc<dyn Mailer>,
	) -> Self {
		let chain = chain.into();
		let rules = rules_from_env(operator.as_ref().map(TxSigner::account));
		Self {
			accounts: Streams::new(ledger.clone(), chain.clone(), AccountMachine(rules.clone())),
			roles: Streams::new(ledger, chain, RolesMachine(rules.clone())),
			rules,
			operator: operator.map(Arc::new),
			clock,
			mailer,
			projection: Arc::new(NoProjection),
		}
	}

	pub fn with_projection(mut self, projection: Arc<dyn Projection>) -> Self {
		self.projection = projection;
		self
	}

	pub fn rules(&self) -> &AccountRules {
		&self.rules
	}

	pub fn chain(&self) -> &str {
		self.accounts.chain()
	}

	/// Hex operator account, if this chain has one.
	pub fn operator_hex(&self) -> Option<String> {
		self.rules.operator.map(|a| a.to_hex())
	}

	pub async fn state(&self, id: &AccountId) -> Result<Option<AccountState>, TxError> {
		self.accounts.current(&account_stream(id)).await
	}

	pub async fn view(&self, id: &AccountId) -> Result<AccountView, TxError> {
		self.state(id).await?.as_ref().map(AccountState::view).ok_or(TxError::NotFound)
	}

	pub async fn roles(&self) -> Result<Option<RolesState>, TxError> {
		self.roles.current(ROLES_STREAM).await
	}

	pub async fn roles_view(&self) -> Result<RolesView, TxError> {
		Ok(RolesState::view_at(self.roles().await?.as_ref(), self.clock.now_unix()))
	}

	/// Status of `vk` for `account` per the account fold.
	pub async fn key_status(
		&self,
		account: &AccountId,
		vk: &VerifyingKeyBytes,
	) -> Result<KeyStatus, TxError> {
		Ok(match self.state(account).await? {
			None => KeyStatus::UnknownAccount,
			Some(s) => match s.key_status(vk) {
				Some(AuthorizedKeyStatus::Active) => KeyStatus::Active,
				Some(_) => KeyStatus::Inactive,
				None => KeyStatus::NotOnAccount,
			},
		})
	}

	/// Commit one `account/<id>` transaction, then run its side effects.
	pub async fn submit(&self, tx: SignedTx) -> Result<TxResponse<AccountView>, TxError> {
		// Hosted enrollment awaits physical provider validation. Replay and
		// removal of a historical backup remain available.
		if std::env::var("K_SERVICE").as_deref() == Ok("ododo-server")
			&& matches!(tx.body.payload, TxPayload::AccountSetPasskeyBackup { .. })
		{
			return Err(TxError::Rejected { reason: "passkey enrollment is unavailable".into() });
		}
		let account = account_id_of(&tx.body.stream)
			.ok_or_else(|| TxError::UnsupportedStream { stream: tx.body.stream.clone() })?;
		if matches!(
			tx.body.payload,
			TxPayload::AccountVerifiedEmailV2 { .. }
				| TxPayload::AccountVerifiedRecoveryV2 { .. }
				| TxPayload::AccountEmailIntent { .. }
		) {
			// Do not accept operator attestations through the public endpoint.
			return Err(TxError::Unauthorized);
		}
		let (tx, id) = verify(tx, self.chain()).await?;
		let now = self.clock.now_unix();
		let (state, receipt) = self.accounts.commit(&tx, &id, Some(now)).await?;
		match &tx.body.payload {
			TxPayload::AccountRegister { .. } => {
				if let Err(e) = self.projection.registered(account, tx.body.signer_vk.clone()).await
				{
					tracing::warn!(account = %account.to_hex(), error = %e, "register projection failed");
				}
			}
			TxPayload::AccountRecoveryApproveV2 { .. }
			| TxPayload::AccountRecoveryCancelV2 { .. }
			| TxPayload::AccountRecoveryFinishV2 { .. } => {
				let event = match tx.body.payload {
					TxPayload::AccountRecoveryApproveV2 { .. } => "approved",
					TxPayload::AccountRecoveryCancelV2 { .. } => "cancelled",
					_ => "completed",
				};
				if let Some(reference) = &state.verified_email {
					self.mailer.notify(reference, event).await;
				}
			}
			_ => {}
		}
		Ok(TxResponse { receipt, view: state.view() })
	}

	/// Only for the private mail service after verification (or active-key
	/// removal). A changed stream head, even between inbox proof and commit,
	/// invalidates the signed intent.
	pub(crate) async fn verified_email(
		&self,
		intent: SignedTx,
		email_ref: Option<String>,
	) -> Result<AccountView, TxError> {
		let operation = if email_ref.is_some() { "enroll" } else { "remove" };
		self.attest(intent, operation, |intent, at_unix| TxPayload::AccountVerifiedEmailV2 {
			email_ref,
			at_unix,
			intent,
		})
		.await
	}

	pub(crate) async fn verified_recovery(
		&self,
		intent: SignedTx,
		email_ref: String,
	) -> Result<AccountView, TxError> {
		self.attest(intent, "recover", |intent, at_unix| TxPayload::AccountVerifiedRecoveryV2 {
			email_ref,
			at_unix,
			intent,
		})
		.await
	}

	async fn attest(
		&self,
		intent: SignedTx,
		expected: &str,
		payload: impl FnOnce(EmailIntentProof, i64) -> TxPayload,
	) -> Result<AccountView, TxError> {
		let op = self.operator.as_ref().ok_or_else(|| host_err("no operator key"))?;
		let (intent, _) = verify(intent, self.chain()).await?;
		let b = intent.body;
		let TxPayload::AccountEmailIntent { operation, challenge } = b.payload else {
			return Err(TxError::Unauthorized);
		};
		if operation != expected || account_id_of(&b.stream) != Some(b.signer) {
			return Err(TxError::Unauthorized);
		}
		let proof = EmailIntentProof { vk: b.signer_vk, sig: intent.sig, challenge };
		let now = self.clock.now_unix();
		let tx = op.sign(self.chain(), &b.stream, b.seq, &b.prev, payload(proof, now))?;
		let (next, _) = self.accounts.commit(&tx, &tx.id()?, Some(now)).await?;
		Ok(next.view())
	}

	/// Seed an eligible account once. The caller selects the pinned,
	/// migrated or first-login account. A prior admin grant, even revoked
	/// or expired, permanently disables automatic grants for that account.
	pub(crate) async fn bootstrap_grant(
		&self,
		account: AccountId,
		first_only: bool,
	) -> Result<(), TxError> {
		// A pinned or migrated operator already has implicit access.
		// First-login mode still needs its genesis entry to close the race.
		if !first_only && self.rules.operator == Some(account) {
			return Ok(());
		}
		let hex = account.to_hex();
		loop {
			let roles = self.roles().await?;
			let now = self.clock.now_unix();
			let (seq, prev) = match roles {
				Some(s) => {
					if first_only
						|| s.grants_at(now)
							.iter()
							.any(|g| g.account == hex && g.privilege == Privilege::Administrator)
					{
						return Ok(());
					}
					(s.next_seq, s.head)
				}
				None => (0, GENESIS_PREV.into()),
			};
			let op = self.operator.clone().ok_or_else(|| host_err("no operator key"))?;
			let chain = self.chain().to_owned();
			let grant = TxPayload::GrantPrivilege {
				account,
				privilege: Privilege::Administrator,
				character: None,
				delegable: true,
				expires_at: None,
				parent: None,
				at_unix: now,
			};
			let tx = tokio::task::spawn_blocking(move || {
				op.sign(&chain, ROLES_STREAM, seq, &prev, grant)
			})
			.await
			.map_err(|e| host_err(e.to_string()))??;
			match self.submit_roles(tx).await {
				// Another login or a signed change won the race. Recheck the
				// full history against the new head before signing again.
				Err(TxError::StaleSeq { .. }) => continue,
				result => return result.map(|_| ()),
			}
		}
	}

	/// Commit one `admin/<topic>` transaction,
	/// routed by topic. Only `roles` has a fold so far; other topics add a
	/// [`Streams`] and an arm here.
	pub async fn submit_admin(&self, tx: SignedTx) -> Result<AdminResponse, TxError> {
		let unsupported = || TxError::UnsupportedStream { stream: tx.body.stream.clone() };
		let topic = admin_topic_of(&tx.body.stream).ok_or_else(unsupported)?;
		if tx.body.payload.admin_topic() != Some(topic) {
			return Err(TxError::BadEnvelope {
				reason: format!("{} does not belong on {}", tx.body.payload.kind(), tx.body.stream),
			});
		}
		// Only internal first-login bootstrap can seed the operator itself.
		if matches!(&tx.body.payload, TxPayload::GrantPrivilege { account, .. } if *account == tx.body.signer)
		{
			return Err(TxError::Unauthorized);
		}
		match topic {
			ROLES_TOPIC => self.submit_roles(tx).await.map(AdminResponse::Roles),
			_ => Err(unsupported()),
		}
	}

	async fn submit_roles(&self, tx: SignedTx) -> Result<TxResponse<RolesView>, TxError> {
		if matches!(
			tx.body.payload,
			TxPayload::AdminGrantRole { .. } | TxPayload::AdminRevokeRole { .. }
		) {
			return Err(TxError::Unauthorized);
		}
		let key = self.key_status(&tx.body.signer, &tx.body.signer_vk).await?;
		// The operator may be self-certifying. Every other signer must
		// have an active registered key, including legacy administrators.
		if key == KeyStatus::UnknownAccount && self.rules.operator != Some(tx.body.signer) {
			return Err(TxError::KeyNotAuthorized);
		}
		let chain = self.chain().to_string();
		let (tx, id) =
			tokio::task::spawn_blocking(move || admit(&tx, &chain, key).map(|id| (tx, id)))
				.await
				.map_err(|e| host_err(e.to_string()))??;
		// Check authority before exposing the stream head or account and
		// catalog existence. The fold checks the exact grant under the lock.
		let roles = self.roles().await?;
		let access =
			RolesState::access(&self.rules, roles.as_ref(), &tx.body.signer, self.clock.now_unix());
		if !access.operator && access.parents.is_empty() {
			return Err(TxError::Unauthorized);
		}
		if let TxPayload::GrantPrivilege { account, character, .. } = &tx.body.payload {
			if !self
				.state(account)
				.await?
				.is_some_and(|s| s.keys.iter().any(|k| k.status == AuthorizedKeyStatus::Active))
			{
				return Err(TxError::NotFound);
			}
			if let Some(id) = character {
				if !self.projection.character_exists(id).await.map_err(host_err)? {
					return Err(TxError::NotFound);
				}
			}
		}
		let now = self.clock.now_unix();
		let (next, receipt) = self.roles.commit(&tx, &id, Some(now)).await?;
		let mut view = RolesState::view_at(Some(&next), now);
		if !RolesState::access(&self.rules, Some(&next), &tx.body.signer, now).admin {
			let signer = tx.body.signer.to_hex();
			view.roles.retain(|account, _| account == &signer);
		}
		Ok(TxResponse { receipt, view })
	}

	/// Forget cached folds (tests).
	pub async fn clear_cache(&self) {
		self.accounts.clear_cache().await;
		self.roles.clear_cache().await;
	}
}

/// Reply to an admin transaction: that topic's `{ receipt, view }`.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(untagged)]
pub enum AdminResponse {
	Roles(TxResponse<RolesView>),
}

/// Account rules for `operator`, with recovery timings from
/// `APAKAN_RECOVERY_COOLDOWN_SECS` (default 24 h) and
/// `APAKAN_RECOVERY_CHALLENGE_TIMEOUT_SECS` (default 15 min). These are chain
/// configuration: every host replaying the chain must use the same values.
pub fn rules_from_env(operator: Option<AccountId>) -> AccountRules {
	let secs = |k: &str, d: i64| {
		std::env::var(k)
			.ok()
			.and_then(|v| v.trim().parse::<i64>().ok())
			.filter(|v| *v >= 0)
			.unwrap_or(d)
	};
	let base = AccountRules::with_operator(operator);
	AccountRules {
		recovery_retry_cooldown_secs: secs(
			"APAKAN_RECOVERY_COOLDOWN_SECS",
			base.recovery_retry_cooldown_secs,
		),
		recovery_challenge_timeout_secs: secs(
			"APAKAN_RECOVERY_CHALLENGE_TIMEOUT_SECS",
			base.recovery_challenge_timeout_secs,
		),
		..base
	}
}

/// Game admission's key directory: the account folds.
pub struct AccountKeys(pub Arc<AccountHost>);

#[async_trait]
impl KeyDirectory for AccountKeys {
	async fn status(
		&self,
		account: &AccountId,
		vk: &VerifyingKeyBytes,
	) -> Result<KeyStatus, String> {
		self.0.key_status(account, vk).await.map_err(|e| e.to_string())
	}
}

#[cfg(test)]
mod recovery_tests;
