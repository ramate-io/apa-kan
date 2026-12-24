//! Data-driven geometric board graphs.
//!
//! The default board is an 8-petal rosette: eight equal circles that all pass
//! through the origin, with centers equally spaced on a circle of the same
//! radius. Nodes are the origin plus every pairwise intersection (deduped with
//! a tolerance). Edges are the circular arcs between consecutive nodes along
//! each generating circle.

use std::f64::consts::PI;
use std::sync::OnceLock;

use serde::Deserialize;

pub type NodeId = u8;

/// Bitset for up to 256 node or edge indices. MOVE pathfinding uses this
/// instead of a `u32`/`u64` mask so graph boards can exceed 32 nodes / 64 edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VisitSet {
	words: [u64; 4],
}

impl VisitSet {
	pub const EMPTY: Self = Self { words: [0; 4] };
	pub const CAP: usize = 256;

	pub fn bit(i: usize) -> Self {
		let mut s = Self::EMPTY;
		s.insert(i);
		s
	}

	pub fn insert(&mut self, i: usize) {
		debug_assert!(i < Self::CAP);
		if i < Self::CAP {
			self.words[i / 64] |= 1u64 << (i % 64);
		}
	}

	pub fn contains(self, i: usize) -> bool {
		i < Self::CAP && (self.words[i / 64] & (1u64 << (i % 64))) != 0
	}

	pub fn intersects(self, other: Self) -> bool {
		self.words.iter().zip(other.words.iter()).any(|(a, b)| a & b != 0)
	}

	pub fn iter(self) -> impl Iterator<Item = usize> {
		(0..Self::CAP).filter(move |i| self.contains(*i))
	}
}

impl std::ops::BitOr for VisitSet {
	type Output = Self;
	fn bitor(self, rhs: Self) -> Self {
		Self {
			words: [
				self.words[0] | rhs.words[0],
				self.words[1] | rhs.words[1],
				self.words[2] | rhs.words[2],
				self.words[3] | rhs.words[3],
			],
		}
	}
}

impl std::ops::BitAnd for VisitSet {
	type Output = Self;
	fn bitand(self, rhs: Self) -> Self {
		Self {
			words: [
				self.words[0] & rhs.words[0],
				self.words[1] & rhs.words[1],
				self.words[2] & rhs.words[2],
				self.words[3] & rhs.words[3],
			],
		}
	}
}

impl std::ops::BitOrAssign for VisitSet {
	fn bitor_assign(&mut self, rhs: Self) {
		*self = *self | rhs;
	}
}

/// The default board file, embedded so every build plays the same board.
pub const DEFAULT_BOARD_TOML: &str = include_str!("../boards/rosette-8.toml");

/// A board description: geometry plus spawn zones. Parse one with
/// [`BoardSpec::from_toml_str`] and build it with [`Board::from_spec`].
/// See `boards/rosette-8.toml` for the annotated default.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardSpec {
	pub name: String,
	pub geometry: GeometrySpec,
	pub spawns: SpawnSpec,
	/// Optional geometric center (heart of a tree board, origin of a rosette).
	/// Graph boards default to node 0 when unset.
	#[serde(default)]
	pub center: Option<NodeId>,
	/// Optional single crown node (legacy). Prefer [`Self::crowns`].
	#[serde(default)]
	pub crown: Option<NodeId>,
	/// Crown ring: leaf slots around the canopy. Empty means "use `crown`"
	/// or, if that is also unset, no dedicated crown nodes.
	#[serde(default)]
	pub crowns: Vec<NodeId>,
	/// Decorative canopy-rim nodes (the gold circle), distinct from crowns.
	#[serde(default)]
	pub rim: Vec<NodeId>,
}

/// How the node graph is generated.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GeometrySpec {
	/// `circles` equal circles through the origin, centers on a circle of
	/// the same `radius`, the first at `offset_deg`.
	Rosette { circles: u8, radius: f64, offset_deg: f64 },
	/// Arbitrary generating circles.
	Circles {
		circles: Vec<CircleEntry>,
		#[serde(default = "default_tolerance")]
		tolerance: f64,
	},
	/// Explicit node coordinates and undirected edges. Node ids are indices
	/// into `nodes` (not angle-sorted). Used by puzzle boards.
	Graph {
		nodes: Vec<[f64; 2]>,
		#[serde(default)]
		edges: Vec<[u8; 2]>,
		/// Optional polylines along each edge (same length as `edges`).
		/// Empty means straight chords. Used so playable edges follow
		/// illustrated branch/root strands.
		#[serde(default)]
		paths: Vec<Vec<[f64; 2]>>,
	},
}

fn default_tolerance() -> f64 {
	1e-8
}

/// One `[[geometry.circles]]` entry.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CircleEntry {
	pub center: [f64; 2],
	pub radius: f64,
}

/// Spawn zones, as node ids in the board's canonical order.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnSpec {
	/// Every spawn node: ADD targets when team spawn is off.
	pub open: Vec<NodeId>,
	/// P1's team spawn zone: its only ADD targets under team spawn.
	#[serde(default)]
	pub p1: Vec<NodeId>,
	/// P2's team spawn zone.
	#[serde(default)]
	pub p2: Vec<NodeId>,
}

impl BoardSpec {
	pub fn from_toml_str(text: &str) -> Result<Self, String> {
		toml::from_str(text).map_err(|e| format!("board spec: {e}"))
	}

	pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
		let text = std::fs::read_to_string(path)
			.map_err(|e| format!("board spec {}: {e}", path.display()))?;
		Self::from_toml_str(&text)
	}

	/// The embedded default (`boards/rosette-8.toml`).
	pub fn default_rosette() -> &'static BoardSpec {
		static SPEC: OnceLock<BoardSpec> = OnceLock::new();
		SPEC.get_or_init(|| {
			#[allow(clippy::expect_used)]
			BoardSpec::from_toml_str(DEFAULT_BOARD_TOML).expect("embedded default board parses")
		})
	}
}

/// One generating circle of a board.
#[derive(Clone, Debug)]
pub struct CircleSpec {
	pub center: [f64; 2],
	pub radius: f64,
}

