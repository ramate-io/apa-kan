//! Original Celtic tree-of-life illustration and the Grove puzzle graph.
//!
//! The same Catmull-Rom splines define the ivory ribbons, positions of the
//! playable nodes, and curved paths between them.

use std::f64::consts::PI;

use crate::game::{CrownSlot, TileColor};

/// Circle that bounds the silhouette, in board units.
pub const RING_R: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeLayer {
	Under,
	Mid,
	Over,
	Bark,
}

#[derive(Clone, Debug)]
pub struct Stroke {
	pub pts: Vec<[f64; 2]>,
	pub width0: f64,
	pub width1: f64,
	pub layer: StrokeLayer,
}

#[derive(Clone, Debug)]
pub struct Leaf {
	pub center: [f64; 2],
	pub angle: f64,
	pub length: f64,
	pub width: f64,
	/// True for the eight fill-to-win crown leaves on the upper rim.
	pub crown: bool,
}

#[derive(Clone, Debug)]
pub struct GroveGraph {
	pub nodes: Vec<[f64; 2]>,
	pub edges: Vec<[u8; 2]>,
	pub paths: Vec<Vec<[f64; 2]>>,
	pub crowns: Vec<CrownSlot>,
	pub spawns: Vec<u8>,
	pub center: u8,
}

#[derive(Clone, Debug)]
pub struct GroveArt {
	pub strokes: Vec<Stroke>,
	pub leaves: Vec<Leaf>,
}

/// Stable IDs keep crown constraints, hand distances and saved paths independent
/// of the drawing. The same spline through each run of nodes supplies the
/// playable arcs and the broad ivory wood surrounding them.
const STEPS: usize = 14;
const CROWNS: [u8; 8] = [51, 53, 55, 56, 58, 59, 61, 63];
const CROWN_ANGLES: [f64; 8] = [165., 140., 115., 95., 75., 55., 35., 15.];

/// Chains are ordered from the trunk towards the tips, with a start and end
/// width used to taper the wood. No edge is implicit at a visual crossing.
const LIMBS: &[(&[u8], f64, f64)] = &[
	(&[0, 1, 2, 3, 4], 0.78, 0.44),
	(&[0, 5, 6, 7, 8, 9, 0], 0.32, 0.22),
	(&[0, 10, 11, 12, 13, 14, 0], 0.32, 0.22),
	(&[0, 15], 0.30, 0.21),
	(&[15, 16, 17, 18, 19, 20, 15], 0.19, 0.19),
	(&[4, 21, 22, 23, 24, 30, 31], 0.30, 0.10),
	(&[4, 32, 33, 34, 35], 0.30, 0.11),
	(&[22, 25, 26, 27, 28, 29, 66, 56], 0.23, 0.10),
	(&[33, 36, 37, 38, 39, 40], 0.23, 0.11),
	(&[4, 41, 42, 43], 0.21, 0.10),
	(&[23, 44, 45, 46, 52, 64, 53], 0.21, 0.10),
	(&[33, 47, 48, 49], 0.21, 0.11),
	(&[45, 50, 51], 0.15, 0.10),
	(&[28, 54, 65, 55], 0.15, 0.10),
	(&[39, 57, 67, 58], 0.15, 0.10),
	(&[38, 68, 59], 0.15, 0.10),
	(&[37, 60, 69, 61], 0.15, 0.10),
	(&[48, 62, 70, 63], 0.15, 0.10),
	// The outer roots offer direct climbs. Inside, cross the trunk or
	// change branches at a scroll to adjust an exact two- or three-step move.
	(&[6, 44], 0.18, 0.14),
	(&[11, 47], 0.18, 0.14),
	(&[5, 24], 0.19, 0.14),
	(&[10, 34], 0.19, 0.14),
	(&[31, 21], 0.11, 0.11),
	(&[30, 2, 35], 0.13, 0.13),
	(&[4, 43, 28], 0.15, 0.11),
	(&[41, 39], 0.11, 0.11),
	(&[42, 40], 0.11, 0.11),
	(&[46, 26], 0.11, 0.11),
	(&[49, 37], 0.11, 0.11),
];

