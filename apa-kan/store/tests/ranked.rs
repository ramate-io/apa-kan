#![allow(clippy::unwrap_used)]
//! The queue, result archive and both rating rows form one transaction.
//! Use a migrated, disposable PostgreSQL database with an untouched queue.
use apa_kan_account::AccountId;
use apa_kan_store::{RatingRepo, StoreError};

const A: AccountId = AccountId([61; 32]);
const B: AccountId = AccountId([62; 32]);
const GAME: &str = "rank-v1-fixture";
const SCORE: &str = r#"{"winner":1,"outcome":"timeout","delta":16000}"#;
// The storage layer treats queued tickets as opaque signed application data.
const COMPLETE: &str = r#"{"games":{},"queue":["another-waiting-player"]}"#;

async fn check_settled(store: &dyn RatingRepo) {
	assert_eq!(store.ranked_read().await.unwrap(), (2, COMPLETE.into()));
	assert_eq!(store.ranked_result(GAME).await.unwrap().as_deref(), Some(SCORE));
	for (player, expected) in [(A, 1_516_000), (B, 1_484_000)] {
		let row = store.get_rating(&player).await.unwrap().unwrap();
		assert_eq!((row.account_id, row.games, row.elo_milli), (player, 1, expected));
		// Registration replay must return the real rating without resetting it.
		assert_eq!(store.upsert_default_rating(&player, 1_500_000).await.unwrap(), row);
	}
}

async fn exercise(one: &dyn RatingRepo, two: &dyn RatingRepo) {
	assert_eq!(one.ranked_read().await.unwrap(), (0, "{}".into()));
	assert_eq!(one.ranked_result(GAME).await.unwrap(), None);
	for account in [A, B] {
		assert_eq!(one.get_rating(&account).await.unwrap(), None);
		one.upsert_default_rating(&account, 1_500_000).await.unwrap();
	}
	let first = r#"{"queue":["alpha"]}"#;
	let second = r#"{"queue":["beta"]}"#;
	let (a, b) =
		tokio::join!(one.ranked_write(0, first, None, &[]), two.ranked_write(0, second, None, &[]));
	let alpha = a.unwrap();
	assert_ne!(alpha, b.unwrap());
	let initial = (1, if alpha { first } else { second }.into());
	assert_eq!(two.ranked_read().await.unwrap(), initial);

	// A failure on the second update must roll back the first, the new queue
	// version and the archived score. Retry at the original version.
	let missing = AccountId([63; 32]);
	let result = Some((GAME, SCORE));
	assert!(matches!(
		one.ranked_write(1, COMPLETE, result, &[(A, 1), (missing, -1)]).await,
		Err(StoreError::NotFound)
	));
	let high = AccountId([64; 32]);
	two.upsert_default_rating(&high, i32::MAX).await.unwrap();
	assert!(one.ranked_write(1, COMPLETE, result, &[(A, -1), (high, 1)]).await.is_err());
	for invalid in [&[(A, 1)][..], &[(A, 1), (B, 1)], &[(A, 1), (A, -1)]] {
		assert!(one.ranked_write(1, COMPLETE, result, invalid).await.is_err());
	}
	let changes = [(A, 16_000), (B, -16_000)];
	assert!(one.ranked_write(1, COMPLETE, None, &changes).await.is_err());
	assert_eq!(two.ranked_read().await.unwrap(), initial);
	assert_eq!(two.ranked_result(GAME).await.unwrap(), None);
	assert_eq!(two.get_rating(&A).await.unwrap().unwrap().games, 0);

	let (a, b) = tokio::join!(
		one.ranked_write(1, COMPLETE, result, &changes),
		two.ranked_write(1, COMPLETE, result, &changes),
	);
	assert_ne!(a.unwrap(), b.unwrap());
	check_settled(one).await;
	assert!(matches!(
		two.ranked_write(2, "{}", Some((GAME, "changed")), &changes).await,
		Err(StoreError::Conflict(_))
	));
	check_settled(two).await;
}

async fn after_restart(db: &dyn RatingRepo) {
	check_settled(db).await;
	let cancel = Some(("cancelled", r#"{"outcome":"setup_expired"}"#));
	assert!(db.ranked_write(2, "{}", cancel, &[]).await.unwrap());
	assert_eq!(db.get_rating(&A).await.unwrap().unwrap().games, 1);
	let draw = Some(("draw", r#"{"outcome":"draw","delta":0}"#));
	assert!(db.ranked_write(3, "{}", draw, &[(A, 0), (B, 0)]).await.unwrap());
	for (player, elo) in [(A, 1_516_000), (B, 1_484_000)] {
		let row = db.get_rating(&player).await.unwrap().unwrap();
		assert_eq!((row.games, row.elo_milli), (2, elo));
	}
	assert_eq!(db.ranked_result(GAME).await.unwrap().as_deref(), Some(SCORE));
}

#[cfg(feature = "memory")]
#[tokio::test]
async fn memory() {
	let db = apa_kan_store::memory::MemoryStore::new();
	exercise(&db, &db).await;
	after_restart(&db).await;
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn sqlite_restart() {
	use apa_kan_store::sqlite::SqliteStore;
	let file = std::env::temp_dir()
		.join(format!("ododo-ranked-{}.db", hex::encode(apa_kan_account::Seed::random().0)));
	let name = file.to_str().unwrap();
	{
		let first = SqliteStore::connect_file(name).await.unwrap();
		let second = SqliteStore::connect_file(name).await.unwrap();
		exercise(&first, &second).await;
	}
	after_restart(&SqliteStore::connect_file(name).await.unwrap()).await;
	std::fs::remove_file(file).unwrap();
}

#[cfg(feature = "postgres")]
#[tokio::test]
async fn postgres_restart_when_configured() {
	use apa_kan_store::postgres::PostgresStore;
	let Ok(url) = std::env::var("ODODO_RANKED_TEST_URL") else {
		return;
	};
	{
		let first = PostgresStore::connect_existing(&url).await.unwrap();
		let second = PostgresStore::connect_existing(&url).await.unwrap();
		exercise(&first, &second).await;
	}
	after_restart(&PostgresStore::connect_existing(&url).await.unwrap()).await;
}
