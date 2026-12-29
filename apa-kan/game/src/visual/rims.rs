//! Shared geometry for board meshes and the rasterized menu/lesson tiles.
//! Angles run clockwise from twelve o'clock, independent of the Y axis.
use super::{weave_lane, BraidDepth, RingType, Tile, TileColor};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RimStyle {
	#[default]
	Nested,
	Split,
}

pub(crate) struct Stroke {
	pub color: TileColor,
	pub width: f32,
	pub points: Vec<[f64; 2]>,
}

#[derive(Default)]
pub(crate) struct RimPlan {
	pub strokes: Vec<Stroke>,
	// All beads of one color can share a single mesh.
	pub beads: Vec<(TileColor, Vec<[[f32; 2]; 3]>)>,
	pub portrait_radius: f32,
}

impl RimPlan {
	pub fn new(
		center: [f64; 2],
		radius: f32,
		tile: Tile,
		style: RimStyle,
		down: [f32; 2],
		notches: &[(f32, f32)],
	) -> Self {
		let r = f64::from(radius);
		let sign = f64::from(down[1]);
		let mut result = Self { portrait_radius: radius * 0.63, ..Self::default() };
		// A braid occupies one sector but uses a distinct track per strand.
		let braid = tile.braid_ring_count();
		let slots = tile.ring_strokes();
		let groups = slots - braid.saturating_sub(1);
		let split = style == RimStyle::Split && groups > 1;
		let mut tracks = 0;
		let mut group = 0;
		for k in 0..slots {
			let kind = tile.stroke_type(k);
			if kind == RingType::Braid && (0..k).any(|j| tile.stroke_is_braid(j)) {
				continue;
			}
			let n = if kind == RingType::Braid { braid } else { 1 };
			let band_count = if split { n } else { slots };
			let width = r * match band_count {
				1 if split => 0.215,
				1 => 0.182,
				2 => 0.146,
				_ => 0.12,
			};
			let pitch = width * 1.51;
			let outer =
				r * 0.888 - width * 0.5 - if split { 0. } else { f64::from(tracks) * pitch };
			let middle = outer - f64::from(n - 1) * pitch * 0.5;
			let inside = outer - f64::from(n - 1) * pitch - width * 0.5;
			result.portrait_radius = result.portrait_radius.min((inside - r * 0.052) as f32);
			let (start, sweep) = if split {
				let sector = TAU / f64::from(groups);
				// Two slots meet at 3 and 9 o'clock, away from marks and emblems.
				// Leave room for both round caps, even on repeated colors.
				let gap = 0.20;
				((f64::from(group) - 0.5) * sector + gap, sector - 2. * gap)
			} else {
				(0., TAU)
			};
			let point = |angle: f64, dist: f64| {
				[center[0] + dist * angle.sin(), center[1] - sign * dist * angle.cos()]
			};
			for (a, b) in visible(start, start + sweep, down, notches) {
				let len = b - a;
				let color = tile.stroke_color(k);
				match kind {
					RingType::Normal | RingType::Zag => {
						let zag = kind == RingType::Zag;
						let steps = if zag {
							((len / TAU * 12.).round() as usize).max(2) * 2
						} else {
							(len * 16.).ceil() as usize
						};
						let points = (0..=steps)
							.map(|j| {
								let t = j as f64 / steps as f64;
								let d = if !zag {
									0.
								} else if j % 2 == 0 {
									-0.33
								} else {
									0.33
								};
								point(a + len * t, middle + d * width)
							})
							.collect();
						result.strokes.push(Stroke {
							color,
							points,
							width: (width * if zag { 0.49 } else { 1. }) as f32,
						});
					}
					RingType::Bead => {
						let count = (len * middle / (width * 1.35)).round().max(1.) as usize;
						let mut tris = Vec::with_capacity(count * 12);
						for j in 0..count {
							let c = point(a + len * (j as f64 + 0.5) / count as f64, middle);
							let ring = super::circle_polyline(c, width * 0.5, 12);
							for pair in ring.windows(2) {
								tris.push([c, pair[0], pair[1]].map(|p| p.map(|v| v as f32)));
							}
						}
						result.beads.push((color, tris));
					}
					RingType::Braid if split && n == 1 => {
						// Single Crest: a smooth central rise between two shoulders.
						// Fit just one shoulder on each short side of a mark or emblem.
						let cycles = if len < 0.6 * sweep { 1. } else { 2. };
						let points = (0..=128)
							.map(|j| {
								let angle = a + len * f64::from(j) / 128.;
								let wave = (TAU * cycles * (angle - a) / len).cos();
								point(angle, middle + width * 0.405 * wave)
							})
							.collect();
						result.strokes.push(Stroke { color, width: (width * 0.57) as f32, points });
					}
					RingType::Braid => {
						let swaps = if n == 2 { 2 } else { 6 };
						let span = (5.4 * pitch * swaps as f64 / (sweep * middle)).min(1.);
						let steps = (len * 34.).ceil() as usize;
						for (idx, c) in tile.braid_colors().into_iter().flatten().enumerate() {
							let mut points = Vec::new();
							let mut finish = |pts: &mut Vec<_>| {
								if pts.len() >= 2 {
									result.strokes.push(Stroke {
										color: c,
										points: std::mem::take(pts),
										width: (width * if n == 1 { 0.57 } else { 0.95 }) as f32,
									});
								}
								pts.clear();
							};
							for j in 0..=steps {
								let angle = a + len * j as f64 / steps as f64;
								// Global phase keeps the other crossings fixed when a notch opens.
								let t = (angle - start) / sweep;
								let (lane, depth) = weave_lane(idx, n as usize, t, swaps, span);
								if depth == BraidDepth::Underpass {
									finish(&mut points);
								} else {
									let spread = if n == 1 {
										width * 0.52
									} else {
										pitch * f64::from(n - 1) * 0.5
									};
									points.push(point(angle, middle - lane * spread));
								}
							}
							finish(&mut points);
						}
					}
				}
			}
			group += 1;
			tracks += n;
		}
		result
	}
}

