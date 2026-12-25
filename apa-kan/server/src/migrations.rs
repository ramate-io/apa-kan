//! One connection owns the session lock across commits. Each schema step commits
//! with its checksum. Each game is a resumable unit of post-release work.
mod access;
pub use access::{check_access, check_developed};

use apa_kan_tx::{game::replay, game_stream, SignedTx};
use sha3::{Digest, Sha3_256};
use sqlx::{Connection, PgConnection};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LOCK: i64 = 0x4f444f444f;
type Step = (&'static str, &'static str);
const PRE: &[Step] = &[
	("001_platform", include_str!("../../store/migrations/postgres/001_platform.sql")),
	("002_ledger", include_str!("../../ledger/migrations/postgres/001_ledger.sql")),
	("003_game_audit", include_str!("../migrations/003_game_audit.sql")),
	("004_shop", include_str!("../../store/migrations/004_shop.sql")),
	("005_private_mail", include_str!("../migrations/005_private_mail.sql")),
	("006_ranked", include_str!("../../store/migrations/006_ranked.sql")),
];
const POST: &[Step] = &[];
// Append only after all live versions tolerate the removal. Advance the deployment epoch.
const CONTRACT: &[Step] = &[];
pub const CONTRACT_EPOCH: usize = CONTRACT.len();

fn checksum(sql: &str) -> String {
	hex::encode(Sha3_256::digest(sql.as_bytes()))
}

async fn history(
	db: &mut PgConnection,
	phase: &str,
	steps: &[Step],
	require_all: bool,
) -> Result<usize> {
	let rows = sqlx::query_as::<_, (String, String)>(
		"SELECT name, checksum FROM ododo_migrations WHERE phase=$1 ORDER BY ordinal",
	)
	.bind(phase)
	.fetch_all(db)
	.await?;
	for (i, (name, sum)) in rows.iter().enumerate() {
		match steps.get(i) {
			Some((id, sql)) if name == id && *sum == checksum(sql) => (),
			// An old API may restart after a compatible additive migration.
			None if require_all && phase != "contract" => (),
			_ => return Err(format!("migration drift at {phase}/{name}").into()),
		}
	}
	if require_all && rows.len() < steps.len() {
		return Err(format!("missing {phase} migrations").into());
	}
	Ok(rows.len())
}

pub async fn check(url: &str) -> Result<()> {
	let mut db = PgConnection::connect(url).await?;
	history(&mut db, "pre", PRE, true).await?;
	history(&mut db, "contract", CONTRACT, false).await?;
	Ok(())
}

async fn apply(db: &mut PgConnection, phase: &str, steps: &[Step]) -> Result<()> {
	let offset = history(db, phase, steps, false).await?;
	for (index, (name, sql)) in steps.iter().enumerate().skip(offset) {
		let mut tx = db.begin().await?;
		sqlx::raw_sql(sql).execute(&mut *tx).await?;
		sqlx::query(
			"INSERT INTO ododo_migrations (phase, ordinal, name, checksum) VALUES ($1,$2,$3,$4)",
		)
		.bind(phase)
		.bind(index as i32)
		.bind(name)
		.bind(checksum(sql))
		.execute(&mut *tx)
		.await?;
		tx.commit().await?;
		println!("applied {phase}/{name}");
	}
	Ok(())
}