/// A directed CCW arc along one generating circle, from `from` to `to`.
#[derive(Clone, Debug)]
pub struct ArcEdge {
	pub circle: u8,
	pub from: NodeId,
	pub to: NodeId,
	pub center: [f64; 2],
	pub radius: f64,
	pub angle_from: f64,
	pub angle_to: f64,
	/// When `len >= 2`, [`Self::sample`] follows this polyline (graph boards
	/// that sit on illustrated strands). Empty falls back to the circle /
	/// straight-segment encoding.
	pub path: Vec<[f64; 2]>,
}

impl ArcEdge {
	/// Sample the arc, travelling CCW from `from` to `to`.
	///
	/// Graph boards store a straight segment with `radius <= 0`: `center` is
	/// the midpoint and `angle_from` is the heading from `from` to `to`.
	pub fn sample(&self, n: usize) -> Vec<[f64; 2]> {
		let n = n.max(2);
		if self.path.len() >= 2 {
			return resample_path(&self.path, n);
		}
		if self.radius <= 0.0 {
			let half = self.radius.abs();
			let (c, s) = (self.angle_from.cos(), self.angle_from.sin());
			let from = [self.center[0] - c * half, self.center[1] - s * half];
			let to = [self.center[0] + c * half, self.center[1] + s * half];
			return (0..n)
				.map(|i| {
					let t = i as f64 / (n - 1) as f64;
					[from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]
				})
				.collect();
		}
		let mut sweep = self.angle_to - self.angle_from;
		if sweep <= 0.0 {
			sweep += 2.0 * PI;
		}
		(0..n)
			.map(|i| {
				let t = i as f64 / (n - 1) as f64;
				let a = self.angle_from + sweep * t;
				[self.center[0] + self.radius * a.cos(), self.center[1] + self.radius * a.sin()]
			})
			.collect()
	}
}

fn resample_path(path: &[[f64; 2]], n: usize) -> Vec<[f64; 2]> {
	let n = n.max(2);
	if path.len() < 2 {
		return path.to_vec();
	}
	let mut lens = Vec::with_capacity(path.len());
	lens.push(0.0);
	for w in path.windows(2) {
		let dx = w[1][0] - w[0][0];
		let dy = w[1][1] - w[0][1];
		lens.push(lens[lens.len() - 1] + (dx * dx + dy * dy).sqrt());
	}
	let total = *lens.last().unwrap_or(&0.0);
	if total < 1e-12 {
		return vec![path[0]; n];
	}
	(0..n)
		.map(|i| {
			let want = total * i as f64 / (n - 1) as f64;
			let mut k = 0;
			while k + 1 < lens.len() && lens[k + 1] < want {
				k += 1;
			}
			if k + 1 >= path.len() {
				return path[path.len() - 1];
			}
			let span = (lens[k + 1] - lens[k]).max(1e-12);
			let u = ((want - lens[k]) / span).clamp(0.0, 1.0);
			[
				path[k][0] + (path[k + 1][0] - path[k][0]) * u,
				path[k][1] + (path[k + 1][1] - path[k][1]) * u,
			]
		})
		.collect()
}

/// A concrete board: nodes, positions, unique adjacency, circle-arc edges, and
/// spawn nodes. Other shapes can be built with [`Board::from_circles`].
#[derive(Clone, Debug)]
pub struct Board {
	name: String,
	positions: Vec<[f64; 2]>,
	neighbors: Vec<Vec<NodeId>>,
	incident_arcs: Vec<Vec<usize>>,
	arcs: Vec<ArcEdge>,
	circles: Vec<CircleSpec>,
	circle_cycles: Vec<Vec<NodeId>>,
	/// Open spawns: ADD targets when team spawn is off.
	spawns: Vec<NodeId>,
	/// Per-team spawn zones (`[P1, P2]`): ADD targets under team spawn.
	team_spawns: [Vec<NodeId>; 2],
	center: NodeId,
	crowns: Vec<NodeId>,
	rim: Vec<NodeId>,
	construction_radius: f64,
}

impl Board {
	/// Eight equal circles through the origin, centers at radius `radius` and
	/// angles `offset + k * 45°`. The default offset places an outer petal tip
	/// on the +Y axis so the layout matches the reference drawing.
	///
	/// Built from the embedded `boards/rosette-8.toml` ([`DEFAULT_BOARD_TOML`]).
	pub fn rosette_8() -> Self {
		static BOARD: OnceLock<Board> = OnceLock::new();
		BOARD
			.get_or_init(|| {
				#[allow(clippy::expect_used)]
				Board::from_spec(BoardSpec::default_rosette()).expect("default board is valid")
			})
			.clone()
	}

	/// Rosette geometry only; spawns come from the ring heuristic and team
	/// zones are empty. Prefer [`Board::from_spec`].
	pub fn rosette_8_with(radius: f64, offset: f64) -> Self {
		Self::rosette_n("rosette-8", 8, radius, offset)
	}

	fn rosette_n(name: &str, n: u8, radius: f64, offset: f64) -> Self {
		assert!(radius > 0.0, "rosette radius must be positive");
		let n = n.max(2);
		let mut circles = Vec::with_capacity(n as usize);
		for k in 0..n {
			let theta = offset + (k as f64) * (2.0 * PI / f64::from(n));
			circles
				.push(CircleSpec { center: [radius * theta.cos(), radius * theta.sin()], radius });
		}
		let standard = n == 8 && radius == 1.0 && offset == 67.5_f64.to_radians();
		Self::build_circles(name, &circles, radius * 1e-8_f64.max(1e-12), standard)
	}

