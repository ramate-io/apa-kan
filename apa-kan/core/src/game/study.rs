//! Headless sensitivity study. Cell is outside RuleSet and all wire records.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Cell {
	#[default]
	C,
	Remove,
	Flip,
	Neither,
}
impl Cell {
	pub fn removals(self) -> bool {
		matches!(self, Self::C | Self::Remove)
	}
	pub fn flips(self) -> bool {
		matches!(self, Self::C | Self::Flip)
	}
}
impl Game {
	pub fn study(&mut self, cell: Cell) {
		assert!(
			self.rules.is_pattern() && self.turn_count == 0 && self.position_history.len() <= 1
		);
		self.study = cell;
		if !self.position_history.is_empty() {
			self.position_history[0] = self.repetition_hash();
		}
	}
}

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
fn kind(a: Action) -> &'static str {
	match a {
		Action::Add { .. } => "ADD",
		Action::Move { .. } => "MOVE",
		Action::Swap { .. } => "SWAP",
		Action::Recover => "RECOVER",
		_ => unreachable!(),
	}
}
fn edge(g: &Game, t: Tile, o: Tile) -> &'static str {
	match g.edge_score(t, o) {
		(0, 0) => "neutral",
		(0, _) => "negative",
		_ => "positive",
	}
}
fn ids(board: &Game) -> Vec<(NodeId, u32, usize)> {
	board.tiles().map(|(n, t)| (n, t.id, t.owner.index() + 1)).collect()
}
type Counts = BTreeMap<&'static str, usize>;
impl Game {
	/// Called offline only. Every alternative uses the checked public resolver.
	pub fn audit(&self, chosen: Action) -> Result<Value, String> {
		let player = self.current_player();
		let bans = self.add_spawns(player).iter().filter(|&&n| self.tile_at(n).is_none()).count()
			* self.bench(player).len();
		let legal = self.legal_actions();
		let mut by_kind: BTreeMap<&str, Counts> = BTreeMap::new();
		let mut captures = BTreeMap::new();
		let mut gains = BTreeMap::new();
		let mut clean_c = BTreeMap::new();
		let mut clean_f = BTreeMap::new();
		let mut gain_ids = Vec::new();
		let mut cap_ids = Vec::new();
		let mut spoiled = None;
		let mut chosen_swap = None;
		let mut row = None;
		let mut defenses = 0;
		let mut capture_example = None;
		let mut flip_example = None;
		for &a in &legal {
			let mut after = self.clone();
			let outcome = after.apply(a)?;
			let half = self.half_position(a).ok_or("missing half position")?;
			if let Some(h) = self.pattern_hold() {
				defenses += usize::from(h.surviving(after.pattern_occupancy(h.player)).is_empty());
			}
			let theirs = outcome
				.removals
				.iter()
				.filter(|r| r.tile.owner != player)
				.map(|r| r.tile.id)
				.collect::<Vec<_>>();
			let ours = outcome.removals.len() - theirs.len();
			let plus = outcome
				.flips
				.iter()
				.filter(|f| f.to_owner == player)
				.map(|f| f.tile_id)
				.collect::<Vec<_>>();
			let minus = outcome.flips.len() - plus.len();
			let capture = !theirs.is_empty();
			let gain = !plus.is_empty();
			let clean_capture = capture && ours == 0 && outcome.flips.is_empty();
			let clean_flip = gain && minus == 0 && outcome.removals.is_empty();
			for id in &theirs {
				captures.entry(*id).or_insert(a);
				if clean_capture {
					clean_c.entry(*id).or_insert(a);
				}
			}
			for id in &plus {
				gains.entry(*id).or_insert(a);
				if clean_flip {
					clean_f.entry(*id).or_insert(a);
				}
			}
			let contact = a != Action::Recover;
			let mut intact = Vec::new();
			let mut remaining = Vec::new();
			let mut blockers = Vec::new();
			if contact {
				intact = half.surrounded_nodes();
				let mut post = half.clone();
				for r in &outcome.removals {
					post.tiles[r.node as usize] = None;
				}
				remaining = post.surrounded_nodes();
				if self.study.flips() {
					assert_eq!(remaining, outcome.flips.iter().map(|f| f.node).collect::<Vec<_>>());
				}
				// Keep a witness identifying the victims which destroy each surround.
				for &n in &intact {
					if remaining.contains(&n) {
						continue;
					}
					let lost = outcome
						.removals
						.iter()
						.filter(|r| r.node == n || self.board.neighbors(n).contains(&r.node))
						.map(|r| (r.node, r.tile.id))
						.collect::<Vec<_>>();
					assert!(!lost.is_empty());
					blockers.push((n, half.tile_at(n).unwrap().id, lost));
				}
			}
			if !self.study.flips() || !contact {
				assert!(outcome.flips.is_empty())
			}
			if !self.study.removals() {
				assert!(
					outcome.removals.is_empty() && after.graveyard(player).is_empty() && contact
				)
			}
			for (n, t) in after.tiles() {
				let before = half.tile_at(n).ok_or("unexpected post action tile")?;
				assert_eq!(t.id, before.id);
				assert_eq!(
					t.owner != before.owner,
					outcome.flips.iter().any(|f| f.tile_id == t.id)
				);
			}
			let benefit =
				|ns: &[NodeId]| ns.iter().any(|&n| half.tile_at(n).unwrap().owner != player);
			let mut flags = vec!["all"];
			for (yes, name) in [
				(capture, "capture"),
				(gain, "gain"),
				(ours > 0, "own"),
				(minus > 0, "loss"),
				(capture && ours > 0, "mutual"),
				(!capture && ours > 0, "own_only"),
				(clean_capture, "clean_capture"),
				(clean_flip, "clean_flip"),
				(capture && gain, "mixed"),
				(contact, "contact"),
				(benefit(&intact), "intact_gain"),
				(benefit(&remaining), "after_gain"),
				(benefit(&intact) && !benefit(&remaining), "spoiled_gain"),
				(!blockers.is_empty(), "spoiled"),
			] {
				if yes {
					flags.push(name)
				}
			}
			if let Action::Swap { from, to } = a {
				let partner = half.tile_at(from).unwrap();
				let enemy = partner.owner != player;
				let before = intact.contains(&from);
				let survives = remaining.contains(&from);
				let converted = outcome.flips.iter().any(|f| f.tile_id == partner.id);
				let mut signs = Counts::new();
				for n in half.scoring_neighbors(from) {
					if let Some(o) = half.tile_at(n) {
						*signs.entry(edge(&half, partner, o)).or_default() += 1;
					}
				}
				if enemy {
					flags.push("enemy_swap");
					for (edge, any, surrounded) in [
						("positive", "positive_swap", "positive_intact"),
						("negative", "negative_swap", "negative_intact"),
						("neutral", "neutral_swap", "neutral_intact"),
					] {
						if signs.contains_key(edge) {
							flags.push(any);
							if before {
								flags.push(surrounded);
							}
						}
					}
					if before {
						flags.push("displaced_intact")
					}
					if survives {
						flags.push("displaced_after")
					}
					if converted {
						flags.push("displaced_flip")
					}
					if before && !survives {
						flags.push("displaced_spoiled")
					}
				}
				if a == chosen || (enemy && before && !survives && spoiled.is_none()) {
					let detail = json!({"from":from,"to":to,"displaced":partner.id,"enemy":enemy,"intact":before,"after":survives,"flipped":converted,"edges":signs,"blockers":blockers,"initiator":half.tile_at(to).unwrap().id});
					if enemy && before && !survives && spoiled.is_none() {
						spoiled = Some(detail.clone())
					}
					if a == chosen {
						chosen_swap = Some(detail)
					}
				}
			}
			let counts = by_kind.entry(kind(a)).or_default();
			for k in &flags {
				*counts.entry(*k).or_default() += 1;
			}
			if clean_capture && capture_example.is_none() {
				capture_example = Some(format!("{a:?}"))
			}
			if clean_flip && flip_example.is_none() {
				flip_example = Some(format!("{a:?}"))
			}
			if a == chosen {
				let mut sources = Vec::new();
				let mut braid_saved = Vec::new();
				if contact && self.study.removals() {
					for n in half.local_sites(a) {
						let Some(t) = half.tile_at(n) else { continue };
						if half.is_overwhelmed(n) {
							continue;
						}
						let (mut m, mut x) = (0, 0);
						for adj in half.scoring_neighbors(n) {
							if let Some(o) = half.tile_at(adj) {
								let mut ch = half.edge_channels(t, o);
								ch.braid_match = 0;
								let (em, ex) = ch.score_for_rules(&half.rules);
								m += em;
								x += ex;
							}
						}
						if Self::overwhelms(
							t,
							half.occupied_adjacency_count(n),
							half.pressure(m, x, t.n_rings),
						) {
							braid_saved.push(t.id)
						}
					}
				}
				for r in &outcome.removals {
					let t = r.tile;
					for n in half.scoring_neighbors(r.node) {
						let Some(o) = half.tile_at(n) else { continue };
						let ch = half.edge_channels(t, o);
						let (_, x) = ch.extremum_score();
						if x == 0 {
							continue;
						}
						for (src, dst) in [(t, o), (o, t)] {
							let z = ch.zag_mismatch == x && src.zag_hits_on(dst) > 0;
							let b = ch.bead_mismatch == x && src.bead_unmatched_on(dst) > 0;
							if z || b {
								sources.push((t.id, src.id, src.owner.index() + 1, z, b));
							}
						}
					}
				}
				for r in &outcome.removals {
					assert!(sources.iter().any(|s| s.0 == r.tile.id))
				}
				gain_ids = plus;
				cap_ids = theirs;
				let recovered = if a == Action::Recover {
					self.graveyard(player).first().map(|t| t.id)
				} else {
					None
				};
				row = Some(
					json!({"flags":flags,"board":ids(&after),"sources":sources,"braid_saved":braid_saved,"blocked":blockers,
       "recovered":recovered,"fifo":after.graveyard(player).iter().map(|t|t.id).collect::<Vec<_>>(),
       "actor":after_action_id(&half,a),"intact":intact,"after":remaining,"own":ours,"loss":minus}),
				);
			}
		}
		if self.pattern_hold().is_some() {
			assert_eq!(defenses, self.pattern_hold_break_actions().len());
		}
		let common = |cap: &BTreeMap<u32, Action>, gain: &BTreeMap<u32, Action>| {
			let ids =
				cap.keys().filter(|id| gain.contains_key(*id)).copied().collect::<BTreeSet<_>>();
			let witness = ids
				.iter()
				.next()
				.map(|id| (*id, format!("{:?}", cap[id]), format!("{:?}", gain[id])));
			json!({"count":ids.len(),"witness":witness,"capture":cap_ids.iter().any(|id|ids.contains(id)),"gain":gain_ids.iter().any(|id|ids.contains(id))})
		};
		let adds = self.legal_adds().len();
		if !self.study.removals() {
			assert_eq!(adds, bans)
		}
		Ok(json!({"turn":self.turn_count()+1,"player":player.index()+1,"kind":kind(chosen),
   "phase":if self.pattern_hold().is_some(){"reply"}else if self.team_opening_forces_add(){"forced"}else{"free"},
   "options":by_kind,"legal":legal.len(),"defenses":defenses,"placements":bans,"bans":bans-adds,
   "owned_multi":self.tiles().filter(|(_,t)|t.owner==player&&t.n_rings>1).count(),
   "unsupported":self.tiles().filter(|(n,t)|t.owner==player&&!self.move_is_supported(*n,*t)).count(),
   "geometric":([Player::One,Player::Two].map(|p|self.pattern_threats(p).len())),
   "common":common(&captures,&gains),"clean_cap_gain":common(&clean_c,&gains),"clean_common":common(&clean_c,&clean_f),"spoiled":spoiled,"swap":chosen_swap,
   "capture_example":capture_example,"flip_example":flip_example,"chosen":row.ok_or("chosen absent")?}))
	}
}
fn after_action_id(half: &Game, a: Action) -> Option<u32> {
	Game::action_destination(a).and_then(|n| half.tile_at(n)).map(|t| t.id)
}