async fn audit(db: &mut PgConnection, chain: &str, rebuild: bool) -> Result<()> {
	let mut cursor = String::new();
	let mut count = 0;
	loop {
		let mut tx = db.begin().await?;
		sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
			.execute(&mut *tx)
			.await?;
		let next = sqlx::query_as::<_,(String,i64,String)>(
            "SELECT s.stream_id,s.next_seq,s.head_hash FROM ledger_streams s
             LEFT JOIN ododo_game_audit_v1 a USING (stream_id)
             WHERE s.stream_id LIKE 'game/%' AND s.stream_id > $1
             AND ($2 OR a.head_hash IS DISTINCT FROM s.head_hash OR a.next_seq IS DISTINCT FROM s.next_seq)
             ORDER BY s.stream_id LIMIT 1")
            .bind(&cursor).bind(rebuild).fetch_optional(&mut *tx).await?;
		let Some((stream, seq, head)) = next else { break };
		let entries = sqlx::query_scalar::<_, String>(
			"SELECT tx_json FROM ledger_entries WHERE stream_id=$1 ORDER BY seq",
		)
		.bind(&stream)
		.fetch_all(&mut *tx)
		.await?;
		let signed: Vec<SignedTx> = entries
			.iter()
			.map(|s| serde_json::from_str(s))
			.collect::<std::result::Result<_, _>>()?;
		let state = replay(chain, &signed)
			.map_err(|_| "signed game replay failed")?
			.ok_or("empty stream")?;
		if game_stream(&state.id) != stream || state.head != head || state.next_seq != seq as u64 {
			return Err("game replay disagrees with ledger".into());
		}
		sqlx::query(
			"INSERT INTO ododo_game_audit_v1(stream_id,next_seq,head_hash,game_view)
                     VALUES ($1,$2,$3,$4::jsonb) ON CONFLICT (stream_id) DO UPDATE SET
                     next_seq=$2,head_hash=$3,game_view=$4::jsonb,checked_at=now()",
		)
		.bind(&stream)
		.bind(seq)
		.bind(&head)
		.bind(serde_json::to_string(&state.view())?)
		.execute(&mut *tx)
		.await?;
		tx.commit().await?;
		cursor = stream;
		count += 1;
	}
	println!("verified {count} game streams");
	Ok(())
}

async fn ensure_history(db: &mut PgConnection) -> Result<()> {
	sqlx::query(
		"CREATE TABLE IF NOT EXISTS ododo_migrations (
            phase TEXT NOT NULL, ordinal INT NOT NULL, name TEXT NOT NULL UNIQUE,
            checksum TEXT NOT NULL, applied_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            PRIMARY KEY(phase,ordinal))",
	)
	.execute(db)
	.await?;
	Ok(())
}