	/// Build a board from a [`BoardSpec`], validating the spawn zones.
	pub fn from_spec(spec: &BoardSpec) -> Result<Self, String> {
		let board = match &spec.geometry {
			GeometrySpec::Rosette { circles, radius, offset_deg } => {
				if *radius <= 0.0 {
					return Err("board spec: rosette radius must be positive".into());
				}
				if *circles < 2 {
					return Err("board spec: rosette needs at least 2 circles".into());
				}
				Self::rosette_n(&spec.name, *circles, *radius, offset_deg.to_radians())
			}
			GeometrySpec::Circles { circles, tolerance } => {
				if circles.is_empty() {
					return Err("board spec: geometry.circles is empty".into());
				}
				let circles: Vec<CircleSpec> = circles
					.iter()
					.map(|c| CircleSpec { center: c.center, radius: c.radius })
					.collect();
				Self::from_circles(&spec.name, &circles, *tolerance)
			}
			GeometrySpec::Graph { nodes, edges, paths } => {
				let center = spec.center.or(spec.crown).unwrap_or(0);
				if paths.is_empty() {
					Self::from_graph(&spec.name, nodes, edges, center)?
				} else {
					Self::from_graph_with_paths(&spec.name, nodes, edges, paths, center)?
				}
			}
		};
		let n = board.node_count();
		let check = |label: &str, ids: &[NodeId]| -> Result<(), String> {
			for (i, &id) in ids.iter().enumerate() {
				if usize::from(id) >= n {
					return Err(format!(
						"board spec: spawns.{label} node {id} out of range (board has {n} nodes)"
					));
				}
				if ids[..i].contains(&id) {
					return Err(format!("board spec: spawns.{label} lists node {id} twice"));
				}
			}
			Ok(())
		};
		check("open", &spec.spawns.open)?;
		check("p1", &spec.spawns.p1)?;
		check("p2", &spec.spawns.p2)?;
		if let Some(id) = spec.spawns.p1.iter().find(|id| spec.spawns.p2.contains(id)) {
			return Err(format!("board spec: node {id} is in both spawns.p1 and spawns.p2"));
		}
		let board = board
			.with_spawns(spec.spawns.open.clone())
			.with_team_spawns([spec.spawns.p1.clone(), spec.spawns.p2.clone()]);
		let center = spec.center.or(spec.crown);
		let board = match center {
			Some(id) => board.with_center(id)?,
			None => board,
		};
		let crowns = if spec.crowns.is_empty() {
			spec.crown.into_iter().collect()
		} else {
			spec.crowns.clone()
		};
		board.with_crowns(crowns)?.with_rim(spec.rim.clone())
	}

