//! Batched world-space meshes for the Grove illustration.
use crate::grove_tree::{self, Leaf, StrokeLayer};
use crate::visual::{self, ViewLayout};

pub const IVORY: [f32; 3] = [0.973, 0.950, 0.849];
const SAGE: [f32; 3] = [0.436, 0.625, 0.488];
const AMBER: [f32; 3] = [0.949, 0.735, 0.39];
const BARK: [f32; 3] = [0.367, 0.493, 0.364];
const SHADOW: [f32; 3] = [0.048, 0.195, 0.181];

/// Match the painted node sockets at every camera scale.
pub fn fit_nodes(layout: &mut ViewLayout) {
	layout.arc_width = (layout.scale * 0.032).max(1.5);
	layout.node_radius = (layout.scale * 0.060).max(2.);
	layout.spawn_radius = (layout.scale * 0.100).max(3.);
}

#[derive(Clone, Debug)]
pub struct ArtPoly {
	pub tris: Vec<[[f32; 2]; 3]>,
	pub color: [f32; 3],
	pub opacity: f32,
	pub z: f32,
}
impl ArtPoly {
	pub(crate) fn new(color: [f32; 3], z: f32) -> Self {
		Self { tris: Vec::new(), color, opacity: 1., z }
	}
	pub(crate) fn fill(&mut self, layout: &ViewLayout, poly: &[[f64; 2]]) {
		let pts: Vec<_> = poly.iter().map(|&p| layout.board_to_world(p)).collect();
		self.tris.extend(visual::polygon_triangles(&pts));
	}
	pub(crate) fn line(&mut self, layout: &ViewLayout, p: &[[f64; 2]], a: f64, b: f64) {
		// Lift hairlines together so leaf veins still taper all the way to zero.
		// Bound the correction for tiny details on very dense boards.
		let pixels = f64::from(layout.scale * layout.pixel_ratio) * a.max(b);
		let boost = (1.25 / pixels.max(0.01)).clamp(1., 1.8);
		self.tris.extend(
			grove_tree::ribbon_triangles(p, a * boost, b * boost)
				.iter()
				.map(|tri| tri.map(|v| layout.board_to_world(v))),
		);
	}
	pub(crate) fn disc(&mut self, layout: &ViewLayout, [x, y]: [f64; 2], r: f64) {
		let n = visual::circle_segments(r as f32 * layout.scale * layout.pixel_ratio);
		let pts: Vec<_> = (0..n)
			.map(|i| {
				let (s, c) = (std::f64::consts::TAU * f64::from(i) / f64::from(n)).sin_cos();
				[x + r * c, y + r * s]
			})
			.collect();
		self.fill(layout, &pts);
	}
}

/// Each material/layer pair needs just one mesh, even for a full canopy.
pub fn world_polygons(layout: &ViewLayout) -> Vec<ArtPoly> {
	let art = grove_tree::art();
	let mut shade = ArtPoly::new(SAGE, visual::Z_ART_UNDER);
	let mut leaf_blade = ArtPoly::new([0.812, 0.839, 0.64], visual::Z_ART_UNDER + 0.05);
	let mut veins = ArtPoly::new(SHADOW, visual::Z_ART_UNDER + 0.1);
	let mut gold = ArtPoly::new(AMBER, visual::Z_ART_UNDER + 0.15);
	let mut wood = ArtPoly::new(IVORY, visual::Z_ART);
	let mut grooves = ArtPoly::new(BARK, visual::Z_ART_BARK);
	let mut outer = ArtPoly::new(SHADOW, visual::Z_ARC + 0.20);
	let mut inner = ArtPoly::new(IVORY, visual::Z_ARC + 0.25);
	for s in &art.strokes {
		let batch = match s.layer {
			StrokeLayer::Under => &mut shade,
			StrokeLayer::Mid => &mut wood,
			StrokeLayer::Over => &mut gold,
			StrokeLayer::Bark => &mut grooves,
		};
		batch.line(layout, &s.pts, s.width0, s.width1);
	}
	for (i, leaf) in art.leaves.iter().enumerate() {
		let poly = grove_tree::leaf_polygon(leaf);
		if leaf.crown {
			let margin =
				Leaf { width: leaf.width + 0.054, length: leaf.length + 0.072, ..leaf.clone() };
			wood.fill(layout, &grove_tree::leaf_polygon(&margin));
			continue;
		}
		let batch = if i % 5 == 0 {
			&mut gold
		} else if i % 2 == 1 {
			&mut shade
		} else {
			&mut leaf_blade
		};
		batch.fill(layout, &poly);
		let tip = [
			leaf.center[0] + leaf.angle.cos() * leaf.length * 0.80,
			leaf.center[1] + leaf.angle.sin() * leaf.length * 0.80,
		];
		veins.line(layout, &[leaf.center, tip], leaf.width * 0.29, 0.);
	}
	let graph = grove_tree::graph();
	for (id, &pos) in graph.nodes.iter().enumerate() {
		if !graph.crowns.iter().any(|c| usize::from(c.node) == id) {
			outer.disc(layout, pos, 0.117);
			inner.disc(layout, pos, 0.094);
		}
	}
	vec![shade, leaf_blade, veins, gold, wood, grooves, outer, inner]
}

pub fn crown_leaf_near(p: [f64; 2]) -> Option<Leaf> {
	grove_tree::crown_leaves().find(|l| (l.center[0] - p[0]).hypot(l.center[1] - p[1]) < 0.35)
}
