//! Render the same geometry as the world, into a transparent layer sized
//! to the scrollable practice pane. Only rebuilt when the lesson changes.
use super::*;
use crate::{game::RuleSet, render, ui::contact, visual};
use bevy::asset::RenderAssetUsages;
use image::{Rgba, RgbaImage};

/// A preview is disposable. Practice validates the actual tap independently,
/// so trying a non-matching candidate never submits or mutates the position.
pub(super) fn preview(p: &Practice) -> Option<(u8, Tile)> {
	let Some(Action::Hand(i)) = p.selected else { return None };
	let tile = *p.lesson.hand.get(i as usize)?;
	let at = match p.lesson.gold.as_slice() {
		[one] => *one,
		many => *many.iter().find(|n| p.lesson.outline.contains(n))?,
	};
	(!p.solved && p.phase == 0 && !p.lesson.pieces.iter().any(|(id, _)| *id == at))
		.then_some((at, tile))
}

fn at(p: &Practice, preview: Option<(u8, Tile)>, id: u8) -> Option<Tile> {
	p.lesson
		.pieces
		.iter()
		.copied()
		.chain(preview)
		.find(|(n, _)| *n == id)
		.map(|(_, t)| t)
}

pub(super) fn join_label(p: &Practice, preview: Option<(u8, Tile)>, id: u8) -> &'static str {
	let neighbor = at(p, preview, id);
	let center = at(p, preview, 1);
	let paint = visual::arc_paint_for_rules(neighbor, center, &RuleSet::pattern_maker());
	match (id, center.is_some(), paint.body) {
		(0, false, _) => "Green",
		(_, false, _) => "Orange",
		(0, true, visual::ArcBody::Solid { .. }) => "Green match",
		(_, true, visual::ArcBody::Solid { .. }) => "Orange match",
		_ => "Mismatch",
	}
}

fn rgba(color: Color) -> Rgba<u8> {
	Rgba(color.to_srgba().to_u8_array())
}

// Preserve front/back order for braids and zigzags at crossings.
#[derive(Default)]
struct Layer {
	strokes: Vec<(f32, Vec<[f64; 2]>, f32, Color)>,
	beads: Vec<(Vec<[[f32; 2]; 3]>, Color)>,
}
impl contact::Surface for Layer {
	fn stroke(&mut self, pts: &[[f64; 2]], width: f32, color: Color, z: f32) {
		self.strokes.push((z, pts.to_vec(), width, color));
	}
	fn triangles(&mut self, tris: &[[[f32; 2]; 3]], color: Color, _: f32) {
		self.beads.push((tris.to_vec(), color));
	}
}
impl Layer {
	fn image(mut self, size: Vec2) -> Image {
		let mut img = RgbaImage::new(size.x.ceil() as u32, size.y.ceil() as u32);
		self.strokes.sort_by(|a, b| a.0.total_cmp(&b.0));
		for (_, pts, width, color) in self.strokes {
			render::stroke_polyline(&mut img, &pts, rgba(color), f64::from(width));
		}
		for (tris, color) in self.beads {
			render::fill_tris(&mut img, &tris, rgba(color));
		}
		Image::from_dynamic(
			image::DynamicImage::ImageRgba8(img),
			true,
			RenderAssetUsages::RENDER_WORLD,
		)
	}
}

