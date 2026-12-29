use std::fmt::Write;

use apa_kan_core::game::TileColor;
use dioxus::prelude::*;
use serde_json::Value;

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
	rsx! {
		tr {
			td { class: "ledger-id", "#{id}" }
			td { div { class: "inline tile-character",
				button { "data-open": "tile-{id}", aria_label: format!("Enlarge tile {id}, {}", escape_attr(name)), {preview(core, art)} }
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
					{preview(core, art)}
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
			format!("{} {}", r[0].as_str().unwrap_or_default(), r[1].as_str().unwrap_or_default())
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

fn preview(core: &Value, art: Option<&str>) -> Element {
	let rings = core["rings"].as_array().map(Vec::as_slice).unwrap_or_default();
	let count = core["dots"].as_u64().unwrap_or_default().min(3) as i32;
	let emblem = core["emblem"].as_str().unwrap_or("none");
	let ink = "#16312f";
	rsx! {
		span { class: "tile-preview", aria_hidden: "true",
			svg { view_box: "-52 -52 104 104", fill: "none", stroke: "{ink}", stroke_width: "1.5",
				circle { r: "50", fill: "#fffdf6" }
				for (i, ring) in rings.iter().enumerate() {
					{rim(ring, i)}
				}
				if emblem != "none" {
					// Same 192-unit cap as the game. Mask the continuous ledger
					// rings below it, leaving the portrait clear.
					g { transform: "translate(0 -50) scale(.52)", stroke: "none", fill: "{ink}",
						path { d: "M-46 14C-42.78 8 -33.12 -22 0 -22C33.12 -22 42.78 8 46 14L50 18L31 46H-31L-50 18Z", fill: "#fffdf6" }
						path { d: "M-46 14C-42.78 8 -33.12 -22 0 -22C33.12 -22 42.78 8 46 14", fill: "none", stroke: "{ink}", stroke_width: "4", stroke_linecap: "round" }
						match emblem {
							"rosette" => rsx! {
								g { transform: "translate(0 10) scale(1.31 1.09)",
									for i in 0..8 {
										path { transform: "rotate({i*45})", fill_rule: "evenodd", d: "M0 -4C-12 -27 12 -27 0 -4Z M0 -11Q-3 -16 0 -18Q3 -16 0 -11Z" }
									}
									circle { r: "3" }
								}
							},
							"crescent" => rsx! {
								g { transform: "translate(0 12) scale(1.29 1.26)",
									path { d: "M-21 -9Q0 17 21 -9C19 25 -19 25 -21 -9Z" }
									circle { cy: "-7", r: "5.8" }
								}
							},
							"blocker" => rsx! {
								g { transform: "translate(0 10) scale(1.26 .99)",
									path { fill_rule: "evenodd", d: "M0 -23Q7 -8 22 0Q7 8 0 23Q-7 8 -22 0Q-7 -8 0 -23Z M0 -13Q5 -5 13 0Q5 5 0 13Q-5 5 -13 0Q-5 -5 0 -13Z" }
									path { stroke: "{ink}", stroke_width: "4", d:"M0 -14V14M-14 0H14" }
								}
							},
							"zs" => rsx! {
								g { transform: "translate(0 9) scale(1.7056 1.15)",
									path { fill: "none", stroke: "{ink}", stroke_width: "3.2", stroke_linecap: "round", stroke_linejoin: "round", d: "M1 -17L4 -12L-6.5 -15L5 -6L-5 -9L0 0V15M-7 0H7M-16 7Q0 1 16 7L0 18Z" }
									path { class: "fan-ribs", fill: "none", stroke: "{ink}", stroke_width: "2.4", d: "M-9 5L0 18L9 5" }
									circle { cy: "18", r: "3" }
								}
							},
							_ => rsx! {},
						}
					}
				}
				for i in 0..count {
					g { transform: "rotate({(2*i-count+1)*10}) translate(0 36)", stroke: "none", fill: "{ink}",
						circle { r: "6.5", fill: "#fffdf6" }
						if core["capture"] == "triangle" {
							path { d: "M0 -5L5 4H-5Z" }
						} else { circle { r: "4" } }
					}
				}
			}
			if let Some(ch) = art {
				img { src: format!("/proxy/characters/{}/image", urlencoding_lite(ch)), alt: "" }
			}
		}
	}
}

// Draw the issued core in its original ring order. Tile type IDs canonicalize that order away.
fn rim(ring: &Value, i: usize) -> Element {
	let kind = ring[1].as_str().unwrap_or_default();
	let Ok(color) = TileColor::parse(ring[0].as_str().unwrap_or_default()) else { return rsx! {} };
	let [r, g, b] = color.rgb().map(|v| (v * 255.).round() as u8);
	let stroke = format!("rgb({r},{g},{b})");
	let radius = 45. - 6.8 * i as f64;
	match kind {
		"zag" | "braid" => {
			let mut points = String::new();
			let samples = if kind == "zag" { 32 } else { 80 };
			for j in 0..samples {
				let t = j as f64 * std::f64::consts::TAU / samples as f64;
				let distance = if kind == "zag" {
					radius + if j % 2 == 0 { 2.1 } else { -2.1 }
				} else {
					radius + 2.3 * (8. * t).cos()
				};
				let _ = write!(points, "{:.1},{:.1} ", distance * t.cos(), distance * t.sin());
			}
			rsx! { polygon { points, stroke, stroke_width: "3", stroke_linejoin: "round" } }
		}
		"bead" => rsx! {
			circle { r: "{radius}", stroke: "{stroke}", stroke_width: "2" }
			circle { r: "{radius}", stroke, stroke_width: "5", stroke_linecap: "round", stroke_dasharray: format!("0.1 {}", radius*std::f64::consts::TAU/12.-0.1) }
		},
		_ => rsx! { circle { r: "{radius}", stroke, stroke_width: "4" } },
	}
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use crate::ui::{render, Body, Page};

	#[test]
	fn preview_uses_issued_rings_and_full_ids_and_retains_page_filters() {
		let items: Vec<_> = (1..=8)
			.map(|id| {
				let emblem = ["rosette", "zs", "crescent", "blocker"][id % 4];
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
		assert!(html.contains("orange bead · blue zag · teal braid · 2 triangles · rosette emblem"));
		assert!(html.contains("Carving emblem"));
		assert!(html.contains("fan-ribs"));
		assert!(!html.contains("zs emblem"));
		assert!(html.contains("stroke-dasharray"));
		assert!(html.contains("<polygon"));
		assert!(html.contains("page=3"));
		assert!(html.contains("character=tiblone"));
		assert!(html.contains("order=oldest"));
		assert!(html.contains("Inspect tile 7"));
		assert!(!html.contains("Inspect tile 8"));
	}
}
