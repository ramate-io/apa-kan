//! One contact renderer for the board, lesson overlays and headless PNGs.
//! Game rules decide which effect wins. Only failed contacts and cancellations
//! need extra marks to distinguish the different ways a score can be zero.
use crate::visual::{self, ArcBody, ArcPaint, BraidLane, RuleSet, Tile, TileColor};

#[cfg(any(test, feature = "desktop"))]
pub(crate) fn paper_rgb(color: TileColor, preview: bool) -> [u8; 3] {
	// Use a deeper shade of each rim color for thin lines on bare paper.
	let rgb: [u8; 3] = match color {
		TileColor::Green => [57, 107, 0],
		TileColor::Blue => [34, 60, 193],
		TileColor::Orange => [178, 71, 0],
		TileColor::LavenderPink => [161, 11, 138],
		TileColor::Teal => [0, 109, 122],
		TileColor::Maroon => [120, 14, 43],
	};

	// Opaque preview strokes avoid show-through where paths overlap.
	if preview {
		std::array::from_fn(|i| ((4 * u16::from(rgb[i]) + [250, 248, 239][i] + 2) / 5) as u8)
	} else {
		rgb
	}
}

pub(crate) trait Ink: Copy {
	fn ring(color: TileColor, solo: bool, preview: bool) -> Self;
	fn marker(solo: bool) -> Self;
}

pub(crate) trait Surface<C: Ink> {
	fn stroke(&mut self, pts: &[[f64; 2]], width: f32, color: C, z: f32);
	fn triangles(&mut self, tris: &[[[f32; 2]; 3]], color: C, z: f32);
}

#[derive(Clone, Copy)]
pub(crate) struct Style<C> {
	pub tile_radius: f32,
	pub width: f32,
	pub neutral_width: f32,
	pub neutral: C,
	pub stripe_off: f64,
	pub hitch_r: f64,
	pub braid_amp: f64,
	pub zag_amp: f64,
	pub scale: f32,
	pub teeth: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
	Miss,
	Cancelled,
	BeadPressure,
}

// Trim in units of arc length, including curved puzzle paths. Starting just
// inside the piece rim keeps the first tooth or braid crossing visible.
fn visible_path(pts: &[[f64; 2]], radius: f32, left: bool, right: bool) -> Vec<[f64; 2]> {
	let len = visual::polyline_length(pts);
	let trim = (f64::from(radius) * 0.93).min(len * 0.39);
	let start = if left { trim } else { 0. };
	let end = if right { trim } else { 0. };
	let hint = if left != right {
		let free = len - trim;
		// Keep the neutral portion even on a short edge.
		free - (free * 0.58).min(f64::from(radius) * 1.25)
	} else {
		0.
	};
	let pts = visual::shorten_polyline_start(pts, start + if left { 0. } else { hint });
	visual::shorten_polyline_end(&pts, end + if right { 0. } else { hint })
}

pub(crate) fn draw<C: Ink>(
	surface: &mut impl Surface<C>,
	pts: &[[f64; 2]],
	from: Option<Tile>,
	to: Option<Tile>,
	rules: &RuleSet,
	mut style: Style<C>,
) {
	if pts.len() < 2 {
		return;
	}
	let open = from.is_none() || to.is_none();
	if open {
		surface.stroke(pts, style.neutral_width, style.neutral, visual::Z_ARC - 0.05);
		if from.is_none() && to.is_none() {
			return;
		}
	}
	let visible = visible_path(pts, style.tile_radius, from.is_some(), to.is_some());
	let (paint, mark) = visual::contact_paint(from, to, rules);
	let mut draw_lane = |pts: &[[f64; 2]], paint, style| {
		lanes(surface, pts, paint, style, |c| C::ring(c, rules.solo, open));
	};
	if open {
		style.width *= 0.88;
	} else if !rules.solo {
		style.width *= 1.28;
	}
	let Some(mark) = mark else {
		draw_lane(&visible, paint, style);
		return;
	};

	// A gap around the symbol keeps it legible without painting over
	// strands or assuming a flat background behind illustrated boards.
	let length = visual::polyline_length(&visible);
	if length < 0.1 {
		return;
	}
	let r = style.hitch_r.min(f64::from(style.width) * 2.1).max(3.5).min(length * 0.20);
	let trim = length * 0.5 + r * 1.12;
	let left = visual::shorten_polyline_end(&visible, trim);
	let right = visual::shorten_polyline_start(&visible, trim);
	match mark {
		Mark::Miss => {
			// Neither end scored. Show each ring's own shape on its half
			// (including single-strand braids and untriggered zigzags).
			style.width *= 0.78;
			draw_lane(&left, visual::arc_paint_for_rules(from, None, rules), style);
			draw_lane(&right, visual::arc_paint_for_rules(None, to, rules), style);
		}
		Mark::Cancelled | Mark::BeadPressure => {
			draw_lane(&left, paint, style);
			draw_lane(&right, paint, style);
		}
	}
	let ([x, y], _) = visual::polyline_sample(&visible, 0.5);
	let mut symbol = |pts: &[[f64; 2]]| {
		let points = pts.iter().map(|[a, b]| [x + a * r, y + b * r]).collect::<Vec<_>>();
		surface.stroke(
			&points,
			(r * 0.36).max(1.2) as f32,
			C::marker(rules.solo),
			visual::Z_ARC_OVER + 0.25,
		);
	};
	match mark {
		Mark::Miss => symbol(&[[-1., 0.], [0., -1.], [1., 0.], [0., 1.], [-1., 0.]]),
		Mark::Cancelled => {
			for h in [-0.40, 0.40] {
				symbol(&[[-0.84, h], [0.84, h]]);
			}
		}
		Mark::BeadPressure => {
			for h in [-0.75, 0.75] {
				symbol(&[[-0.75, h], [0.75, -h]]);
			}
		}
	}
}

