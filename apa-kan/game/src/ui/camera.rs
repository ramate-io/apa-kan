//! Board pan/zoom. Camera2d stays identity; a [`BoardRoot`] transform
//! scales and translates board meshes so H2H default framing is unchanged
//! (identity view) and HUD / benches / toasts stay in screen space.

use std::cell::Cell;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use apa_kan_core::camera::{
	clamp_pan, clamp_zoom, fit_view, lerp_view, world_to_board, Aabb, CameraConfig, CameraView,
};

use super::{PlayState, UiLayout};
use crate::config::GameConfig;
use crate::control_tips::{Input, Topic};
use crate::shell::AppScreen;

thread_local! {
	static VIEW_PARENT: Cell<Option<Entity>> = const { Cell::new(None) };
}

/// Parent for board-space DynamicView entities this frame.
pub(super) fn set_board_parent(parent: Option<Entity>) {
	VIEW_PARENT.set(parent);
}

pub(super) fn attach_view(commands: &mut Commands, entity: Entity) {
	if let Some(parent) = VIEW_PARENT.get() {
		commands.entity(parent).add_child(entity);
	}
}

#[derive(Component)]
pub struct BoardRoot;

#[derive(Clone, Copy, Debug)]
pub enum Intro {
	Off,
	Hold { elapsed: f32, full: CameraView, spawn: CameraView },
	Zoom { elapsed: f32, full: CameraView, spawn: CameraView },
}

#[derive(Resource, Clone, Debug)]
pub struct BoardCamera {
	pub view: CameraView,
	pub cfg: CameraConfig,
	pub dragging: bool,
	last_cursor: Option<Vec2>,
	pinch: Option<f32>,
	pub follow: Option<[f32; 2]>,
	pub fit_pending: bool,
	pub intro: Intro,
}

impl BoardCamera {
	pub fn from_config(cfg: &GameConfig) -> Self {
		Self {
			view: CameraView::identity(),
			cfg: cfg.camera,
			dragging: false,
			last_cursor: None,
			pinch: None,
			follow: None,
			fit_pending: cfg.puzzle.is_some(),
			intro: Intro::Off,
		}
	}

	pub fn intro_active(&self) -> bool {
		!matches!(self.intro, Intro::Off)
	}

	pub fn finish_intro(&mut self, to_spawn: bool) {
		match self.intro {
			Intro::Hold { full, spawn, .. } | Intro::Zoom { full, spawn, .. } => {
				self.view = if to_spawn { spawn } else { full };
			}
			Intro::Off => {}
		}
		self.intro = Intro::Off;
		self.fit_pending = false;
		self.follow = None;
	}

	pub fn to_board(&self, world: Vec2) -> Vec2 {
		let p = world_to_board([world.x, world.y], self.view);
		Vec2::new(p[0], p[1])
	}

	pub fn to_world(&self, local: Vec2) -> Vec2 {
		let p = apa_kan_core::camera::board_to_world([local.x, local.y], self.view);
		Vec2::new(p[0], p[1])
	}
}

pub fn plugin(app: &mut App) {
	app.add_systems(OnEnter(AppScreen::Match), reset_on_enter);
}

fn reset_on_enter(mut cam: ResMut<BoardCamera>, cfg: Res<super::ConfigRes>) {
	*cam = BoardCamera::from_config(&cfg.0);
}

fn board_aabb(play: &PlayState, layout: &UiLayout) -> Aabb {
	let mut pts: Vec<[f32; 2]> = play
		.game
		.board()
		.positions()
		.iter()
		.map(|p| layout.board_to_world(*p))
		.collect();
	if let Some(p) = crate::puzzle_catalog::by_name(play.game.board().name()) {
		let r = f64::from(p.extent.min(5.34));
		pts.extend([layout.board_to_world([-r, -r]), layout.board_to_world([r, r])]);
	}
	Aabb::from_points(&pts).unwrap_or(Aabb { min: [-1.0, -1.0], max: [1.0, 1.0] })
}

fn window_size(windows: &Query<&Window, With<PrimaryWindow>>) -> [f32; 2] {
	windows
		.iter()
		.next()
		.map(|w| [w.width().max(1.0), w.height().max(1.0)])
		.unwrap_or([1280.0, 900.0])
}

fn slot_size(_play: &PlayState, layout: &UiLayout) -> [f32; 2] {
	// Fit the centered board clear of the larger of the two fixed bands.
	let v = super::desk::Layout::new(layout.width, layout.height).puzzle_viewport();
	let band = v.min.y.max(layout.height - v.max.y);
	[(layout.width - 12.).max(80.), (layout.height - 2. * band).max(80.)]
}

