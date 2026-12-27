use dioxus::prelude::*;
use serde_json::Value;

mod access;
use access::AccessPanel;
mod catalog;
mod editor;
mod ledger;
mod packs;
mod pass;

use catalog::Characters;
use editor::CharacterEdit;
use ledger::Tiles;
use pass::PassPanel;

#[derive(Clone, PartialEq)]
pub struct Page {
	pub title: String,
	pub active: String,
	pub access: Option<apa_kan_tx::admin::Access>,
	pub flash: Option<String>,
	pub body: Body,
}

#[derive(Clone, PartialEq)]
pub enum Body {
	Access { data: Value },
	Login { error: Option<String> },
	Characters { rows: Value },
	Character { id: String, detail: Value, vocab: Value, preview: Value },
	Tiles { rows: Value, character: String, core: String, tile_type: String },
	Pass { pass: Value },
	Packs { data: Value },
}

fn app(page: Page) -> Element {
	let title = &page.title;
	let active = &page.active;
	let environment = std::env::var("ODODO_ENVIRONMENT").ok().filter(|s| !s.trim().is_empty());
	let environment =
		environment.or_else(|| match std::env::var("APA_KAN_SERVER_URL").as_deref() {
			Ok("https://api.staging.ododo.org") => Some("Staging".into()),
			Ok("https://api.ododo.org") => Some("Production".into()),
			_ => None,
		});
	let permissions = page.access.as_ref().cloned().unwrap_or_default();
	let mut sections = vec![("characters", "Characters")];
	if permissions.tiles {
		sections.push(("tiles", "Issued tiles"))
	}
	sections.push(("pass", "Pass version"));
	if permissions.admin {
		sections.push(("packs", "Packs"))
	}
	if permissions.manage {
		sections.push(("access", "Access"))
	}
	let assets = match &page.body {
		Body::Access { .. } => Some(("access", include_str!("ui/access.css"))),
		Body::Characters { .. } => Some(("catalog", include_str!("ui/catalog.css"))),
		Body::Character { .. } => Some(("editor", include_str!("ui/editor.css"))),
		Body::Tiles { .. } => Some(("ledger", include_str!("ui/ledger.css"))),
		Body::Packs { .. } => Some(("packs", include_str!("ui/packs.css"))),
		Body::Pass { .. } => Some(("pass", include_str!("ui/pass.css"))),
		Body::Login { .. } => None,
	};
	rsx! {
		head {
			meta { charset: "utf-8" }
			meta { name: "viewport", content: "width=device-width, initial-scale=1" }
			meta { name: "robots", content: "noindex, nofollow" }
			title { "Ododo admin · {title}" }
			link { rel: "icon", href: "/assets/ododo.svg" }
			script { src: "/assets/admin.js" }
			if matches!(active.as_str(),"login"|"access") { script { r#type:"module", src:"/assets/signer.js" } }
			style { dangerous_inner_html: include_str!("ui/admin.css") }
			if let Some((name, css)) = assets {
				style { id:"section-style", dangerous_inner_html: css }
				if name!="access" { script { defer: true, src: "/assets/{name}.js" } }
			}
		}
		body {
			if let Body::Access {data} = &page.body { div { id:"review-session", hidden:true,"data-session":escape_attr(data["csrf"].as_str().unwrap_or_default()) } }
			header {
				a { class: "brand", href: "/", img { src: "/assets/ododo.svg", width: 45, alt: "" } "Ododo" span { "Admin" } }
				div { class: "account",
					if let Some(env) = environment {
						span { class: "env", i {} "{env}" }
					}
					button { id: "theme", "aria-label": "Dark mode", title: "Toggle dark mode",
						{icon("moon",20)} {icon("sun",20)}
					}
					if page.access.is_some() {
						a { class: "exit", href: "/logout", {icon("exit",19)} "Sign out" }
						button { id: "menu", "aria-expanded": "false", "aria-controls": "navigation", "aria-label": "Menu", {icon("menu",24)} }
					}
				}
				if page.access.is_some() {
					nav { id: "navigation", "aria-label": "Admin",
						for (section, label) in sections {
							a { href: "/{section}", class: if section == active {"active"} else {""},
								"aria-current": if section == active {"page"} else {"false"}, "{label}" }
						}
						a { class: "mobile-exit", href: "/logout", {icon("exit",19)} "Sign out" }
					}
				}
			}
			if let Some(message) = page.flash.as_deref() {
				if let Some(error) = message.strip_prefix('!') {
					p { class: "flash err", role: "alert", "{error}" }
				} else {
					p { class: "flash", role: "status", "{message}" }
				}
			}
			match page.body {
				Body::Access {data} => rsx!{AccessPanel {data}},
				Body::Login { error } => rsx! { Login { error } },
				Body::Characters { rows } => rsx! { Characters { rows,can_create:permissions.create } },
				Body::Character { id, detail, vocab, preview } => rsx! { CharacterEdit { can_edit: permissions.edit_all || permissions.edit.contains(&id),id, detail, vocab, preview } },
				Body::Tiles { rows, character, core, tile_type } => rsx! { Tiles { rows, character, core, tile_type } },
				Body::Packs { data } => rsx! { packs::Packs { data } },
				Body::Pass { pass } => rsx! { PassPanel { pass,can_publish:permissions.publish } },
			}

			div { id: "notice", role: "status" }
		}
	}
}

fn signing_options(login: bool) -> Element {
	rsx! {
		div { id:"signing-options",
			button { id:"use-game", r#type:"button", class:"btn", hidden:true,
				if login { "Continue with Ododo" } else { "Sign with Ododo" }
			}
			label { class:"unlock-choice",
				input { id:"keep-open", r#type:"checkbox" }
				span { if login {"Open Access with signing unlocked for 15 minutes"} else {"Keep signing unlocked for 15 minutes"} }
			}
			p { class:"unlock-help", "Private devices only. Leaving Access locks signing. Each change still needs review." }
		}
	}
}

#[component]
fn Login(error: Option<String>) -> Element {
	rsx! {
		main { class: "login",
			{garden()}
			article {
				div { class: "eyebrow", "Ododo admin" }
				h1 { "Sign in" }
				p { "Use your game account, signing key or a passkey saved here." }
				{signing_options(true)}
				div { id:"saved", hidden:true }
				div { id:"auth-status", role:"status" }
				div { id:"public-id", hidden:true }
				details { id:"setup", class:"linked-key",
					summary { "New to admin? Set up a key" }
					p { "Create your own key and send only your public ID to the person granting access." }
					label { r#for:"display-name", "Public display name (optional)" }
					input { class:"field", id:"display-name", maxlength:"40", autocomplete:"nickname", placeholder:"Name shown to others" }
					button { id:"generate", r#type:"button", class:"btn", "Create a key" }
					div { id:"backup", hidden:true,
						p { "Save these 24 recovery words privately. Anyone with them can use your access." }
						output { id:"words" }
						label { input { r#type:"checkbox", id:"backed" } " I saved my words privately" }
						button { id:"cancel-setup", r#type:"button", "Cancel setup" }
					}
				}
				form { id:"admin-login", method: "post", action: "/login", autocomplete:"off",
					label { class: "keylabel", r#for: "seed_hex", "Admin signing key" }
					div { class: "field inline",
						{icon("key",21)}
						input {
							id: "seed_hex", r#type: "password",
							autocomplete: "off", spellcheck: "false", required: true,
							placeholder: "Signing key or 24 recovery words",
							title: "Use your 64-character key or 24 recovery words", autocapitalize: "none",
						}
						button { r#type: "button", class: "icon-button", id: "reveal", "aria-label": "Show signing key", "aria-pressed": "false", {icon("eye",21)} }
					}
					details { class: "linked-key",
						summary { "Using a linked or recovered key?" }
						label { r#for:"account_id", "Public account ID" }
						input { class:"field", id:"account_id",  autocomplete:"off", spellcheck:"false",
							pattern:"[0-9a-fA-F]{{64}}", placeholder:"64 hexadecimal characters", autocapitalize:"none" }
					}
					if let Some(err) = error {
						p { class: "err", role: "alert", "{err}" }
					}
					label { class:"keylabel", r#for:"storage", "On this browser" }
					select { class:"field", id:"storage",
						option { value:"none","Don’t save my key" }
						option { value:"passkey","Save with a passkey" }
						option { value:"device","Remember on this device" }
					}
					p { class:"storage-note", id:"storage-note", "You’ll need your key again when the session ends." }
					button { class: "btn primary", id:"login-submit", disabled:true, "Sign in" {icon("arrow",19)} }
				}
				div { class: "safety", {icon("lock",19)}
					span { "Your key stays in this browser. Signing in with a new key registers a public ID. An administrator must grant access separately." }
				}
			}
		}
	}
}

fn garden() -> Element {
	let spots = [
		("captain", 50, 10.6),
		("tiblone", 78, 22.1),
		("hartish", 78, 77.9),
		("westerlit", 22, 77.9),
		("tissen", 11, 50.0),
		("tellbrok", 66, 50.0),
		("magrenedl", 38, 38.5),
		("nocunist", 50, 66.3),
	];
	rsx! {
		div { class: "garden", "aria-hidden": "true",
			svg { width: "100%", view_box: "-340 -340 680 680",
				for i in 0..8 {
					circle { cx: 145, r: 145, fill: "none", stroke: "var(--line)", stroke_width: 2.1, transform: "rotate({i*45}) rotate(22.5)" }
				}
				for i in 0..8 {
					g { transform: "rotate({i*45})",
						for radius in [268,111,205] {
							circle { cx: radius, r: 8.5, stroke: "var(--line)", fill: "var(--bg)", stroke_width: 2.4,
								transform: if radius == 205 {"rotate(22.5)"} else {"rotate(0)"}
							}
						}
					}
				}
				circle { r: 34, fill: "var(--bg)", stroke: "var(--teal)", stroke_width: 2 }
				circle { r: 29, fill: "var(--deep)" }
				circle { r: 7, fill: "#fbc468" }
			}
			for (id,x,y) in spots {
				div { class:"orb", style:"left:{x}%;top:{y}%", img { class: "art", src: "/assets/{id}.png", alt: "" } }
			}
		}
	}
}

fn medal(id: &str, has_image: bool, size: u16) -> Element {
	let hero = size >= 200;
	let id = crate::urlencoding_lite(id);
	rsx! {
		span { class:"medal", style:"width:{size}px",
			svg { view_box: "-160 -160 320 320", "aria-hidden":"true", fill:"none",
				circle { r: 145, stroke: "var(--rule)", stroke_width: 2 }
				if hero {
					for i in 0..64 {
						path { d: if i%4 == 0 {"M0 -140v7"} else {"M0 -140v3"}, stroke:"var(--line)", transform:"rotate({i as f64 * 5.625})" }
					}
				}
				circle { r: 130, stroke: "var(--line)", stroke_width: 2 }
				for i in 0..4 {
					path { d:"M0 -154L6 -145 0 -136 -6 -145Z", fill: if hero {"var(--gold)"} else {"var(--line)"},
						stroke:"var(--bg)", stroke_width:2, transform:"rotate({i*90})" }
				}
			}
			if has_image {
				img { class:"art", src:"/proxy/characters/{id}/image", alt:"", loading: "lazy" }
			} else {
				span { class:"placeholder", {icon("image",24)} span { class:"sr-only", "No image" } }
			}
		}
	}
}

fn icon(name: &str, size: u16) -> Element {
	let d = match name {
		"tree" => "M10 3h4v4h-4zM12 7v5M5 17v-5h14v5M3 17h4v4H3zM17 17h4v4h-4z",
		"shield"=>"M3.5 5l8.5-3 8.5 3v6c0 5-4 9-8.5 11-4.5-2-8.5-6-8.5-11zM8 12l3 3 5-6",
		"person"=>"M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M5 21v-2a7 6 0 0 1 14 0v2",
        "right" => "M9 5l7 7-7 7",
        "left" => "M15 5l-7 7 7 7",
        "arrow" => "M3 12h17M13 5l7 7-7 7",
        "back" => "M21 12H4m7-7-7 7 7 7",
        "more" => "M5 9l7 7 7-7",
        "plus" => "M4 12h16M12 4v16",
        "minus" => "M4 12h16",
        "check" => "M4 13l5 5L20 6",
        "search" => "M17 10.5a6.9 6.9 0 1 1-13.8 0 6.9 6.9 0 0 1 13.8 0Zm-2 5 6 6",
        "exit" => "M10 4H4v16h6M9 12h12m-5-5 5 5-5 5",
        "menu" => "M3 7h18M3 12h18M3 17h18",
        "grid" => "M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z",
        "list" => "M3 5h.2M3 12h.2M3 19h.2 M8 5h13M8 12h13M8 19h13",
        "copy" => "M9 8h11v13H9z M15 4V3H4v13h1",
        "sort" => "M4 8l4-4 4 4M8 4v16m4-4 4 4 4-4M16 20V4",
        "filter" => "M3 7h4m4 0h10M3 17h10m4 0h4M11 7a2 2 0 1 0-4 0 2 2 0 1 0 4 0m6 10a2 2 0 1 0-4 0 2 2 0 1 0 4 0",
        "info" => "M22 12a10 10 0 1 0-20 0 10 10 0 1 0 20 0m-10 4v-5m0-3v-.1",
        "globe" => "M22 12a10 10 0 1 0-20 0 10 10 0 1 0 20 0M2 12h20M12 2c-6 4-6 16 0 20 6-4 6-16 0-20Z",
        "eye" => "M1.5 12Q12-4 22.5 12 12 28 1.5 12ZM15.3 12a3.3 3.3 0 1 0-6.6 0 3.3 3.3 0 1 0 6.6 0",
        "upload" => "M12 15V3M6 9l6-6 6 6M4 15v5h16v-5",
        "edit" => "M4 16 16 4q1-1 2 0l2 2q1 1 0 2L8 20l-5 1zM14 6l4 4",
        "lock" => "M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 4v3",
        "clock" => "M22 12a10 10 0 1 0-20 0 10 10 0 1 0 20 0M12 6v6l4 2",
        "key" => "M14 14a6 6 0 1 0-4-4L2 18v4h4v-3h3v-2h2zM16 7h.1",
        "close" => "M5 5l14 14M5 19 19 5",
        "publish" => "M12 15V3M6 9l6-6 6 6M4 15v5h16v-5",
        "image" => "M3 4h18v16H3zM3 17l6-6 5 5 3-3 4 4 M16 9a1.3 1.3 0 1 0 0-.1",
        "moon" => "M21 13a9 9 0 1 1-10-10 8 8 0 0 0 10 10Z",
        "sun" => "M17 12a5 5 0 1 0-10 0 5 5 0 0 0 10 0M12 1v2m0 18v2M1 12h2m18 0h2M4 4l2 2m12 12 2 2M4 20l2-2M18 6l2-2",
        _ => "",
    };
	rsx! { svg { "aria-hidden":"true", width:size, height:size, fill:"none", stroke:"currentColor", stroke_width:1.75, stroke_linejoin:"round", stroke_linecap:"round", view_box:"0 0 24 24", path { d:"{d}" } } }
}

pub fn render(page: Page) -> String {
	let mut vdom = VirtualDom::new_with_props(app, page);
	vdom.rebuild_in_place();
	format!("<!doctype html>\n<html lang=\"en\">\n{}</html>", dioxus_ssr::render(&vdom))
}

// Dioxus SSR 0.6 escapes text nodes, but interpolates dynamic attributes verbatim.
fn escape_attr(raw: &str) -> String {
	raw.replace('&', "&amp;")
		.replace('"', "&quot;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn sign_in_uses_local_assets_and_masked_key() {
		let html = render(Page {
			title: "Sign in".into(),
			active: "login".into(),
			access: None,
			flash: None,
			body: Body::Login { error: Some("Invalid key".into()) },
		});
		assert!(html.contains("Ododo admin · Sign in"));
		assert!(html.contains("/assets/ododo.svg"));
		assert!(html.contains(r#"type="password""#));
		assert!(html.contains(r#"autocomplete="off""#));
		assert!(html.contains(r#"pattern="[0-9a-fA-F]{64}""#));
		assert!(html.contains(r#"role="alert""#));
		assert!(!html.contains("googleapis"));
		assert!(!html.contains("name=\"seed_hex\""));
		assert!(html.contains("/assets/signer.js"));
		assert!(!html.contains("href=\"/logout\""));
	}

	#[test]
	fn pass_only_offers_review_for_a_distinct_draft() {
		for draft in [1, 2] {
			let pass = json!({"draft_version":draft,"published_version":1,"fallback":["faceless"],"tau":0.32});
			let html = render(Page {
				title: "Pass".into(),
				active: "pass".into(),
				access: Some(apa_kan_tx::admin::Access { publish: true, ..Default::default() }),
				flash: None,
				body: Body::Pass { pass },
			});
			assert_eq!(html.contains("action=\"/pass/publish\""), draft == 2);
			assert_eq!(html.contains("id=\"review-pass\""), draft == 2);
			assert_eq!(html.contains("Up to date"), draft == 1);
			assert!(html.contains("faceless"));
		}
	}
}