// Keep secondary strands centered around their own lane. In particular a
// lone zag belongs on the path, not on a parallel route near another site.
fn lanes<C: Ink>(
	surface: &mut impl Surface<C>,
	pts: &[[f64; 2]],
	paint: ArcPaint,
	style: Style<C>,
	color: impl Fn(TileColor) -> C,
) {
	if pts.len() < 2 {
		return;
	}
	let width = style.width;
	let stripe = style.stripe_off.max(f64::from(width) * 0.62);
	let lanes = paint.lane_offsets(visual::channel_lane_pitch(stripe));
	let len = visual::polyline_length(pts);
	if len < 0.01 {
		return;
	}
	let zag_amp = style.zag_amp.max(f64::from(width) * 0.72);
	let teeth = style.teeth.min((len / (zag_amp * 4.8).max(8.)).max(1.));
	let stripe_w = width * visual::STRIPE_STRAND_WIDTH_SCALE;
	let zag_w = (width * if paint.zag_count() > 1 { 0.56 } else { 0.84 }).max(1.1);
	let normal = lanes[0].unwrap_or_default();
	match paint.body {
		ArcBody::Neutral => surface.stroke(pts, style.neutral_width, style.neutral, visual::Z_ARC),
		ArcBody::Solid { color: c, thick } => {
			// A folded bead already carries this color. Leave the spaces
			// between its swells clear of a second, thicker solid stroke.
			let covered = paint.beads_folded
				&& (paint.bead_match == Some(c)
					|| paint.beads_from.contains(&Some(c))
					|| paint.beads_to.contains(&Some(c)));
			if !covered {
				let w = if thick { width * visual::ARC_SAME_COLOR_WIDTH_SCALE } else { width };
				surface.stroke(&visual::offset_polyline(pts, normal), w, color(c), visual::Z_ARC);
			}
		}
		ArcBody::Stripes { a, b, zag_a, zag_b } => {
			for (c, offset, zig) in [(a, normal + stripe, zag_a), (b, normal - stripe, zag_b)] {
				if zig {
					let path = visual::zigzag_alongside(pts, offset, zag_amp, teeth);
					surface.stroke(&path, zag_w, color(c), visual::Z_ARC_OVER);
				} else {
					surface.stroke(
						&visual::offset_polyline(pts, offset),
						stripe_w,
						color(c),
						visual::Z_ARC,
					);
				}
			}
		}
		ArcBody::Hitch { from, to } => {
			// Legacy additive channels can still fire alongside each other.
			let path = visual::offset_polyline(pts, normal);
			for (half, colors) in hitch(&path, style.hitch_r, from, to) {
				let n = visual::packed_color_count(colors);
				for (offset, c) in
					visual::highway_offsets(n, stripe).into_iter().zip(colors.into_iter().flatten())
				{
					surface.stroke(
						&visual::offset_polyline(&half, offset),
						stripe_w,
						color(c),
						visual::Z_ARC,
					);
				}
			}
		}
		ArcBody::Hidden => {}
	}
	if let Some(braid) = paint.braid {
		let path = visual::offset_polyline(pts, lanes[2].unwrap_or_default());
		let mut weave = |line: &[[f64; 2]], colors| {
			let n = visual::braid_strand_count(colors);
			if n == 0 || line.len() < 2 {
				return;
			}
			let w = width * visual::BRAID_STRAND_WIDTH_SCALE;
			let amp = style.braid_amp.max(f64::from(w) * if n >= 3 { 1.6 } else { 0.95 });
			for strand in visual::braid_threads(line, amp, colors) {
				visual::for_braid_segments(&strand.pts, &strand.phase, |slice, front| {
					surface.stroke(
						slice,
						w,
						color(strand.color),
						if front { visual::Z_ARC_OVER } else { visual::Z_ARC },
					);
				});
			}
		};
		match braid {
			BraidLane::Weave { colors } => weave(&path, colors),
			BraidLane::Failed { from, to } => {
				for (half, colors) in hitch(&path, style.hitch_r, from, to) {
					weave(&half, colors);
				}
			}
		}
	}
	let zags = paint.zags_from.iter().chain(&paint.zags_to).chain(&paint.zags_mid).flatten();
	let spacing = visual::zag_lane_spacing(stripe);
	let offsets = visual::zag_center_offsets(paint.zag_count(), spacing);
	for (c, off) in zags.zip(offsets) {
		let path =
			visual::zigzag_alongside(pts, lanes[1].unwrap_or_default() + off, zag_amp, teeth);
		surface.stroke(&path, zag_w, color(*c), visual::Z_ARC_OVER);
	}
	let beads = paint
		.bead_match
		.iter()
		.chain(paint.beads_from.iter().chain(&paint.beads_to).chain(&paint.beads_mid).flatten());
	let count = paint.bead_count() + usize::from(paint.bead_match.is_some());
	let radius = visual::arc_bead_radius(width);
	let spacing = (visual::ARC_BEAD_SPACING_UNITS * f64::from(style.scale))
		.min(3.25 * f64::from(radius))
		.max(2.5 * f64::from(radius));
	for (c, off) in beads.zip(visual::zag_center_offsets(count, spacing)) {
		let path = visual::offset_polyline(pts, lanes[3].unwrap_or_default() + off);
		let tris = visual::bead_chain_triangles(
			&path,
			spacing,
			f64::from(radius),
			f64::from(radius) * 0.29,
		);
		surface.triangles(&tris, color(*c), visual::Z_ARC_OVER + 0.04);
	}
}

