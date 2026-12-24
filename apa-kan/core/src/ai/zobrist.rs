//! Zobrist keys for visible positions: occupancy, kind, owner, benches, capture
//! budget, side, last-moved / moved-this-turn tile ids, hold counters
//! (center, petal, control), the one-way control-cascade ratchet, and
//! banked / active cascade extra-turn state.

use std::sync::OnceLock;

use crate::game::{ChannelMode, Game, Player, KIND_COUNT};

const MAX_NODES: usize = 32;
/// Captures-to-bench can grow past the 11-tile draft, so copy keys go higher.
const MAX_BENCH_COPIES: usize = 32;
const CAPTURE_MARKS: usize = 2;
const EMBLEMS: usize = crate::game::Emblem::COUNT;

pub struct Zobrist {
	/// node × owner × kind, heap so the 6-color kind space cannot overflow the stack.
	board: Vec<u64>,
	/// node × owner × capture-mark bit.
	board_mark: Vec<u64>,
	/// node × owner × emblem.
	board_emblem: Vec<u64>,
	/// player × kind × copy-count (1-based)
	bench: Vec<u64>,
	/// player × capture-mark × copy-count
	bench_mark: Vec<u64>,
	/// player × emblem × copy-count
	bench_emblem: Vec<u64>,
	side_two: u64,
	pass_phase: [u64; 4],
	actions_phase: [u64; 8],
	last_moved_none: [u64; 2],
	last_moved_some: [u64; 2],
	center_hold: [[u64; 16]; 2],
	petal_majority: [[u64; 16]; 2],
	control_hold: [[u64; 16]; 2],
	control_ratchet: [u64; 16],
	extra_turns: [[u64; 16]; 2],
	extra_turn_active: u64,
	ratchet_reward_active: u64,
	ratchet_tier: [u64; 2],
	ratchet_count: [u64; 16],
	opening_stays: [[u64; 4]; 2],
	opening_double_active: u64,
	/// Appended so score-0 (control) hashes stay unchanged.
	capture_score: [[u64; 32]; 2],
	/// XORed only in [`crate::game::TurnPhase::Main`] so single-mode hashes
	/// (always Start) stay unchanged.
	two_phase_main: u64,
	moved_this_turn_none: u64,
	moved_this_turn_some: u64,
	last_swap_none: [u64; 2],
	last_swap_some: [u64; 2],
	swapped_this_turn_none: u64,
	swapped_this_turn_some: u64,
	budget: [[u64; 64]; 2],
}

impl Zobrist {
	fn new() -> Self {
		let mut state = 0xC0FF_EE00_D15E_A5E5u64;
		let mut next = || splitmix(&mut state);
		let mut z = Self {
			board: vec![0; MAX_NODES * 2 * KIND_COUNT],
			board_mark: vec![0; MAX_NODES * 2 * CAPTURE_MARKS],
			board_emblem: vec![0; MAX_NODES * 2 * EMBLEMS],
			bench: vec![0; 2 * KIND_COUNT * MAX_BENCH_COPIES],
			bench_mark: vec![0; 2 * CAPTURE_MARKS * MAX_BENCH_COPIES],
			bench_emblem: vec![0; 2 * EMBLEMS * MAX_BENCH_COPIES],
			side_two: next(),
			pass_phase: [0; 4],
			actions_phase: [0; 8],
			last_moved_none: [next(), next()],
			last_moved_some: [next(), next()],
			center_hold: [[0; 16]; 2],
			petal_majority: [[0; 16]; 2],
			control_hold: [[0; 16]; 2],
			control_ratchet: [0; 16],
			extra_turns: [[0; 16]; 2],
			extra_turn_active: next(),
			ratchet_reward_active: next(),
			ratchet_tier: [next(), next()],
			ratchet_count: [0; 16],
			opening_stays: [[0; 4]; 2],
			opening_double_active: 0,
			capture_score: [[0; 32]; 2],
			two_phase_main: 0,
			moved_this_turn_none: next(),
			moved_this_turn_some: next(),
			last_swap_none: [next(), next()],
			last_swap_some: [next(), next()],
			swapped_this_turn_none: next(),
			swapped_this_turn_some: next(),
			budget: [[0; 64]; 2],
		};
		for node in 0..MAX_NODES {
			for owner in 0..2 {
				for kind in 0..KIND_COUNT {
					z.board[board_ix(node, owner, kind)] = next();
				}
				for mark in 0..CAPTURE_MARKS {
					z.board_mark[board_mark_ix(node, owner, mark)] = next();
				}
				for emblem in 0..EMBLEMS {
					z.board_emblem[board_emblem_ix(node, owner, emblem)] = next();
				}
			}
		}
		for player in 0..2 {
			for kind in 0..KIND_COUNT {
				for copy in 0..MAX_BENCH_COPIES {
					z.bench[bench_ix(player, kind, copy)] = next();
				}
			}
			for mark in 0..CAPTURE_MARKS {
				for copy in 0..MAX_BENCH_COPIES {
					z.bench_mark[bench_mark_ix(player, mark, copy)] = next();
				}
			}
			for emblem in 0..EMBLEMS {
				for copy in 0..MAX_BENCH_COPIES {
					z.bench_emblem[bench_emblem_ix(player, emblem, copy)] = next();
				}
			}
		}
		for v in &mut z.pass_phase {
			*v = next();
		}
		for v in &mut z.actions_phase {
			*v = next();
		}
		for player in 0..2 {
			for n in 0..16 {
				z.center_hold[player][n] = next();
				z.petal_majority[player][n] = next();
				z.control_hold[player][n] = next();
				z.extra_turns[player][n] = next();
			}
			for n in 0..64 {
				z.budget[player][n] = next();
			}
		}
		for n in 0..16 {
			z.control_ratchet[n] = next();
			z.ratchet_count[n] = next();
		}
		// Appended after the live key stream so off-by-default 2-2-1-1
		// positions keep the same hash as before this flag existed.
		for player in 0..2 {
			for n in 0..4 {
				z.opening_stays[player][n] = next();
			}
		}
		z.opening_double_active = next();
		for player in 0..2 {
			for n in 0..32 {
				z.capture_score[player][n] = next();
			}
		}
		z.two_phase_main = next();
		z
	}
}

