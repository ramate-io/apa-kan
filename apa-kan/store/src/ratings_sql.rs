// PostgreSQL and SQLite share one compare-and-swap and settlement protocol.
use crate::repos::{ranked_transition, RatingRepo};
use crate::{RatingRow, StoreError};
use apa_kan_account::id::AccountId;
use async_trait::async_trait;

fn storage(err: sqlx::Error) -> StoreError {
	StoreError::Storage(err.to_string())
}

#[async_trait]
impl RatingRepo for Backend {
	async fn ranked_read(&self) -> Result<(i64, String), StoreError> {
		sqlx::query_as("SELECT version,snapshot FROM ranked_pool WHERE id=1")
			.fetch_one(&self.pool)
			.await
			.map_err(storage)
	}

	async fn ranked_result(&self, id: &str) -> Result<Option<String>, StoreError> {
		sqlx::query_scalar("SELECT score FROM ranked_results WHERE game_id=$1")
			.bind(id)
			.fetch_optional(&self.pool)
			.await
			.map_err(storage)
	}

	async fn ranked_write(
		&self,
		version: i64,
		state: &str,
		result: Option<(&str, &str)>,
		changes: &[(AccountId, i32)],
	) -> Result<bool, StoreError> {
		let next = ranked_transition(version, result, changes)?;
		let mut tx = self.pool.begin().await.map_err(storage)?;
		let written =
			sqlx::query("UPDATE ranked_pool SET version=$1,snapshot=$2 WHERE id=1 AND version=$3")
				.bind(next)
				.bind(state)
				.bind(version)
				.execute(&mut *tx)
				.await
				.map_err(storage)?;
		if written.rows_affected() != 1 {
			return Ok(false);
		}
		if let Some((id, score)) = result {
			let archived = sqlx::query(
				"INSERT INTO ranked_results(game_id,score) VALUES($1,$2)
				ON CONFLICT(game_id) DO NOTHING",
			)
			.bind(id)
			.bind(score)
			.execute(&mut *tx)
			.await
			.map_err(storage)?;
			if archived.rows_affected() != 1 {
				return Err(StoreError::Conflict("ranked result already archived".into()));
			}
		}
		for (account, delta) in changes {
			// Decode both returned columns before commit to catch overflow on
			// SQLite, whose INTEGER can exceed PostgreSQL's signed 32-bit range.
			let (_, games) = sqlx::query_as::<_, (i32, i32)>(
				"UPDATE ratings SET elo_milli=elo_milli+$1,games=games+1
				 WHERE account_id=$2 RETURNING elo_milli,games",
			)
			.bind(delta)
			.bind(account.as_bytes().as_slice())
			.fetch_optional(&mut *tx)
			.await
			.map_err(storage)?
			.ok_or(StoreError::NotFound)?;
			if games < 1 {
				return Err(StoreError::Storage("invalid ranked games count".into()));
			}
		}
		tx.commit().await.map_err(storage)?;
		Ok(true)
	}

	async fn upsert_default_rating(
		&self,
		account_id: &AccountId,
		elo_milli: i32,
	) -> Result<RatingRow, StoreError> {
		sqlx::query(
			"INSERT INTO ratings(account_id,elo_milli,games) VALUES($1,$2,0)
			ON CONFLICT(account_id) DO NOTHING",
		)
		.bind(account_id.as_bytes().as_slice())
		.bind(elo_milli)
		.execute(&self.pool)
		.await
		.map_err(storage)?;
		self.get_rating(account_id).await?.ok_or(StoreError::NotFound)
	}

	async fn get_rating(&self, account_id: &AccountId) -> Result<Option<RatingRow>, StoreError> {
		let row = sqlx::query_as::<_, (i32, i32)>(
			"SELECT elo_milli,games FROM ratings WHERE account_id=$1",
		)
		.bind(account_id.as_bytes().as_slice())
		.fetch_optional(&self.pool)
		.await
		.map_err(storage)?;
		row.map(|(elo_milli, games)| {
			Ok(RatingRow {
				account_id: *account_id,
				elo_milli,
				games: u32::try_from(games).map_err(|e| StoreError::Storage(e.to_string()))?,
			})
		})
		.transpose()
	}
}