	/// Explicit node list. Node ids are indices into `positions`. `center` is
	/// stored as [`Self::center`]. Caps at [`VisitSet::CAP`] nodes and edges
	/// (MOVE path bitset).
	pub fn from_graph(
		name: &str,
		positions: &[[f64; 2]],
		edges: &[[u8; 2]],
		center: NodeId,
	) -> Result<Self, String> {
		let n = positions.len();
		if n == 0 {
			return Err("board spec: graph has no nodes".into());
		}
		if n > VisitSet::CAP {
			return Err(format!(
				"board spec: graph has {n} nodes; MOVE paths allow at most {}",
				VisitSet::CAP
			));
		}
		if edges.len() > VisitSet::CAP {
			return Err(format!(
				"board spec: graph has {} edges; MOVE paths allow at most {}",
				edges.len(),
				VisitSet::CAP
			));
		}
		if usize::from(center) >= n {
			return Err(format!("board spec: center node {center} out of range ({n} nodes)"));
		}
		let mut neighbors = vec![Vec::new(); n];
		let mut arcs = Vec::new();
		let mut incident_arcs = vec![Vec::new(); n];
		for (ei, pair) in edges.iter().enumerate() {
			let a = pair[0];
			let b = pair[1];
			if usize::from(a) >= n || usize::from(b) >= n {
				return Err(format!("board spec: edge [{a}, {b}] out of range ({n} nodes)"));
			}
			if a == b {
				return Err(format!("board spec: edge [{a}, {b}] is a self-loop"));
			}
			if !neighbors[a as usize].contains(&b) {
				neighbors[a as usize].push(b);
			}
			if !neighbors[b as usize].contains(&a) {
				neighbors[b as usize].push(a);
			}
			let pa = positions[a as usize];
			let pb = positions[b as usize];
			let mid = [(pa[0] + pb[0]) * 0.5, (pa[1] + pb[1]) * 0.5];
			let dx = pb[0] - pa[0];
			let dy = pb[1] - pa[1];
			let len = (dx * dx + dy * dy).sqrt();
			let heading = dy.atan2(dx);
			arcs.push(ArcEdge {
				circle: 0,
				from: a,
				to: b,
				center: mid,
				radius: -len * 0.5,
				angle_from: heading,
				angle_to: heading,
				path: Vec::new(),
			});
			incident_arcs[a as usize].push(ei);
			incident_arcs[b as usize].push(ei);
		}
		let construction_radius = positions
			.iter()
			.map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt())
			.fold(1.0, f64::max)
			.max(1.0);
		Ok(Self {
			name: name.to_string(),
			positions: positions.to_vec(),
			neighbors,
			incident_arcs,
			arcs,
			circles: Vec::new(),
			circle_cycles: Vec::new(),
			spawns: Vec::new(),
			team_spawns: [Vec::new(), Vec::new()],
			center,
			crowns: Vec::new(),
			rim: Vec::new(),
			construction_radius,
		})
	}

	/// Like [`Self::from_graph`], but each edge may carry a polyline so MOVE
	/// highlights and painting follow a branch instead of a chord.
	pub fn from_graph_with_paths(
		name: &str,
		positions: &[[f64; 2]],
		edges: &[[u8; 2]],
		paths: &[Vec<[f64; 2]>],
		center: NodeId,
	) -> Result<Self, String> {
		if !paths.is_empty() && paths.len() != edges.len() {
			return Err(format!(
				"board spec: graph has {} edges but {} paths",
				edges.len(),
				paths.len()
			));
		}
		let mut board = Self::from_graph(name, positions, edges, center)?;
		if paths.is_empty() {
			return Ok(board);
		}
		for (arc, path) in board.arcs.iter_mut().zip(paths.iter()) {
			if path.len() >= 2 {
				arc.path = path.clone();
			}
		}
		Ok(board)
	}

	pub fn from_toml_str(text: &str) -> Result<Self, String> {
		Self::from_spec(&BoardSpec::from_toml_str(text)?)
	}

	pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
		Self::from_spec(&BoardSpec::from_file(path)?)
	}

	/// Build a board from generating circles. Nodes are all pairwise
	/// intersections, deduped within `tolerance`. Spawn nodes are the unique
	/// ring of 8 nodes at the middle positive radius (the yellow ring on the
	/// 8-petal rosette). Other geometries may set spawns after construction
	/// via [`Board::with_spawns`].
	pub fn from_circles(name: &str, circles: &[CircleSpec], tolerance: f64) -> Self {
		Self::build_circles(name, circles, tolerance, false)
	}

	fn build_circles(name: &str, circles: &[CircleSpec], tolerance: f64, standard: bool) -> Self {
		let tolerance = tolerance.max(1e-12);
		let mut positions: Vec<[f64; 2]> = Vec::new();
		push_dedup(&mut positions, [0.0, 0.0], tolerance);

		for i in 0..circles.len() {
			for j in (i + 1)..circles.len() {
				for p in circle_circle_intersections(&circles[i], &circles[j], tolerance) {
					push_dedup(&mut positions, p, tolerance);
				}
			}
		}

		// Center first. The standard board has fixed node IDs. Custom circle
		// boards keep their existing sort by angle and then by radius.
		let center_idx = nearest(&positions, [0.0, 0.0]);
		positions.swap(0, center_idx);
		let rest = &mut positions[1..];
		if standard {
			rest.sort_by_key(|&p| rosette_id(p));
		} else {
			rest.sort_by(|a, b| {
				let aa = atan2_pos(*a);
				let ba = atan2_pos(*b);
				match aa.partial_cmp(&ba).unwrap_or(std::cmp::Ordering::Equal) {
					std::cmp::Ordering::Equal => {
						norm(*a).partial_cmp(&norm(*b)).unwrap_or(std::cmp::Ordering::Equal)
					}
					o => o,
				}
			});
		}

		let n = positions.len();
		let mut circle_cycles = Vec::with_capacity(circles.len());
		let mut arcs = Vec::new();
		for (ci, circle) in circles.iter().enumerate() {
			let mut on: Vec<NodeId> = (0..n)
				.filter(|&i| {
					(dist(positions[i], circle.center) - circle.radius).abs() <= tolerance * 8.0
				})
				.map(|i| i as NodeId)
				.collect();
			on.sort_by(|&a, &b| {
				let aa = atan2_about(positions[a as usize], circle.center);
				let ba = atan2_about(positions[b as usize], circle.center);
				aa.partial_cmp(&ba).unwrap_or(std::cmp::Ordering::Equal)
			});
			if on.len() >= 2 {
				for k in 0..on.len() {
					let from = on[k];
					let to = on[(k + 1) % on.len()];
					let angle_from = atan2_about(positions[from as usize], circle.center);
					let mut angle_to = atan2_about(positions[to as usize], circle.center);
					if angle_to <= angle_from {
						angle_to += 2.0 * PI;
					}
					arcs.push(ArcEdge {
						circle: ci as u8,
						from,
						to,
						center: circle.center,
						radius: circle.radius,
						angle_from,
						angle_to,
						path: Vec::new(),
					});
				}
			}
			circle_cycles.push(on);
		}

		let mut neighbors = vec![Vec::new(); n];
		let mut incident_arcs = vec![Vec::new(); n];
		for (ai, arc) in arcs.iter().enumerate() {
			incident_arcs[arc.from as usize].push(ai);
			incident_arcs[arc.to as usize].push(ai);
			if !neighbors[arc.from as usize].contains(&arc.to) {
				neighbors[arc.from as usize].push(arc.to);
			}
			if !neighbors[arc.to as usize].contains(&arc.from) {
				neighbors[arc.to as usize].push(arc.from);
			}
		}

		let construction_radius = circles.first().map(|c| c.radius).unwrap_or(1.0);
		let spawns = identify_spawn_ring(&positions, construction_radius, tolerance);

		Self {
			name: name.to_string(),
			positions,
			neighbors,
			incident_arcs,
			arcs,
			circles: circles.to_vec(),
			circle_cycles,
			spawns,
			team_spawns: [Vec::new(), Vec::new()],
			center: 0,
			crowns: Vec::new(),
			rim: Vec::new(),
			construction_radius,
		}
	}

	pub fn with_spawns(mut self, spawns: Vec<NodeId>) -> Self {
		self.spawns = spawns;
		self
	}

	pub fn with_team_spawns(mut self, teams: [Vec<NodeId>; 2]) -> Self {
		self.team_spawns = teams;
		self
	}

	pub fn with_center(mut self, center: NodeId) -> Result<Self, String> {
		if usize::from(center) >= self.node_count() {
			return Err(format!(
				"board spec: center node {center} out of range (board has {} nodes)",
				self.node_count()
			));
		}
		self.center = center;
		Ok(self)
	}

	pub fn with_crowns(mut self, crowns: Vec<NodeId>) -> Result<Self, String> {
		let n = self.node_count();
		let mut seen = vec![false; n];
		for &id in &crowns {
			if usize::from(id) >= n {
				return Err(format!("board spec: crown node {id} out of range ({n} nodes)"));
			}
			if seen[id as usize] {
				return Err(format!("board spec: crown node {id} listed twice"));
			}
			seen[id as usize] = true;
		}
		self.crowns = crowns;
		Ok(self)
	}

	pub fn with_rim(mut self, rim: Vec<NodeId>) -> Result<Self, String> {
		let n = self.node_count();
		let mut seen = vec![false; n];
		for &id in &rim {
			if usize::from(id) >= n {
				return Err(format!("board spec: rim node {id} out of range ({n} nodes)"));
			}
			if seen[id as usize] {
				return Err(format!("board spec: rim node {id} listed twice"));
			}
			seen[id as usize] = true;
		}
		self.rim = rim;
		Ok(self)
	}

	/// Inclusive axis-aligned bounds of every node, in board units.
	pub fn aabb(&self) -> ([f64; 2], [f64; 2]) {
		let mut min = [f64::MAX, f64::MAX];
		let mut max = [f64::MIN, f64::MIN];
		for p in &self.positions {
			min[0] = min[0].min(p[0]);
			min[1] = min[1].min(p[1]);
			max[0] = max[0].max(p[0]);
			max[1] = max[1].max(p[1]);
		}
		if self.positions.is_empty() {
			([0.0, 0.0], [0.0, 0.0])
		} else {
			(min, max)
		}
	}

	/// Team spawn zone for player index `team` (0 = P1, 1 = P2), from the
	/// board spec's `spawns.p1` / `spawns.p2`. On the default rosette these
	/// are the diamonds P1 = {5, 6, 7, 8} (top), P2 = {17, 18, 19, 20}.
	pub fn team_spawns(&self, team: usize) -> &[NodeId] {
		&self.team_spawns[team.min(1)]
	}

	/// Team (0 = P1, 1 = P2) whose spawn zone contains `id`, if any.
	pub fn team_spawn_owner(&self, id: NodeId) -> Option<usize> {
		(0..2).find(|&t| self.team_spawns[t].contains(&id))
	}

	/// Authoring helper: on a rosette-like board, the two opposite diamonds
	/// (inner node with max / min y, its open-spawn neighbors, and the
	/// non-inner node adjacent to both). Not used by the rules; board files
	/// list team zones explicitly.
	pub fn suggest_team_diamonds(&self) -> [Vec<NodeId>; 2] {
		team_diamonds(&self.positions, &self.neighbors, &self.spawns)
	}

	/// One line per node: id, position, radius, neighbors, spawn role.
	/// For authoring board files (`apa-kan-bench --print-board`).
	pub fn describe(&self) -> String {
		let mut out = format!("board {} ({} nodes)\n", self.name, self.node_count());
		for id in 0..self.node_count() as NodeId {
			let p = self.position(id);
			let mut role = Vec::new();
			if id == self.center {
				role.push("center".to_string());
			}
			if self.is_crown(id) {
				role.push("crown".to_string());
			}
			if self.is_rim(id) {
				role.push("rim".to_string());
			}
			if self.is_spawn(id) {
				role.push("open-spawn".to_string());
			}
			if let Some(t) = self.team_spawn_owner(id) {
				role.push(format!("p{}-spawn", t + 1));
			}
			out.push_str(&format!(
				"{id:>3}  x={:>7.3} y={:>7.3} r={:.3}  nbrs={:?}  {}\n",
				p[0],
				p[1],
				self.radius_of(id),
				self.neighbors(id),
				role.join(",")
			));
		}
		out
	}

	pub fn name(&self) -> &str {
		&self.name
	}

	pub fn node_count(&self) -> usize {
		self.positions.len()
	}

	pub fn center(&self) -> NodeId {
		self.center
	}

	pub fn crowns(&self) -> &[NodeId] {
		&self.crowns
	}

	pub fn is_crown(&self, id: NodeId) -> bool {
		self.crowns.contains(&id)
	}

	pub fn rim(&self) -> &[NodeId] {
		&self.rim
	}

	pub fn is_rim(&self, id: NodeId) -> bool {
		self.rim.contains(&id)
	}

	/// Unique neighbors of the center — the inner-ring attachments of the
	/// eight petals. Majority-of-petals reads this set (5 of 8 on the default
	/// rosette).
	pub fn inner_ring(&self) -> &[NodeId] {
		self.neighbors(self.center)
	}

	pub fn construction_radius(&self) -> f64 {
		self.construction_radius
	}

	pub fn position(&self, id: NodeId) -> [f64; 2] {
		self.positions[id as usize]
	}

	pub fn positions(&self) -> &[[f64; 2]] {
		&self.positions
	}

	pub fn neighbors(&self, id: NodeId) -> &[NodeId] {
		&self.neighbors[id as usize]
	}

	/// Other endpoint of every incident generating-circle arc.
	///
	/// Unique [`Self::neighbors`] collapses the two inner↔center petals into
	/// one adjacency. Scoring, capture, and lane paint walk this iterator so
	/// each petal is a separate edge (the inner node appears twice from the
	/// origin; the origin appears twice from an inner-ring node).
	pub fn incident_others(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
		let arcs = self.arcs.as_slice();
		self.incident_arcs[id as usize].iter().map(move |&idx| {
			let arc = &arcs[idx];
			if arc.from == id {
				arc.to
			} else {
				arc.from
			}
		})
	}

	pub fn incident_arc_count(&self, id: NodeId) -> usize {
		self.incident_arcs[id as usize].len()
	}

	pub fn incident_arcs(&self, id: NodeId) -> &[usize] {
		&self.incident_arcs[id as usize]
	}

	pub fn arcs(&self) -> &[ArcEdge] {
		&self.arcs
	}

	pub fn circles(&self) -> &[CircleSpec] {
		&self.circles
	}

	pub fn circle_cycle(&self, circle: u8) -> &[NodeId] {
		&self.circle_cycles[circle as usize]
	}

	pub fn circle_count(&self) -> usize {
		self.circles.len()
	}

	pub fn spawns(&self) -> &[NodeId] {
		&self.spawns
	}

	pub fn is_spawn(&self, id: NodeId) -> bool {
		self.spawns.contains(&id)
	}

	/// Index of the unique generating-circle arc whose endpoints are `a` and `b`
	/// (either direction) on `circle`. Used for no-edge-revisit MOVE paths.
	pub fn undirected_arc_index(&self, circle: u8, a: NodeId, b: NodeId) -> Option<usize> {
		self.arcs.iter().position(|arc| {
			arc.circle == circle
				&& ((arc.from == a && arc.to == b) || (arc.from == b && arc.to == a))
		})
	}

	/// Every generating-circle arc whose endpoints are `a` and `b` (either
	/// direction). Inner↔center has two; most neighbor pairs have one.
	pub fn connecting_arc_indices(&self, a: NodeId, b: NodeId) -> impl Iterator<Item = usize> + '_ {
		self.incident_arcs[a as usize].iter().copied().filter(move |&idx| {
			let arc = &self.arcs[idx];
			(arc.from == a && arc.to == b) || (arc.from == b && arc.to == a)
		})
	}

	pub fn next_on_circle(&self, circle: u8, node: NodeId, ccw: bool) -> Option<NodeId> {
		let cycle = self.circle_cycles.get(circle as usize)?;
		let i = cycle.iter().position(|&n| n == node)?;
		let len = cycle.len();
		if len == 0 {
			return None;
		}
		if ccw {
			Some(cycle[(i + 1) % len])
		} else {
			Some(cycle[(i + len - 1) % len])
		}
	}

	pub fn circles_through(&self, node: NodeId) -> impl Iterator<Item = u8> + '_ {
		self.circle_cycles.iter().enumerate().filter_map(move |(i, cycle)| {
			if cycle.contains(&node) {
				Some(i as u8)
			} else {
				None
			}
		})
	}

	pub fn radius_of(&self, id: NodeId) -> f64 {
		norm(self.positions[id as usize])
	}

	/// Map each node to its image under a rotation about the origin.
	pub fn rotation_map(&self, radians: f64, tolerance: f64) -> Option<Vec<NodeId>> {
		let mut map = vec![0u8; self.node_count()];
		let mut used = vec![false; self.node_count()];
		for i in 0..self.node_count() {
			let p = rotate(self.positions[i], radians);
			let j = nearest(&self.positions, p);
			if dist(self.positions[j], p) > tolerance {
				return None;
			}
			if used[j] {
				return None;
			}
			used[j] = true;
			map[i] = j as NodeId;
		}
		Some(map)
	}
}