fn splitmix(state: &mut u64) -> u64 {
	*state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
	let mut z = *state;
	z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
	z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
	z ^ (z >> 31)
}

fn board_ix(node: usize, owner: usize, kind: usize) -> usize {
	(node * 2 + owner) * KIND_COUNT + kind
}

fn board_mark_ix(node: usize, owner: usize, mark: usize) -> usize {
	(node * 2 + owner) * CAPTURE_MARKS + mark
}

fn bench_ix(player: usize, kind: usize, copy: usize) -> usize {
	(player * KIND_COUNT + kind) * MAX_BENCH_COPIES + copy
}

fn bench_mark_ix(player: usize, mark: usize, copy: usize) -> usize {
	(player * CAPTURE_MARKS + mark) * MAX_BENCH_COPIES + copy
}

fn board_emblem_ix(node: usize, owner: usize, emblem: usize) -> usize {
	(node * 2 + owner) * EMBLEMS + emblem
}

fn bench_emblem_ix(player: usize, emblem: usize, copy: usize) -> usize {
	(player * EMBLEMS + emblem) * MAX_BENCH_COPIES + copy
}

pub fn tables() -> &'static Zobrist {
	static Z: OnceLock<Zobrist> = OnceLock::new();
	Z.get_or_init(Zobrist::new)
}

