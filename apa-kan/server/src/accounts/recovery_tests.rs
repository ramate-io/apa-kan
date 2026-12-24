//! Synthetic, signed claims at the boundary between mail verification and the
//! ledger. No real inbox, code, or wall clock participates in these tests.
#![allow(clippy::unwrap_used)]
use super::*;
use crate::mailer::FakeMailer;
use apa_kan_account::{wrap_seed, COOLDOWN_RECOVERY_SECS};
use apa_kan_ledger::memory::MemoryLedger;
use apa_kan_store::FakeClock;
use apa_kan_tx::account::{EMAIL_CHANGE_HOLD_SECS, FINISH_WINDOW_SECS};
use apa_kan_tx::GENESIS_PREV;
use apa_kan_view::KeyState;

const START: i64 = 1_700_000_000;
const CHAIN: &str = "recovery-test";

struct Fixture {
	host: Box<AccountHost>,
	clock: Arc<FakeClock>,
	active: Box<TxSigner>,
	new: Box<TxSigner>,
}

fn key(n: u8) -> Seed {
	Seed::from_bytes([n; 32])
}

fn intent(operation: &str) -> TxPayload {
	TxPayload::AccountEmailIntent {
		operation: operation.into(),
		challenge: if operation == "remove" { String::new() } else { "12".repeat(32) },
	}
}

impl Fixture {
	fn host(clock: Arc<FakeClock>, ledger: Arc<dyn LedgerStore>) -> Box<AccountHost> {
		Box::new(AccountHost::new(
			ledger,
			CHAIN,
			Some(TxSigner::from_seed(&key(10))),
			clock,
			Arc::new(FakeMailer::default()),
		))
	}

	async fn enrolled() -> Self {
		let clock = Arc::new(FakeClock::new(START));
		let host = Self::host(clock.clone(), Arc::new(MemoryLedger::default()));
		let active = Box::new(TxSigner::from_seed(&key(1)));
		let account = active.account();
		let new = Box::new(TxSigner::for_account(&key(2), account));
		host.submit(
			active
				.sign(
					CHAIN,
					&account_stream(&account),
					0,
					GENESIS_PREV,
					TxPayload::AccountRegister { label: "Fixture".into() },
				)
				.unwrap(),
		)
		.await
		.unwrap();
		let f = Self { host, clock, active, new };
		let wrapped = wrap_seed(&key(1), &[2; 32], &account, b"device", [3; 32], [4; 12]);
		let tx = f.sign(&f.active, TxPayload::AccountSetPasskeyBackup { wrapped }).await;
		f.host.submit(tx).await.unwrap();
		let enrollment = f.sign(&f.active, intent("enroll")).await;
		let view = f.host.verified_email(enrollment, Some("ab".repeat(32))).await.unwrap();
		assert!(view.email_set && view.recovery_opt_in && !view.approve_via_email);
		assert!(!serde_json::to_string(&view).unwrap().contains(&"ab".repeat(32)));
		f
	}

	async fn sign(&self, signer: &TxSigner, payload: TxPayload) -> SignedTx {
		let head = self.view().await.ledger;
		signer.sign(CHAIN, &head.stream, head.seq, &head.head, payload).unwrap()
	}

	async fn view(&self) -> AccountView {
		self.host.view(&self.active.account()).await.unwrap()
	}

	async fn claim(&self) -> AccountView {
		let tx = self.sign(&self.new, intent("recover")).await;
		self.host.verified_recovery(tx, "ab".repeat(32)).await.unwrap()
	}

	async fn finish(&self) -> SignedTx {
		self.sign(
			&self.new,
			TxPayload::AccountRecoveryFinishV2 { pending_vk: self.new.verifying_key().clone() },
		)
		.await
	}

	async fn approve(&self) -> SignedTx {
		self.sign(
			&self.active,
			TxPayload::AccountRecoveryApproveV2 { pending_vk: self.new.verifying_key().clone() },
		)
		.await
	}

	async fn cancel(&self, who: &TxSigner) -> SignedTx {
		self.sign(
			who,
			TxPayload::AccountRecoveryCancelV2 { pending_vk: self.new.verifying_key().clone() },
		)
		.await
	}

	async fn restart(&mut self) {
		let view = self.view().await;
		self.host = Self::host(self.clock.clone(), self.host.accounts.ledger().clone());
		assert_eq!(self.view().await, view);
	}
}

#[tokio::test]
async fn eligibility_restart_and_revocation() {
	let mut f = Fixture::enrolled().await;
	let account = f.active.account();
	let pending = f.claim().await.recovery.unwrap();
	assert_eq!(pending.usable_at_unix, Some(START + COOLDOWN_RECOVERY_SECS));
	assert_eq!(pending.expires_at_unix, Some(START + COOLDOWN_RECOVERY_SECS + FINISH_WINDOW_SECS));
	assert_ne!(
		f.host.key_status(&account, f.new.verifying_key()).await.unwrap(),
		KeyStatus::Active
	);
	f.restart().await;
	let finish = f.finish().await;
	let unauthorized = f.sign(&f.active, finish.body.payload.clone()).await;
	assert_eq!(f.host.submit(unauthorized).await.unwrap_err(), TxError::KeyNotAuthorized);
	f.clock.advance_secs(COOLDOWN_RECOVERY_SECS - 1);
	assert_eq!(
		f.host.submit(finish.clone()).await.unwrap_err(),
		TxError::TooEarly { usable_at_unix: START + COOLDOWN_RECOVERY_SECS }
	);
	f.clock.advance_secs(1);
	let view = f.host.submit(finish.clone()).await.unwrap().view;
	assert!(view.recovery.is_none() && view.passkeys.is_empty());
	assert_eq!(view.keys[0].status, KeyState::Revoked);
	assert_eq!(view.keys[1].status, KeyState::Active);
	assert_eq!(view.id, account.to_hex());
	assert!(f.host.submit(finish).await.is_err());
	f.restart().await;
	assert_eq!(
		f.host.key_status(&account, f.active.verifying_key()).await.unwrap(),
		KeyStatus::Inactive
	);
	assert_eq!(
		f.host.key_status(&account, f.new.verifying_key()).await.unwrap(),
		KeyStatus::Active
	);
}

