//! Browser smoke-test hook (web only, opt-in with `?smoke` in the page URL).
//!
//! The canvas has no DOM for a headless browser to query, so when the page is
//! loaded with `?smoke` this publishes a small JSON snapshot on
//! `#bevy-canvas[data-apakan-smoke]` a few times a second:
//!
//! - `screen`: `"shell"` or `"match"`
//! - `buttons`: every UI button with its label and centre in CSS pixels
//! - `match`: turn, status, warning, and `clicks`, the canvas points (CSS
//!   pixels) that make one legal move for the local human, or `[]` when it is
//!   not their turn
//!
//! The smoke driver (`packaging/web/smoke`) clicks those points with real
//! mouse events, so input, picking and rules run exactly as for a player. It
//! never changes game state itself. Without `?smoke` the system does nothing.

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};

use super::{hit_bench, world_v, ConfigRes, PlayState, UiLayout};
use crate::game::Action;
use crate::shell::AppScreen;

pub(super) fn plugin(app: &mut App) {
	// Capture the opt-in before an incoming game invite normalizes the route.
	// Waiting until Last can lose the query on the very first update.
	let _ = enabled();
	app.add_systems(Last, publish_snapshot.run_if(enabled));
}

fn enabled() -> bool {
	#[cfg(target_arch = "wasm32")]
	{
		static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
		*ON.get_or_init(|| {
			web_sys::window()
				.and_then(|w| w.location().search().ok())
				.is_some_and(|s| s.contains("smoke"))
		})
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		false
	}
}

#[allow(clippy::too_many_arguments)]
fn publish_snapshot(
	mut frames: Local<u32>,
	desk: Res<super::Desk>,
	prefs: Res<super::Preferences>,
	screen: Res<State<AppScreen>>,
	buttons: Query<(&Interaction, &ComputedNode, &UiGlobalTransform, &Children)>,
	texts: Query<&Text>,
	play: Res<PlayState>,
	cfg: Res<ConfigRes>,
	layout: Res<UiLayout>,
	cam: Res<super::camera::BoardCamera>,
	cameras: Query<(&Camera, &GlobalTransform)>,
) {
	*frames += 1;
	if *frames % 4 != 0 {
		return;
	}
	let mut out = serde_json::Map::new();
	let screen_name = match screen.get() {
		AppScreen::Shell => "shell",
		AppScreen::Match => "match",
	};
	out.insert("screen".into(), screen_name.into());
	out.insert("characters".into(), prefs.characters.into());
	out.insert("details".into(), desk.enlarged.is_some().into());
	out.insert("viewport".into(), serde_json::json!([layout.width, layout.height]));
	out.insert("frame".into(), (*frames).into());
	let mut list = Vec::new();
	for (_, node, xf, children) in &buttons {
		let label: String = children
			.iter()
			.filter_map(|c| texts.get(c).ok())
			.map(|t| t.0.clone())
			.collect::<Vec<_>>()
			.join(" ");
		let s = node.inverse_scale_factor();
		let c = xf.translation * s;
		let size = node.size() * s;
		if size.x <= 0.0 || size.y <= 0.0 {
			continue;
		}
		list.push(
			serde_json::json!({ "label": label, "x": c.x, "y": c.y, "w": size.x, "h": size.y }),
		);
	}
	out.insert("buttons".into(), list.into());
	if *screen.get() == AppScreen::Match {
		out.insert("match".into(), match_snapshot(&play, &cfg, &layout, &cam, &cameras));
	}
	write(&serde_json::Value::Object(out).to_string());
}