pub(super) fn cropped(cam: &BoardCamera, play: &PlayState, layout: &UiLayout) -> bool {
	let slot = slot_size(play, layout);
	let size = board_aabb(play, layout).size();
	(0..2).any(|axis| size[axis] * cam.view.zoom > slot[axis] + 1.)
}

pub fn fit_now(cam: &mut BoardCamera, play: &PlayState, layout: &UiLayout, _window: [f32; 2]) {
	cam.intro = Intro::Off;
	let bounds = board_aabb(play, layout);
	cam.view = fit_view(
		bounds,
		slot_size(play, layout),
		cam.cfg.fit_margin,
		cam.cfg.zoom_min,
		cam.cfg.zoom_max,
	);
	cam.follow = None;
	cam.fit_pending = false;
}

fn spawn_aabb(play: &PlayState, layout: &UiLayout) -> Aabb {
	let board = play.game.board();
	let mut pts: Vec<[f32; 2]> = Vec::new();
	for &id in board.spawns() {
		pts.push(layout.board_to_world(board.position(id)));
		for &n in board.neighbors(id) {
			pts.push(layout.board_to_world(board.position(n)));
		}
	}
	Aabb::from_points(&pts).unwrap_or_else(|| board_aabb(play, layout))
}

fn begin_intro(cam: &mut BoardCamera, play: &PlayState, layout: &UiLayout) {
	let slot = slot_size(play, layout);
	let full = fit_view(
		board_aabb(play, layout),
		slot,
		cam.cfg.fit_margin,
		cam.cfg.zoom_min,
		cam.cfg.zoom_max,
	);
	let spawn = fit_view(
		spawn_aabb(play, layout),
		slot,
		cam.cfg.fit_margin * 0.65,
		cam.cfg.zoom_min,
		cam.cfg.zoom_max,
	);
	// Start at the roots, then pull back to reveal the whole crown.
	cam.view = spawn;
	cam.follow = None;
	cam.fit_pending = false;
	if crate::puzzle_catalog::guidance(play.game.board().name()).is_some()
		|| cam.cfg.intro_hold_secs <= 0.0 && cam.cfg.intro_zoom_secs <= 0.0
	{
		cam.view = full;
		cam.intro = Intro::Off;
		return;
	}
	cam.intro = Intro::Hold { elapsed: 0.0, full, spawn };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
	Fit,
	Last,
	Selection,
}

fn frame_sites(cam: &mut BoardCamera, play: &PlayState, layout: &UiLayout, target: Target) {
	use super::Selection;
	let game = super::desk::shown(play);
	let mut nodes = Vec::new();
	match target {
		Target::Fit => {}
		Target::Last if play.history.is_live() => nodes.extend(play.last_board_node),
		Target::Last => {}
		Target::Selection => match play.selection {
			Selection::Piece(n) => {
				nodes.push(n);
				nodes.extend(game.legal_destinations(n));
				nodes.extend(game.legal_swap_partners(n));
			}
			Selection::Bench(i) => nodes.extend(game.add_target_nodes_for(i)),
			Selection::Spawn(n) => nodes.push(n),
			Selection::None => {
				if let Some(hold) = game.pattern_hold() {
					for mask in &hold.masks {
						nodes.extend(mask.nodes());
					}
				} else {
					nodes.extend(game.add_target_nodes());
				}
			}
		},
	}
	let pts = nodes
		.into_iter()
		.map(|n| layout.board_to_world(game.board().position(n)))
		.collect::<Vec<_>>();
	let l = super::desk::Layout::new(layout.width, layout.height);
	let v = l.viewport();
	cam.view = if let Some(bounds) = Aabb::from_points(&pts) {
		let mut fit = fit_view(
			bounds,
			v.size().to_array(),
			layout.tile_radius + 6.,
			1.,
			cam.cfg.zoom_max.min(2.1),
		);
		let center = l.world(v.center());
		fit.pan[0] += center.x;
		fit.pan[1] += center.y;
		fit
	} else {
		CameraView::identity()
	};
}

// H2H starts fitted in a subrectangle. Keep the slot center fixed instead
// of pulling the board underneath the side panel or the lower bench.
fn clamp_match(view: &mut CameraView, l: super::desk::Layout) {
	let rect = l.viewport();
	let center = l.world(rect.center());
	let zoom = view.zoom.max(1.);
	let travel = (zoom - 1.) * rect.size() / 2.;
	let origin = (1. - zoom) * center;
	view.pan = Vec2::from_array(view.pan).clamp(origin - travel, origin + travel).to_array();
	view.zoom = zoom;
}

