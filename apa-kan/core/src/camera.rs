//! Pan/zoom clamp and fit math. No Bevy: the client applies the numbers.

use serde::Deserialize;

/// Tunable camera speeds, zoom limits, and margins.
///
/// Loaded from `apa-kan/game/assets/camera.toml` (or `--camera-config`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CameraConfig {
	/// Keyboard pan speed in world units per second at zoom 1.
	pub pan_speed: f32,
	/// Edge-pan speed in world units per second at zoom 1.
	pub edge_pan_speed: f32,
	/// Cursor distance from a window edge that starts edge-pan, in pixels.
	pub edge_pan_px: f32,
	/// Mouse-drag pan scale (1 = one world unit per world unit of drag).
	pub drag_sensitivity: f32,
	/// Smallest BoardRoot scale (zoomed out).
	pub zoom_min: f32,
	/// Largest BoardRoot scale (zoomed in).
	pub zoom_max: f32,
	/// Multiplicative zoom per mouse-wheel *line*.
	pub zoom_step: f32,
	/// Multiplicative zoom per mouse-wheel *pixel* (trackpad).
	pub zoom_pixel_scale: f32,
	/// Pinch delta scale (Bevy `PinchGesture` / two-finger touch).
	pub pinch_sensitivity: f32,
	/// Extra world units kept around the board AABB when clamping pan.
	pub pan_margin: f32,
	/// Extra world units around the board when fitting it in view.
	pub fit_margin: f32,
	/// Lerp rate toward the last placed tile (`0` disables follow).
	pub follow_lerp: f32,
	/// When true, the camera eases toward the last placed/moved tile.
	pub follow_placed: bool,
	/// Seconds the puzzle intro holds on the full tree before zooming in.
	pub intro_hold_secs: f32,
	/// Seconds for the eased zoom/pan from the full tree to the spawn fit.
	pub intro_zoom_secs: f32,
	/// Easing for the intro zoom/pan.
	pub intro_ease: CameraEase,
}

impl Default for CameraConfig {
	fn default() -> Self {
		Self {
			pan_speed: 520.0,
			edge_pan_speed: 360.0,
			edge_pan_px: 28.0,
			drag_sensitivity: 1.0,
			zoom_min: 0.28,
			zoom_max: 2.6,
			zoom_step: 1.12,
			zoom_pixel_scale: 0.0016,
			pinch_sensitivity: 1.0,
			pan_margin: 80.0,
			fit_margin: 56.0,
			follow_lerp: 6.0,
			follow_placed: true,
			intro_hold_secs: 1.15,
			intro_zoom_secs: 1.85,
			intro_ease: CameraEase::Smoothstep,
		}
	}
}

/// Easing used by the puzzle intro camera (and available to other lerps).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CameraEase {
	#[default]
	Smoothstep,
	Cubic,
}

impl CameraEase {
	pub fn apply(self, t: f32) -> f32 {
		let t = t.clamp(0.0, 1.0);
		match self {
			Self::Smoothstep => t * t * (3.0 - 2.0 * t),
			Self::Cubic => {
				if t < 0.5 {
					4.0 * t * t * t
				} else {
					let u = -2.0 * t + 2.0;
					1.0 - u * u * u / 2.0
				}
			}
		}
	}
}

/// Interpolate pan and zoom. `t` is un-eased 0..1.
pub fn lerp_view(a: CameraView, b: CameraView, t: f32) -> CameraView {
	let t = t.clamp(0.0, 1.0);
	CameraView {
		pan: [a.pan[0] + (b.pan[0] - a.pan[0]) * t, a.pan[1] + (b.pan[1] - a.pan[1]) * t],
		zoom: a.zoom + (b.zoom - a.zoom) * t,
	}
}

impl CameraConfig {
	pub fn from_toml_str(text: &str) -> Result<Self, String> {
		toml::from_str(text).map_err(|e| format!("camera config: {e}"))
	}

	pub fn clamp_zoom(self, zoom: f32) -> f32 {
		clamp_zoom(zoom, self.zoom_min, self.zoom_max)
	}
}

/// Axis-aligned bounds in the same space as camera pan (world units).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
	pub min: [f32; 2],
	pub max: [f32; 2],
}