fn identify_spawn_ring(positions: &[[f64; 2]], radius: f64, tolerance: f64) -> Vec<NodeId> {
	// Positive radii clustered; the middle cluster is the yellow spawn ring.
	let mut radii: Vec<f64> =
		positions.iter().map(|p| norm(*p)).filter(|r| *r > tolerance * 10.0).collect();
	radii.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	let mut clusters: Vec<f64> = Vec::new();
	for r in radii {
		if clusters.last().map(|c| (r - c).abs() > radius * 0.05).unwrap_or(true) {
			clusters.push(r);
		}
	}
	if clusters.len() < 2 {
		return Vec::new();
	}
	let mid = clusters[clusters.len() / 2];
	positions
		.iter()
		.enumerate()
		.filter(|(_, p)| (norm(**p) - mid).abs() <= radius * 0.05)
		.map(|(i, _)| i as NodeId)
		.collect()
}

fn circle_circle_intersections(a: &CircleSpec, b: &CircleSpec, tolerance: f64) -> Vec<[f64; 2]> {
	let dx = b.center[0] - a.center[0];
	let dy = b.center[1] - a.center[1];
	let d = (dx * dx + dy * dy).sqrt();
	if d <= tolerance {
		return Vec::new();
	}
	if d > a.radius + b.radius + tolerance {
		return Vec::new();
	}
	if d < (a.radius - b.radius).abs() - tolerance {
		return Vec::new();
	}
	let alpha = (a.radius * a.radius - b.radius * b.radius + d * d) / (2.0 * d);
	let h2 = a.radius * a.radius - alpha * alpha;
	let px = a.center[0] + alpha * dx / d;
	let py = a.center[1] + alpha * dy / d;
	if h2.abs() <= tolerance * tolerance {
		return vec![[px, py]];
	}
	if h2 < 0.0 {
		return Vec::new();
	}
	let h = h2.sqrt();
	vec![[px - h * dy / d, py + h * dx / d], [px + h * dy / d, py - h * dx / d]]
}