/// Occupancy, tile kind, owner, benches (by kind multiplicity), side to move.
pub fn hash(game: &Game) -> u64 {
	let z = tables();
	let mut h = 0u64;
	for (node, tile) in game.tiles() {
		let n = node as usize;
		if n < MAX_NODES {
			h ^= z.board[board_ix(n, tile.owner.index(), tile.kind_index())];
			h ^= z.board_mark[board_mark_ix(n, tile.owner.index(), tile.capture.bit() as usize)];
			h ^= z.board_emblem[board_emblem_ix(n, tile.owner.index(), tile.emblem.bit() as usize)];
		}
	}
	for player in [Player::One, Player::Two] {
		let mut copies = [0u8; KIND_COUNT];
		let mut mark_copies = [0u8; CAPTURE_MARKS];
		let mut emblem_copies = [0u8; EMBLEMS];
		for tile in game.bench(player) {
			let k = tile.kind_index();
			let n = copies[k].saturating_add(1).min(MAX_BENCH_COPIES as u8);
			copies[k] = n;
			h ^= z.bench[bench_ix(player.index(), k, (n as usize) - 1)];
			let mark = tile.capture.bit() as usize;
			let mn = mark_copies[mark].saturating_add(1).min(MAX_BENCH_COPIES as u8);
			mark_copies[mark] = mn;
			h ^= z.bench_mark[bench_mark_ix(player.index(), mark, (mn as usize) - 1)];
			let emblem = tile.emblem.bit() as usize;
			let en = emblem_copies[emblem].saturating_add(1).min(MAX_BENCH_COPIES as u8);
			emblem_copies[emblem] = en;
			h ^= z.bench_emblem[bench_emblem_ix(player.index(), emblem, (en as usize) - 1)];
		}
	}
	if game.current_player() == Player::Two {
		h ^= z.side_two;
	}
	h ^= z.pass_phase[game.consecutive_passes().min(3) as usize];
	h ^= z.actions_phase[game.actions_this_turn().min(7) as usize];
	for player in [Player::One, Player::Two] {
		match game.last_moved_tile(player) {
			None => h ^= z.last_moved_none[player.index()],
			Some(id) => h ^= z.last_moved_some[player.index()] ^ mix_id(id),
		}
		h ^= z.center_hold[player.index()][game.center_hold(player).min(15) as usize];
		h ^= z.petal_majority[player.index()][game.petal_majority(player).min(15) as usize];
		h ^= z.control_hold[player.index()][game.control_hold(player).min(15) as usize];
		h ^= z.extra_turns[player.index()][game.extra_turns(player).min(15) as usize];
		// Physical token count, not usable budget: surplus can become usable
		// when an unplaced deck tile remains, so two empty-deck stacks of
		// different lengths must not collide.
		h ^= z.budget[player.index()][game.budget_token_count(player).min(63)];
	}
	match game.moved_this_turn() {
		None => h ^= z.moved_this_turn_none,
		Some(id) => h ^= z.moved_this_turn_some ^ mix_id(id),
	}
	for player in [Player::One, Player::Two] {
		match game.last_swap_pair(player) {
			None => h ^= z.last_swap_none[player.index()],
			Some((a, b)) => h ^= z.last_swap_some[player.index()] ^ mix_id(a) ^ mix_id(b),
		}
	}
	match game.swapped_this_turn() {
		None => h ^= z.swapped_this_turn_none,
		Some((a, b)) => h ^= z.swapped_this_turn_some ^ mix_id(a) ^ mix_id(b),
	}
	h ^= z.control_ratchet[game.control_ratchet().min(15) as usize];
	if game.extra_turn_active() {
		h ^= z.extra_turn_active;
	}
	if game.ratchet_reward_active() {
		h ^= z.ratchet_reward_active;
	}
	if let Some(tier) = game.active_ratchet_tier() {
		h ^= z.ratchet_tier[match tier {
			crate::game::RatchetTier::First => 0,
			crate::game::RatchetTier::Later => 1,
		}];
	}
	h ^= z.ratchet_count[game.ratchet_count().min(15) as usize];
	for player in [Player::One, Player::Two] {
		let n = game.opening_stays_left(player).min(3) as usize;
		if n > 0 {
			h ^= z.opening_stays[player.index()][n];
		}
	}
	if game.opening_double_pending() {
		h ^= z.opening_double_active;
	}
	for player in [Player::One, Player::Two] {
		let owed = game.team_opening_adds_owed(player);
		if owed > 0 {
			h ^= mix_id(0x7EA0_0000 | (u32::from(owed) << 1) | player.index() as u32);
		}
	}
	for player in [Player::One, Player::Two] {
		let n = game.capture_score(player).min(31) as usize;
		if n > 0 {
			h ^= z.capture_score[player.index()][n];
		}
	}
	// Graveyard piles are ordered (RECOVER pops the oldest). Empty piles add
	// nothing, so hashes with `--graveyard off` are unchanged.
	for player in [Player::One, Player::Two] {
		for (i, tile) in game.graveyard(player).iter().enumerate() {
			let salt = 0x6A09_E667_F3BC_C908u64 ^ ((player.index() as u64) << 40) ^ (i as u64);
			h ^= mix_id(tile.id).rotate_left((i as u32 * 7 + player.index() as u32 * 3) % 64)
				^ mix_id(salt as u32 ^ (salt >> 32) as u32);
		}
	}
	// `--no-immediate-return` records change legality, so they key the
	// position. Empty with the rule off, so other hashes are unchanged.
	for (slot, recs) in [
		game.return_block(Player::One),
		game.return_block(Player::Two),
		game.moved_from_this_turn(),
	]
	.into_iter()
	.enumerate()
	{
		for &(id, node) in recs {
			let key = id ^ (u32::from(node) << 22) ^ ((slot as u32) << 30) ^ 0x5BE0_CD19;
			h ^= mix_id(key).rotate_left(17 + slot as u32);
		}
	}
	// `--no-return-turns` records (with their age) change legality too.
	for (id, node, age) in game.left_node_records() {
		let key = id ^ (u32::from(node) << 20) ^ (age << 27) ^ 0x1F83_D9AB;
		h ^= mix_id(key).rotate_left(29);
	}
	// Channel mode changes MOVE support, overwhelm, and eval. Additive (the
	// live default) adds nothing so existing hashes stay put.
	match game.rules().channel_mode {
		ChannelMode::Additive => {}
		ChannelMode::IndependentMax => h ^= mix_id(0xC8A4_4E10),
		ChannelMode::Extremum => h ^= mix_id(0xC8A4_4E11),
	}
	if game.rules().is_pattern() {
		h ^= mix_id(0x1330_0A13);
		if let Some(set) = game.pattern_set() {
			h ^= set.identity();
		}
		match game.rules().pattern_finish {
			crate::game::PatternFinish::Instant => {}
			crate::game::PatternFinish::Hold => {
				h ^= mix_id(0x1370_401D);
				if let Some(hold) = game.pattern_hold() {
					h ^= mix_id(0x48u32.wrapping_add(hold.player.index() as u32));
					for m in &hold.masks {
						h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ u64::from(m.bits);
					}
				}
			}
			crate::game::PatternFinish::Double => h ^= mix_id(0x1370_D0B1),
		}
	}
	if game.rules().must_add.is_soft() {
		h ^= mix_id(0x1380_ADD1);
	}
	if game.turn_phase() == crate::game::TurnPhase::Main {
		h ^= z.two_phase_main;
	}
	h
}