impl Aabb {
	pub fn from_points(points: &[[f32; 2]]) -> Option<Self> {
		let mut iter = points.iter().copied();
		let first = iter.next()?;
		let mut min = first;
		let mut max = first;
		for p in iter {
			min[0] = min[0].min(p[0]);
			min[1] = min[1].min(p[1]);
			max[0] = max[0].max(p[0]);
			max[1] = max[1].max(p[1]);
		}
		Some(Self { min, max })
	}

	pub fn expanded(self, margin: f32) -> Self {
		Self {
			min: [self.min[0] - margin, self.min[1] - margin],
			max: [self.max[0] + margin, self.max[1] + margin],
		}
	}

	pub fn size(self) -> [f32; 2] {
		[(self.max[0] - self.min[0]).max(1.0), (self.max[1] - self.min[1]).max(1.0)]
	}

	pub fn center(self) -> [f32; 2] {
		[(self.min[0] + self.max[0]) * 0.5, (self.min[1] + self.max[1]) * 0.5]
	}
}

/// Pan (BoardRoot translation) and zoom (BoardRoot uniform scale).
/// `zoom > 1` is zoomed in; `zoom < 1` is zoomed out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraView {
	pub pan: [f32; 2],
	pub zoom: f32,
}

impl CameraView {
	pub fn identity() -> Self {
		Self { pan: [0.0, 0.0], zoom: 1.0 }
	}
}

pub fn clamp_zoom(zoom: f32, min: f32, max: f32) -> f32 {
	let lo = min.min(max).max(0.05);
	let hi = min.max(max).max(lo);
	zoom.clamp(lo, hi)
}

/// Keep `pan` so the scaled board AABB stays in the window, with `margin`
/// world units of slack. `view_size` is the unzoomed window size in world
/// units (usually the pixel size at camera scale 1).
///
/// BoardRoot maps local point `L` to `pan + zoom * L`. The window shows
/// world `[-view_w/2, view_w/2] × [-view_h/2, view_h/2]`.
pub fn clamp_pan(
	pan: [f32; 2],
	zoom: f32,
	bounds: Aabb,
	view_size: [f32; 2],
	margin: f32,
) -> [f32; 2] {
	let z = zoom.max(0.05);
	let padded = bounds.expanded(margin);
	let half = [view_size[0].max(1.0) * 0.5, view_size[1].max(1.0) * 0.5];
	[
		clamp_axis(pan[0], padded.min[0] * z, padded.max[0] * z, half[0]),
		clamp_axis(pan[1], padded.min[1] * z, padded.max[1] * z, half[1]),
	]
}

fn clamp_axis(pan: f32, bmin: f32, bmax: f32, half_view: f32) -> f32 {
	let board_span = (bmax - bmin).max(0.0);
	if board_span <= 2.0 * half_view {
		let mid = (bmin + bmax) * 0.5;
		return -mid;
	}
	let min_pan = half_view - bmax;
	let max_pan = -half_view - bmin;
	pan.clamp(min_pan.min(max_pan), min_pan.max(max_pan))
}

/// Zoom and pan that fit `bounds` in `view_size` with `margin`.
pub fn fit_view(
	bounds: Aabb,
	view_size: [f32; 2],
	margin: f32,
	zoom_min: f32,
	zoom_max: f32,
) -> CameraView {
	let padded = bounds.expanded(margin);
	let size = padded.size();
	let vw = view_size[0].max(1.0);
	let vh = view_size[1].max(1.0);
	let needed = (size[0] / vw).max(size[1] / vh).max(0.05);
	let zoom = clamp_zoom(1.0 / needed, zoom_min, zoom_max);
	let center = padded.center();
	let pan = [-center[0] * zoom, -center[1] * zoom];
	CameraView { pan: clamp_pan(pan, zoom, bounds, view_size, margin), zoom }
}

/// Map a camera-space world point (identity camera) into BoardRoot local space.
pub fn world_to_board(world: [f32; 2], view: CameraView) -> [f32; 2] {
	let z = view.zoom.max(0.05);
	[(world[0] - view.pan[0]) / z, (world[1] - view.pan[1]) / z]
}

