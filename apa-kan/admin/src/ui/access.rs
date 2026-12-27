use std::collections::{BTreeMap, BTreeSet};

use apa_kan_tx::admin::{Access, Grant, Privilege};
use dioxus::prelude::*;
use serde_json::Value;

use super::{escape_attr, icon};
use crate::{access::date_label, urlencoding_lite};

#[derive(serde::Deserialize)]
struct Panel {
	#[serde(default)]
	labels: BTreeMap<String, String>,
	#[serde(default)]
	key_id: String,
	account_id: String,
	access: Access,
	grants: Vec<Grant>,
	now: i64,
	characters: Vec<Value>,
	tab: String,
	#[serde(default)]
	selected: String,
	csrf: String,
	#[serde(default)]
	review: Value,
}

#[component]
pub(super) fn AccessPanel(data: Value) -> Element {
	let Ok(panel) = serde_json::from_value::<Panel>(data) else {
		return rsx! { main { p { class:"err", role:"alert", "Could not load access records." } } };
	};
	match panel.tab.as_str() {
		"roles" => panel.roles(),
		"grant" if panel.can_grant() => panel.grant(),
		"history" => panel.history(),
		"account" => panel.account(),
		"revoke" => panel.revoke(&panel.selected, false),
		"review" => match panel.review["grant_id"].as_str() {
			Some(id) => panel.revoke(id, true),
			None => panel.review(),
		},
		_ => panel.people(),
	}
}

#[derive(Clone, Copy)]
struct Role {
	privilege: Privilege,
	value: &'static str,
	name: &'static str,
	scope: &'static str,
	symbol: &'static str,
	petals: usize,
	description: &'static str,
}

use Privilege::*;

const ROLES: [Role; 5] = [
	Role { privilege: Administrator, value:"administrator", name:"Administrator", scope:"All areas", symbol:"shield", petals:6,
		description:"Maintains the character library, publishes passes, inspects issued tiles and reviews access." },
	Role { privilege: CharacterCurator, value:"character_curator", name:"Character curator", scope:"All characters", symbol:"edit", petals:8,
		description:"Creates characters and prepares drafts for a publisher." },
	Role { privilege: CharacterEditor, value:"character_editor", name:"Character editor", scope:"All characters", symbol:"image", petals:5,
		description:"Edits existing characters. A grant can cover the whole library or one character." },
	Role { privilege: Publisher, value:"publisher", name:"Publisher", scope:"All passes", symbol:"publish", petals:7,
		description:"Reviews drafts and publishes new pass versions." },
	Role { privilege: Auditor, value:"auditor", name:"Auditor", scope:"Read only", symbol:"eye", petals:8,
		description:"Inspects issued tiles, the character library and pass versions." },
];

fn role(privilege: Privilege) -> Role {
	ROLES.into_iter().find(|r| r.privilege == privilege).unwrap_or(ROLES[4])
}

impl Role {
	fn abilities(self, delegation: Option<bool>) -> Element {
		let admin = self.privilege == Administrator;
		let creates = admin || self.privilege == CharacterCurator;
		let edits = creates || self.privilege == CharacterEditor;
		rsx! {
			div { class:"abilities",
				{ability("View the character library and pass previews", true)}
				{ability("Create characters", creates)}
				{ability("Edit names, artwork and draft attributes", edits)}
				{ability("Publish passes", admin || self.privilege == Publisher)}
				{ability("Inspect issued tiles", admin || self.privilege == Auditor)}
				if admin { {ability("Review all accounts with elevated access", true)} }
				if let Some(enabled) = delegation {
					div { class:"delegation", {ability("Delegate this access", enabled)} }
				}
			}
		}
	}

	fn seal(self, large: bool) -> Element {
		let petals = self.petals;
		let stroke = match petals {
			6 => "var(--gold)",
			8 => "var(--teal)",
			_ => "var(--muted)",
		};
		rsx! {
			div { class:"seal", "aria-hidden":"true",
				svg { width:"100%", view_box:"-110 -110 220 220", fill:"none", stroke, stroke_width:1.25,
					for i in 0..petals {
						circle { cy:-51, r:51, transform:"rotate({(i as f64 + 0.5)*360.0/petals as f64})" }
						circle { cy: -102.0 * (std::f64::consts::PI / petals as f64).cos(), r:4, fill:"var(--bg)", transform:"rotate({i*360/petals})" }
					}
					circle { r:52, fill:"var(--bg)", stroke_width:1.6 }
					circle { r:47, stroke_width:0.8, opacity:0.65 }
				}
				{icon(self.symbol, if large {42} else {19})}
				if large && self.privilege == CharacterEditor { img { class:"art", alt:"", hidden:true } }
			}
		}
	}
}

fn ability(text: &str, enabled: bool) -> Element {
	rsx! {
		div { class: if enabled {"ability inline"} else {"ability inline no"},
			i { {icon(if enabled {"check"} else {"minus"}, 15)} }
			span { class:"sr-only", if enabled { "Can " } else { "Cannot " } }
			"{text}"
		}
	}
}

