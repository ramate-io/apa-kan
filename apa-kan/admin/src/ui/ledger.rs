mod issued;

use apa_kan_core::game::{Tile, TileColor};
use apa_kan_tile_art::{
	eclipse, FaceLayout, RimStyle, RingPalette, CAPTURE_DOWN_IMAGE, LIGHT_MARK, LIGHT_RIM,
	MENU_INNER,
};
use dioxus::prelude::*;
use serde_json::Value;
use std::fmt::Write;

use super::{escape_attr, icon};
use crate::{urlencoding_lite, TILES_PER_PAGE};

#[component]
pub(super) fn Tiles(rows: Value, character: String, core: String, tile_type: String) -> Element {
	let items = rows["items"].as_array().map(Vec::as_slice).unwrap_or_default();
	let characters = rows["characters"].as_array().map(Vec::as_slice).unwrap_or_default();
	let page = rows["page"].as_u64().unwrap_or(1);
	let newest = rows["newest"] != false;
	let order = if newest { "newest" } else { "oldest" };
	let filtered = !(character.is_empty() && core.is_empty() && tile_type.is_empty());
	let page_url = |n: u64| {
		format!(
			"/tiles?order={order}&page={n}&character={}&core_tile={}&tile_type={}",
			urlencoding_lite(&character),
			urlencoding_lite(&core),
			urlencoding_lite(&tile_type)
		)
	};
	let page_size = TILES_PER_PAGE as usize;
	rsx! {
		main { class: "ledger",
			form { method: "get", action: "/tiles",
				div { class: "row",
					h1 { "Issued tiles" }
					label { class: "inline ledger-order",
						{icon("sort", 17)}
						select { name: "order", aria_label: "Sort by issue date",
							option { value: "newest", selected: newest, "Newest first" }
							option { value: "oldest", selected: !newest, "Oldest first" }
						}
					}
				}
				div { class: "ledger-filters",
					select { class: "field", name: "character", aria_label: "Character",
						option { value: "", selected: character.is_empty(), "All characters" }
						if !character.is_empty() && !characters.iter().any(|c| c["character_id"] == character) {
							option { value: escape_attr(&character), selected: true, "{character}" }
						}
						for ch in characters {
							{
								let id = ch["character_id"].as_str().unwrap_or_default();
								let name = ch["display_name"].as_str().unwrap_or(id);
								rsx! { option { value: escape_attr(id), selected: id == character, "{name}" } }
							}
						}
					}
					for (key, label, val) in [("core_tile", "Core tile ID", &core), ("tile_type", "Tile type ID", &tile_type)] {
						label { class: "field inline",
							{icon("search", 19)}
							input { r#type: "search", name: "{key}", placeholder: "{label}", aria_label: "{label}", value: escape_attr(val) }
						}
					}
					button { class: "btn primary", {icon("filter", 18)} "Filter" }
				}
			}
			if filtered {
				a { class: "ledger-clear", href: "/tiles", "Clear filters" }
			}
			if items.is_empty() {
				p { class: "ledger-empty", if filtered { "No tiles match these filters." } else { "No issued tiles on this page." } }
			} else {
				table { aria_label: "Issued tiles",
					thead { tr {
						for label in ["Issued ID", "Character", "Core tile", "Tile type", "Pass"] {
							th { scope: "col", "{label}" }
						}
						th { scope: "col", span { class: "sr-only", "Details" } }
					} }
					tbody {
						for tile in items.iter().take(page_size) {
							{tile_row(tile, characters)}
						}
					}
				}
			}
			div { class: "ledger-pager", role: "group", aria_label: "Tile pages",
				if page > 1 {
					a { href: page_url(page-1), {icon("left", 18)} "Previous" }
				}
				span { aria_current: "page", "Page {page}" }
				if items.len() > page_size {
					a { href: page_url(page+1), "Next" {icon("right", 18)} }
				}
			}
		}
	}
}

fn tile_row(tile: &Value, characters: &[Value]) -> Element {
	let id = tile["instance_id"].as_u64().unwrap_or_default();
	let ch = tile["character_id"].as_str().unwrap_or_default();
	let record = characters.iter().find(|c| c["character_id"] == ch);
	let name = record.and_then(|r| r["display_name"].as_str()).unwrap_or(if ch.is_empty() {
		"Unassigned"
	} else {
		ch
	});
	let art = record.filter(|r| r["has_image"] == true).map(|_| ch);
	let version = tile["pass_version"].as_u64().unwrap_or_default();
	let ids = [
		("Core tile", "core_tile", tile["core_tile_id"].as_str().unwrap_or_default()),
		("Tile type", "tile_type", tile["tile_type_id"].as_str().unwrap_or_default()),
	];
	let ch_encoded = urlencoding_lite(ch);
	let core = &tile["core"];
	let summary = tile_description(core);
	let face = issued::tile(core);
	rsx! {
		tr {
			td { class: "ledger-id", "#{id}" }
			td { div { class: "inline tile-character",
				button { "data-open": "tile-{id}", aria_label: format!("Enlarge tile {id}, {}", escape_attr(name)), {preview(face, art, 57.)} }
				if ch.is_empty() { "{name}" } else {
					a { href: "/tiles?character={ch_encoded}", title: format!("Filter by {}", escape_attr(ch)), "{name}" }
				}
			} }
			for (label, key, value) in ids {
				td { class: "ledger-hash",
					if value.is_empty() { "—" } else {
						div { class: "inline",
							a { href: format!("/tiles?{key}={}", urlencoding_lite(value)), title: escape_attr(value),
								aria_label: format!("Filter by {label} ID {}", escape_attr(value)), "{short_id(value)}"
							}
							button { "data-copy": escape_attr(value), aria_label: "Copy {label} ID for tile {id}", {icon("copy", 16)} }
						}
					}
				}
			}
			td { class: "ledger-pass", "v{version}" }
			td { class: "ledger-detail",
				button { "data-open": "tile-{id}", aria_label: "Inspect tile {id}", {icon("right", 18)} }
				dialog { aria_labelledby: "tile-title-{id}", id: "tile-{id}", class: "tile-inspector",
					h2 { id: "tile-title-{id}", "Tile #{id}" }
					{preview(face, art, 230.)}
					h3 { "{name} · v{version}" }
					p { "{summary}" }
					dl {
						for (label, _, value) in ids {
							dt { "{label} ID" }
							dd {
								if value.is_empty() { "Unavailable" } else {
									code { "{value}" }
									button { "data-copy": escape_attr(value), aria_label: "Copy {label} ID", {icon("copy", 16)} }
								}
							}
						}
					}
					div { class: "dialog-actions",
						if !ch.is_empty() { a { class: "btn", href: "/characters/{ch_encoded}", "Character" } }
						button { class: "btn primary", "data-close": "", "Close" }
					}
				}
			}
		}
	}
}

fn short_id(id: &str) -> String {
	if id.len() <= 12 || !id.is_ascii() {
		id.into()
	} else {
		format!("{}…{}", &id[..6], &id[id.len() - 4..])
	}
}

fn tile_description(core: &Value) -> String {
	let Some(rings) = core["rings"].as_array() else { return "Ring details unavailable.".into() };
	let mut parts: Vec<_> = rings
		.iter()
		.map(|r| {
			let slot = r[0].as_str().unwrap_or_default();
			let ink = TileColor::parse(slot)
				.map(|color| RingPalette::default().name(color))
				.unwrap_or(slot);
			format!("{} {}", ink, r[1].as_str().unwrap_or_default())
		})
		.collect();
	let n = core["dots"].as_u64().unwrap_or_default();
	let mark = core["capture"].as_str().unwrap_or_default();
	parts.push(format!("{n} {mark}{}", if n == 1 { "" } else { "s" }));
	if let Some(emblem) = core["emblem"].as_str().filter(|e| *e != "none") {
		let name = if emblem == "zs" {
			apa_kan_core::game::Emblem::TwoZagZs.display_name()
		} else {
			emblem
		};
		parts.push(format!("{name} emblem"));
	}
	parts.join(" · ")
}

fn preview(tile: Option<Tile>, art: Option<&str>, diameter: f32) -> Element {
	let Some(tile) = tile else {
		return rsx! { span { class: "tile-placeholder", aria_hidden: "true", "—" } };
	};
	let layout = FaceLayout::menu(true, RimStyle::default(), diameter);
	let face = layout.plan(tile, [0., 0.], MENU_INNER, CAPTURE_DOWN_IMAGE);
	let radius = layout.radius;
	let size = radius * 2.;
	let height = if face.cap.is_some() { size * (1. + eclipse::RISE) } else { size };
	let border = rgb(LIGHT_RIM);
	let mark = rgb(LIGHT_MARK);
	let portrait = face.rim.portrait_radius;
	// Keep the authenticated, replaceable portrait centered on the circular
	// face. The extra space for an emblem is entirely above the circle.
	let portrait_style = format!(
		"width:{}%;bottom:{}%",
		100. * portrait / radius,
		100. * (radius - portrait) / height
	);
	rsx! {
		span { class: "tile-preview", aria_hidden: "true",
			svg {
				view_box: format!("{} {} {size} {height}", -radius, radius - height),
				stroke_linecap: "round", stroke_linejoin: "round",
				circle { r: "{radius}", fill: "{border}" }
				circle { r: "{MENU_INNER}", fill: "white" }
				for line in &face.rim.strokes {
					polyline {
						points: points(&line.points), stroke: rgb(RingPalette::default().rgb(line.color)),
						stroke_width: "{line.width}", fill: "none"
					}
				}
				for (color, tris) in &face.rim.beads {
					path { d: mesh(tris), fill: rgb(RingPalette::default().rgb(*color)) }
				}
				for polygon in &face.marks {
					polygon { points: points(polygon), fill: "{mark}" }
				}
				if let Some(cap) = &face.cap {
					polygon { points: points(&cap.backing), fill: "white" }
					polyline { points: points(&cap.border), stroke: "{border}", stroke_width: "{cap.width}", fill: "none" }
					path { d: mesh(&cap.ink), fill: "{border}" }
				}
			}
			if let Some(ch) = art {
				img { src: format!("/proxy/characters/{}/image", urlencoding_lite(ch)), alt: "", style: portrait_style }
			}
		}
	}
}

fn rgb([r, g, b]: [u8; 3]) -> String {
	format!("#{r:02x}{g:02x}{b:02x}")
}

fn points<T: std::fmt::Display>(vertices: &[[T; 2]]) -> String {
	let mut result = String::new();
	for [x, y] in vertices {
		let _ = write!(result, "{x:.2},{y:.2} ");
	}
	result
}

// Paint the entire mesh in one nonzero-fill path. Consistent winding keeps
// overlapping stroke joins opaque and prevents hairlines between triangles.
fn mesh(triangles: &[[[f32; 2]; 3]]) -> String {
	let mut path = String::new();
	for &[a, b, c] in triangles {
		let cross = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
		let [b, c] = if cross < 0. { [c, b] } else { [b, c] };
		let _ = write!(
			path,
			"M{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}Z",
			a[0], a[1], b[0], b[1], c[0], c[1]
		);
	}
	path
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use crate::ui::{render, Body, Page};

	#[test]
	fn preview_uses_issued_rings_and_full_ids_and_retains_page_filters() {
		let items: Vec<_> = (1..=8)
			.map(|id| {
				let emblem = ["crescent", "zs", "blocker", "rosette", "none"][(id - 1) % 5];
				json!({
					"instance_id": id, "character_id": "tiblone", "core_tile_id": "abcdef0123456789",
					"tile_type_id": "abcd000011112222", "pass_version": 1,
					"core": { "rings": [["orange","bead"], ["blue","zag"], ["teal","braid"]],
						"emblem":emblem, "dots":2, "capture":"triangle" }
				})
			})
			.collect();
		let html = render(Page {
			title: "Issued tiles".into(),
			active: "tiles".into(),
			access: Some(apa_kan_tx::admin::Access { tiles: true, ..Default::default() }),
			flash: None,
			body: Body::Tiles {
				rows: json!({
					"items": items, "page": 2, "newest": false,
					"characters": [{ "character_id":"tiblone", "display_name":"Tiblone", "has_image":true }]
				}),
				character: "tiblone".into(),
				core: "abcdef0123456789".into(),
				tile_type: r#"quoted "identifier""#.into(),
			},
		});
		assert!(!html.contains(r#"value="quoted "identifier""#));
		assert!(html.contains("abcdef…6789"));
		assert!(html.contains(r#"data-copy="abcdef0123456789""#));
		assert!(html.contains("/proxy/characters/tiblone/image"));
		assert!(html.contains("gold bead · lapis zag · sky braid · 2 triangles · rosette emblem"));
		assert!(html.contains("Carving emblem"));
		// Both the thumbnail and inspector reserve headroom only for emblems.
		assert_eq!(html.matches("-96 -120 192 216").count(), 12);
		assert_eq!(html.matches("-96 -96 192 192").count(), 2);
		assert!(!html.contains("zs emblem"));
		assert!(html.contains("<polyline"));
		assert!(html.contains("#ffc800"));
		assert!(html.contains("<polygon"));
		assert!(html.contains("page=3"));
		assert!(html.contains("character=tiblone"));
		assert!(html.contains("order=oldest"));
		assert!(html.contains("Inspect tile 7"));
		assert!(!html.contains("Inspect tile 8"));
	}
}
