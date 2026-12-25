use dioxus::prelude::*;
use serde_json::Value;

use super::{icon, medal};

#[component]
pub(super) fn Characters(rows: Value, can_create: bool) -> Element {
	let characters = rows.as_array().map(Vec::as_slice).unwrap_or_default();
	rsx! {
		main { class: "catalog",
			div { class: "row",
				h1 { "Characters" }
				if can_create {
					button { class: "btn primary", "data-open": "add-character", "aria-label": "Add character", "aria-haspopup": "dialog",
						{icon("plus", 18)}
						span { "Add" span { class: "catalog-long", " character" } }
					}
				}
			}
			if characters.is_empty() {
				p { class: "catalog-empty", if can_create {"Add your first character to start the library."} else {"The library is empty."} }
			} else {
				div { class: "catalog-bar",
					label { class: "catalog-search",
						{icon("search", 21)}
						span { class: "sr-only", "Search by name or ID" }
						input {
							id: "character-search", r#type: "search", placeholder: "Search by name or ID",
							autocomplete: "off", spellcheck: "false",
						}
					}
					button {
						id: "catalog-toggle", "aria-expanded": "false", "aria-controls": "catalog-options",
						"aria-label": "Sort and view options", {icon("filter", 22)}
					}
					div { id: "catalog-options",
						label {
							{icon("sort", 17)}
							span { class: "sr-only", "Sort characters" }
							select { id: "character-sort",
								option { value: "newest", "Newest first" }
								option { value: "az", "Name A–Z" }
								option { value: "za", "Name Z–A" }
								option { value: "id", "Character ID" }
							}
						}
						div { role: "group", "aria-label": "Library view",
							button { id: "character-grid", "aria-label": "Grid view", "aria-pressed": "true",
								{icon("grid", 18)}
							}
							button { id: "character-list", "aria-label": "List view", "aria-pressed": "false",
								{icon("list", 21)}
							}
						}
					}
				}
				div { class: "collection",
					for ch in characters {
						{
							let id = ch["character_id"].as_str().unwrap_or_default();
							let name = ch["display_name"].as_str().unwrap_or(id);
							let created = ch["created_at_unix"].as_i64().unwrap_or_default();
							rsx! {
								a {
									href: "/characters/{id}", "data-created": "{created}",
									{medal(id, ch["has_image"] == true, 162)}
									h2 { "{name}" }
									span { class: "slug", "{id}" }
								}
							}
						}
					}
				}
				div { id: "catalog-no-results", class: "catalog-empty", hidden: true,
					p { "No characters match your search." }
					button { class: "btn", "Clear search" }
				}
				div { class: "catalog-footer",
					span { role: "status", "aria-atomic": "true" }
					div { role: "group", "aria-label": "Character pages", hidden: true,
						button { "aria-label": "Previous page", {icon("left", 17)} }
						div { id: "catalog-pages" }
						button { "aria-label": "Next page", {icon("right", 17)} }
					}
				}
			}
			if can_create {
				dialog { id: "add-character", "aria-labelledby": "add-character-title",
					h2 { id: "add-character-title", "Add character" }
					form { method: "post", action: "/characters",
						label { "Display name"
							input { class: "field", name: "display_name", required: true, autofocus: true,
								pattern: r".*\S.*", title: "Enter a display name" }
						}
						label { "Character ID"
							input { class: "field", name: "character_id", required: true, autocomplete: "off",
								pattern: r"[a-z][a-z0-9\-]*", "aria-describedby": "character-id-help",
								spellcheck: "false", autocapitalize: "off", placeholder: "waking-rose" }
						}
						p { id: "character-id-help", class: "small",
							"Start with a lowercase letter. Use lowercase letters, numbers and hyphens."
						}
						div { class: "dialog-actions",
							button { r#type: "button", class: "btn", "data-close": "", "Cancel" }
							button { class: "btn primary", "Create character" }
						}
					}
				}
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn empty_catalog_still_offers_creation() {
		let rows = json!([]);
		let html = dioxus_ssr::render_element(rsx! { Characters { rows,can_create:true } });
		assert!(html.contains("Add your first character"));
		assert!(html.contains(r#"action="/characters""#));
		assert!(html.contains(r#"name="character_id""#));
		assert!(html.contains(r#"name="display_name""#));
	}

	#[test]
	fn character_without_art_is_searchable_and_editable() {
		let rows = json!([{
			"character_id": "new-face", "display_name": "New <Face>",
			"created_at_unix": 123, "has_image": false
		}]);
		let html = dioxus_ssr::render_element(rsx! { Characters { rows,can_create:true } });
		assert!(html.contains(r#"id="character-search""#));
		assert!(html.contains(r#"href="/characters/new-face""#));
		assert!(html.contains(r#"data-created="123""#));
		assert!(html.contains("New &lt;Face&gt;"));
		assert!(!html.contains("/proxy/characters/new-face/image"));
	}
}
