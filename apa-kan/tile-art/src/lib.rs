//! Tile geometry shared by the live board, raster thumbnails and admin SVG.
//! All lengths are in the caller's coordinates, except the display diameter
//! which selects the level of detail independently of texture resolution.
use apa_kan_core::game::{CaptureMark, Emblem, RingType, Tile, TileColor};
use std::f64::consts::PI;

pub mod eclipse;
mod rims;
pub use rims::{RimPlan, RimStyle, Stroke};

/// Leave a little air between the ends of the rings and the raised cap.
pub const TILE_EMBLEM_NOTCH: f32 = 62.0 * std::f32::consts::PI / 180.0;

/// Samples around a capture-dot warped through tile polar coordinates.
pub const TILE_MARK_DOT_SAMPLES: u32 = 28;

/// Screen-down in Bevy world coordinates (+Y up).
pub const CAPTURE_DOWN_BEVY: [f32; 2] = [0.0, -1.0];
/// Screen-down in PNG image coordinates (+Y down).
pub const CAPTURE_DOWN_IMAGE: [f32; 2] = [0.0, 1.0];

pub fn down_angle(down: [f32; 2]) -> f32 {
	down[1].atan2(down[0])
}

pub fn capture_mark_count(tile: Tile) -> u8 {
	tile.dots.clamp(1, 3)
}

/// Presentation only. Never feed these colors back into the generator.
pub fn ring_rgb(color: TileColor, dark: bool) -> [u8; 3] {
	let [light, deep] = match color {
		TileColor::Green => [[128, 232, 37], [163, 216, 90]],
		TileColor::Blue => [[64, 109, 255], [147, 170, 255]],
		TileColor::Orange => [[255, 144, 8], [255, 180, 74]],
		TileColor::LavenderPink => [[255, 116, 239], [242, 165, 240]],
		TileColor::Teal => [[0, 194, 207], [67, 225, 220]],
		TileColor::Maroon => [[215, 22, 64], [250, 113, 133]],
	};
	if dark {
		deep
	} else {
		light
	}
}

pub const DARK_BACK: [u8; 3] = [23, 47, 43];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BraidDepth {
	Back,
	Underpass,
	Front,
}

/// Closed circle used as a braid centerline (last point repeats the first).
pub fn circle_polyline(center: [f64; 2], radius: f64, samples: u32) -> Vec<[f64; 2]> {
	let n = samples.max(8);
	let mut pts = Vec::with_capacity(n as usize + 1);
	for i in 0..=n {
		let ang = f64::from(i) / f64::from(n) * 2.0 * PI;
		pts.push([center[0] + radius * ang.cos(), center[1] + radius * ang.sin()]);
	}
	pts
}

/// Use the same mark spacing on the board, in menus and in lessons.
pub fn face_mark(
	tile: Tile,
	pos: [f32; 2],
	radius: f32,
	i: u8,
	on_rim: bool,
	down: [f32; 2],
) -> Vec<[f32; 2]> {
	let triangle = tile.capture == CaptureMark::Triangle;
	let marks = capture_mark_count(tile);
	let offset = f32::from(i) - f32::from(marks - 1) * 0.5;
	let scale = match (on_rim, marks, tile.ring_strokes()) {
		(false, 3, 3) => 0.63,
		(false, 2, 3) => 0.92,
		(false, 3, 2) => 0.89,
		_ => 1.,
	};
	let unit = radius * scale / 35.;
	let angle = if on_rim { (25. * offset).to_radians() } else { 0. };
	let (sin, cos) = angle.sin_cos();
	let x = if on_rim { 0. } else { offset * if triangle { 13.3 } else { 12.3 } };
	let y = if on_rim { 29. } else { 0. };
	let point = |dx: f32, dy: f32| {
		[
			pos[0] + unit * ((x + dx) * cos + (y + dy) * sin),
			pos[1] + unit * down[1] * ((y + dy) * cos - (x + dx) * sin),
		]
	};
	if triangle {
		let half = if on_rim { 4.9 } else { 5.6 };
		return vec![point(0., -1.1 * half), point(-half, 0.78 * half), point(half, 0.78 * half)];
	}
	let r = if on_rim { 4.0 } else { 4.75 };
	(0..TILE_MARK_DOT_SAMPLES)
		.map(|j| {
			let a = std::f32::consts::TAU * j as f32 / TILE_MARK_DOT_SAMPLES as f32;
			point(r * a.cos(), r * a.sin())
		})
		.collect()
}

