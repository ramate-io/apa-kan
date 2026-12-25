// Compile this implementation for both SQLx drivers. Numbered placeholders
// and RETURNING work in both engines. Lock before reading to serialize against
// concurrent retirement and concurrent webhook workers, including on SQLite.
use super::*;
use sqlx::Row;

fn db(err: sqlx::Error) -> StoreError {
	if err.as_database_error().is_some_and(|e| e.is_unique_violation()) {
		conflict("Payment, session or order already assigned")
	} else {
		StoreError::Storage("Shop database unavailable".into())
	}
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
	serde_json::to_string(v).map_err(|_| StoreError::Storage("Invalid shop record".into()))
}
fn decode<T: serde::de::DeserializeOwned>(body: String) -> Result<T> {
	serde_json::from_str(&body)
		.map_err(|_| StoreError::Storage("Invalid stored shop record".into()))
}
#[async_trait]
impl ShopRepo for Backend {
	async fn paid_grant(
		&self,
		scope: &str,
		buyer: AccountId,
		instance: u64,
	) -> Result<Option<TileGrant>> {
		let Some(row) = sqlx::query(
			"SELECT o.body,b.ordinal,t.generation_id,t.core_tile_id,t.tile_kind_id,
                    t.tile_type_id,t.character_id,t.pass_version
               FROM shop_bindings b
               JOIN shop_orders o ON o.scope=b.scope AND o.id=b.order_id
               JOIN tile_instances t ON t.instance_id=b.instance_id
              WHERE b.scope=$1 AND b.instance_id=$2 AND o.buyer=$3 AND t.account_id=$4
                AND t.frozen=TRUE AND t.trade_bind_until_unix IS NULL AND t.origin=$5",
		)
		.bind(scope)
		.bind(i64::try_from(instance).map_err(|_| StoreError::Forbidden)?)
		.bind(buyer.to_hex())
		.bind(buyer.as_bytes().as_slice())
		.bind(if scope.starts_with("production:live:") { "purchase" } else { "sandbox-purchase" })
		.fetch_optional(&self.pool)
		.await
		.map_err(db)?
		else {
			return Ok(None);
		};
		let order: Order = decode(row.get(0))?;
		Ok(order
			.grant_at(scope, buyer, instance, row.get::<i32, _>(1) as usize)
			.filter(|g| {
				i64::from(g.generation_id) == row.get::<i64, _>(2)
					&& g.core_tile_id == row.get::<String, _>(3)
					&& i64::from(g.tile_kind_id) == row.get::<i64, _>(4)
					&& g.tile_type_id == row.get::<String, _>(5)
					&& g.character_id == row.get::<String, _>(6)
					&& i32::from(g.pass_version) == row.get::<i32, _>(7)
			}))
	}

