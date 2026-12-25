//! Pack authoring and publication. Only references to server-resolved tile
//! definitions cross the write API. Never accept grant bodies from a browser.
use super::*;
use apa_kan_core::character_pass::bundled;
use apa_kan_core::core_pass::{CorePass, TileId};
use apa_kan_core::game::Player;
use apa_kan_store::shop::{usd_cents, Line, Offer, Pack};
use apa_kan_store::{core_tile_id, tile_type_id_from_core, TileGrant};

pub(super) fn router() -> Router<AppState> {
	Router::new()
		.route("/v1/admin/packs", get(list).post(save))
		.route("/v1/admin/packs/{sku}/publish", post(publish))
		.route("/v1/admin/packs/{sku}/retire", post(retire))
		.route("/v1/shop/offers", get(offers))
		.route("/v1/shop/art/{id}", get(art))
}

fn invalid(reason: &str) -> ApiError {
	(StatusCode::BAD_REQUEST, reason.into())
}
fn stale() -> ApiError {
	(StatusCode::CONFLICT, "Pack changed. Reload and review the current revision.".into())
}
fn unavailable() -> ApiError {
	(StatusCode::SERVICE_UNAVAILABLE, "Catalog unavailable".into())
}

// Resolve a stable catalog once. Each painted character gets the first
// distinct ordered core in the bundled generation pass. Generating here
// never draws at purchase time and never consults an account's inventory.
fn definitions() -> Result<&'static [Line], ApiError> {
	static CATALOG: std::sync::OnceLock<Result<Vec<Line>, ApiError>> = std::sync::OnceLock::new();
	CATALOG.get_or_init(build_catalog).as_deref().map_err(Clone::clone)
}

fn build_catalog() -> Result<Vec<Line>, ApiError> {
	let pass = bundled().ok_or_else(unavailable)?;
	let (grants, cores, _) = crate::starter::starter_kit();
	let mut ids = grants
		.iter()
		.map(|g| g.core_tile_id.clone())
		.collect::<std::collections::HashSet<_>>();
	let mut faces = std::collections::HashSet::new();
	let mut lines = vec![];
	let generator = CorePass::base();
	let painted = pass.library().all().iter().filter(|c| c.has_art()).count();
	for generation_id in 1..=2048 {
		if faces.len() == painted {
			break;
		}
		let core = generator.run(TileId(generation_id));
		// The current shared inventory kind cannot encode an emblem.
		if !core.emblem.is_none() {
			continue;
		}
		let face = pass.assign(&core, generation_id);
		if face.is_faceless() || faces.contains(&face) {
			continue;
		}
		let core_id = core_tile_id(&core);
		if !ids.insert(core_id.clone()) {
			continue;
		}
		let ch = pass.library().get_id(face).ok_or_else(unavailable)?;
		let rings = core
			.rings
			.iter()
			.zip(&core.ring_type)
			.map(|(c, t)| (c.name().to_string(), t.name().to_string()))
			.collect::<Vec<_>>();
		let attributes = describe(&rings, core.dots, core.capture.name(), core.emblem.name());
		let tile_type_id = tile_type_id_from_core(&core);
		let tile = core.into_tile(generation_id, Player::One, face);
		let grant = TileGrant {
			tile_kind_id: crate::inventory_kind_id(tile),
			origin: "purchase".into(),
			generation_id,
			core_tile_id: core_id,
			tile_type_id,
			character_id: ch.id.clone(),
			pass_version: pass.version(),
		};
		lines.push(Line { grant, quantity: 1, label: ch.display_name.clone(), attributes });
		faces.insert(face);
	}
	// Also support exact starter templates, with independent fresh issuance.
	for (mut grant, core) in grants.into_iter().zip(cores) {
		grant.origin = "purchase".into();
		let ch = pass.library().get(&grant.character_id).ok_or_else(unavailable)?;
		let attributes = describe(&core.rings, core.dots, &core.capture, &core.emblem);
		lines.push(Line { grant, quantity: 1, label: ch.display_name.clone(), attributes });
	}
	Ok(lines)
}

fn describe(rings: &[(String, String)], dots: u8, capture: &str, emblem: &str) -> String {
	let rings = rings.iter().map(|(c, t)| format!("{c} {t}")).collect::<Vec<_>>().join(" · ");
	let unit = if dots == 1 { "dot" } else { "dots" };
	let emblem = if emblem == "none" { "no" } else { emblem };
	format!("{rings} · {dots} {unit} · {capture} capture · {emblem} emblem")
}

fn artwork(lines: &[Line], id: &str) -> bool {
	id != "faceless" && lines.iter().any(|line| line.grant.character_id == id)
}

async fn art(
	State(state): State<AppState>,
	Path(id): Path<String>,
) -> Result<(HeaderMap, Vec<u8>), ApiError> {
	let absent = || (StatusCode::NOT_FOUND, "Image unavailable".into());
	if !artwork(definitions()?, &id) {
		return Err(absent());
	}
	let bytes = state
		.store
		.get_character(&id)
		.await
		.map_err(|_| unavailable())?
		.and_then(|rec| rec.image_png)
		.filter(|png| png.starts_with(PNG_MAGIC))
		.ok_or_else(absent)?;
	let mut headers = HeaderMap::new();
	headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
	headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
	headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=300"));
	Ok((headers, bytes))
}

