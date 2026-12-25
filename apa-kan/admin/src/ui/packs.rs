use std::collections::BTreeMap;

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
	offer["draw_count"]
		.as_u64()
		.unwrap_or_else(|| rows(&offer["items"]).iter().map(|i| n(&i["quantity"])).sum())
}
fn quantity(offer: &Value) -> String {
	let total = count(offer);
	let kind = match (n(&offer["draw_count"]) > 0, total) {
		(_, 0) => return "No contents".into(),
		(true, 1) => "draw",
		(true, _) => "draws",
		(false, 1) => "fixed tile",
		(false, _) => "fixed tiles",
	};
	format!("{total} {kind}")
}
fn odds(size: usize) -> String {
	if size == 0 {
		return "Pool unavailable".into();
	}
	format!("1 in {size} per design on every draw (about {:.2}%)", 100.0 / size as f64)
}
fn usd(offer: &Value) -> String {
	let cents = offer["cents"].as_u64().unwrap_or(299);
	format!("{}.{:02}", cents / 100, cents % 100)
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
				span { "Shop v{revision} · {quantity(active)} · ${usd(active)}" }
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
		p { "Save a draft, then review its draw count, odds and full price before publishing." }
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
							div { class:"pack-cost", strong { "${usd(offer)}" } p { {quantity(offer)} } }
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

fn contents(offer: &Value) -> Element {
	let pool = rows(&offer["pool"]);
	let size = pool.len();
	if n(&offer["draw_count"]) > 0 {
		return rsx! {
			div { class:"pack-odds",
				strong { {odds(size)} }
				p { "Each tile is drawn independently with replacement. Duplicates are possible. No design is guaranteed." }
				p { class:"small", "Tiles cannot be traded and have no cash value." }
			}
			details { class:"pack-pool", open:true,
				summary { "Draw pool · {size} designs" }
				div { class:"pack-picker", tabindex:"0", role:"region", "aria-label":"Possible tiles and odds",
					for line in pool {
						div { class:"pack-line", {line_info(line)} strong { "1/{size}" } }
					}
				}
			}
		};
	}
	rsx! {
		for line in rows(&offer["items"]) {
			div { class:"pack-line", {line_info(line)} strong { {format!("×{}",n(&line["quantity"]))} } }
		}
	}
}

fn preview(offer: &Value, demo: bool, sandbox: bool) -> Element {
	let name = s(&offer["name"]);
	let description = s(&offer["description"]);
	let price = usd(offer);
	let total = quantity(offer);
	rsx! {
		article { class:"pack-preview",
			{portrait(s(&offer["art"]))}
			div { class:"eyebrow", "Shop preview" }
			h2 { class:"preview-name", "{name}" }
			p { class:"preview-copy", "{description}" }
			div { class:"pack-sum", strong { class:"preview-total", "aria-live":"polite", "{total}" } strong { class:"preview-usd", "${price} USD" } }
			div { class:"preview-lines", {contents(offer)} }
			p { class:"small preview-use",
				if demo { "Demo tiles stay in the sandbox and cannot enter a match." }
				else if sandbox { "These sandbox copies can replace starter tiles in online Head-to-Head on staging only." }
				else { "Players can swap owned tiles into their 27-tile deck for online Head-to-Head. Their starter tiles stay available." }
			}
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
	let draws = count(offer).clamp(1, 27);
	let mut proposed = offer.clone();
	proposed["items"] = serde_json::json!([]);
	proposed["draw_count"] = serde_json::json!(draws);
	proposed["pool"] = data["tiles"].clone();
	let fixed = !rows(&offer["items"]).is_empty();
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
				h2 { "Random draws" }
				if fixed {
					p { class:"pack-mode", "Saving converts this fixed pack to random draws. Update its description and check the number of draws before saving." }
				}
				label { "Draws per pack"
					input { class:"field", name:"draw_count", required:true, r#type:"number", min:1,max:27,step:1,value:"{draws}", "aria-describedby":"draw-help" }
				}
				p { class:"small",id:"draw-help","Choose 1 to 27 draws. Each draw awards one tile from the full pool of {tiles.len()} designs. Artwork does not affect the odds." }
				p { {odds(tiles.len())} }
			}
			aside {
				{preview(&proposed,demo,data["mode"]=="sandbox")}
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
	let new = active.is_null();
	rsx! {
		section { class:"pack-changes",
			h2 { "Changes" }
			div { class:"pack-diff", strong { "Full pack" }
				if new { span { "New" } } else { span { "${usd(active)}" } }
				{icon("arrow",18)} strong { "${usd(draft)}" }
			}
			div { class:"pack-diff", strong { "Contents" }
				if new {span {"—"}} else {span {{quantity(active)}}}
				{icon("arrow",18)} strong { {quantity(draft)} }
			}
			if !new {
				if active["pool"]!=draft["pool"] {
					p {class:"pack-mode", "The available designs or their odds have changed. Check both versions before publishing."}
				}
				details {
					summary {"Current Shop card · {quantity(active)}"}
					div { class:"pack-line", {portrait(s(&active["art"]))}
						div { h3 { {s(&active["name"])} } p { {s(&active["description"])} } }
					}
					{contents(active)}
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
	let can_publish = crate::packs::can_publish(data);
	let size = rows(&draft["pool"]).len();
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
						p { class:"err", "Save a random draw count with the current pool and check the payment environment before publishing." }
					} else {
						form { method:"post", action:"/packs/confirm", class:"pack-fields",
							input { r#type:"hidden", name:"csrf", value:s(&data["csrf"]) }
							input { r#type:"hidden", name:"review", value:s(&data["review"]) }
							label { class:if live {"pack-confirm live"}else{"pack-confirm"},
								input { r#type:"checkbox", name:"confirm", value:"yes", required:true }
								span {
									if retiring { "I confirm retirement of {sku}." }
									else if live { "I approve real-money sales of {quantity(draft)} for ${usd(draft)} USD in production, revision {version}. Each design has a 1 in {size} chance per draw. Duplicates are possible." }
									else if draft["demo"]==true { "I approve this demo pack in the sandbox, revision {version}. {quantity(draft)} for ${usd(draft)} USD. Each design has a 1 in {size} chance per draw." }
									else { "I approve this playable staging pack for sandbox testing, revision {version}. {quantity(draft)} for ${usd(draft)} USD. Each design has a 1 in {size} chance per draw." }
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
					else if count(draft)==0 { p { "Set the number of draws and save the draft to enable publication." } }
					else if n(&draft["draw_count"])==0 {p {"This fixed revision is for reference. Edit and save it as a random pack before publishing."}}
					else if data["enabled"]!=true { p { "Publication is paused while purchases are disabled." } }
					else if !can_publish { p { "Save a fresh draft with the current pool and payment mode." } }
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
									summary { "v{rev} · {action} · {quantity(previous)} · ${usd(previous)}" }
									p { class:"small", time { "data-unix":"{at}", "{at}" } }
									p { class:"slug", "{actor}" }
									p { {s(&previous["name"])} }
									p { {s(&previous["description"])} }
									{contents(previous)}
									a { class:"btn", href:"/packs?sku={sku}&view=edit&revision={rev}", "Copy into draft" }
								}
							}
						}
					}
				}
			}
			aside { {preview(offer,offer["demo"]==true,data["mode"]=="sandbox")} }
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

	fn tiles() -> Vec<Value> {
		(0..15).map(|i|json!({"grant":{"core_tile_id":format!("id{i}"),"character_id":"captain"},"label":format!("Captain {i}"),"quantity":1})).collect()
	}

	#[test]
	fn fixed_history_remains_readable_and_requires_conversion() {
		let mut line = tiles().remove(0);
		line["quantity"] = json!(6);
		let fixed = json!({"sku":"garden","name":"Garden","revision":2,"cents":499,"items":[line]});
		let mut data = json!({"view":"detail","mode":"live","enabled":true,"tiles":tiles(),
            "selected":{"status":"draft","draft":fixed,"history":[{"at":1000,"action":"published","offer":fixed}]}});
		let history = panel(&data, true);
		assert!(history.contains("v2 · published · 6 fixed tiles · $4.99"));
		assert!(history.contains("Captain 0"));
		assert!(history.contains("×6"));
		data["view"] = json!("review");
		assert!(!panel(&data, true).contains("/packs/confirm"));
		data["view"] = json!("edit");
		let page = panel(&data, true);
		assert!(page.contains("Saving converts this fixed pack"));
		assert!(page.contains(r#"name="draw_count""#));
		assert!(page.contains("6 draws"));
		assert!(!page.contains("quantity."));
		data["view"] = json!("new");
		data["selected"] = Value::Null;
		assert!(panel(&data, true).contains("1 draw"));
	}

	#[test]
	fn stale_pool_or_mixed_draft_cannot_be_confirmed() {
		let mut data = json!({"view":"review","mode":"live","enabled":true,"tiles":tiles(),
            "selected":{"status":"draft","draft":{"sku":"garden","revision":1,"draw_count":2,"pool":tiles(),"items":[]}}});
		assert!(crate::packs::can_publish(&data));
		data["selected"]["draft"]["pool"][0]["quantity"] = json!(2);
		assert!(!crate::packs::can_publish(&data));
		data["selected"]["draft"]["pool"] = json!(tiles());
		data["selected"]["draft"]["items"] = json!([tiles()[0]]);
		assert!(!crate::packs::can_publish(&data));
	}

	#[test]
	fn review_shows_both_prices_and_requires_confirmation_for_the_exact_live_revision() {
		let pool = tiles();
		let mut data = json!({"mode":"live","environment":"production","enabled":true,"csrf":"csrf-id","tiles":pool,
			"view":"review","review":"one-use-id","selected":{"version":4,"status":"draft",
			"active":{"name":"First","revision":1,"cents":299,"items":[]},
			"draft":{"name":"Garden","sku":"garden","revision":2,"cents":499,"items":[],"pool":pool,"draw_count":3}}});
		let page = panel(&data, true);
		for value in [
			"$2.99",
			"$4.99",
			"real-money sales of 3 draws",
			"1 in 15",
			"6.67%",
			"Duplicates are possible",
			"No design is guaranteed",
			"no cash value",
			"Draw pool · 15 designs",
			"revision 2",
			"one-use-id",
			"csrf-id",
			"Captain 14",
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