/// Two opposite diamonds: inner node (max / min y) + its spawn neighbors +
/// the non-inner node adjacent to both spawns. Empty when the geometry has
/// no such shape.
fn team_diamonds(
	positions: &[[f64; 2]],
	neighbors: &[Vec<NodeId>],
	spawns: &[NodeId],
) -> [Vec<NodeId>; 2] {
	let inner: Vec<NodeId> = neighbors.first().cloned().unwrap_or_default();
	let build = |sign: f64| -> Vec<NodeId> {
		let Some(&apex) = inner.iter().max_by(|&&a, &&b| {
			(sign * positions[a as usize][1])
				.partial_cmp(&(sign * positions[b as usize][1]))
				.unwrap_or(std::cmp::Ordering::Equal)
		}) else {
			return Vec::new();
		};
		let sp: Vec<NodeId> = neighbors[apex as usize]
			.iter()
			.copied()
			.filter(|n| spawns.contains(n))
			.collect();
		let mut out = vec![apex];
		out.extend(&sp);
		if sp.len() == 2 {
			if let Some(&top) = neighbors[sp[0] as usize].iter().find(|&&n| {
				n != apex && !inner.contains(&n) && neighbors[sp[1] as usize].contains(&n)
			}) {
				out.push(top);
			}
		}
		out.sort_unstable();
		out
	};
	[build(1.0), build(-1.0)]
}

fn push_dedup(points: &mut Vec<[f64; 2]>, p: [f64; 2], tolerance: f64) {
	if points.iter().any(|q| dist(*q, p) <= tolerance) {
		return;
	}
	points.push(p);
}

fn nearest(points: &[[f64; 2]], p: [f64; 2]) -> usize {
	let mut best = 0;
	let mut best_d = f64::INFINITY;
	for (i, q) in points.iter().enumerate() {
		let d = dist(*q, p);
		if d < best_d {
			best_d = d;
			best = i;
		}
	}
	best
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
	let dx = a[0] - b[0];
	let dy = a[1] - b[1];
	(dx * dx + dy * dy).sqrt()
}

fn norm(p: [f64; 2]) -> f64 {
	(p[0] * p[0] + p[1] * p[1]).sqrt()
}

// The shipped rosette's IDs are part of the signed action format. Two points
// on the same ray can differ by an ulp in atan2 across libm implementations,
// swapping inner/outer nodes (e.g. 6 and 7 in WASM). Assign the historical
// IDs in boards/rosette-8.toml by ring and nearest 22.5-degree sector.
fn rosette_id(p: [f64; 2]) -> NodeId {
	const INNER: [NodeId; 8] = [1, 3, 6, 9, 12, 16, 18, 21];
	const OUTER: [NodeId; 8] = [24, 4, 7, 10, 13, 15, 19, 22];
	let sector = (atan2_pos(p) * 8.0 / PI).round() as usize % 16;
	let ray = sector / 2;
	if sector % 2 == 1 {
		(2 + 3 * ray) as NodeId
	} else if norm(p) < 1.0 {
		INNER[ray]
	} else {
		OUTER[ray]
	}
}

fn atan2_pos(p: [f64; 2]) -> f64 {
	let a = p[1].atan2(p[0]);
	if a < 0.0 {
		a + 2.0 * PI
	} else {
		a
	}
}

fn atan2_about(p: [f64; 2], c: [f64; 2]) -> f64 {
	let a = (p[1] - c[1]).atan2(p[0] - c[0]);
	if a < 0.0 {
		a + 2.0 * PI
	} else {
		a
	}
}