fn positions() -> Vec<[f64; 2]> {
	let crown = |idx: usize| polar(CROWN_ANGLES[idx], 4.82);
	vec![
		// 0–4. Trunk
		[0., -1.03],
		[-0.16, -0.39],
		[0.06, 0.22],
		[0.18, 0.82],
		[0., 1.43],
		// 5–20. Left, right and central returning roots
		[-1.76, -1.48],
		[-3.04, -2.3],
		[-2.28, -3.70],
		[-1.12, -3.55],
		[-1.23, -2.44],
		[1.76, -1.48],
		[3.04, -2.3],
		[2.28, -3.70],
		[1.12, -3.55],
		[1.23, -2.44],
		[0., -1.93],
		[0.60, -2.59],
		[0.49, -3.46],
		[0., -4.23],
		[-0.49, -3.46],
		[-0.60, -2.59],
		// 21–31. Left scroll and arch
		[-1., 1.61],
		[-1.95, 1.15],
		[-2.49, 0.00],
		[-1.81, -0.53],
		[-1.77, 1.91],
		[-2.18, 2.45],
		[-1.57, 2.94],
		[-1.00, 2.88],
		[-0.42, 3.54],
		[-1.03, 0.05],
		[-1.28, 0.76],
		// 32–40. Right scroll and arch
		[1.13, 1.47],
		[2.03, 0.98],
		[2.15, -0.31],
		[1.32, 0.18],
		[1.69, 1.74],
		[2.49, 2.08],
		[1.88, 2.72],
		[0.99, 2.84],
		[0.28, 3.03],
		// 41–49. Central tendril and lateral boughs
		[0.45, 2.18],
		[-0.18, 2.71],
		[-0.66, 2.14],
		[-3.27, -0.24],
		[-3.43, 0.91],
		[-2.63, 1.81],
		[2.91, 0.27],
		[3.17, 0.92],
		[3.46, 1.59],
		// 50–63. Intermediate points and crown slots, clockwise along the rim
		polar(162., 4.11),
		crown(0),
		polar(141., 3.67),
		crown(1),
		polar(108., 3.61),
		crown(2),
		crown(3),
		polar(70., 3.61),
		crown(4),
		crown(5),
		polar(34., 3.69),
		crown(6),
		polar(12., 3.76),
		crown(7),
		// 64–70. Additional steps on crown stems
		polar(140., 4.28),
		polar(110., 4.19),
		polar(97., 4.16),
		polar(75., 4.20),
		polar(59., 4.04),
		polar(36., 4.25),
		polar(17., 4.26),
	]
}

fn limb_path(nodes: &[[f64; 2]], ids: &[u8]) -> Vec<[f64; 2]> {
	// Small bends prevent the long branches reading as chords at high zoom.
	let mut points = vec![nodes[usize::from(ids[0])]];
	for edge in ids.windows(2) {
		let [ax, ay] = nodes[usize::from(edge[0])];
		let [bx, by] = nodes[usize::from(edge[1])];
		let bend = match (edge[0], edge[1]) {
			(11, 47)
			| (10, 34)
			| (2, 35)
			| (4, 43)
			| (41, 39)
			| (43, 28)
			| (46, 26)
			| (49, 37)
			| (0, 5)
			| (14, 0)
			| (6, 7)
			| (7, 8)
			| (8, 9)
			| (22, 23)
			| (23, 24)
			| (24, 30)
			| (32, 33)
			| (33, 34)
			| (34, 35)
			| (33, 47)
			| (44, 45)
			| (45, 46)
			| (41, 42)
			| (42, 43)
			| (38, 39) => -0.13,
			(6, 44)
			| (5, 24)
			| (30, 2)
			| (42, 40)
			| (31, 21)
			| (0, 10)
			| (9, 0)
			| (11, 12)
			| (12, 13)
			| (13, 14)
			| (4, 21)
			| (21, 22)
			| (25, 26)
			| (36, 37)
			| (47, 48)
			| (48, 49) => 0.13,
			_ => 0.,
		};
		points.push([(ax + bx) * 0.5 - bend * (by - ay), (ay + by) * 0.5 + bend * (bx - ax)]);
		points.push([bx, by]);
	}
	catmull(&points, STEPS / 2)
}

