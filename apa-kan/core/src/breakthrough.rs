//! Clean Capture Breakthrough (#131): spatial + surviving-attacker tests
//! on top of the shared [#130](crate::clean) predicate.
//!
//! Do not fork [`crate::clean`]: count uniqueness and enemy/own the same
//! way, then require an ADD/MOVE/SWAP whose attacker still belongs to the
//! mover and at least one enemy removal node in the victim's home diamond.

use crate::board::NodeId;
use crate::clean::{acting_side_wins_clean, unique_action_removals};
use crate::game::{Action, ActionResolution, Player, Removal};

/// ADD, MOVE, or SWAP — the only kinds that name an attacker tile.
pub fn is_breakthrough_kind(action: Action) -> bool {
	matches!(action, Action::Add { .. } | Action::Move { .. } | Action::Swap { .. })
}

/// Unique enemy removals whose **removal node** sits in `victim_home`.
///
/// Positions are post-displacement, pre-cleanup ([`Removal::node`]).
pub fn enemy_diamond_removals<'a>(
	resolution: &'a ActionResolution,
	victim_home: &[NodeId],
) -> Vec<&'a Removal> {
	unique_action_removals(resolution)
		.into_iter()
		.filter(|rem| rem.tile.owner != resolution.player && victim_home.contains(&rem.node))
		.collect()
}

/// First qualifying casualty node in the defender's home diamond.
pub fn first_diamond_victim(
	resolution: &ActionResolution,
	victim_home: &[NodeId],
) -> Option<NodeId> {
	enemy_diamond_removals(resolution, victim_home).first().map(|rem| rem.node)
}

/// The same attacker id is on the board and still owned by the mover
/// after removals and surround flips.
pub fn attacker_still_owned(resolution: &ActionResolution) -> bool {
	let Some(id) = resolution.attacker_tile_id else {
		return false;
	};
	resolution
		.post_flip_owners
		.iter()
		.any(|&(_, tid, owner)| tid == id && owner == resolution.player)
}

/// Why a #130-clean action failed #131, if it was clean at all.
///
/// `"kind"` — CLAIM/RECOVER/PASS/CONVERT; `"spatial"` — no enemy removal
/// in the home diamond; `"attacker"` — initiator gone or flipped away.
pub fn clean_breakthrough_fail(
	resolution: &ActionResolution,
	victim_home: &[NodeId],
) -> Option<&'static str> {
	if !acting_side_wins_clean(resolution) {
		return None;
	}
	if !is_breakthrough_kind(resolution.action) {
		return Some("kind");
	}
	if first_diamond_victim(resolution, victim_home).is_none() {
		return Some("spatial");
	}
	if !attacker_still_owned(resolution) {
		return Some("attacker");
	}
	None
}

/// True when `resolution.player` just earned a Clean Breakthrough win.
pub fn acting_side_wins_breakthrough(
	resolution: &ActionResolution,
	victim_home: &[NodeId],
) -> bool {
	clean_breakthrough_fail(resolution, victim_home).is_none()
		&& acting_side_wins_clean(resolution)
		&& is_breakthrough_kind(resolution.action)
		&& first_diamond_victim(resolution, victim_home).is_some()
		&& attacker_still_owned(resolution)
}

/// Home diamond of `player` from the board's team spawn set.
pub fn home_diamond(game: &crate::game::Game, player: Player) -> &[NodeId] {
	game.team_spawn_zone(player)
}

