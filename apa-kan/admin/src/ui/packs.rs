use std::collections::{BTreeMap, BTreeSet};

use dioxus::prelude::*;
use serde_json::Value;

use super::{escape_attr, icon};

fn s(v: &Value) -> &str {
	v.as_str().unwrap_or_default()
}
fn rows(v: &Value) -> &[Value] {
	v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn n(v: &Value) -> u64 {
	v.as_u64().unwrap_or_default()
}
fn count(offer: &Value) -> u64 {
	rows(&offer["items"]).iter().map(|i| n(&i["quantity"])).sum()
}
fn usd(offer: &Value) -> String {
	let cents = offer["cents"].as_u64().unwrap_or(299);
	format!("{}.{:02}", cents / 100, cents % 100)
}
fn id(line: &Value) -> &str {
	s(&line["grant"]["core_tile_id"])
}
fn art(line: &Value) -> &str {
	s(&line["grant"]["character_id"])
}
fn image_src(id: &str) -> String {
	if id.is_empty() || id == "faceless" {
		return "/assets/ododo.svg".into();
	}
	format!("/proxy/characters/{}/image", crate::urlencoding_lite(id))
}
fn portrait(id: &str) -> Element {
	rsx! { img { class:"pack-art", src:image_src(id), alt:"", loading:"lazy" } }
}
fn mode(data: &Value) -> Element {
	let live = data["mode"] == "live";
	let environment = s(&data["environment"]);
	let label = match s(&data["mode"]) {
		"live" => "LIVE · real charges",
		"sandbox" => "SANDBOX · test payments",
		"mock" => "SANDBOX · local simulation",
		_ => "Payments unavailable",
	};
	rsx! {
		div { class:if live {"pack-mode live"} else {"pack-mode"},
			strong { "{environment} · {label}" }
			if data["enabled"] != true { span { "New purchases paused" } }
		}
	}
}
fn status(pack: &Value) -> Element {
	let state = match s(&pack["status"]) {
		"publishing" => "Publishing",
		"published" => "Published",
		"failed" => "Publication failed",
		"retired" => "Retired",
		_ => "Draft",
	};
	let active = &pack["active"];
	let revision = n(&active["revision"]);
	rsx! {
		div { class:"pack-status",
			span { class:if state=="Published" {"state"} else {"state amber"}, "{state}" }
			if count(&pack["draft"]) == 0 { span { "Incomplete" } }
			if pack["draft"]["demo"] == true { span { "Demo" } }
			if !active.is_null() {
				span { "Shop v{revision} · ${usd(active)}" }
				if active["revision"] != pack["draft"]["revision"] { span { "Unpublished changes" } }
			}
		}
		if let Some(message) = pack["error"].as_str().filter(|x| !x.is_empty()) {
			p { class:"err", role:"alert", "{message}" }
		}
	}
}
fn list(data: &Value) -> Element {
	rsx! {
		div { class:"row", h1 { "Packs" } a { class:"btn primary", href:"/packs?view=new", {icon("plus",18)} "New pack" } }
		p { "Save a draft first. Review the exact contents and price before making it available in Shop." }
		div { class:"pack-list",
			for pack in rows(&data["packs"]) {
				{
					let offer = &pack["draft"];
					let sku = s(&offer["sku"]);
					let name = s(&offer["name"]);
					rsx!{
						a { class:"pack-row", href:"/packs?sku={sku}",
							{portrait(s(&offer["art"]))}
							div { class:"pack-name", span { class:"slug", "{sku}" } h3 { "{name}" } }
							div { class:"pack-cost", strong { "${usd(offer)}" } p { "{count(offer)} tiles" } }
							div { class:"pack-badges", {status(pack)} }
							{icon("right",21)}
						}
					}
				}
			}
		}
	}
}

fn line_info(line: &Value) -> Element {
	let label = s(&line["label"]);
	let attributes = s(&line["attributes"]);
	rsx! {
		{portrait(art(line))}
		div { class:"pack-name", strong { "{label}" } p { class:"small", "{attributes}" } }
	}
}

fn preview(offer: &Value, demo: bool) -> Element {
	let name = s(&offer["name"]);
	let description = s(&offer["description"]);
	let price = usd(offer);
	let total = count(offer);
	rsx! {
		article { class:"pack-preview",
			{portrait(s(&offer["art"]))}
			div { class:"eyebrow", "Shop preview" }
			h2 { class:"preview-name", "{name}" }
			p { class:"preview-copy", "{description}" }
			div { class:"pack-sum", strong { class:"preview-total", "{total} tiles" } strong { class:"preview-usd", "${price} USD" } }
			div { class:"preview-lines",
				for line in rows(&offer["items"]) {
					div { class:"pack-line", {line_info(line)} strong { {format!("×{}",n(&line["quantity"]))} } }
				}
			}
			p { class:"small preview-use", if demo { "Demo tiles stay in the sandbox and cannot enter a match." } else { "Players can swap each owned copy into their 27-tile deck for online Head-to-Head. Starter tiles are preserved. Trading is unavailable." } }
		}
	}
}

fn editor(data: &Value) -> Element {
	let pack = &data["selected"];
	let offer = &pack["draft"];
	let new = matches!(s(&data["view"]), "new" | "clone");
	let sku = if new { "" } else { s(&offer["sku"]) };
	let demo = if new { s(&data["mode"]) == "mock" } else { offer["demo"] == true };
	let version = if new { 0 } else { n(&pack["version"]) };
	let csrf = s(&data["csrf"]);
	let position = offer["position"].as_i64().unwrap_or(0);
	let tiles = rows(&data["tiles"]);
	let pictures = tiles
		.iter()
		.filter(|i| !matches!(art(i), "" | "faceless"))
		.map(|i| (art(i), s(&i["label"])))
		.collect::<BTreeMap<_, _>>();
	let name = escape_attr(s(&offer["name"]));
	rsx! {
		div { class:"row", h1 { if new { "New pack" } else { "Edit draft" } } }
		form { id:"pack-editor", method:"post", action:"/packs", class:"pack-layout",
			input { r#type:"hidden", name:"expected", value:"{version}" }
			input { r#type:"hidden", name:"csrf", value:"{csrf}" }
			if data["mode"]!="sandbox" {
				input { r#type:"hidden", name:"demo", value:if demo {"true"} else {"false"} }
			}
			div { class:"pack-fields",
				div { class:"pack-pair",
					label { "SKU" input { class:"field", name:"sku", value:"{sku}", required:true, readonly:!new, maxlength:64, pattern:"[a-z][a-z0-9\\-]*", placeholder:"garden-pack" } }
					label { "Display name" input { class:"field", name:"name", value:"{name}", required:true, maxlength:100 } }
				}
				if data["mode"]=="sandbox" {
					label { "Staging use"
						select { class:"field", name:"demo",
							option { value:"false", selected:!demo, "Playable on staging only" }
							option { value:"true", selected:demo, "Demo · preview only" }
						}
					}
				}
				label { "Description" textarea { class:"field", name:"description", rows:3, maxlength:500, {s(&offer["description"])} } }
				div { class:"pack-pair",
					label { "Artwork"
						select { class:"field", name:"art",
							option { value:"", "Ododo mark" }
							for (id,label) in pictures {
								option { value:"{id}", selected:s(&offer["art"])==id, "{label}" }
							}
						}
					}
					label { "Shop position" input { class:"field", name:"position", r#type:"number", step:1, required:true, value:"{position}" } }
				}
				div { class:"pack-price",
					label { "Full pack price (USD)"
						input { class:"field", name:"price", required:true, inputmode:"decimal", pattern:r"[0-9]+(\.[0-9]{{1,2}})?", value:usd(offer) }
					}
					div { class:"pack-tools", for preset in ["2.99","4.99","9.99"] {
						button { r#type:"button", class:"btn", "data-price":preset, "${preset}" }
					} }
				}
				h2 { "Exact contents" }
				p { "Set a quantity for each tile. Enter zero to remove it. A draft can be empty." }
				input { class:"field", r#type:"search", id:"pack-search", "aria-label":"Search tiles", placeholder:"Search by name, attribute or tile ID" }
				div { class:"pack-picker",
					for line in tiles {
						{
							let tile=id(line);
							let qty=rows(&offer["items"]).iter().find(|v|id(v)==tile).map(|v|n(&v["quantity"])).unwrap_or_default();
							rsx!{
								label { class:"pack-line", "data-tile":tile,
									{line_info(line)}
									input { class:"field pack-quantity", name:"quantity.{tile}", r#type:"number", min:0, max:500, step:1, value:"{qty}", "aria-label":escape_attr(&format!("{} quantity",s(&line["label"]))) }
								}
							}
						}
					}
				}
			}
			aside {
				{preview(offer,demo)}
				p { class:"small", "Saving changes only the draft. Review and publish separately." }
				div { class:"pack-tools",
					button { class:"btn primary", "Save draft" }
					a { class:"btn", href:if new {"/packs".to_string()} else {format!("/packs?sku={sku}")}, "Cancel" }
				}
			}
		}
	}
}

fn changes(active: &Value, draft: &Value) -> Element {
	let old = rows(&active["items"]);
	let new = rows(&draft["items"]);
	let all = old.iter().chain(new).map(id).collect::<BTreeSet<_>>();
	rsx! {
		section { class:"pack-changes",
			h2 { "Changes" }
			div { class:"pack-diff", strong { "Full pack" }
				if !active.is_null() { span { "${usd(active)}" } } else { span { "New" } }
				{icon("arrow",18)} strong { "${usd(draft)}" }
			}
			for key in all {
				{
					let from=old.iter().find(|i|id(i)==key);
					let to=new.iter().find(|i|id(i)==key);
					let item=to.or(from).expect("union");
					let direction=if from.is_none() {"Add"} else if to.is_none() {"Remove"} else if from==to {"Keep"} else {"Update"};
					let a=from.map(|i|n(&i["quantity"])).unwrap_or(0);
					let b=to.map(|i|n(&i["quantity"])).unwrap_or(0);
					rsx!{
						div { class:"pack-diff",
							div { strong { "{direction} " {s(&item["label"])} } p { class:"small", {s(&item["attributes"])} } }
							span { "×{a}" } {icon("arrow",18)} strong { "×{b}" }
						}
					}
				}
			}
			if !active.is_null() {
				div { class:"pack-line", {portrait(s(&active["art"]))}
					div { strong { "Current Shop card" } h3 { {s(&active["name"])} } p { {s(&active["description"])} } }
				}
			}
		}
	}
}

fn detail(data: &Value) -> Element {
	let pack = &data["selected"];
	let draft = &pack["draft"];
	let active = &pack["active"];
	let sku = s(&draft["sku"]);
	let review = data["view"] == "review";
	let retiring = data["view"] == "retire";
	let offer = if retiring && !active.is_null() { active } else { draft };
	let live = data["mode"] == "live";
	let can_publish = data["enabled"] == true
		&& pack["status"] != "retired"
		&& count(draft) > 0
		&& !(live && draft["demo"] == true)
		&& matches!(s(&data["mode"]), "live" | "sandbox" | "mock");
	let retry = matches!(s(&pack["status"]), "failed" | "publishing");
	let version = n(&draft["revision"]);
	rsx! {
		div { class:"row",
			h1 { if retiring { "Retire pack" } else if review { "Review publication" } else { {s(&draft["name"])} } }
		}
		div { class:"pack-layout",
			div { class:"pack-fields",
				p { class:"slug", "{sku} · draft v{version}" }
				{status(pack)}
				if review || retiring {
					if !retiring {
						{changes(active, draft)}
					} else {
						p { "This will stop new orders immediately. Players with open checkouts keep the original price and contents." }
					}
					if !retiring && !can_publish {
						p { class:"err", "Publication requires complete contents and a compatible payment environment." }
					} else {
						form { method:"post", action:"/packs/confirm", class:"pack-fields",
							input { r#type:"hidden", name:"csrf", value:s(&data["csrf"]) }
							input { r#type:"hidden", name:"review", value:s(&data["review"]) }
							label { class:if live {"pack-confirm live"}else{"pack-confirm"},
								input { r#type:"checkbox", name:"confirm", value:"yes", required:true }
								span {
									if retiring { "I confirm retirement of {sku}." }
									else if live { "I approve real-money sales of {count(draft)} tiles for ${usd(draft)} USD in production, revision {version}." }
									else if draft["demo"]==true { "I approve this demo pack in the sandbox, revision {version}." }
									else { "I approve this playable staging pack for sandbox testing, revision {version}." }
								}
							}
							div { class:"pack-tools",
								button { class:"btn primary", if retiring { "Confirm retirement" } else if live { "Publish for real money" } else { "Publish" } }
								a { class:"btn", href:"/packs?sku={sku}", "Cancel" }
							}
						}
					}
				} else {
					div { class:"pack-tools",
						a { class:"btn", href:"/packs?sku={sku}&view=edit", "Edit draft" }
						a { class:"btn", href:"/packs?sku={sku}&view=clone", "Duplicate" }
						if !active.is_null() || retry {
							a { class:"btn", href:"/packs?sku={sku}&view=retire", "Retire" }
						}
						if can_publish && (retry || active["revision"]!=draft["revision"]) {
							a { class:"btn primary", href:"/packs?sku={sku}&view=review", if retry {"Review & retry"} else {"Review"} }
						}
					}
					if pack["status"]=="retired" { p { "Edit and save a fresh draft to publish again." } }
					else if count(draft)==0 { p { "Choose at least one tile to enable publication." } }
					else if data["enabled"]!=true { p { "Publication is paused while purchases are disabled." } }
					h2 { "History" }
					for entry in rows(&pack["history"]).iter().rev() {
						{
							let previous=&entry["offer"];
							let rev=n(&previous["revision"]);
							let at=n(&entry["at"]);
							let action=s(&entry["action"]);
							let actor=s(&entry["actor"]);
							rsx!{
								details {
									summary { "v{rev} · {action} · ${usd(previous)}" }
									p { class:"small", time { "data-unix":"{at}", "{at}" } }
									p { class:"slug", "{actor}" }
									p { {s(&previous["name"])} " · {count(previous)} tiles" }
									p { {s(&previous["description"])} }
									for line in rows(&previous["items"]) {
										div { class:"pack-line", {line_info(line)} strong { {format!("×{}",n(&line["quantity"]))} } }
									}
									a { class:"btn", href:"/packs?sku={sku}&view=edit&revision={rev}", "Copy into draft" }
								}
							}
						}
					}
				}
			}
			aside { {preview(offer,offer["demo"]==true)} }
		}
	}
}

#[component]
pub(super) fn Packs(data: Value) -> Element {
	rsx! {
		main { class:"packs",
			if data["view"]!="list" { a { class:"inline", href:"/packs", {icon("back",18)} "All packs" } }
			{mode(&data)}
			match s(&data["view"]) {
				"list"=>list(&data),
				"edit"|"new"|"clone"=>editor(&data),
				_=>detail(&data),
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ui::{render, Body, Page};
	use serde_json::json;

	fn panel(data: &Value, admin: bool) -> String {
		render(Page {
			title: "Packs".into(),
			active: "packs".into(),
			access: Some(apa_kan_tx::admin::Access { admin, publish: true, ..Default::default() }),
			flash: None,
			body: Body::Packs { data: data.clone() },
		})
	}

	#[test]
	fn publisher_does_not_gain_shop_management() {
		let data = json!({"view":"list","packs":[]});
		assert!(!panel(&data, false).contains(r#"href="/packs""#));
		assert!(panel(&data, true).contains(r#"href="/packs""#));
	}

	#[test]
	fn review_shows_both_prices_and_requires_confirmation_for_the_exact_live_revision() {
		let line = json!({"grant":{"core_tile_id":"abc","character_id":"captain"},"label":"Captain","quantity":3});
		let mut data = json!({"mode":"live","environment":"production","enabled":true,"csrf":"csrf-id",
			"view":"review","review":"one-use-id","selected":{"version":4,"status":"draft",
			"active":{"name":"First","revision":1,"cents":299,"items":[]},
			"draft":{"name":"Garden","sku":"garden","revision":2,"cents":499,"items":[line]}}});
		let page = panel(&data, true);
		for value in [
			"$2.99",
			"$4.99",
			"real-money sales of 3 tiles",
			"revision 2",
			"one-use-id",
			"csrf-id",
			"Captain",
			"Publish for real money",
		] {
			assert!(page.contains(value), "missing {value}");
		}
		data["selected"]["draft"]["demo"] = json!(true);
		assert!(!panel(&data, true).contains("Publish for real money"));
		data["mode"] = json!("sandbox");
		let page = panel(&data, true);
		assert!(page.contains("SANDBOX"));
		assert!(page.contains("/packs/confirm"));
		assert!(!page.contains("real-money sales"));
		data["selected"]["draft"]["demo"] = json!(false);
		assert!(panel(&data, true).contains("playable staging pack"));
	}

	#[test]
	fn editor_escapes_copy_and_retains_exact_usd() {
		let page = panel(
			&json!({"mode":"sandbox","view":"edit","selected":{"version":1,
			"draft":{"sku":"test","cents":103,"name":"\" autofocus onfocus=\"x","description":"</textarea><script>alert(1)</script>"}}}),
			true,
		);
		assert!(page.contains(r#"value="1.03""#));
		assert!(!page.contains(r#"" autofocus onfocus="x"#));
		assert!(!page.contains("<script>alert(1)</script>"));
		assert!(page.contains(r#"[0-9]+(\.[0-9]{1,2})?"#));
	}
}