pub async fn run(url: &str, chain: &str, phase: &str) -> Result<()> {
	let mut db = PgConnection::connect(url).await?;
	if !sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
		.bind(LOCK)
		.fetch_one(&mut db)
		.await?
	{
		return Err("another migration is active".into());
	}
	sqlx::raw_sql("SET lock_timeout='5s'; SET statement_timeout='120s'")
		.execute(&mut db)
		.await?;
	if phase == "pre" {
		ensure_history(&mut db).await?;
	}
	history(&mut db, "contract", CONTRACT, false).await?;
	history(&mut db, "post", POST, false).await?;
	match phase {
		"pre" => apply(&mut db, "pre", PRE).await?,
		"post" | "audit" | "contract" => {
			history(&mut db, "pre", PRE, true).await?;
			if phase == "post" {
				apply(&mut db, "post", POST).await?;
			}
			audit(&mut db, chain, phase != "post").await?;
			if phase == "contract" {
				history(&mut db, "post", POST, true).await?;
				apply(&mut db, "contract", CONTRACT).await?;
			}
		}
		_ => return Err("expected pre, post, audit or contract".into()),
	}
	db.close().await?;
	Ok(())
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]
	use super::*;

	const GAME: &str = include_str!("../tests/fixtures/game-v1.json");

	#[test]
	fn historical_v1_game() {
		let signed: Vec<SignedTx> = serde_json::from_str(GAME).unwrap();
		let game = replay("test", &signed).unwrap().unwrap();
		assert_eq!(game.view().game.unwrap().seq, 8);
		assert_eq!(game.next_seq, 11);
		assert_eq!(signed[0].body.domain, "apa-kan/tx/v1");
	}

	#[tokio::test]
	async fn scratch_database() -> Result<()> {
		let Ok(url) = std::env::var("ODODO_TEST_URL") else { return Ok(()) };
		let mut db = PgConnection::connect(&url).await?;
		// Only use a fresh, disposable database.
		assert!(
			sqlx::query_scalar::<_, bool>("SELECT to_regclass('ledger_streams') IS NULL")
				.fetch_one(&mut db)
				.await?
		);
		assert!(check(&url).await.is_err());
		apply_legacy(&mut db).await?;
		let signed: Vec<SignedTx> = serde_json::from_str(GAME)?;
		let state = replay("test", &signed).unwrap().unwrap();
		sqlx::query("INSERT INTO ledger_streams VALUES ('game/t1',11,$1,0)")
			.bind(&state.head)
			.execute(&mut db)
			.await?;
		for (i, tx) in signed.iter().enumerate() {
			let id = hex::encode(apa_kan_tx::verify_self_contained(tx, "test").unwrap());
			sqlx::query("INSERT INTO ledger_entries VALUES ('game/t1',$1,$2,$3,$4,'game',$5,0)")
				.bind(i as i64)
				.bind(id)
				.bind(&tx.body.prev)
				.bind(tx.body.signer.to_hex())
				.bind(serde_json::to_string(tx)?)
				.execute(&mut db)
				.await?;
		}
		sqlx::query("SELECT pg_advisory_lock($1)").bind(LOCK).execute(&mut db).await?;
		assert!(run(&url, "test", "pre").await.is_err());
		sqlx::query("SELECT pg_advisory_unlock_all()").execute(&mut db).await?;
		// Reproduce a running five-migration deployment with established
		// ratings, then apply the new queue schema exactly as production does.
		ensure_history(&mut db).await?;
		apply(&mut db, "pre", &PRE[..5]).await?;
		let existing = apa_kan_account::AccountId::from_bytes([52; 32]);
		sqlx::query("INSERT INTO ratings(account_id,elo_milli,games) VALUES($1,1623456,27)")
			.bind(existing.as_bytes().as_slice())
			.execute(&mut db)
			.await?;
		assert!(check(&url).await.is_err());
		for phase in ["pre", "pre", "post", "post", "audit"] {
			run(&url, "test", phase).await?;
		}
		check(&url).await?;
		// An old binary may restart after an additive upgrade. Its reader
		// accepts later migration entries and observes the same rating.
		history(&mut db, "pre", &PRE[..5], true).await?;
		{
			use apa_kan_store::{postgres::PostgresStore, RatingRepo};
			let store = PostgresStore::connect_existing(&url).await?;
			let row = store.upsert_default_rating(&existing, 1_500_000).await?;
			assert_eq!((row.elo_milli, row.games), (1_623_456, 27));
			assert_eq!(store.ranked_read().await?, (0, "{}".into()));
		}
		Box::pin(crate::email::tests::postgres_roundtrip(&url)).await;
		assert_eq!(
			sqlx::query_scalar::<_, String>("SELECT head_hash FROM ododo_game_audit_v1")
				.fetch_one(&mut db)
				.await?,
			state.head
		);
		assert!(run(&url, "wrong", "audit").await.is_err());
		assert!(apply(&mut db, "post", &[("004_bad", "CREATE TABLE failed(id INT); SELECT 1/0;")])
			.await
			.is_err());
		assert!(
			sqlx::query_scalar::<_, bool>("SELECT to_regclass('failed') IS NULL")
				.fetch_one(&mut db)
				.await?
		);
		assert_eq!(
			sqlx::query_scalar::<_, i64>("SELECT count(*) FROM ododo_migrations")
				.fetch_one(&mut db)
				.await?,
			PRE.len() as i64
		);
		sqlx::query("UPDATE ododo_migrations SET checksum='edited' WHERE ordinal=0")
			.execute(&mut db)
			.await?;
		assert!(check(&url).await.is_err());
		assert!(run(&url, "test", "pre").await.is_err());
		Ok(())
	}

	async fn apply_legacy(db: &mut PgConnection) -> Result<()> {
		for (_, sql) in &PRE[..2] {
			sqlx::raw_sql(sql).execute(&mut *db).await?;
		}
		Ok(())
	}
}
