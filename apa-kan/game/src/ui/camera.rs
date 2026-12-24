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
	if matches!(
		play.game.board().name(),
		"Crown Ascent" | "Peacock Court" | "Lily Delta" | "Moon Bridge" | "Firefly Ring"
	) {
		pts.extend([layout.board_to_world([-5.34, -5.34]), layout.board_to_world([5.34, 5.34])]);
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
	// The tree is centered between the title/toolbar and the bench.
	[(layout.width - 12.).max(80.), (layout.height - 214.).max(80.)]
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
	if cam.cfg.intro_hold_secs <= 0.0 && cam.cfg.intro_zoom_secs <= 0.0 {
		cam.view = full;
		cam.intro = Intro::Off;
		return;
	}
	cam.intro = Intro::Hold { elapsed: 0.0, full, spawn };
}

fn clamp_now(cam: &mut BoardCamera, play: &PlayState, layout: &UiLayout) {
	let bounds = board_aabb(play, layout);
	let slot = slot_size(play, layout);
	cam.view.zoom = clamp_zoom(cam.view.zoom, cam.cfg.zoom_min, cam.cfg.zoom_max);
	cam.view.pan = clamp_pan(cam.view.pan, cam.view.zoom, bounds, slot, cam.cfg.pan_margin);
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
	desk: Res<super::Desk>,
) {
	if !play.game.rules().solo || desk.covered() {
		wheel.clear();
		return;
	}
	let vs = window_size(&windows);
	let puzzle = play.game.rules().solo;
	if cam.fit_pending {
		begin_intro(&mut cam, &play, &layout);
	} else if layout.is_changed() {
		fit_now(&mut cam, &play, &layout, vs);
	}
	tick_intro(&mut cam, time.delta_secs());
	if keys.just_pressed(KeyCode::KeyF) || keys.just_pressed(KeyCode::Home) {
		fit_now(&mut cam, &play, &layout, vs);
	}
	if cam.intro_active() && skip_intro_requested(&keys, &mouse, &mut wheel, &touches) {
		cam.finish_intro(false);
	}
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
	if let Some(c) = cursor.filter(|c| c.y > 54. && c.y < vs[1] - 90.) {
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
		if start.y > 54. && start.y < vs[1] - 90. && t.position().distance(start) > 10. {
			let delta = t.delta();
			cam.view.pan[0] += delta.x;
			cam.view.pan[1] -= delta.y;
			cam.follow = None;
		}
	}
	let drag_btn = mouse.pressed(MouseButton::Right) || mouse.pressed(MouseButton::Middle);
	if drag_btn {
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

	let active: Vec<Vec2> = touches.iter().map(|t| t.position()).collect();
	if active.len() >= 2 {
		let d = active[0].distance(active[1]).max(1.0);
		if let Some(prev) = cam.pinch {
			let factor = (d / prev).powf(cam.cfg.pinch_sensitivity);
			zoom_at_cursor(&mut cam, factor, Some((active[0] + active[1]) * 0.5), vs);
			cam.follow = None;
		}
		cam.pinch = Some(d);
	} else {
		cam.pinch = None;
	}

	let identity = cam.view.pan[0].abs() < 0.01
		&& cam.view.pan[1].abs() < 0.01
		&& (cam.view.zoom - 1.0).abs() < 0.01;
	if !cam.intro_active() && (puzzle || !identity) {
		clamp_now(&mut cam, &play, &layout);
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
		tf.translation.x = cam.view.pan[0];
		tf.translation.y = cam.view.pan[1];
		tf.scale = Vec3::new(cam.view.zoom, cam.view.zoom, 1.);
	}
}

pub(super) fn follow_placed(
	time: Res<Time>,
	mut cam: ResMut<BoardCamera>,
	play: Res<PlayState>,
	layout: Res<UiLayout>,
) {
	if !play.game.rules().solo || !cam.cfg.follow_placed || cam.intro_active() {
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