pub fn face_notches(tile: Tile, characters: bool, down: [f32; 2]) -> Vec<(f32, f32)> {
	let mut result = Vec::with_capacity(2);
	if characters {
		let count = capture_mark_count(tile);
		let width = 32.0 + 25.0 * f32::from(count - 1);
		result.push((down_angle(down), width.to_radians()));
	}
	if !tile.emblem.is_none() {
		result.push((-down_angle(down), TILE_EMBLEM_NOTCH));
	}
	result
}

/// Position in parallel tracks, with one adjacent pair trading places per
/// interval. Six swaps close a three-strand circular braid, two close a pair.
pub fn weave_lane(slot: usize, count: usize, t: f64, swaps: usize, span: f64) -> (f64, BraidDepth) {
	use BraidDepth::*;
	if count == 1 {
		return ((t * swaps as f64 * 2. * PI).sin() * 0.7, Front);
	}
	let progress = t.clamp(0., 1.) * swaps as f64;
	let step = (progress.floor() as usize).min(swaps - 1);
	let mut lane = slot;
	for k in 0..step {
		let left = k % (count - 1);
		if lane == left {
			lane += 1;
		} else if lane == left + 1 {
			lane -= 1;
		}
	}
	let left = step % (count - 1);
	let mut at = lane as f64;
	let mut depth = Back;
	if lane == left || lane == left + 1 {
		let u = (progress - step as f64 - 0.5) / span;
		let ease = 0.5 + 0.5 * (u.clamp(-0.32, 0.32) * PI / 0.64).sin();
		at += if lane == left { ease } else { -ease };
		// The outside track passes over its neighbor.
		if lane == 0 || (left > 0 && lane == count - 1) {
			depth = Front;
		} else if u.abs() < 0.19 {
			depth = Underpass;
		}
	}
	(at * 2. / (count - 1) as f64 - 1., depth)
}

/// The same design space is used for the game's menu textures and the ledger SVG.
pub const MENU_RADIUS: f32 = 96.;
pub const MENU_INNER: f32 = 91.;
pub const LIGHT_RIM: [u8; 3] = [22, 47, 43];
pub const LIGHT_MARK: [u8; 3] = [20, 46, 43];

pub struct FaceLayout {
	pub characters: bool,
	pub rim_style: RimStyle,
	/// Display size determines detail, independently of texture resolution.
	pub diameter: f32,
	/// Outer radius including the backing rim.
	pub radius: f32,
}

pub struct FacePlan {
	pub rim: RimPlan,
	pub marks: Vec<Vec<[f32; 2]>>,
	pub cap: Option<eclipse::Eclipse>,
}

impl FaceLayout {
	pub fn menu(characters: bool, rim_style: RimStyle, diameter: f32) -> Self {
		Self { characters, rim_style, diameter, radius: MENU_RADIUS }
	}

	/// Build once in the target coordinate system. The frame can extend past
	/// the colored rings, especially on thumbnails with an explicit border.
	pub fn plan(&self, tile: Tile, center: [f64; 2], inner: f32, down: [f32; 2]) -> FacePlan {
		let pos = center.map(|v| v as f32);
		let notches = face_notches(tile, self.characters, down);
		FacePlan {
			rim: RimPlan::new(center, inner, tile, self.rim_style, down, &notches),
			marks: (0..capture_mark_count(tile))
				.map(|i| face_mark(tile, pos, inner, i, self.characters, down))
				.collect(),
			cap: eclipse::plan(tile.emblem, pos, self.radius, [-down[0], -down[1]], self.diameter),
		}
	}
}