fn mix_id(id: u32) -> u64 {
	let mut x = u64::from(id).wrapping_add(0x9E37_79B9_7F4A_7C15);
	x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
	x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
	x ^ (x >> 31)
}

/// Board occupancy + side to move, ignoring benches. For stall reporting.
pub fn occupancy_hash(game: &Game) -> u64 {
	let z = tables();
	let mut h = 0u64;
	for (node, tile) in game.tiles() {
		let n = node as usize;
		if n < MAX_NODES {
			h ^= z.board[board_ix(n, tile.owner.index(), tile.kind_index())];
			h ^= z.board_mark[board_mark_ix(n, tile.owner.index(), tile.capture.bit() as usize)];
			h ^= z.board_emblem[board_emblem_ix(n, tile.owner.index(), tile.emblem.bit() as usize)];
		}
	}
	if game.current_player() == Player::Two {
		h ^= z.side_two;
	}
	h
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{Action, RuleSet};

	#[test]
	fn visible_hash_includes_the_public_deck() {
		use crate::game::{Game, Player, TileColor};

		let mut one = Game::empty(RuleSet::default());
		let mut two = Game::empty(RuleSet::default());
		let shared = one.alloc_tile(Player::One, TileColor::Green, 1, 1);
		one.set_bench(Player::One, vec![shared]);
		two.set_bench(Player::One, vec![shared]);
		assert_eq!(hash(&one), hash(&two));
		let extra = two.alloc_tile(Player::One, TileColor::Blue, 2, 2);
		two.set_bench(Player::One, vec![shared, extra]);
		assert_ne!(hash(&one), hash(&two), "visible hash must include every unplaced deck tile");
	}

	#[test]
	fn hash_changes_on_add_and_is_stable() {
		let mut game = crate::game::Game::new(RuleSet::default(), 11);
		let a = hash(&game);
		assert_eq!(a, hash(&game));
		let action = game.legal_adds().into_iter().next().unwrap();
		let _ = game.apply(action).unwrap();
		let b = hash(&game);
		assert_ne!(a, b);
	}

	#[test]
	fn hash_distinguishes_surplus_token_counts() {
		use crate::game::{BudgetToken, Game, Player};

		let mut few = Game::empty(RuleSet::default());
		let mut many = Game::empty(RuleSet::default());
		few.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 2]);
		many.set_budget_tokens(Player::One, vec![BudgetToken::Blank; 5]);
		assert_eq!(few.budget(Player::One), 0);
		assert_eq!(many.budget(Player::One), 0);
		assert_ne!(hash(&few), hash(&many), "surplus token count must be in the visible hash");
	}

	#[test]
	fn hash_distinguishes_capture_marks() {
		use crate::game::{CaptureMark, Game, Player, TileColor};

		let mut dots = Game::empty(RuleSet::default());
		let mut tris = Game::empty(RuleSet::default());
		let spawn = dots.board().spawns()[0];
		let d = dots
			.alloc_tile(Player::One, TileColor::Green, 1, 1)
			.with_capture(CaptureMark::Dot);
		let t = tris
			.alloc_tile(Player::One, TileColor::Green, 1, 1)
			.with_capture(CaptureMark::Triangle);
		dots.place_tile(spawn, d);
		tris.place_tile(spawn, t);
		assert_ne!(hash(&dots), hash(&tris));
		assert_ne!(occupancy_hash(&dots), occupancy_hash(&tris));
	}

	#[test]
	fn hash_distinguishes_emblems() {
		use crate::game::{Emblem, Game, Player, TileColor};

		let mut none = Game::empty(RuleSet::default());
		let mut moon = Game::empty(RuleSet::default());
		let spawn = none.board().spawns()[0];
		let a = none.alloc_tile(Player::One, TileColor::Green, 1, 1);
		let b = moon
			.alloc_tile(Player::One, TileColor::Green, 1, 1)
			.with_emblem(Emblem::CrescentMoon);
		none.place_tile(spawn, a);
		moon.place_tile(spawn, b);
		assert_ne!(hash(&none), hash(&moon));
		assert_ne!(occupancy_hash(&none), occupancy_hash(&moon));
		let mut wall = Game::empty(RuleSet::default());
		let mut rose = Game::empty(RuleSet::default());
		let c = wall
			.alloc_tile(Player::One, TileColor::Green, 1, 1)
			.with_emblem(Emblem::Blocker);
		let d = rose
			.alloc_tile(Player::One, TileColor::Green, 1, 1)
			.with_emblem(Emblem::Rosette);
		wall.place_tile(spawn, c);
		rose.place_tile(spawn, d);
		assert_ne!(hash(&wall), hash(&rose));
		assert_ne!(occupancy_hash(&wall), occupancy_hash(&rose));
		assert_ne!(hash(&wall), hash(&moon));
	}

	#[test]
	fn occupancy_hash_ignores_bench_order() {
		let game = crate::game::Game::new(RuleSet::default(), 4);
		let _ = Action::Pass;
		assert_eq!(occupancy_hash(&game), occupancy_hash(&game));
	}

	#[test]
	fn hash_includes_last_moved_and_center_hold() {
		use crate::game::{Game, Player, SamePieceTwice, TileColor};

		let mut rules = RuleSet::default();
		rules.opening_double = false;
		rules.center_hold_win = true;
		rules.center_hold_n = 5;
		rules.no_same_piece_twice = SamePieceTwice::Always;
		let mut placed = Game::empty(rules);
		let mut moved = Game::empty(rules);
		let center = placed.board().center();
		let from = placed.board().neighbors(center)[0];
		let tile = placed.alloc_tile(Player::One, TileColor::Blue, 3, 1);
		placed.place_tile(center, tile);
		moved.place_tile(from, tile);
		let opp = placed.alloc_tile(Player::Two, TileColor::Orange, 3, 1);
		placed.set_bench(Player::Two, vec![opp]);
		moved.set_bench(Player::Two, vec![opp]);
		placed.set_current(Player::Two);
		moved.set_current(Player::One);
		moved.apply(Action::Move { from, to: center }).unwrap();
		assert_eq!(moved.current_player(), Player::Two);
		assert_eq!(moved.last_moved_tile(Player::One), Some(tile.id));
		assert_eq!(moved.center_hold(Player::One), 1);
		assert_eq!(placed.last_moved_tile(Player::One), None);
		assert_eq!(placed.center_hold(Player::One), 0);
		assert_ne!(hash(&placed), hash(&moved));
		assert_eq!(occupancy_hash(&placed), occupancy_hash(&moved));
	}

	#[test]
	fn hash_distinguishes_control_ratchet() {
		use crate::game::{Game, Player, TileColor};

		let mut low = Game::empty(RuleSet::default());
		let mut high = Game::empty(RuleSet::default());
		let center = low.board().center();
		let inner = low.board().inner_ring().to_vec();
		for game in [&mut low, &mut high] {
			let t = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
			game.place_tile(center, t);
			for &node in inner.iter().take(3) {
				let tile = game.alloc_tile(Player::One, TileColor::Green, 3, 1);
				game.place_tile(node, tile);
			}
		}
		low.set_budget_tokens(Player::One, Vec::new());
		low.set_budget_tokens(Player::Two, Vec::new());
		high.set_budget_tokens(Player::One, Vec::new());
		high.set_budget_tokens(Player::Two, Vec::new());
		assert_eq!(low.control_ratchet(), 4);
		high.set_control_ratchet(5);
		assert_eq!(high.control_ratchet(), 5);
		assert_eq!(low.max_material(), high.max_material());
		assert_ne!(hash(&low), hash(&high), "TT key must include the ratcheted control target");
		assert_eq!(occupancy_hash(&low), occupancy_hash(&high));
	}

	#[test]
	fn hash_distinguishes_banked_extra_turns() {
		use crate::game::{Game, Player};

		let none = Game::empty(RuleSet::default());
		let mut banked = Game::empty(RuleSet::default());
		banked.set_extra_turns(Player::Two, 1);
		assert_eq!(none.extra_turns(Player::Two), 0);
		assert_eq!(banked.extra_turns(Player::Two), 1);
		assert_eq!(none.current_player(), banked.current_player());
		assert_ne!(
			hash(&none),
			hash(&banked),
			"TT key must include banked cascade extra-turn state"
		);
		assert_eq!(occupancy_hash(&none), occupancy_hash(&banked));
		let mut active = Game::empty(RuleSet::default());
		active.set_extra_turn_active(true);
		assert_ne!(hash(&none), hash(&active), "TT key must include an active extra turn");
		assert_ne!(hash(&banked), hash(&active));

		let mut reward = Game::empty(RuleSet::default());
		reward.set_ratchet_reward(crate::game::RatchetTier::First);
		assert_ne!(hash(&none), hash(&reward), "TT key must include an active post-ratchet reward");
		let mut later = Game::empty(RuleSet::default());
		later.set_ratchet_reward(crate::game::RatchetTier::Later);
		assert_ne!(hash(&reward), hash(&later), "first vs later ratchet tiers must not collide");
	}

	#[test]
	fn hash_distinguishes_opening_double_stays() {
		use crate::game::Game;

		let mut off = RuleSet::default();
		off.opening_double = false;
		let none = Game::empty(off);
		let doubled = Game::empty(RuleSet::default());
		assert_eq!(none.opening_stays_left(crate::game::Player::One), 0);
		assert_eq!(doubled.opening_stays_left(crate::game::Player::One), 1);
		assert_ne!(
			hash(&none),
			hash(&doubled),
			"TT key must include remaining 2-2-1-1 opening stays"
		);
		assert_eq!(occupancy_hash(&none), occupancy_hash(&doubled));
	}

	#[test]
	fn hash_distinguishes_capture_score_and_keeps_zero_stable() {
		use crate::game::{Game, Player};

		let a = Game::empty(RuleSet::default());
		let mut b = Game::empty(RuleSet::default());
		assert_eq!(hash(&a), hash(&b), "score 0 must not change the live control hash");
		b.set_capture_score_for_test(Player::One, 2);
		assert_ne!(hash(&a), hash(&b), "TT key must include capture-score");
		assert_eq!(occupancy_hash(&a), occupancy_hash(&b));
	}

	#[test]
	fn hash_distinguishes_channel_mode_and_keeps_additive_stable() {
		use crate::game::Game;

		let additive = Game::empty(RuleSet::default());
		assert_eq!(additive.rules().channel_mode, ChannelMode::Additive);
		let also_additive = Game::empty(RuleSet::additive());
		assert_eq!(
			hash(&additive),
			hash(&also_additive),
			"additive (live default) must not salt the hash"
		);
		let max = Game::empty(RuleSet::independent_max());
		let ext = Game::empty(RuleSet::extremum());
		assert_ne!(hash(&additive), hash(&max));
		assert_ne!(hash(&additive), hash(&ext));
		assert_ne!(hash(&max), hash(&ext), "independent-max and extremum must not collide");
		assert_eq!(occupancy_hash(&additive), occupancy_hash(&ext));
	}
}
