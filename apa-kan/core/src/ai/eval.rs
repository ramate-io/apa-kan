//! Heuristic evaluation. Positive is good for `me`.

use super::SearchConfig;
use crate::game::{Game, GameStatus, Player};

pub const WIN: i32 = 50_000;

pub fn terminal_score(game: &Game, me: Player) -> Option<i32> {
	match game.status() {
		// Game::apply adjudicates the pending Hold, material, lockout and draws.
		GameStatus::InProgress => None,
		GameStatus::Won { winner, .. } => {
			let ply = game.turn_count() as i32;
			if winner == me {
				Some(WIN - ply)
			} else {
				Some(-WIN + ply)
			}
		}
		GameStatus::Draw { .. } => Some(0),
	}
}

/// Use Developed pattern progress and one-reply threats for H2H.
/// Uses [`SearchConfig::default`] eval weights (`exactplay`). Search should
/// call [`evaluate_with`] so per-bot personalities apply.
pub fn evaluate(game: &Game, me: Player, repeat_count: u16) -> i32 {
	evaluate_with(game, me, repeat_count, SearchConfig::default())
}

pub fn evaluate_with(game: &Game, me: Player, repeat_count: u16, config: SearchConfig) -> i32 {
	if let Some(term) = terminal_score(game, me) {
		return term;
	}
	pattern_score(game, me, repeat_count, config)
}

/// Use the nearest eligible shape and count distinct one-away destinations
/// (capped at two). Extra aliases or additional distant masks are worth zero.
/// A geometric threat is only a hint. A resolved Hold earns a larger, bounded
/// bonus, while mate scores come exclusively from GameStatus.
fn pattern_progress(game: &Game, player: Player) -> i32 {
	let Some(set) = game.pattern_set() else { return 0 };
	geometric_progress(set.masks(player), game.pattern_occupancy(player))
}

fn geometric_progress(masks: &[crate::pattern::PatternMask], occupied: u32) -> i32 {
	let mut best = 0;
	let mut targets = 0;
	for mask in masks {
		let missing = mask.missing(occupied);
		let score = match missing.count_ones() {
			0 => 1_200,
			1 => {
				targets |= missing;
				850
			}
			2 => 140,
			3 => 30,
			_ => 0,
		};
		best = best.max(score);
	}
	best + if targets.count_ones() >= 2 { 250 } else { 0 }
}

fn pattern_score(game: &Game, me: Player, repeats: u16, config: SearchConfig) -> i32 {
	let opp = me.other();
	let mut score = pattern_progress(game, me) - pattern_progress(game, opp);
	if let Some(hold) = game.pattern_hold() {
		score += if hold.player == me { 2400 } else { -2400 };
	}

	score += 120 * (game.bench(me).len() as i32 - game.bench(opp).len() as i32);
	for (node, tile) in game.tiles() {
		let sign = if tile.owner == me { 1 } else { -1 };
		let mut value = 135 + 12 * i32::from(tile.weight) + 6 * i32::from(tile.dots);
		if let Some((m, x)) = game.tile_score(node) {
			value += 8 * (m - x) * config.eval_margin_scale / 100;
		}
		// Cheap mobility estimate only. Full path, opening and return
		// legality are always taken from the core action generator.
		if game.move_is_supported(node, tile) {
			let empty = game
				.board()
				.neighbors(node)
				.iter()
				.filter(|&&n| game.tile_at(n).is_none())
				.count();
			value += 4 * empty as i32;
		}
		score += sign * value;
	}
	if repeats >= 2 {
		score /= 2;
	}
	let remaining = game.rules().turn_limit.saturating_sub(game.turn_count()).min(90);
	score.clamp(-WIN / 3, WIN / 3) * remaining as i32 / 90
}

pub fn eval_unit_with(game: &Game, me: Player, repeat_count: u16, config: SearchConfig) -> f64 {
	if let Some(term) = terminal_score(game, me) {
		return f64::from(term) / f64::from(WIN);
	}
	(f64::from(pattern_score(game, me, repeat_count, config)) / 400.0).tanh()
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{EndReason, Game, GameStatus, RuleSet};

	#[test]
	fn turn_limit_draw_scores_zero() {
		let mut game = Game::empty(RuleSet::pattern_maker());
		game.set_status(GameStatus::Draw { reason: EndReason::TurnLimit });
		assert_eq!(evaluate(&game, Player::One, 0), 0);
		assert_eq!(terminal_score(&game, Player::Two), Some(0));
	}

	#[test]
	fn elimination_win_is_near_mate() {
		let mut game = Game::empty(RuleSet::pattern_maker());
		game.set_status(GameStatus::Won { winner: Player::One, reason: EndReason::Elimination });
		let s = evaluate(&game, Player::One, 0);
		assert!(s > WIN / 2);
		assert_eq!(evaluate(&game, Player::Two, 0), -s);
	}

	#[test]
	fn repeating_while_ahead_is_penalized() {
		let mut game = Game::empty(RuleSet::pattern_maker());
		let spawn = game.board().spawns()[0];
		let tile = game.alloc_tile(Player::One, crate::game::TileColor::Green, 3, 1);
		game.place_tile(spawn, tile);
		let base = evaluate(&game, Player::One, 1);
		let penalized = evaluate(&game, Player::One, 3);
		assert!(base > 0);
		assert_eq!(penalized, base / 2);
		assert_eq!(evaluate(&game, Player::Two, 1), -base);
	}

	#[test]
	fn locked_out_is_a_loss_for_the_side_to_move() {
		let mut game = Game::empty(RuleSet::pattern_maker());
		game.set_status(GameStatus::Won { winner: Player::Two, reason: EndReason::LockedOut });
		let s = evaluate(&game, Player::One, 0);
		assert!(s < -WIN / 2);
		assert_eq!(evaluate(&game, Player::Two, 0), -s);
	}

	#[test]
	fn distance_depends_on_missing_bits_and_ignores_aliases() {
		use crate::pattern::{nodes_to_bits, Family, PatternMask};

		let long = PatternMask::from_nodes(Family::LongCrescent, &[0, 1, 2, 4, 7], 0);
		let short = PatternMask::from_nodes(Family::Twins, &[1, 2, 4, 7], 0);
		let three = nodes_to_bits(&[1, 2, 4]);
		let four = three | 1;
		let near = geometric_progress(&[short], three);
		assert!(geometric_progress(&[long], three) < near);
		assert_eq!(geometric_progress(&[long], four), near);
		assert_eq!(geometric_progress(&[long, long, short], four), near);
	}
}