pub fn graph() -> GroveGraph {
	let nodes = positions();
	let mut edges = Vec::new();
	let mut paths = Vec::new();
	for &(ids, _, _) in LIMBS {
		let pts = limb_path(&nodes, ids);
		for (i, pair) in ids.windows(2).enumerate() {
			edges.push([pair[0], pair[1]]);
			paths.push(pts[i * STEPS..=(i + 1) * STEPS].to_vec());
		}
	}
	use TileColor::{Blue, Green, Orange, Teal};
	let colors = [Green, Blue, Orange, Teal, Blue, Green, Orange, Teal];
	let crowns = CROWNS
		.into_iter()
		.zip(colors)
		.map(|(node, color)| CrownSlot { node, color: Some(color) })
		.collect();
	GroveGraph { nodes, edges, paths, crowns, spawns: vec![0, 5, 6, 10, 11, 12], center: 4 }
}

pub fn crown_leaves() -> impl Iterator<Item = Leaf> {
	CROWN_ANGLES.into_iter().map(|deg| Leaf {
		// Start under the pip so the whole slot fits in the golden leaf.
		center: polar(deg, 4.67),
		angle: rad(deg),
		length: 0.60,
		width: 0.21,
		crown: true,
	})
}

/// Tapered filigree. Only the ivory limbs carry routes. Fine bark channels
/// continue through the fork into the flared roots.
pub fn art() -> GroveArt {
	let mut art = GroveArt { strokes: Vec::new(), leaves: crown_leaves().collect() };
	let nodes = positions();
	for &(ids, width0, width1) in LIMBS {
		art.strokes.push(Stroke {
			pts: limb_path(&nodes, ids),
			width0,
			width1,
			layer: StrokeLayer::Mid,
		});
	}
	for (radius, width, layer) in
		[(RING_R, 0.041, StrokeLayer::Over), (RING_R - 0.11, 0.018, StrokeLayer::Under)]
	{
		art.strokes.push(Stroke {
			pts: circle_pts(radius, 240),
			width0: width,
			width1: width,
			layer,
		});
	}
	for side in [-1., 1.] {
		art.flourishes(side);
	}
	// Sprigs take their origins directly from the boughs, so the silhouettes
	// follow any further adjustments to the playable node positions.
	for &(id, angle, length) in &[
		(1, 177., 0.86),
		(1, 14., 1.05),
		(3, 9., 0.71),
		(3, 170., 1.0),
		(4, 37., 0.76),
		(4, 92., 0.74),
		(22, 204., 0.45),
		(24, 202., 0.67),
		(25, 163., 0.54),
		(26, 115., 1.12),
		(28, 20., 0.64),
		(29, 127., 0.68),
		(30, 244., 0.52),
		(31, 194., 0.75),
		(32, 64., 0.77),
		(33, 5., 0.78),
		(34, 204., 0.71),
		(35, 59., 0.57),
		(37, 73., 1.00),
		(39, 30., 0.64),
		(40, 83., 1.16),
		(44, 170., 0.93),
		(46, 287., 0.51),
		(47, 348., 0.84),
		(50, 84., 0.58),
		(52, 203., 0.69),
		(54, 166., 0.93),
		(57, 54., 0.68),
		(60, 347., 0.85),
	] {
		art.sprig(nodes[id], angle, length);
	}
	art
}