// Clip each sector independently. Opening a portrait notch never moves a
// boundary or changes which side of a tile carries a color.
fn visible(start: f64, end: f64, down: [f32; 2], notches: &[(f32, f32)]) -> Vec<(f64, f64)> {
	let mut spans = vec![(start, end)];
	for &(mid, width) in notches {
		let center = if mid.signum() == down[1] { PI } else { 0. };
		for angle in [center - TAU, center, center + TAU] {
			let lo = angle - f64::from(width) * 0.5;
			let hi = angle + f64::from(width) * 0.5;
			if lo >= end || hi <= start {
				continue;
			}
			spans = spans
				.into_iter()
				.flat_map(|(a, b)| [(a, b.min(lo)), (a.max(hi), b)])
				.filter(|(a, b)| b - a > 0.10)
				.collect();
		}
	}
	spans
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::{CaptureMark, Emblem, Player};
	use crate::visual::{face_mark, face_notches, CAPTURE_DOWN_BEVY, CAPTURE_DOWN_IMAGE};
	use RingType::*;
	use TileColor::*;

	#[test]
	fn split_single_braid_has_one_interior_crest_and_clears_the_marks() {
		for down in [CAPTURE_DOWN_BEVY, CAPTURE_DOWN_IMAGE] {
			for reversed in [false, true] {
				let mut parts = [(Blue, Braid), (Orange, Zag)];
				if reversed {
					parts.reverse();
				}
				let tile = Tile::with_typed_rings(1, Player::One, &parts, 2, 2);
				for characters in [false, true] {
					let gaps = face_notches(tile, characters, down);
					let plan = RimPlan::new([0.; 2], 20., tile, RimStyle::Split, down, &gaps);
					let interrupted = reversed && characters;
					let blue: Vec<_> = plan.strokes.iter().filter(|s| s.color == Blue).collect();
					assert_eq!(blue.len(), if interrupted { 2 } else { 1 });
					for stroke in blue {
						let radii: Vec<_> =
							stroke.points.iter().map(|[x, y]| x.hypot(*y)).collect();
						let crests =
							radii.windows(3).filter(|p| p[0] < p[1] && p[1] > p[2]).count();
						assert_eq!(crests, usize::from(!interrupted));
						if interrupted {
							assert!(stroke.points.iter().all(|[x, _]| x.abs() > 5.));
						}
					}
				}
			}
		}
	}

	#[test]
	fn mixed_rims_leave_room_for_marks_and_show_each_color() {
		for parts in [
			[(Blue, Normal), (Green, Zag), (Orange, Bead)],
			[(Blue, Braid), (Green, Normal), (Orange, Braid)],
			[(Blue, Braid), (Green, Bead), (Orange, Zag)],
			[(Blue, Braid), (Green, Braid), (Orange, Braid)],
		] {
			for owner in [Player::One, Player::Two] {
				for marks in 1..=3 {
					let tile = Tile::with_typed_rings(1, owner, &parts, 3, marks)
						.with_emblem(Emblem::CrescentMoon)
						.with_capture(CaptureMark::Triangle);
					for down in [CAPTURE_DOWN_BEVY, CAPTURE_DOWN_IMAGE] {
						for style in [RimStyle::Nested, RimStyle::Split] {
							for characters in [true, false] {
								let gaps = face_notches(tile, characters, down);
								let rim = RimPlan::new([0.; 2], 13.5, tile, style, down, &gaps);
								for (c, _) in parts {
									assert!(
										rim.strokes
											.iter()
											.any(|s| s.color == c && s.points.len() > 1)
											|| rim
												.beads
												.iter()
												.any(|(b, t)| *b == c && !t.is_empty())
									);
								}
								for s in &rim.strokes {
									for &[x, y] in &s.points {
										let d = x.hypot(y) as f32;
										assert!(d + s.width * 0.5 < 13.5);
										assert!(d - s.width * 0.5 >= rim.portrait_radius);
									}
								}
								for i in 0..marks {
									let limit = if characters { 13.5 } else { rim.portrait_radius };
									for [x, y] in
										face_mark(tile, [0.; 2], 13.5, i, characters, down)
									{
										assert!(
											x.hypot(y) < limit,
											"{x} {y} {limit} {marks} {style:?}"
										);
									}
								}
							}
						}
					}
				}
			}
		}
	}

	#[test]
	fn repeated_pigments_keep_separate_slots() {
		for slots in 2..=3 {
			let tile = Tile::with_typed_rings(1, Player::One, &[(Blue, Normal); 3][..slots], 1, 1);
			for style in [RimStyle::Nested, RimStyle::Split] {
				let rim = RimPlan::new([0.; 2], 18., tile, style, CAPTURE_DOWN_IMAGE, &[]);
				assert_eq!(rim.strokes.len(), slots);
				for pair in rim.strokes.windows(2) {
					let a = pair[0].points.last().unwrap();
					let b = pair[1].points[0];
					assert!((a[0] - b[0]).hypot(a[1] - b[1]) > f64::from(pair[0].width));
					let same_track = (a[0].hypot(a[1]) - b[0].hypot(b[1])).abs() < 0.01;
					assert_eq!(same_track, style == RimStyle::Split);
				}
			}
		}
	}

	#[test]
	fn woven_rims_close_and_cut_only_the_lower_strand() {
		for (n, swaps) in [(2, 2), (3, 6)] {
			for i in 0..n {
				let lane = |t| weave_lane(i, n, t, swaps, 1.).0;
				assert!((lane(0.) - lane(1.)).abs() < 1e-6);
			}
			for j in 0..swaps {
				let t = (j as f64 + 0.5) / swaps as f64;
				let depth = |d| (0..n).filter(|&i| weave_lane(i, n, t, swaps, 1.).1 == d).count();
				assert_eq!(depth(BraidDepth::Underpass), 1);
				assert_eq!(depth(BraidDepth::Front), 1);
			}
		}
	}
}
