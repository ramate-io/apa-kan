//! Original Celtic tree-of-life illustration and the Grove puzzle graph.
//!
//! The strokes are authored here as Catmull-Rom strands (not a trace of any
//! reference image). The playable graph is a subset of those strands: nodes
//! sit on the ribbons, edges follow them as polylines.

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

/// Ivory silhouette strokes and almond leaves.
pub fn art() -> GroveArt {
	let s = strands();
	let mut strokes = vec![
		Stroke {
			pts: circle_pts(RING_R, 128),
			width0: 0.22,
			width1: 0.22,
			layer: StrokeLayer::Mid,
		},
		Stroke { pts: s.root_l.clone(), width0: 0.26, width1: 0.18, layer: StrokeLayer::Over },
		Stroke { pts: s.root_r.clone(), width0: 0.26, width1: 0.18, layer: StrokeLayer::Over },
	];
	// Pretzel sits under the outer root loops at two crossings.
	for (pts, w0, w1) in gap_root_mid(&s.root_mid) {
		strokes.push(Stroke { pts, width0: w0, width1: w1, layer: StrokeLayer::Under });
	}
	strokes.push(Stroke {
		pts: s.trunk.clone(),
		width0: 0.92,
		width1: 0.30,
		layer: StrokeLayer::Over,
	});
	strokes.push(Stroke {
		pts: s.bark[0].clone(),
		width0: 0.045,
		width1: 0.030,
		layer: StrokeLayer::Bark,
	});
	strokes.push(Stroke {
		pts: s.bark[1].clone(),
		width0: 0.045,
		width1: 0.030,
		layer: StrokeLayer::Bark,
	});
	strokes.push(Stroke {
		pts: s.left_down.clone(),
		width0: 0.28,
		width1: 0.14,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.left_inner.clone(),
		width0: 0.14,
		width1: 0.09,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.left_up.clone(),
		width0: 0.22,
		width1: 0.12,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.right_down.clone(),
		width0: 0.28,
		width1: 0.13,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.right_up.clone(),
		width0: 0.22,
		width1: 0.12,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.center_lead.clone(),
		width0: 0.18,
		width1: 0.10,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.rim_canopy.clone(),
		width0: 0.16,
		width1: 0.16,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.left_side.clone(),
		width0: 0.16,
		width1: 0.11,
		layer: StrokeLayer::Mid,
	});
	strokes.push(Stroke {
		pts: s.right_side.clone(),
		width0: 0.16,
		width1: 0.11,
		layer: StrokeLayer::Mid,
	});
	for tw in &s.twigs {
		strokes.push(Stroke {
			pts: tw.clone(),
			width0: 0.11,
			width1: 0.07,
			layer: StrokeLayer::Mid,
		});
	}
	GroveArt { strokes, leaves: leaves() }
}