// A pan margin makes it possible to move a zoomed-in edge away from the screen
// boundary. It must not let auto-follow slide an already visible board offscreen.
fn puzzle_pan(view: CameraView, bounds: Aabb, slot: [f32; 2], margin: f32) -> [f32; 2] {
	let mut pan = clamp_pan(view.pan, view.zoom, bounds, slot, margin);
	for axis in 0..2 {
		if bounds.size()[axis] * view.zoom <= slot[axis] {
			pan[axis] = -bounds.center()[axis] * view.zoom;
		}
	}
	pan
}

fn clamp_now(cam: &mut BoardCamera, play: &PlayState, layout: &UiLayout) {
	let bounds = board_aabb(play, layout);
	let slot = slot_size(play, layout);
	cam.view.zoom = clamp_zoom(cam.view.zoom, cam.cfg.zoom_min, cam.cfg.zoom_max);
	cam.view.pan = puzzle_pan(cam.view, bounds, slot, cam.cfg.pan_margin);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn camera_input(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	mouse: Res<ButtonInput<MouseButton>>,
	mut wheel: MessageReader<MouseWheel>,
	windows: Query<&Window, With<PrimaryWindow>>,
	mut cam: ResMut<BoardCamera>,
	play: Res<PlayState>,
	layout: Res<UiLayout>,
	touches: Res<Touches>,
	mut desk: ResMut<super::Desk>,
	mut last_viewport: Local<Option<[f32; 2]>>,
) {
	let blocked = desk.controls.input == Input::Blocked || desk.completion.open();
	let pinching = desk.controls.input == Input::Pinch;
	if play.setup.is_some() || desk.covered() || blocked || (pinching && touches.iter().count() < 2)
	{
		if blocked && layout.is_changed() {
			if play.game.rules().solo {
				fit_now(&mut cam, &play, &layout, window_size(&windows));
			} else {
				cam.view = CameraView::identity();
			}
		}
		cam.pinch = None;
		cam.last_cursor = None;
		cam.dragging = false;
		wheel.clear();
		return;
	}
	let vs = window_size(&windows);
	let puzzle = play.game.rules().solo;
	let l = super::desk::Layout::new(layout.width, layout.height);
	let in_board = |p: Vec2| l.board_viewport(puzzle).contains(p);
	// Pinching also changes the tile radius in UiLayout. Only a change
	// in viewport dimensions should reset the player's zoom and pan.
	let size = [layout.width, layout.height];
	let resized = last_viewport.replace(size) != Some(size);
	if !puzzle {
		if resized {
			cam.view = CameraView::identity();
		}
		if let Some(target) = desk.zoom.take() {
			frame_sites(&mut cam, &play, &layout, target);
		}
	} else if cam.fit_pending {
		begin_intro(&mut cam, &play, &layout);
	} else if layout.is_changed() {
		fit_now(&mut cam, &play, &layout, vs);
	}
	tick_intro(&mut cam, time.delta_secs());
	if keys.just_pressed(KeyCode::KeyF) || keys.just_pressed(KeyCode::Home) {
		if puzzle {
			desk.controls.performed = Some(Topic::Fit);
			fit_now(&mut cam, &play, &layout, vs);
		} else {
			cam.view = CameraView::identity();
		}
	}
	if cam.intro_active() && skip_intro_requested(&keys, &mouse, &mut wheel, &touches) {
		cam.finish_intro(false);
	}
	let before = cam.view;
	let mut pan_dir = Vec2::ZERO;
	if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::KeyH) {
		pan_dir.x -= 1.0;
	}
	if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::KeyL) {
		pan_dir.x += 1.0;
	}
	if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::KeyK) {
		pan_dir.y += 1.0;
	}
	if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::KeyJ) {
		pan_dir.y -= 1.0;
	}
	if puzzle {
		if keys.pressed(KeyCode::ArrowLeft) {
			pan_dir.x -= 1.0;
		}
		if keys.pressed(KeyCode::ArrowRight) {
			pan_dir.x += 1.0;
		}
		if keys.pressed(KeyCode::ArrowUp) {
			pan_dir.y += 1.0;
		}
		if keys.pressed(KeyCode::ArrowDown) {
			pan_dir.y -= 1.0;
		}
	}
	if pan_dir.length_squared() > 0.0 {
		let step = cam.cfg.pan_speed * time.delta_secs();
		let n = pan_dir.normalize();
		cam.view.pan[0] += n.x * step;
		cam.view.pan[1] += n.y * step;
		cam.follow = None;
	}

	let cursor = windows.iter().next().and_then(|w| w.cursor_position());
	if let Some(c) = cursor.filter(|c| puzzle && in_board(*c)) {
		let edge = cam.cfg.edge_pan_px;
		let mut edge_dir = Vec2::ZERO;
		if c.x <= edge {
			edge_dir.x -= 1.0;
		}
		if c.x >= vs[0] - edge {
			edge_dir.x += 1.0;
		}
		if c.y <= edge {
			edge_dir.y += 1.0;
		}
		if c.y >= vs[1] - edge {
			edge_dir.y -= 1.0;
		}
		if edge_dir.length_squared() > 0.0 && !cam.dragging {
			let step = cam.cfg.edge_pan_speed * time.delta_secs();
			let n = edge_dir.normalize();
			cam.view.pan[0] += n.x * step;
			cam.view.pan[1] += n.y * step;
		}
	}

	if let Some(t) = touches.iter().next().filter(|_| touches.iter().count() == 1) {
		let start = t.start_position();
		if in_board(start) && t.position().distance(start) > 10. {
			let delta = t.delta();
			cam.view.pan[0] += delta.x;
			cam.view.pan[1] -= delta.y;
			cam.follow = None;
		}
	}
	let drag_btn = mouse.pressed(MouseButton::Right) || mouse.pressed(MouseButton::Middle);
	if drag_btn && cursor.is_some_and(in_board) {
		if let Some(c) = cursor {
			if let Some(prev) = cam.last_cursor {
				let delta = c - prev;
				cam.view.pan[0] += delta.x * cam.cfg.drag_sensitivity;
				cam.view.pan[1] -= delta.y * cam.cfg.drag_sensitivity;
				cam.follow = None;
			}
			cam.last_cursor = Some(c);
			cam.dragging = true;
		}
	} else {
		cam.dragging = false;
		cam.last_cursor = cursor;
	}

	for ev in wheel.read() {
		if !cursor.is_some_and(in_board) {
			continue;
		}
		let factor = match ev.unit {
			MouseScrollUnit::Line => {
				if ev.y > 0.0 {
					cam.cfg.zoom_step
				} else if ev.y < 0.0 {
					1.0 / cam.cfg.zoom_step
				} else {
					1.0
				}
			}
			MouseScrollUnit::Pixel => (1.0_f32 + ev.y * cam.cfg.zoom_pixel_scale).max(0.05),
		};
		if (factor - 1.0).abs() > f32::EPSILON {
			zoom_at_cursor(&mut cam, factor, cursor, vs);
			cam.follow = None;
		}
	}

	let mut active = touches.iter().filter(|t| in_board(t.start_position()));
	if let (Some(a), Some(b)) = (active.next(), active.next()) {
		let d = a.position().distance(b.position()).max(1.);
		// Both fingers may already have moved by the first rendered frame.
		let prev = cam
			.pinch
			.unwrap_or_else(|| a.start_position().distance(b.start_position()).max(1.));
		let factor = (d / prev).powf(cam.cfg.pinch_sensitivity);
		zoom_at_cursor(&mut cam, factor, Some((a.position() + b.position()) * 0.5), vs);
		cam.follow = None;
		cam.pinch = Some(d);
	} else {
		cam.pinch = None;
	}

	if !puzzle {
		clamp_match(&mut cam.view, l);
	} else if !cam.intro_active() {
		clamp_now(&mut cam, &play, &layout);
	}
	if !cam.intro_active() {
		if (before.zoom - cam.view.zoom).abs() > f32::EPSILON {
			desk.controls.performed = Some(Topic::Zoom);
		} else if before.pan != cam.view.pan
			&& (cam.dragging || touches.iter().count() == 1 || pan_dir != Vec2::ZERO)
		{
			desk.controls.performed = Some(Topic::Pan);
		}
	}
}