fn short(id: &str) -> String {
	if id.len() < 16 || !id.is_ascii() {
		return id.to_owned();
	}
	format!("{}…{}", &id[..7], &id[id.len() - 5..])
}

fn flower(id: &str, size: u16) -> Element {
	const HUES: [(&str, &str, &str); 8] = [
		("#0c7060", "#d3e9d9", "#f3bf5c"),
		("#ac552b", "#ffe7cd", "#eb9662"),
		("#62569c", "#e8e1f7", "#9989ca"),
		("#1e6992", "#d3ecf7", "#83c5d8"),
		("#a43c58", "#f9dfe1", "#e17592"),
		("#776121", "#fff0bd", "#f2c44f"),
		("#126c67", "#cdeae6", "#57b5a2"),
		("#51682d", "#e9efcd", "#b1c970"),
	];
	let seed = id.bytes().fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize));
	let (ink, base, accent) = HUES[seed % 8];
	let petals = 4 + (seed / 8) % 5;
	rsx! {
		svg { class:"avatar", "aria-hidden":"true", width:size, height:size, view_box:"-50 -50 100 100",
			circle { r:47, fill:"var(--bg)", stroke:ink, stroke_width:1.25 }
			circle { r:42, fill:base }
			g { fill:accent, fill_opacity:0.45, stroke:ink, stroke_width:2.35, stroke_linejoin:"round",
				for i in 0..petals {
					g { transform:"rotate({i*360/petals})",
						match (seed/40)%3 {
							0 => rsx!{ ellipse { cy:-15, rx:9.7, ry:17.5 } },
							1 => rsx!{ path { d:"M0 0Q-19 -18 0 -34Q19 -18 0 0Z" } },
							_ => rsx!{ path { d:"M0 0L-11 -18L0 -34L11 -18Z" } },
						}
					}
				}
			}
			circle { r:7, fill:ink }
			circle { r:3.7, fill:"#fff8dc" }
		}
	}
}

fn copy(id: &str, label: &str) -> Element {
	rsx! {
		button { r#type:"button", class:"inline accent", "data-copy":escape_attr(id), title:escape_attr(id),
			"{label}" {icon("copy",16)}
		}
	}
}

fn crumb(url: &str, label: &str) -> Element {
	rsx! { a { class:"crumb inline", href:escape_attr(url), {icon("back",18)} "{label}" } }
}

fn pair(label: &str, text: &str) -> Element {
	rsx! { div { span { "{label}" } b { "{text}" } } }
}

fn clock(at: i64) -> String {
	format!("{:02}:{:02}", at.rem_euclid(86400) / 3600, at.rem_euclid(3600) / 60)
}

fn expiry(end: Option<i64>) -> String {
	end.map(|t| format!("{} · {} UTC", date_label(t - 1), clock(t - 1)))
		.unwrap_or_else(|| "No expiry".into())
}

fn account_url(id: &str) -> String {
	format!("/access?tab=account&selected={}", urlencoding_lite(id))
}

impl Panel {
	fn can_grant(&self) -> bool {
		self.access.operator || self.parents().next().is_some()
	}

	fn parents(&self) -> impl Iterator<Item = &Grant> {
		self.grants.iter().filter(|g| {
			g.active
				&& g.delegable
				&& g.account == self.account_id
				&& self.access.parents.contains(&g.id)
		})
	}

	fn label(&self, id: &str) -> Option<&str> {
		self.labels.get(id).map(String::as_str).filter(|name| !name.trim().is_empty())
	}

	fn identity(&self, id: &str) -> Element {
		rsx! {
			if let Some(name)=self.label(id) { bdi { class:"account-name", "{name}" } " " }
			span { class:"account-short", "{short(id)}" }
		}
	}

	fn person(&self, account: &str) -> Element {
		rsx! {
			div { class:"who inline", title:escape_attr(account),
				{flower(account,56)}
				div {
					div { class:"inline", b { {self.identity(account)} } if account == self.account_id { small { "You" } } }
				}
			}
		}
	}

	fn art(&self, id: &str) -> Element {
		rsx! {
			if self.characters.iter().any(|c| c["character_id"] == id && c["has_image"] == true) {
				img { class:"art", alt:"", src:format!("/proxy/characters/{}/image",urlencoding_lite(id)), loading:"lazy" }
			}
		}
	}

	fn scope(&self, role: Role, character: Option<&str>) -> String {
		let Some(id) = character else { return role.scope.into() };
		self.characters
			.iter()
			.find(|c| c["character_id"] == id)
			.and_then(|c| c["display_name"].as_str())
			.unwrap_or(id)
			.to_owned()
	}

	fn tabs(&self) -> Element {
		rsx! {
			div { class:"row",
				h1 { "Access" }
				if self.can_grant() {
					a { class:"btn primary", href:"/access?tab=grant", {icon("plus",18)}
						span { "Grant" span { class:"wide", " access" } }
					}
				}
			}
			div { class:"tabs", role:"navigation", aria_label:"Access",
				for (tab, label) in [("people","People"),("roles","Roles"),("history","History")] {
					a { href:"/access?tab={tab}", class:if self.tab==tab {"active"} else {""},
						aria_current: if self.tab==tab {"page"} else {"false"}, "{label}" }
				}
			}
			if !self.access.admin { p { class:"note", "Showing your grants and the access delegated through them." } }
		}
	}

