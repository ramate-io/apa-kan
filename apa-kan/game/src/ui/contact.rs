//! Contact geometry is shared by the in-game meshes and the lesson canvas.
//! A surface decides only how to display the generated strokes and fills.
use super::art;
use crate::visual::{self, ArcBody, BraidLane};
use bevy::prelude::*;

pub(crate) trait Surface {
	fn stroke(&mut self, pts: &[[f64; 2]], width: f32, color: Color, z: f32);
	fn triangles(&mut self, tris: &[[[f32; 2]; 3]], color: Color, z: f32);

	fn braid(
		&mut self,
		pts: &[[f64; 2]],
		phase: &[f64],
		width: f32,
		color: Color,
		z_back: f32,
		z_front: f32,
	) {
		visual::for_braid_segments(pts, phase, |slice, front| {
			self.stroke(slice, width, color, if front { z_front } else { z_back });
		});
	}
}

pub(super) struct World<'a, 'w, 's>(
	pub &'a mut Commands<'w, 's>,
	pub &'a mut Assets<Mesh>,
	pub &'a mut Assets<ColorMaterial>,
	/// Extra width behind a colored puzzle path, in board space.
	pub f32,
);
impl Surface for World<'_, '_, '_> {
	fn stroke(&mut self, pts: &[[f64; 2]], width: f32, color: Color, z: f32) {
		if self.3 > 0. {
			// All outlines go behind all strands, including at braid crossings.
			super::spawn_stroke(
				self.0,
				self.1,
				self.2,
				pts,
				width + self.3,
				Color::srgb_u8(8, 23, 36),
				visual::Z_ARC - 0.1,
			);
		}
		super::spawn_stroke(self.0, self.1, self.2, pts, width, color, z);
	}
	fn triangles(&mut self, tris: &[[[f32; 2]; 3]], color: Color, z: f32) {
		super::spawn_filled_tris(self.0, self.1, self.2, tris, color, z);
	}
}

