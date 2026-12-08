//! World-space polygons for the Grove tree-of-life illustration.

use crate::grove_tree::{self, Leaf, StrokeLayer};
use crate::visual::{self, ViewLayout};

pub const IVORY: [f32; 3] = [0.973, 0.961, 0.925];
pub const BARK: [f32; 3] = [0.894, 0.863, 0.784];

#[derive(Clone, Debug)]
pub struct ArtPoly {
	pub tris: Vec<[[f32; 2]; 3]>,
	pub color: [f32; 3],
	pub z: f32,
}

/// Filled triangles for the silhouette, in the same world space as board meshes.
pub fn world_polygons(layout: &ViewLayout) -> Vec<ArtPoly> {
	let art = grove_tree::art();
	let mut out = Vec::with_capacity(art.strokes.len() + art.leaves.len());
	for s in &art.strokes {
		let tris = grove_tree::ribbon_triangles(&s.pts, s.width0, s.width1);
		if tris.is_empty() {
			continue;
		}
		let (color, z) = match s.layer {
			StrokeLayer::Under => (IVORY, visual::Z_ART_UNDER),
			StrokeLayer::Mid => (IVORY, visual::Z_ART),
			StrokeLayer::Over => (IVORY, visual::Z_ART_OVER),
			StrokeLayer::Bark => (BARK, visual::Z_ART_BARK),
		};
		out.push(ArtPoly { tris: to_world_tris(layout, &tris), color, z });
	}
	for leaf in &art.leaves {
		let poly = grove_tree::leaf_polygon(leaf);
		if poly.len() < 3 {
			continue;
		}
		let pts = to_world(layout, &poly);
		let z = if leaf.crown { visual::Z_ART_OVER + 0.05 } else { visual::Z_ART + 0.05 };
		out.push(ArtPoly { tris: visual::polygon_triangles(&pts), color: IVORY, z });
	}
	out
}

pub fn crown_leaf_near(p: [f64; 2]) -> Option<Leaf> {
	grove_tree::art()
		.leaves
		.into_iter()
		.filter(|l| l.crown)
		.min_by(|a, b| {
			let da = dist2(a.center, p);
			let db = dist2(b.center, p);
			da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
		})
		.filter(|l| dist2(l.center, p).sqrt() < 0.35)
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
	let dx = a[0] - b[0];
	let dy = a[1] - b[1];
	dx * dx + dy * dy
}

fn to_world(layout: &ViewLayout, pts: &[[f64; 2]]) -> Vec<[f32; 2]> {
	pts.iter().map(|p| layout.board_to_world(*p)).collect()
}

fn to_world_tris(layout: &ViewLayout, tris: &[[[f64; 2]; 3]]) -> Vec<[[f32; 2]; 3]> {
	tris.iter()
		.map(|t| {
			[layout.board_to_world(t[0]), layout.board_to_world(t[1]), layout.board_to_world(t[2])]
		})
		.collect()
}