#[cfg(test)]
mod tests {
	use super::*;
	use Player::*;
	use RingType::*;
	use TileColor::*;
	#[test]
	fn deployment_and_mutual_trade_follow_the_switches() {
		let mut keys = BTreeSet::new();
		for cell in [Cell::C, Cell::Remove, Cell::Flip, Cell::Neither] {
			let mut g = Game::empty(Default::default());
			g.study(cell);
			keys.insert(g.repetition_hash());
			let incoming = g.alloc_typed_rings(One, &[(Green, Zag)], 1, 1);
			let other = g.alloc_typed_rings(One, &[(Green, Zag)], 1, 1);
			let action = Action::Add { bench_index: 0, node: 18 };
			g.set_bench(One, vec![incoming]);
			g.place_tile(17, other);
			assert_eq!(g.legal_actions().contains(&action), !cell.removals());
			assert_eq!(g.clone().apply(action).is_ok(), !cell.removals());
			g.place_tile(17, Tile { owner: Two, ..other });
			assert!(g.legal_actions().contains(&action));
			let mut search = g.clone();
			search.apply_search(action).unwrap();
			let r = g.apply(action).unwrap();
			assert_eq!(g.repetition_hash(), search.repetition_hash());
			assert_eq!(r.removals.len(), if cell.removals() { 2 } else { 0 });
			assert_eq!(g.graveyard(One).len(), usize::from(cell.removals()));
		}
		assert_eq!(keys.len(), 4)
	}
	#[test]
	fn unchanged_evaluation_still_rewards_safer_friendly_contacts() {
		use crate::ai::{evaluate_with, SearchConfig};
		for cell in [Cell::C, Cell::Remove, Cell::Flip, Cell::Neither] {
			let mut g = Game::empty(Default::default());
			g.study(cell);
			g.force_post_opening();
			let a = g.alloc_tile(One, Green, 1, 1);
			let b = g.alloc_tile(One, Green, 1, 1);
			g.place_tile(17, a);
			g.place_tile(18, b);
			let score = |p: &Game| evaluate_with(p, One, 0, SearchConfig::exactplay());
			let safe = score(&g);
			let exposed = Tile { ring_type: [Zag, Normal, Normal], ..a };
			g.place_tile(17, exposed);
			assert!(score(&g) < safe);
		}
	}
	#[test]
	fn sources_and_braid_protection() {
		let mut g = Game::empty(Default::default());
		let a = g.alloc_tile(One, Green, 1, 1);
		let b = g.alloc_tile(Two, Blue, 1, 1);
		let bead = g.alloc_typed_rings(One, &[(Green, Bead)], 1, 1);
		let zag = g.alloc_typed_rings(One, &[(Blue, Zag)], 1, 1);
		let braid = g.alloc_typed_rings(One, &[(Blue, Braid), (Green, Braid)], 2, 1);
		let shield =
			g.alloc_typed_rings(Two, &[(Green, Normal), (Blue, Normal), (Green, Zag)], 3, 1);
		assert_eq!(g.edge_score(bead, b), (0, 1));
		assert_eq!(g.edge_score(zag, b), (0, 1));
		assert_eq!(g.edge_score(braid, shield), (2, 0));
		assert_eq!(g.edge_score(a, b), (0, 0));
		for (i, t) in [(18, braid), (17, a), (20, b)] {
			g.place_tile(i, t);
		}
		assert!(g.collect_captures_for(Action::Add { bench_index: 0, node: 18 }).is_empty());
	}
}