impl GroveArt {
	fn stem(&mut self, layer: StrokeLayer, pts: &[[f64; 2]], width0: f64, width1: f64) {
		self.strokes.push(Stroke { pts: catmull(pts, 10), width0, width1, layer });
	}

	/// Curled rootlets counterweave beneath the three playable root loops.
	/// Long shoots fill the open space beneath the scrolled lower boughs.
	fn flourishes(&mut self, side: f64) {
		use StrokeLayer::{Bark, Mid, Over, Under};
		let mirror = |pts: &[[f64; 2]]| pts.iter().map(|[x, y]| [x * side, *y]).collect::<Vec<_>>();
		let mut trail = |layer, w, pts: &[[f64; 2]]| self.stem(layer, &mirror(pts), w, 0.008);
		trail(
			Under,
			0.16,
			&[
				[0., -1.12],
				[1.14, -1.58],
				[2.25, -2.28],
				[2.23, -2.91],
				[1.58, -3.05],
				[0.47, -2.75],
				[0., -3.34],
				[0.46, -3.82],
				[1.53, -4.26],
				[2.44, -3.92],
			],
		);
		trail(
			Under,
			0.12,
			&[
				[0., -1.0],
				[1.24, -1.58],
				[2.34, -1.56],
				[3.37, -1.01],
				[4., -1.21],
				[4.14, -1.85],
				[3.76, -2.14],
				[3.50, -1.7],
				[3.84, -1.53],
			],
		);
		trail(
			Under,
			0.08,
			&[
				[0.0, -4.24],
				[0.68, -4.63],
				[1.74, -4.46],
				[2.43, -3.84],
				[2.71, -2.87],
				[2.32, -2.25],
				[1.81, -2.27],
				[1.79, -2.64],
				[2.08, -2.59],
			],
		);
		trail(
			Under,
			0.08,
			&[
				[1.34, -3.78],
				[0.69, -3.91],
				[0.15, -3.42],
				[0.36, -2.27],
				[1.36, -1.72],
				[2.25, -1.61],
			],
		);
		trail(Under, 0.08, &[[2.63, -3.35], [3.37, -2.77], [3.92, -2.13], [4.44, -1.90]]);
		trail(Mid, 0.37, &[[0., -0.84], [0.95, -1.33], [1.8, -1.42], [2.75, -1.08], [3.10, -0.58]]);
		trail(Mid, 0.22, &[[0., -1.05], [0.74, -1.34], [1.50, -1.78], [2.02, -2.0], [2.36, -1.85]]);
		trail(Under, 0.12, &[[0., 1.35], [0.63, 1.68], [1.04, 2.10], [0.96, 2.60]]);
		trail(Under, 0.09, &[[1.84, 1.14], [2.50, 0.74], [2.86, 0.93], [2.73, 1.30]]);
		trail(
			Under,
			0.08,
			&[
				[0., -1.0],
				[0.94, -1.12],
				[1.45, -0.76],
				[2.43, -0.93],
				[3.60, -0.55],
				[3.96, 0.27],
				[4.59, 0.42],
			],
		);
		trail(
			Over,
			0.04,
			&[
				[0., -0.95],
				[0.90, -1.22],
				[2.03, -1.01],
				[2.90, -0.69],
				[3.54, -0.87],
				[3.63, -1.18],
			],
		);
		trail(Bark, 0.037, &[[0., -0.91], [0.84, -1.36], [1.57, -1.60], [2.0, -1.52]]);
		trail(Bark, 0.027, &[[0., 1.36], [0.58, 1.56], [0.91, 1.72]]);
		if side > 0. {
			trail(
				Bark,
				0.05,
				&[[0.38, -1.1], [0.02, -0.45], [0.21, 0.13], [0.32, 0.85], [0.11, 1.46]],
			);
			trail(
				Bark,
				0.034,
				&[[-0.35, -1.11], [-0.41, -0.45], [-0.15, 0.21], [0.04, 0.79], [-0.11, 1.44]],
			);
		}

		for &(x, y, angle, length) in
			&[(1.27, -1.27, 54., 0.58), (2.40, -1.17, 54., 0.61), (3.88, -0.05, 39., 0.56)]
		{
			self.sprig([side * x, y], if side > 0. { angle } else { 180. - angle }, length);
		}
	}