pub(crate) struct Style {
	pub width: f32,
	pub neutral_width: f32,
	pub neutral: Color,
	pub stripe_off: f64,
	pub hitch_r: f64,
	pub braid_amp: f64,
	pub zag_amp: f64,
	pub scale: f32,
	pub teeth: f64,
	pub turns: f64,
}
pub(crate) fn draw(
	surface: &mut impl Surface,
	pts: &[[f64; 2]],
	from: Option<crate::game::Tile>,
	to: Option<crate::game::Tile>,
	rules: &crate::game::RuleSet,
	style: Style,
) {
	let Style {
		width,
		neutral_width,
		neutral,
		stripe_off,
		hitch_r,
		braid_amp,
		zag_amp,
		scale,
		teeth,
		turns,
	} = style;
	let ink = art::ArcInk { solo: rules.solo, one_ended: from.is_some() != to.is_some() };
	let paint = visual::arc_paint_for_rules(from, to, rules);
	let lanes = paint.lane_offsets(visual::channel_lane_pitch(stripe_off));
	let normal_pts = visual::offset_polyline(pts, lanes[0].unwrap_or(0.0));
	// Give each zig enough room to turn, even on a short phone edge.
	let zag_w = (width * if rules.solo { 0.60 } else { visual::ZAG_STRAND_WIDTH_SCALE }).max(1.1);
	let teeth = teeth.min((visual::polyline_length(pts) / (zag_amp * 3.8).max(7.)).max(2.));

	match paint.body {
		ArcBody::Neutral => surface.stroke(pts, neutral_width, neutral, visual::Z_ARC),
		ArcBody::Solid { color, thick } => {
			let w = if thick { width * visual::ARC_SAME_COLOR_WIDTH_SCALE } else { width };
			surface.stroke(&normal_pts, w, ink.color(color), visual::Z_ARC);
		}
		ArcBody::Hitch { from, to } => {
			draw_hitch_diamond(
				ink,
				surface,
				&normal_pts,
				from,
				to,
				[None; 3],
				[None; 3],
				hitch_r,
				stripe_off,
				f64::from(width),
				braid_amp,
				scale,
			);
		}
		ArcBody::Stripes { a, b, zag_a, zag_b } => {
			let strand_w = width * visual::STRIPE_STRAND_WIDTH_SCALE;
			draw_stripe_strand(
				ink,
				surface,
				&normal_pts,
				stripe_off,
				zag_a,
				a,
				strand_w,
				zag_w,
				zag_amp,
				teeth,
			);
			draw_stripe_strand(
				ink,
				surface,
				&normal_pts,
				-stripe_off,
				zag_b,
				b,
				strand_w,
				zag_w,
				zag_amp,
				teeth,
			);
		}
		ArcBody::Hidden => {}
	}
	if let Some(lane) = paint.braid {
		let braid_pts = visual::offset_polyline(pts, lanes[2].unwrap_or(0.0));
		let strand_w = width * visual::BRAID_STRAND_WIDTH_SCALE;
		match lane {
			BraidLane::Weave { colors } => {
				for thread in visual::braid_threads(&braid_pts, braid_amp, turns, colors) {
					surface.braid(
						&thread.pts,
						&thread.phase,
						strand_w,
						ink.color(thread.color),
						visual::Z_ARC,
						visual::Z_ARC_OVER,
					);
				}
			}
			BraidLane::Failed { from, to } => {
				draw_hitch_diamond(
					ink,
					surface,
					&braid_pts,
					[None; 3],
					[None; 3],
					from,
					to,
					hitch_r,
					stripe_off,
					f64::from(width),
					braid_amp,
					scale,
				);
			}
		}
	}
	let spacing = visual::zag_lane_spacing(stripe_off);
	let zag_lane = lanes[1].unwrap_or(0.0);
	let inner = visual::zag_lane_inner(paint.body, stripe_off, hitch_r);
	for (i, zag) in paint.zags_from.iter().enumerate() {
		let Some(color) = *zag else {
			continue;
		};
		let side = zag_lane + visual::zag_fan_offset(i, 1.0, inner, spacing);
		let zig = visual::zigzag_alongside(pts, side, zag_amp, teeth);
		surface.stroke(&zig, zag_w, ink.color(color), visual::Z_ARC_OVER + 0.02 * i as f32);
	}
	for (i, zag) in paint.zags_to.iter().enumerate() {
		let Some(color) = *zag else {
			continue;
		};
		let side = zag_lane + visual::zag_fan_offset(i, -1.0, inner, spacing);
		let zig = visual::zigzag_alongside(pts, side, zag_amp, teeth);
		surface.stroke(
			&zig,
			zag_w,
			ink.color(color),
			visual::Z_ARC_OVER + 0.02 * (i + visual::MAX_TILE_ZAGS) as f32,
		);
	}
	let mid_n = paint.zag_mid_count();
	let mid_off = visual::zag_center_offsets(mid_n, spacing);
	for (i, zag) in paint.zags_mid.iter().enumerate() {
		let Some(color) = *zag else {
			continue;
		};
		let zig = visual::zigzag_alongside(pts, zag_lane + mid_off[i], zag_amp, teeth);
		surface.stroke(&zig, zag_w, ink.color(color), visual::Z_ARC_OVER + 0.03 * i as f32);
	}
	draw_bead_lane(ink, surface, pts, &paint, lanes[3].unwrap_or(0.0), scale, width);
}

fn draw_bead_lane(
	ink: art::ArcInk,
	surface: &mut impl Surface,
	pts: &[[f64; 2]],
	paint: &visual::ArcPaint,
	lane: f64,
	scale: f32,
	arc_width: f32,
) {
	if !paint.has_bead_lane() {
		return;
	}
	let spacing = visual::ARC_BEAD_SPACING_UNITS * f64::from(scale);
	let bead_r = visual::arc_bead_radius(arc_width);
	let pinch = f64::from(visual::bead_pinch(bead_r));
	let mut z = visual::Z_ARC_OVER + 0.04;
	let mut push = |color, off: f64, z| {
		let line = visual::offset_polyline(pts, lane + off);
		let tris = visual::bead_chain_triangles(&line, spacing, f64::from(bead_r), pinch);
		surface.triangles(&tris, ink.color(color), z);
	};
	if let Some(color) = paint.bead_match {
		push(color, 0.0, z);
		z += 0.01;
	}
	let n = paint.bead_from_count() + paint.bead_to_count() + paint.bead_mid_count();
	let fan = visual::zag_center_offsets(n.max(1), spacing.max(1.0));
	let mut i = 0usize;
	for color in paint
		.beads_from
		.iter()
		.chain(paint.beads_to.iter())
		.chain(paint.beads_mid.iter())
	{
		let Some(color) = *color else {
			continue;
		};
		push(color, fan.get(i).copied().unwrap_or(0.0), z);
		z += 0.01;
		i += 1;
	}
}

