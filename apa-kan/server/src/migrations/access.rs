//! Read-only rehearsal before the first signed Access rollout. The migration
//! job receives public IDs, never the operator's or administrator's seed.
use super::Result;
use apa_kan_account::{AccountId, AuthorizedKeyStatus};
use apa_kan_tx::{account, account_stream, admin, SignedTx, ROLES_STREAM};
use sqlx::{Connection, PgConnection};

async fn stream(db: &mut PgConnection, name: &str) -> Result<Vec<SignedTx>> {
	let entries = sqlx::query_as::<_, (i64, String, String, String)>(
		"SELECT seq,tx_hash,prev_hash,tx_json FROM ledger_entries WHERE stream_id=$1 ORDER BY seq",
	)
	.bind(name)
	.fetch_all(&mut *db)
	.await?;
	let header = sqlx::query_as::<_, (i64, String)>(
		"SELECT next_seq,head_hash FROM ledger_streams WHERE stream_id=$1",
	)
	.bind(name)
	.fetch_optional(&mut *db)
	.await?;
	if header != entries.last().map(|e| (entries.len() as i64, e.1.clone())) {
		return Err("access ledger head mismatch".into());
	}
	let mut txs = Vec::new();
	for (seq, hash, prev, json) in entries {
		let tx: SignedTx = serde_json::from_str(&json)?;
		if seq != txs.len() as i64
			|| tx.body.seq != seq as u64
			|| tx.body.stream != name
			|| tx.body.prev != prev
			|| tx.id_hex().map_err(|_| "invalid access transaction")? != hash
		{
			return Err("access ledger metadata mismatch".into());
		}
		txs.push(tx);
	}
	Ok(txs)
}

pub async fn check_access(url: &str, chain: &str, owner: &str, operator: &str) -> Result<()> {
	let pin = AccountId::from_hex(owner).map_err(|_| "invalid pinned account")?;
	let op = AccountId::from_hex(operator).map_err(|_| "invalid operator")?;
	if pin == op {
		return Err("operator and panel account must be separate".into());
	}
	let rules = crate::accounts::rules_from_env(Some(op));
	let mut db = PgConnection::connect(url).await?;
	let mut tx = db.begin().await?;
	sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
		.execute(&mut *tx)
		.await?;
	let legacy = sqlx::query_scalar::<_, String>(
		"SELECT encode(account_id,'hex') FROM account_roles WHERE role=$1",
	)
	.bind(apa_kan_store::pass::ROLE_ADMIN)
	.fetch_all(&mut *tx)
	.await?;
	if legacy.iter().any(|id| id != owner) {
		return Err("review unpinned legacy administrators before activation".into());
	}
	let history = stream(&mut tx, &account_stream(&pin)).await?;
	let account = account::replay(&rules, chain, &history)
		.map_err(|_| "pinned account replay failed")?
		.ok_or("missing pinned account")?;
	let active: Vec<_> = account
		.keys
		.iter()
		.filter(|k| k.status == AuthorizedKeyStatus::Active)
		.collect();
	if account.id != pin
		|| active.len() != 1
		|| active[0].vk != account.genesis_vk
		|| account.recovery.is_some()
	{
		return Err(
			"review linked, revoked or recovering administrator keys before activation".into()
		);
	}
	let roles = stream(&mut tx, ROLES_STREAM).await?;
	if let Some(state) = admin::replay(&rules, chain, &roles).map_err(|_| "role replay failed")? {
		let now = sqlx::query_scalar::<_, i64>("SELECT extract(epoch from now())::bigint")
			.fetch_one(&mut *tx)
			.await?;
		let grants = state.grants_at(now);
		if grants.iter().any(|g| g.active && g.account != owner) {
			return Err("review existing elevated grants before activation".into());
		}
		if grants
			.iter()
			.any(|g| g.account == owner && g.privilege == admin::Privilege::Administrator)
			&& !grants.iter().any(|g| {
				g.account == owner
					&& g.privilege == admin::Privilege::Administrator
					&& g.active && g.delegable
			}) {
			return Err(
				"pinned administrator cannot manage grants and cannot be bootstrapped again".into(),
			);
		}
	}
	tx.commit().await?;
	println!("Access preflight passed for the pinned owner and signed history");
	Ok(())
}

/// Rehearse the new account reader against each historical stream. This only
/// reads signed data and compares it with the independent platform projection.
pub async fn check_developed(url: &str, chain: &str, owner: &str, operator: &str) -> Result<()> {
	check_access(url, chain, owner, operator).await?;
	let op = AccountId::from_hex(operator).map_err(|_| "invalid operator")?;
	let rules = crate::accounts::rules_from_env(Some(op));
	let mut db = PgConnection::connect(url).await?;
	let mut tx = db.begin().await?;
	sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
		.execute(&mut *tx)
		.await?;
	let streams = sqlx::query_scalar::<_, String>(
		"SELECT stream_id FROM ledger_streams WHERE stream_id LIKE 'account/%' ORDER BY stream_id",
	)
	.fetch_all(&mut *tx)
	.await?;
	let mut legacy = 0;
	for name in &streams {
		let entries = stream(&mut tx, name).await?;
		let a = account::replay(&rules, chain, &entries)
			.map_err(|_| "account replay failed")?
			.ok_or("empty account stream")?;
		if account_stream(&a.id) != *name
			|| a.recovery.is_some()
			|| !a.keys.iter().any(|k| k.status == AuthorizedKeyStatus::Active)
		{
			return Err(
				"resolve pending recoveries or invalid account history before transition".into()
			);
		}
		let projected =
			sqlx::query_scalar::<_, Vec<u8>>("SELECT genesis_vk FROM accounts WHERE account_id=$1")
				.bind(a.id.as_bytes().as_slice())
				.fetch_optional(&mut *tx)
				.await?;
		if projected.as_deref() != Some(a.genesis_vk.as_slice()) {
			return Err("reconcile account projection before transition".into());
		}
		if a.email.is_some() {
			legacy += 1;
		}
	}
	let orphans = sqlx::query_scalar::<_, i64>(
		"SELECT count(*) FROM accounts a WHERE NOT EXISTS (SELECT 1 FROM ledger_streams l WHERE l.stream_id='account/' || encode(a.account_id,'hex'))"
	).fetch_one(&mut *tx).await?;
	tx.commit().await?;
	println!(
		"Verified {} accounts, {legacy} legacy addresses, {orphans} unclaimed projections",
		streams.len()
	);
	if orphans != 0 || legacy != 0 {
		return Err("review unclaimed accounts and arrange legacy address re-verification".into());
	}
	Ok(())
}
