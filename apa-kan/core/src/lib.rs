//! Apa Kan rules, scoring, bots, JSONL replay, and match clocks.
//!
//! This crate must not depend on Bevy. The Bevy client (`apa-kan`) is display
//! and in-match UI only; it depends on this crate, never the other way around.
//! See rfc/rfc-002-001-001-core-split.
//!
//! # What this crate owns
//!
//! - Board geometry, tiles, `RuleSet`, `Action`, `Game::legal_actions` / `apply`
//! - Live locked defaults (ratchet reward, 2-2-1-1 opening, additive braid-only-exact)
//! - Deck / bench / reserves, beads, emblems, capture marks, JSONL replay
//! - Bots (`ai`) for M0 — a later `apa-kan-ai` split can `git mv` this module
//! - Optional Fischer clocks ([`TimeControl::FiveMin`] 5+0, [`TimeControl::TwoPlusOne`] 2+1)
//!
//! Default games are unclocked (`Game` with no [`Clock`]). Time control is a
//! match axis, not a `RuleSet` knob. Core never reads a wall clock; the caller
//! passes `elapsed_ms`. Rating / account / store types stay out of this crate
//! so a platform server can depend on it without pulling Bevy.
//!
//! Character art PNGs stay in the Bevy client. Catalog ids, CorePass, and
//! the character assignment pass live here so deals are identical on every
//! platform.

pub mod ai;
pub mod bench_log;
pub mod board;
pub mod breakthrough;
pub mod canonical;
pub mod character_pass;
pub mod characters;
pub mod clean;
pub mod clock;
pub mod core_pass;
pub mod deck;
pub mod extinction;
pub mod game;
pub mod h2h;
pub mod scenario;
pub mod vocabulary;

pub use board::{Board, NodeId};
pub use breakthrough::{
	acting_side_wins_breakthrough, attacker_still_owned, clean_breakthrough_fail,
	enemy_diamond_removals, first_diamond_victim, is_breakthrough_kind,
};
pub use clean::{
	acting_side_wins_clean, clean_action, is_clean_action, unique_action_removals, CleanAction,
};
pub use clock::{Clock, ClockTick, TimeControl};
pub use extinction::MissingMarks;
pub use game::{
	Action, ActionOutcome, ActionResolution, EndReason, FlipEvent, Game, GameStatus, Player,
	Removal, RuleSet, TurnMode, TurnPhase,
};