pub fn graph() -> GroveGraph {
	let s = strands();
	let mut b = GraphBuilder::default();

	// Trunk, fork is the geometric center.
	let trunk_ids = b.chain(&s.trunk, &[0.0, 0.28, 0.55, 0.78, 1.0]);
	let fork = *trunk_ids.last().expect("trunk");
	let base = trunk_ids[0];

	// Roots: loops that rejoin the trunk base (knotwork cycles).
	let rl = b.chain(&s.root_l, &[0.0, 0.18, 0.34, 0.48, 0.62, 0.78, 1.0]);
	let rr = b.chain(&s.root_r, &[0.0, 0.18, 0.34, 0.48, 0.62, 0.78, 1.0]);
	let rm = b.chain(&s.root_mid, &[0.0, 0.18, 0.36, 0.52, 0.68, 0.84, 1.0]);
	b.link(base, rl[0], &s.trunk, 0.0, 0.0);
	b.link(base, rr[0], &s.trunk, 0.0, 0.0);
	b.link(base, rm[0], &s.root_mid, 0.0, 0.0);

	// Three arms from the fork.
	let ld = b.chain(&s.left_down, &[0.0, 0.28, 0.55, 0.82, 1.0]);
	let lu = b.chain(&s.left_up, &[0.0, 0.28, 0.55, 0.82, 1.0]);
	let li = b.chain(&s.left_inner, &[0.0, 0.5, 1.0]);
	let rd = b.chain(&s.right_down, &[0.0, 0.28, 0.55, 0.82, 1.0]);
	let ru = b.chain(&s.right_up, &[0.0, 0.28, 0.55, 0.82, 1.0]);
	let cl = b.chain(&s.center_lead, &[0.0, 0.35, 0.65, 1.0]);
	b.link(fork, ld[0], &s.left_down, 0.0, 0.0);
	b.link(fork, rd[0], &s.right_down, 0.0, 0.0);
	b.link(fork, cl[0], &s.center_lead, 0.0, 0.0);
	// Elbow: left_down t≈0.45 is the rise takeoff.
	b.link(ld[2], lu[0], &s.left_up, 0.0, 0.0);
	b.link(rd[2], ru[0], &s.right_up, 0.0, 0.0);
	b.link(ld[4], li[0], &s.left_inner, 0.0, 0.0);

	let ls = b.chain(&s.left_side, &[0.0, 0.5, 1.0]);
	let rs = b.chain(&s.right_side, &[0.0, 0.5, 1.0]);
	b.link(ld[3], ls[0], &s.left_side, 0.0, 0.0);
	b.link(rd[2], rs[0], &s.right_side, 0.0, 0.0);

	// Crown leaves are dead-end stems off the canopy arms (not a playable
	// rim chain). Walking one leaf must not sit adjacent to another.
	let crown_deg = [165.0, 140.0, 115.0, 95.0, 75.0, 55.0, 35.0, 15.0];
	let mut crown_ids = Vec::with_capacity(8);
	let arm_ids: Vec<u8> = [&ld[..], &lu[..], &li[..], &rd[..], &ru[..], &ls[..], &rs[..], &cl[..]]
		.into_iter()
		.flatten()
		.copied()
		.collect();
	fn nearest_of(b: &GraphBuilder, p: [f64; 2], ids: &[u8]) -> u8 {
		let mut best = ids[0];
		let mut best_d = f64::MAX;
		for &id in ids {
			let d = dist(b.nodes[id as usize], p);
			if d < best_d {
				best_d = d;
				best = id;
			}
		}
		best
	}
	for &deg in &crown_deg {
		let leaf_pt = polar(deg, 4.82);
		let attach = nearest_of(&b, leaf_pt, &arm_ids);
		let attach_pt = b.nodes[attach as usize];
		let mid_pt = [attach_pt[0] * 0.4 + leaf_pt[0] * 0.6, attach_pt[1] * 0.4 + leaf_pt[1] * 0.6];
		let mid = {
			b.nodes.push(mid_pt);
			(b.nodes.len() - 1) as u8
		};
		let leaf_id = b.add(leaf_pt);
		b.add_edge(attach, mid, vec![attach_pt, mid_pt]);
		b.add_edge(mid, leaf_id, vec![mid_pt, leaf_pt]);
		crown_ids.push(leaf_id);
	}

	let spawn_pts = [
		sample_poly(&s.root_l, 0.34).0,
		sample_poly(&s.root_l, 0.48).0,
		sample_poly(&s.root_r, 0.34).0,
		sample_poly(&s.root_r, 0.48).0,
		sample_poly(&s.root_mid, 0.52).0,
		sample_poly(&s.root_l, 0.18).0,
	];
	let spawns: Vec<u8> = spawn_pts.iter().map(|p| b.nearest(*p)).collect();
	// 2-dot and 3-dot tiles only land on even / multiple-of-3 distances.
	// Pad odd crown stems so the constrained leaves stay reachable.
	b.pad_odd_crown_stems(&crown_ids, &spawns);

	let colors = [
		Some(TileColor::Green),
		None,
		Some(TileColor::Orange),
		None,
		None,
		None,
		Some(TileColor::Green),
		Some(TileColor::Teal),
	];
	let crowns: Vec<CrownSlot> = crown_ids
		.iter()
		.zip(colors)
		.map(|(&node, color)| CrownSlot { node, color })
		.collect();

	GroveGraph { nodes: b.nodes, edges: b.edges, paths: b.paths, crowns, spawns, center: fork }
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

struct Strands {
	trunk: Vec<[f64; 2]>,
	bark: [Vec<[f64; 2]>; 2],
	left_down: Vec<[f64; 2]>,
	left_inner: Vec<[f64; 2]>,
	left_up: Vec<[f64; 2]>,
	right_down: Vec<[f64; 2]>,
	right_up: Vec<[f64; 2]>,
	center_lead: Vec<[f64; 2]>,
	rim_canopy: Vec<[f64; 2]>,
	left_side: Vec<[f64; 2]>,
	right_side: Vec<[f64; 2]>,
	twigs: Vec<Vec<[f64; 2]>>,
	root_l: Vec<[f64; 2]>,
	root_r: Vec<[f64; 2]>,
	root_mid: Vec<[f64; 2]>,
}

fn strands() -> Strands {
	Strands {
		trunk: catmull(&[[0.0, -0.72], [-0.18, 0.10], [0.22, 0.95], [0.06, 1.62], [0.0, 2.22]], 22),
		bark: [
			catmull(&[[-0.12, -0.55], [-0.22, 0.20], [0.08, 1.05], [-0.04, 1.85]], 16),
			catmull(&[[0.14, -0.50], [0.02, 0.35], [0.20, 1.15], [0.08, 2.00]], 16),
		],
		left_down: catmull(
			&[
				[0.0, 2.22],
				[-1.25, 2.62],
				[-2.55, 2.20],
				[-3.35, 1.10],
				[-3.50, 0.05],
				[-3.05, -0.62],
				[-2.20, -0.35],
			],
			20,
		),
		left_inner: catmull(&[[-2.20, -0.35], [-1.70, 0.25], [-1.45, 1.05], [-1.65, 1.85]], 14),
		left_up: catmull(
			&[
				[-3.35, 1.10],
				[-3.85, 2.15],
				[-3.60, 3.25],
				[-2.55, 4.15],
				polar(115.0, 4.62),
				polar(95.0, 4.68),
			],
			22,
		),
		right_down: catmull(
			&[
				[0.0, 2.22],
				[1.40, 2.78],
				[2.70, 2.55],
				[3.50, 1.55],
				[3.72, 0.40],
				[3.25, -0.42],
				[2.35, -0.10],
				[1.85, 0.70],
			],
			20,
		),
		right_up: catmull(
			&[
				[3.50, 1.55],
				[4.00, 2.50],
				[3.55, 3.50],
				[2.40, 4.28],
				polar(65.0, 4.62),
				polar(85.0, 4.70),
			],
			22,
		),
		center_lead: catmull(
			&[
				[0.0, 2.22],
				[0.10, 2.95],
				[0.45, 3.55],
				[0.15, 4.05],
				[-0.45, 4.15],
				[-0.70, 3.70],
				[-0.25, 3.40],
				[0.25, 3.55],
			],
			18,
		),
		rim_canopy: arc_wavy(170.0, 10.0, 4.58, 0.12, 56, 0.6, 4.0),
		left_side: catmull(
			&[[-3.50, 0.05], polar(175.0, 4.55), polar(155.0, 4.60), polar(140.0, 4.55)],
			16,
		),
		right_side: catmull(
			&[[3.72, 0.40], polar(5.0, 4.55), polar(25.0, 4.62), polar(40.0, 4.55)],
			16,
		),
		twigs: vec![
			catmull(&[polar(155.0, 4.58), polar(150.0, 4.05), polar(142.0, 3.70)], 10),
			catmull(&[polar(130.0, 4.60), polar(128.0, 4.05), polar(122.0, 3.65)], 10),
			catmull(&[polar(108.0, 4.65), polar(102.0, 4.15)], 8),
			catmull(&[polar(90.0, 4.70), polar(88.0, 4.15), polar(82.0, 3.85)], 10),
			catmull(&[polar(72.0, 4.65), polar(78.0, 4.15)], 8),
			catmull(&[polar(50.0, 4.58), polar(52.0, 4.05), polar(58.0, 3.65)], 10),
			catmull(&[polar(28.0, 4.55), polar(32.0, 4.00), polar(38.0, 3.70)], 10),
			catmull(&[polar(165.0, 4.52), polar(168.0, 4.00)], 8),
		],
		root_l: catmull(
			&[
				[0.0, -0.72],
				[-0.95, -1.20],
				[-2.05, -1.55],
				[-2.75, -2.25],
				[-2.55, -3.35],
				[-1.45, -3.95],
				[-0.35, -3.55],
				[-0.15, -2.65],
				[-0.85, -2.15],
				[-0.35, -1.35],
				[0.0, -0.72],
			],
			18,
		),
		root_r: catmull(
			&[
				[0.0, -0.72],
				[0.95, -1.15],
				[2.10, -1.50],
				[2.80, -2.20],
				[2.55, -3.30],
				[1.40, -3.98],
				[0.30, -3.55],
				[0.15, -2.60],
				[0.90, -2.10],
				[0.35, -1.30],
				[0.0, -0.72],
			],
			18,
		),
		root_mid: catmull(
			&[
				[-0.45, -1.40],
				[0.35, -1.85],
				[0.75, -2.55],
				[0.15, -3.15],
				[-0.70, -3.45],
				[-1.05, -2.85],
				[-0.35, -2.35],
				[0.55, -2.75],
				[0.35, -3.55],
				[-0.25, -4.05],
				[-1.00, -3.75],
				[-0.55, -3.05],
				[0.20, -2.45],
				[0.10, -1.70],
				[-0.45, -1.40],
			],
			20,
		),
	}
}

fn leaves() -> Vec<Leaf> {
	let mut out = vec![
		Leaf {
			center: polar(150.0, 3.85),
			angle: rad(150.0) + 3.2,
			length: 0.40,
			width: 0.17,
			crown: false,
		},
		Leaf {
			center: polar(128.0, 3.80),
			angle: rad(128.0) + 3.0,
			length: 0.38,
			width: 0.16,
			crown: false,
		},
		Leaf {
			center: polar(102.0, 4.05),
			angle: rad(102.0) + 3.3,
			length: 0.36,
			width: 0.15,
			crown: false,
		},
		Leaf {
			center: polar(82.0, 3.90),
			angle: rad(82.0) + 2.8,
			length: 0.38,
			width: 0.16,
			crown: false,
		},
		Leaf {
			center: polar(52.0, 3.80),
			angle: rad(52.0) + 3.1,
			length: 0.38,
			width: 0.16,
			crown: false,
		},
		Leaf {
			center: polar(32.0, 3.85),
			angle: rad(32.0) + 2.9,
			length: 0.38,
			width: 0.16,
			crown: false,
		},
		Leaf {
			center: polar(158.0, 3.35),
			angle: rad(158.0) + 2.4,
			length: 0.32,
			width: 0.13,
			crown: false,
		},
		Leaf {
			center: polar(118.0, 3.45),
			angle: rad(118.0) + 2.7,
			length: 0.30,
			width: 0.13,
			crown: false,
		},
		Leaf {
			center: polar(68.0, 3.40),
			angle: rad(68.0) + 2.5,
			length: 0.32,
			width: 0.13,
			crown: false,
		},
		Leaf {
			center: polar(42.0, 3.30),
			angle: rad(42.0) + 2.6,
			length: 0.30,
			width: 0.12,
			crown: false,
		},
		Leaf { center: [-2.55, 0.15], angle: -2.0, length: 0.40, width: 0.17, crown: false },
		Leaf { center: [-1.85, 0.85], angle: -0.7, length: 0.34, width: 0.14, crown: false },
		Leaf { center: [-2.95, 1.55], angle: -1.3, length: 0.32, width: 0.13, crown: false },
		Leaf { center: [2.15, 0.25], angle: 0.5, length: 0.38, width: 0.16, crown: false },
		Leaf { center: [3.15, 0.10], angle: -0.2, length: 0.38, width: 0.16, crown: false },
		Leaf { center: [2.85, 1.65], angle: 0.9, length: 0.32, width: 0.13, crown: false },
		Leaf { center: [-0.55, 3.55], angle: 3.6, length: 0.32, width: 0.14, crown: false },
		Leaf { center: [0.20, 3.70], angle: 0.4, length: 0.30, width: 0.13, crown: false },
	];
	for deg in [165.0, 140.0, 115.0, 95.0, 75.0, 55.0, 35.0, 15.0] {
		out.push(Leaf {
			center: polar(deg, 4.82),
			angle: rad(deg),
			length: 0.58,
			width: 0.24,
			crown: true,
		});
	}
	out
}

fn gap_root_mid(pts: &[[f64; 2]]) -> Vec<(Vec<[f64; 2]>, f64, f64)> {
	let (pre, rest) = gap_split(pts, 0.22, 0.30);
	let mut out = Vec::new();
	if pre.len() > 2 {
		out.push((pre, 0.20, 0.18));
	}
	if rest.len() > 2 {
		let (mid, post) = gap_split(&rest, 0.38, 0.30);
		if mid.len() > 2 {
			out.push((mid, 0.18, 0.18));
		}
		if post.len() > 2 {
			out.push((post, 0.18, 0.16));
		}
	}
	out
}

#[derive(Default)]
struct GraphBuilder {
	nodes: Vec<[f64; 2]>,
	edges: Vec<[u8; 2]>,
	paths: Vec<Vec<[f64; 2]>>,
}

impl GraphBuilder {
	fn add(&mut self, p: [f64; 2]) -> u8 {
		const EPS: f64 = 0.08;
		for (i, q) in self.nodes.iter().enumerate() {
			if dist(*q, p) < EPS {
				return i as u8;
			}
		}
		self.nodes.push(p);
		(self.nodes.len() - 1) as u8
	}

	fn nearest(&self, p: [f64; 2]) -> u8 {
		let mut best = 0u8;
		let mut best_d = f64::MAX;
		for (i, q) in self.nodes.iter().enumerate() {
			let d = dist(*q, p);
			if d < best_d {
				best_d = d;
				best = i as u8;
			}
		}
		best
	}

	fn add_edge(&mut self, a: u8, b: u8, path: Vec<[f64; 2]>) {
		if a == b {
			return;
		}
		if self.edges.iter().any(|e| (e[0] == a && e[1] == b) || (e[0] == b && e[1] == a)) {
			return;
		}
		let path = if path.len() >= 2 {
			path
		} else {
			vec![self.nodes[a as usize], self.nodes[b as usize]]
		};
		self.edges.push([a, b]);
		self.paths.push(path);
	}

	fn chain(&mut self, strand: &[[f64; 2]], ts: &[f64]) -> Vec<u8> {
		let mut ids = Vec::with_capacity(ts.len());
		let mut prev: Option<(u8, f64)> = None;
		for &t in ts {
			let p = sample_poly(strand, t).0;
			let id = self.add(p);
			if let Some((pid, pt)) = prev {
				self.add_edge(pid, id, slice_poly(strand, pt, t));
			}
			prev = Some((id, t));
			ids.push(id);
		}
		ids
	}

	fn link(&mut self, a: u8, b: u8, strand: &[[f64; 2]], ta: f64, tb: f64) {
		if a == b {
			return;
		}
		self.add_edge(a, b, slice_poly(strand, ta, tb));
	}

	fn pad_odd_crown_stems(&mut self, crowns: &[u8], spawns: &[u8]) {
		use std::collections::VecDeque;
		let n = self.nodes.len();
		let mut dist = vec![None; n];
		let mut q = VecDeque::new();
		for &s in spawns {
			if (s as usize) < n {
				dist[s as usize] = Some(0u32);
				q.push_back(s);
			}
		}
		let mut nbr = vec![Vec::new(); n];
		for e in &self.edges {
			nbr[e[0] as usize].push(e[1]);
			nbr[e[1] as usize].push(e[0]);
		}
		while let Some(v) = q.pop_front() {
			let d = dist[v as usize].unwrap_or(0);
			for &m in &nbr[v as usize] {
				if dist[m as usize].is_none() {
					dist[m as usize] = Some(d + 1);
					q.push_back(m);
				}
			}
		}
		let mut to_split: Vec<(u8, u8)> = Vec::new();
		for &c in crowns {
			let Some(d) = dist.get(c as usize).copied().flatten() else {
				continue;
			};
			if d % 2 == 1 {
				if let Some(&nb) = nbr[c as usize].first() {
					to_split.push((c, nb));
				}
			}
		}
		for (a, b) in to_split {
			self.split_edge(a, b);
		}
	}

	fn split_edge(&mut self, a: u8, b: u8) {
		let idx = self
			.edges
			.iter()
			.position(|e| (e[0] == a && e[1] == b) || (e[0] == b && e[1] == a));
		let Some(idx) = idx else {
			return;
		};
		let path = self.paths[idx].clone();
		let mid_pt = if path.len() >= 2 {
			sample_poly(&path, 0.5).0
		} else {
			[
				(self.nodes[a as usize][0] + self.nodes[b as usize][0]) * 0.5,
				(self.nodes[a as usize][1] + self.nodes[b as usize][1]) * 0.5,
			]
		};
		self.nodes.push(mid_pt);
		let m = (self.nodes.len() - 1) as u8;
		self.edges.remove(idx);
		self.paths.remove(idx);
		let (p1, p2) = if path.len() >= 2 {
			(slice_poly(&path, 0.0, 0.5), slice_poly(&path, 0.5, 1.0))
		} else {
			(vec![self.nodes[a as usize], mid_pt], vec![mid_pt, self.nodes[b as usize]])
		};
		self.add_edge(a, m, p1);
		self.add_edge(m, b, p2);
	}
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

fn arc_wavy(
	d0: f64,
	d1: f64,
	r0: f64,
	amp: f64,
	n: usize,
	phase: f64,
	waves: f64,
) -> Vec<[f64; 2]> {
	(0..n)
		.map(|i| {
			let t = i as f64 / (n - 1) as f64;
			let d = d0 + (d1 - d0) * t;
			let r = r0 + amp * (phase + waves * PI * t).sin();
			polar(d, r)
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

fn poly_len(pts: &[[f64; 2]]) -> f64 {
	pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
	let dx = a[0] - b[0];
	let dy = a[1] - b[1];
	(dx * dx + dy * dy).sqrt()
}

pub fn sample_poly(pts: &[[f64; 2]], t: f64) -> ([f64; 2], (f64, f64)) {
	let t = t.clamp(0.0, 1.0);
	if pts.len() < 2 {
		return (pts.first().copied().unwrap_or([0.0, 0.0]), (0.0, 1.0));
	}
	let total = poly_len(pts);
	if total < 1e-9 {
		return (pts[0], poly_normal(pts, 0));
	}
	let want = t * total;
	let mut acc = 0.0;
	for i in 0..pts.len() - 1 {
		let d = dist(pts[i], pts[i + 1]);
		if acc + d >= want || i + 1 == pts.len() - 1 {
			let u = if d < 1e-9 { 0.0 } else { ((want - acc) / d).clamp(0.0, 1.0) };
			let p = [
				pts[i][0] + (pts[i + 1][0] - pts[i][0]) * u,
				pts[i][1] + (pts[i + 1][1] - pts[i][1]) * u,
			];
			return (p, poly_normal(pts, i));
		}
		acc += d;
	}
	(*pts.last().unwrap_or(&pts[0]), poly_normal(pts, pts.len() - 1))
}

fn slice_poly(pts: &[[f64; 2]], t0: f64, t1: f64) -> Vec<[f64; 2]> {
	let (a, b, rev) = if t0 <= t1 { (t0, t1, false) } else { (t1, t0, true) };
	let n = 12usize;
	let mut out = Vec::with_capacity(n);
	for i in 0..n {
		let t = a + (b - a) * i as f64 / (n - 1) as f64;
		out.push(sample_poly(pts, t).0);
	}
	if rev {
		out.reverse();
	}
	out
}

fn poly_normal(pts: &[[f64; 2]], i: usize) -> (f64, f64) {
	let prev = if i == 0 { pts[0] } else { pts[i - 1] };
	let next = if i + 1 >= pts.len() { pts[i] } else { pts[i + 1] };
	let dx = next[0] - prev[0];
	let dy = next[1] - prev[1];
	let len = (dx * dx + dy * dy).sqrt().max(1e-9);
	(-dy / len, dx / len)
}

fn gap_split(pts: &[[f64; 2]], at_t: f64, gap: f64) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
	let total = poly_len(pts);
	if total < 1e-6 {
		return (pts.to_vec(), Vec::new());
	}
	let a = (at_t * total - gap * 0.5).max(0.0);
	let b = (at_t * total + gap * 0.5).min(total);
	let mut pre = Vec::new();
	let mut post = Vec::new();
	let mut acc = 0.0;
	for i in 0..pts.len() - 1 {
		let d = dist(pts[i], pts[i + 1]);
		let t0 = acc;
		let t1 = acc + d;
		if t1 <= a {
			if pre.is_empty() {
				pre.push(pts[i]);
			}
			pre.push(pts[i + 1]);
		} else if t0 >= b {
			if post.is_empty() {
				post.push(pts[i]);
			}
			post.push(pts[i + 1]);
		} else {
			if t0 < a && t1 > a && d > 1e-9 {
				let u = (a - t0) / d;
				if pre.is_empty() {
					pre.push(pts[i]);
				}
				pre.push([
					pts[i][0] + (pts[i + 1][0] - pts[i][0]) * u,
					pts[i][1] + (pts[i + 1][1] - pts[i][1]) * u,
				]);
			}
			if t0 < b && t1 > b && d > 1e-9 {
				let u = (b - t0) / d;
				post.push([
					pts[i][0] + (pts[i + 1][0] - pts[i][0]) * u,
					pts[i][1] + (pts[i + 1][1] - pts[i][1]) * u,
				]);
			}
		}
		acc = t1;
	}
	if let Some(&last) = pts.last() {
		if let Some(&p) = post.last() {
			if dist(p, last) > 1e-9 {
				post.push(last);
			}
		}
	}
	(pre, post)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::board::Board;

	#[test]
	fn grove_graph_is_a_playable_tree_of_life() {
		let g = graph();
		assert!((40..=80).contains(&g.nodes.len()), "nodes={}", g.nodes.len());
		assert!(g.edges.len() >= 40, "edges={}", g.edges.len());
		assert_eq!(g.crowns.len(), 8);
		assert_eq!(g.spawns.len(), 6);
		assert_eq!(g.paths.len(), g.edges.len());
		for slot in &g.crowns {
			assert!(g.nodes[slot.node as usize][1] > 0.8, "crown must sit on the upper rim");
		}
		for &s in &g.spawns {
			assert!(g.nodes[s as usize][1] < 0.0, "spawns live in the roots");
		}
		use crate::board::{BoardSpec, GeometrySpec, SpawnSpec};
		let spec = BoardSpec {
			name: "Grove Ascent".into(),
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
		assert!(board.neighbors(g.spawns[0]).len() >= 1);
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
		assert!(reached >= 30, "spawn component too small: {reached}");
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
