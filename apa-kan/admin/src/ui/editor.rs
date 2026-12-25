use dioxus::prelude::*;
use serde_json::Value;

use super::{escape_attr, icon, medal};
use crate::urlencoding_lite;

const GROUPS: [(&str, &str); 4] =
	[("color", "Colors"), ("type", "Ring types"), ("emblem", "Emblems"), ("marks", "Marks")];

#[component]
pub(super) fn CharacterEdit(
	id: String,
	detail: Value,
	vocab: Value,
	preview: Value,
	can_edit: bool,
) -> Element {
	let path_id = urlencoding_lite(&id);
	let name = detail["display_name"].as_str().unwrap_or(&id);
	let has_image = detail["has_image"] == true;
	let draft = detail["draft_version"]
		.as_u64()
		.map(|v| {
			if detail["published_version"] == v {
				format!("Published v{v}")
			} else {
				format!("Draft {v}")
			}
		})
		.unwrap_or_else(|| "Draft".into());
	let entries = vocab.as_array().map(Vec::as_slice).unwrap_or_default();
	let weights = &detail["embedding"];
	// Rows created through the API can exceed the standard editor range.
	let bound = entries
		.iter()
		.map(|entry| weight_for(weights, entry["key"].as_str().unwrap_or("")).abs().ceil())
		.fold(2.0, f32::max);
	rsx! {
		main { class: "edit",
			a { class: "inline crumb", href: "/characters", {icon("back", 18)} "All characters" }
			div { class: "editor-layout",
				{profile(&id, name, has_image,can_edit)}
				section { class: "attributes", "aria-labelledby": "attributes-title",
					div { class: "pheading",
						h2 { id: "attributes-title", "Attributes" }
						span { class: "draft-tag inline", i {} "{draft}" }
					}
					if entries.is_empty() {
						p { class: "explain", role: "alert", "Attributes could not be loaded. Reload to try again." }
					} else {
						form { id: "weights", method: "post", action: "/characters/{path_id}/embedding",
							div { class: "weight-tabs", role: "tablist", "aria-label": "Attribute groups",
								for (group, title) in GROUPS {
									button {
										id: "tab-{group}", r#type: "button", role: "tab",
										"aria-controls": "panel-{group}",
										"aria-selected": if group == "color" { "true" } else { "false" },
										tabindex: if group == "color" { "0" } else { "-1" },
										"{title}"
									}
								}
							}
							p { class: "explain", "Positive weights attract a match. Negative weights discourage it." }
							div { class: "scale", "aria-hidden": "true",
								span { "−{bound}" } span { "0" } span { "+{bound}" }
							}
							for (group, _) in GROUPS {
								div { role: "tabpanel", id: "panel-{group}", "aria-labelledby": "tab-{group}",
									hidden: group != "color",
									for entry in entries.iter().filter(|entry| entry["group"] == group) {
										{slider(entry, weights, bound,can_edit)}
									}
								}
							}
							if can_edit {
								div { class: "editor-save inline",
									span { class: "muted", role: "status", id: "changes" }
									button { r#type: "reset", "Discard" }
									button { class: "btn primary", "Save draft" }
								}
							} else { p { class: "muted", "Read only" } }
						}
					}
				}
				{closest_matches(&id, &preview)}
			}
		}
	}
}

fn profile(id: &str, name: &str, has_image: bool, can_edit: bool) -> Element {
	let attr_name = escape_attr(name);
	let path_id = urlencoding_lite(id);
	let attr_id = escape_attr(id);
	let upload = if has_image { "Replace PNG" } else { "Upload PNG" };
	rsx! {
		div { class: "profile",
			if has_image {
				button { class: "portrait", "data-open": "editor-art", "aria-label": "Enlarge artwork",
					{medal(id, true, 283)}
				}
				dialog { id: "editor-art", "aria-label": "{attr_name} artwork",
					img { class: "large-art", loading: "lazy", src: "/proxy/characters/{path_id}/image", alt: "{attr_name}" }
					button { class: "btn", "data-close": "", "Close" }
				}
			} else {
				div { class: "portrait", {medal(id, false, 283)} }
			}
			div { class: "identity",
				h1 { "{name}" }
				button { class: "inline slug", "data-copy": "{attr_id}", "aria-label": "Copy character ID {attr_id}",
					span { "{id}" } {icon("copy", 15)}
				}
			}
			if can_edit {
				button { class: "edit-name", "data-open": "editor-name", "aria-label": "Edit display name",
					{icon("edit", 19)}
				}
				button { class: "change-art inline", "data-open": "editor-image", {icon("upload", 17)} "{upload}" }
				dialog { id: "editor-name", "aria-labelledby": "editor-name-title",
					form { method: "post", action: "/characters/{path_id}",
						h2 { id: "editor-name-title", "Edit character" }
						label { r#for: "display-name", "Display name" }
						input { class: "field", id: "display-name", name: "display_name", value: "{attr_name}", required: true }
						div { class: "dialog-actions",
							button { r#type: "button", "data-close": "", "Cancel" }
							button { class: "btn primary", "Save name" }
						}
					}
				}
				dialog { id: "editor-image", "aria-labelledby": "editor-image-title",
					form { method: "post", action: "/characters/{path_id}/image", enctype: "multipart/form-data",
						h2 { id: "editor-image-title", "{upload}" }
						label { r#for: "art-file", "PNG file up to 2 MB" }
						input { id: "art-file", r#type: "file", name: "image", accept: "image/png", required: true }
						div { class: "dialog-actions",
							button { r#type: "button", "data-close": "", "Cancel" }
							button { class: "btn primary", "Upload PNG" }
						}
					}
				}
			}
		}
	}
}

fn closest_matches(id: &str, preview: &Value) -> Element {
	let neighbors: Vec<_> = preview
		.as_array()
		.into_iter()
		.flatten()
		.filter(|hit| hit["character_id"] != id)
		.collect();
	rsx! {
		section { class: "near", "aria-labelledby": "matches-title",
			div { class: "pheading",
				h3 { id: "matches-title", "Closest matches" }
				button { class: "inline small muted", "data-open": "editor-matches",
					"aria-label": "About cosine similarity", "Cosine" {icon("info", 15)}
				}
			}
			dialog { id: "editor-matches", "aria-label": "Cosine similarity",
				h2 { "Cosine similarity" }
				p { "Scores compare saved draft attributes. A score of 1 means two characters have the same mix of weights. Save your draft to refresh the matches." }
				button { class: "btn", "data-close": "", "Close" }
			}
			if neighbors.is_empty() {
				p { "No matches in the saved draft." }
			}
			for hit in neighbors {
				{
					let cid = hit["character_id"].as_str().unwrap_or("");
					let label = hit["display_name"].as_str().unwrap_or(cid);
					let cid = urlencoding_lite(cid);
					let score = hit["cosine"].as_f64().unwrap_or_default();
					let value = format!("{score:.3}");
					let percent = 100.0 * score.clamp(0.0, 1.0);
					rsx! {
						a { class: "inline match", href: "/characters/{cid}",
							span { class: "match-art",
								if hit["has_image"] == true {
									img { class: "art", width: 33, height: 33, src: "/proxy/characters/{cid}/image", alt: "" }
								}
							}
							span { class: "spacer", "{label}" }
							span { class: "meter", i { style: "width:{percent}%" } }
							span { class: "slug", "{value}" }
							{icon("right", 15)}
						}
					}
				}
			}
		}
	}
}

// The vocabulary keys are dotted paths into a sparse embedding. Omitted keys are neutral.
fn weight_for(weights: &Value, key: &str) -> f32 {
	key.split('.')
		.fold(weights, |row, field| &row[field])
		.as_f64()
		.unwrap_or_default() as f32
}

fn slider(entry: &Value, weights: &Value, bound: f32, can_edit: bool) -> Element {
	let key = entry["key"].as_str().unwrap_or("");
	let label = entry["label"].as_str().unwrap_or(key);
	let weight = weight_for(weights, key);
	let attr_label = escape_attr(label);
	let key = escape_attr(key);
	let current = if weight.fract() == 0.0 { format!("{weight:.1}") } else { weight.to_string() };
	// Only the number field is submitted. Editing one slider must not round
	// other attributes (e.g. Faceless has three weights of 0.35).
	rsx! {
		div { class: "weight", "data-key": "{key}",
			label { class: "inline", r#for: "range-{key}",
				if entry["group"] == "color" { i {} }
				"{label}"
			}
			input { disabled: !can_edit,id: "range-{key}", r#type: "range", min: "-{bound}", max: "{bound}", step: "0.01", value: "{current}" }
			div { class: "value inline",
				button { disabled: !can_edit,r#type: "button", "aria-label": "Decrease {attr_label}", "data-step": "-1", {icon("minus", 14)} }
				input { disabled: !can_edit,r#type: "number", "aria-label": "Exact weight for {attr_label}", name: "{key}",
					min: "-{bound}", max: "{bound}", step: "any", required: true, value: "{current}" }
				button { disabled: !can_edit,r#type: "button", "aria-label": "Increase {attr_label}", "data-step": "1", {icon("plus", 14)} }
			}
		}
	}
}
