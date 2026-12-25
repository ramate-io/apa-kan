//! Signed access changes on `admin/roles`. The host verifies account keys
//! before admission. Replay validates the chain, signatures and authority
//! using signed times, independent of the clock of the replaying machine.

use std::collections::{BTreeMap, BTreeSet};

use apa_kan_account::AccountId;
use apa_kan_view::{LedgerHead, RolesView, VIEW_SCHEMA};
use serde::{Deserialize, Serialize};

use crate::account::{AccountRules, MAX_CLOCK_SKEW_SECS};
use crate::envelope::{verify_self_contained, SignedTx, TxPayload, GENESIS_PREV};
use crate::{TxError, TxReceipt};

pub const ADMIN_PREFIX: &str = "admin/";
pub const ROLES_TOPIC: &str = "roles";
pub const ROLES_STREAM: &str = "admin/roles";
pub const ADMIN_ROLE: &str = "admin";
pub const MAX_ROLE_LEN: usize = 32;

pub fn admin_stream(topic: &str) -> String {
	format!("{ADMIN_PREFIX}{topic}")
}

pub fn admin_topic_of(stream: &str) -> Option<&str> {
	stream.strip_prefix(ADMIN_PREFIX).filter(|t| valid_role(t))
}

pub fn require_admin(
	rules: &AccountRules,
	roles: Option<&RolesState>,
	signer: &AccountId,
	now: i64,
) -> Result<(), TxError> {
	if RolesState::access(rules, roles, signer, now).admin {
		Ok(())
	} else {
		Err(TxError::Unauthorized)
	}
}

fn valid_role(role: &str) -> bool {
	let mut chars = role.chars();
	role.len() <= MAX_ROLE_LEN
		&& chars.next().is_some_and(|c| c.is_ascii_lowercase())
		&& chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Privilege {
	Administrator,
	CharacterCurator,
	CharacterEditor,
	Publisher,
	Auditor,
}

impl Privilege {
	pub fn covers(self, child: Privilege) -> bool {
		self == Self::Administrator
			|| self == child
			|| (self == Self::CharacterCurator && child == Self::CharacterEditor)
	}

	/// Character IDs follow the catalog's kebab-case rule. Only a character
	/// editor may be scoped. The host checks existence at admission.
	pub fn valid_scope(self, character: Option<&str>) -> bool {
		character.is_none_or(|id| {
			let mut bytes = id.bytes();
			self == Self::CharacterEditor
				&& bytes.next().is_some_and(|b| b.is_ascii_lowercase())
				&& bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
		})
	}
}

/// One grant in ledger order. Legacy role transactions carried no time,
/// represented by zero. `active` includes the entire parent chain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
	pub id: String,
	pub grantor: String,
	pub account: String,
	pub privilege: Privilege,
	pub character: Option<String>,
	pub delegable: bool,
	pub expires_at: Option<i64>,
	pub parent: Option<String>,
	pub at_unix: i64,
	pub active: bool,
	pub revoked_by: Option<String>,
	pub revoked_at: Option<i64>,
	pub revoke_id: Option<String>,
}

impl Grant {
	/// A child must fit within a single grant, even if the issuer holds others.
	pub fn allows(
		&self,
		privilege: Privilege,
		character: Option<&str>,
		expires_at: Option<i64>,
	) -> bool {
		self.active
			&& self.delegable
			&& self.privilege.covers(privilege)
			&& privilege.valid_scope(character)
			&& self.character.as_deref().is_none_or(|id| character == Some(id))
			&& self.expires_at.is_none_or(|end| expires_at.is_some_and(|e| e <= end))
	}

	fn revoke(&mut self, signer: &AccountId, id: String, at: i64) {
		self.revoked_by = Some(signer.to_hex());
		self.revoked_at = Some(at);
		self.revoke_id = Some(id);
	}
}

/// Union of the account's current permissions. Every elevated account may
/// read the catalog and pass. Only the operator can create root grants.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
	pub admin: bool,
	pub elevated: bool,
	pub create: bool,
	pub edit_all: bool,
	pub publish: bool,
	pub tiles: bool,
	pub manage: bool,
	pub edit: Vec<String>,
	pub parents: Vec<String>,
	pub operator: bool,
}

