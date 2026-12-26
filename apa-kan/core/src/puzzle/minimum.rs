//! Lower bounds paired with the executable winning routes in crown.rs and
//! game/src/puzzle_art.rs. Count a tile on the board as 1 + ceil(distance
//! from the nearest spawn / stride). An ADD scores one. A MOVE traverses
//! exactly stride arcs. On a SWAP only the tile going farther from spawn can
//! gain, by at most one. Removal only lowers this potential. Thus even with
//! patrols and swaps, the final sum is a lower bound on player actions.
use super::*;
use crate::game::Tile;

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

#[test]
fn all_deal_bounds() -> Result<(), String> {
	for (i, (level, minimum)) in [
		("grove", 32),
		("grove", 36),
		("grove", 39),
		("bloom", 4),
		("twin", 5),
		("brook", 6),
		("ford", 7),
		("fan", 8),
		("halo", 9),
		("delta", 16),
		("plume", 18),
		("bridge", 12),
		("loop", 13),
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
		assert_eq!(bound, minimum);
		assert_eq!(spec.par, Some(minimum as u32));
	}
	Ok(())
}