	async fn offers(&self, scope: &str) -> Result<Vec<Offer>> {
		sqlx::query_scalar("SELECT visible FROM shop_packs WHERE scope=$1 AND visible IS NOT NULL")
			.bind(scope)
			.fetch_all(&self.pool)
			.await
			.map_err(db)?
			.into_iter()
			.map(decode)
			.collect()
	}
	async fn packs(&self, scope: &str) -> Result<Vec<Pack>> {
		sqlx::query_scalar("SELECT body FROM shop_packs WHERE scope=$1 ORDER BY sku")
			.bind(scope)
			.fetch_all(&self.pool)
			.await
			.map_err(db)?
			.into_iter()
			.map(decode)
			.collect()
	}
	async fn pack(&self, scope: &str, sku: &str) -> Result<Option<Pack>> {
		sqlx::query_scalar("SELECT body FROM shop_packs WHERE scope=$1 AND sku=$2")
			.bind(scope)
			.bind(sku)
			.fetch_optional(&self.pool)
			.await
			.map_err(db)?
			.map(decode)
			.transpose()
	}
	async fn save_pack(&self, scope: &str, pack: &Pack) -> Result<()> {
		let visible = pack
			.active
			.as_ref()
			.filter(|_| pack.mapping.is_some())
			.map(encode)
			.transpose()?;
		let n = if pack.version == 1 {
			sqlx::query(
				"INSERT INTO shop_packs(scope,sku,version,body,visible)
                 VALUES($1,$2,1,$3,$4) ON CONFLICT DO NOTHING",
			)
			.bind(scope)
			.bind(&pack.draft.sku)
			.bind(encode(pack)?)
			.bind(visible)
			.execute(&self.pool)
			.await
			.map_err(db)?
			.rows_affected()
		} else {
			sqlx::query(
				"UPDATE shop_packs SET version=version+1,body=$1,visible=$2
                 WHERE scope=$3 AND sku=$4 AND version+1=$5",
			)
			.bind(encode(pack)?)
			.bind(visible)
			.bind(scope)
			.bind(&pack.draft.sku)
			.bind(pack.version as i64)
			.execute(&self.pool)
			.await
			.map_err(db)?
			.rows_affected()
		};
		if n != 1 {
			return Err(conflict("Pack changed. Reload and review."));
		}
		Ok(())
	}
	async fn begin_order(
		&self,
		scope: &str,
		buyer: AccountId,
		sku: &str,
		revision: u64,
		intent: &str,
		id: &str,
		now: i64,
	) -> Result<Order> {
		let mut tx = self.pool.begin().await.map_err(db)?;
		let pack: Option<String> = sqlx::query_scalar(LOCK_PACK)
			.bind(scope)
			.bind(sku)
			.fetch_optional(&mut *tx)
			.await
			.map_err(db)?;
		let prior: Option<String> = sqlx::query_scalar(
			"SELECT body FROM shop_orders WHERE scope=$1 AND buyer=$2 AND intent=$3",
		)
		.bind(scope)
		.bind(buyer.to_hex())
		.bind(intent)
		.fetch_optional(&mut *tx)
		.await
		.map_err(db)?;
		if let Some(prior) = prior {
			tx.commit().await.map_err(db)?;
			return decode::<Order>(prior)?.same(sku, revision);
		}
		let pack: Pack = decode(pack.ok_or(StoreError::NotFound)?)?;
		let order = Order::new(scope, buyer, &pack, revision, intent, id, now)?;
		sqlx::query(
			"INSERT INTO shop_orders(scope,id,buyer,intent,pending,body)
             VALUES($1,$2,$3,$4,TRUE,$5)",
		)
		.bind(scope)
		.bind(id)
		.bind(buyer.to_hex())
		.bind(intent)
		.bind(encode(&order)?)
		.execute(&mut *tx)
		.await
		.map_err(db)?;
		tx.commit().await.map_err(db)?;
		Ok(order)
	}
	async fn bind_session(&self, scope: &str, id: &str, session: &str, url: &str) -> Result<Order> {
		let mut tx = self.pool.begin().await.map_err(db)?;
		let mut order: Order = decode(
			sqlx::query_scalar(LOCK_ORDER)
				.bind(scope)
				.bind(id)
				.fetch_optional(&mut *tx)
				.await
				.map_err(db)?
				.ok_or(StoreError::NotFound)?,
		)?;
		order.bind(session, url)?;
		sqlx::query("UPDATE shop_orders SET session_id=$1,body=$2 WHERE scope=$3 AND id=$4")
			.bind(session)
			.bind(encode(&order)?)
			.bind(scope)
			.bind(id)
			.execute(&mut *tx)
			.await
			.map_err(db)?;
		tx.commit().await.map_err(db)?;
		Ok(order)
	}
	async fn get_order(&self, scope: &str, id: &str) -> Result<Option<Order>> {
		sqlx::query_scalar("SELECT body FROM shop_orders WHERE scope=$1 AND id=$2")
			.bind(scope)
			.bind(id)
			.fetch_optional(&self.pool)
			.await
			.map_err(db)?
			.map(decode)
			.transpose()
	}
	async fn orders(&self, scope: &str, buyer: AccountId) -> Result<Vec<Order>> {
		sqlx::query_scalar("SELECT body FROM shop_orders WHERE scope=$1 AND buyer=$2")
			.bind(scope)
			.bind(buyer.to_hex())
			.fetch_all(&self.pool)
			.await
			.map_err(db)?
			.into_iter()
			.map(decode)
			.collect()
	}
	async fn pending_orders(&self, scope: &str) -> Result<Vec<Order>> {
		sqlx::query_scalar("SELECT body FROM shop_orders WHERE scope=$1 AND pending=TRUE")
			.bind(scope)
			.fetch_all(&self.pool)
			.await
			.map_err(db)?
			.into_iter()
			.map(decode)
			.collect()
	}
	async fn record_event(&self, scope: &str, event: &Event) -> Result<bool> {
		let row = sqlx::query(
			"INSERT INTO shop_events(scope,event_id,body) VALUES($1,$2,$3)
             ON CONFLICT(scope,event_id) DO UPDATE SET event_id=excluded.event_id
             RETURNING body,done",
		)
		.bind(scope)
		.bind(&event.id)
		.bind(encode(event)?)
		.fetch_one(&self.pool)
		.await
		.map_err(db)?;
		if decode::<Event>(row.get(0))? != *event {
			return Err(conflict("Event ID already used"));
		}
		Ok(!row.get::<bool, _>(1))
	}
	async fn pending_events(&self, scope: &str) -> Result<Vec<Event>> {
		sqlx::query_scalar("SELECT body FROM shop_events WHERE scope=$1 AND done=FALSE")
			.bind(scope)
			.fetch_all(&self.pool)
			.await
			.map_err(db)?
			.into_iter()
			.map(decode)
			.collect()
	}
	async fn event_done(&self, scope: &str, id: &str) -> Result<()> {
		let n = sqlx::query("UPDATE shop_events SET done=TRUE WHERE scope=$1 AND event_id=$2")
			.bind(scope)
			.bind(id)
			.execute(&self.pool)
			.await
			.map_err(db)?
			.rows_affected();
		if n == 0 {
			return Err(StoreError::NotFound);
		}
		Ok(())
	}
	async fn find_order(&self, scope: &str, provider_id: &str) -> Result<Option<Order>> {
		sqlx::query_scalar(
			"SELECT body FROM shop_orders WHERE scope=$1 AND (session_id=$2 OR payment_id=$3)",
		)
		.bind(scope)
		.bind(provider_id)
		.bind(provider_id)
		.fetch_optional(&self.pool)
		.await
		.map_err(db)?
		.map(decode)
		.transpose()
	}
	async fn settle_order(
		&self,
		scope: &str,
		id: &str,
		payment_id: Option<&str>,
		payment: &str,
		live: bool,
		now: i64,
	) -> Result<Order> {
		let mut tx = self.pool.begin().await.map_err(db)?;
		let mut order: Order = decode(
			sqlx::query_scalar(LOCK_ORDER)
				.bind(scope)
				.bind(id)
				.fetch_optional(&mut *tx)
				.await
				.map_err(db)?
				.ok_or(StoreError::NotFound)?,
		)?;
		let grants = order.settle(scope, payment_id, payment, live)?;
		if !grants.is_empty() {
			if order.playable(scope) {
				for (ordinal, g) in grants.iter().enumerate() {
					let instance: i64 = sqlx::query_scalar(
						"INSERT INTO tile_instances (
                        account_id,tile_kind_id,origin,frozen,trade_bind_until_unix,
                        generation_id,core_tile_id,tile_type_id,character_id,pass_version
                    ) VALUES ($1,$2,$3,TRUE,NULL,$4,$5,$6,$7,$8) RETURNING instance_id",
					)
					.bind(order.buyer.as_bytes().as_slice())
					.bind(g.tile_kind_id as i64)
					.bind(&g.origin)
					.bind(g.generation_id as i64)
					.bind(&g.core_tile_id)
					.bind(&g.tile_type_id)
					.bind(&g.character_id)
					.bind(g.pass_version as i32)
					.fetch_one(&mut *tx)
					.await
					.map_err(db)?;
					sqlx::query(
						"INSERT INTO shop_bindings(instance_id,scope,order_id,ordinal,granted_at)
                         VALUES($1,$2,$3,$4,$5)",
					)
					.bind(instance)
					.bind(scope)
					.bind(id)
					.bind(ordinal as i32)
					.bind(now)
					.execute(&mut *tx)
					.await
					.map_err(db)?;
					order.instances.push(instance as u64);
				}
			} else {
				let last_id: i64 = sqlx::query_scalar(
					"INSERT INTO shop_demo_sequence(scope,last_id) VALUES ($1,$2)
                     ON CONFLICT(scope) DO UPDATE
                     SET last_id=shop_demo_sequence.last_id+excluded.last_id
                     RETURNING last_id",
				)
				.bind(scope)
				.bind(grants.len() as i64)
				.fetch_one(&mut *tx)
				.await
				.map_err(db)?;
				order.demo(grants.len(), last_id as u64);
			}
		}
		sqlx::query(
			"UPDATE shop_orders SET payment_id=$1,body=$2,pending=$3 WHERE scope=$4 AND id=$5",
		)
		.bind(&order.payment_id)
		.bind(encode(&order)?)
		.bind(order.pending())
		.bind(scope)
		.bind(id)
		.execute(&mut *tx)
		.await
		.map_err(db)?;
		tx.commit().await.map_err(db)?;
		Ok(order)
	}
}