#[tokio::test]
async fn reject_abandon_and_approve_are_terminal() {
	let mut f = Fixture::enrolled().await;
	for signer in [&f.active, &f.new] {
		f.claim().await;
		let stale = f.finish().await;
		let view = f.host.submit(f.cancel(signer).await).await.unwrap().view;
		assert_eq!(view.keys.len(), 1);
		assert!(view.recovery.is_none());
		assert!(f.host.submit(stale).await.is_err());
	}
	f.claim().await;
	let wrong = f
		.sign(
			&f.active,
			TxPayload::AccountRecoveryApproveV2 { pending_vk: f.active.verifying_key().clone() },
		)
		.await;
	assert!(f.host.submit(wrong).await.is_err());
	let view = f.host.submit(f.approve().await).await.unwrap().view;
	assert_eq!(view.keys.len(), 2);
	assert!(view.keys.iter().all(|k| k.status == KeyState::Active));
	assert!(view.recovery.is_none());
	assert_eq!(view.passkeys.len(), 1);
	f.clock.advance_secs(COOLDOWN_RECOVERY_SECS);
	assert!(f.host.submit(f.finish().await).await.is_err());
	f.restart().await;
	let revoke = f
		.sign(&f.new, TxPayload::AccountRevokeKey { vk: f.active.verifying_key().clone() })
		.await;
	f.host.submit(revoke).await.unwrap();
	let state = f.host.state(&f.active.account()).await.unwrap().unwrap();
	assert!(state.passkey_backup(&view.passkeys[0].credential_id).is_none());
}

#[tokio::test]
async fn replacing_address_and_expiring_claims() {
	let f = Fixture::enrolled().await;
	let recover = f.sign(&f.new, intent("recover")).await;
	assert!(f.host.verified_recovery(recover.clone(), "bc".repeat(32)).await.is_err());
	let enroll = f.sign(&f.active, intent("enroll")).await;
	assert!(f.host.verified_recovery(enroll.clone(), "ab".repeat(32)).await.is_err());
	f.host.verified_email(enroll, Some("bc".repeat(32))).await.unwrap();
	assert!(f.host.verified_recovery(recover, "ab".repeat(32)).await.is_err());
	let recover = f.sign(&f.new, intent("recover")).await;
	assert_eq!(
		f.host.verified_recovery(recover.clone(), "bc".repeat(32)).await.unwrap_err(),
		TxError::TooEarly { usable_at_unix: START + EMAIL_CHANGE_HOLD_SECS }
	);
	f.clock.advance_secs(EMAIL_CHANGE_HOLD_SECS);
	f.host.verified_recovery(recover, "bc".repeat(32)).await.unwrap();
	let remove = f.sign(&f.active, intent("remove")).await;
	assert!(f.host.verified_email(remove, None).await.is_err());
	let fresh = TxSigner::for_account(&key(3), f.active.account());
	let replacement = f.sign(&fresh, intent("recover")).await;
	assert!(f.host.verified_recovery(replacement.clone(), "bc".repeat(32)).await.is_err());
	f.clock.advance_secs(COOLDOWN_RECOVERY_SECS + FINISH_WINDOW_SECS);
	assert!(f.host.submit(f.finish().await).await.is_err());
	assert!(f.host.submit(f.approve().await).await.is_err());
	let view = f.host.verified_recovery(replacement, "bc".repeat(32)).await.unwrap();
	assert_eq!(view.keys.len(), 1);
	assert_eq!(view.recovery.unwrap().pending_vk, hex::encode(fresh.verifying_key().as_slice()));
}

#[tokio::test]
async fn only_one_concurrent_outcome_commits() {
	let mut f = Fixture::enrolled().await;
	let initial = f.claim().await;
	f.clock.advance_secs(COOLDOWN_RECOVERY_SECS + 1);
	let approve = f.approve().await;
	let cancel = f.cancel(&f.active).await;
	let finish = f.finish().await;
	let (a, b, c) =
		tokio::join!(f.host.submit(approve), f.host.submit(cancel), f.host.submit(finish));
	let results = [a, b, c];
	assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
	assert!(results
		.iter()
		.filter_map(|r| r.as_ref().err())
		.all(|e| matches!(e, TxError::StaleSeq { .. })));
	f.restart().await;
	let view = f.view().await;
	assert_eq!(view.ledger.seq, initial.ledger.seq + 1);
	assert!(view.recovery.is_none());
}