impl Access {
	fn from_grants(rules: &AccountRules, account: &AccountId, grants: &[Grant]) -> Self {
		let operator = rules.operator.as_ref() == Some(account);
		let mut access = Self { operator, admin: operator, ..Self::default() };
		let hex = account.to_hex();
		for grant in grants.iter().filter(|g| g.active && g.account == hex) {
			access.elevated = true;
			if grant.delegable {
				access.parents.push(grant.id.clone());
			}
			match grant.privilege {
				Privilege::Administrator => access.admin = true,
				Privilege::CharacterCurator => access.create = true,
				Privilege::CharacterEditor => match &grant.character {
					Some(id) => access.edit.push(id.clone()),
					None => access.edit_all = true,
				},
				Privilege::Publisher => access.publish = true,
				Privilege::Auditor => access.tiles = true,
			}
		}
		access.edit.sort();
		access.edit.dedup();
		access.elevated |= access.admin;
		access.create |= access.admin;
		access.edit_all |= access.create;
		access.publish |= access.admin;
		access.tiles |= access.admin;
		access.manage = access.admin || !access.parents.is_empty();
		access
	}

	/// Only the operator or a delegable administrator can revoke unrelated
	/// grants. Other delegators must control an ancestor of the target.
	pub fn can_revoke(&self, grants: &[Grant], grant_id: &str) -> bool {
		let active: BTreeMap<_, _> =
			grants.iter().filter(|g| g.active).map(|g| (g.id.as_str(), g)).collect();
		let Some(target) = active.get(grant_id) else {
			return false;
		};
		let parents: BTreeSet<_> = self.parents.iter().map(String::as_str).collect();
		if self.operator
			|| parents
				.iter()
				.any(|id| active.get(id).is_some_and(|g| g.privilege == Privilege::Administrator))
		{
			return true;
		}
		let mut parent = target.parent.as_deref();
		// A ledger parent always precedes its child. Bound this walk even
		// for callers rendering an untrusted or incomplete projection.
		for _ in 0..active.len() {
			let Some(id) = parent else { break };
			if parents.contains(id) {
				return true;
			}
			parent = active.get(id).and_then(|g| g.parent.as_deref());
		}
		false
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RolesState {
	pub chain: String,
	/// Only pre-upgrade role names, for replay and the compatibility view.
	pub roles: BTreeMap<String, BTreeSet<String>>,
	grants: Vec<Grant>,
	pub next_seq: u64,
	pub head: String,
}

impl RolesState {
	/// Legacy roles only. Use `access` to authorize requests.
	pub fn has_role(&self, account: &AccountId, role: &str) -> bool {
		self.roles.get(&account.to_hex()).is_some_and(|r| r.contains(role))
	}

	/// Project once in ledger order. An absent or inactive ancestor renders
	/// the whole branch inactive. No recursion even for deep delegations.
	pub fn grants_at(&self, now: i64) -> Vec<Grant> {
		self.grants_during(now, now)
	}

	/// Authority must hold from the signed time through admission. This
	/// prevents backdating inside the clock tolerance to bypass expiry.
	fn grants_during(&self, start: i64, end: i64) -> Vec<Grant> {
		let mut active = BTreeSet::new();
		self.grants
			.iter()
			.map(|g| {
				let mut grant = g.clone();
				grant.active = g.revoked_at.is_none()
					&& g.at_unix <= start
					&& g.expires_at.is_none_or(|expiry| end < expiry)
					&& g.parent.as_deref().is_none_or(|id| active.contains(id));
				if grant.active {
					active.insert(g.id.as_str());
				}
				grant
			})
			.collect()
	}

	pub fn access(
		rules: &AccountRules,
		state: Option<&Self>,
		account: &AccountId,
		now: i64,
	) -> Access {
		let grants = state.map(|s| s.grants_at(now)).unwrap_or_default();
		Access::from_grants(rules, account, &grants)
	}

	pub fn visible_grants(
		&self,
		rules: &AccountRules,
		account: &AccountId,
		now: i64,
	) -> Vec<Grant> {
		let mut grants = self.grants_at(now);
		let access = Access::from_grants(rules, account, &grants);
		if access.admin {
			return grants;
		}
		if !access.manage {
			return Vec::new();
		}
		let hex = account.to_hex();
		let mut visible = BTreeSet::new();
		grants.retain(|grant| {
			let keep =
				grant.account == hex || grant.parent.as_ref().is_some_and(|p| visible.contains(p));
			if keep {
				visible.insert(grant.id.clone());
			}
			keep
		});
		grants
	}

	/// Apply an already verified committed entry during replay.
	pub fn apply(
		rules: &AccountRules,
		state: Option<&Self>,
		tx: &SignedTx,
		tx_id: &[u8; 32],
	) -> Result<(Self, TxReceipt), TxError> {
		Self::apply_at(rules, state, tx, tx_id, None)
	}

	/// The host supplies the clock on admission. Replay uses signed times
	/// alone. Live requests must be authorized at signing AND at admission.
	pub fn apply_at(
		rules: &AccountRules,
		state: Option<&Self>,
		tx: &SignedTx,
		tx_id: &[u8; 32],
		now: Option<i64>,
	) -> Result<(Self, TxReceipt), TxError> {
		let b = &tx.body;
		if b.stream != ROLES_STREAM {
			return Err(TxError::UnsupportedStream { stream: b.stream.clone() });
		}
		if b.payload.admin_topic() != Some(ROLES_TOPIC) {
			return Err(TxError::BadEnvelope {
				reason: format!("{} is not an admin/roles transaction", b.payload.kind()),
			});
		}
		if state.is_none() && b.seq != 0 {
			return Err(TxError::NotFound);
		}
		let mut next = state.cloned().unwrap_or_else(|| Self {
			chain: b.chain.clone(),
			roles: BTreeMap::new(),
			grants: Vec::new(),
			next_seq: 0,
			head: GENESIS_PREV.into(),
		});
		if b.chain != next.chain {
			return Err(TxError::WrongChain { expected: next.chain, got: b.chain.clone() });
		}
		if b.seq != next.next_seq {
			return Err(TxError::StaleSeq { current: next.next_seq, got: b.seq });
		}
		if b.prev != next.head {
			return Err(TxError::PrevMismatch { expected: next.head });
		}
		let id = hex::encode(tx_id);
		let grantor = b.signer.to_hex();
		match &b.payload {
			TxPayload::GrantPrivilege {
				account,
				privilege,
				character,
				delegable,
				expires_at,
				parent,
				at_unix,
			} => {
				let end = check_time(*at_unix, now)?;
				// The sole self-grant is the operator seeding the first
				// administrator. This closes first-login bootstrap even when
				// the operator itself is the first account to sign in.
				if *account == b.signer
					&& !(b.seq == 0
						&& rules.operator == Some(b.signer)
						&& *privilege == Privilege::Administrator
						&& *delegable && expires_at.is_none()
						&& parent.is_none())
				{
					return Err(TxError::Unauthorized);
				}
				if !privilege.valid_scope(character.as_deref()) {
					return Err(TxError::BadEnvelope { reason: "invalid character scope".into() });
				}
				if expires_at.is_some_and(|expiry| expiry <= end) {
					return Err(TxError::Rejected { reason: "grant has already expired".into() });
				}
				let allowed = match parent {
					None => rules.operator == Some(b.signer),
					Some(parent) => next.grants_during(*at_unix, end).iter().any(|g| {
						g.id == *parent
							&& g.account == grantor
							&& g.allows(*privilege, character.as_deref(), *expires_at)
					}),
				};
				if !allowed {
					return Err(TxError::Unauthorized);
				}
				next.grants.push(Grant {
					id: id.clone(),
					grantor,
					account: account.to_hex(),
					privilege: *privilege,
					character: character.clone(),
					delegable: *delegable,
					expires_at: *expires_at,
					parent: parent.clone(),
					at_unix: *at_unix,
					active: true,
					revoked_by: None,
					revoked_at: None,
					revoke_id: None,
				});
			}
			TxPayload::RevokePrivilege { grant_id, at_unix } => {
				let end = check_time(*at_unix, now)?;
				let grants = next.grants_during(*at_unix, end);
				let access = Access::from_grants(rules, &b.signer, &grants);
				if !access.can_revoke(&grants, grant_id) {
					return Err(TxError::Unauthorized);
				}
				let grant =
					next.grants.iter_mut().find(|g| &g.id == grant_id).ok_or(TxError::NotFound)?;
				grant.revoke(&b.signer, id.clone(), *at_unix);
				if grant.at_unix == 0 {
					remove_role(&mut next.roles, &grant.account, ADMIN_ROLE)?;
				}
			}
			TxPayload::AdminGrantRole { account, role }
			| TxPayload::AdminRevokeRole { account, role } => {
				if now.is_some()
					|| next
						.grants
						.iter()
						.any(|g| g.at_unix > 0 || g.revoked_at.is_some_and(|t| t > 0))
				{
					return Err(TxError::Unauthorized);
				}
				// Legacy admins could issue independent grants. Preserve those
				// semantics for historical transactions, never for new writes.
				if rules.operator != Some(b.signer) && !next.has_role(&b.signer, ADMIN_ROLE) {
					return Err(TxError::Unauthorized);
				}
				let key = account.to_hex();
				if matches!(b.payload, TxPayload::AdminGrantRole { .. }) {
					if !valid_role(role) {
						return Err(TxError::BadEnvelope {
							reason: format!("bad role name {role:?}"),
						});
					}
					if !next.roles.entry(key.clone()).or_default().insert(role.clone()) {
						return Err(TxError::Rejected { reason: "role already held".into() });
					}
					if role == ADMIN_ROLE {
						next.grants.push(Grant {
							id: id.clone(),
							grantor,
							account: key,
							privilege: Privilege::Administrator,
							character: None,
							delegable: true,
							expires_at: None,
							parent: None,
							at_unix: 0,
							active: true,
							revoked_by: None,
							revoked_at: None,
							revoke_id: None,
						});
					}
				} else {
					remove_role(&mut next.roles, &key, role)?;
					if role == ADMIN_ROLE {
						let grant = next
							.grants
							.iter_mut()
							.find(|g| g.account == key && g.at_unix == 0 && g.revoked_at.is_none())
							.ok_or(TxError::NotFound)?;
						grant.revoke(&b.signer, id.clone(), 0);
					}
				}
			}
			_ => return Err(TxError::Unauthorized),
		}
		next.next_seq += 1;
		next.head = id.clone();
		let receipt = TxReceipt {
			tx_id: id,
			stream: b.stream.clone(),
			seq: b.seq,
			kind: b.payload.kind().into(),
			phase: None,
			log_line: None,
		};
		Ok((next, receipt))
	}

	pub fn view_at(state: Option<&Self>, now: i64) -> RolesView {
		let mut roles = state.map(|s| s.roles.clone()).unwrap_or_default();
		if let Some(s) = state {
			for grant in s.grants_at(now) {
				if grant.active && grant.privilege == Privilege::Administrator {
					roles.entry(grant.account).or_default().insert(ADMIN_ROLE.into());
				}
			}
		}
		RolesView {
			v: VIEW_SCHEMA,
			ledger: state.map(|s| LedgerHead {
				chain: s.chain.clone(),
				stream: ROLES_STREAM.into(),
				seq: s.next_seq,
				head: s.head.clone(),
			}),
			roles: roles.into_iter().map(|(a, r)| (a, r.into_iter().collect())).collect(),
		}
	}
}

fn remove_role(
	roles: &mut BTreeMap<String, BTreeSet<String>>,
	key: &str,
	role: &str,
) -> Result<(), TxError> {
	if !roles.get_mut(key).is_some_and(|r| r.remove(role)) {
		return Err(TxError::Rejected { reason: "role not held".into() });
	}
	if roles.get(key).is_some_and(BTreeSet::is_empty) {
		roles.remove(key);
	}
	Ok(())
}

fn check_time(at: i64, now: Option<i64>) -> Result<i64, TxError> {
	let end = now.unwrap_or(at);
	if at <= 0 || at > end || end.abs_diff(at) > MAX_CLOCK_SKEW_SECS as u64 {
		return Err(TxError::Rejected { reason: "invalid or stale signing time".into() });
	}
	Ok(end)
}

/// Fold committed `admin/roles` transactions, re-verifying signatures.
pub fn replay(
	rules: &AccountRules,
	chain: &str,
	txs: &[SignedTx],
) -> Result<Option<RolesState>, TxError> {
	let mut state: Option<RolesState> = None;
	for tx in txs {
		let id = verify_self_contained(tx, chain)?;
		let (next, _) = RolesState::apply(rules, state.as_ref(), tx, &id)?;
		state = Some(next);
	}
	Ok(state)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]

	use super::*;
	use crate::envelope::TxSigner;
	use apa_kan_account::Seed;

	#[test]
	fn admin_topics() {
		assert_eq!(admin_stream("catalog"), "admin/catalog");
		assert_eq!(admin_topic_of("admin/catalog"), Some("catalog"));
		assert_eq!(admin_topic_of(ROLES_STREAM), Some(ROLES_TOPIC));
		assert_eq!(admin_topic_of("admin/Bad"), None);
		assert_eq!(admin_topic_of("admin/"), None);
		assert_eq!(admin_topic_of("account/x"), None);
		let op = TxSigner::from_seed(&Seed::from_bytes([200; 32]));
		let rules = AccountRules::with_operator(Some(op.account()));
		assert!(require_admin(&rules, None, &op.account(), 1).is_ok());
		let grant = TxPayload::AdminGrantRole { account: op.account(), role: "x".into() };
		assert_eq!(grant.admin_topic(), Some(ROLES_TOPIC));
		assert_eq!(TxPayload::GameResign.admin_topic(), None);
		// A roles payload on another topic's stream is refused.
		let tx = op.sign("c", &admin_stream("catalog"), 0, GENESIS_PREV, grant).unwrap();
		let id = verify_self_contained(&tx, "c").unwrap();
		assert!(matches!(
			RolesState::apply(&rules, None, &tx, &id),
			Err(TxError::UnsupportedStream { .. })
		));
	}

	#[test]
	fn legacy_role_history_retains_non_admin_roles_and_revocations() {
		let (op, alice, bob) = (signer(200), signer(1), signer(2));
		let mut log = Log::new(&op);
		let mut send = |who: &TxSigner, payload: TxPayload| log.send(who, payload, None);
		let grant = |a: &TxSigner, role: &str| TxPayload::AdminGrantRole {
			account: a.account(),
			role: role.into(),
		};
		assert_eq!(send(&alice, grant(&alice, "admin")), Err(TxError::Unauthorized));
		send(&op, grant(&alice, "admin")).unwrap();
		send(&alice, grant(&bob, "moderator")).unwrap();
		assert!(matches!(send(&alice, grant(&bob, "Bad Role")), Err(TxError::BadEnvelope { .. })));
		assert_eq!(send(&bob, grant(&bob, "admin")), Err(TxError::Unauthorized));
		send(&op, TxPayload::AdminRevokeRole { account: alice.account(), role: "admin".into() })
			.unwrap();
		assert_eq!(send(&alice, grant(&bob, "x")), Err(TxError::Unauthorized));
		let s = log.state.as_ref().unwrap();
		assert_eq!(s.grants_at(NOW)[0].revoked_at, Some(0));
		assert!(!log.access(&alice, NOW).admin);
		assert!(s.has_role(&bob.account(), "moderator"));
		assert!(!s.roles.contains_key(&alice.account().to_hex()));
		assert_eq!(replay(&log.rules, "c", &log.txs).unwrap(), log.state);
		let v = RolesState::view_at(Some(s), NOW);
		assert_eq!(v.roles[&bob.account().to_hex()], vec!["moderator".to_string()]);
	}

	const NOW: i64 = 1_000;

	fn signer(n: u8) -> TxSigner {
		TxSigner::from_seed(&Seed::from_bytes([n; 32]))
	}

	struct Log {
		rules: AccountRules,
		state: Option<RolesState>,
		txs: Vec<SignedTx>,
	}

	impl Log {
		fn new(op: &TxSigner) -> Self {
			Self {
				rules: AccountRules::with_operator(Some(op.account())),
				state: None,
				txs: Vec::new(),
			}
		}

		fn send(
			&mut self,
			who: &TxSigner,
			payload: TxPayload,
			now: Option<i64>,
		) -> Result<String, TxError> {
			let (seq, prev) = self
				.state
				.as_ref()
				.map(|s| (s.next_seq, s.head.as_str()))
				.unwrap_or((0, GENESIS_PREV));
			let tx = who.sign("c", ROLES_STREAM, seq, prev, payload).unwrap();
			let id = verify_self_contained(&tx, "c")?;
			let (next, receipt) =
				RolesState::apply_at(&self.rules, self.state.as_ref(), &tx, &id, now)?;
			assert_eq!(receipt.tx_id, tx.id_hex().unwrap());
			self.state = Some(next);
			self.txs.push(tx);
			Ok(receipt.tx_id)
		}

		fn access(&self, who: &TxSigner, now: i64) -> Access {
			RolesState::access(&self.rules, self.state.as_ref(), &who.account(), now)
		}
	}

	fn grant(
		to: &TxSigner,
		privilege: Privilege,
		character: Option<&str>,
		delegable: bool,
		expires_at: Option<i64>,
		parent: Option<&str>,
	) -> TxPayload {
		TxPayload::GrantPrivilege {
			account: to.account(),
			privilege,
			character: character.map(str::to_owned),
			delegable,
			expires_at,
			parent: parent.map(str::to_owned),
			at_unix: NOW,
		}
	}

	fn revoke(id: &str) -> TxPayload {
		TxPayload::RevokePrivilege { grant_id: id.to_owned(), at_unix: NOW }
	}

	#[test]
	fn signed_delegation_revokes_one_branch_and_replays() {
		use Privilege::*;
		let (op, alice, bob, chris) = (signer(200), signer(1), signer(2), signer(3));
		let mut log = Log::new(&op);
		let now = Some(NOW);
		let root = log
			.send(&op, grant(&alice, CharacterCurator, None, true, None, None), now)
			.unwrap();
		let editor = log
			.send(
				&alice,
				grant(&bob, CharacterEditor, Some("waking-rose"), true, None, Some(&root)),
				now,
			)
			.unwrap();
		let leaf = log
			.send(
				&bob,
				grant(&chris, CharacterEditor, Some("waking-rose"), false, None, Some(&editor)),
				now,
			)
			.unwrap();
		let independent =
			log.send(&op, grant(&chris, Auditor, None, false, None, None), now).unwrap();
		let curator = log.access(&alice, NOW);
		assert!(curator.create && curator.edit_all && curator.manage && !curator.admin);
		assert_eq!(curator.parents, std::slice::from_ref(&root));
		let editor_access = log.access(&chris, NOW);
		assert!(editor_access.tiles && !editor_access.manage && !editor_access.edit_all);
		assert_eq!(editor_access.edit, ["waking-rose"]);
		let state = log.state.as_ref().unwrap();
		let visible = state.visible_grants(&log.rules, &alice.account(), NOW);
		assert_eq!(visible.len(), 3);
		assert_eq!(visible[2].grantor, bob.account().to_hex());
		assert!(curator.can_revoke(&visible, &leaf));
		assert!(state.visible_grants(&log.rules, &chris.account(), NOW).is_empty());
		assert_eq!(log.send(&alice, revoke(&independent), now), Err(TxError::Unauthorized));
		assert_eq!(log.send(&bob, revoke(&root), now), Err(TxError::Unauthorized));

		let id = log.send(&alice, revoke(&editor), now).unwrap();
		assert_eq!(log.send(&op, revoke(&leaf), now), Err(TxError::Unauthorized));
		assert_eq!(log.access(&bob, NOW), Access::default());
		let surviving = log.access(&chris, NOW);
		assert!(surviving.tiles && surviving.edit.is_empty());
		assert_eq!(replay(&log.rules, "c", &log.txs).unwrap(), log.state);
		let grants = log.state.as_ref().unwrap().grants_at(NOW);
		assert_eq!(grants.iter().map(|g| g.active).collect::<Vec<_>>(), [true, false, false, true]);
		assert_eq!(grants[1].revoke_id.as_ref(), Some(&id));
		assert_eq!(grants[1].revoked_by, Some(alice.account().to_hex()));
		assert_eq!(grants[1].revoked_at, Some(NOW));
		assert!(grants[2].revoke_id.is_none());
		assert!(matches!(replay(&log.rules, "other", &log.txs), Err(TxError::WrongChain { .. })));
		let mut fork = log.txs.clone();
		fork.push(
			op.sign("c", ROLES_STREAM, fork.len() as u64, &"ab".repeat(32), revoke(&independent))
				.unwrap(),
		);
		assert!(matches!(replay(&log.rules, "c", &fork), Err(TxError::PrevMismatch { .. })));
		let mut stale = log.txs.clone();
		stale.push(log.txs[1].clone());
		assert!(matches!(replay(&log.rules, "c", &stale), Err(TxError::StaleSeq { .. })));
		log.txs[0].body.signer = alice.account();
		assert_eq!(replay(&log.rules, "c", &log.txs), Err(TxError::BadSignature));
	}

	#[test]
	fn one_parent_must_cover_scope_privilege_delegation_and_lifetime() {
		use Privilege::*;
		let (op, alice, bob) = (signer(200), signer(1), signer(2));
		let mut log = Log::new(&op);
		let now = Some(NOW);
		let end = Some(NOW + 5);
		let root = log
			.send(&op, grant(&alice, CharacterEditor, Some("rose"), true, end, None), now)
			.unwrap();
		let plain = log
			.send(&op, grant(&alice, Administrator, None, false, None, None), now)
			.unwrap();
		let child = |role, scope, expiry| grant(&bob, role, scope, true, expiry, Some(&root));
		let valid = child(CharacterEditor, Some("rose"), end);
		for payload in [
			child(CharacterEditor, None, end),
			child(CharacterEditor, Some("iris"), end),
			child(Publisher, None, end),
			child(Administrator, None, end),
			child(CharacterEditor, Some("rose"), Some(NOW + 6)),
			child(CharacterEditor, Some("rose"), None),
			grant(&bob, Administrator, None, false, None, None),
			grant(&bob, Auditor, None, false, None, Some(&plain)),
			grant(&bob, Auditor, None, false, None, Some("missing")),
			revoke(&root),
		] {
			assert_eq!(log.send(&alice, payload, now), Err(TxError::Unauthorized));
		}
		assert_eq!(log.send(&op, valid.clone(), now), Err(TxError::Unauthorized));
		assert!(log.send(&alice, valid.clone(), end).is_err());
		log.send(&alice, valid, now).unwrap();
		assert!(log.access(&bob, NOW + 4).manage);
		assert_eq!(log.access(&bob, NOW + 5), Access::default());
		assert!(log.access(&alice, NOW + 5).admin);
		assert!(log.access(&alice, NOW + 5).parents.is_empty());
	}

	#[test]
	fn expiry_and_signed_time_checked_at_admission() {
		use Privilege::*;
		let (op, alice, bob) = (signer(200), signer(1), signer(2));
		let mut log = Log::new(&op);
		let now = Some(NOW);
		let admin = grant(&alice, Administrator, None, true, None, None);
		for time in [NOW - 1, NOW + MAX_CLOCK_SKEW_SECS + 1, i64::MIN, i64::MAX] {
			assert!(log.send(&op, admin.clone(), Some(time)).is_err());
		}
		for payload in [
			grant(&alice, Auditor, Some("rose"), false, None, None),
			grant(&alice, CharacterEditor, Some(""), false, None, None),
			grant(&alice, CharacterEditor, Some("../a"), false, None, None),
		] {
			assert!(matches!(log.send(&op, payload, now), Err(TxError::BadEnvelope { .. })));
		}
		log.send(&op, grant(&alice, Administrator, None, true, Some(NOW + 2), None), now)
			.unwrap();
		let other = log.send(&op, grant(&bob, Publisher, None, false, None, None), now).unwrap();
		assert!(log.access(&bob, NOW).publish);
		assert_eq!(log.send(&alice, revoke(&other), Some(NOW + 2)), Err(TxError::Unauthorized));
		log.send(&alice, revoke(&other), Some(NOW + 1)).unwrap();
		assert_eq!(log.access(&alice, NOW + 2), Access::default());
		assert!(RolesState::view_at(log.state.as_ref(), NOW + 2).roles.is_empty());
		assert_eq!(replay(&log.rules, "c", &log.txs).unwrap(), log.state);
	}

	#[test]
	fn legacy_admin_is_a_revocable_root_but_legacy_writes_are_closed() {
		use Privilege::*;
		let (op, alice, bob) = (signer(200), signer(1), signer(2));
		let mut log = Log::new(&op);
		let legacy = TxPayload::AdminGrantRole { account: alice.account(), role: "admin".into() };
		assert_eq!(log.send(&op, legacy.clone(), Some(NOW)), Err(TxError::Unauthorized));
		let root = log.send(&op, legacy, None).unwrap();
		let old_grant = TxPayload::AdminGrantRole { account: bob.account(), role: "admin".into() };
		let old_revoke =
			TxPayload::AdminRevokeRole { account: alice.account(), role: "admin".into() };
		assert_eq!(log.send(&alice, old_grant.clone(), Some(NOW)), Err(TxError::Unauthorized));
		assert_eq!(log.send(&op, old_revoke, Some(NOW)), Err(TxError::Unauthorized));
		assert!(log.access(&alice, NOW).admin);
		log.send(&alice, grant(&bob, Administrator, None, true, None, Some(&root)), Some(NOW))
			.unwrap();
		assert!(log.access(&bob, NOW).admin);
		assert_eq!(log.send(&alice, old_grant, None), Err(TxError::Unauthorized));
		log.send(&op, revoke(&root), Some(NOW)).unwrap();
		assert_eq!(log.access(&alice, NOW), Access::default());
		assert_eq!(log.access(&bob, NOW), Access::default());
		assert!(RolesState::view_at(log.state.as_ref(), NOW).roles.is_empty());
		assert_eq!(replay(&log.rules, "c", &log.txs).unwrap(), log.state);
	}

	#[test]
	fn only_operator_bootstrap_can_grant_to_itself() {
		let (op, alice) = (signer(200), signer(1));
		let mut log = Log::new(&op);
		let bootstrap = grant(&op, Privilege::Administrator, None, true, None, None);
		log.send(&op, bootstrap.clone(), Some(NOW)).unwrap();
		assert_eq!(log.send(&op, bootstrap, Some(NOW)), Err(TxError::Unauthorized));
		let root = log
			.send(&op, grant(&alice, Privilege::Administrator, None, true, None, None), Some(NOW))
			.unwrap();
		let delegated = grant(&alice, Privilege::Publisher, None, true, None, Some(&root));
		assert_eq!(log.send(&alice, delegated, Some(NOW)), Err(TxError::Unauthorized));
		assert_eq!(replay(&log.rules, "c", &log.txs).unwrap(), log.state);
	}

	#[test]
	fn wire_defaults_do_not_delegate_or_accept_unknown_privileges() {
		let mut value = serde_json::json!({
			"type": "admin.grant_privilege", "account": signer(1).account(),
			"privilege": "character_editor", "at_unix": NOW
		});
		let parsed: TxPayload = serde_json::from_value(value.clone()).unwrap();
		assert_eq!(parsed, grant(&signer(1), Privilege::CharacterEditor, None, false, None, None));
		assert_eq!(parsed.kind(), "admin.grant_privilege");
		value["privilege"] = serde_json::json!("admin");
		assert!(serde_json::from_value::<TxPayload>(value).is_err());
	}
}