fn match_snapshot(
	play: &PlayState,
	cfg: &ConfigRes,
	layout: &UiLayout,
	cam: &super::camera::BoardCamera,
	cameras: &Query<(&Camera, &GlobalTransform)>,
) -> serde_json::Value {
	// Never publish private picks, click targets or cap warnings to the DOM.
	let drafting = play
		.remote
		.as_ref()
		.is_some_and(|r| r.phase == apa_kan_view::GamePhase::Drafting);
	let provisional = play.remote.as_ref().is_some_and(|r| r.session.provisional().is_some());
	let status = if provisional { crate::game::GameStatus::InProgress } else { play.game.status() };
	let over = status.is_over();
	let points: Vec<Vec2> = if drafting || over || cam.intro_active() {
		Vec::new()
	} else {
		next_clicks(play, cfg, layout, cam)
	};
	let clicks: Vec<serde_json::Value> = match cameras.iter().next() {
		Some((camera, cam_tf)) => points
			.iter()
			.filter_map(|p| camera.world_to_viewport(cam_tf, p.extend(0.0)).ok())
			.map(|v| serde_json::json!([v.x, v.y]))
			.collect(),
		None => Vec::new(),
	};
	// The browser can replay specific puzzle routes without embedding a
	// solver in the client. Respect the current camera and remaining hand.
	let mut nodes = Vec::new();
	let mut hand = Vec::new();
	if play.game.rules().solo {
		let l = super::desk::Layout::new(layout.width, layout.height);
		let screen = |p: Vec2| [layout.width / 2. + p.x, layout.height / 2. - p.y];
		for &pos in play.game.board().positions() {
			nodes.push(screen(cam.to_world(world_v(layout, pos))));
		}
		let player = crate::game::Player::One;
		let count = play.game.bench(player).len();
		for i in 0..count {
			hand.push(screen(l.rack(player, i, count, true).0));
		}
	}
	serde_json::json!({
		"setup": play.setup.is_some(),
		"turn": play.game.turn_count(),
		"player": play.game.current_player().label(),
		"over": over,
		"status": format!("{status:?}"),
		"log": play.log,
		"warning": if drafting { "" } else { play.warning.as_str() },
		"selection": if drafting || provisional {String::new()} else {format!("{:?}", play.selection)},
		"provisional": provisional,
		"network": play.remote.as_ref().map(|r|r.status()),
		"clicks": clicks,
		"zoom": cam.view.zoom,
		"pan": cam.view.pan,
		"solo": play.game.rules().solo,
		"deal": play.deal.map(|i|i+1),
		"moves": play.history.entries.len().saturating_sub(1),
		"patrol": play.game.last_bot_moves(),
		"nodes": nodes,
		"hand": hand,
		"board": play.game.board().name(),
		"crown_filled": play.game.crown_progress().0,
		"crown_total": play.game.crown_progress().1,
		"puzzle_progress": play.game.puzzle_progress(),
		"intro": cam.intro_active(),
	})
}

/// World points that make one legal action for the local human right now.
fn next_clicks(
	play: &PlayState,
	cfg: &ConfigRes,
	layout: &UiLayout,
	cam: &super::camera::BoardCamera,
) -> Vec<Vec2> {
	let l = super::desk::Layout::new(layout.width, layout.height);
	if let Some(session) = play.setup.as_ref() {
		let human = match session.actor_player() {
			Some(p) => cfg.actor(p).is_human(),
			None => true,
		};
		if !human {
			return Vec::new();
		}
		let confirm = || vec![l.confirm()];
		if session.can_confirm() {
			return confirm();
		}
		let len = session.pool_tiles().len();
		for i in 0..len {
			if session.selected.contains(&i) {
				continue;
			}
			let mut probe = session.clone();
			if probe.toggle(i).is_ok() {
				return vec![l.grid(i, len).0];
			}
		}
		return Vec::new();
	}
	let current = play.game.current_player();
	if !cfg.actor(current).is_human()
		|| play.remote.as_ref().is_some_and(|r| r.can_act(&play.game).is_err())
	{
		return Vec::new();
	}
	if play.selection != super::Selection::None {
		// Clear a half-made selection first (clicking empty space resets it).
		return Vec::new();
	}
	let node_pos = |id| cam.to_world(world_v(layout, play.game.board().position(id)));
	for action in play.game.legal_actions() {
		match action {
			Action::Move { from, to } => return vec![node_pos(from), node_pos(to)],
			Action::Add { bench_index, node } => {
				let bench = l
					.rack(
						current,
						bench_index,
						play.game.bench(current).len(),
						play.game.rules().solo,
					)
					.0;
				if hit_bench(&play.game, layout, current, bench) != Some(bench_index) {
					continue;
				}
				let dest = node_pos(node);
				// Fitted trees can park a spawn on the P1 bench; skip those
				// so the smoke driver does not click a tile instead of a node.
				if play.game.rules().solo && dest.y < layout.p1_bench_top() + layout.tile_radius {
					continue;
				}
				return vec![bench, dest];
			}
			_ => {}
		}
	}
	Vec::new()
}

fn write(json: &str) {
	#[cfg(target_arch = "wasm32")]
	{
		if let Some(el) = web_sys::window()
			.and_then(|w| w.document())
			.and_then(|d| d.get_element_by_id("bevy-canvas"))
		{
			let _ = el.set_attribute("data-apakan-smoke", json);
		}
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		let _ = json;
	}
}