	fn sprig(&mut self, [x, y]: [f64; 2], angle: f64, length: f64) {
		let axis = rad(angle);
		let point = |t: f64| {
			let a = axis + 0.29 * (1. - t);
			[x + length * t * a.cos(), y + length * t * a.sin()]
		};
		self.stem(
			StrokeLayer::Under,
			&[point(0.), point(0.39), point(0.72), point(1.)],
			0.054 * length,
			0.008,
		);
		for &(t, turn, size) in &[
			(0.31, 0.91, 0.36),
			(0.50, -0.91, 0.37),
			(0.66, 0.72, 0.34),
			(0.80, -0.78, 0.32),
			(0.94, -0.15, 0.37),
		] {
			self.leaves.push(Leaf {
				center: point(t),
				angle: axis + turn,
				length: length * size,
				width: length * size * 0.30,
				crown: false,
			});
		}
	}
}
/// Filled ribbon polygon in board space (left offset + reversed right offset).
pub fn ribbon_polygon(pts: &[[f64; 2]], width0: f64, width1: f64) -> Vec<[f64; 2]> {
	if pts.len() < 2 {
		return Vec::new();
	}
	let n = pts.len();
	let mut left = Vec::with_capacity(n);
	let mut right = Vec::with_capacity(n);
	for i in 0..n {
		let (nx, ny) = poly_normal(pts, i);
		let t = i as f64 / (n - 1) as f64;
		let w = (width0 + (width1 - width0) * t) * 0.5;
		left.push([pts[i][0] + nx * w, pts[i][1] + ny * w]);
		right.push([pts[i][0] - nx * w, pts[i][1] - ny * w]);
	}
	right.reverse();
	left.append(&mut right);
	left
}

/// Triangle-strip tessellation of a tapered stroke. Fan triangulation of a
/// closed ribbon would fill the interior of loops (and the bounding circle);
/// this keeps the interior open so the green field shows through.
pub fn ribbon_triangles(pts: &[[f64; 2]], width0: f64, width1: f64) -> Vec<[[f64; 2]; 3]> {
	if pts.len() < 2 {
		return Vec::new();
	}
	let n = pts.len();
	let mut left = Vec::with_capacity(n);
	let mut right = Vec::with_capacity(n);
	for i in 0..n {
		let (nx, ny) = poly_normal(pts, i);
		let t = if n == 1 { 0.0 } else { i as f64 / (n - 1) as f64 };
		let w = (width0 + (width1 - width0) * t) * 0.5;
		left.push([pts[i][0] + nx * w, pts[i][1] + ny * w]);
		right.push([pts[i][0] - nx * w, pts[i][1] - ny * w]);
	}
	let mut tris = Vec::with_capacity((n.saturating_sub(1)) * 2);
	for i in 0..n - 1 {
		if dist(pts[i], pts[i + 1]) < 1e-9 {
			continue;
		}
		tris.push([left[i], right[i], left[i + 1]]);
		tris.push([right[i], right[i + 1], left[i + 1]]);
	}
	tris
}

/// Almond / leaf polygon in board space.
pub fn leaf_polygon(leaf: &Leaf) -> Vec<[f64; 2]> {
	let (ca, sa) = (leaf.angle.cos(), leaf.angle.sin());
	let tip = [leaf.center[0] + ca * leaf.length, leaf.center[1] + sa * leaf.length];
	let base = [leaf.center[0] - ca * leaf.length * 0.18, leaf.center[1] - sa * leaf.length * 0.18];
	let (nx, ny) = (-sa, ca);
	let mut left = Vec::with_capacity(16);
	let mut right = Vec::with_capacity(16);
	for i in 0..16 {
		let t = i as f64 / 15.0;
		let env = (t * PI).sin() * leaf.width;
		let p = [base[0] + (tip[0] - base[0]) * t, base[1] + (tip[1] - base[1]) * t];
		left.push([p[0] + nx * env, p[1] + ny * env]);
		right.push([p[0] - nx * env, p[1] - ny * env]);
	}
	right.reverse();
	left.append(&mut right);
	left
}

