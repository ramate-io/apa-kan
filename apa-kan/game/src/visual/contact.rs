//! One contact renderer for the board, lesson overlays and headless PNGs.
//! Keep both ends of a zero-score contact visible. The score symbol
//! reports the outcome independently of which channels contributed.
use crate::visual::{self, ArcBody, ArcPaint, BraidLane, RuleSet, Tile, TileColor};

pub(crate) trait Ink: Copy {
	fn ring(rgb: [u8; 3]) -> Self;
	fn marker(solo: bool) -> Self;
	/// Outline and numeral, followed by the much lighter interior.
	fn score(negative: bool) -> (Self, Self) {
		if negative {
			(Self::ring([145, 93, 89]), Self::ring([243, 230, 223]))
		} else {
			(Self::ring([80, 111, 96]), Self::ring([230, 238, 230]))
		}
	}
}

pub(crate) trait Surface<C: Ink> {
	const DOWN: f64 = 1.;
	fn stroke(&mut self, pts: &[[f64; 2]], width: f32, color: C, z: f32);
	fn triangles(&mut self, tris: &[[[f32; 2]; 3]], color: C, z: f32);
}

#[derive(Clone, Copy)]
pub(crate) struct Style<C> {
	pub tile_radius: f32,
	pub(crate) paired: bool,
	pub width: f32,
	pub neutral_width: f32,
	pub neutral: C,
	pub palette: visual::RingPalette,
}

