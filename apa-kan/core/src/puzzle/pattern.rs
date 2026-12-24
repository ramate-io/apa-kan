//! Alternate solo wins use the same edge channels as regular play.
use super::{Game, NodeId, Player};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Goal {
	#[default]
	Crown,
	Bridge {
		ends: [NodeId; 2],
	},
	/// A single cycle enclosing the origin in board coordinates.
	Loop,
}

impl Game {
	pub fn puzzle_goal(&self) -> Goal {
		self.puzzle_goal
	}

	/// Count distinct connections, even on boards with parallel arcs. Both
	/// tiles must benefit (some emblems can make the edge asymmetric).
	pub fn linked(&self, a: NodeId, b: NodeId) -> bool {
		let (Some(t), Some(u)) = (self.tile_at(a), self.tile_at(b)) else { return false };
		t.owner == Player::One
			&& u.owner == Player::One
			&& self.board().neighbors(a).contains(&b)
			&& [(t, u), (u, t)].into_iter().all(|(left, right)| {
				let (matches, conflicts) = self.edge_score(left, right);
				matches > conflicts
			})
	}

	fn links_from(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
		self.board()
			.neighbors(node)
			.iter()
			.copied()
			.filter(move |&b| self.linked(node, b))
	}

	pub fn puzzle_progress(&self) -> (usize, usize) {
		if self.puzzle_goal == Goal::Crown {
			return self.crown_progress();
		}
		let n = self.rules().starting_bench_size as usize;
		let links = self.tiles().map(|(a, _)| self.links_from(a).filter(|&b| a < b).count()).sum();
		(links, if matches!(self.puzzle_goal, Goal::Bridge { .. }) { n - 1 } else { n })
	}

	pub(crate) fn pattern_complete(&self) -> bool {
		let ends = match self.puzzle_goal {
			Goal::Crown => return false,
			Goal::Bridge { ends } => Some(ends),
			Goal::Loop => None,
		};
		let n = self.rules().starting_bench_size as usize;
		let nodes: Vec<_> = self
			.tiles()
			.filter_map(|(a, t)| (t.owner == Player::One).then_some(a))
			.collect();
		if nodes.len() != n || nodes.is_empty() {
			return false;
		}
		for &a in &nodes {
			let degree = if ends.is_some_and(|e| e.contains(&a)) { 1 } else { 2 };
			if self.links_from(a).count() != degree {
				return false;
			}
		}
		// Degrees alone also accept disconnected cycles. Trace a single
		// component and require it to use the full hand.
		let start = ends.map_or(nodes[0], |e| e[0]);
		let mut path = vec![start];
		while path.len() < n {
			let Some(next) = self.links_from(*path.last().unwrap()).find(|a| !path.contains(a))
			else {
				return false;
			};
			path.push(next);
		}
		let last = path[n - 1];
		match ends {
			Some([_, end]) => last == end,
			None => {
				self.linked(last, start)
					&& surrounds_origin(
						&path.iter().map(|&a| self.board().position(a)).collect::<Vec<_>>(),
					)
			}
		}
	}
}

// Odd crossing test for the polygon joining tile centers. A point on
// the boundary doesn't count as surrounded.
fn surrounds_origin(points: &[[f64; 2]]) -> bool {
	let mut inside = false;
	let mut prev = points[points.len() - 1];
	for &[x, y] in points {
		let [a, b] = prev;
		let cross = a * y - b * x;
		if cross.abs() < 1e-9 && a * x + b * y <= 0. {
			return false;
		}
		if (b > 0.) != (y > 0.) && (cross > 0.) == (y > b) {
			inside = !inside
		}
		prev = [x, y];
	}
	inside
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::puzzle::PuzzleSpec;

	fn layout(level: &str, order: &[usize], path: &[NodeId]) -> Game {
		let mut g = PuzzleSpec::load(level).unwrap().build_game().unwrap();
		let tiles = g.bench(Player::One).to_vec();
		for (&i, &n) in order.iter().zip(path) {
			g.place_tile(n, tiles[i]);
		}
		g.set_bench(Player::One, vec![]);
		g
	}

	#[test]
	fn bridge_requires_both_lanterns_and_compatible_neighbors() {
		let order = [1, 4, 3, 0, 2];
		let bridge = layout("bridge", &order, &[0, 2, 4, 6, 1]);
		assert_eq!(bridge.puzzle_progress(), (4, 4));
		assert!(bridge.pattern_complete());
		assert_eq!(bridge.crown_progress(), (0, 0));
		let short = layout("bridge", &order, &[0, 2, 5, 7, 10]);
		assert_eq!(short.puzzle_progress(), (4, 4));
		assert!(!short.pattern_complete());
		assert!(!layout("bridge", &[1, 3, 4, 0, 2], &[0, 2, 4, 6, 1]).pattern_complete());
		assert!(!layout("bridge", &order, &[0, 2, 4, 6]).pattern_complete());
	}

	#[test]
	fn loop_must_enclose_the_firefly() {
		let order = [0, 2, 4, 1, 3, 5];
		for path in [[0, 1, 2, 3, 4, 5], [5, 8, 3, 7, 1, 6]] {
			let g = layout("loop", &order, &path);
			assert!(g.pattern_complete());
			assert_eq!(g.puzzle_progress(), (6, 6));
		}
		let off_center = layout("loop", &order, &[1, 6, 12, 9, 13, 7]);
		assert_eq!(off_center.puzzle_progress(), (6, 6));
		assert!(!off_center.pattern_complete());
		assert!(!surrounds_origin(&[[1., 0.], [-1., 0.], [0., 1.]]));
	}

	#[test]
	fn disconnected_triangles_cannot_substitute_for_a_loop() {
		let g = layout("loop", &[1; 6], &[0, 5, 6, 2, 3, 7]);
		assert_eq!(g.puzzle_progress(), (6, 6));
		assert!(!g.pattern_complete());
	}

	// Check the full hand on a representative path. A chain can be read
	// in either direction, a cycle from any of six tiles in either direction.
	#[test]
	fn each_deal_has_one_order_up_to_symmetry() {
		fn wins(g: &mut Game, path: &[NodeId], tiles: &mut [crate::game::Tile]) -> usize {
			let Some((&next, rest)) = path.split_first() else {
				return usize::from(g.pattern_complete());
			};
			let mut count = 0;
			for i in 0..tiles.len() {
				tiles.swap(0, i);
				g.place_tile(next, tiles[0]);
				count += wins(g, rest, &mut tiles[1..]);
				tiles.swap(0, i);
			}
			count
		}
		for (level, path, expected) in
			[("bridge", &[0, 2, 4, 6, 1][..], 2), ("loop", &[0, 1, 2, 3, 4, 5][..], 12)]
		{
			let mut g = PuzzleSpec::load(level).unwrap().build_game().unwrap();
			let mut tiles = g.bench(Player::One).to_vec();
			g.set_bench(Player::One, Vec::new());
			assert_eq!(wins(&mut g, path, &mut tiles), expected, "{level}");
		}
	}

	#[test]
	fn pattern_goal_validation() {
		let source = include_str!("../../puzzles/bridge.toml");
		for ends in ["[1,1]", "[0,100]"] {
			assert!(PuzzleSpec::from_toml_str(&source.replace("[0,1]", ends)).is_err());
		}
		assert!(PuzzleSpec::from_toml_str(&format!("{source}\n[[crowns]]\nnode=0")).is_err());
	}
}