fn polar(deg: f64, r: f64) -> [f64; 2] {
	let a = rad(deg);
	[r * a.cos(), r * a.sin()]
}

fn rad(deg: f64) -> f64 {
	deg * PI / 180.0
}

fn circle_pts(r: f64, n: usize) -> Vec<[f64; 2]> {
	(0..=n)
		.map(|i| {
			let a = 2.0 * PI * i as f64 / n as f64;
			[r * a.cos(), r * a.sin()]
		})
		.collect()
}

fn catmull(pts: &[[f64; 2]], n_per: usize) -> Vec<[f64; 2]> {
	if pts.len() < 2 {
		return pts.to_vec();
	}
	let mut ext = Vec::with_capacity(pts.len() + 2);
	ext.push(pts[0]);
	ext.extend_from_slice(pts);
	ext.push(*pts.last().unwrap_or(&pts[0]));
	let mut out = Vec::new();
	for i in 1..ext.len() - 2 {
		let (p0, p1, p2, p3) = (ext[i - 1], ext[i], ext[i + 1], ext[i + 2]);
		for j in 0..n_per {
			let t = j as f64 / n_per as f64;
			let t2 = t * t;
			let t3 = t2 * t;
			out.push([
				0.5 * ((2.0 * p1[0])
					+ (-p0[0] + p2[0]) * t
					+ (2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0]) * t2
					+ (-p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0]) * t3),
				0.5 * ((2.0 * p1[1])
					+ (-p0[1] + p2[1]) * t
					+ (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * t2
					+ (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * t3),
			]);
		}
	}
	if let Some(&last) = pts.last() {
		out.push(last);
	}
	out
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
	let dx = a[0] - b[0];
	let dy = a[1] - b[1];
	(dx * dx + dy * dy).sqrt()
}

