use super::icon;
use dioxus::prelude::*;
use serde_json::Value;

fn orbit(version: Option<u64>, label: &str, draft: bool) -> Element {
	let text = version.map(|v| format!("v{v}")).unwrap_or_else(|| "—".into());
	let font = if text.len() > 4 {
		36
	} else if text.len() > 3 {
		51
	} else {
		68
	};
	rsx! {
		div { class: if draft {"orbit draft"} else {"orbit"},
			svg { view_box:"-225 -225 450 450", width:"100%", fill:"none", stroke:"currentColor", stroke_width:3,
				for i in 0..8 {
					circle { cx:99, r:99, transform:"rotate({i*45} 0 0) rotate(22.5)" }
				}
				for i in 0..8 {
					circle { cx:183, r:9, fill:"var(--bg)", transform:"rotate({i*45})" }
				}
				circle { r:84, fill:"var(--bg)" }
				text { y: "{font*3/10}", stroke:"none", fill:"var(--ink)", font_size:font, text_anchor:"middle", font_family:"SerifDisplay", "{text}" }
			}
			span { class: if draft {"state amber"} else {"state"}, i {} "{label}" }
		}
	}
}

#[component]
pub(super) fn PassPanel(pass: Value, can_publish: bool) -> Element {
	let draft = pass["draft_version"].as_u64().unwrap_or_default();
	let published = pass["published_version"].as_u64();
	let pending = Some(draft) != published;
	let tau = pass["tau"].as_f64().unwrap_or_default() as f32;
	let fallback = pass["fallback"].as_array().map(Vec::as_slice).unwrap_or_default();
	rsx! {
		main { class:"versions",
			div { class: "row", h1 { "Pass version" } }
			div { class:"pass-split",
				section {
					div { class:"versionspic",
						{orbit(published, if published.is_some() {"Published"} else {"Unpublished"}, false)}
						if pending {
							{icon("arrow",38)}
							{orbit(Some(draft), "Draft", true)}
						}
					}
					div { class:"publish",
						if pending && !can_publish {
							h2 { "Draft {draft}" }
							p { "Only a publisher or administrator can publish this draft." }
						} else if pending {
							h2 { "Publish draft {draft}" }
							p { "New tiles will use version {draft}. Previously issued tiles will keep their original version." }
							button { id:"review", class:"btn primary", "data-open":"review-pass", "aria-haspopup":"dialog",
								"Review & publish" {icon("arrow",19)}
							}
							p { id:"save-first", hidden:true, "Save or reset the threshold before publishing." }
							dialog { id:"review-pass", "aria-labelledby":"review-title",
								h2 { id:"review-title", "Publish version {draft}?" }
								p { "The saved draft will apply to future tiles. Existing tiles will keep their versions." }
								p { strong { "Minimum similarity " } "{tau}" }
								form { method:"post", action:"/pass/publish", class:"dialog-actions",
									input { r#type:"hidden", name:"version", value:"{draft}" }
									input { r#type:"hidden", name:"tau", value:"{tau}" }
									button { r#type:"button", class:"btn", "data-close":"", autofocus:true, "Cancel" }
									button { class:"btn primary", "Publish draft" }
								}
							}
						} else {
							h2 { "Up to date" }
							p { "New tiles use version {draft}. Saving changes to attributes or the match threshold starts a new draft." }
						}
					}
				}
				article {
					div { class:"eyebrow", if pending { "Draft {draft}" } else { "Published version {draft}" } }
					h2 { "Match threshold" }
					p { "A character qualifies when its similarity score meets or exceeds this value." }
					if can_publish {
						form { id:"config", method:"post", action:"/pass/config",
							div { class:"tau",
								label { r#for:"tau", "Minimum similarity (τ)" }
								div { class:"tau-number",
									button { r#type:"button", id:"lower", "aria-label":"Decrease threshold", {icon("minus",16)} }
									input { id:"tau", name:"tau", r#type:"number", required:true, min:0, max:1, step:"0.01", value:"{tau}" }
									button { r#type:"button", id:"raise", "aria-label":"Increase threshold", {icon("plus",16)} }
								}
							}
							input { id:"range", r#type:"range", min:0, max:1, step:"0.01", value:"{tau}", "aria-label":"Match threshold" }
							div { class:"extremes", span { "0 · Broader" } span { "1 · Stricter" } }
							div { class:"end",
								button { r#type:"reset", id:"undo", hidden:true, "Reset" }
								button { class:"btn", "Save threshold" }
							}
						}
					} else { p { strong { "Minimum similarity (τ) {tau}" } } }
					div { class:"fallback",
						h3 { "Fallback characters" }
						p { "Used when no character meets the threshold." }
						div { class:"fallbacks",
							if fallback.is_empty() { "None configured" }
							for entry in fallback {
								if let Some(id) = entry.as_str() {
									a { class:"inline", href:format!("/characters/{}",crate::urlencoding_lite(id)),
										if pass["catalog"][id]["has_image"] == true {
											img { class:"art", width:34, height:34, alt:"", src:format!("/proxy/characters/{}/image",crate::urlencoding_lite(id)) }
										} else {
											span { class:"empty" }
										}
										{pass["catalog"][id]["display_name"].as_str().unwrap_or(id)}
									}
								}
							}
						}
					}
				}
			}
		}
	}
}