#[derive(Serialize)]
struct PackView {
	draft: Offer,
	active: Option<Offer>,
	status: String,
	error: String,
	history: Vec<apa_kan_store::shop::Audit>,
	version: u64,
}

impl From<Pack> for PackView {
	fn from(p: Pack) -> Self {
		Self {
			draft: p.draft,
			active: p.active,
			status: p.status,
			error: p.error,
			history: p.history,
			version: p.version,
		}
	}
}

#[derive(Serialize)]
struct Catalog {
	environment: String,
	mode: String,
	enabled: bool,
	packs: Vec<PackView>,
	tiles: Vec<Line>,
}
#[derive(Serialize)]
struct Shop {
	environment: String,
	mode: String,
	enabled: bool,
	offers: Vec<Offer>,
}

async fn offers(State(state): State<AppState>) -> Result<Json<Shop>, ApiError> {
	let cfg = &state.shop;
	let mut offers = state
		.store
		.offers(cfg.scope())
		.await
		.map_err(store_error)?
		.into_iter()
		.filter(|o| o.publishable(cfg.live()).is_ok())
		.collect::<Vec<_>>();
	offers.sort_by(|a, b| (a.position, &a.sku).cmp(&(b.position, &b.sku)));
	Ok(Json(Shop {
		environment: cfg.environment().into(),
		mode: cfg.mode().into(),
		enabled: cfg.enabled(),
		offers,
	}))
}

