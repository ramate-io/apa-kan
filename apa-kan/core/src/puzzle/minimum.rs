//! Lower bounds paired with the executable winning routes in crown.rs and
//! game/src/puzzle_art.rs. Count a tile on the board as 1 + ceil(distance
//! from the nearest spawn / stride). An ADD scores one. A MOVE traverses
//! exactly stride arcs. On a SWAP only the tile going farther from spawn can
//! gain, by at most one. Removal only lowers this potential. Thus even with
//! patrols and swaps, the final sum is a lower bound on player actions.
use super::*;
use crate::game::{SwapMode, Tile};

fn distances(g: &Game) -> Vec<usize> {
	assert!(g.rules().counted_pass_through);
	let mut d = vec![usize::MAX; g.board().node_count()];
	let mut q = VecDeque::from(g.board().spawns().to_vec());
	for &s in &q {
		d[s as usize] = 0;
	}
	while let Some(n) = q.pop_front() {
		for &b in g.board().neighbors(n) {
			if d[b as usize] == usize::MAX {
				d[b as usize] = d[n as usize] + 1;
				q.push_back(b);
			}
		}
	}
	d
}

// Enumerate complete, color-compatible crown assignments or all simple
// linked paths (including every orientation and starting point of a loop).
fn layouts(
	g: &mut Game,
	tiles: &mut [Tile],
	prev: Option<u8>,
	d: &[usize],
	cost: usize,
	out: &mut Vec<usize>,
) {
	let Some((tile, rest)) = tiles.split_first_mut() else {
		if g.puzzle_goal() == Goal::Crown || g.pattern_complete() {
			out.push(cost);
		}
		return;
	};
	let depth = g.board_count(Player::One);
	let sites = match (g.puzzle_goal(), prev) {
		(Goal::Crown, _) => vec![g.crown_slots()[depth].node],
		(Goal::Bridge { ends }, None) => vec![ends[0]],
		(Goal::Loop, None) => (0..g.board().node_count() as u8).collect(),
		(_, Some(n)) => g.board().neighbors(n).to_vec(),
	};
	for site in sites {
		if g.tile_at(site).is_some() {
			continue;
		}
		for i in 0..=rest.len() {
			if i > 0 {
				std::mem::swap(tile, &mut rest[i - 1]);
			}
			g.place_tile(site, *tile);
			let ok = if g.puzzle_goal() == Goal::Crown {
				g.crown_slots()[depth].accepts(*tile)
			} else {
				prev.is_none_or(|n| g.linked(n, site))
			};
			if ok {
				layouts(
					g,
					rest,
					Some(site),
					d,
					cost + 1 + d[site as usize].div_ceil(tile.dots as usize),
					out,
				);
			}
			g.clear_tile(site);
			if i > 0 {
				std::mem::swap(tile, &mut rest[i - 1]);
			}
		}
	}
}

// Delta's four unique targets have a distance bound of only 14. Exhaust
// a relaxation through turn 15. Ignore collisions and return restrictions,
// permit any tile to restart on either spawn for one action (covering free
// captures followed by ADD), and allow every adjacent swap with the sole
// normal single. Fixed guardian sites can be crossed but never occupied.
#[test]
fn delta_has_no_shortcut() -> Result<(), String> {
	let g = PuzzleSpec::load("delta")?.build_game()?;
	let hand = g.bench(Player::One);
	let targets = [21, 22, 23, 24];
	assert_eq!(hand.len(), 4);
	assert_eq!(g.rules().swap_mode, SwapMode::NormalOnly);
	assert_eq!(g.board().node_count(), 25);
	let mut reach = vec![vec![vec![]; 26]; 4];
	for (i, &tile) in hand.iter().enumerate() {
		assert_eq!(g.rules().swap_mode.allows_initiator(tile), i == 0);
		assert_eq!(g.crown_slots()[i].node, targets[i]);
		assert!(g.crown_slots()[i].accepts(tile));
		for src in 0..=25u8 {
			let dest = &mut reach[i][src as usize];
			dest.extend_from_slice(g.board().spawns());
			if src < 25 && g.tile_at(src).is_none() {
				let mut probe = g.clone();
				probe.place_tile(src, tile);
				dest.extend(probe.destinations(src));
			}
		}
	}
	let mut seen = vec![false; 26usize.pow(4)];
	let mut frontier = vec![[25u8; 4]];
	for _ in 1..16 {
		let mut next = Vec::new();
		let mut visit = |v: [u8; 4]| {
			assert_ne!(v, targets);
			let key = v.iter().fold(0, |n, &a| n * 26 + usize::from(a));
			if !seen[key] {
				seen[key] = true;
				next.push(v);
			}
		};
		for v in frontier {
			for i in 0..4 {
				for &n in &reach[i][v[i] as usize] {
					let mut w = v;
					w[i] = n;
					visit(w);
				}
				if i != 0 && v[0] != 25 && g.board().neighbors(v[0]).contains(&v[i]) {
					let mut w = v;
					w.swap(0, i);
					visit(w);
				}
			}
		}
		frontier = next;
	}
	Ok(())
}

#[test]
fn all_deal_bounds() -> Result<(), String> {
	for (i, (level, minimum)) in [
		("grove", 32),
		("grove", 34),
		("grove", 38),
		("delta", 16),
		("plume", 18),
		("bridge", 13),
		("loop", 14),
	]
	.into_iter()
	.enumerate()
	{
		let spec =
			if i < 3 { crown::deal(PuzzleSpec::grove(), i) } else { PuzzleSpec::load(level)? };
		let mut g = spec.build_game()?;
		let mut tiles = g.bench(Player::One).to_vec();
		if spec.goal == Goal::Crown {
			assert_eq!(tiles.len(), g.crown_slots().len());
		}
		let d = distances(&g);
		let mut costs = vec![];
		layouts(&mut g, &mut tiles, None, &d, 0, &mut costs);
		let bound = costs.iter().min().copied().ok_or("no layout")?;
		println!(
			"{i} {level} layouts={} bound={bound} best={}",
			costs.len(),
			costs.iter().filter(|&&c| c == bound).count()
		);
		if level == "delta" {
			assert_eq!(costs, vec![14]);
		} else {
			assert_eq!(bound, minimum);
		}
		assert_eq!(spec.par, Some(minimum as u32));
	}
	Ok(())
}