fn hitch<T>(pts: &[[f64; 2]], radius: f64, from: T, to: T) -> [(Vec<[f64; 2]>, T); 2] {
	let frame = visual::midpoint_frame(pts);
	let diamond = visual::conflict_diamond(frame.mid, frame.tangent, frame.normal, radius);
	let left = visual::shorten_polyline_end(&pts[..=frame.index], radius);
	let right = visual::shorten_polyline_start(&pts[frame.index..], radius);
	[
		(visual::diamond_from_path(&left, &diamond), from),
		(visual::diamond_to_path(&right, &diamond), to),
	]
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::{
		Player,
		RingType::{self, *},
		TileColor::*,
	};

	fn tile(rings: &[(TileColor, RingType)]) -> Tile {
		Tile::with_typed_rings(1, Player::One, rings, 1, 1)
	}

	#[test]
	fn winner_tie_and_miss_are_distinct_in_either_direction() {
		let green = tile(&[(Green, Normal)]);
		let blue = tile(&[(Blue, Normal)]);
		let blue_zag = tile(&[(Blue, Zag)]);
		let blue_bead = tile(&[(Blue, Bead)]);
		let blue_braid = tile(&[(Blue, Braid)]);
		let twist = tile(&[(Blue, Braid), (Orange, Braid)]);
		let cancelled = tile(&[(Blue, Bead), (Green, Normal)]);
		for rules in [RuleSet::puzzle(), RuleSet::pattern_maker()] {
			let bead_link = visual::arc_paint_for_rules(Some(blue), Some(blue_bead), &rules);
			assert_eq!(bead_link.bead_match, Some(Blue));
			assert!(!bead_link.has_normal_lane(), "the bead link already shows blue");
			for (a, b, mark) in [
				(green, blue, Some(Mark::Miss)),
				(green, blue_zag, Some(Mark::Miss)),
				(green, blue_braid, Some(Mark::Miss)),
				(green, twist, Some(Mark::Miss)),
				(green, blue_bead, Some(Mark::BeadPressure)),
				(green, cancelled, Some(Mark::Cancelled)),
				(blue, blue_bead, None),
				(blue, blue_zag, None),
				(twist, twist, None),
				(green, green, None),
			] {
				for (l, r) in [(a, b), (b, a)] {
					assert_eq!(visual::contact_paint(Some(l), Some(r), &rules).1, mark);
				}
			}
		}
	}

	#[test]
	fn open_hint_starts_under_rim_and_stops_short_of_the_next_site() {
		for length in [46., 72., 240.] {
			let size = 18.;
			let pts = [[0., 0.], [length, 0.]];
			let left = visible_path(&pts, size, true, false);
			let right = visible_path(&pts, size, false, true);
			assert!(left[0][0] < 18. && left[0][0] > 15.);
			assert!(left.last().unwrap()[0] > 24. && left.last().unwrap()[0] < length - 8.);
			assert!(
				(visual::polyline_length(&left) - visual::polyline_length(&right)).abs() < 1e-8
			);
			assert!((right[0][0] + left.last().unwrap()[0] - length).abs() < 1e-8);
		}
	}
}