async fn list(
	State(state): State<AppState>,
	headers: HeaderMap,
) -> Result<Json<Catalog>, ApiError> {
	let auth = require(&state, &headers, |a| a.admin).await?;
	let cfg = &state.shop;
	let mut packs = state.store.packs(cfg.scope()).await.map_err(store_error)?;
	for (position, (name, cents)) in
		[("Small", 299), ("Medium", 499), ("Large", 999)].into_iter().enumerate()
	{
		let sku = name.to_ascii_lowercase();
		if packs.iter().any(|p| p.draft.sku == sku) {
			continue;
		}
		let mut p = Pack::new(Offer {
			sku,
			revision: 1,
			name: name.into(),
			position: position as i32,
			cents,
			..Offer::default()
		});
		p.record("system".into(), auth.now, "seed");
		match state.store.save_pack(cfg.scope(), &p).await {
			Ok(()) => packs.push(p),
			Err(StoreError::Conflict(_)) => packs.push(
				state
					.store
					.pack(cfg.scope(), &p.draft.sku)
					.await
					.map_err(store_error)?
					.ok_or_else(stale)?,
			),
			Err(e) => return Err(store_error(e)),
		}
	}
	packs.sort_by(|a, b| (a.draft.position, &a.draft.sku).cmp(&(b.draft.position, &b.draft.sku)));
	Ok(Json(Catalog {
		environment: cfg.environment().into(),
		mode: cfg.mode().into(),
		enabled: cfg.enabled(),
		packs: packs.into_iter().map(PackView::from).collect(),
		tiles: definitions()?.to_vec(),
	}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
	core_tile_id: String,
	quantity: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
	sku: String,
	expected: u64,
	name: String,
	description: String,
	art: String,
	position: i32,
	price: String,
	items: Vec<Item>,
	demo: bool,
}

impl Draft {
	fn resolve(self, revision: u64, live: bool) -> Result<Offer, ApiError> {
		let definitions = definitions()?;
		if !self.art.is_empty() && !artwork(definitions, &self.art) {
			return Err(invalid("Unknown artwork"));
		}
		if self.items.len() > definitions.len() {
			return Err(invalid("Too many different tiles"));
		}
		let items = self
			.items
			.into_iter()
			.map(|item| {
				let mut line = definitions
					.iter()
					.find(|d| d.grant.core_tile_id == item.core_tile_id)
					.ok_or_else(|| invalid("Unknown tile definition"))?
					.clone();
				line.quantity = item.quantity;
				Ok(line)
			})
			.collect::<Result<Vec<Line>, ApiError>>()?;
		let offer = Offer {
			sku: self.sku,
			revision,
			name: self.name.trim().into(),
			description: self.description.trim().into(),
			art: self.art,
			position: self.position,
			cents: usd_cents(&self.price).map_err(store_error)?,
			items,
			demo: self.demo,
		};
		offer.validate(live).map_err(store_error)?;
		Ok(offer)
	}
}

async fn save(
	State(state): State<AppState>,
	headers: HeaderMap,
	Json(body): Json<Draft>,
) -> Result<Json<PackView>, ApiError> {
	let auth = require(&state, &headers, |a| a.admin).await?;
	let scope = state.shop.scope();
	let prior = state.store.pack(scope, &body.sku).await.map_err(store_error)?;
	let expected = body.expected;
	let rev = prior.as_ref().map_or(1, |p| p.draft.revision + 1);
	let draft = body.resolve(rev, state.shop.live())?;
	let mut pack = prior.unwrap_or_else(|| Pack::new(draft.clone()));
	if pack.version != expected {
		if pack.status == "draft"
			&& expected.checked_add(1) == Some(pack.version)
			&& pack
				.history
				.last()
				.is_some_and(|h| h.actor == auth.account.to_hex() && h.action == "save")
			&& pack.draft == (Offer { revision: pack.draft.revision, ..draft })
		{
			return Ok(Json(pack.into()));
		}
		return Err(stale());
	}
	pack.draft = draft;
	pack.status = "draft".into();
	pack.error.clear();
	pack.record(auth.account.to_hex(), auth.now, "save");
	state.store.save_pack(scope, &pack).await.map_err(store_error)?;
	Ok(Json(pack.into()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
	expected: u64,
	revision: u64,
	#[serde(default)]
	confirm_live: bool,
}

async fn current(state: &AppState, sku: &str, body: &Decision) -> Result<Pack, ApiError> {
	let pack = state
		.store
		.pack(state.shop.scope(), sku)
		.await
		.map_err(store_error)?
		.ok_or_else(stale)?;
	if pack.draft.revision != body.revision || pack.version != body.expected {
		return Err(stale());
	}
	Ok(pack)
}

async fn publish(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(sku): Path<String>,
	Json(body): Json<Decision>,
) -> Result<Json<PackView>, ApiError> {
	let auth = require(&state, &headers, |a| a.admin).await?;
	let cfg = &state.shop;
	let mut pack = current(&state, &sku, &body).await?;
	if pack.status == "retired" {
		return Err(stale());
	}
	if !cfg.enabled() {
		return Err((StatusCode::SERVICE_UNAVAILABLE, "Publishing disabled".into()));
	}
	if cfg.live() != body.confirm_live {
		return Err(invalid("Review and confirm the current payment mode"));
	}
	pack.draft.publishable(cfg.live()).map_err(store_error)?;
	let tiles = definitions()?;
	for item in &pack.draft.items {
		if !tiles.iter().any(|line| {
			line.grant == item.grant
				&& line.attributes == item.attributes
				&& line.label == item.label
		}) {
			return Err(invalid("Tile definitions changed. Save and review a fresh draft."));
		}
	}
	if pack.active.as_ref() == Some(&pack.draft) {
		return Ok(Json(pack.into()));
	}
	// The durable operation key is (scope, SKU, draft revision). Save and
	// retire advance version, so an abandoned worker can never restore them.
	pack.status = "publishing".into();
	pack.error.clear();
	pack.record(auth.account.to_hex(), auth.now, "publish request");
	state.store.save_pack(cfg.scope(), &pack).await.map_err(store_error)?;
	let remote = cfg.publish(&pack.draft).await;
	// Check the initiating session again after the external call. A revoked
	// operator leaves a pending retry for another authorized administrator.
	let auth = require(&state, &headers, |a| a.admin).await?;
	match remote {
		Ok(mapping) => {
			pack.mapping = Some(mapping);
			pack.active = Some(pack.draft.clone());
			pack.status = "published".into();
			pack.record(auth.account.to_hex(), auth.now, "publish");
		}
		Err(reason) => {
			pack.status = "failed".into();
			pack.error = reason;
			pack.record(auth.account.to_hex(), auth.now, "publication failed");
		}
	}
	state.store.save_pack(cfg.scope(), &pack).await.map_err(store_error)?;
	if pack.status == "failed" {
		return Err((StatusCode::BAD_GATEWAY, pack.error));
	}
	Ok(Json(pack.into()))
}

async fn retire(
	State(state): State<AppState>,
	headers: HeaderMap,
	Path(sku): Path<String>,
	Json(body): Json<Decision>,
) -> Result<Json<PackView>, ApiError> {
	let auth = require(&state, &headers, |a| a.admin).await?;
	let mut pack = current(&state, &sku, &body).await?;
	if pack.status != "retired" {
		pack.active = None;
		pack.mapping = None;
		pack.status = "retired".into();
		pack.error.clear();
		pack.record(auth.account.to_hex(), auth.now, "retire");
		state.store.save_pack(state.shop.scope(), &pack).await.map_err(store_error)?;
	}
	Ok(Json(pack.into()))
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::HashSet;
	#[test]
	fn fixed_catalog_has_unique_cores_and_varied_faces() -> Result<(), ApiError> {
		let lines = definitions()?;
		let mut ids = HashSet::new();
		for line in lines {
			assert!(ids.insert(&line.grant.core_tile_id));
			assert_eq!(line.grant.pass_version, 1);
			assert!(!line.attributes.contains("1 dots"));
			assert!(!line.attributes.contains("none emblem"));
			assert_eq!(line.grant.origin, "purchase");
			eprintln!("{} #{} — {}", line.label, line.grant.generation_id, line.attributes);
		}
		let first: HashSet<_> =
			lines.iter().take(15).map(|line| &line.grant.character_id).collect();
		assert_eq!(first.len(), 15);
		assert_eq!(build_catalog()?, lines);
		Ok(())
	}
}