fn rotate(p: [f64; 2], radians: f64) -> [f64; 2] {
	let (s, c) = radians.sin_cos();
	[p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;

	fn board() -> Board {
		Board::rosette_8()
	}

	#[test]
	fn default_spec_matches_the_old_geometric_derivation() {
		let b = board();
		let derived = Board::rosette_8_with(1.0, 67.5_f64.to_radians());
		assert_eq!(b.positions(), derived.positions());
		assert_eq!(b.spawns(), derived.spawns(), "open spawns, same order");
		assert_eq!(b.spawns(), &[2, 5, 8, 11, 14, 17, 20, 23]);
		assert_eq!(b.suggest_team_diamonds(), [vec![5, 6, 7, 8], vec![17, 18, 19, 20]]);
		// Spec: each team on its own side (P1 bottom, P2 top).
		assert_eq!(b.team_spawns(0), &[17, 18, 19, 20]);
		assert_eq!(b.team_spawns(1), &[5, 6, 7, 8]);
		assert_eq!(b.name(), "rosette-8");
		assert_eq!(b.team_spawn_owner(19), Some(0));
		assert_eq!(b.team_spawn_owner(7), Some(1));
		assert_eq!(b.team_spawn_owner(0), None);
	}

	#[test]
	fn default_rosette_preserves_hosted_node_ids_across_angle_rounding() {
		let b = board();
		let rays = [(1, 24), (3, 4), (6, 7), (9, 10), (12, 13), (16, 15), (18, 19), (21, 22)];
		for (ray, (inner, outer)) in rays.into_iter().enumerate() {
			let angle = ray as f64 * PI / 4.0;
			for (node, radius) in [(inner, 0.76536686473018), (outer, 1.84775906502257)] {
				let expected = [radius * angle.cos(), radius * angle.sin()];
				assert!(dist(b.position(node), expected) < 1e-10);
				for delta in [-1e-13, 1e-13] {
					assert_eq!(rosette_id(rotate(expected, delta)), node);
				}
			}
		}
		assert_eq!(b.neighbors(0), &[9, 1, 12, 3, 16, 6, 18, 21]);
		assert_eq!(b.neighbors(6), &[8, 0, 5]);
		assert_eq!(b.neighbors(7), &[4, 8, 5, 10]);
	}

	#[test]
	fn board_spec_rejects_bad_spawns() {
		let bad = |from: &str, to: &str| {
			let text = DEFAULT_BOARD_TOML.replace(from, to);
			assert_ne!(text, DEFAULT_BOARD_TOML, "replace {from}");
			Board::from_toml_str(&text).unwrap_err()
		};
		assert!(bad("p1 = [17, 18, 19, 20]", "p1 = [17, 18, 19, 99]").contains("out of range"));
		assert!(bad("p1 = [17, 18, 19, 20]", "p1 = [17, 17]").contains("twice"));
		assert!(bad("p1 = [17, 18, 19, 20]", "p1 = [5]").contains("both"));
		assert!(bad("kind = \"rosette\"", "kind = \"hexagon\"").contains("board spec"));
		assert!(bad("name = ", "colour = \"x\"\nname = ").contains("board spec"));
	}

	#[test]
	fn board_spec_supports_explicit_circles() {
		let text = r#"
			name = "two-circles"
			[geometry]
			kind = "circles"
			circles = [ { center = [-0.5, 0.0], radius = 1.0 }, { center = [0.5, 0.0], radius = 1.0 } ]
			[spawns]
			open = [1, 2]
			p1 = [1]
			p2 = [2]
		"#;
		let b = Board::from_toml_str(text).unwrap();
		assert_eq!(b.name(), "two-circles");
		assert_eq!(b.node_count(), 3, "origin + two intersections");
		assert_eq!(b.team_spawns(0), &[1]);
		assert_eq!(b.team_spawns(1), &[2]);
		assert!(b.describe().contains("p1-spawn"));
	}

	#[test]
	fn describe_lists_every_node_with_its_spawn_role() {
		let d = board().describe();
		assert_eq!(d.lines().count(), 26);
		assert!(d.lines().any(|l| l.trim_start().starts_with("7 ") && l.ends_with("p2-spawn")));
		assert!(d
			.lines()
			.any(|l| l.trim_start().starts_with("17 ") && l.ends_with("open-spawn,p1-spawn")));
	}

	#[test]
	fn rosette_has_25_nodes_and_8_circles() {
		let b = board();
		assert_eq!(b.node_count(), 25, "center + 8 inner + 8 spawn + 8 outer");
		assert_eq!(b.circle_count(), 8);
		assert_eq!(b.center(), 0);
		assert!(b.radius_of(0) < 1e-9);
		for cycle in 0..8 {
			assert_eq!(b.circle_cycle(cycle as u8).len(), 7, "each circle has 7 nodes");
		}
		assert_eq!(b.arcs().len(), 56, "8 circles × 7 CCW arcs");
	}

	#[test]
	fn non_center_nodes_have_four_incident_arcs() {
		let b = board();
		assert_eq!(b.incident_arc_count(b.center()), 16, "center lies on all 8 circles");
		assert_eq!(b.neighbors(b.center()).len(), 8);
		for id in 1..b.node_count() as NodeId {
			assert_eq!(
				b.incident_arc_count(id),
				4,
				"node {id} r={:.4} should have 4 incident arcs",
				b.radius_of(id)
			);
		}
	}

	#[test]
	fn incident_others_repeats_the_inner_center_pair() {
		let b = board();
		let center = b.center();
		let inner_hits: Vec<NodeId> = b.incident_others(center).collect();
		assert_eq!(inner_hits.len(), 16);
		assert_eq!(inner_hits.iter().copied().collect::<std::collections::BTreeSet<_>>().len(), 8);
		let inner = b.inner_ring()[0];
		let from_inner: Vec<NodeId> = b.incident_others(inner).collect();
		assert_eq!(from_inner.len(), 4);
		assert_eq!(from_inner.iter().filter(|&&n| n == center).count(), 2);
	}

	#[test]
	fn inner_ring_has_double_arc_to_center() {
		let b = board();
		let r = b.construction_radius();
		let inner: Vec<NodeId> = (0..b.node_count() as NodeId)
			.filter(|&id| (b.radius_of(id) - 2.0 * r * (3.0 * PI / 8.0).cos()).abs() < 0.05 * r)
			.collect();
		assert_eq!(inner.len(), 8);
		for id in inner {
			assert_eq!(b.neighbors(id).len(), 3, "unique neighbors: two spawns + center");
			assert!(b.neighbors(id).contains(&b.center()));
			let to_center = b
				.arcs()
				.iter()
				.filter(|a| {
					(a.from == id && a.to == b.center()) || (a.to == id && a.from == b.center())
				})
				.count();
			assert_eq!(to_center, 2, "two distinct circle-arcs to the center");
		}
	}

	#[test]
	fn eight_spawns_form_an_independent_set() {
		let b = board();
		assert_eq!(b.spawns(), &[2, 5, 8, 11, 14, 17, 20, 23]);
		let r = b.construction_radius();
		let expected = (2.0_f64).sqrt() * r;
		for &s in b.spawns() {
			assert!((b.radius_of(s) - expected).abs() < 0.05 * r, "spawn on middle ring");
			assert_ne!(s, b.center());
			for &n in b.neighbors(s) {
				assert!(!b.is_spawn(n), "no two spawns are adjacent");
			}
		}
		// Spawns are 8-fold: one every 45°.
		let mut angles: Vec<f64> = b.spawns().iter().map(|&s| atan2_pos(b.position(s))).collect();
		angles.sort_by(|a, c| a.partial_cmp(c).unwrap());
		for w in angles.windows(2) {
			let d = w[1] - w[0];
			assert!((d - PI / 4.0).abs() < 1e-6, "spawns evenly spaced, got {d}");
		}
	}

	#[test]
	fn eight_fold_rotational_symmetry() {
		let b = board();
		let tol = b.construction_radius() * 1e-6;
		for k in 1..8 {
			let map = b
				.rotation_map((k as f64) * PI / 4.0, tol * 20.0)
				.expect("rotation should map nodes to nodes");
			assert_eq!(map[b.center() as usize], b.center());
			for id in 0..b.node_count() as NodeId {
				let rid = map[id as usize];
				assert_eq!(b.is_spawn(id), b.is_spawn(rid));
				let mut nbs: Vec<NodeId> =
					b.neighbors(id).iter().map(|&n| map[n as usize]).collect();
				let mut rnbs: Vec<NodeId> = b.neighbors(rid).to_vec();
				nbs.sort();
				rnbs.sort();
				assert_eq!(nbs, rnbs, "adjacency preserved under {k}*45° for node {id}");
			}
		}
	}

	#[test]
	fn undirected_arc_index_distinguishes_double_center_edges() {
		let b = board();
		let inner = (1..b.node_count() as NodeId)
			.find(|&id| b.neighbors(id).contains(&b.center()))
			.expect("an inner node");
		let mut idxs = Vec::new();
		for circle in b.circles_through(inner) {
			if let Some(i) = b.undirected_arc_index(circle, inner, b.center()) {
				idxs.push(i);
			}
		}
		idxs.sort();
		idxs.dedup();
		assert_eq!(idxs.len(), 2, "two distinct circle-arcs between inner and center");
	}

	#[test]
	fn pairwise_intersections_are_deduped() {
		let b = board();
		let r = b.construction_radius();
		let mut radii: Vec<f64> = (0..b.node_count() as NodeId).map(|id| b.radius_of(id)).collect();
		radii.sort_by(|a, c| a.partial_cmp(c).unwrap());
		let unique = {
			let mut u = Vec::new();
			for rad in radii {
				if u.last().map(|c: &f64| (rad - *c).abs() > 0.05 * r).unwrap_or(true) {
					u.push(rad);
				}
			}
			u
		};
		assert_eq!(unique.len(), 4, "center + three rings");
	}

	#[test]
	fn graph_geometry_keeps_author_ids_and_straight_edges() {
		let spec = BoardSpec::from_toml_str(
			r#"
name = "stick"
crown = 2
[geometry]
kind = "graph"
nodes = [[0.0, 0.0], [1.0, 0.0], [2.0, 1.0]]
edges = [[0, 1], [1, 2]]
[spawns]
open = [0]
"#,
		)
		.unwrap();
		let b = Board::from_spec(&spec).unwrap();
		assert_eq!(b.node_count(), 3);
		assert_eq!(b.center(), 2);
		assert_eq!(b.spawns(), &[0]);
		assert_eq!(b.neighbors(1), &[0, 2]);
		let pts = b.arcs()[0].sample(3);
		assert!((pts[0][0] - 0.0).abs() < 1e-9);
		assert!((pts[2][0] - 1.0).abs() < 1e-9);
		let (min, max) = b.aabb();
		assert!((min[0] - 0.0).abs() < 1e-9);
		assert!((max[1] - 1.0).abs() < 1e-9);
		assert_eq!(b.crowns(), &[2]);
	}

	#[test]
	fn graph_geometry_accepts_more_than_64_nodes_and_edges() {
		let mut nodes = String::new();
		let mut edges: Vec<String> = Vec::new();
		for i in 0..70 {
			if i > 0 {
				nodes.push_str(", ");
			}
			nodes.push_str(&format!("[{i}.0, 0.0]"));
			if i + 1 < 70 {
				edges.push(format!("[{i}, {}]", i + 1));
			}
		}
		// A second pass of skip-edges pushes the edge count past 64.
		for i in 0..20 {
			edges.push(format!("[{i}, {}]", i + 20));
		}
		let edges = edges.join(", ");
		let spec = BoardSpec::from_toml_str(&format!(
			r#"
name = "long-line"
center = 0
crowns = [69]
[geometry]
kind = "graph"
nodes = [{nodes}]
edges = [{edges}]
[spawns]
open = [0]
"#
		))
		.unwrap();
		let b = Board::from_spec(&spec).unwrap();
		assert!(b.node_count() > 64, "{}", b.node_count());
		assert!(b.arcs().len() > 64, "{}", b.arcs().len());
		assert_eq!(b.center(), 0);
		assert_eq!(b.crowns(), &[69]);
		assert_eq!(b.neighbors(0), &[1, 20]);
		assert!(b.neighbors(69).contains(&68));
	}
}
