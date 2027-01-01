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
	windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
	(desk, tips): (Res<super::Desk>, Res<super::tips::Tips>),
	prefs: Res<super::Preferences>,
	screen: Res<State<AppScreen>>,
	shell: Res<crate::shell::ShellState>,
	buttons: Query<(
		&Interaction,
		&ComputedNode,
		&UiGlobalTransform,
		Option<&Children>,
		Option<&crate::shell::LessonControl>,
		Option<&Name>,
	)>,
	texts: Query<&Text>,
	play: Res<PlayState>,
	cfg: Res<ConfigRes>,
	layout: Res<UiLayout>,
	cam: Res<super::camera::BoardCamera>,
	cameras: Query<(&Camera, &GlobalTransform)>,
	(mouse, touches): (Res<ButtonInput<MouseButton>>, Res<bevy::input::touch::Touches>),
	halos: Query<(), With<super::desk::PressHalo>>,
	(new_faces, illustration): (
		Query<(), Added<super::TileFace>>,
		Query<Entity, With<super::illustration::Illustration>>,
	),
) {
	*frames += 1;
	// Observe the exact update that handled input, even on slow CI hardware.
	// Never expose hosted draft activity or change its sampling cadence.
	let local = *screen.get() == AppScreen::Match && play.remote.is_none();
	let pressed = local
		&& (mouse.just_pressed(MouseButton::Left) || touches.iter_just_pressed().next().is_some());
	let released = local
		&& (mouse.just_released(MouseButton::Left)
			|| touches.iter_just_released().next().is_some());
	if *screen.get() == AppScreen::Match && *frames % 4 != 0 && !pressed && !released {
		return;
	}
	let mut out = serde_json::Map::new();
	if local {
		out.insert(
			"input".into(),
			serde_json::json!({
				"pressed": pressed,
				"released": released,
				"halo": !halos.is_empty(),
				"new_faces": new_faces.iter().count(),
			}),
		);
	}
	let screen_name = match screen.get() {
		AppScreen::Shell => "shell",
		AppScreen::Match => "match",
	};
	out.insert("screen".into(), screen_name.into());
	out.insert("characters".into(), prefs.characters.into());
	out.insert("rim_style".into(), prefs.rim_name().into());
	out.insert("ring_palette".into(), prefs.palette.label().into());
	out.insert("details".into(), desk.enlarged.is_some().into());
	if let Ok(window) = windows.single() {
		out.insert("viewport".into(), serde_json::json!([window.width(), window.height()]));
	}
	out.insert("frame".into(), (*frames).into());
	let mut list = Vec::new();
	for (_, node, xf, children, learn, name) in &buttons {
		let label: String = children
			.into_iter()
			.flat_map(|cs| cs.iter())
			.filter_map(|c| texts.get(c).ok())
			.map(|t| t.0.clone())
			.collect::<Vec<_>>()
			.join(" ");
		let label = if label.is_empty() { name.map_or("", Name::as_str) } else { &label };
		let s = node.inverse_scale_factor();
		let c = xf.translation * s;
		let size = node.size() * s;
		if size.x <= 0.0 || size.y <= 0.0 {
			continue;
		}
		list.push(
			serde_json::json!({ "label": label, "action":learn.map(|a|format!("{:?}",a.0)), "x": c.x, "y": c.y, "w": size.x, "h": size.y }),
		);
	}
	out.insert("buttons".into(), list.into());
	if *screen.get() == AppScreen::Shell {
		if let Some(p) = &shell.practice {
			out.insert("tutorial".into(),serde_json::json!({
				"lesson":format!("{:?}",p.course), "step":p.step+1, "solved":p.solved, "hint":p.hint,
				"feedback":p.feedback, "selected":p.selected.map(|a|format!("{a:?}")), "focus":shell.lesson_focus().map(|a|format!("{a:?}")),
				"actions":usize::from(p.chain_moves).max(usize::from(p.solved||p.phase>0))+if p.course==crate::tutorial::Course::Puzzle{p.step}else{0}, "phase":p.phase
			}));
		}
	}
	if *screen.get() == AppScreen::Match {
		out.insert("control_tip".into(), desk.controls.topic.map(|t| format!("{t:?}")).into());
		out.insert("control_touch".into(), tips.touch.into());
		if let Ok(entity) = illustration.single() {
			out.insert("illustration".into(), entity.to_string().into());
		}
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
	let over = status.is_over() || play.remote.as_ref().is_some_and(|r| r.ranked_over());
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
	if play.game.rules().solo || (play.remote.is_none() && play.setup.is_none()) {
		let l = super::desk::Layout::new(layout.width, layout.height);
		let screen = |p: Vec2| [layout.width / 2. + p.x, layout.height / 2. - p.y];
		for &pos in play.game.board().positions() {
			nodes.push(screen(cam.to_world(world_v(layout, pos))));
		}
		let player = play.game.current_player();
		let count = play.game.bench(player).len();
		for i in 0..count {
			hand.push(
				l.rack_slot(
					player,
					i,
					count,
					play.game.rules().solo,
					play.rack_page[player.index()],
				)
				.map(|(pos, _)| screen(pos)),
			);
		}
	}
	serde_json::json!({
		"setup": play.setup.is_some(),
		"turn": play.game.turn_count(),
		"remaining": play.game.remaining_ms(play.game.current_player()),
		"player": play.game.current_player().label(),
		"over": over,
		"hold": play.game.pattern_hold().filter(|_|!over).map(|h|h.masks.iter().map(|m|m.nodes()).collect::<Vec<_>>()),
		"status": format!("{status:?}"),
		"log": play.log,
		"notice": if play.game.rules().solo { play.notice.as_ref().map(|(text, _)| text) } else { None },
		"warning": if drafting { "" } else { play.warning.as_str() },
		"selection": if drafting || provisional {String::new()} else {format!("{:?}", play.selection)},
		"provisional": provisional,
		"network": play.remote.as_ref().map(|r|r.status()),
		"ranked": play.remote.as_ref().and_then(|r|r.ranked.as_ref()?.score()).map(|score|serde_json::json!({"outcome":score.outcome,"winner":score.winner,"delta":score.delta})),
		"rival": if play.remote.is_none() {crate::rivals::profile(cfg.bot2).map(|r|r.name)} else {None},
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
		if l.phone {
			return session.draft_clicks(l);
		}
		// Exercise completion under the cap by trying the most expensive tiles first.
		let pool = session.pool_tiles();
		let len = pool.len();
		let mut order: Vec<_> = (0..len).collect();
		order.sort_by_key(|&i| std::cmp::Reverse(pool[i].cost()));
		for i in order {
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
				let Some((bench, _)) = l.rack_slot(
					current,
					bench_index,
					play.game.bench(current).len(),
					play.game.rules().solo,
					play.rack_page[current.index()],
				) else {
					continue;
				};
				if hit_bench(play, layout, current, bench) != Some(bench_index) {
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

#[cfg(test)]
#[test]
fn native_hot_seat_uses_the_browser_crown_route() -> Result<(), String> {
	for (width, height) in [(1280., 800.), (390., 844.), (320., 568.)] {
		play_crown_route(width, height)?;
	}
	Ok(())
}

#[cfg(test)]
fn play_crown_route(width: f32, height: f32) -> Result<(), String> {
	use super::{
		apply_action, click_action, complete_setup_if_ready, play_state_from_config,
		try_click_setup, GameConfig, Selection,
	};
	use crate::game::{EndReason, GameStatus, Player};
	let cfg = ConfigRes(GameConfig::parse([
		"--bot1",
		"human",
		"--bot2",
		"human",
		"--seed",
		"8",
		"--no-games-log",
	])?);
	let mut play = play_state_from_config(&cfg.0);
	// Draft on desktop to keep the fixture's pick order, then resize for play.
	// Match sync_layout: full-window coordinates put sites under the HUD.
	let layout = UiLayout(
		super::desk::Layout::new(1280., 800.).view(cfg.rules.bag_size as usize, cfg.rules.solo),
	);
	let cam = super::camera::BoardCamera::from_config(&cfg.0);
	for _ in 0..27 {
		if play.setup.as_ref().is_some_and(|s| s.can_confirm()) {
			play.setup.as_mut().ok_or("expected draft")?.confirm_human()?;
		} else {
			let point = next_clicks(&play, &cfg, &layout, &cam)
				.into_iter()
				.next()
				.ok_or("missing pick")?;
			try_click_setup(&mut play, &layout, point);
		}
	}
	complete_setup_if_ready(&mut play, None);
	assert!(play.setup.is_none());
	assert!(super::tips::help_available(&play, false));
	assert!(!super::tips::help_available(&play, true));
	let l = super::desk::Layout::new(width, height);
	let layout = UiLayout(l.view(cfg.rules.bag_size as usize, cfg.rules.solo));
	let moves: Vec<(String, usize, u8)> =
		serde_json::from_str(include_str!("../../../../packaging/web/smoke/crown.json"))
			.map_err(|e| e.to_string())?;
	for (i, (kind, source, to)) in moves.into_iter().enumerate() {
		let p = play.game.current_player();
		let site = |node| cam.to_world(world_v(&layout, play.game.board().position(node)));
		let origin = match kind.as_str() {
			"ADD" => {
				l.rack_slot(p, source, play.game.bench(p).len(), false, play.rack_page[p.index()])
					.ok_or("fixture tile not visible")?
					.0
			}
			"MOVE" => site(source as u8),
			_ => return Err("unexpected fixture action".into()),
		};
		let dest = site(to);
		assert_eq!(click_action(&mut play, &layout, origin, cam.to_board(origin)), None);
		assert_ne!(play.selection, Selection::None);
		let action = click_action(&mut play, &layout, dest, cam.to_board(dest))
			.ok_or("missing destination action")?;
		apply_action(&mut play, action);
		assert_eq!(
			play.game.turn_count(),
			i as u32 + 1,
			"{width}x{height}: {kind} {source} -> {to}: {}",
			play.warning
		);
		if i == 21 {
			let hold = play.game.pattern_hold().ok_or("expected Crown")?;
			assert_eq!(hold.player, Player::Two);
			assert!(!super::tips::help_available(&play, false));
			assert_eq!(hold.masks[0].nodes(), [10, 11, 13, 14, 15]);
			assert_eq!(play.game.current_player(), Player::One);
		}
	}
	assert_eq!(
		play.game.status(),
		GameStatus::Won { winner: Player::Two, reason: EndReason::PatternHold }
	);
	Ok(())
}