/// Map a BoardRoot local point into camera-space world.
pub fn board_to_world(local: [f32; 2], view: CameraView) -> [f32; 2] {
	[view.pan[0] + local[0] * view.zoom, view.pan[1] + local[1] * view.zoom]
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;

	#[test]
	fn clamp_zoom_respects_min_max() {
		assert_eq!(clamp_zoom(0.1, 0.28, 2.6), 0.28);
		assert_eq!(clamp_zoom(4.0, 0.28, 2.6), 2.6);
		assert!((clamp_zoom(1.0, 0.28, 2.6) - 1.0).abs() < f32::EPSILON);
		assert_eq!(clamp_zoom(-1.0, 0.28, 2.6), 0.28);
	}

	#[test]
	fn default_toml_round_trip_matches_struct_default() {
		let text = include_str!("../../game/assets/camera.toml");
		let parsed = CameraConfig::from_toml_str(text).unwrap();
		assert_eq!(parsed, CameraConfig::default());
	}

	#[test]
	fn pan_is_clamped_to_board_bounds() {
		let bounds = Aabb { min: [-400.0, -300.0], max: [400.0, 300.0] };
		let view = [200.0, 100.0];
		let zoom = 1.0;
		let margin = 0.0;
		let far = clamp_pan([10_000.0, 10_000.0], zoom, bounds, view, margin);
		let other = clamp_pan([-10_000.0, -10_000.0], zoom, bounds, view, margin);
		assert!(far[0] > 0.0 && far[1] > 0.0, "over-pan sits at the +edge, got {far:?}");
		assert!(other[0] < 0.0 && other[1] < 0.0, "under-pan sits at the -edge, got {other:?}");
		assert!((far[0] - other[0]).abs() > 100.0);
		for p in [far, other] {
			let again = clamp_pan(p, zoom, bounds, view, margin);
			assert!((again[0] - p[0]).abs() < 0.01 && (again[1] - p[1]).abs() < 0.01);
		}
	}

	#[test]
	fn small_board_stays_centered() {
		let bounds = Aabb { min: [-10.0, -10.0], max: [10.0, 10.0] };
		let pan = clamp_pan([80.0, -40.0], 1.0, bounds, [400.0, 300.0], 0.0);
		assert!((pan[0]).abs() < 0.01, "{pan:?}");
		assert!((pan[1]).abs() < 0.01, "{pan:?}");
	}

	#[test]
	fn fit_view_puts_the_board_in_frame() {
		let bounds = Aabb { min: [-200.0, -400.0], max: [200.0, 400.0] };
		let view = fit_view(bounds, [800.0, 500.0], 20.0, 0.2, 2.5);
		assert!(view.zoom <= 1.0, "tall board must zoom out, got {}", view.zoom);
		assert!(view.zoom >= 0.2);
		let pan = clamp_pan(view.pan, view.zoom, bounds, [800.0, 500.0], 20.0);
		assert!((pan[0] - view.pan[0]).abs() < 0.5);
		assert!((pan[1] - view.pan[1]).abs() < 0.5);
	}

	#[test]
	fn world_board_round_trip() {
		let view = CameraView { pan: [12.0, -8.0], zoom: 0.5 };
		let local = [40.0, 10.0];
		let world = board_to_world(local, view);
		let back = world_to_board(world, view);
		assert!((back[0] - local[0]).abs() < 1e-5);
		assert!((back[1] - local[1]).abs() < 1e-5);
	}

	#[test]
	fn intro_ease_is_smooth_and_pinned_at_the_ends() {
		assert!((CameraEase::Smoothstep.apply(0.0) - 0.0).abs() < 1e-6);
		assert!((CameraEase::Smoothstep.apply(1.0) - 1.0).abs() < 1e-6);
		let mid = CameraEase::Smoothstep.apply(0.5);
		assert!((mid - 0.5).abs() < 1e-6);
		assert!(CameraEase::Cubic.apply(0.25) < 0.25);
		assert!(CameraEase::Cubic.apply(0.75) > 0.75);
		let a = CameraView { pan: [0.0, 0.0], zoom: 0.4 };
		let b = CameraView { pan: [10.0, -4.0], zoom: 1.2 };
		let m = lerp_view(a, b, 0.5);
		assert!((m.pan[0] - 5.0).abs() < 1e-5);
		assert!((m.zoom - 0.8).abs() < 1e-5);
	}
}