	fn tools(&self, history: bool) -> Element {
		let hint = if history { "Search names or IDs" } else { "Search by name or account ID" };
		rsx! {
			form { class:"tools inline", action:"/access", method:"get", "data-now":"{self.now}",
				label { class:"inline", {icon("search",21)}
					input { name:"account", r#type:"search", autocomplete:"off", spellcheck:"false", aria_label:hint, placeholder:hint,
						value:if history {escape_attr(&self.selected)} else {String::new()} }
				}
				if !history { button { class:"accent", id:"lookup", r#type:"submit", hidden:true, "Look up" } }
				button { id:"access-filter", class:"icon-button", r#type:"button", aria_expanded:"false", aria_controls:"filters", aria_label:"Filters", {icon("filter",22)} }
				div { class:"inline filters", id:"filters",
					if history {
						select { aria_label:"Change type", option { value:"", "All changes" } option { value:"grant","Grants" } option { value:"revoke","Revocations" } }
						select { aria_label:"Date range", option { value:"", "All dates" } option { value:"30", "Last 30 days" } option { value:"90", "Last 90 days" } }
					} else {
						select { aria_label:"Role", option { value:"", "All roles" }
							for r in ROLES { option { value:r.value, "{r.name}" } }
						}
						select { aria_label:"Expiry", option { value:"", "Any expiry" } option { value:"soon", "Next 30 days" } option { value:"never", "No expiry" } }
					}
				}
			}
		}
	}

	fn people(&self) -> Element {
		let mut people: BTreeMap<&str, Vec<&Grant>> = BTreeMap::new();
		for grant in self.grants.iter().filter(|g| g.active) {
			people.entry(&grant.account).or_default().push(grant);
		}
		let count = people.len();
		let mut entries: Vec<_> = people.into_iter().collect();
		entries.sort_by_key(|(id, _)| *id != self.account_id);
		rsx! {
			main { class:"directory", {self.tabs()}
				if self.can_grant() {
					details { class:"onboard",
						summary { "Invite a teammate" }
						p { "Share the setup link. Your teammate creates a key and sends you their public ID. Check that ID with them directly before granting a role." }
						button { id:"invite", class:"btn", r#type:"button", "Copy setup link" }
						a { class:"btn", href:"/access?tab=grant", "Grant by public ID" }
					}
				}
				{self.tools(false)}
				div { class:"line labels", "aria-hidden":"true",
					for label in ["Account","Role","Scope","Granted by","Expires"] { span { "{label}" } }
				}
				div {
					for (id,grants) in entries {
						a { class:"line entry", href:account_url(id), "data-id":escape_attr(id),
							{self.person(id)}
							for (i,g) in grants.iter().enumerate() { {self.row(g, grants.len()-1, i!=0)} }
							{icon("right",19)}
						}
					}
				}
				p { class:"empty", hidden:count!=0, "No active grants match. Enter a full public account ID to look up a registered player." }
				footer {
					span { role:"status", "{count} accounts" }
					span { class:"inline", {icon("tree",18)} "Can delegate access" }
				}
			}
		}
	}

	fn row(&self, g: &Grant, extra: usize, hidden: bool) -> Element {
		let role = role(g.privilege);
		let scope = self.scope(role, g.character.as_deref());
		let soon = g.expires_at.is_some_and(|t| t <= self.now + 30 * 86400);
		let filter = if soon {
			"soon"
		} else if g.expires_at.is_none() {
			"never"
		} else {
			"later"
		};
		let end = g.expires_at.map(|t| date_label(t - 1)).unwrap_or_else(|| "No expiry".into());
		rsx! {
			span { class:"role", hidden, "data-role":role.value, "data-expiry":filter,
				span { "{role.name}" if g.character.is_some() { span { class:"mobscope", " · {scope}" } } }
				if extra>0 { small { "+{extra}" } }
				if g.delegable { {icon("tree",17)} span { class:"sr-only","Can delegate" } }
			}
			span { class:"inline scope", hidden, if let Some(id)=&g.character { {self.art(id)} } "{scope}" }
			span { class:"issuer", hidden, title:escape_attr(&g.grantor), {self.identity(&g.grantor)} }
			span { class:if soon {"expires soon"} else {"expires"}, hidden, title:expiry(g.expires_at),
				if soon { {icon("clock",16)} } "{end}"
			}
		}
	}

	fn roles(&self) -> Element {
		let selected = ROLES.into_iter().find(|r| r.value == self.selected).unwrap_or(ROLES[1]);
		let holders = |r: Role| {
			self.grants
				.iter()
				.filter(|g| g.active && g.privilege == r.privilege)
				.map(|g| g.account.as_str())
				.collect::<BTreeSet<_>>()
		};
		let assigned = holders(selected);
		rsx! {
			main { class:"roles", {self.tabs()}
				div { class:"split",
					section { div { class:"eyebrow", "Role presets" }
						for r in ROLES {
							a { class:"preset inline", href:"/access?tab=roles&selected={r.value}#role-details",
								aria_current:if r.value==selected.value {"true"} else {"false"},
								{r.seal(false)}
								div { h3 { "{r.name}" } p { class:"small", if r.privilege==CharacterEditor {"One or all characters"} else {"{r.scope}"} } }
								span { class:"spacer" }
								span { class:"inline muted", {icon("person",16)} "{holders(r).len()}" }
								{icon("right",18)}
							}
						}
					}
					aside { id:"role-details",
						div { class:"eyebrow", if selected.privilege==CharacterEditor {"One or all characters"} else {"{selected.scope}"} }
						h2 { "{selected.name}" }
						p { "{selected.description}" }
						{selected.abilities(None)}
						h3 { "People with this role" }
						if assigned.is_empty() { p { class:"note", "No active grants." } }
						for id in assigned {
							a { class:"inline assigned", href:account_url(id), {self.person(id)}
								span { class:"spacer" }
								if self.grants.iter().any(|g|g.account == id && g.privilege == selected.privilege && g.active && g.delegable) {
									span { class:"inline accent", {icon("tree",18)} "Can delegate" }
								}
								{icon("right",18)}
							}
						}
						p { class:"note", "Delegation is off by default. Enable it on a grant to allow the recipient to pass on the same or narrower access." }
					}
				}
			}
		}
	}

	fn history(&self) -> Element {
		let mut events = Vec::new();
		for g in &self.grants {
			events.push((g.at_unix, false, g));
			if let Some(at) = g.revoked_at {
				events.push((at, true, g));
			}
		}
		events.sort_by_key(|(at, rev, _)| std::cmp::Reverse((*at, *rev)));
		rsx! {
			main { class:"history", {self.tabs()} {self.tools(true)}
				for (i,&(at,rev,g)) in events.iter().enumerate() {
					if i==0 || date_label(events[i-1].0)!=date_label(at) {
						h3 { if at==0 {"Legacy changes"} else { "{date_label(at)}" } }
					}
					{self.event(at,rev,g)}
				}
				p { class:"empty", hidden:!events.is_empty(), "No matching changes." }
			}
		}
	}

	fn event(&self, at: i64, revoked: bool, g: &Grant) -> Element {
		let (actor, tx, action, preposition, kind) = if revoked {
			(
				g.revoked_by.as_deref().unwrap_or_default(),
				g.revoke_id.as_deref().unwrap_or_default(),
				"revoked",
				"from",
				"revoke",
			)
		} else {
			(g.grantor.as_str(), g.id.as_str(), "granted", "to", "grant")
		};
		let role = role(g.privilege);
		let scope = self.scope(role, g.character.as_deref());
		rsx! {
			details { class:"event", "data-at":"{at}", "data-kind":kind,
				summary { class:"inline",
					span { class:"time", if at!=0 { "{clock(at)}" span { class:"sr-only"," UTC" } } }
					{flower(&g.account,48)}
					div { b { {self.identity(actor)} } " {action} " b { "{role.name}" } " {preposition} " b { {self.identity(&g.account)} }
						p { class:"small", "{scope}" }
					}
					span { class:"spacer" } span { class:"slug", "{short(tx)}" } {icon("more",16)}
				}
				div { class:"pairs",
					{pair("Transaction",tx)}
					{pair(if revoked {"Revoked by"} else {"Granted by"},actor)}
					{pair("Account",&g.account)}
					if revoked { {pair("Grant",&g.id)} }
					if let Some(id)=&g.character { {pair("Character ID",id)} }
					if let Some(parent)=&g.parent { {pair("Parent grant",parent)} }
					{pair("Expiry",&expiry(g.expires_at))}
					{pair("Delegation",if g.delegable {"Allowed"} else {"Off"})}
					{pair("Current status",if g.active {"Active"} else if g.revoked_at.is_some() {"Revoked"} else if g.expires_at.is_some_and(|t|t<=self.now) {"Expired"} else {"Inactive"})}
					a { class:"inline accent", href:account_url(&g.account), "Account access" {icon("right",16)} }
				}
			}
		}
	}

	// The API returns grants in ledger order, so every child follows its parent.
	fn impact(&self, root: &Grant) -> Vec<&Grant> {
		let mut affected = BTreeSet::new();
		self.grants
			.iter()
			.filter(|g| {
				g.active
					&& (g.id == root.id
						|| g.parent.as_deref().is_some_and(|id| affected.contains(id)))
					&& affected.insert(g.id.as_str())
			})
			.collect()
	}

	fn account(&self) -> Element {
		let id = &self.selected;
		let grants: Vec<_> = self.grants.iter().filter(|g| g.active && g.account == *id).collect();
		let history = format!("/access?tab=history&selected={}", urlencoding_lite(id));
		rsx! {
			main { class:"details", {crumb("/access","People")}
				for grant in grants.iter().copied().map(Some).chain(grants.is_empty().then_some(None)) {
					div { class:"split",
						section {
							div { class:"eyebrow", "Account access" }
							if grant == grants.first().copied() {
								h1 { {self.identity(id)} }
								div { class:"slug", {copy(id,"Copy account ID")} }
								details { class:"small muted", summary { "Full public ID" } "{id}" }
							}
							if let Some(g) = grant {
								{self.grant_detail(g)}
							} else {
								p { class:"note", if self.access.admin {"No active grants. This account can still play."} else {"No active grants are visible to you."} }
							}
							div { class:"actions",
								if let Some(g)=grant.filter(|g|self.access.can_revoke(&self.grants,&g.id)) {
									a { class:"btn remove", href:format!("/access?tab=revoke&selected={}",urlencoding_lite(&g.id)), "Review revocation" {icon("arrow",18)} }
								}
								a { class:"btn quiet", href:"{history}", "View history" }
							}
						}
						aside {
							if let Some(g)=grant { {self.branch(g)} } else { {flower(id,130)} }
							if self.can_grant() && *id != self.account_id && grant==grants.first().copied() {
								a { class:"inline accent add-grant", href:format!("/access?tab=grant&selected={}",urlencoding_lite(id)), {icon("plus",18)} "Grant access" }
							}
						}
					}
				}
			}
		}
	}

	fn grant_detail(&self, g: &Grant) -> Element {
		let preset = role(g.privilege);
		let scope = self.scope(preset, g.character.as_deref());
		let count = self.impact(g).len().saturating_sub(1);
		rsx! {
			div { class:"details-title inline",
				h2 { "{preset.name}" }
				span { class:"state", i {} "Active" }
			}
			div { class:"pairs",
				{pair("Scope",&scope)}
				if let Some(ch)=&g.character { {pair("Character ID",ch)} }
				div { span { "Granted by" } if let Some(name)=self.label(&g.grantor) { bdi { "{name}" } } {copy(&g.grantor,&short(&g.grantor))} }
				{pair("Granted on",&date_label(g.at_unix))}
				{pair("Expires",&expiry(g.expires_at))}
				{pair("Delegation",if g.delegable {"Allowed"} else {"Off"})}
				div { span { "Grant ID" } {copy(&g.id,&short(&g.id))} }
			}
			details { class:"rights",
				summary { "Permissions from this grant" }
				{preset.abilities(Some(g.delegable))}
			}
			if count > 0 {
				div { class:"inline note", {icon("tree",22)}
					span { if count==1 {"One other grant depends on this grant."} else {"{count} other grants depend on this grant."} }
				}
			}
		}
	}

	fn branch(&self, g: &Grant) -> Element {
		let parent = self.grants.iter().find(|p| Some(&p.id) == g.parent.as_ref());
		let children: Vec<_> = self
			.grants
			.iter()
			.filter(|c| c.active && c.parent.as_ref() == Some(&g.id))
			.collect();
		rsx! {
			div { class:"eyebrow", "Delegation" }
			div { class:"branch",
				div { class:"node", {flower(&g.grantor,58)} b { {self.identity(&g.grantor)} }
					p { if let Some(p)=parent { "{role(p.privilege).name}" } else { "Issuer" } }
				}
				svg { view_box:"0 0 400 46", height:46, "aria-hidden":"true",
					path { d:"M200 0v46", stroke:"var(--line)", stroke_width:1.6, fill:"none" }
					circle { cx:200, cy:23, r:4, fill:"var(--bg)", stroke:"var(--teal)", stroke_width:1.6 }
				}
				div { class:"node", {flower(&g.account,84)} h3 { {self.identity(&g.account)} } p { "{role(g.privilege).name}" } }
				if !children.is_empty() {
					svg { width:"100%", view_box:"0 0 400 80", "aria-hidden":"true",
						path { d:if children.len()==1 {"M200 0v80"} else {"M200 0C200 53 100 22 100 80M200 0C200 53 300 22 300 80"},
							stroke:"var(--teal)", stroke_width:1.6, fill:"none" }
						circle { cx:200, cy:0, r:4, fill:"var(--teal)" }
					}
					div { class:"leaves",
						for child in &children {
							a { class:"node", href:account_url(&child.account),
								{flower(&child.account,57)} b { {self.identity(&child.account)} }
								p { "{role(child.privilege).name}" if let Some(id)=&child.character { " · {id}" } }
							}
						}
					}
				}
			}
			p { class:"note", if g.delegable {"This account can delegate the same or narrower access."} else {"This grant cannot be delegated."} }
		}
	}

	fn revoke(&self, id: &str, signing: bool) -> Element {
		let Some(root) = self
			.grants
			.iter()
			.find(|g| g.id == id && self.access.can_revoke(&self.grants, id))
		else {
			return rsx! { main { {crumb("/access","Access")} p { class:"err", "This grant is unavailable for revocation." } } };
		};
		let affected = self.impact(root);
		let accounts: BTreeSet<_> = affected.iter().map(|g| &g.account).collect();
		let last_admin = affected.iter().any(|g| g.privilege == Administrator && g.delegable)
			&& !self.grants.iter().any(|g| {
				g.active && g.privilege == Administrator && g.delegable && !affected.contains(&g)
			});
		let remaining = self
			.grants
			.iter()
			.filter(|g| g.active && accounts.contains(&g.account) && !affected.contains(g));
		let back = account_url(&root.account);
		rsx! {
			main { class:"details", {crumb(&back,&short(&root.account))}
				div { class:"split",
					section {
						div { class:"eyebrow danger", "Review revocation" }
						h1 { if signing {"Review and sign"} else {"Revoke {role(root.privilege).name} access?"} }
						p { if affected.len()==1 {"One grant will end"} else {"{affected.len()} grants will end"} " when the transaction is confirmed." }
						if last_admin {
							p { class:"danger", role:"alert", "This removes the last administrator grant with delegation. Restoring full access will require operator recovery." }
						}
						div { class:"losses",
							for g in &affected {
								div { class:"loss inline", {flower(&g.account,48)}
									div {
										if let Some(name)=self.label(&g.account) { bdi { class:"account-name", "{name}" } " " }
										b { if signing {"{g.account}"} else {"{short(&g.account)}"} }
										p { "{role(g.privilege).name} · {self.scope(role(g.privilege),g.character.as_deref())}"
											if let Some(ch)=&g.character { " ({ch})" }
										}
										if signing { p { class:"slug", "Grant {g.id}" } }
									}
								}
							}
						}
						for g in remaining {
							div { class:"keep inline", {icon("info",20)}
								span { "{short(&g.account)} keeps {role(g.privilege).name} access"
									if let Some(ch)=&g.character {" for {ch}"}
									" through a separate grant from {short(&g.grantor)}."
								}
							}
						}
						p { class:"note", "Ordinary play is unaffected." if !self.access.admin { " Independent grants outside your view are unchanged." } }
						if signing {
							{self.sign_form(true,&back)}
						} else {
							form { id:"revoke-form", class:"actions", action:"/access/review", method:"post",
								input { r#type:"hidden", name:"csrf", value:escape_attr(&self.csrf) }
								input { r#type:"hidden", name:"grant_id", value:escape_attr(id) }
								button { r#type:"submit", class:"btn destructive", "Review and sign" {icon("arrow",18)} }
								a { class:"btn quiet", href:"{back}", "Cancel" }
							}
						}
					}
					aside { {self.branch(root)} }
				}
			}
		}
	}

	fn grant(&self) -> Element {
		let parents: Vec<_> = self.parents().collect();
		let available = |r: Role| {
			self.access.operator || parents.iter().any(|g| g.privilege.covers(r.privilege))
		};
		let roles: Vec<_> = ROLES.into_iter().filter(|r| available(*r)).collect();
		let recipient = if self.selected.len() == 64
			&& self.selected.bytes().all(|b| b.is_ascii_hexdigit())
			&& !self.selected.eq_ignore_ascii_case(&self.account_id)
		{
			&self.selected
		} else {
			""
		};
		rsx! {
			main { class:"grant", {crumb("/access","Access")}
				form { class:"split", id:"grant-form", method:"post", action:"/access/review", "data-now":"{self.now}",
					input { r#type:"hidden", name:"csrf", value:escape_attr(&self.csrf) }
					section {
						h1 { "Grant access" }
						label { r#for:"recipient", "Recipient’s public account ID" }
						p { class:"note", "Use the public ID from setup. Never ask for their signing key or recovery words. All active keys for this account inherit the role." }
						div { class:"field inline",
							if !recipient.is_empty() { {flower(recipient,40)} }
							input { id:"recipient", name:"account", required:true, "data-current":escape_attr(&self.account_id), pattern:"[0-9a-fA-F]{{64}}",
								placeholder:"Public account ID", value:escape_attr(recipient), autocomplete:"off", spellcheck:"false",
								autocapitalize:"none", title:"Enter the recipient’s 64-character hexadecimal account ID" }
						}
						div { hidden:parents.len()+usize::from(self.access.operator)<=1,
							label { r#for:"authority", "Grant under" }
							select { class:"field", name:"parent", id:"authority",
								if self.access.operator { option { value:"", "Chain operator" } }
								for g in &parents {
									option {
										value:escape_attr(&g.id), "data-scope":escape_attr(g.character.as_deref().unwrap_or_default()),
										"data-end":g.expires_at.unwrap_or_default().to_string(),
										"data-roles":roles.iter().filter(|r|g.privilege.covers(r.privilege)).map(|r|r.value).collect::<Vec<_>>().join(" "),
										"{role(g.privilege).name}" if let Some(ch)=&g.character {" · {ch}"} " · {short(&g.id)} · {expiry(g.expires_at)}"
									}
								}
							}
						}
						label { r#for:"grant-role", "Role" }
						select { class:"field", name:"privilege", id:"grant-role",
							for r in &roles { option { value:r.value, selected:r.privilege==CharacterEditor, "{r.name}" } }
						}
						div { id:"editor-scope", hidden:!available(role(CharacterEditor)),
							div { class:"field-label", id:"scope-label", "Scope" }
							div { class:"radios inline", role:"group", aria_labelledby:"scope-label",
								label { input { r#type:"radio", name:"scope", value:"all", id:"all-characters", checked:true } "All characters" }
								label { input { r#type:"radio", name:"scope", value:"one", id:"one-character", disabled:self.characters.is_empty() } "One character" }
							}
							select { class:"field", name:"character", aria_label:"Character",
								option { value:"", "Choose a character" }
								for ch in &self.characters {
									{
										let id=ch["character_id"].as_str().unwrap_or_default();
										let name=ch["display_name"].as_str().unwrap_or(id);
										let image=if ch["has_image"]==true {format!("/proxy/characters/{}/image",urlencoding_lite(id))} else {String::new()};
										rsx! { option { value:escape_attr(id), "data-name":escape_attr(name), "data-image":image, "{name} · {id}" } }
									}
								}
							}
						}
						div { class:"double",
							div { label { r#for:"expires", "Expires" } input { class:"field", id:"expires", r#type:"date", name:"expires" } }
							div { div { class:"field-label", "Time zone" } div { class:"inline field", "UTC" {icon("globe",18)} } }
						}
						label { class:"toggle", input { r#type:"checkbox", name:"delegable", value:"yes" } "Allow the recipient to delegate this access" }
					}
					aside {
						div { class:"eyebrow", "Access preview" }
						for r in roles {
							div { "data-preview":r.value, hidden:true,
								{r.seal(true)}
								h2 { "{r.name}" }
								p { class:"ends" }
								{r.abilities(None)}
							}
						}
						div { class:"actions",
							a { class:"btn quiet", href:"/access", "Cancel" }
							button { class:"btn primary", r#type:"submit", "Review grant" {icon("arrow",18)} }
						}
					}
				}
			}
		}
	}

	fn review(&self) -> Element {
		let review = &self.review;
		let Some(r) = ROLES.into_iter().find(|r| review["privilege"] == r.value) else {
			return rsx! { main { {crumb("/access","Access")} p { class:"err","Invalid grant." } } };
		};
		let id = review["account"].as_str().unwrap_or_default();
		let ch = review["character"].as_str();
		let scope = self.scope(r, ch);
		let back = format!("/access?tab=grant&selected={}", urlencoding_lite(id));
		rsx! {
			main { class:"signing", {crumb(&back,"Return to grant")}
				div { class:"split",
					section {
						div { class:"eyebrow", "Grant access" }
						h1 { "Review and sign" }
						p { "Confirm the recipient’s public account ID and the permissions this grant adds." }
						div { class:"identity",
							{flower(id,76)}
							h2 { {self.identity(id)} }
							div { class:"fullid", "{id}" }
							{copy(id,"Copy account ID")}
						}
						{r.abilities(Some(review["delegable"]==true))}
					}
					aside {
						div { class:"eyebrow", "Grant summary" }
						div { class:"selected inline",
							if let Some(id)=ch { {self.art(id)} } else { {r.seal(false)} }
							div { h3 { "{r.name}" } p { "{scope}" if let Some(id)=ch {" only · {id}"} } }
						}
						div { class:"pairs",
							{pair("Can delegate",if review["delegable"]==true {"Yes"} else {"No"})}
							{pair("Expires",&expiry(review["expires_at"].as_i64()))}
							if let Some(parent)=review["parent"].as_str() { {pair("Parent grant",parent)} } else { {pair("Authority","Chain operator")} }
						}
						{self.sign_form(false,&back)}
					}
				}
			}
		}
	}

	fn sign_form(&self, revoke: bool, back: &str) -> Element {
		let token = self.review["token"].as_str().unwrap_or_default();
		rsx! {
			form { id:"sign-form", "data-key":escape_attr(&self.key_id), "data-account":escape_attr(&self.account_id), "data-intent":escape_attr(&self.review["intent"].to_string()), method:"post", action:"/access/sign", autocomplete:"off",
				input { r#type:"hidden", name:"csrf", value:escape_attr(&self.csrf) }
				input { r#type:"hidden", name:"token", value:escape_attr(token) }
				p { class:"note", "Signing as " span { class:"slug", "{self.account_id}" } }
				{super::signing_options(false)}
				div { id:"saved", hidden:true }
				div { id:"auth-status", role:"status" }
				input { r#type:"hidden", name:"transaction" }
				label { r#for:"seed_hex", "Your signing key" }
				div { class:"field inline",
					{icon("key",21)}
					input { id:"seed_hex", r#type:"password", autocomplete:"off", spellcheck:"false", required:true,
						placeholder:"Signing key or recovery words", autocapitalize:"none" }
					button { r#type:"button", class:"icon-button", id:"reveal", aria_label:"Show signing key", aria_pressed:"false", {icon("eye",21)} }
				}
				div { class:"actions",
					a { class:"btn quiet", href:escape_attr(back), "Cancel" }
					button { r#type:"submit", disabled:true, class:if revoke {"btn destructive"} else {"btn primary"}, {icon("key",19)}
						if revoke {"Sign revocation"} else {"Sign grant"}
					}
				}
				p { class:"inline note", {icon("shield",19)} "Your browser signs this exact change. Only the signed transaction is sent." }
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	fn render(data: Value) -> String {
		dioxus_ssr::render_element(rsx! { AccessPanel {data} })
	}

	fn panel(tab: &str) -> Value {
		let grants = json!([
			{"account":"alice","grantor":"issuer","id":"first","privilege":"character_curator","at_unix":1,"active":true,"delegable":true},
			{"account":"bob","grantor":"alice","id":"second","parent":"first","privilege":"character_editor","character":"rose","at_unix":2,"active":true,"delegable":true},
			{"account":"chris","grantor":"bob","id":"third","parent":"second","privilege":"character_editor","character":"rose","at_unix":3,"active":true,"delegable":false},
			{"account":"chris","grantor":"issuer","id":"fourth","privilege":"auditor","at_unix":4,"active":true,"delegable":false},
			{"account":"dana","grantor":"issuer","id":"fifth","privilege":"auditor","at_unix":5,"active":false,"delegable":false,"revoked_at":6,"revoked_by":"issuer","revoke_id":"removed"}
		]);
		json!({"account_id":"issuer","access":Access {admin:true, operator:true, ..Default::default()},
			"tab":tab,"grants":grants,"now":10,"csrf":"csrf-token","characters":[{"character_id":"rose","display_name":"A \"Rose\" <flower>"}]})
	}

	#[test]
	fn labels_are_escaped_and_ids_stay_visible() {
		let mut data = panel("people");
		data["labels"] = json!({"alice":"<script>Test</script>", "issuer":"Rae"});
		let html = render(data);
		assert!(html.contains("Rae") && html.contains("alice") && html.contains("bob"));
		assert!(html.contains("&lt;script&gt;") && !html.contains("<script>"));
	}

	#[test]
	fn active_directory_groups_grants_and_history_retains_revocations() {
		let people = render(panel("people"));
		assert_eq!(people.matches("class=\"line entry\"").count(), 3);
		assert!(!people.contains("dana"));
		let history = render(panel("history"));
		assert!(history.contains("removed"));
		assert!(history.contains("dana"));
		assert!(history.contains("revoked"));
	}

	#[test]
	fn controls_follow_issuer_permissions_and_escape_catalog_attributes() {
		let mut data = panel("grant");
		data["access"] = json!(Access { parents: vec!["first".into()], ..Default::default() });
		data["account_id"] = json!("alice");
		let form = render(data.clone());
		assert!(form.contains("value=\"character_editor\""));
		assert!(!form.contains("value=\"administrator\""));
		assert!(form.contains("data-name=\"A &quot;Rose&quot; &lt;flower&gt;\""));
		assert!(!form.contains("seed_hex"));
		data["tab"] = json!("account");
		data["selected"] = json!("alice");
		assert!(!render(data.clone()).contains("Review revocation"));
		data["selected"] = json!("bob");
		assert!(render(data).contains("Review revocation"));
	}

	#[test]
	fn review_lists_all_descendants_and_independent_grants_and_asks_for_a_fresh_key() {
		let mut data = panel("review");
		data["review"] = json!({"token":"review-token","grant_id":"first"});
		let html = render(data);
		assert!(html.contains("3 grants will end"));
		assert!(html.contains("Grant third"));
		assert!(html.contains("chris keeps Auditor"));
		assert!(html.contains("value=\"review-token\""));
		assert!(!html.contains("name=\"seed_hex\""));
		assert!(html.contains("name=\"transaction\""));
		assert!(!html.contains("name=\"grant_id\""));
		assert!(!html.contains("name=\"account\""));
	}

	#[test]
	fn warns_about_losing_the_last_delegable_administrator() {
		let mut data = panel("revoke");
		data["selected"] = json!("first");
		data["grants"][0]["privilege"] = json!("administrator");
		assert!(render(data.clone()).contains("last administrator grant"));
		data["grants"][3]["privilege"] = json!("administrator");
		data["grants"][3]["delegable"] = json!(true);
		assert!(!render(data).contains("last administrator grant"));
	}

	#[test]
	fn empty_or_incomplete_data_cannot_offer_invalid_actions() {
		assert!(render(Value::Null).contains("Could not load access records."));
		let mut data = panel("people");
		data["grants"] = json!([]);
		data["access"] = json!(Access { parents: vec!["missing".into()], ..Default::default() });
		let html = render(data.clone());
		assert!(html.contains("No active grants match"));
		assert!(!html.contains("tab=grant"));
		data["tab"] = json!("revoke");
		data["selected"] = json!("missing");
		assert!(!render(data).contains("revoke-form"));
	}

	#[test]
	fn rejects_non_hex_recipient_prefill_and_escapes_filter_input() {
		let mut data = panel("grant");
		let bad = format!("{:x<64}", "bad\" autofocus=\"true");
		data["selected"] = json!(bad);
		assert!(!render(data.clone()).contains("autofocus"));
		data["tab"] = json!("history");
		assert!(!render(data).contains("bad\" autofocus"));
	}
}