pub(super) fn layer(
	p: &Practice,
	size: Vec2,
	centers: &[Vec2],
	project: impl Fn(f32, f32) -> Vec2,
	diameter: f32,
	preview: Option<(u8, Tile)>,
) -> Image {
	let mut layer = Layer::default();
	let puzzle = p.course == Course::Puzzle;
	let rules = if puzzle { RuleSet::puzzle() } else { RuleSet::pattern_maker() };
	let mut edge = |a, b, points: &[[f64; 2]]| {
		// Short illustrated edges and the denser rosette use the same
		// proportions, with a smaller pitch than full-sized board meshes.
		let width = (diameter * 0.062).clamp(1.3, 4.6);
		let unit = f64::from(width);
		let scale = width * 27.;
		let style = contact::Style {
			width,
			neutral_width: width * 0.75,
			neutral: if puzzle { PAPER } else { SAGE },
			stripe_off: unit * 0.65,
			hitch_r: unit * 1.95,
			braid_amp: unit,
			zag_amp: unit * 0.87,
			scale,
			teeth: (visual::polyline_length(points) / (unit * 3.)).clamp(6., 14.),
			turns: visual::braid_turns_along(points, scale),
		};
		contact::draw(&mut layer, points, at(p, preview, a), at(p, preview, b), &rules, style);
	};
	if p.course == Course::Duel {
		for (a, b, points) in crate::pattern_cards::mini_arcs() {
			let path = points
				.into_iter()
				.map(|(x, y)| project(x, y).as_dvec2().to_array())
				.collect::<Vec<_>>();
			edge(a, b, &path);
		}
	} else {
		for &(a, b) in &p.lesson.edges {
			let start = centers[a as usize];
			let end = centers[b as usize];
			// Supply enough samples for the same wavy and braided strands.
			let path = (0..=visual::ARC_SAMPLES)
				.map(|i| {
					start.lerp(end, i as f32 / visual::ARC_SAMPLES as f32).as_dvec2().to_array()
				})
				.collect::<Vec<_>>();
			edge(a, b, &path);
		}
	}
	layer.image(size)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::visual::{ArcBody, BraidLane};

	fn contact(p: &Practice, a: u8, b: u8) -> visual::ArcPaint {
		let from = at(p, preview(p), a);
		let to = at(p, preview(p), b);
		let live = visual::arc_paint_for_rules(from, to, &RuleSet::pattern_maker());
		assert_eq!(live, visual::arc_paint_for_rules(from, to, &RuleSet::puzzle()));
		live
	}

	#[test]
	fn potential_and_preview_follow_the_selected_tile_until_placement() {
		let mut p = Practice::new(Course::Basics, 1);
		let before = p.lesson.pieces.clone();
		assert!(preview(&p).is_none());
		assert!(matches!(contact(&p, 0, 1).body, ArcBody::Solid { thick: false, .. }));
		p.input(Action::Hand(0));
		assert!(matches!(contact(&p, 1, 2).body, ArcBody::Hitch { .. }));
		assert_eq!(join_label(&p, preview(&p), 2), "Mismatch");
		p.input(Action::Site(1));
		assert!(!p.solved);
		assert_eq!(p.lesson.pieces, before);
		p.input(Action::Hand(1));
		let both = [contact(&p, 0, 1), contact(&p, 1, 2)];
		assert!(both
			.iter()
			.all(|paint| matches!(paint.body, ArcBody::Solid { thick: true, .. })));
		p.input(Action::Site(1));
		assert!(p.solved);
		assert!(preview(&p).is_none());
		assert_eq!(both, [contact(&p, 0, 1), contact(&p, 1, 2)]);
	}

	#[test]
	fn lesson_effects_respect_winning_lanes_and_quiet_ties() {
		let mut p = Practice::new(Course::Tactics, 2);
		p.input(Action::Hand(1));
		assert!(matches!(contact(&p, 0, 1).braid, Some(BraidLane::Weave { .. })));
		let mut p = Practice::new(Course::Tactics, 3);
		assert!(contact(&p, 0, 1).has_bead_lane());
		p.input(Action::Hand(1));
		let tie = contact(&p, 0, 1);
		assert_eq!(tie.body, ArcBody::Neutral);
		assert!(!tie.has_bead_lane());
		let mut p = Practice::new(Course::Tactics, 4);
		p.input(Action::Hand(1));
		assert!(contact(&p, 0, 1).has_zag_lane());
	}

	#[test]
	fn rosette_preview_uses_only_the_outlined_home_site() {
		let mut p = Practice::new(Course::Duel, 0);
		p.input(Action::Hand(0));
		assert_eq!(preview(&p).map(|(id, _)| id), Some(18));
		let mut curves = 0;
		for (a, b, pts) in crate::pattern_cards::mini_arcs() {
			for (i, site) in [(0, a), (pts.len() - 1, b)] {
				let (x, y) = p.lesson.sites[site as usize];
				assert!((pts[i].0 - x).hypot(pts[i].1 - y) < 1e-5);
			}
			curves += usize::from([a, b].contains(&0) && [a, b].contains(&18));
		}
		assert_eq!(curves, 2);
	}
}
