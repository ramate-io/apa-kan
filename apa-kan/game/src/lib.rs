//! Ododo — Bevy client (display and in-match UI).
//!
//! Rules, bots, JSONL replay, clocks, and generation passes live in
//! [`apa_kan_core`]. This crate re-exports those modules so in-match UI can
//! keep `crate::game::…` paths. Character PNG art stays here (`characters`).

pub use apa_kan_core::{
	ai, bench_log, board, camera, character_pass, clock, core_pass, deck, game, grove_tree,
	pattern, pattern_catalog, puzzle, scenario,
};

pub mod characters;
pub mod config;
#[cfg(any(feature = "desktop", test))]
mod control_tips;
pub mod divisions;
pub mod events;
pub mod host;
#[cfg(feature = "desktop")]
pub mod identity;
#[cfg(feature = "desktop")]
pub mod keyguard;
mod pattern_art;
pub mod pattern_cards;
#[cfg(feature = "desktop")]
pub mod platform;
pub mod play_log;
pub mod puzzle_art;
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
mod puzzle_catalog;
mod puzzle_view;
#[cfg(feature = "desktop")]
pub mod remote;
pub mod render;
pub mod rivals;
mod rosette_art;
pub mod route;
#[cfg(feature = "desktop")]
pub mod shell;
#[cfg(feature = "desktop")]
pub mod toast;
pub mod tree_art;
#[cfg(any(feature = "desktop", test))]
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
mod tutorial;
#[cfg(feature = "desktop")]
pub mod ui;
pub mod visual;

use config::GameConfig;
use game::RuleSet;

pub fn run() {
	let cfg = GameConfig::from_args();
	if let Some(path) = cfg.screenshot.clone() {
		#[cfg(feature = "desktop")]
		{
			let _ = path;
			ui::run_app(cfg);
			return;
		}
		#[cfg(not(feature = "desktop"))]
		{
			let game = visual::demo_midgame();
			if let Err(err) = render::write_png_sized(
				&game,
				path,
				"mid-game visual fixture",
				cfg.width,
				cfg.height,
			) {
				eprintln!("screenshot failed: {err}");
				std::process::exit(1);
			}
			return;
		}
	}
	#[cfg(feature = "desktop")]
	ui::run_app(cfg);
	#[cfg(not(feature = "desktop"))]
	{
		let _ = cfg;
		eprintln!("apa-kan was built without the desktop feature");
		std::process::exit(1);
	}
}

pub fn default_rules() -> RuleSet {
	RuleSet::default()
}

#[cfg(all(feature = "desktop", target_os = "android"))]
use bevy::prelude::bevy_main;

/// GameActivity / `cargo-ndk` entry used by the Gradle wrapper on Android.
#[cfg(all(feature = "desktop", target_os = "android"))]
#[bevy_main]
pub fn main() {
	run();
}