impl<C: Ink> Style<C> {
	pub fn new(tile_radius: f32, neutral: C) -> Self {
		Self {
			tile_radius,
			paired: false,
			palette: visual::RingPalette::default(),
			width: (tile_radius * 0.22).max(2.35),
			neutral_width: (tile_radius * 0.075).max(1.35),
			neutral,
		}
	}
	/// The two arcs of a center petal share a narrow gap with their neighbors.
	pub fn on_arc(mut self, arc: &crate::board::ArcEdge) -> Self {
		self.paired = visual::arc_touches_center(arc, 0);
		self
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
	Neutral,
	Match(i32),
	Mismatch(i32),
}

// Distance from the empty endpoint to the midpoint of the playable gap.
fn preview_clearance(len: f64, trim: f64, radius: f32) -> f64 {
	let socket = (f64::from(radius) * 0.25).min(len * 0.2);
	(len - trim + socket) * 0.5
}

fn rim_trim(len: f64, radius: f32) -> f64 {
	(f64::from(radius) * 0.96).min(len * 0.39)
}

// Trim in units of arc length, including curved puzzle paths. Starting just
// inside the piece rim keeps the first tooth or braid crossing visible.
pub(crate) fn visible_path(
	pts: &[[f64; 2]],
	radius: f32,
	left: bool,
	right: bool,
) -> Vec<[f64; 2]> {
	let len = visual::polyline_length(pts);
	let trim = rim_trim(len, radius);
	let start = if left { trim } else { 0. };
	let end = if right { trim } else { 0. };
	// Bisect the space between the rim and the empty socket, even on
	// long curved paths. A short preview must never reach the next site.
	let hint = if left != right { preview_clearance(len, trim, radius) } else { 0. };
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
	if from.is_none() && to.is_none() {
		surface.stroke(pts, style.neutral_width, style.neutral, visual::Z_ARC);
		return;
	}
	let visible = visible_path(pts, style.tile_radius, from.is_some(), to.is_some());
	let (paint, mark) = visual::contact_paint(from, to, rules);
	if open {
		// Only the unoccupied half gets a base line. Drawing a full
		// neutral stroke would connect the dots in a bead preview.
		let len = visual::polyline_length(pts);
		let radius = style.tile_radius;
		let trim = len - preview_clearance(len, rim_trim(len, radius), radius);
		let rest = if from.is_some() {
			visual::shorten_polyline_start(pts, trim)
		} else {
			visual::shorten_polyline_end(pts, trim)
		};
		surface.stroke(&rest, style.neutral_width, style.neutral, visual::Z_ARC - 0.05);
		style.width *= 0.75;
	}
	let color = |c| C::ring(style.palette.rgb(c));
	let Some(mark) = mark else {
		lanes(surface, &visible, paint, style, color, false);
		return;
	};

	let length = visual::polyline_length(&visible);
	if length < 0.1 {
		return;
	}
	let numbered = rules.is_pattern();
	let (mut mid, _) = visual::polyline_sample(&visible, 0.5);
	// Offset toward the outside of the printed circle. Use the chord so
	// reversing the arc or flipping the screen Y axis keeps the same side.
	let chord = std::array::from_fn::<_, 2, _>(|i| (pts[0][i] + pts[pts.len() - 1][i]) * 0.5);
	let bend = [mid[0] - chord[0], mid[1] - chord[1]];
	let norm = bend[0].hypot(bend[1]);
	let beside = numbered && !style.paired && norm > 0.01;
	let tile = f64::from(style.tile_radius);
	let (r, stroke) = if beside {
		// Allow for a bead or a second strand on the badge side. The two
		// inner shoulders also need room for one another's badges.
		style.width *= 0.75;
		let r = (tile * 0.36).min(17.);
		for i in 0..2 {
			mid[i] += bend[i] / norm * (r + tile * 0.25);
		}
		(r, (r * 0.11).max(1.))
	} else if numbered {
		let r = (tile * 0.25).min(16.).min(length * 0.29);
		(r, (r * 0.11).max(1.))
	} else {
		let r = (f64::from(style.width) * 1.05).min(length * 0.20);
		(r, (r * 0.36).max(1.15).min(r * 0.65))
	};
	if beside && mark != Mark::Neutral {
		lanes(surface, &visible, paint, style, color, true);
	} else {
		// On a tie, let each endpoint show its own artwork up to the midpoint.
		let trim = length * 0.5 + if beside { 0. } else { r + stroke * 0.65 };
		let left = visual::shorten_polyline_end(&visible, trim);
		let right = visual::shorten_polyline_start(&visible, trim);
		let mut sides = [paint; 2];
		if mark == Mark::Neutral {
			style.width *= 0.73;
			sides = [
				visual::arc_paint_for_rules(from, None, rules),
				visual::arc_paint_for_rules(None, to, rules),
			];
		}
		lanes(surface, &left, sides[0], style, color, beside);
		lanes(surface, &right, sides[1], style, color, beside);
	}
	let symbol = match mark {
		Mark::Neutral | Mark::Match(_) => visual::circle_polyline(mid, r * 0.84, 32),
		Mark::Mismatch(_) => {
			let [x, y] = mid;
			vec![[x - r, y], [x, y - r], [x + r, y], [x, y + r], [x - r, y]]
		}
	};
	let ink = if numbered {
		let (ink, fill) = C::score(matches!(mark, Mark::Mismatch(_)));
		let tris = symbol
			.windows(2)
			.map(|pair| [mid, pair[0], pair[1]].map(|p| p.map(|v| v as f32)))
			.collect::<Vec<_>>();
		surface.triangles(&tris, fill, visual::Z_ARC_OVER + 0.20);
		score_label(surface, mid, r, mark, ink);
		ink
	} else {
		C::marker(rules.solo)
	};
	surface.stroke(&symbol, stroke as f32, ink, visual::Z_ARC_OVER + 0.25);
}

// Tiny upright stroke glyphs use the same coordinates on the board, lesson and PNG.
// Scores fit one digit (up to six zags plus the emblem bonus).
fn score_label<C: Ink, S: Surface<C>>(
	surface: &mut S,
	[x, y]: [f64; 2],
	r: f64,
	mark: Mark,
	ink: C,
) {
	let value = match mark {
		Mark::Neutral => 0,
		Mark::Match(n) => n,
		Mark::Mismatch(n) => -n,
	};
	let scale = if value < 0 { 0.90 } else { 1. };
	let mut line = |points: &[[f64; 2]], offset: f64| {
		let path: Vec<_> = points
			.iter()
			.map(|[u, v]| [x + (u + offset) * r * scale, y + S::DOWN * v * r * scale])
			.collect();
		surface.stroke(&path, (r * 0.14).max(1.) as f32, ink, visual::Z_ARC_OVER + 0.28);
	};
	if value != 0 {
		line(&[[-0.56, 0.], [-0.16, 0.]], 0.);
	}
	if value > 0 {
		line(&[[-0.36, -0.2], [-0.36, 0.2]], 0.);
	}
	let digit: &[[f64; 2]] = match value.abs() {
		0 => &[
			[-0.25, -0.26],
			[-0.12, -0.42],
			[0.12, -0.42],
			[0.25, -0.26],
			[0.25, 0.26],
			[0.12, 0.42],
			[-0.12, 0.42],
			[-0.25, 0.26],
			[-0.25, -0.26],
		],
		1 => &[[-0.16, -0.22], [0.03, -0.4], [0.03, 0.4]],
		2 => &[
			[-0.2, -0.26],
			[-0.1, -0.4],
			[0.13, -0.4],
			[0.22, -0.27],
			[0.22, -0.12],
			[-0.2, 0.32],
			[-0.2, 0.4],
			[0.22, 0.4],
		],
		3 => &[
			[-0.2, -0.4],
			[0.18, -0.4],
			[0.2, -0.24],
			[0.03, 0.],
			[0.2, 0.17],
			[0.2, 0.3],
			[0.1, 0.4],
			[-0.2, 0.4],
		],
		4 => &[[0.13, 0.4], [0.13, -0.4], [-0.23, 0.12], [0.26, 0.12]],
		5 => &[
			[0.2, -0.4],
			[-0.18, -0.4],
			[-0.2, 0.],
			[0.11, 0.],
			[0.2, 0.12],
			[0.2, 0.28],
			[0.11, 0.4],
			[-0.2, 0.4],
		],
		6 => &[
			[0.17, -0.4],
			[-0.03, -0.4],
			[-0.2, -0.15],
			[-0.2, 0.28],
			[-0.1, 0.4],
			[0.1, 0.4],
			[0.2, 0.28],
			[0.2, 0.11],
			[0.11, 0.],
			[-0.2, 0.],
		],
		7 => &[[-0.21, -0.4], [0.2, -0.4], [-0.06, 0.4]],
		_ => unreachable!("one contact cannot exceed seven points"),
	};
	line(digit, if value == 0 { 0. } else { 0.25 });
}

// Keep secondary strands centered around their own lane. In particular a
// lone zag belongs on the path, not on a parallel route near another site.
fn lanes<C: Ink>(
	surface: &mut impl Surface<C>,
	pts: &[[f64; 2]],
	paint: ArcPaint,
	style: Style<C>,
	color: impl Fn(TileColor) -> C,
	beside_score: bool,
) {
	if pts.len() < 2 {
		return;
	}
	let len = visual::polyline_length(pts);
	if len < 0.01 {
		return;
	}
	// Reserve one lane per channel. Compress mixed previews and dense
	// stacks before they can spill into a neighboring center arc.
	let channels = paint.lane_offsets(1.).iter().flatten().count().max(1);
	let count = paint.bead_count() + usize::from(paint.bead_match.is_some());
	let density = channels.max(count).max(paint.zag_count());
	let width = (style.width / (density as f32).sqrt()).min((len * 0.52) as f32).max(1.);
	let unit = f64::from(width);
	let stripe = unit * 0.63;
	// With two channels, the lanes sit a full pitch on either side.
	// Bring them closer together to keep the outer beads clear of a score.
	let pitch = if beside_score && channels == 2 { 1.15 } else { 2.2 };
	let lanes = paint.lane_offsets(unit * pitch);
	let zag_amp = (unit * 0.76).min(len * 0.25);
	let teeth = (len / (unit * 4.)).round().clamp(1., 2.);
	let stripe_w = width * visual::STRIPE_STRAND_WIDTH_SCALE;
	let zag_w = (width * 0.8).max(1.);
	let hitch_r = (unit * 1.6).min(len * 0.2);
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
				let w = if thick { width * 1.08 } else { width };
				surface.stroke(&visual::offset_polyline(pts, normal), w, color(c), visual::Z_ARC);
			}
		}
		ArcBody::Triple(colors) => {
			for (c, i) in colors.into_iter().zip([-1., 0., 1.]) {
				let path = visual::offset_polyline(pts, i * unit);
				surface.stroke(&path, width * 0.62, color(c), visual::Z_ARC);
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
			for (half, colors) in hitch(&path, hitch_r, from, to) {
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
			let amp = f64::from(w) * if n >= 3 { 1.45 } else { 0.87 };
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
				for (half, colors) in hitch(&path, hitch_r, from, to) {
					weave(&half, colors);
				}
			}
		}
	}
	let zags = paint.zags_from.iter().chain(&paint.zags_to).chain(&paint.zags_mid).flatten();
	let spacing = unit * 2.45;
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
	// Echo the rim's 1.35-diameter pitch. Center at least one separate
	// disc on each visible half, including short pressure contacts.
	let diameter = unit * 1.24;
	for (c, off) in beads.zip(visual::zag_center_offsets(count, diameter * 1.22)) {
		let path = visual::offset_polyline(pts, lanes[3].unwrap_or_default() + off);
		let length = visual::polyline_length(&path);
		let n = (length / (1.35 * diameter)).round().max(1.) as usize;
		let radius = (diameter * 0.5).min(length / n as f64 * 0.40);
		let mut tris = Vec::with_capacity(12 * n);
		for i in 0..n {
			let (p, _) = visual::polyline_sample(&path, (i as f64 + 0.5) / n as f64);
			let rim = visual::circle_polyline(p, radius, 12);
			for pair in rim.windows(2) {
				tris.push([p, pair[0], pair[1]].map(|v| v.map(|x| x as f32)));
			}
		}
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
	fn outcomes_share_one_symbol_per_score_in_either_direction() {
		let green = tile(&[(Green, Normal)]);
		let blue = tile(&[(Blue, Normal)]);
		let blue_zag = tile(&[(Blue, Zag)]);
		let blue_bead = tile(&[(Blue, Bead)]);
		let blue_braid = tile(&[(Blue, Braid)]);
		let twist = tile(&[(Blue, Braid), (Orange, Braid)]);
		let cancelled = tile(&[(Blue, Bead), (Green, Normal)]);
		for rules in [RuleSet::puzzle(), RuleSet::developed_c()] {
			let bead_link = visual::arc_paint_for_rules(Some(blue), Some(blue_bead), &rules);
			assert_eq!(bead_link.bead_match, Some(Blue));
			assert!(!bead_link.has_normal_lane(), "the bead link already shows blue");
			for (a, b, mark) in [
				(green, blue, Some(Mark::Neutral)),
				(green, blue_zag, Some(Mark::Neutral)),
				(green, blue_braid, Some(Mark::Neutral)),
				(green, twist, Some(Mark::Neutral)),
				(green, blue_bead, Some(Mark::Mismatch(1))),
				(green, cancelled, Some(Mark::Neutral)),
				(blue, blue_bead, None),
				(blue, blue_zag, Some(Mark::Mismatch(1))),
				(twist, twist, None),
				(green, green, None),
			] {
				for (l, r) in [(a, b), (b, a)] {
					let expected = if rules.is_pattern() && mark.is_none() {
						Some(Mark::Match(
							crate::game::EdgeChannels::between(l, r, &rules).extremum_score().0,
						))
					} else {
						mark
					};
					assert_eq!(visual::contact_paint(Some(l), Some(r), &rules).1, expected);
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
