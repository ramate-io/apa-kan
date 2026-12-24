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
pub mod canonical;
pub mod character_pass;
pub mod characters;
pub mod clock;
pub mod core_pass;
pub mod deck;
pub mod game;
pub mod h2h;
pub mod h2h_pattern;
pub mod pattern;
pub mod pattern_catalog;
pub mod scenario;
pub mod vocabulary;

pub use board::{Board, NodeId};
pub use clock::{Clock, ClockTick, TimeControl};
pub use game::{
	Action, ActionOutcome, ActionResolution, EndReason, FlipEvent, Game, GameStatus, MustAdd,
	MustAddDiag, PatternFinish, Player, RuleSet, TurnMode, TurnPhase, MUST_ADD_REQUIRED,
};
pub use pattern::{
	bits_to_nodes, disjoint_pair_oracle, fixture_crescent_finish, fixture_double_overlap,
	fixture_hold_armed, fixture_twins_finish, fixture_two_way, geometric_finishes, nodes_to_bits,
	occupancy_bits, occupancy_from_board, printed_circle_cycles, skip0_cycle, Bits, DoubleKind,
	Family, PatternGeometryError, PatternHit, PatternHoldEvent, PatternHoldEventKind,
	PatternHoldState, PatternMask, PatternReason, PatternReport, PatternSet, PatternThreat,
	EXAMPLE_CIRCLE, HOME_BOT, HOME_TOP,
};
pub use pattern_catalog::{
	all_triples, bits_to_array4, board_automorphisms, book_rng_seed, resolve_pattern_book,
	select_random_book, Catalog, PatternBook, PatternBookSpec, BRAID_SEED, CATALOG_VERSION,
	CHALLENGER_TRIPLE, DEFAULT_TRIPLE, RING_I, RING_O, RING_S,
};