fn draw_hitch_diamond(
	ink: art::ArcInk,
	surface: &mut impl Surface,
	pts: &[[f64; 2]],
	from: [Option<crate::game::TileColor>; visual::MAX_HITCH_COLORS],
	to: [Option<crate::game::TileColor>; visual::MAX_HITCH_COLORS],
	from_braid: [Option<crate::game::TileColor>; 3],
	to_braid: [Option<crate::game::TileColor>; 3],
	hitch_r: f64,
	stripe_off: f64,
	width: f64,
	braid_amp: f64,
	scale: f32,
) {
	let frame = visual::midpoint_frame(pts);
	if frame.index >= pts.len() {
		return;
	}
	let clearance = visual::hitch_clearance(hitch_r);
	let diamond = visual::conflict_diamond(frame.mid, frame.tangent, frame.normal, hitch_r);
	let from_pts = visual::shorten_polyline_end(&pts[..=frame.index], clearance);
	let to_pts = visual::shorten_polyline_start(&pts[frame.index..], clearance);
	let from_path = visual::diamond_from_path(&from_pts, &diamond);
	let to_path = visual::diamond_to_path(&to_pts, &diamond);
	let amp = visual::hitch_braid_amp(braid_amp, hitch_r);
	let braid_w = width as f32 * visual::BRAID_STRAND_WIDTH_SCALE;
	let from_weave = visual::braid_strand_count(from_braid) >= 2;
	let to_weave = visual::braid_strand_count(to_braid) >= 2;
	if from_weave {
		draw_hitch_braid(
			ink,
			surface,
			&from_path,
			from_braid,
			amp,
			visual::braid_turns_along(&from_path, scale),
			braid_w,
		);
	}
	if to_weave {
		draw_hitch_braid(
			ink,
			surface,
			&to_path,
			to_braid,
			amp,
			visual::braid_turns_along(&to_path, scale),
			braid_w,
		);
	}
	let mix = from_weave || to_weave;
	draw_hitch_half(
		ink,
		surface,
		&from_path,
		from,
		stripe_off,
		width,
		1.0,
		mix,
		amp,
		f64::from(braid_w),
	);
	draw_hitch_half(
		ink,
		surface,
		&to_path,
		to,
		stripe_off,
		width,
		-1.0,
		mix,
		amp,
		f64::from(braid_w),
	);
}

fn draw_stripe_strand(
	ink: art::ArcInk,
	surface: &mut impl Surface,
	centerline: &[[f64; 2]],
	offset: f64,
	is_zag: bool,
	color: crate::game::TileColor,
	strand_w: f32,
	zag_w: f32,
	zag_amp: f64,
	teeth: f64,
) {
	if is_zag {
		let zig = visual::zigzag_alongside(centerline, offset, zag_amp, teeth);
		surface.stroke(&zig, zag_w, ink.color(color), visual::Z_ARC_OVER);
	} else {
		let pts = visual::offset_polyline(centerline, offset);
		surface.stroke(&pts, strand_w, ink.color(color), visual::Z_ARC);
	}
}

fn draw_hitch_half(
	ink: art::ArcInk,
	surface: &mut impl Surface,
	pts: &[[f64; 2]],
	colors: [Option<crate::game::TileColor>; visual::MAX_HITCH_COLORS],
	stripe_off: f64,
	arc_width: f64,
	outside: f64,
	beside_braid: bool,
	braid_amp: f64,
	braid_w: f64,
) {
	let n = visual::packed_color_count(colors);
	if n == 0 || pts.len() < 2 {
		return;
	}
	let strand_w = if beside_braid {
		visual::highway_strand_width(n, arc_width)
	} else {
		visual::diamond_strand_width(arc_width)
	};
	let offsets = if beside_braid {
		let lane = visual::hitch_leftover_lane(stripe_off, braid_amp, braid_w, strand_w);
		visual::diamond_leftover_offsets(n, lane, outside)
	} else {
		visual::diamond_bundle_offsets(n, stripe_off, outside)
	};
	let strand_w = strand_w as f32;
	let mut k = 0usize;
	for color in colors {
		let Some(c) = color else {
			continue;
		};
		let line = visual::offset_polyline(pts, offsets[k]);
		surface.stroke(&line, strand_w, ink.color(c), visual::Z_ARC);
		k += 1;
	}
}

fn draw_hitch_braid(
	ink: art::ArcInk,
	surface: &mut impl Surface,
	pts: &[[f64; 2]],
	colors: [Option<crate::game::TileColor>; 3],
	amp: f64,
	turns: f64,
	strand_w: f32,
) {
	if visual::braid_strand_count(colors) < 2 || pts.len() < 2 {
		return;
	}
	for thread in visual::braid_threads(pts, amp, turns, colors) {
		surface.braid(
			&thread.pts,
			&thread.phase,
			strand_w,
			ink.color(thread.color),
			visual::Z_ARC,
			visual::Z_ARC_OVER,
		);
	}
}