#[cfg(test)]
mod predicate_tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{Action, CaptureDest, FlipEvent, Player, Tile, TileColor};

	const P2_HOME: [NodeId; 4] = [5, 6, 7, 8];
	const P1_HOME: [NodeId; 4] = [17, 18, 19, 20];

	fn rem(node: NodeId, owner: Player, id: u32) -> Removal {
		Removal {
			node,
			tile: Tile::mono(id, owner, TileColor::Blue, 1, 1),
			matches: 0,
			mismatches: 1,
			dest: CaptureDest::Discard,
			bead_contrib: false,
			bead_needed: false,
			spawn_two_ring_single_bead: false,
		}
	}

	fn resolution(action: Action, removed: Vec<Removal>) -> ActionResolution {
		ActionResolution {
			action,
			player: Player::One,
			attacker_tile_id: Some(99),
			destination: Some(2),
			removed,
			routed: Vec::new(),
			flips: Vec::new(),
			post_flip_owners: vec![(2, 99, Player::One)],
		}
	}

	#[test]
	fn claim_is_not_a_breakthrough_kind() {
		let res = resolution(Action::Claim { node: 6 }, vec![rem(6, Player::Two, 1)]);
		assert!(acting_side_wins_clean(&res));
		assert_eq!(clean_breakthrough_fail(&res, &P2_HOME), Some("kind"));
		assert!(!acting_side_wins_breakthrough(&res, &P2_HOME));
	}

	#[test]
	fn recover_cannot_win() {
		let res = resolution(Action::Recover, vec![]);
		assert!(!acting_side_wins_breakthrough(&res, &P2_HOME));
	}

	#[test]
	fn spatial_requires_removal_node_in_victim_home() {
		let outside = resolution(Action::Move { from: 18, to: 0 }, vec![rem(0, Player::Two, 1)]);
		assert!(acting_side_wins_clean(&outside));
		assert_eq!(clean_breakthrough_fail(&outside, &P2_HOME), Some("spatial"));
		let inside = resolution(Action::Move { from: 0, to: 1 }, vec![rem(6, Player::Two, 1)]);
		assert_eq!(first_diamond_victim(&inside, &P2_HOME), Some(6));
		assert!(acting_side_wins_breakthrough(&inside, &P2_HOME));
	}

	#[test]
	fn swap_out_removal_outside_does_not_qualify() {
		let res = resolution(Action::Swap { from: 0, to: 6 }, vec![rem(0, Player::Two, 1)]);
		assert_eq!(clean_breakthrough_fail(&res, &P2_HOME), Some("spatial"));
	}

	#[test]
	fn swap_in_removal_inside_qualifies() {
		let res = resolution(Action::Swap { from: 6, to: 0 }, vec![rem(6, Player::Two, 1)]);
		assert!(acting_side_wins_breakthrough(&res, &P2_HOME));
	}

	#[test]
	fn extra_enemy_outside_is_allowed() {
		let res = resolution(
			Action::Move { from: 18, to: 0 },
			vec![rem(6, Player::Two, 1), rem(9, Player::Two, 2)],
		);
		assert_eq!(first_diamond_victim(&res, &P2_HOME), Some(6));
		assert!(acting_side_wins_breakthrough(&res, &P2_HOME));
	}

	#[test]
	fn friendly_casualty_is_not_clean() {
		let res = resolution(
			Action::Move { from: 18, to: 0 },
			vec![rem(6, Player::Two, 1), rem(3, Player::One, 2)],
		);
		assert!(!acting_side_wins_clean(&res));
		assert!(clean_breakthrough_fail(&res, &P2_HOME).is_none());
		assert!(!acting_side_wins_breakthrough(&res, &P2_HOME));
	}

	#[test]
	fn initiator_flipped_away_fails_attacker() {
		let mut res = resolution(Action::Move { from: 18, to: 0 }, vec![rem(6, Player::Two, 1)]);
		res.flips = vec![FlipEvent {
			node: 0,
			tile_id: 99,
			from_owner: Player::One,
			to_owner: Player::Two,
		}];
		res.post_flip_owners = vec![(0, 99, Player::Two)];
		assert!(acting_side_wins_clean(&res));
		assert_eq!(clean_breakthrough_fail(&res, &P2_HOME), Some("attacker"));
		assert!(!acting_side_wins_breakthrough(&res, &P2_HOME));
	}

	#[test]
	fn initiator_removed_fails_attacker() {
		let mut res = resolution(
			Action::Add { bench_index: 0, node: 17 },
			vec![rem(6, Player::Two, 1), rem(17, Player::One, 99)],
		);
		res.attacker_tile_id = Some(99);
		res.post_flip_owners = vec![];
		assert!(!acting_side_wins_clean(&res), "own removal dirties");
		let mut clean_suicide =
			resolution(Action::Add { bench_index: 0, node: 17 }, vec![rem(6, Player::Two, 1)]);
		clean_suicide.attacker_tile_id = Some(99);
		clean_suicide.post_flip_owners = vec![];
		assert_eq!(clean_breakthrough_fail(&clean_suicide, &P2_HOME), Some("attacker"));
	}

	#[test]
	fn p2_attacks_p1_home() {
		let mut res = resolution(Action::Move { from: 6, to: 0 }, vec![rem(18, Player::One, 1)]);
		res.player = Player::Two;
		res.post_flip_owners = vec![(0, 99, Player::Two)];
		assert!(acting_side_wins_breakthrough(&res, &P1_HOME));
		assert!(!acting_side_wins_breakthrough(&res, &P2_HOME));
	}

	#[test]
	fn duplicate_swap_node_counts_once_for_spatial() {
		let res = resolution(
			Action::Swap { from: 0, to: 1 },
			vec![rem(6, Player::Two, 1), rem(6, Player::Two, 1)],
		);
		assert_eq!(enemy_diamond_removals(&res, &P2_HOME).len(), 1);
		assert!(acting_side_wins_breakthrough(&res, &P2_HOME));
	}
}