fn tick_intro(cam: &mut BoardCamera, dt: f32) {
	match cam.intro {
		Intro::Off => {}
		Intro::Hold { elapsed, full, spawn } => {
			let elapsed = elapsed + dt;
			if elapsed >= cam.cfg.intro_hold_secs.max(0.0) {
				cam.intro = Intro::Zoom { elapsed: 0.0, full, spawn };
				if cam.cfg.intro_zoom_secs <= 0.0 {
					cam.view = full;
					cam.intro = Intro::Off;
				}
			} else {
				cam.view = spawn;
				cam.intro = Intro::Hold { elapsed, full, spawn };
			}
		}
		Intro::Zoom { elapsed, full, spawn } => {
			let elapsed = elapsed + dt;
			let dur = cam.cfg.intro_zoom_secs.max(0.001);
			let t = cam.cfg.intro_ease.apply(elapsed / dur);
			cam.view = lerp_view(spawn, full, t);
			if elapsed >= dur {
				cam.view = full;
				cam.intro = Intro::Off;
			} else {
				cam.intro = Intro::Zoom { elapsed, full, spawn };
			}
		}
	}
}

fn skip_intro_requested(
	keys: &ButtonInput<KeyCode>,
	mouse: &ButtonInput<MouseButton>,
	wheel: &mut MessageReader<MouseWheel>,
	touches: &Touches,
) -> bool {
	if keys.get_just_pressed().next().is_some() {
		return true;
	}
	if mouse.just_pressed(MouseButton::Left)
		|| mouse.just_pressed(MouseButton::Right)
		|| mouse.just_pressed(MouseButton::Middle)
	{
		return true;
	}
	if wheel.read().next().is_some() {
		return true;
	}
	if touches.iter_just_pressed().next().is_some() {
		return true;
	}
	false
}

