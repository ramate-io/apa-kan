//! Catalog, issued-tile, and role records for the admin store.

use apa_kan_account::id::AccountId;
use apa_kan_core::character_pass::SparseCharacterRow;
use serde::{Deserialize, Serialize};

use crate::model::TileKindId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterRecord {
	pub character_id: String,
	pub display_name: String,
	pub image_png: Option<Vec<u8>>,
	pub created_at_unix: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharacterDetail {
	pub record: CharacterRecord,
	pub embedding: Option<SparseCharacterRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreTileRecord {
	pub core_tile_id: String,
	pub rings: Vec<(String, String)>,
	pub dots: u8,
	pub capture: String,
	pub emblem: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileTypeRecord {
	pub tile_type_id: String,
	pub rings: Vec<(String, String)>,
	pub dots: u8,
	pub capture: String,
	pub emblem: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileGrant {
	pub tile_kind_id: TileKindId,
	pub origin: String,
	pub generation_id: u32,
	pub core_tile_id: String,
	pub tile_type_id: String,
	pub character_id: String,
	pub pass_version: u16,
}

impl TileGrant {
	pub fn kind_only(tile_kind_id: TileKindId, origin: impl Into<String>) -> Self {
		Self {
			tile_kind_id,
			origin: origin.into(),
			generation_id: 0,
			core_tile_id: String::new(),
			tile_type_id: String::new(),
			character_id: String::new(),
			pass_version: 0,
		}
	}
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileFilter {
	pub character_id: Option<String>,
	pub core_tile_id: Option<String>,
	pub tile_type_id: Option<String>,
	pub account_id: Option<AccountId>,
	pub limit: Option<u32>,
	pub offset: Option<u32>,
	pub newest_first: bool,
}

#[cfg(any(feature = "sqlite", feature = "postgres"))]
impl TileFilter {
	/// Both SQL backends support numbered bindings. Keep the order and page in
	/// the database so a small admin page never materializes every issued tile.
	pub(crate) fn issued_sql(&self) -> String {
		let order = if self.newest_first { "DESC" } else { "ASC" };
		format!(
			"SELECT instance_id, account_id, tile_kind_id, origin, frozen, trade_bind_until_unix,
			        generation_id, core_tile_id, tile_type_id, character_id, pass_version
			   FROM tile_instances
			  WHERE (character_id = $1 OR $1 IS NULL)
			    AND (core_tile_id = $2 OR $2 IS NULL)
			    AND (tile_type_id = $3 OR $3 IS NULL)
			    AND (account_id = $4 OR $4 IS NULL)
			  ORDER BY instance_id {order} LIMIT $5 OFFSET $6"
		)
	}
}