fn poly_normal(pts: &[[f64; 2]], i: usize) -> (f64, f64) {
	let prev = if i == 0 { pts[0] } else { pts[i - 1] };
	let next = if i + 1 >= pts.len() { pts[i] } else { pts[i + 1] };
	let dx = next[0] - prev[0];
	let dy = next[1] - prev[1];
	let len = (dx * dx + dy * dy).sqrt().max(1e-9);
	(-dy / len, dx / len)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::board::Board;

	#[test]
	fn grove_graph_is_a_playable_tree_of_life() {
		let g = graph();
		assert_eq!(g.nodes.len(), 71);
		assert_eq!(g.edges.len(), 86);
		assert_eq!(
			g.crowns.iter().map(|c| c.node).collect::<Vec<_>>(),
			[51, 53, 55, 56, 58, 59, 61, 63]
		);
		assert_eq!(g.spawns, [0, 5, 6, 10, 11, 12]);
		assert_eq!(g.paths.len(), g.edges.len());
		for slot in &g.crowns {
			assert!(g.nodes[slot.node as usize][1] > 0.8, "crown must sit on the upper rim");
		}
		for &s in &g.spawns {
			assert!(g.nodes[s as usize][1] < 0.0, "spawns live in the roots");
		}
		use crate::board::{BoardSpec, GeometrySpec, SpawnSpec};
		let spec = BoardSpec {
			name: "Crown Ascent".into(),
			geometry: GeometrySpec::Graph {
				nodes: g.nodes.clone(),
				edges: g.edges.clone(),
				paths: g.paths.clone(),
			},
			spawns: SpawnSpec { open: g.spawns.clone(), p1: Vec::new(), p2: Vec::new() },
			center: Some(g.center),
			crown: None,
			crowns: g.crowns.iter().map(|s| s.node).collect(),
			rim: Vec::new(),
		};
		let board = Board::from_spec(&spec).unwrap();
		assert_eq!(board.node_count(), g.nodes.len());
		// Root loops: some node on a spawn's component has a cycle (degree >= 2
		// along a returning strand). At least the trunk base has 3+ neighbors.
		assert!(board.neighbors(g.center).len() >= 3);
		assert!(!board.neighbors(g.spawns[0]).is_empty());
		// Curved paths: at least one edge is not a straight chord.
		let mut curved = 0usize;
		for arc in board.arcs() {
			let pts = arc.sample(8);
			if pts.len() >= 3 {
				let a = pts[0];
				let b = pts[pts.len() / 2];
				let c = pts[pts.len() - 1];
				let abx = b[0] - a[0];
				let aby = b[1] - a[1];
				let acx = c[0] - a[0];
				let acy = c[1] - a[1];
				let cross = (abx * acy - aby * acx).abs();
				if cross > 0.02 {
					curved += 1;
				}
			}
		}
		assert!(curved >= 8, "edges should follow curling strands, curved={curved}");
		// Every crown is reachable from the spawn set.
		use std::collections::VecDeque;
		let mut seen = vec![false; board.node_count()];
		let mut q = VecDeque::new();
		for &s in board.spawns() {
			seen[s as usize] = true;
			q.push_back(s);
		}
		while let Some(n) = q.pop_front() {
			for &m in board.neighbors(n) {
				if !seen[m as usize] {
					seen[m as usize] = true;
					q.push_back(m);
				}
			}
		}
		for &c in board.crowns() {
			assert!(seen[c as usize], "crown {c} unreachable from spawns");
		}
		let reached = seen.iter().filter(|s| **s).count();
		assert_eq!(reached, board.node_count(), "all nodes must be reachable");
	}

	#[test]
	fn grove_tiles_fit_and_each_branch_connects_its_nodes() {
		let g = graph();
		for (i, &a) in g.nodes.iter().enumerate() {
			for (j, &b) in g.nodes[..i].iter().enumerate() {
				assert!(dist(a, b) > 0.5, "tiles overlap at nodes {i} and {j}");
			}
		}
		for (&[a, b], path) in g.edges.iter().zip(&g.paths) {
			assert_eq!(path.first(), g.nodes.get(usize::from(a)));
			assert_eq!(path.last(), g.nodes.get(usize::from(b)));
			assert!(path.windows(2).all(|p| dist(p[0], p[1]) > 1e-5));
		}
	}

	#[test]
	fn ribbon_triangles_do_not_fill_a_circle_disk() {
		let ring = circle_pts(RING_R, 64);
		let tris = ribbon_triangles(&ring, 0.22, 0.22);
		assert!(tris.len() > 40);
		let origin = [0.0, 0.0];
		let inside = tris.iter().any(|t| point_in_tri(origin, t[0], t[1], t[2]));
		assert!(!inside, "bounding ring must not fill the disk");
		let on_ring = [RING_R, 0.0];
		let hit = tris.iter().any(|t| point_in_tri(on_ring, t[0], t[1], t[2]));
		assert!(hit, "the ring stroke itself should cover a point on the circle");
	}

	fn point_in_tri(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
		fn cross(u: [f64; 2], v: [f64; 2]) -> f64 {
			u[0] * v[1] - u[1] * v[0]
		}
		let v0 = [c[0] - a[0], c[1] - a[1]];
		let v1 = [b[0] - a[0], b[1] - a[1]];
		let v2 = [p[0] - a[0], p[1] - a[1]];
		let den = cross(v0, v1);
		if den.abs() < 1e-12 {
			return false;
		}
		let u = cross(v2, v1) / den;
		let v = cross(v0, v2) / den;
		u >= 0.0 && v >= 0.0 && u + v <= 1.0
	}
}