fn zoom_at_cursor(cam: &mut BoardCamera, factor: f32, cursor: Option<Vec2>, view_size: [f32; 2]) {
	let old = cam.view.zoom;
	let new = clamp_zoom(old * factor, cam.cfg.zoom_min, cam.cfg.zoom_max);
	if let Some(c) = cursor {
		let world = Vec2::new(c.x - view_size[0] * 0.5, view_size[1] * 0.5 - c.y);
		let local = cam.to_board(world);
		cam.view.zoom = new;
		cam.view.pan = [world.x - local.x * new, world.y - local.y * new];
	} else {
		cam.view.zoom = new;
	}
}

pub(super) fn apply_board_root(
	mut q: Query<&mut Transform, With<BoardRoot>>,
	cam: Res<BoardCamera>,
) {
	for mut tf in &mut q {
		tf.translation.z = -100.;
		tf.translation.x = cam.view.pan[0];
		tf.translation.y = cam.view.pan[1];
		tf.scale = Vec3::new(cam.view.zoom, cam.view.zoom, 1.);
	}
}

pub(super) fn follow_placed(
	desk: Res<super::Desk>,
	time: Res<Time>,
	mut cam: ResMut<BoardCamera>,
	play: Res<PlayState>,
	layout: Res<UiLayout>,
) {
	if desk.controls.blocked()
		|| !play.game.rules().solo
		|| !cam.cfg.follow_placed
		|| cam.intro_active()
	{
		return;
	}
	let Some(target) = cam.follow else {
		return;
	};
	let z = cam.view.zoom;
	let want = [-target[0] * z, -target[1] * z];
	let t = (cam.cfg.follow_lerp * time.delta_secs()).clamp(0.0, 1.0);
	cam.view.pan[0] += (want[0] - cam.view.pan[0]) * t;
	cam.view.pan[1] += (want[1] - cam.view.pan[1]) * t;
	clamp_now(&mut cam, &play, &layout);
}

pub fn note_placed(cam: &mut BoardCamera, layout: &crate::visual::ViewLayout, board_pos: [f64; 2]) {
	if cam.cfg.follow_placed {
		cam.follow = Some(layout.board_to_world(board_pos));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn fit_keeps_both_flowers_on_screen_while_zoom_allows_panning() {
		let board = Aabb { min: [-320., -320.], max: [320., 320.] };
		let slot = [378., 580.];
		let mut view = fit_view(board, slot, 16., 0.28, 2.6);
		view.pan = [35., -36.];
		assert_eq!(puzzle_pan(view, board, slot, 80.), [0., 0.]);
		view.zoom = 0.8;
		assert_eq!(puzzle_pan(view, board, slot, 80.), [35., 0.]);
		view.zoom = 1.5;
		assert_eq!(puzzle_pan(view, board, slot, 80.), [35., -36.]);
	}

	#[test]
	fn match_zoom_preserves_the_site_under_the_fingers_and_fit_restores_identity() {
		for (w, h) in [(320., 568.), (390., 844.), (1280., 800.)] {
			let l = super::super::desk::Layout::new(w, h);
			let focus = l.viewport().center() + Vec2::new(38., -24.);
			let mut cam = BoardCamera::from_config(&GameConfig::default());
			zoom_at_cursor(&mut cam, 1.9, Some(focus), [w, h]);
			clamp_match(&mut cam.view, l);
			let p = l.world(focus);
			assert!(cam.to_board(p).distance(p) < 0.001);
			assert!(cam.to_world(p).distance(p) < 0.001);
			cam.view.pan = [-500., 1200.];
			cam.view.zoom = 0.9;
			clamp_match(&mut cam.view, l);
			assert_eq!(cam.view.zoom, 1.);
			assert_eq!(cam.view.pan, [0., 0.]);
		}
	}
}