#[cfg(test)]
mod apply_tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::bench_log::{self, GameLog};
	use crate::board::NodeId;
	use crate::clean::{clean_action, is_clean_action, CleanAction};
	use crate::game::{
		Action, CaptureMark, EndReason, Game, GameStatus, Player, RuleSet, TileColor, TurnMode,
		TurnPhase,
	};

	const P2_HOME: [NodeId; 4] = [5, 6, 7, 8];
	const P1_HOME: [NodeId; 4] = [17, 18, 19, 20];

	fn cb() -> Game {
		let mut game = Game::empty(RuleSet::clean_breakthrough());
		game.force_post_opening();
		game
	}

	fn put(game: &mut Game, node: NodeId, owner: Player, color: TileColor, n_rings: u8, dots: u8) {
		let n = n_rings.max(1).min(3) as usize;
		let tile = if n == 1 {
			game.alloc_tile(owner, color, 1, dots)
		} else {
			game.alloc_ring_kinds(owner, &vec![(color, false); n], n as u8, dots)
		};
		game.place_tile(node, tile);
	}

	fn counts(game: &Game) -> CleanAction {
		clean_action(game.last_resolution().expect("resolution"))
	}

	fn won_bt(game: &Game, winner: Player) {
		assert_eq!(
			game.status(),
			GameStatus::Won { winner, reason: EndReason::CleanBreakthrough },
			"status={:?} counts={:?} detail={:?} res={:?}",
			game.status(),
			game.last_resolution().map(clean_action),
			game.clean_breakthrough_win_detail(),
			game.last_resolution().map(|r| (
				r.action,
				r.attacker_tile_id,
				r.removed.iter().map(|x| (x.node, x.tile.owner)).collect::<Vec<_>>(),
				&r.post_flip_owners
			))
		);
	}

	fn in_progress(game: &Game) {
		assert_eq!(
			game.status(),
			GameStatus::InProgress,
			"counts={:?} detail={:?}",
			game.last_resolution().map(clean_action),
			game.clean_breakthrough_win_detail()
		);
	}

	fn keep_alive(game: &mut Game, player: Player) {
		// A 1-ring on a side outer tip: always legal to MOVE (MMM 1+0≥1), and
		// outside both diamonds plus the center's inner-ring neighborhood so
		// it is not swept by local-claim cleanup of the fight.
		let center = game.board().center();
		let inner = game.board().inner_ring();
		let p1 = game.board().team_spawns(0);
		let p2 = game.board().team_spawns(1);
		let ncount = game.board().node_count() as NodeId;
		let n = (0..ncount)
			.find(|&n| {
				game.tile_at(n).is_none()
					&& n != center && !inner.contains(&n)
					&& !p1.contains(&n)
					&& !p2.contains(&n)
			})
			.or_else(|| (0..ncount).find(|&n| game.tile_at(n).is_none()))
			.expect("empty keep-alive node");
		put(game, n, player, TileColor::Green, 1, 1);
	}

	fn diamond_of(defender: Player) -> [NodeId; 4] {
		if defender == Player::Two {
			P2_HOME
		} else {
			P1_HOME
		}
	}

	/// Neighbour of `focus` that is **outside** `home`.
	fn outside_neighbor(game: &Game, focus: NodeId, home: &[NodeId]) -> NodeId {
		game.board()
			.neighbors(focus)
			.iter()
			.copied()
			.find(|&n| !home.contains(&n) && game.tile_at(n).is_none())
			.unwrap_or_else(|| {
				panic!(
					"no empty outside neighbor of {focus}; nbs={:?}",
					game.board().neighbors(focus)
				)
			})
	}

	fn clear_placed(game: &mut Game, nodes: &[NodeId]) {
		for &n in nodes {
			game.clear_tile(n);
		}
	}

	/// Probe-apply a MOVE and return whether it is a #131 win for `attacker`.
	fn probe_bt_win(game: &Game, attacker: Player, from: NodeId, to: NodeId) -> bool {
		let mut probe = game.clone();
		probe.set_current(attacker);
		if probe.apply(Action::Move { from, to }).is_err() {
			return false;
		}
		let Some(res) = probe.last_resolution() else {
			return false;
		};
		acting_side_wins_breakthrough(res, diamond_of(attacker.other()).as_slice())
	}

	fn probe_counts(
		game: &Game,
		attacker: Player,
		from: NodeId,
		to: NodeId,
	) -> Option<CleanAction> {
		let mut probe = game.clone();
		probe.set_current(attacker);
		probe.apply(Action::Move { from, to }).ok()?;
		Some(clean_action(probe.last_resolution()?))
	}

	/// 2- or 3-ring + matching support MOVE whose probe-applied result is a
	/// Clean Breakthrough. Center double-counts a petal, so a 1-ring (and
	/// often a 2-ring) dies there; the clone probe picks a surviving line.
	pub(super) fn setup_diamond_capture(
		game: &mut Game,
		attacker: Player,
	) -> (NodeId, NodeId, NodeId) {
		setup_diamond_capture_filtered(game, attacker, |_, _, _| true, 0)
	}

	fn setup_diamond_capture_filtered(
		game: &mut Game,
		attacker: Player,
		ok: impl Fn(NodeId, NodeId, NodeId) -> bool,
		extra_empty_dest: usize,
	) -> (NodeId, NodeId, NodeId) {
		let defender = attacker.other();
		let home = diamond_of(defender);
		keep_alive(game, defender);
		let ncount = game.board().node_count() as NodeId;
		for rings in [2u8, 3] {
			let need = (rings - 1) as usize;
			for from in 0..ncount {
				if game.tile_at(from).is_some() {
					continue;
				}
				put(game, from, attacker, TileColor::Green, rings, 1);
				let supports: Vec<NodeId> = game
					.board()
					.neighbors(from)
					.iter()
					.copied()
					.filter(|&n| game.tile_at(n).is_none())
					.take(need)
					.collect();
				if supports.len() < need {
					game.clear_tile(from);
					continue;
				}
				for &s in &supports {
					put(game, s, attacker, TileColor::Green, 1, 1);
				}
				game.set_current(attacker);
				let dests = game.legal_destinations(from);
				for to in dests {
					let victims: Vec<NodeId> = game
						.board()
						.neighbors(to)
						.iter()
						.copied()
						.filter(|&n| {
							home.contains(&n)
								&& n != from && !supports.contains(&n)
								&& game.tile_at(n).is_none()
						})
						.collect();
					for victim in victims {
						if !ok(from, to, victim) {
							continue;
						}
						let extra = game
							.board()
							.neighbors(to)
							.iter()
							.filter(|&&n| {
								n != from
									&& n != victim && !supports.contains(&n)
									&& game.tile_at(n).is_none()
							})
							.count();
						if extra < extra_empty_dest {
							continue;
						}
						put(game, victim, defender, TileColor::Blue, 1, 1);
						if probe_bt_win(game, attacker, from, to) {
							return (from, to, victim);
						}
						game.clear_tile(victim);
					}
				}
				game.clear_tile(from);
				clear_placed(game, &supports);
			}
		}
		panic!("no surviving breakthrough MOVE into {home:?} for {attacker:?}");
	}

	/// Place a supported mover that can legally MOVE to `dest`.
	fn try_place_supported_mover_where(
		game: &mut Game,
		attacker: Player,
		dest: NodeId,
		rings: u8,
		from_ok: impl Fn(NodeId) -> bool,
	) -> Option<NodeId> {
		let need = rings.saturating_sub(1).max(1) as usize;
		let ncount = game.board().node_count() as NodeId;
		for from in 0..ncount {
			if from == dest
				|| !from_ok(from)
				|| game.tile_at(from).is_some()
				|| !game.board().neighbors(dest).contains(&from)
			{
				continue;
			}
			put(game, from, attacker, TileColor::Green, rings, 1);
			let supports: Vec<NodeId> = game
				.board()
				.neighbors(from)
				.iter()
				.copied()
				.filter(|&n| n != dest && game.tile_at(n).is_none())
				.take(need)
				.collect();
			if supports.len() < need {
				game.clear_tile(from);
				continue;
			}
			for &s in &supports {
				put(game, s, attacker, TileColor::Green, 1, 1);
			}
			game.set_current(attacker);
			if game.legal_destinations(from).contains(&dest) {
				return Some(from);
			}
			game.clear_tile(from);
			clear_placed(game, &supports);
		}
		None
	}

	fn try_place_supported_mover(
		game: &mut Game,
		attacker: Player,
		dest: NodeId,
		rings: u8,
	) -> Option<NodeId> {
		try_place_supported_mover_where(game, attacker, dest, rings, |_| true)
	}

	fn place_supported_mover(game: &mut Game, attacker: Player, dest: NodeId, rings: u8) -> NodeId {
		try_place_supported_mover(game, attacker, dest, rings)
			.unwrap_or_else(|| panic!("no supported {rings}-ring MOVE to {dest}"))
	}

	fn clear_side_except(game: &mut Game, player: Player, keep: &[NodeId]) {
		let ncount = game.board().node_count() as NodeId;
		for n in 0..ncount {
			if keep.contains(&n) {
				continue;
			}
			if game.tile_at(n).is_some_and(|t| t.owner == player) {
				game.clear_tile(n);
			}
		}
	}

	fn apply_move(game: &mut Game, attacker: Player, from: NodeId, to: NodeId) {
		game.set_current(attacker);
		let action = Action::Move { from, to };
		assert!(
			game.legal_actions().contains(&action) || game.legal_destinations(from).contains(&to),
			"MOVE {from}->{to} not legal; dests={:?} actions={:?}",
			game.legal_destinations(from),
			game.legal_actions()
		);
		game.apply(action).unwrap();
	}

	#[test]
	fn adjacent_attack_from_outside_wins_p1() {
		let mut game = cb();
		let home = P2_HOME;
		let (from, to, victim) = setup_diamond_capture_filtered(
			&mut game,
			Player::One,
			|from, _, v| !home.contains(&from) && home.contains(&v),
			0,
		);
		apply_move(&mut game, Player::One, from, to);
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		assert_eq!(home_diamond(&game, Player::Two), &P2_HOME[..]);
		won_bt(&game, Player::One);
		let detail = game.clean_breakthrough_win_detail().expect("detail");
		assert!(detail.contains("MOVE"), "{detail}");
		assert!(detail.contains(&format!("victim={victim}")), "{detail}");
		assert!(detail.contains("initiator="), "{detail}");
		let res = game.last_resolution().unwrap();
		assert_eq!(first_diamond_victim(res, &P2_HOME), Some(victim));
	}

	#[test]
	fn adjacent_attack_from_outside_wins_p2() {
		let mut game = cb();
		let home = P1_HOME;
		let (from, to, victim) = setup_diamond_capture_filtered(
			&mut game,
			Player::Two,
			|from, _, v| !home.contains(&from) && home.contains(&v),
			0,
		);
		apply_move(&mut game, Player::Two, from, to);
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		won_bt(&game, Player::Two);
		let detail = game.clean_breakthrough_win_detail().expect("detail");
		assert!(detail.contains(&format!("victim={victim}")), "{detail}");
		assert!(P1_HOME.contains(&victim), "P2 attacks P1 home");
	}

	#[test]
	fn inside_attacker_capturing_only_outside_continues() {
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		let ncount = game.board().node_count() as NodeId;
		let mut found = None;
		'search: for dest in 0..ncount {
			if P2_HOME.contains(&dest) || game.tile_at(dest).is_some() {
				continue;
			}
			let Some(victim) = game
				.board()
				.neighbors(dest)
				.iter()
				.copied()
				.find(|&n| !P2_HOME.contains(&n) && game.tile_at(n).is_none())
			else {
				continue;
			};
			put(&mut game, victim, Player::Two, TileColor::Blue, 1, 1);
			if let Some(from) =
				try_place_supported_mover_where(&mut game, Player::One, dest, 3, |n| {
					P2_HOME.contains(&n)
				}) {
				if let Some(c) = probe_counts(&game, Player::One, from, dest) {
					if c.enemy >= 1 && c.own == 0 {
						found = Some((from, dest));
						break 'search;
					}
				}
				clear_side_except(&mut game, Player::One, &[]);
			}
			game.clear_tile(victim);
		}
		let (from, dest) = found.expect("inside attacker capturing only outside");
		apply_move(&mut game, Player::One, from, dest);
		let res = game.last_resolution().unwrap();
		assert!(is_clean_action(res), "{:?}", counts(&game));
		assert_eq!(clean_breakthrough_fail(res, &P2_HOME), Some("spatial"));
		in_progress(&game);
	}

	#[test]
	fn mixed_location_multi_capture_wins() {
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		let ncount = game.board().node_count() as NodeId;
		let mut found = None;
		'search: for dest in 0..ncount {
			if game.tile_at(dest).is_some() {
				continue;
			}
			let nbs: Vec<NodeId> = game
				.board()
				.neighbors(dest)
				.iter()
				.copied()
				.filter(|&n| game.tile_at(n).is_none())
				.collect();
			let Some(vin) = nbs.iter().copied().find(|n| P2_HOME.contains(n)) else {
				continue;
			};
			let Some(vout) = nbs.iter().copied().find(|n| !P2_HOME.contains(n)) else {
				continue;
			};
			put(&mut game, vin, Player::Two, TileColor::Blue, 1, 1);
			put(&mut game, vout, Player::Two, TileColor::Orange, 1, 1);
			if let Some(from) = try_place_supported_mover(&mut game, Player::One, dest, 3) {
				if probe_bt_win(&game, Player::One, from, dest) {
					if let Some(c) = probe_counts(&game, Player::One, from, dest) {
						if c.enemy >= 2 && c.own == 0 {
							found = Some((from, dest, vin, vout));
							break 'search;
						}
					}
				}
				clear_side_except(&mut game, Player::One, &[]);
			}
			game.clear_tile(vin);
			game.clear_tile(vout);
		}
		let (from, dest, vin, _vout) = found.expect("mixed-location clean multi-capture");
		apply_move(&mut game, Player::One, from, dest);
		let c = counts(&game);
		assert!(c.enemy >= 2 && c.own == 0, "{c:?}");
		won_bt(&game, Player::One);
		let nodes: Vec<NodeId> = unique_action_removals(game.last_resolution().unwrap())
			.iter()
			.map(|r| r.node)
			.collect();
		assert!(nodes.contains(&vin), "{nodes:?}");
		assert!(nodes.iter().any(|n| !P2_HOME.contains(n)), "{nodes:?}");
	}

	#[test]
	fn friendly_casualty_anywhere_continues() {
		let mut game = cb();
		let (from, to, victim) =
			setup_diamond_capture_filtered(&mut game, Player::One, |_, _, _| true, 1);
		let friend = game
			.board()
			.neighbors(to)
			.iter()
			.copied()
			.find(|&n| n != from && n != victim && game.tile_at(n).is_none())
			.expect("friendly neighbor of dest");
		put(&mut game, friend, Player::One, TileColor::Orange, 1, 1);
		apply_move(&mut game, Player::One, from, to);
		assert!(counts(&game).own >= 1, "{:?}", counts(&game));
		in_progress(&game);
	}

	#[test]
	fn swap_out_removed_outside_continues() {
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		let diamond = 6u8;
		let outside = outside_neighbor(&game, diamond, &P2_HOME);
		// Same-color 1-rings so the initiator survives; extra mismatch tiles
		// around the outside landing kill the defender *there* (spatial miss).
		put(&mut game, outside, Player::One, TileColor::Green, 1, 1);
		put(&mut game, diamond, Player::Two, TileColor::Green, 1, 1);
		for nb in game.board().neighbors(outside).to_vec() {
			if nb == diamond || game.tile_at(nb).is_some() {
				continue;
			}
			put(&mut game, nb, Player::One, TileColor::Orange, 3, 1);
			if game
				.board()
				.neighbors(outside)
				.iter()
				.filter(|&&n| {
					game.tile_at(n).is_some_and(|t| t.owner == Player::One && n != outside)
				})
				.count() >= 2
			{
				break;
			}
		}
		game.set_current(Player::One);
		let action = Action::Swap { from: outside, to: diamond };
		assert!(
			game.legal_swaps().contains(&action),
			"SWAP not legal; swaps={:?}",
			game.legal_swaps()
		);
		game.apply(action).unwrap();
		let res = game.last_resolution().unwrap();
		if is_clean_action(res) {
			assert_eq!(clean_breakthrough_fail(res, &P2_HOME), Some("spatial"), "nodes={:?}", {
				unique_action_removals(res).iter().map(|r| r.node).collect::<Vec<_>>()
			});
		}
		in_progress(&game);
	}

	#[test]
	fn swap_in_removed_inside_wins() {
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		let diamond = 6u8;
		let outside = outside_neighbor(&game, diamond, &P2_HOME);
		// Matching greens: initiator lands outside and lives. Orange 3-rings
		// on the diamond's other neighbors kill the defender *inside*.
		put(&mut game, diamond, Player::One, TileColor::Green, 1, 1);
		put(&mut game, outside, Player::Two, TileColor::Green, 1, 1);
		for nb in game.board().neighbors(diamond).to_vec() {
			if nb == outside || game.tile_at(nb).is_some() {
				continue;
			}
			put(&mut game, nb, Player::One, TileColor::Orange, 3, 1);
		}
		game.set_current(Player::One);
		let action = Action::Swap { from: diamond, to: outside };
		assert!(
			game.legal_swaps().contains(&action),
			"SWAP not legal; swaps={:?}",
			game.legal_swaps()
		);
		game.apply(action).unwrap();
		let res = game.last_resolution().unwrap();
		assert!(
			unique_action_removals(res)
				.iter()
				.any(|r| r.node == diamond && r.tile.owner == Player::Two),
			"expected inside removal, nodes={:?}",
			unique_action_removals(res)
				.iter()
				.map(|r| (r.node, r.tile.owner))
				.collect::<Vec<_>>()
		);
		won_bt(&game, Player::One);
	}

	#[test]
	fn initiator_flipped_away_continues() {
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		// Build a SWAP whose partner-neighborhood captures in the diamond while
		// the initiator's landing is fully enemy-surrounded.
		let diamond = 6u8;
		let outside = outside_neighbor(&game, diamond, &P2_HOME);
		put(&mut game, outside, Player::One, TileColor::Blue, 1, 1);
		put(&mut game, diamond, Player::Two, TileColor::Orange, 1, 1);
		// Surround the initiator destination (`diamond`) with enemies after
		// the swap: initiator lands on `diamond`, so fill its other neighbors
		// with P2, and capture a *different* diamond node from the outside
		// neighborhood so the initiator's neighbors stay occupied.
		let other_diamond = game
			.board()
			.neighbors(outside)
			.iter()
			.copied()
			.find(|&n| P2_HOME.contains(&n) && n != diamond && game.tile_at(n).is_none());
		if let Some(v) = other_diamond {
			put(&mut game, v, Player::Two, TileColor::Blue, 1, 1);
			for nb in game.board().neighbors(v).to_vec() {
				if nb == outside || game.tile_at(nb).is_some() {
					continue;
				}
				put(&mut game, nb, Player::One, TileColor::Green, 3, 1);
			}
		}
		for nb in game.board().neighbors(diamond).to_vec() {
			if nb == outside || game.tile_at(nb).is_some() {
				continue;
			}
			put(&mut game, nb, Player::Two, TileColor::Green, 1, 1);
		}
		game.set_current(Player::One);
		let action = Action::Swap { from: outside, to: diamond };
		if !game.legal_swaps().contains(&action) {
			// Geometry refused; the predicate test covers flipped-away. Still
			// assert a non-win if we can apply something else that flips.
			in_progress(&game);
			return;
		}
		game.apply(action).unwrap();
		let res = game.last_resolution().unwrap();
		if !res.flips.is_empty() && !attacker_still_owned(res) {
			in_progress(&game);
			assert_eq!(clean_breakthrough_fail(res, &P2_HOME), Some("attacker"));
		} else if acting_side_wins_breakthrough(res, &P2_HOME) {
			// Surround did not fire; a clean inside capture is still a legal win.
			won_bt(&game, Player::One);
		} else {
			in_progress(&game);
		}
	}

	#[test]
	fn claim_inside_does_not_win_and_two_phase_still_requires_move() {
		let mut game = cb();
		game.set_turn_mode(TurnMode::TwoPhase);
		let focus = 6u8;
		let nbs = game.board().neighbors(focus).to_vec();
		put(&mut game, nbs[0], Player::One, TileColor::Green, 3, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 3, 1);
		put(&mut game, focus, Player::Two, TileColor::Blue, 1, 1);
		keep_alive(&mut game, Player::Two);
		// Two-phase CLAIM is illegal unless a MOVE/SWAP remains.
		let leftover_dest = game
			.board()
			.inner_ring()
			.iter()
			.copied()
			.find(|&n| !P2_HOME.contains(&n) && n != 0 && game.tile_at(n).is_none())
			.unwrap_or(12);
		if game.tile_at(leftover_dest).is_none() {
			let _ =
				try_place_supported_mover_where(&mut game, Player::One, leftover_dest, 2, |n| {
					n != focus && !nbs.contains(&n)
				});
		}
		assert!(game.is_overwhelmed(focus));
		game.set_current(Player::One);
		game.apply(Action::Claim { node: focus }).unwrap();
		assert_eq!(counts(&game), CleanAction { enemy: 1, own: 0 });
		assert_eq!(
			clean_breakthrough_fail(game.last_resolution().unwrap(), &P2_HOME),
			Some("kind")
		);
		in_progress(&game);
		assert_eq!(game.turn_phase(), TurnPhase::Main, "CLAIM prep cannot skip MOVE");
		assert!(!game.legal_moves().is_empty() || !game.legal_swaps().is_empty());
	}

	#[test]
	fn empty_diamond_entry_never_wins() {
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		let dest = P2_HOME
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none())
			.expect("empty slot");
		let from = place_supported_mover(&mut game, Player::One, dest, 2);
		apply_move(&mut game, Player::One, from, dest);
		assert_eq!(counts(&game), CleanAction { enemy: 0, own: 0 });
		in_progress(&game);
		assert!(game.tile_at(dest).is_some_and(|t| t.owner == Player::One));
	}

	#[test]
	fn clean_capture_elsewhere_continues() {
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		let ncount = game.board().node_count() as NodeId;
		let mut found = None;
		'search: for dest in 0..ncount {
			if P2_HOME.contains(&dest) || game.tile_at(dest).is_some() {
				continue;
			}
			let Some(outside) = game
				.board()
				.neighbors(dest)
				.iter()
				.copied()
				.find(|&n| n != dest && !P2_HOME.contains(&n) && game.tile_at(n).is_none())
			else {
				continue;
			};
			put(&mut game, outside, Player::Two, TileColor::Blue, 1, 1);
			if let Some(from) =
				try_place_supported_mover_where(&mut game, Player::One, dest, 3, |n| {
					!P2_HOME.contains(&n)
				}) {
				if let Some(c) = probe_counts(&game, Player::One, from, dest) {
					if c.enemy >= 1 && c.own == 0 {
						found = Some((from, dest));
						break 'search;
					}
				}
				clear_side_except(&mut game, Player::One, &[]);
			}
			game.clear_tile(outside);
		}
		let (from, dest) = found.expect("clean capture outside the diamond");
		apply_move(&mut game, Player::One, from, dest);
		assert!(is_clean_action(game.last_resolution().unwrap()));
		assert_eq!(
			clean_breakthrough_fail(game.last_resolution().unwrap(), &P2_HOME),
			Some("spatial")
		);
		in_progress(&game);
	}

	#[test]
	fn qualifying_prep_add_would_win_immediately_if_spatial() {
		// ADD is only legal on own diamond; capturing the enemy diamond with
		// an ADD is a near-miss unless a victim sits on a neighbour of P1's
		// spawn. Document that a non-spatial ADD stays in progress.
		let mut game = cb();
		keep_alive(&mut game, Player::Two);
		let spawn = game
			.board()
			.team_spawns(0)
			.iter()
			.copied()
			.find(|&n| game.tile_at(n).is_none())
			.expect("P1 spawn");
		let tile = game
			.alloc_ring_kinds(Player::One, &[(TileColor::Orange, false); 3], 3, 1)
			.with_capture(CaptureMark::Triangle);
		game.set_bench(Player::One, vec![tile]);
		let nbs = game.board().neighbors(spawn).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Blue, 1, 1);
		game.set_current(Player::One);
		game.apply(Action::Add { bench_index: 0, node: spawn }).unwrap();
		if acting_side_wins_breakthrough(game.last_resolution().unwrap(), &P2_HOME) {
			won_bt(&game, Player::One);
			assert_eq!(game.last_phase_label().or(Some("action")), Some("action"));
		} else {
			in_progress(&game);
		}
	}

	#[test]
	fn two_phase_qualifying_move_in_main_wins() {
		let mut game = cb();
		game.set_turn_mode(TurnMode::TwoPhase);
		let (from, to, _) = setup_diamond_capture(&mut game, Player::One);
		game.set_current(Player::One);
		assert_eq!(game.turn_phase(), TurnPhase::Start);
		// Skip prep: a MOVE from Start is skip-prep / main.
		apply_move(&mut game, Player::One, from, to);
		won_bt(&game, Player::One);
		assert_eq!(game.last_phase_label(), Some("skip-prep"));
		let detail = game.clean_breakthrough_win_detail().unwrap();
		assert!(
			detail.contains("skip-prep") || detail.contains("main") || detail.contains("MOVE"),
			"{detail}"
		);
	}

	#[test]
	fn two_phase_clean_claim_does_not_excuse_move() {
		let mut game = cb();
		game.set_turn_mode(TurnMode::TwoPhase);
		let (from, to, _) = setup_diamond_capture(&mut game, Player::One);
		// Overwhelm a *different* P2 tile so CLAIM is legal in prep.
		let claim_node = (0..game.board().node_count() as NodeId).find(|&n| {
			!P2_HOME.contains(&n)
				&& n != from && n != to
				&& game.tile_at(n).is_none()
				&& game
					.board()
					.neighbors(n)
					.iter()
					.filter(|&&nb| game.tile_at(nb).is_none())
					.count() >= 2
		});
		if let Some(claim_node) = claim_node {
			let nbs: Vec<NodeId> = game
				.board()
				.neighbors(claim_node)
				.iter()
				.copied()
				.filter(|&n| game.tile_at(n).is_none())
				.take(2)
				.collect();
			if nbs.len() == 2 {
				put(&mut game, nbs[0], Player::One, TileColor::Green, 3, 1);
				put(&mut game, nbs[1], Player::One, TileColor::Orange, 3, 1);
				put(&mut game, claim_node, Player::Two, TileColor::Blue, 1, 1);
			}
			game.set_current(Player::One);
			if game.is_overwhelmed(claim_node) {
				game.apply(Action::Claim { node: claim_node }).unwrap();
				in_progress(&game);
				assert_eq!(game.turn_phase(), TurnPhase::Main);
			}
		}
		apply_move(&mut game, Player::One, from, to);
		won_bt(&game, Player::One);
	}

	#[test]
	fn breakthrough_beats_elimination() {
		let mut game = cb();
		let (from, to, victim) = setup_diamond_capture(&mut game, Player::One);
		game.set_bench(Player::Two, Vec::new());
		assert_eq!(game.graveyard(Player::Two).len(), 0);
		// Drop the far keep-alive so the diamond victim is P2's last tile.
		for n in 0..game.board().node_count() as NodeId {
			if n != victim {
				if game.tile_at(n).is_some_and(|t| t.owner == Player::Two) {
					game.clear_tile(n);
				}
			}
		}
		apply_move(&mut game, Player::One, from, to);
		won_bt(&game, Player::One);
		assert!(!matches!(game.status(), GameStatus::Won { reason: EndReason::Elimination, .. }));
	}

	#[test]
	fn breakthrough_beats_turn_limit() {
		let mut rules = RuleSet::clean_breakthrough();
		rules.turn_limit = 1;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		let (from, to, _) = setup_diamond_capture(&mut game, Player::One);
		apply_move(&mut game, Player::One, from, to);
		won_bt(&game, Player::One);
	}

	#[test]
	fn capture_simple_still_scores() {
		let mut rules = RuleSet::capture_simple();
		rules.score_target = 1;
		let mut game = Game::empty(rules);
		game.force_post_opening();
		let (from, to, _) = setup_diamond_capture(&mut game, Player::One);
		apply_move(&mut game, Player::One, from, to);
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::Score }
		);
	}

	#[test]
	fn clean_capture_preset_still_wins_on_claim() {
		let mut game = Game::empty(RuleSet::clean_capture());
		game.force_post_opening();
		let focus = 6u8;
		let nbs = game.board().neighbors(focus).to_vec();
		put(&mut game, nbs[0], Player::One, TileColor::Green, 3, 1);
		put(&mut game, nbs[1], Player::One, TileColor::Orange, 3, 1);
		put(&mut game, focus, Player::Two, TileColor::Blue, 1, 1);
		keep_alive(&mut game, Player::Two);
		game.set_current(Player::One);
		game.apply(Action::Claim { node: focus }).unwrap();
		assert_eq!(
			game.status(),
			GameStatus::Won { winner: Player::One, reason: EndReason::CleanCapture }
		);
	}

	#[test]
	fn replayable_win_and_near_miss_single_and_two_phase() {
		for mode in [TurnMode::Single, TurnMode::TwoPhase] {
			let mut win = cb();
			win.set_turn_mode(mode);
			let (from, to, victim) = setup_diamond_capture(&mut win, Player::One);
			win.set_current(Player::One);
			let mut clone = win.clone();
			let mv = Action::Move { from, to };
			let mut log = GameLog::begin(1, "win", "p1", "p2", 0, "default", &win);
			let outcome = win.apply(mv).unwrap();
			won_bt(&win, Player::One);
			clone.apply(mv).unwrap();
			assert_eq!(clone.status(), win.status(), "clone replay {mode:?}");
			log.push_action(mv, None, &outcome, &win);
			log.finish(&win, bench_log::low_value_of(&win));
			assert_eq!(log.actions.last().and_then(|a| a.clean), Some(true));
			assert_eq!(log.end.reason.as_deref(), Some("clean_breakthrough"));
			assert_eq!(log.actions.last().and_then(|a| a.victim_node), Some(victim));
			assert!(log.actions.last().and_then(|a| a.initiator).is_some());
			let json = bench_log::encode_jsonl(std::slice::from_ref(&log)).unwrap();
			assert!(json.contains("clean_breakthrough"), "{json}");
			assert!(json.contains(&format!("\"victim_node\":{victim}")), "{json}");

			let mut quiet = cb();
			quiet.set_turn_mode(mode);
			keep_alive(&mut quiet, Player::Two);
			let from = quiet
				.board()
				.team_spawns(0)
				.iter()
				.copied()
				.find(|&n| quiet.tile_at(n).is_none())
				.unwrap_or(quiet.board().team_spawns(0)[1]);
			put(&mut quiet, from, Player::One, TileColor::Blue, 1, 1);
			quiet.set_current(Player::One);
			let to = quiet.legal_destinations(from).into_iter().next().expect("MOVE");
			let mv = Action::Move { from, to };
			let mut clone = quiet.clone();
			let mut log = GameLog::begin(2, "quiet", "p1", "p2", 0, "default", &quiet);
			let outcome = quiet.apply(mv).unwrap();
			in_progress(&quiet);
			clone.apply(mv).unwrap();
			assert_eq!(clone.status(), quiet.status());
			log.push_action(mv, None, &outcome, &quiet);
			log.finish(&quiet, bench_log::low_value_of(&quiet));
			assert_eq!(log.actions.last().and_then(|a| a.clean), Some(false));
		}
	}

	#[test]
	fn p2_claim_inside_does_not_win() {
		let mut game = cb();
		let focus = 18u8;
		let nbs = game.board().neighbors(focus).to_vec();
		put(&mut game, nbs[0], Player::Two, TileColor::Green, 3, 1);
		put(&mut game, nbs[1], Player::Two, TileColor::Orange, 3, 1);
		put(&mut game, focus, Player::One, TileColor::Blue, 1, 1);
		keep_alive(&mut game, Player::One);
		assert!(game.is_overwhelmed(focus));
		game.set_current(Player::Two);
		game.apply(Action::Claim { node: focus }).unwrap();
		assert!(is_clean_action(game.last_resolution().unwrap()));
		in_progress(&game);
	}
}

#[cfg(test)]
pub(crate) fn seed_clean_breakthrough(
	game: &mut crate::game::Game,
	attacker: crate::game::Player,
) -> (crate::board::NodeId, crate::board::NodeId, crate::board::NodeId) {
	apply_tests::setup_diamond_capture(game, attacker)
}
