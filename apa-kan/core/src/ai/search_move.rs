//! Search-facing actions. ADD is keyed by kind so transpositions are stable.

use crate::board::NodeId;
use crate::game::{Action, Game, KIND_DOTS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SearchMove {
	/// Low 16 bits: [`crate::game::Tile::kind_index`] (color-state × dots).
	/// Bit 16: [`crate::game::CaptureMark::bit`]. Bits 17–19:
	/// [`crate::game::Emblem::bit`] (0..=4). `KIND_COUNT` is not multiplied
	/// (it already fills a `u16`).
	Add {
		kind: u32,
		node: NodeId,
	},
	Move {
		from: NodeId,
		to: NodeId,
	},
	Swap {
		from: NodeId,
		to: NodeId,
	},
	/// [`Action::Recover`] (graveyard → bench).
	Recover,
	Pass,
}

impl SearchMove {
	pub fn from_action(game: &Game, action: Action) -> Option<Self> {
		Some(match action {
			Action::Add { bench_index, node } => {
				let tile = game.bench(game.current_player()).get(bench_index)?;
				SearchMove::Add { kind: search_kind(*tile), node }
			}
			Action::Move { from, to } => SearchMove::Move { from, to },
			Action::Swap { from, to } => SearchMove::Swap { from, to },
			Action::Recover => SearchMove::Recover,
			Action::Claim { .. } | Action::Convert { .. } | Action::Pass => return None,
		})
	}

	pub fn to_action(self, game: &Game) -> Option<Action> {
		match self {
			SearchMove::Add { kind, node } => {
				let idx = game
					.bench(game.current_player())
					.iter()
					.position(|t| search_kind(*t) == kind)?;
				Some(Action::Add { bench_index: idx, node })
			}
			SearchMove::Move { from, to } => Some(Action::Move { from, to }),
			SearchMove::Swap { from, to } => Some(Action::Swap { from, to }),
			SearchMove::Recover => Some(Action::Recover),
			SearchMove::Pass => Some(Action::Pass),
		}
	}

	/// Packed TT key. MOVE uses 0. ADD uses its color-state plus 1, with
	/// `dots | (capture_bit << 2) | (emblem << 3)` in the last byte.
	/// Reserved high keys distinguish SWAP, RECOVER and the PASS sentinel.
	pub fn pack(self) -> (u16, u8, u8) {
		match self {
			SearchMove::Add { kind, node } => {
				let dots_n = KIND_DOTS as u32;
				let base = kind & 0xFFFF;
				let capture = ((kind >> 16) as u8) & 1;
				let emblem = ((kind >> 17) as u8) & 7;
				let state = (base / dots_n + 1) as u16;
				let dots = (base % dots_n) as u8;
				(state, node, dots | (capture << 2) | (emblem << 3))
			}
			SearchMove::Move { from, to } => (0, from, to),
			SearchMove::Swap { from, to } => (u16::MAX - 3, from, to),
			SearchMove::Recover => (u16::MAX - 5, 0, 0),
			SearchMove::Pass => (u16::MAX, 0, 0),
		}
	}

	pub fn unpack(kind: u16, a: u8, b: u8) -> Option<Self> {
		match kind {
			u16::MAX => Some(SearchMove::Pass),
			k if k == u16::MAX - 3 => Some(SearchMove::Swap { from: a, to: b }),
			k if k == u16::MAX - 5 => Some(SearchMove::Recover),
			0 => Some(SearchMove::Move { from: a, to: b }),
			state
				if (1..=crate::game::COLOR_STATES as u16).contains(&state)
					&& (b & 3) < KIND_DOTS as u8
					&& ((b >> 2) & 1) <= 1
					&& (b >> 3) <= 4 =>
			{
				let dots = b & 3;
				let capture = (b >> 2) & 1;
				let emblem = b >> 3;
				Some(SearchMove::Add {
					kind: u32::from(state - 1) * KIND_DOTS as u32
						+ u32::from(dots) + (u32::from(capture) << 16)
						+ (u32::from(emblem) << 17),
					node: a,
				})
			}
			_ => None,
		}
	}
}

pub fn search_kind(tile: crate::game::Tile) -> u32 {
	(tile.kind_index() as u32)
		| (u32::from(tile.capture.bit()) << 16)
		| (u32::from(tile.emblem.bit()) << 17)
}

/// Legal actions with duplicate ADD kinds collapsed (one index per kind).
pub fn legal_search_moves(game: &Game) -> Vec<SearchMove> {
	let actions = game.legal_actions();
	let mut out = Vec::with_capacity(actions.len());
	for action in actions {
		let Some(mv) = SearchMove::from_action(game, action) else { continue };
		// A small bench and at most four home sites in Pattern Maker.
		// Preserve core's stable order and the first index of each kind.
		if !matches!(mv, SearchMove::Add { .. }) || !out.contains(&mv) {
			out.push(mv);
		}
	}
	out
}

pub fn apply_move(game: &mut Game, mv: SearchMove) -> Result<crate::game::ActionOutcome, String> {
	let action = mv.to_action(game).ok_or_else(|| "search move not applicable".to_string())?;
	game.apply_search(action)
}

/// Geometric hints for legal moves, shared by the main tree and qsearch.
/// A missing site is interesting only if the mover leaves the rest intact.
/// All pending masks matter: touching their intersection can break them all
/// directly, but local removals and flips can also defend from outside.
#[derive(Default)]
pub(super) struct PatternOrder {
	// For each target, the occupied sites common to every way to fill it.
	required: [u32; 32],
	targets: u32,
	blocks: u32,
	pending: u32,
	common: u32,
	enemies: u32,
	complete: bool,
}

impl PatternOrder {
	pub(super) fn new(game: &Game) -> Self {
		let Some(set) = game.pattern_set() else { return Self::default() };
		let me = game.current_player();
		let mine = game.pattern_occupancy(me);
		let enemies = game.pattern_occupancy(me.other());
		let mut hints = Self { enemies, required: [u32::MAX; 32], ..Self::default() };
		for m in set.masks(me) {
			let missing = m.missing(mine);
			if missing.is_power_of_two() {
				hints.targets |= missing;
				hints.required[missing.trailing_zeros() as usize] &= m.bits;
			} else if missing == 0 {
				hints.complete = true;
			}
		}
		for m in set.masks(me.other()) {
			let missing = m.missing(enemies);
			if missing.is_power_of_two() {
				hints.blocks |= missing;
			}
		}
		if let Some(hold) = game.pattern_hold() {
			hints.common = u32::MAX;
			for m in &hold.masks {
				hints.pending |= m.bits;
				hints.common &= m.bits;
			}
		}
		hints
	}

	pub(super) fn score(&self, game: &Game, mv: SearchMove) -> i32 {
		let (dest, vacated) = match mv {
			SearchMove::Move { from, to } | SearchMove::Swap { from, to } => (to, 1u32 << from),
			SearchMove::Add { node, .. } => (node, 0),
			SearchMove::Recover | SearchMove::Pass => return 0,
		};
		let target = 1u32 << dest;
		let mut score = 0;
		if self.common & target != 0 {
			score += 700_000;
		} else if self.pending & target != 0 {
			score += 300_000;
		}
		if self.targets & target != 0 && self.required[dest as usize] & vacated == 0 {
			score += 450_000;
		}
		if self.blocks & target != 0 {
			score += 100_000;
		}
		if self.enemies & target != 0 {
			score += 75_000;
		}
		for &nb in game.board().neighbors(dest) {
			let bit = 1u32 << nb;
			if self.enemies & bit != 0 {
				score += if self.pending & bit != 0 { 130_000 } else { 12_000 };
			}
		}
		score
	}

	/// No local capture or surround is possible at an isolated landing.
	/// Always resolve every candidate against a Hold, including RECOVER,
	/// and allow an existing gifted shape to arm on any action.
	pub(super) fn may_be_tactical(&self, game: &Game, mv: SearchMove) -> bool {
		if self.pending != 0 || self.complete {
			return true;
		}
		let (dest, origin) = match mv {
			SearchMove::Move { from, to } => (to, Some(from)),
			SearchMove::Add { node, .. } => (node, None),
			SearchMove::Recover => return false,
			_ => return true,
		};
		self.targets & (1u32 << dest) != 0
			|| game
				.board()
				.neighbors(dest)
				.iter()
				.any(|&n| Some(n) != origin && game.tile_at(n).is_some())
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{CaptureMark, Game, RuleSet};

	#[test]
	fn collapsed_adds_are_no_more_than_full_legal() {
		let game = Game::new(RuleSet::pattern_maker(), 5);
		let full = game.legal_actions().len();
		let collapsed = legal_search_moves(&game).len();
		assert!(collapsed <= full);
		assert!(collapsed > 0);
	}

	#[test]
	fn round_trip_add_kind() {
		let game = Game::new(RuleSet::pattern_maker(), 6);
		let mv = legal_search_moves(&game)[0];
		let action = mv.to_action(&game).unwrap();
		assert_eq!(SearchMove::from_action(&game, action), Some(mv));
	}

	#[test]
	fn pack_round_trip_add_and_move() {
		let add = SearchMove::Add { kind: KIND_DOTS as u32 + 1, node: 3 };
		let (k, a, b) = add.pack();
		assert_eq!(SearchMove::unpack(k, a, b), Some(add));
		let zag_add = SearchMove::Add { kind: 20 * KIND_DOTS as u32 + 2, node: 5 };
		let packed = zag_add.pack();
		assert_eq!(SearchMove::unpack(packed.0, packed.1, packed.2), Some(zag_add));
		let braid = crate::game::Tile::with_typed_rings(
			0,
			crate::game::Player::One,
			&[
				(crate::game::TileColor::Orange, crate::game::RingType::Braid),
				(crate::game::TileColor::Green, crate::game::RingType::Braid),
			],
			1,
			1,
		);
		let braid_add = SearchMove::Add { kind: search_kind(braid), node: 4 };
		let packed = braid_add.pack();
		assert_eq!(SearchMove::unpack(packed.0, packed.1, packed.2), Some(braid_add));
		let dotted = braid.with_capture(CaptureMark::Dot);
		let dotted_add = SearchMove::Add { kind: search_kind(dotted), node: 4 };
		let packed = dotted_add.pack();
		assert_eq!(SearchMove::unpack(packed.0, packed.1, packed.2), Some(dotted_add));
		assert_ne!(braid_add, dotted_add);
		let moon = dotted.with_emblem(crate::game::Emblem::CrescentMoon);
		let moon_add = SearchMove::Add { kind: search_kind(moon), node: 4 };
		let packed = moon_add.pack();
		assert_eq!(SearchMove::unpack(packed.0, packed.1, packed.2), Some(moon_add));
		assert_ne!(dotted_add, moon_add);
		let wall = dotted.with_emblem(crate::game::Emblem::Blocker);
		let wall_add = SearchMove::Add { kind: search_kind(wall), node: 4 };
		let packed = wall_add.pack();
		assert_eq!(SearchMove::unpack(packed.0, packed.1, packed.2), Some(wall_add));
		let rose = dotted.with_emblem(crate::game::Emblem::Rosette);
		let rose_add = SearchMove::Add { kind: search_kind(rose), node: 4 };
		let packed = rose_add.pack();
		assert_eq!(SearchMove::unpack(packed.0, packed.1, packed.2), Some(rose_add));
		assert_ne!(wall_add, rose_add);
		let mv = SearchMove::Move { from: 2, to: 7 };
		let (k, a, b) = mv.pack();
		assert_eq!(SearchMove::unpack(k, a, b), Some(mv));
		let sw = SearchMove::Swap { from: 3, to: 0 };
		let packed = sw.pack();
		assert_eq!(SearchMove::unpack(packed.0, packed.1, packed.2), Some(sw));
		assert_ne!(packed.0, 0);
		assert_ne!(packed.0, u16::MAX);
		assert_ne!(packed.0, u16::MAX - 1);
		assert_ne!(packed.0, u16::MAX - 2);
		let recover = SearchMove::Recover.pack();
		assert_eq!(SearchMove::unpack(recover.0, recover.1, recover.2), Some(SearchMove::Recover));
	}

	#[test]
	fn search_cannot_inject_retired_actions() {
		let game = Game::empty(RuleSet::pattern_maker());
		for action in [Action::Claim { node: 3 }, Action::Convert { node: 3 }, Action::Pass] {
			assert_eq!(SearchMove::from_action(&game, action), None);
		}
		assert!(legal_search_moves(&game).is_empty());
	}
}
