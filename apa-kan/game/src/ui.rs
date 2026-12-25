//! Bevy 0.19 UI: home / H2H shell plus in-match board.

use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::view::window::screenshot::{save_to_disk, Capturing, Screenshot};
use bevy::window::WindowResolution;
#[cfg(target_os = "android")]
use bevy::window::{MonitorSelection, WindowMode};
#[cfg(target_os = "android")]
use bevy::winit::WinitSettings;
#[cfg(not(target_os = "android"))]
use bevy::winit::{UpdateMode, WinitSettings};
use rand::rngs::StdRng;
use rand::SeedableRng;

pub(crate) mod art;
mod camera;
mod desk;
mod feedback;
mod preferences;
use desk::{handle_click, update_hud, Desk};
pub(crate) use preferences::Preferences;
mod smoke;

use crate::{puzzle_view, tree_art};

use crate::ai::{self, SearchLimit, SearchStats};
use crate::bench_log::{self, GameLog};
use crate::board::NodeId;
use crate::config::GameConfig;
use crate::deck::{self, pick_from_pool, pick_plan, with_bench_caps, SetupConfig, SetupRecord};
use crate::game::{Action, BudgetToken, CaptureDest, CaptureMark, Game, Player, RuleSet, Tile};
use crate::platform::{replace_browser_route, IncomingUrl, PlatformPlugin};
use crate::play_log;
use crate::remote;
use crate::route::{DeepLink, Route};
use crate::shell::{self, AppScreen, LeaveMatch, StartMatch};
use crate::visual::{self, ArcBody, BraidLane, ViewLayout};

#[derive(Resource, Clone)]
pub(crate) struct UiFont(pub Handle<Font>, Handle<Font>);

pub(crate) fn ui_text_font(font: &UiFont, size: f32) -> TextFont {
	TextFont::from_font_size(FontSize::Px(size)).with_font(font.0.clone())
}
pub(crate) fn ui_title_font(font: &UiFont, size: f32) -> TextFont {
	TextFont::from_font_size(FontSize::Px(size))
		.with_font(font.1.clone())
		.with_font_weight(FontWeight::BOLD)
}
fn insert_ui_font(app: &mut App) {
	let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
	let body = fonts
		.add(Font::from_bytes(include_bytes!("../assets/fonts/OpenSans-Regular.ttf").to_vec()));
	let display = fonts
		.add(Font::from_bytes(include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf").to_vec()));
	app.insert_resource(UiFont(body, display));
}

pub fn run_app(cfg: GameConfig) {
	if let Some(id) = &cfg.match_id {
		crate::platform::push_incoming_url(format!("/game/{id}"));
	}
	let width = cfg.width;
	let height = cfg.height;
	let play = play_state_from_config(&cfg);
	let deck_slots = play.game.rules().bag_size as usize;
	let rng = StdRng::seed_from_u64(cfg.seed ^ 0xA5A5_A5A5);
	let host = shell::HostRes(crate::host::HostConfig::detect(cfg.host.clone()));
	let screen = if cfg.show_shell && cfg.screenshot.is_none() {
		AppScreen::Shell
	} else {
		AppScreen::Match
	};
	let mut resolution = WindowResolution::new(width, height);
	if cfg.screenshot.is_some() {
		resolution.set_scale_factor_override(Some(1.0));
	}
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			// ICE diagnostics may include raw candidate addresses.
			.set(bevy::log::LogPlugin {
				filter: format!(
					"{},webrtc=off,webrtc_ice=off,webrtc_mdns=off,stun=off,turn=off,dtls=off",
					bevy::log::DEFAULT_FILTER.trim_end_matches(',')
				),
				..default()
			})
			.set(WindowPlugin {
				primary_window: Some(primary_window(&cfg, resolution)),
				..default()
			}),
	)
	.insert_resource(ClearColor(puzzle_clear_color(&cfg)))
	// Keep ticking when the window/canvas is unfocused. Bevy's default drops to
	// reactive low-power then; on the web the canvas usually is not focused
	// (pointer events are prevent-defaulted), and the low-power wakeup could be
	// lost, freezing bot turns, the clock and hosted-game delivery until the
	// next input event.
	.insert_resource(winit_settings())
	.insert_resource(camera::BoardCamera::from_config(&cfg))
	.insert_resource(ConfigRes(cfg))
	.insert_resource(play)
	.insert_resource(RngRes(rng))
	.insert_resource(BotClock { wait: 0.4 })
	.insert_resource(UiLayout(ViewLayout::from_window_with_deck(
		width as f32,
		height as f32,
		deck_slots,
	)))
	.insert_resource(ShotState { frames: 0, requested_at: 0, requested: false, finished: false })
	.insert_state(screen)
	.insert_resource(host)
	.add_plugins(PlatformPlugin)
	.init_resource::<Preferences>()
	.init_resource::<Desk>()
	.add_plugins(art::plugin)
	.add_systems(Last, preferences::save)
	.add_plugins(shell::plugin)
	.add_plugins(smoke::plugin)
	.add_plugins(crate::toast::plugin)
	.add_plugins(camera::plugin)
	.add_systems(Startup, setup_camera)
	.add_systems(OnEnter(AppScreen::Match), |mut desk: ResMut<Desk>| *desk = Desk::default())
	.add_systems(OnExit(AppScreen::Match), despawn_match_hud)
	.add_systems(
		Update,
		(
			sync_layout,
			handle_click,
			tick_capture_light,
			bot_turn,
			tick_clock,
			refresh_view,
			update_hud,
			puzzle_chrome,
			sync_camera_follow,
			camera::camera_input,
			camera::follow_placed,
			camera::apply_board_root,
			screenshot_capture,
			record_division_result,
		)
			.chain()
			.run_if(in_state(AppScreen::Match)),
	)
	.add_systems(
		Update,
		(
			handle_start_match,
			handle_leave_match,
			handle_game_deep_link,
			clear_division_on_game_link,
			remote_sync,
		)
			.chain()
			.before(sync_layout),
	);
	#[cfg(any(target_os = "android", target_os = "ios"))]
	app.add_systems(Update, sync_mobile_wakeup.after(remote_sync));
	insert_ui_font(&mut app);
	app.run();
}

/// Phones sleep between input events; desktop and web keep ticking so bot
/// turns, the clock and hosted-game delivery never stall.
fn winit_settings() -> WinitSettings {
	#[cfg(target_os = "android")]
	{
		WinitSettings::mobile()
	}
	#[cfg(not(target_os = "android"))]
	{
		WinitSettings {
			focused_mode: UpdateMode::Continuous,
			unfocused_mode: UpdateMode::Continuous,
		}
	}
}

// A socket callback does not wake a reactive window. Keep the foreground
// game responsive and restore the platform's offline policy on exit.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn sync_mobile_wakeup(
	play: Res<PlayState>,
	mut settings: ResMut<WinitSettings>,
	mut hosted: Local<bool>,
) {
	if *hosted != play.remote.is_some() {
		*hosted = play.remote.is_some();
		*settings = if *hosted { WinitSettings::continuous() } else { winit_settings() };
	}
}

fn primary_window(cfg: &GameConfig, resolution: WindowResolution) -> Window {
	// iOS owns the window size (safe areas, rotation); the app fills the screen.
	#[cfg(target_os = "ios")]
	{
		let _ = (cfg, resolution);
		Window { title: "Ododo".into(), resizable: false, ..default() }
	}
	#[cfg(target_os = "android")]
	{
		let _ = (cfg, resolution);
		Window {
			title: "Ododo".into(),
			resizable: false,
			mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
			..default()
		}
	}
	#[cfg(not(any(target_os = "ios", target_os = "android")))]
	Window {
		title: "Ododo".into(),
		resolution,
		canvas: Some("#bevy-canvas".into()),
		fit_canvas_to_parent: true,
		prevent_default_event_handling: true,
		visible: cfg.screenshot.is_none() || !cfg!(target_arch = "wasm32"),
		..default()
	}
}

fn puzzle_clear_color(cfg: &GameConfig) -> Color {
	cfg.puzzle.as_ref().map_or(desk::PAPER, |p| rgb(p.theme.background))
}

fn play_state_from_config(cfg: &GameConfig) -> PlayState {
	let screenshot = cfg.screenshot.clone();
	let from_start = cfg.screenshot_from_start || cfg.rules.is_pattern();
	let interactive_setup = (cfg.bot1.is_human() || cfg.bot2.is_human()) && !cfg.skip_setup;
	let (mut game, setup_session) = if cfg.match_id.is_some() {
		// Never draft, deal or log a placeholder match while waiting for the host.
		(Game::empty(cfg.rules), None)
	} else if let Some(spec) = cfg.puzzle.as_ref() {
		match spec.build_game() {
			Ok(g) => (g, None),
			Err(err) => fatal(&err),
		}
	} else if screenshot.is_some() && !from_start {
		(visual::demo_midgame(), None)
	} else if screenshot.is_some() || !interactive_setup {
		(Game::new_with_setup(cfg.rules, cfg.seed, cfg.setup), None)
	} else {
		match SetupSession::begin(cfg) {
			Ok(session) => (Game::empty(cfg.rules), Some(session)),
			Err(err) => fatal(&err),
		}
	};
	if let Some(tc) = cfg.time_control {
		if setup_session.is_none() {
			game.set_time_control(tc);
		}
	}
	let mut play = PlayState {
		history: visual::History::start(&game),
		game,
		setup: setup_session,
		selection: Selection::None,
		log: if screenshot.is_some() && !from_start {
			"P1 ADD orange w2 d2 at center".into()
		} else {
			String::new()
		},
		warning: String::new(),
		last_removals: String::new(),
		flash: visual::CaptureFlash::empty(),
		light: None,
		light_t: 0.0,
		fingerprint: 0,
		deal: cfg
			.puzzle
			.as_ref()
			.filter(|s| *s == crate::puzzle::PuzzleSpec::grove())
			.map(|_| 0),
		search1: ai::Searcher::with_config(cfg.search),
		search2: ai::Searcher::with_config(cfg.search),
		bot_thinking: false,
		from_shell: cfg.show_shell,
		log_meta: play_log_meta(cfg, screenshot.is_some()),
		elapsed_ms: 0,
		game_log: None,
		remote: None,
		hosted_seq: None,
		stamp_board: false,
		last_board_node: None,
		notice: None,
	};
	if play.setup.is_none() {
		begin_play_log(&mut play);
	}
	play
}

fn fatal(err: &str) -> ! {
	#[cfg(target_arch = "wasm32")]
	{
		panic!("{err}");
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		eprintln!("{err}");
		std::process::exit(1);
	}
}

fn search_slice() -> Duration {
	if cfg!(target_arch = "wasm32") {
		Duration::from_millis(8)
	} else {
		Duration::from_secs(60 * 60)
	}
}

#[derive(Resource)]
pub(crate) struct ConfigRes(pub GameConfig);

impl std::ops::Deref for ConfigRes {
	type Target = GameConfig;
	fn deref(&self) -> &GameConfig {
		&self.0
	}
}

#[derive(Resource, Clone)]
struct UiLayout(ViewLayout);

impl std::ops::Deref for UiLayout {
	type Target = ViewLayout;
	fn deref(&self) -> &ViewLayout {
		&self.0
	}
}

#[derive(Resource)]
struct PlayState {
	game: Game,
	setup: Option<SetupSession>,
	selection: Selection,
	log: String,
	warning: String,
	last_removals: String,
	flash: visual::CaptureFlash,
	/// Captured tiles lighting up on the board before they vanish, and
	/// how long (seconds) the light-up has run. UI-only.
	light: Option<visual::CaptureLight>,
	light_t: f32,
	/// Read-only position history (full + pre-capture half positions).
	history: visual::History,
	fingerprint: u64,
	/// Only the bundled Crown Ascent has alternate deals.
	deal: Option<usize>,
	search1: ai::Searcher,
	search2: ai::Searcher,
	bot_thinking: bool,
	from_shell: bool,
	log_meta: Option<PlayLogMeta>,
	elapsed_ms: u64,
	game_log: Option<GameLog>,
	/// Server-hosted `/game/<id>` this match mirrors, if any.
	remote: Option<remote::RemoteSession>,
	/// Last game action recorded in committed UI history, independent of ledger seq.
	hosted_seq: Option<u64>,
	stamp_board: bool,
	/// Last ADD/MOVE landing, for camera follow.
	last_board_node: Option<crate::board::NodeId>,
	notice: Option<(String, f32)>,
}

struct PlayLogMeta {
	path: std::path::PathBuf,
	think_ms: u64,
	pairing: String,
	p1: String,
	p2: String,
	search: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SetupStage {
	Opening(Player),
	Reveal,
	Extend(Player),
	Done,
}

#[derive(Clone)]
struct SetupSession {
	rules: crate::game::RuleSet,
	seed: u64,
	cfg: SetupConfig,
	decks: [Vec<Tile>; 2],
	pick7: [Vec<usize>; 2],
	extend: [Vec<usize>; 2],
	selected: Vec<usize>,
	stage: SetupStage,
}

impl SetupSession {
	// Only a prompt for this seat can open a hosted picker. Another seat
	// committing or reconnecting must not erase the user's local selection.
	fn hosted_prompt(
		current: &mut Option<Self>,
		rules: RuleSet,
		player: Player,
		seed: u64,
		round: apa_kan_view::DraftRound,
		public: [Vec<u8>; 2],
		pool: (Option<[u64; 2]>, &[Vec<apa_kan_view::OwnedSlot>; 2]),
	) -> bool {
		let (starter_seeds, owned) = pool;
		use apa_kan_view::DraftRound;
		let stage = match round {
			DraftRound::Opening => SetupStage::Opening(player),
			DraftRound::Extend => SetupStage::Extend(player),
		};
		if current.as_ref().is_some_and(|s| {
			s.seed == seed
				&& s.cfg.starter_seeds == starter_seeds
				&& s.rules == rules
				&& s.stage == stage
				&& s.pick7
					.iter()
					.zip(&public)
					.all(|(a, b)| a.iter().copied().eq(b.iter().copied().map(usize::from)))
		}) {
			return false;
		}
		let pick7 = match round {
			DraftRound::Extend => public.map(|picks| picks.into_iter().map(usize::from).collect()),
			DraftRound::Opening => [Vec::new(), Vec::new()],
		};
		let cfg = SetupConfig { starter_seeds, ..SetupConfig::for_seed(seed) };
		let decks = if owned.iter().all(Vec::is_empty) {
			deck::collections_for_setup(&rules, starter_seeds, seed, &mut 1)
		} else {
			let Some(seeds) = starter_seeds else { return false };
			let Ok(decks) = apa_kan_tx::owned_decks(&rules, seeds, owned) else { return false };
			decks
		};
		*current = Some(Self {
			rules,
			seed,
			cfg,
			decks,
			pick7,
			extend: [Vec::new(), Vec::new()],
			selected: Vec::new(),
			stage,
		});
		true
	}

	/// UI slots are relative to the displayed pool. Even in the second
	/// round, signed picks use the original deck's indices in tap order.
	fn bench_indices(&self) -> Result<Vec<u8>, String> {
		let player = self
			.actor_player()
			.filter(|_| self.can_confirm())
			.ok_or("Choose a legal bench first.")?;
		let pool = self.pool_tiles();
		let deck = &self.decks[player.index()];
		self.selected
			.iter()
			.map(|&i| {
				pool.get(i)
					.and_then(|tile| deck.iter().position(|t| t.id == tile.id))
					.and_then(|n| u8::try_from(n).ok())
					.ok_or_else(|| "This tile is no longer available.".to_owned())
			})
			.collect()
	}

	fn begin(cfg: &GameConfig) -> Result<Self, String> {
		let mut next_id = 1u32;
		let rules = cfg.rules;
		let decks = deck::collections_for_setup(
			&rules,
			cfg.setup.starter_seeds,
			cfg.setup.deck_seed(cfg.seed),
			&mut next_id,
		);
		Ok(Self {
			rules,
			seed: cfg.seed,
			cfg: cfg.setup,
			decks,
			pick7: [Vec::new(), Vec::new()],
			extend: [Vec::new(), Vec::new()],
			selected: Vec::new(),
			stage: SetupStage::Opening(Player::One),
		})
	}

	fn actor_player(&self) -> Option<Player> {
		match self.stage {
			SetupStage::Opening(p) | SetupStage::Extend(p) => Some(p),
			SetupStage::Reveal | SetupStage::Done => None,
		}
	}

	fn need(&self) -> usize {
		match self.stage {
			SetupStage::Opening(p) => pick_plan(self.decks[p.index()].len()).0,
			SetupStage::Extend(p) => pick_plan(self.decks[p.index()].len()).1,
			SetupStage::Reveal | SetupStage::Done => 0,
		}
	}

	fn reserve_tiles(&self, p: Player) -> Vec<Tile> {
		let used = self.picked_tiles(p, true);
		self.decks[p.index()]
			.iter()
			.copied()
			.filter(|t| !used.iter().any(|u| u.id == t.id))
			.collect()
	}

	fn picked_tiles(&self, p: Player, opening_only: bool) -> Vec<Tile> {
		let deck = &self.decks[p.index()];
		let mut out: Vec<Tile> =
			self.pick7[p.index()].iter().filter_map(|&i| deck.get(i).copied()).collect();
		if !opening_only {
			out.extend(self.extend[p.index()].iter().filter_map(|&i| deck.get(i).copied()));
		}
		out
	}

	fn committed_tiles(&self, p: Player) -> Vec<Tile> {
		match self.stage {
			SetupStage::Opening(_) => Vec::new(),
			SetupStage::Extend(_) | SetupStage::Reveal | SetupStage::Done => {
				self.picked_tiles(p, true)
			}
		}
	}

	fn pool_tiles(&self) -> Vec<Tile> {
		match self.stage {
			SetupStage::Opening(p) => self.decks[p.index()].clone(),
			SetupStage::Extend(p) => self.reserve_tiles(p),
			SetupStage::Reveal | SetupStage::Done => Vec::new(),
		}
	}

	fn candidate_tiles(&self, p: Player) -> Vec<Tile> {
		let mut cur = self.committed_tiles(p);
		let pool = self.pool_tiles();
		for &i in &self.selected {
			if let Some(t) = pool.get(i) {
				cur.push(*t);
			}
		}
		cur
	}

	/// Test the exact physical cards that would remain for a joint completion.
	/// Another tile with the same artwork is still an available choice.
	fn validate_selection(&self, p: Player, chosen: &[Tile]) -> Result<(), String> {
		let remaining: Vec<_> = self.decks[p.index()]
			.iter()
			.copied()
			.filter(|t| !chosen.iter().any(|u| t.id == u.id))
			.collect();
		deck::validate_draft(&self.rules, chosen, &remaining)
	}

	fn check_round(&self, p: Player) -> Result<(), String> {
		if self.selected.len() != self.need() {
			return Err(format!("Choose {} tiles this round.", self.need()));
		}
		self.validate_selection(p, &self.candidate_tiles(p))
	}

	fn can_confirm(&self) -> bool {
		self.actor_player().is_none_or(|p| self.check_round(p).is_ok())
	}

	fn toggle(&mut self, index: usize) -> Result<(), String> {
		let Some(p) = self.actor_player() else {
			return Ok(());
		};
		if let Some(pos) = self.selected.iter().position(|&i| i == index) {
			self.selected.remove(pos);
			return Ok(());
		}
		if self.selected.len() >= self.need() {
			return Err(format!("already picked {} tiles", self.need()));
		}
		let pool = self.pool_tiles();
		let Some(tile) = pool.get(index).copied() else {
			return Err("no tile there".into());
		};
		let mut chosen = self.candidate_tiles(p);
		chosen.push(tile);
		self.validate_selection(p, &chosen)
			.map_err(|why| format!("Pick rejected · {why}"))?;
		self.selected.push(index);
		Ok(())
	}

	fn visible_bench(&self, p: Player) -> Vec<Tile> {
		match self.stage {
			SetupStage::Opening(cur) if cur == p => self.candidate_tiles(p),
			SetupStage::Opening(_) => Vec::new(),
			SetupStage::Extend(cur) if cur == p => self.candidate_tiles(p),
			SetupStage::Reveal | SetupStage::Extend(_) | SetupStage::Done => {
				self.picked_tiles(p, true)
			}
		}
	}

	fn auto_pick(&mut self, p: Player) {
		let (opening, ext) = pick_plan(self.decks[p.index()].len());
		match self.stage {
			SetupStage::Opening(cur) if cur == p => {
				let tiles = pick_from_pool(
					&self.decks[p.index()],
					opening,
					&[],
					&[],
					ext,
					p,
					&self.rules,
					self.cfg.pick,
					self.cfg.limit,
					self.cfg.deck_seed(self.seed) ^ 0x0707,
					self.cfg.search_for(p),
				);
				self.pick7[p.index()] = indices_of(&self.decks[p.index()], &tiles);
				self.selected.clear();
				self.stage = next_after_opening(p);
			}
			SetupStage::Extend(cur) if cur == p => {
				let mine7 = self.picked_tiles(p, true);
				let opp7 = self.picked_tiles(p.other(), true);
				let reserves = self.reserve_tiles(p);
				let tiles = pick_from_pool(
					&reserves,
					ext,
					&mine7,
					&opp7,
					0,
					p,
					&self.rules,
					self.cfg.pick,
					self.cfg.limit,
					self.cfg.deck_seed(self.seed) ^ 0xE4E4,
					self.cfg.search_for(p),
				);
				self.extend[p.index()] = indices_of(&self.decks[p.index()], &tiles);
				self.selected.clear();
				self.stage = next_after_extend(p);
			}
			_ => {}
		}
	}

	fn confirm_human(&mut self) -> Result<(), String> {
		match self.stage {
			SetupStage::Reveal => {
				self.stage = SetupStage::Extend(Player::One);
				self.selected.clear();
				return Ok(());
			}
			SetupStage::Done => return Ok(()),
			SetupStage::Opening(_) | SetupStage::Extend(_) => {}
		}
		let Some(p) = self.actor_player() else {
			return Ok(());
		};
		self.check_round(p)?;
		match self.stage {
			SetupStage::Opening(_) => {
				self.pick7[p.index()] = self.selected.clone();
				self.selected.clear();
				self.stage = next_after_opening(p);
			}
			SetupStage::Extend(_) => {
				let reserves = self.reserve_tiles(p);
				let chosen: Vec<Tile> =
					self.selected.iter().filter_map(|&i| reserves.get(i).copied()).collect();
				self.extend[p.index()] = indices_of(&self.decks[p.index()], &chosen);
				self.selected.clear();
				self.stage = next_after_extend(p);
			}
			SetupStage::Reveal | SetupStage::Done => {}
		}
		Ok(())
	}

	fn is_ready(&self) -> bool {
		matches!(self.stage, SetupStage::Done)
	}

	fn finish(self) -> SetupRecord {
		let tiles = |deck: &[Tile], idx: &[usize]| {
			idx.iter().filter_map(|&i| deck.get(i).copied()).collect::<Vec<_>>()
		};
		let mut record = SetupRecord {
			decks: self.decks.clone(),
			pick7: [tiles(&self.decks[0], &self.pick7[0]), tiles(&self.decks[1], &self.pick7[1])],
			extend: [
				tiles(&self.decks[0], &self.extend[0]),
				tiles(&self.decks[1], &self.extend[1]),
			],
			strategy: self.cfg.pick,
			deck_seed: self.cfg.deck_seed(self.seed),
			starter_seeds: self.cfg.starter_seeds,
			diagnostics: crate::deck::DraftDiagnostics::default(),
		};
		record.refresh_bench_stats(&self.rules);
		record
	}

	fn prompt(&self) -> String {
		let book = visual::format_book_line(&self.rules)
			.map(|b| format!("{b} | "))
			.unwrap_or_default();
		match self.stage {
			SetupStage::Opening(p) => format!(
				"{book}{}: pick {} tiles for your bench ({})",
				p.label(),
				self.need(),
				with_bench_caps(&self.rules, || visual::format_setup_cap(&self.candidate_tiles(p)))
			),
			SetupStage::Reveal => {
				format!(
					"{book}Both 7-tile benches are public. Click confirm to pick 4 from reserves."
				)
			}
			SetupStage::Done => "Starting...".into(),
			SetupStage::Extend(p) => format!(
				"{book}{}: pick {} from reserves ({})",
				p.label(),
				self.need(),
				with_bench_caps(&self.rules, || visual::format_setup_cap(&self.candidate_tiles(p)))
			),
		}
	}
}

fn next_after_opening(p: Player) -> SetupStage {
	match p {
		Player::One => SetupStage::Opening(Player::Two),
		Player::Two => SetupStage::Reveal,
	}
}

fn next_after_extend(p: Player) -> SetupStage {
	match p {
		Player::One => SetupStage::Extend(Player::Two),
		Player::Two => SetupStage::Done,
	}
}

fn indices_of(deck: &[Tile], chosen: &[Tile]) -> Vec<usize> {
	chosen.iter().filter_map(|t| deck.iter().position(|d| d.id == t.id)).collect()
}

#[derive(Resource)]
struct RngRes(StdRng);

#[derive(Resource)]
struct BotClock {
	wait: f32,
}

#[derive(Resource)]
struct ShotState {
	frames: u32,
	requested_at: u32,
	requested: bool,
	finished: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Selection {
	None,
	Bench(usize),
	Spawn(NodeId),
	Piece(NodeId),
}

#[derive(Component)]
struct DynamicView;

fn setup_camera(mut commands: Commands) {
	commands.spawn(Camera2d::default());
}

#[derive(Component)]
struct PuzzleHudRoot;

#[derive(Component, Clone, Copy)]
enum PuzzleBtn {
	Home,
	Recenter,
	Undo,
	Deal,
	Retry,
	GiveUp,
}

fn puzzle_chrome(
	mut leave: MessageWriter<LeaveMatch>,
	mut commands: Commands,
	font: Res<UiFont>,
	existing: Query<Entity, With<PuzzleHudRoot>>,
	mut desk: ResMut<Desk>,
	mut clicks: Query<(&Interaction, &PuzzleBtn), Changed<Interaction>>,
	cfg: Res<ConfigRes>,
	mut play: ResMut<PlayState>,
	mut cam: ResMut<camera::BoardCamera>,
	layout: Res<UiLayout>,
	windows: Query<&Window>,
	keys: Res<ButtonInput<KeyCode>>,
) {
	if !play.game.rules().solo || desk.covered() {
		for e in &existing {
			commands.entity(e).despawn();
		}
		return;
	}
	if layout.is_changed() {
		for e in &existing {
			commands.entity(e).despawn();
		}
	}
	let narrow = layout.width < 525.;
	if layout.is_changed() || existing.iter().next().is_none() {
		let root = commands
			.spawn((
				PuzzleHudRoot,
				Node {
					position_type: PositionType::Absolute,
					top: Val::Px(8.0),
					right: Val::Px(8.0),
					flex_direction: FlexDirection::Row,
					column_gap: Val::Px(4.0),
					..default()
				},
			))
			.id();
		for (btn, label) in [
			(PuzzleBtn::Home, "Home"),
			(PuzzleBtn::Recenter, if narrow { "Fit" } else { "Recenter" }),
			(PuzzleBtn::Undo, "Undo"),
			(PuzzleBtn::Retry, "Retry"),
			(PuzzleBtn::Deal, if narrow { "Deal" } else { "Next deal" }),
			(PuzzleBtn::GiveUp, "Give up"),
		] {
			if (matches!(btn, PuzzleBtn::Deal) && play.deal.is_none())
				|| (narrow && matches!(btn, PuzzleBtn::GiveUp))
			{
				continue;
			}
			let child = commands
				.spawn((
					Button,
					btn,
					Node {
						padding: UiRect::axes(
							Val::Px(if narrow { 6. } else { 10. }),
							Val::Px(11.0),
						),
						border_radius: BorderRadius::all(Val::Px(4.0)),
						..default()
					},
					BackgroundColor(Color::srgba(0.94, 0.95, 0.84, 0.115)),
				))
				.with_children(|p| {
					p.spawn((
						Text::new(label),
						ui_text_font(&font, if narrow { 14. } else { 15. }),
						TextColor(Color::srgb(0.93, 0.94, 0.88)),
					));
				})
				.id();
			commands.entity(root).add_child(child);
		}
	}
	let vs = windows
		.iter()
		.next()
		.map(|w| [w.width().max(1.0), w.height().max(1.0)])
		.unwrap_or([1280.0, 900.0]);
	let command = clicks
		.iter_mut()
		.find_map(|(i, b)| (*i == Interaction::Pressed).then_some(*b))
		.or_else(|| keys.just_pressed(KeyCode::KeyR).then_some(PuzzleBtn::Retry))
		.or_else(|| {
			keys.any_just_pressed([KeyCode::KeyZ, KeyCode::KeyU]).then_some(PuzzleBtn::Undo)
		});
	let Some(btn) = command else {
		return;
	};
	desk.cancel_tap();
	match btn {
		PuzzleBtn::Home => {
			leave.write(LeaveMatch);
		}
		PuzzleBtn::Recenter => camera::fit_now(&mut cam, &play, &layout, vs),
		PuzzleBtn::Retry | PuzzleBtn::Deal => {
			if let (PuzzleBtn::Deal, Some(i)) = (btn, &mut play.deal) {
				*i = (*i + 1) % crate::puzzle::crown::DEALS;
			}
			retry_puzzle(&mut play, &cfg.0);
			camera::fit_now(&mut cam, &play, &layout, vs);
		}
		PuzzleBtn::Undo => {
			// A manual Give up changes only status and consumes no action.
			if play.history.entries.len() > 1
				&& play
					.history
					.entries
					.last()
					.is_some_and(|h| h.game.status() == play.game.status())
			{
				play.history.entries.pop();
			}
			if let Some(last) = play.history.entries.last() {
				play.game = last.game.clone();
				clear_puzzle_input(&mut play);
				cam.follow = None;
			}
		}
		PuzzleBtn::GiveUp => {
			play.game.fail_puzzle();
			clear_puzzle_input(&mut play);
		}
	}
}

fn sync_camera_follow(
	play: Res<PlayState>,
	mut cam: ResMut<camera::BoardCamera>,
	layout: Res<UiLayout>,
	mut seen: Local<Option<crate::board::NodeId>>,
) {
	if play.game.rules().solo && play.last_board_node != *seen {
		*seen = play.last_board_node;
		if let Some(id) = play.last_board_node {
			camera::note_placed(&mut cam, &layout.0, play.game.board().position(id));
		}
	}
}

fn despawn_match_hud(
	mut commands: Commands,
	hud: Query<
		Entity,
		// BoardRoot and the enlarged tile own their meshes. Removing a
		// root recursively removes its children in the same command.
		(
			Without<ChildOf>,
			Or<(
				With<desk::Chrome>,
				With<PuzzleHudRoot>,
				With<DynamicView>,
				With<camera::BoardRoot>,
			)>,
		),
	>,
) {
	for e in &hud {
		commands.entity(e).despawn();
	}
}

fn sync_layout(
	windows: Query<&Window>,
	mut layout: ResMut<UiLayout>,
	mut play: ResMut<PlayState>,
	mut clear: ResMut<ClearColor>,
	cfg: Res<ConfigRes>,
	desk: Res<Desk>,
	time: Res<Time>,
) {
	let Some(w) = windows.iter().next() else { return };
	let mut next = desk::Layout::new(w.width(), w.height())
		.view(play.game.rules().bag_size as usize, play.game.rules().solo);
	puzzle_view::size_tiles(&mut next, &play.game);
	if layout.0 != next {
		layout.0 = next;
		play.fingerprint = 0;
	}
	let col = if !desk.show_board() { desk::PAPER } else { puzzle_clear_color(&cfg) };
	if clear.0 != col {
		clear.0 = col
	}
	if let Some((_, ttl)) = &mut play.notice {
		*ttl -= time.delta_secs();
		if *ttl <= 0. {
			play.notice = None;
		}
	}
}

fn world_v(layout: &ViewLayout, p: [f64; 2]) -> Vec2 {
	let w = layout.board_to_world(p);
	Vec2::new(w[0], w[1])
}

fn step_history(play: &mut PlayState, forward: bool) {
	if forward {
		play.history.forward();
	} else {
		play.history.back();
	}
	play.selection = Selection::None;
	play.warning.clear();
	// Leaving live ends the light-up (same as clicking during it).
	if !play.history.is_live() {
		play.light = None;
	}
}

fn try_click_setup(play: &mut PlayState, layout: &ViewLayout, pos: Vec2) {
	let Some(session) = play.setup.as_mut() else {
		return;
	};
	let pool_len = session.pool_tiles().len();
	if let Some(i) = hit_setup_grid(pool_len, layout, pos) {
		match session.toggle(i) {
			Ok(()) => {
				play.warning.clear();
				if play.remote.is_none() {
					play.log = session.prompt();
				}
			}
			Err(err) => play.warning = err,
		}
	}
}

fn hit_setup_grid(len: usize, layout: &ViewLayout, pos: Vec2) -> Option<usize> {
	let l = desk::Layout::new(layout.width, layout.height);
	(0..len).find(|&i| {
		let (p, r) = l.grid(i, len);
		pos.distance(p) <= r + 4.
	})
}

fn complete_setup_if_ready(play: &mut PlayState, time_control: Option<crate::clock::TimeControl>) {
	if play.remote.is_some() {
		return;
	}
	let Some(session) = play.setup.take() else {
		return;
	};
	if !session.is_ready() {
		play.setup = Some(session);
		return;
	}
	let rules = session.rules;
	let seed = session.seed;
	let rec = session.finish();
	play.game = Game::from_setup_record(rules, seed, rec);
	if let Some(tc) = time_control {
		play.game.set_time_control(tc);
	}
	play.history = visual::History::start(&play.game);
	play.log = "Setup complete. 11-tile benches are public.".into();
	play.warning.clear();
	play.selection = Selection::None;
	play.fingerprint = 0;
	begin_play_log(play);
}

fn try_click(play: &mut PlayState, layout: &ViewLayout, hud_pos: Vec2, board_pos: Vec2) {
	let current = play.game.current_player();
	let pos = hud_pos;
	if let Some(idx) = hit_bench(&play.game, layout, current, pos) {
		match play.selection {
			Selection::Spawn(node) => {
				attempt_add(play, idx, node);
			}
			_ => {
				play.selection = Selection::Bench(idx);
				play.warning.clear();
				update_add_warning(play);
			}
		}
		return;
	}
	if let Some(node) = hit_node(&play.game, layout, board_pos) {
		match play.selection {
			// Legal targets come from the engine (team spawn zones, suicide
			// bans). Other empty spawn-zone nodes still try the ADD so the
			// engine's reason shows up as the warning.
			Selection::Bench(idx)
				if play.game.tile_at(node).is_none()
					&& (play.game.add_target_nodes_for(idx).contains(&node)
						|| visual::node_mark(&play.game, node) != visual::NodeMark::Plain
							&& visual::node_mark(&play.game, node) != visual::NodeMark::Center) =>
			{
				attempt_add(play, idx, node);
				return;
			}
			Selection::Piece(from) => {
				if play.game.legal_destinations(from).contains(&node) {
					apply_action(play, Action::Move { from, to: node });
					return;
				}
				if play.game.legal_swap_partners(from).contains(&node) {
					apply_action(play, Action::Swap { from, to: node });
					return;
				}
				if play.game.rules().is_pattern()
					&& play
						.game
						.tile_at(from)
						.is_some_and(|t| play.game.no_return_blocks(t.id, node))
				{
					play.warning = "That tile left this site in the last two actions.".into();
					return;
				}
			}
			_ => {}
		}
		if let Some(tile) = play.game.tile_at(node) {
			if !play.game.rules().is_pattern()
				&& play.game.legal_converts().contains(&Action::Convert { node })
			{
				apply_action(play, Action::Convert { node });
				return;
			}
			if !play.game.rules().is_pattern()
				&& play.game.legal_claims().contains(&Action::Claim { node })
			{
				apply_action(play, Action::Claim { node });
				return;
			}
			if tile.owner == current {
				play.selection = Selection::Piece(node);
				play.warning.clear();
				return;
			}
		} else if play.game.add_target_nodes().contains(&node) {
			play.selection = Selection::Spawn(node);
			update_add_warning(play);
			return;
		} else if let visual::NodeMark::TeamSpawn(team) = visual::node_mark(&play.game, node) {
			play.selection = Selection::None;
			play.warning = if team == current {
				format!("No legal ADD at home site {node}.")
			} else {
				format!("Site {node} belongs to {}. Add at home.", team.label())
			};
			return;
		}
	}
	play.selection = Selection::None;
	play.warning.clear();
}

fn attempt_add(play: &mut PlayState, bench_index: usize, node: NodeId) {
	apply_action(play, Action::Add { bench_index, node });
}

fn apply_action(play: &mut PlayState, action: Action) {
	apply_action_with_stats(play, action, None);
}

fn clear_puzzle_input(play: &mut PlayState) {
	play.selection = Selection::None;
	play.log.clear();
	play.warning.clear();
	play.last_removals.clear();
	play.flash = visual::CaptureFlash::empty();
	play.light = None;
	play.light_t = 0.;
	play.fingerprint = 0;
	play.bot_thinking = false;
	play.last_board_node = None;
	play.notice = None;
}

fn retry_puzzle(play: &mut PlayState, cfg: &GameConfig) {
	let Some(spec) = cfg.puzzle.as_ref() else {
		return;
	};
	let next = match play.deal {
		Some(i) => crate::puzzle::crown::deal(spec, i).build_game(),
		None => spec.build_game(),
	};
	match next {
		Ok(game) => {
			play.game = game;
			play.history = visual::History::start(&play.game);
			clear_puzzle_input(play);
		}
		Err(err) => play.warning = err,
	}
}

fn apply_action_with_stats(play: &mut PlayState, action: Action, stats: Option<SearchStats>) {
	if let Some(r) = &mut play.remote {
		if !r.session.incoming() {
			remote::stamp("input");
		}
		match r.act(action) {
			Ok(true) => present_hosted(play),
			Ok(false) => {
				play.selection = Selection::None;
				play.warning.clear();
			}
			Err(err) => play.warning = err,
		}
		return;
	}
	let piece = bench_log::piece_for_action(&play.game, action);
	let partner = bench_log::partner_for_action(&play.game, action);
	let mover = play.game.current_player();
	let half = if play.game.rules().solo { None } else { play.game.half_position(action) };
	let route = match action {
		Action::Move { from, to } => play.game.move_path(from, to).unwrap_or_default(),
		_ => Vec::new(),
	};
	match play.game.apply(action) {
		Ok(outcome) => {
			if let Some(notice) = feedback::effects(&play.game, &outcome) {
				play.notice = Some(notice);
			} else if !play.game.rules().solo {
				let notes = crate::events::for_outcome(&outcome, &play.game);
				if !notes.is_empty() {
					let message =
						notes.iter().map(|n| n.title.as_str()).collect::<Vec<_>>().join("  ");
					play.notice = Some((message, 2.2));
				} else if let Action::Add { node, .. } | Action::Move { to: node, .. } = action {
					let piece = play
						.game
						.tile_at(node)
						.map(|t| t.character.as_str())
						.filter(|n| !n.is_empty() && *n != "faceless")
						.map(|n| n.replace('-', " "))
						.unwrap_or_else(|| "a tile".into());
					let verb =
						if matches!(action, Action::Add { .. }) { "placed" } else { "moved" };
					play.notice = Some((format!("{} {verb} {piece}.", mover.label()), 1.65));
				}
			}
			if play.game.rules().solo && !outcome.removals.is_empty() {
				play.notice = Some(("Captured tiles return to your hand.".into(), 2.4));
			} else if !play.game.last_bot_moves().is_empty() {
				play.notice = Some(("The red rival moved one step.".into(), 1.8));
			}
			play.flash = visual::CaptureFlash::from_outcome(&outcome);
			play.light =
				visual::CaptureLight::from_action(action, &outcome).map(|l| l.with_route(route));
			play.light_t = 0.0;
			let desc = visual::action_desc(mover, action);
			let pending = half.zip(play.light.clone());
			let PlayState { history, game, .. } = &mut *play;
			history.record(&desc, pending, game);
			if game.rules().solo {
				crate::shell::puzzles::record_completion(
					game,
					history.entries.iter().skip(1).filter(|e| !e.half).count(),
				);
			}
			play.log = outcome.log_line.clone();
			if outcome.removals.is_empty() {
				play.last_removals.clear();
			} else {
				play.last_removals = outcome
					.removals
					.iter()
					.map(|r| {
						format!(
							"{} {} gone at {} (m{} / x{})",
							r.tile.owner.label(),
							r.tile.kind_label(),
							r.node,
							r.matches,
							r.mismatches
						)
					})
					.collect::<Vec<_>>()
					.join(visual::HUD_SEP);
			}
			play.selection = Selection::None;
			play.warning.clear();
			play.bot_thinking = false;
			play.last_board_node = match action {
				Action::Add { node, .. }
				| Action::Move { to: node, .. }
				| Action::Swap { to: node, .. } => Some(node),
				_ => play.last_board_node,
			};
			if play.game.last_turn_completed() {
				play.game.credit_increment(outcome.player);
			}
			play.search1.advance(&play.game);
			play.search2.advance(&play.game);
			record_play_action(play, action, piece, partner, &outcome, stats);
		}
		Err(err) => {
			play.warning = err;
		}
	}
}

fn play_log_meta(cfg: &GameConfig, screenshot: bool) -> Option<PlayLogMeta> {
	if screenshot || cfg.games_log_off || cfg.puzzle.is_some() || cfg.match_id.is_some() {
		return None;
	}
	let path = cfg.games_log.clone().unwrap_or_else(|| play_log::new_path(cfg.seed));
	let p1 = cfg.bot1.name();
	let p2 = cfg.bot2.name();
	Some(PlayLogMeta {
		path,
		think_ms: cfg.think.as_millis() as u64,
		pairing: format!("{p1} vs {p2}"),
		p1: p1.to_string(),
		p2: p2.to_string(),
		search: cfg.search.label(),
	})
}

fn begin_play_log(play: &mut PlayState) {
	let Some(meta) = play.log_meta.as_ref() else {
		return;
	};
	if play.game_log.is_some() {
		return;
	}
	let mut log = GameLog::begin(
		1,
		meta.pairing.clone(),
		meta.p1.clone(),
		meta.p2.clone(),
		meta.think_ms,
		"default",
		&play.game,
	);
	log.p1_search = meta.search.clone();
	log.p2_search = meta.search.clone();
	let path = meta.path.clone();
	play.game_log = Some(log);
	if let Some(log) = play.game_log.as_ref() {
		if let Err(err) = play_log::write_log(&path, log) {
			eprintln!("{err}");
		} else {
			eprintln!("game log: {}", path.display());
		}
	}
}

fn record_play_action(
	play: &mut PlayState,
	action: Action,
	piece: Option<crate::game::Tile>,
	partner: Option<crate::game::Tile>,
	outcome: &crate::game::ActionOutcome,
	stats: Option<SearchStats>,
) {
	let Some(log) = play.game_log.as_mut() else {
		return;
	};
	if let Some(st) = stats {
		log.push_action_with_search_partner(action, piece, partner, outcome, &play.game, st);
	} else {
		log.push_action_partner(action, piece, partner, outcome, &play.game);
	}
	if log.time_control.is_some() {
		if let Some(last) = log.actions.last_mut() {
			last.elapsed_ms = Some(std::mem::take(&mut play.elapsed_ms));
		}
	}
	save_play_log(play);
}

fn save_play_log(play: &mut PlayState) {
	let Some(log) = play.game_log.as_mut() else {
		return;
	};
	if play.game.status().is_over() {
		log.finish(&play.game, bench_log::low_value_of(&play.game));
	}
	let path = play.log_meta.as_ref().map(|m| m.path.clone());
	if let (Some(path), Some(log)) = (path, play.game_log.as_ref()) {
		if let Err(err) = play_log::write_log(&path, log) {
			eprintln!("{err}");
		}
	}
}

fn update_add_warning(play: &mut PlayState) {
	let player = play.game.current_player();
	match play.selection {
		Selection::Spawn(node) => {
			let risky =
				play.game.bench(player).iter().any(|t| play.game.would_overwhelm_add(*t, node));
			if !risky {
				play.warning = format!("Spawn {node}: pick an unplaced deck tile to ADD.");
			} else {
				play.warning = "Some tiles would be lost here.".into();
			}
		}
		Selection::Bench(idx) => {
			if let Some(tile) = play.game.bench(player).get(idx).copied() {
				let targets = play.game.add_target_nodes_for(idx);
				let bad: Vec<String> = targets
					.iter()
					.copied()
					.filter(|&s| play.game.would_overwhelm_add(tile, s))
					.map(|s| s.to_string())
					.collect();
				if targets.is_empty() {
					play.warning = "No legal site for this tile.".into();
				} else if bad.is_empty() {
					play.warning = format!("Selected {} - click an ADD marker.", tile.kind_label());
				} else {
					play.warning = format!("Trade · Your tile falls at {}.", bad.join(", "));
				}
			}
		}
		_ => play.warning.clear(),
	}
}

fn hit_node(game: &Game, layout: &ViewLayout, pos: Vec2) -> Option<NodeId> {
	let mut best = None;
	let mut best_d = f32::INFINITY;
	for id in 0..game.board().node_count() as NodeId {
		let p = world_v(layout, game.board().position(id));
		let d = pos.distance_squared(p);
		let rad = if game.tile_at(id).is_some() {
			layout.tile_radius + 4.0
		} else {
			(layout.tile_radius * 0.74).max(17.)
		};
		if d <= rad * rad && d < best_d {
			best_d = d;
			best = Some(id);
		}
	}
	best
}

fn hit_bench(game: &Game, layout: &ViewLayout, player: Player, pos: Vec2) -> Option<usize> {
	let l = desk::Layout::new(layout.width, layout.height);
	let bench = game.bench(player);
	(0..bench.len()).find(|&i| {
		let (p, r) = l.rack(player, i, bench.len(), game.rules().solo);
		pos.distance(p) <= r + 2.
	})
}

fn bot_turn(
	time: Res<Time>,
	mut clock: ResMut<BotClock>,
	cfg: Res<ConfigRes>,
	mut play: ResMut<PlayState>,
	mut rng: ResMut<RngRes>,
) {
	if cfg.screenshot.is_some() || play.remote.is_some() {
		return;
	}
	if play.setup.is_some() {
		complete_setup_if_ready(&mut play, cfg.time_control);
		let human_waiting = match play.setup.as_ref().map(|s| s.stage) {
			Some(SetupStage::Opening(p) | SetupStage::Extend(p)) => cfg.actor(p).is_human(),
			Some(SetupStage::Reveal | SetupStage::Done) | None => false,
		};
		if human_waiting {
			clock.wait = cfg.delay.as_secs_f32();
			return;
		}
		if play.setup.is_none() {
			return;
		}
		clock.wait -= time.delta().as_secs_f32();
		if clock.wait > 0.0 {
			return;
		}
		clock.wait = cfg.delay.as_secs_f32();
		if let Some(session) = play.setup.as_mut() {
			match session.stage {
				SetupStage::Reveal => {
					let _ = session.confirm_human();
				}
				SetupStage::Opening(p) | SetupStage::Extend(p) => {
					session.auto_pick(p);
				}
				SetupStage::Done => {}
			}
		}
		let prompt = play.setup.as_ref().map(|s| s.prompt()).unwrap_or_default();
		play.log = prompt;
		play.warning.clear();
		complete_setup_if_ready(&mut play, cfg.time_control);
		return;
	}
	if play.game.status().is_over() {
		play.bot_thinking = false;
		return;
	}
	// Let a capture light-up finish before the next bot move (desktop only;
	// headless play and benches never construct a light-up).
	if play.light.is_some() {
		return;
	}
	// Bots wait while you look back through the history.
	if !play.history.is_live() {
		return;
	}
	let actor = cfg.actor(play.game.current_player());
	if actor.is_human() {
		clock.wait = cfg.delay.as_secs_f32();
		play.bot_thinking = false;
		return;
	}
	if !play.bot_thinking {
		clock.wait -= time.delta().as_secs_f32();
		if clock.wait > 0.0 {
			return;
		}
	}
	play.bot_thinking = true;
	let player = play.game.current_player();
	let think = cfg.think;
	let slice = search_slice();
	let (action, stats) = {
		let PlayState { game, search1, search2, .. } = &mut *play;
		let searcher = match player {
			Player::One => search1,
			Player::Two => search2,
		};
		let action = searcher.think_slice(game, actor, &mut rng.0, SearchLimit::Time(think), slice);
		let stats = searcher.stats();
		(action, stats)
	};
	let Some(action) = action else {
		return;
	};
	play.bot_thinking = false;
	clock.wait = cfg.delay.as_secs_f32();
	apply_action_with_stats(&mut play, action, Some(stats));
}

fn tick_clock(time: Res<Time>, mut play: ResMut<PlayState>) {
	if play.remote.is_some()
		|| play.setup.is_some()
		|| play.game.clock().is_none()
		|| play.game.status().is_over()
	{
		return;
	}
	let ms = (time.delta_secs() * 1000.0).round() as u64;
	if ms == 0 {
		return;
	}
	let player = play.game.current_player();
	let Ok(tick) = play.game.apply_elapsed(player, ms) else {
		return;
	};
	play.elapsed_ms = play.elapsed_ms.saturating_add(ms);
	if tick == crate::clock::ClockTick::Flagged {
		let elapsed = play.elapsed_ms;
		if let Some(log) = play.game_log.as_mut() {
			log.flag_elapsed_ms = Some(elapsed);
		}
		save_play_log(&mut play);
		play.log = "flag-fall".into();
		play.bot_thinking = false;
		play.fingerprint = 0;
	}
}

fn handle_start_match(
	mut starts: MessageReader<StartMatch>,
	mut cfg: ResMut<ConfigRes>,
	mut play: ResMut<PlayState>,
	mut rng: ResMut<RngRes>,
	mut clock: ResMut<BotClock>,
	mut layout: ResMut<UiLayout>,
	mut cam: ResMut<camera::BoardCamera>,
	mut clear: ResMut<ClearColor>,
	mut screen: ResMut<NextState<AppScreen>>,
) {
	let Some(next) = starts.read().map(|StartMatch { cfg }| cfg.clone()).last() else {
		return;
	};
	cfg.0 = next.clone();
	*play = play_state_from_config(&next);
	play.from_shell = true;
	rng.0 = StdRng::seed_from_u64(next.seed ^ 0xA5A5_A5A5);
	clock.wait = next.delay.as_secs_f32();
	layout.0 = ViewLayout::from_window_with_deck(
		layout.width,
		layout.height,
		play.game.rules().bag_size as usize,
	);
	*cam = camera::BoardCamera::from_config(&next);
	*clear = ClearColor(puzzle_clear_color(&next));
	screen.set(AppScreen::Match);
}

/// Present exactly the position validated by the session. Its tentative
/// capture data is reversible. A promotion skips this function entirely.
fn present_hosted(play: &mut PlayState) {
	let Some(r) = &play.remote else { return };
	let Some(game) = r.session.game().cloned() else { return };
	let outcome = r.session.provisional().cloned();
	show_hosted_position(play, game, outcome.as_ref());
}

fn show_hosted_position(
	play: &mut PlayState,
	game: Game,
	outcome: Option<&crate::game::ActionOutcome>,
) {
	play.flash = outcome
		.map(visual::CaptureFlash::from_outcome)
		.unwrap_or_else(visual::CaptureFlash::empty);
	play.light = outcome.and_then(|o| {
		let mut light = visual::CaptureLight::from_action(o.action, o)?;
		if let Action::Move { from, to } = o.action {
			light = light.with_route(play.game.move_path(from, to).unwrap_or_default());
		}
		Some(light)
	});
	play.light_t = 0.;
	play.last_board_node = match outcome.map(|o| o.action) {
		Some(
			Action::Add { node, .. }
			| Action::Move { to: node, .. }
			| Action::Swap { to: node, .. },
		) => Some(node),
		_ => None,
	};
	play.game = game;
	play.selection = Selection::None;
	play.warning.clear();
	play.notice = outcome.and_then(|o| feedback::effects(&play.game, o));
	play.fingerprint = 0;
	play.stamp_board = true;
}

fn record_hosted_position(play: &mut PlayState, seq: u64, confirmed: &Game) {
	match play.hosted_seq {
		None => play.history = visual::History::start(confirmed),
		Some(previous) if previous < seq => play.history.record("Hosted move", None, confirmed),
		_ => return,
	}
	play.hosted_seq = Some(seq);
}

fn remote_sync(
	time: Res<Time<Real>>,
	host: Res<shell::HostRes>,
	mut lifecycle: MessageReader<bevy::window::AppLifecycle>,
	mut play: ResMut<PlayState>,
	mut desk: ResMut<Desk>,
	mut lobby: ResMut<shell::ShellState>,
) {
	use bevy::window::AppLifecycle;
	while let Some(created) = remote::created() {
		match created {
			Ok(id) => {
				if !id.starts_with("rank-v1-") {
					share_invite(&remote::game_link(&host.0, &id));
				}
				crate::platform::push_incoming_url(format!("/game/{id}"));
			}
			Err(message) => lobby.set_notice(format!("Could not create a hosted game: {message}")),
		}
	}
	let play = &mut *play;
	let Some(r) = &mut play.remote else { return };
	for event in lifecycle.read() {
		match event {
			AppLifecycle::WillSuspend | AppLifecycle::Suspended => r.session.cancel_reply(),
			AppLifecycle::Running if r.loaded => r.resume(),
			_ => {}
		}
	}
	let update = r.tick(time.elapsed().as_millis() as u64);
	let picker_changed = match (r.player(), r.bench_prompt(), r.session.view()) {
		(Some(player), Some((seed, round, public)), Some(v)) => {
			let (Ok(rules), Ok(seeds)) = (v.rule_set(), apa_kan_tx::starter_seeds(v.v, &v.seats))
			else {
				play.warning = "Incompatible hosted deck".into();
				return;
			};
			SetupSession::hosted_prompt(
				&mut play.setup,
				rules,
				player,
				seed,
				round,
				public,
				(seeds, &v.owned),
			)
		}
		_ => play.setup.take().is_some(),
	};
	if picker_changed {
		desk.cancel_tap();
		desk.enlarged = None;
		play.warning.clear();
		play.fingerprint = 0;
	}
	if let Some(confirmed) = update.committed {
		if let Some(view) = r.session.view() {
			play.log = format!(
				"Game {} · {} vs {} · tx {}",
				r.id, r.labels[0], r.labels[1], view.ledger.seq
			);
			if let Some(seq) = view.game.as_ref().map(|position| position.seq) {
				record_hosted_position(play, seq, &confirmed);
			}
		}
	}
	if update.present {
		present_hosted(play);
	}
	if update.corrected {
		desk.cancel_tap();
		desk.enlarged = None;
		play.notice = Some(("Position updated. Pending move cleared.".into(), 2.5));
	}
	if let Some(message) = update.warning {
		play.warning = message;
	}
}

/// Put the invite link where the creator can copy it: clipboard + console on
/// web, stdout on desktop. Bevy text is not selectable.
fn share_invite(link: &str) {
	#[cfg(target_arch = "wasm32")]
	{
		web_sys::console::log_1(&format!("Ododo invite: {link}").into());
		if let Some(w) = web_sys::window() {
			let _ = w.navigator().clipboard().write_text(link);
		}
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		println!("Ododo invite: {link}");
	}
}

/// A `/game/<id>` link replaces any Divisions match in flight without rating it.
fn clear_division_on_game_link(
	mut links: MessageReader<IncomingUrl>,
	mut division: ResMut<shell::DivisionMatch>,
) {
	if links
		.read()
		.any(|IncomingUrl { uri }| matches!(DeepLink::parse(uri).route, Route::Game { .. }))
	{
		division.pending = None;
	}
}

/// Rate a finished offline Divisions match once, then clear it.
fn record_division_result(
	mut play: ResMut<PlayState>,
	mut division: ResMut<shell::DivisionMatch>,
	mut lobby: ResMut<shell::ShellState>,
) {
	if play.remote.is_some() || division.pending.is_none() || play.setup.is_some() {
		return;
	}
	let Some(outcome) = shell::division_outcome(play.game.status()) else {
		return;
	};
	division.pending = None;
	let msg = shell::record_division(&mut lobby, outcome);
	play.log = format!("{} {msg}", play.log).trim().to_string();
	play.fingerprint = 0;
}

fn handle_leave_match(
	mut lobby: ResMut<shell::ShellState>,
	mut leaves: MessageReader<LeaveMatch>,
	mut screen: ResMut<NextState<AppScreen>>,
	mut play: ResMut<PlayState>,
	mut division: ResMut<shell::DivisionMatch>,
) {
	if leaves.read().next().is_none() {
		return;
	}
	// Leaving a started hosted game resigns it: not finishing is a loss.
	if play.remote.as_mut().is_some_and(|r| r.resign_ranked()) {
		return;
	}
	let mut route = Route::Home;
	if let Some(mut r) = play.remote.take() {
		if r.ranked.is_some() {
			lobby.ranked_lobby(r.id.starts_with("rank-v1-2-"));
			route = Route::HeadToHead;
		}
		r.leave();
	}
	// Leaving an unfinished Divisions match does not rate it.
	division.pending = None;
	play.bot_thinking = false;
	replace_browser_route(&route);
	screen.set(AppScreen::Shell);
}

fn handle_game_deep_link(
	base: Res<shell::LobbyConfig>,
	mut cam: ResMut<camera::BoardCamera>,
	mut desk: ResMut<Desk>,
	mut links: MessageReader<IncomingUrl>,
	mut cfg: ResMut<ConfigRes>,
	mut play: ResMut<PlayState>,
	mut rng: ResMut<RngRes>,
	mut clock: ResMut<BotClock>,
	mut layout: ResMut<UiLayout>,
	mut screen: ResMut<NextState<AppScreen>>,
	host: Res<shell::HostRes>,
	mut lobby: ResMut<shell::ShellState>,
) {
	let mut id = None;
	for IncomingUrl { uri } in links.read() {
		if let Route::Game { id: game_id } = DeepLink::parse(uri).route {
			id = Some(game_id);
		}
	}
	let Some(id) = id else {
		return;
	};
	if play.remote.as_ref().is_some_and(|r| r.id == id) {
		return;
	}
	if host.0.api_url.is_none() || apa_kan_tx::game_id_of(&apa_kan_tx::game_stream(&id)).is_none() {
		lobby.set_notice("Cannot open this invitation. Check the game link and server settings.");
		return;
	}
	let mut next = base.0.clone();
	next.puzzle = None;
	*cam = camera::BoardCamera::from_config(&next);
	*desk = Desk::default();
	next.match_id = Some(id.clone());
	next.time_control = None;
	next.show_shell = false;
	next.bot1 = crate::ai::Actor::Human;
	next.bot2 = crate::ai::Actor::Human;
	next.skip_setup = true;
	cfg.0 = next.clone();
	*play = play_state_from_config(&next);
	play.from_shell = true;
	rng.0 = StdRng::seed_from_u64(next.seed ^ 0xA5A5_A5A5);
	clock.wait = next.delay.as_secs_f32();
	layout.0 = ViewLayout::from_window_with_deck(
		layout.width,
		layout.height,
		play.game.rules().bag_size as usize,
	);
	replace_browser_route(&Route::Game { id: id.clone() });
	screen.set(AppScreen::Match);
	play.remote = Some(remote::RemoteSession::connect(&host.0, &id));
}

/// Advance the capture light-up; drop it after [`visual::CAPTURE_LIGHT_SECS`].
fn tick_capture_light(time: Res<Time>, mut play: ResMut<PlayState>) {
	if play.light.is_none() {
		return;
	}
	play.light_t += time.delta().as_secs_f32();
	if play.light_t >= visual::CAPTURE_LIGHT_SECS {
		play.light = None;
		play.light_t = 0.0;
	}
}

fn rgba(c: [f32; 3], a: f32) -> Color {
	Color::srgba(c[0], c[1], c[2], a)
}

/// Removed tiles glowing on their old nodes, plus the cause outline.
fn draw_capture_light(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	layout: &ViewLayout,
	game: &Game,
	light: &visual::CaptureLight,
	art: &art::TileArt,
	t: f32,
) {
	let board = game.board();
	let s = visual::capture_light_strength(t);
	let r = layout.tile_radius;
	if let (Some(from), Some(&to)) = (light.cause_from, light.cause.first()) {
		let a = world_v(layout, board.position(from));
		let b = world_v(layout, board.position(to));
		// Trace the route the tile took along the arcs (straight only as a
		// fallback when no route was recorded).
		let pts: Vec<[f64; 2]> = if light.route.is_empty() {
			vec![[f64::from(a.x), f64::from(a.y)], [f64::from(b.x), f64::from(b.y)]]
		} else {
			visual::route_polyline(board, from, &light.route)
				.into_iter()
				.map(|p| {
					let w = layout.board_to_world(p);
					[f64::from(w[0]), f64::from(w[1])]
				})
				.collect()
		};
		spawn_stroke(
			commands,
			meshes,
			materials,
			&pts,
			(r * 0.22).max(3.0),
			rgba(visual::CAPTURE_CAUSE_RGB, 0.55 * s + 0.15),
			visual::Z_ARC_OVER + 0.01,
		);
		spawn_ring(
			commands,
			meshes,
			materials,
			a,
			r * 0.35,
			r * 0.35 + 3.0,
			rgba(visual::CAPTURE_CAUSE_RGB, 0.7),
			visual::Z_HIGHLIGHT,
		);
	}
	// Cause ring sits outside the capture glow so it still reads when the
	// acting tile was itself captured (suicide ADD / MOVE).
	for (i, &n) in light.cause.iter().enumerate() {
		let p = world_v(layout, board.position(n));
		spawn_ring(
			commands,
			meshes,
			materials,
			p,
			r + 10.0,
			r + 14.0,
			rgba(visual::CAPTURE_CAUSE_RGB, 0.65 + 0.35 * s),
			visual::Z_HIGHLIGHT + 0.05,
		);
		if i == 0 && !light.cause_label.is_empty() {
			let e = commands
				.spawn((
					DynamicView,
					Text2d::new(light.cause_label.clone()),
					TextFont { font_size: FontSize::Px(15.0), ..default() },
					TextColor(rgb(visual::CAPTURE_CAUSE_RGB)),
					Transform::from_translation(
						(p + Vec2::Y * (r + 24.0)).extend(visual::Z_MARKER),
					),
				))
				.id();
			camera::attach_view(commands, e);
		}
	}
	for &(node, tile) in &light.removed {
		let p = world_v(layout, board.position(node));
		// Soft halo behind the tile, then the tile itself, then hot rings.
		let e = commands
			.spawn((
				DynamicView,
				Mesh2d(meshes.add(Circle::new(r + 6.0 + 10.0 * s))),
				MeshMaterial2d(
					materials
						.add(ColorMaterial::from(rgba(visual::CAPTURE_LIGHT_RGB, 0.20 + 0.35 * s))),
				),
				Transform::from_translation(p.extend(visual::Z_NODE + 0.5)),
			))
			.id();
		camera::attach_view(commands, e);
		if game.tile_at(node).is_none() {
			spawn_tile(commands, meshes, materials, p, tile, false, false, r, art, None);
		}
		spawn_ring(
			commands,
			meshes,
			materials,
			p,
			r + 1.0,
			r + 3.5,
			rgba(visual::CAPTURE_LIGHT_CORE_RGB, 0.5 + 0.5 * s),
			visual::Z_HIGHLIGHT + 0.02,
		);
		spawn_ring(
			commands,
			meshes,
			materials,
			p,
			r + 3.5,
			r + 6.0 + 2.0 * s,
			rgba(visual::CAPTURE_LIGHT_RGB, 0.45 + 0.55 * s),
			visual::Z_HIGHLIGHT + 0.03,
		);
	}
}

fn refresh_view(
	desk: Res<Desk>,
	art: Res<art::TileArt>,
	mut commands: Commands,
	mut play: ResMut<PlayState>,
	layout: Res<UiLayout>,
	font: Res<UiFont>,
	existing: Query<Entity, With<DynamicView>>,
	board_root: Query<Entity, With<camera::BoardRoot>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<ColorMaterial>>,
) {
	let fp = view_fingerprint(&play, &layout.0) ^ desk.draw_key() ^ u64::from(art.characters);
	if fp == play.fingerprint && (desk.covered() || existing.iter().next().is_some()) {
		return;
	}
	play.fingerprint = fp;
	if play.stamp_board && play.history.is_live() && desk.show_board() {
		play.stamp_board = false;
		remote::stamp("display");
	}
	for e in existing.iter() {
		commands.entity(e).try_despawn();
	}
	let root = board_root.iter().next().unwrap_or_else(|| {
		commands
			.spawn((camera::BoardRoot, Transform::default(), Visibility::Visible))
			.id()
	});
	camera::set_board_parent(Some(root));
	let layout = &layout.0;
	let play = &*play;
	// History view: draw the stored position instead of the live one.
	let viewed = play.history.viewed();
	let live = viewed.is_none();
	let game: &Game = viewed.map(|e| &e.game).unwrap_or(&play.game);
	let l = desk::Layout::new(layout.width, layout.height);
	let pieces = desk.pieces(play, l, layout);
	camera::set_board_parent(None);
	for (i, item) in pieces.iter().enumerate().filter(|(_, t)| !t.board) {
		let flash =
			live && !desk.covered() && play.flash.highlights_tile(item.tile.id, CaptureDest::Bench);
		spawn_tile(
			&mut commands,
			&mut meshes,
			&mut materials,
			item.pos,
			item.tile,
			item.selected || desk.highlighted(i),
			flash,
			item.r,
			&art,
			None,
		);
	}
	desk.draw_dialog(&mut commands, &mut meshes, &mut materials, l, &art, game);
	if play.setup.is_some() || !desk.show_board() {
		return;
	}
	camera::set_board_parent(Some(root));
	let board = game.board();
	// Legal landings under the current RuleSet (counted pass-through by
	// default; graph hops when `--graph-hops` is on). Occupied pass-through
	// nodes are never highlighted because they are never destinations.
	let dests: Vec<NodeId> = match play.selection {
		Selection::Piece(n) => game.legal_destinations(n),
		_ => Vec::new(),
	};
	// Pink rings on legal SWAP partners only. Under NormalOnly that is
	// empty unless the selected tile is a 1-ring normal.
	let swap_partners: Vec<NodeId> = match play.selection {
		Selection::Piece(n) => game.legal_swap_partners(n),
		_ => Vec::new(),
	};
	// ADD markers follow the engine's legal ADDs for the selected bench
	// tile (team spawn zones under team spawn, suicide bans, occupancy).
	let add_targets: Vec<NodeId> = match play.selection {
		Selection::Bench(idx) if play.setup.is_none() => game.add_target_nodes_for(idx),
		_ => Vec::new(),
	};
	let convert_targets: Vec<NodeId> = play
		.game
		.legal_converts()
		.into_iter()
		.filter_map(|a| match a {
			Action::Convert { node } => Some(node),
			_ => None,
		})
		.collect();
	let pattern_ov = visual::pattern_overlay(game);
	if let Some(overlay) = pattern_ov.as_ref() {
		if overlay.circle.len() >= 2 {
			let mut pts: Vec<[f64; 2]> = overlay
				.circle
				.iter()
				.map(|&id| {
					let w = layout.board_to_world(board.position(id));
					[f64::from(w[0]), f64::from(w[1])]
				})
				.collect();
			pts.push(pts[0]);
			spawn_stroke(
				&mut commands,
				&mut meshes,
				&mut materials,
				&pts,
				2.4,
				rgb(visual::PATTERN_CIRCLE_RGB),
				visual::Z_TILE + 0.5,
			);
		}
	}

	let palette = game.palette();
	{
		for poly in puzzle_view::art(layout, game) {
			spawn_filled_tris(
				&mut commands,
				&mut meshes,
				&mut materials,
				&poly.tris,
				rgb(poly.color),
				poly.z,
			);
		}
	}
	for arc in board.arcs() {
		spawn_arc(
			&mut commands,
			&mut meshes,
			&mut materials,
			layout,
			arc,
			game.tile_at(arc.from),
			game.tile_at(arc.to),
			board.center(),
			game.rules(),
			palette,
		);
	}

	for id in 0..board.node_count() as NodeId {
		let p = world_v(layout, board.position(id));
		let mark = visual::node_mark(game, id);
		if let visual::NodeMark::TeamSpawn(team) = mark {
			// Team zone outline, drawn occupied or empty so the zone reads.
			spawn_ring(
				&mut commands,
				&mut meshes,
				&mut materials,
				p,
				layout.tile_radius + 1.5,
				layout.tile_radius + 3.5,
				rgb(visual::team_spawn_rgb(team)),
				visual::Z_NODE,
			);
		}
		if game.tile_at(id).is_none() && !game.rules().solo {
			let target = add_targets.contains(&id) || dests.contains(&id);
			let spawn =
				matches!(mark, visual::NodeMark::OpenSpawn | visual::NodeMark::TeamSpawn(_));
			let r = if target {
				layout.tile_radius * 0.65
			} else if spawn {
				layout.spawn_radius
			} else {
				layout.node_radius
			};
			let border = if target {
				Color::srgb(0.62, 0.32, 0.10)
			} else if spawn {
				Color::srgb(0.32, 0.51, 0.45)
			} else {
				Color::srgb(0.51, 0.63, 0.58)
			};
			for (k, (radius, col)) in [
				(r, border),
				(
					(r - (layout.scale * 0.016).max(1.3)).max(1.),
					if target { desk::GOLD } else { desk::PAPER },
				),
				(
					if spawn || target || mark == visual::NodeMark::Center {
						if target {
							r * 0.20
						} else {
							r * 0.41
						}
					} else {
						0.
					},
					border,
				),
			]
			.into_iter()
			.enumerate()
			{
				if radius <= 0. {
					continue;
				}
				let e = commands
					.spawn((
						DynamicView,
						Mesh2d(meshes.add(Circle::new(radius))),
						MeshMaterial2d(materials.add(ColorMaterial::from(col))),
						Transform::from_translation(p.extend(visual::Z_NODE + 0.05 * k as f32)),
					))
					.id();
				camera::attach_view(&mut commands, e);
			}
		} else if game.tile_at(id).is_none() {
			spawn_empty_node(
				&mut commands,
				&mut meshes,
				&mut materials,
				layout,
				p,
				board.position(id),
				board.name() == "Crown Ascent",
				mark,
				palette,
				game.crown_required_color(id),
			);
		}
		if game.rules().solo && add_targets.contains(&id) {
			spawn_ring(
				&mut commands,
				&mut meshes,
				&mut materials,
				p,
				layout.tile_radius + 4.0,
				layout.tile_radius + 7.0,
				rgb(visual::HIGHLIGHT_RGB),
				visual::Z_HIGHLIGHT,
			);
		}
		if game.rules().solo && dests.contains(&id) {
			spawn_ring(
				&mut commands,
				&mut meshes,
				&mut materials,
				p,
				layout.tile_radius + 4.0,
				layout.tile_radius + 7.0,
				rgb(visual::DEST_RGB),
				visual::Z_HIGHLIGHT,
			);
		}
		if swap_partners.contains(&id) {
			spawn_ring(
				&mut commands,
				&mut meshes,
				&mut materials,
				p,
				layout.tile_radius + 4.0,
				layout.tile_radius + 7.0,
				rgb(visual::SWAP_RGB),
				visual::Z_HIGHLIGHT,
			);
		}
		if convert_targets.contains(&id) {
			spawn_ring(
				&mut commands,
				&mut meshes,
				&mut materials,
				p,
				layout.tile_radius + 4.0,
				layout.tile_radius + 7.0,
				rgb(visual::CONVERT_RGB),
				visual::Z_HIGHLIGHT,
			);
		}
		if let Some(overlay) = pattern_ov.as_ref() {
			let tint = if overlay.winning.contains(&id) {
				Some(visual::PATTERN_WIN_RGB)
			} else if game.status().is_over() {
				None
			} else if overlay.hold_sites.contains(&id) {
				Some(visual::PATTERN_HOLD_RGB)
			} else if overlay.hold_breaks.contains(&id) {
				Some(visual::PATTERN_BREAK_RGB)
			} else if overlay.legal_finishes.contains(&id) {
				Some(visual::PATTERN_LEGAL_RGB)
			} else if overlay.geometric_gaps.contains(&id) {
				Some(visual::PATTERN_GAP_RGB)
			} else {
				None
			};
			if let Some(tint) = tint {
				let gap = (layout.tile_radius * 0.18).clamp(2., 7.);
				let r = layout.tile_radius + if swap_partners.contains(&id) { 7. } else { gap };
				spawn_ring(
					&mut commands,
					&mut meshes,
					&mut materials,
					p,
					r,
					r + gap.min(3.5),
					rgb(tint),
					visual::Z_HIGHLIGHT + 0.04,
				);
			}
		}
		if let Selection::Spawn(s) = play.selection {
			if s == id {
				spawn_ring(
					&mut commands,
					&mut meshes,
					&mut materials,
					p,
					layout.tile_radius + 6.0,
					layout.tile_radius + 9.0,
					rgb(visual::HIGHLIGHT_RGB),
					visual::Z_HIGHLIGHT,
				);
			}
		}
	}

	for (i, t) in pieces.iter().enumerate().filter(|(_, t)| t.board) {
		spawn_tile(
			&mut commands,
			&mut meshes,
			&mut materials,
			t.pos,
			t.tile,
			t.selected || desk.highlighted(i),
			false,
			t.r,
			&art,
			if art.solo { puzzle_view::role(game, t.tile) } else { None },
		);
	}
	for (id, _) in game.tiles() {
		let claim = !game.rules().is_pattern()
			&& game.opponent_kind(id).is_none()
			&& game.rules().capture_mode.allows_claim()
			&& game.is_overwhelmed(id);
		if claim || (swap_partners.contains(&id) && layout.tile_radius >= 22.) {
			let pos = world_v(layout, board.position(id)) + Vec2::Y * (layout.tile_radius + 10.);
			spawn_label(&mut commands, &font, pos, if claim { "CLAIM" } else { "SWAP" });
		}
	}
	let pending = viewed.and_then(|e| e.pending.as_ref());
	let light = if live { play.light.as_ref().map(|l| (l, play.light_t)) } else { None };
	// A half position shows the tiles about to be captured, lit, and the cause.
	if game.rules().developed_contacts() {
		let active = light.map(|(l, _)| l).or(pending);
		for arc in board.arcs() {
			feedback::contact(&mut commands, &font, layout, game, arc, play.selection, active);
		}
	}
	if let Some((light, t)) = light.or(pending.map(|l| (l, 0.2))) {
		draw_capture_light(
			&mut commands,
			&mut meshes,
			&mut materials,
			layout,
			game,
			light,
			&art,
			t,
		);
	}
	camera::set_board_parent(None);
}

fn spawn_empty_node(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	layout: &ViewLayout,
	pos: Vec2,
	board_pos: [f64; 2],
	tree: bool,
	mark: visual::NodeMark,
	palette: Option<crate::game::BoardPalette>,
	crown_color: Option<crate::game::TileColor>,
) {
	let r = match mark {
		visual::NodeMark::OpenSpawn | visual::NodeMark::TeamSpawn(_) => layout.spawn_radius,
		visual::NodeMark::Center => layout.node_radius + 1.5,
		visual::NodeMark::Crown => layout.scale * 0.18,
		visual::NodeMark::Rim => layout.node_radius + 1.2,
		visual::NodeMark::Plain => layout.node_radius,
	};
	let color = rgb(visual::node_fill_rgb(mark, palette));
	if mark == visual::NodeMark::Crown {
		if let Some(leaf) = tree.then(|| tree_art::crown_leaf_near(board_pos)).flatten() {
			let poly = grove_tree_leaf_world(layout, &leaf);
			spawn_filled_poly(commands, meshes, materials, &poly, color, visual::Z_NODE);
		} else {
			let e = commands
				.spawn((
					DynamicView,
					Mesh2d(meshes.add(Circle::new(r))),
					MeshMaterial2d(materials.add(ColorMaterial::from(color))),
					Transform::from_translation(pos.extend(visual::Z_NODE)),
				))
				.id();
			camera::attach_view(commands, e);
		}
		if let Some(need) = crown_color {
			let pip = commands
				.spawn((
					DynamicView,
					Mesh2d(meshes.add(Circle::new((layout.scale * 0.087).max(3.5)))),
					MeshMaterial2d(materials.add(ColorMaterial::from(rgb(visual::tile_rgb(need))))),
					Transform::from_translation(pos.extend(visual::Z_NODE + 0.1)),
				))
				.id();
			camera::attach_view(commands, pip);
		}
		return;
	}
	let e = commands
		.spawn((
			DynamicView,
			Mesh2d(meshes.add(Circle::new(r))),
			MeshMaterial2d(materials.add(ColorMaterial::from(color))),
			Transform::from_translation(pos.extend(visual::Z_NODE)),
		))
		.id();
	camera::attach_view(commands, e);
}

fn grove_tree_leaf_world(layout: &ViewLayout, leaf: &crate::grove_tree::Leaf) -> Vec<[f32; 2]> {
	crate::grove_tree::leaf_polygon(leaf)
		.iter()
		.map(|p| layout.board_to_world(*p))
		.collect()
}

fn spawn_arc(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	layout: &ViewLayout,
	arc: &crate::board::ArcEdge,
	from: Option<Tile>,
	to: Option<Tile>,
	center: NodeId,
	rules: &crate::game::RuleSet,
	palette: Option<crate::game::BoardPalette>,
) {
	let samples = arc.sample(visual::ARC_SAMPLES);
	let pts: Vec<[f64; 2]> = samples
		.iter()
		.map(|p| {
			let w = layout.board_to_world(*p);
			[f64::from(w[0]), f64::from(w[1])]
		})
		.collect();
	let ink = art::ArcInk { solo: rules.solo, one_ended: from.is_some() != to.is_some() };
	let width = if rules.solo { layout.arc_width } else { (layout.tile_radius * 0.082).max(1.8) };
	let paint = visual::arc_paint_for_rules(from, to, rules);
	let stripe_off = if visual::arc_touches_center(arc, center) {
		f64::from(layout.stripe_off_center)
	} else {
		f64::from(layout.stripe_off)
	};
	let hitch_r = if visual::arc_touches_center(arc, center) {
		f64::from(layout.hitch_r_center)
	} else {
		f64::from(layout.hitch_r)
	};
	let braid_amp = if visual::arc_touches_center(arc, center) {
		f64::from(layout.braid_amp_center)
	} else {
		f64::from(layout.braid_amp)
	};
	let zag_amp = if visual::arc_touches_center(arc, center) {
		f64::from(layout.zag_amp_center)
	} else {
		f64::from(layout.zag_amp)
	};
	let lanes = paint.lane_offsets(visual::channel_lane_pitch(stripe_off));
	let normal_pts = visual::offset_polyline(&pts, lanes[0].unwrap_or(0.0));
	match paint.body {
		ArcBody::Neutral => {
			spawn_stroke(
				commands,
				meshes,
				materials,
				&pts,
				if rules.solo { width } else { width * 0.85 },
				if rules.solo {
					rgb(visual::board_arc_rgb(palette))
				} else {
					Color::srgb_u8(178, 198, 187)
				},
				visual::Z_ARC,
			);
		}
		ArcBody::Solid { color, thick } => {
			let w = if thick { width * visual::ARC_SAME_COLOR_WIDTH_SCALE } else { width };
			spawn_stroke(
				commands,
				meshes,
				materials,
				&normal_pts,
				w,
				ink.color(color),
				visual::Z_ARC,
			);
		}
		ArcBody::Hitch { from, to } => {
			spawn_hitch_diamond(
				ink,
				commands,
				meshes,
				materials,
				&normal_pts,
				from,
				to,
				[None; 3],
				[None; 3],
				hitch_r,
				stripe_off,
				f64::from(width),
				braid_amp,
				layout.scale,
			);
		}
		ArcBody::Stripes { a, b, zag_a, zag_b } => {
			let strand_w = width * visual::STRIPE_STRAND_WIDTH_SCALE;
			let zag_w = width * visual::ZAG_STRAND_WIDTH_SCALE;
			let teeth = visual::zag_teeth(arc);
			spawn_stripe_strand(
				ink,
				commands,
				meshes,
				materials,
				&normal_pts,
				stripe_off,
				zag_a,
				a,
				strand_w,
				zag_w,
				zag_amp,
				teeth,
			);
			spawn_stripe_strand(
				ink,
				commands,
				meshes,
				materials,
				&normal_pts,
				-stripe_off,
				zag_b,
				b,
				strand_w,
				zag_w,
				zag_amp,
				teeth,
			);
		}
		ArcBody::Hidden => {}
	}
	if let Some(lane) = paint.braid {
		let braid_pts = visual::offset_polyline(&pts, lanes[2].unwrap_or(0.0));
		let strand_w = width * visual::BRAID_STRAND_WIDTH_SCALE;
		match lane {
			BraidLane::Weave { colors } => {
				for thread in
					visual::braid_threads(&braid_pts, braid_amp, visual::braid_turns(arc), colors)
				{
					spawn_braid_strand(
						commands,
						meshes,
						materials,
						&thread.pts,
						&thread.phase,
						strand_w,
						ink.color(thread.color),
						visual::Z_ARC,
						visual::Z_ARC_OVER,
					);
				}
			}
			BraidLane::Failed { from, to } => {
				spawn_hitch_diamond(
					ink,
					commands,
					meshes,
					materials,
					&braid_pts,
					[None; 3],
					[None; 3],
					from,
					to,
					hitch_r,
					stripe_off,
					f64::from(width),
					braid_amp,
					layout.scale,
				);
			}
		}
	}
	let zag_w = width * visual::ZAG_STRAND_WIDTH_SCALE;
	let teeth = visual::zag_teeth(arc);
	let spacing = visual::zag_lane_spacing(stripe_off);
	let zag_lane = lanes[1].unwrap_or(0.0);
	let inner = visual::zag_lane_inner(paint.body, stripe_off, hitch_r);
	for (i, zag) in paint.zags_from.iter().enumerate() {
		let Some(color) = *zag else {
			continue;
		};
		let side = zag_lane + visual::zag_fan_offset(i, 1.0, inner, spacing);
		let zig = visual::zigzag_alongside(&pts, side, zag_amp, teeth);
		spawn_stroke(
			commands,
			meshes,
			materials,
			&zig,
			zag_w,
			ink.color(color),
			visual::Z_ARC_OVER + 0.02 * i as f32,
		);
	}
	for (i, zag) in paint.zags_to.iter().enumerate() {
		let Some(color) = *zag else {
			continue;
		};
		let side = zag_lane + visual::zag_fan_offset(i, -1.0, inner, spacing);
		let zig = visual::zigzag_alongside(&pts, side, zag_amp, teeth);
		spawn_stroke(
			commands,
			meshes,
			materials,
			&zig,
			zag_w,
			ink.color(color),
			visual::Z_ARC_OVER + 0.02 * (i + visual::MAX_TILE_ZAGS) as f32,
		);
	}
	let mid_n = paint.zag_mid_count();
	let mid_off = visual::zag_center_offsets(mid_n, spacing);
	for (i, zag) in paint.zags_mid.iter().enumerate() {
		let Some(color) = *zag else {
			continue;
		};
		let zig = visual::zigzag_alongside(&pts, zag_lane + mid_off[i], zag_amp, teeth);
		spawn_stroke(
			commands,
			meshes,
			materials,
			&zig,
			zag_w,
			ink.color(color),
			visual::Z_ARC_OVER + 0.03 * i as f32,
		);
	}
	spawn_bead_lane(
		ink,
		commands,
		meshes,
		materials,
		&pts,
		&paint,
		lanes[3].unwrap_or(0.0),
		layout.scale,
		width,
	);
}

fn spawn_bead_lane(
	ink: art::ArcInk,
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f64; 2]],
	paint: &visual::ArcPaint,
	lane: f64,
	scale: f32,
	arc_width: f32,
) {
	if !paint.has_bead_lane() {
		return;
	}
	let spacing = visual::ARC_BEAD_SPACING_UNITS * f64::from(scale);
	let bead_r = visual::arc_bead_radius(arc_width);
	let pinch = f64::from(visual::bead_pinch(bead_r));
	let mut z = visual::Z_ARC_OVER + 0.04;
	let push = |commands: &mut Commands,
	            meshes: &mut Assets<Mesh>,
	            materials: &mut Assets<ColorMaterial>,
	            color: crate::game::TileColor,
	            off: f64,
	            z: f32| {
		let line = visual::offset_polyline(pts, lane + off);
		let tris = visual::bead_chain_triangles(&line, spacing, f64::from(bead_r), pinch);
		spawn_filled_tris(commands, meshes, materials, &tris, ink.color(color), z);
	};
	if let Some(color) = paint.bead_match {
		push(commands, meshes, materials, color, 0.0, z);
		z += 0.01;
	}
	let n = paint.bead_from_count() + paint.bead_to_count() + paint.bead_mid_count();
	let fan = visual::zag_center_offsets(n.max(1), spacing.max(1.0));
	let mut i = 0usize;
	for color in paint
		.beads_from
		.iter()
		.chain(paint.beads_to.iter())
		.chain(paint.beads_mid.iter())
	{
		let Some(color) = *color else {
			continue;
		};
		push(commands, meshes, materials, color, fan.get(i).copied().unwrap_or(0.0), z);
		z += 0.01;
		i += 1;
	}
}

fn spawn_hitch_diamond(
	ink: art::ArcInk,
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f64; 2]],
	from: [Option<crate::game::TileColor>; visual::MAX_HITCH_COLORS],
	to: [Option<crate::game::TileColor>; visual::MAX_HITCH_COLORS],
	from_braid: [Option<crate::game::TileColor>; 3],
	to_braid: [Option<crate::game::TileColor>; 3],
	hitch_r: f64,
	stripe_off: f64,
	width: f64,
	braid_amp: f64,
	scale: f32,
) {
	let frame = visual::midpoint_frame(pts);
	if frame.index >= pts.len() {
		return;
	}
	let clearance = visual::hitch_clearance(hitch_r);
	let diamond = visual::conflict_diamond(frame.mid, frame.tangent, frame.normal, hitch_r);
	let from_pts = visual::shorten_polyline_end(&pts[..=frame.index], clearance);
	let to_pts = visual::shorten_polyline_start(&pts[frame.index..], clearance);
	let from_path = visual::diamond_from_path(&from_pts, &diamond);
	let to_path = visual::diamond_to_path(&to_pts, &diamond);
	let amp = visual::hitch_braid_amp(braid_amp, hitch_r);
	let braid_w = width as f32 * visual::BRAID_STRAND_WIDTH_SCALE;
	let from_weave = visual::braid_strand_count(from_braid) >= 2;
	let to_weave = visual::braid_strand_count(to_braid) >= 2;
	if from_weave {
		spawn_hitch_braid(
			ink,
			commands,
			meshes,
			materials,
			&from_path,
			from_braid,
			amp,
			visual::braid_turns_along(&from_path, scale),
			braid_w,
		);
	}
	if to_weave {
		spawn_hitch_braid(
			ink,
			commands,
			meshes,
			materials,
			&to_path,
			to_braid,
			amp,
			visual::braid_turns_along(&to_path, scale),
			braid_w,
		);
	}
	let mix = from_weave || to_weave;
	spawn_hitch_half(
		ink,
		commands,
		meshes,
		materials,
		&from_path,
		from,
		stripe_off,
		width,
		1.0,
		mix,
		amp,
		f64::from(braid_w),
	);
	spawn_hitch_half(
		ink,
		commands,
		meshes,
		materials,
		&to_path,
		to,
		stripe_off,
		width,
		-1.0,
		mix,
		amp,
		f64::from(braid_w),
	);
}

fn spawn_stripe_strand(
	ink: art::ArcInk,
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	centerline: &[[f64; 2]],
	offset: f64,
	is_zag: bool,
	color: crate::game::TileColor,
	strand_w: f32,
	zag_w: f32,
	zag_amp: f64,
	teeth: f64,
) {
	if is_zag {
		let zig = visual::zigzag_alongside(centerline, offset, zag_amp, teeth);
		spawn_stroke(
			commands,
			meshes,
			materials,
			&zig,
			zag_w,
			ink.color(color),
			visual::Z_ARC_OVER,
		);
	} else {
		let pts = visual::offset_polyline(centerline, offset);
		spawn_stroke(commands, meshes, materials, &pts, strand_w, ink.color(color), visual::Z_ARC);
	}
}

fn spawn_hitch_half(
	ink: art::ArcInk,
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f64; 2]],
	colors: [Option<crate::game::TileColor>; visual::MAX_HITCH_COLORS],
	stripe_off: f64,
	arc_width: f64,
	outside: f64,
	beside_braid: bool,
	braid_amp: f64,
	braid_w: f64,
) {
	let n = visual::packed_color_count(colors);
	if n == 0 || pts.len() < 2 {
		return;
	}
	let strand_w = if beside_braid {
		visual::highway_strand_width(n, arc_width)
	} else {
		visual::diamond_strand_width(arc_width)
	};
	let offsets = if beside_braid {
		let lane = visual::hitch_leftover_lane(stripe_off, braid_amp, braid_w, strand_w);
		visual::diamond_leftover_offsets(n, lane, outside)
	} else {
		visual::diamond_bundle_offsets(n, stripe_off, outside)
	};
	let strand_w = strand_w as f32;
	let mut k = 0usize;
	for color in colors {
		let Some(c) = color else {
			continue;
		};
		let line = visual::offset_polyline(pts, offsets[k]);
		spawn_stroke(commands, meshes, materials, &line, strand_w, ink.color(c), visual::Z_ARC);
		k += 1;
	}
}

fn spawn_hitch_braid(
	ink: art::ArcInk,
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f64; 2]],
	colors: [Option<crate::game::TileColor>; 3],
	amp: f64,
	turns: f64,
	strand_w: f32,
) {
	if visual::braid_strand_count(colors) < 2 || pts.len() < 2 {
		return;
	}
	for thread in visual::braid_threads(pts, amp, turns, colors) {
		spawn_braid_strand(
			commands,
			meshes,
			materials,
			&thread.pts,
			&thread.phase,
			strand_w,
			ink.color(thread.color),
			visual::Z_ARC,
			visual::Z_ARC_OVER,
		);
	}
}

fn spawn_braid_strand(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f64; 2]],
	phase: &[f64],
	width: f32,
	color: Color,
	z_back: f32,
	z_front: f32,
) {
	visual::for_braid_segments(pts, phase, |slice, front| {
		let z = if front { z_front } else { z_back };
		spawn_stroke(commands, meshes, materials, slice, width, color, z);
	});
}

fn spawn_stroke(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f64; 2]],
	width: f32,
	color: Color,
	z: f32,
) {
	if pts.len() < 2 {
		return;
	}
	let mesh = polyline_mesh(pts, width);
	let e = commands
		.spawn((
			DynamicView,
			Mesh2d(meshes.add(mesh)),
			MeshMaterial2d(materials.add(ColorMaterial::from(color))),
			Transform::from_xyz(0.0, 0.0, z),
		))
		.id();
	camera::attach_view(commands, e);
}

fn spawn_stroke_capped(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f64; 2]],
	width: f32,
	color: Color,
	z: f32,
) {
	spawn_stroke(commands, meshes, materials, pts, width, color, z);
	let cap = (width * 0.5).max(0.35);
	for p in [pts.first(), pts.last()].into_iter().flatten() {
		let e = commands
			.spawn((
				DynamicView,
				Mesh2d(meshes.add(Circle::new(cap))),
				MeshMaterial2d(materials.add(ColorMaterial::from(color))),
				Transform::from_translation(Vec2::new(p[0] as f32, p[1] as f32).extend(z)),
			))
			.id();
		camera::attach_view(commands, e);
	}
}

fn spawn_filled_poly(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pts: &[[f32; 2]],
	color: Color,
	z: f32,
) {
	if pts.len() < 3 {
		return;
	}
	spawn_filled_tris(commands, meshes, materials, &visual::polygon_triangles(pts), color, z);
}

fn spawn_filled_tris(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	tris: &[[[f32; 2]; 3]],
	color: Color,
	z: f32,
) {
	if tris.is_empty() {
		return;
	}
	let e = commands
		.spawn((
			DynamicView,
			Mesh2d(meshes.add(tris_mesh(tris))),
			MeshMaterial2d(materials.add(ColorMaterial::from(color))),
			Transform::from_xyz(0.0, 0.0, z),
		))
		.id();
	camera::attach_view(commands, e);
}

fn tris_mesh(tris: &[[[f32; 2]; 3]]) -> Mesh {
	let mut positions: Vec<[f32; 3]> = Vec::with_capacity(tris.len() * 3);
	let mut normals: Vec<[f32; 3]> = Vec::with_capacity(tris.len() * 3);
	let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(tris.len() * 3);
	let mut indices: Vec<u32> = Vec::with_capacity(tris.len() * 3);
	for tri in tris {
		let i0 = positions.len() as u32;
		for p in tri {
			positions.push([p[0], p[1], 0.0]);
			normals.push([0.0, 0.0, 1.0]);
			uvs.push([0.0, 0.0]);
		}
		indices.extend_from_slice(&[i0, i0 + 1, i0 + 2]);
	}
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
		.with_inserted_indices(Indices::U32(indices))
}

fn polyline_mesh(pts: &[[f64; 2]], width: f32) -> Mesh {
	let n = pts.len();
	let hw = f64::from(width) / 2.0;
	let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * 2);
	let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n * 2);
	let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * 2);
	let mut indices: Vec<u32> = Vec::with_capacity((n.saturating_sub(1)) * 6);
	for i in 0..n {
		let prev = if i == 0 { pts[0] } else { pts[i - 1] };
		let next = if i + 1 == n { pts[i] } else { pts[i + 1] };
		let dx = next[0] - prev[0];
		let dy = next[1] - prev[1];
		let len = (dx * dx + dy * dy).sqrt().max(1e-9);
		let nx = -dy / len;
		let ny = dx / len;
		let p = pts[i];
		positions.push([(p[0] + nx * hw) as f32, (p[1] + ny * hw) as f32, 0.0]);
		positions.push([(p[0] - nx * hw) as f32, (p[1] - ny * hw) as f32, 0.0]);
		normals.push([0.0, 0.0, 1.0]);
		normals.push([0.0, 0.0, 1.0]);
		let v = i as f32 / n.max(1) as f32;
		uvs.push([0.0, v]);
		uvs.push([1.0, v]);
		if i + 1 < n {
			let i0 = (i * 2) as u32;
			indices.extend_from_slice(&[i0, i0 + 2, i0 + 1, i0 + 1, i0 + 2, i0 + 3]);
		}
	}
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
		.with_inserted_indices(Indices::U32(indices))
}

fn spawn_ring(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pos: Vec2,
	inner: f32,
	outer: f32,
	color: Color,
	z: f32,
) {
	if outer <= inner {
		return;
	}
	let e = commands
		.spawn((
			DynamicView,
			Mesh2d(meshes.add(Annulus::new(inner, outer))),
			MeshMaterial2d(materials.add(ColorMaterial::from(color))),
			Transform::from_translation(pos.extend(z)),
		))
		.id();
	camera::attach_view(commands, e);
}

fn spawn_capture_glow(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pos: Vec2,
	radius: f32,
) {
	let scale = (radius / visual::PREV_TILE_RADIUS_PX).max(0.4);
	spawn_ring(
		commands,
		meshes,
		materials,
		pos,
		radius + 1.6 * scale,
		radius + 3.2 * scale,
		rgb(visual::CAPTURE_GLOW_INNER_RGB),
		visual::Z_HIGHLIGHT,
	);
	spawn_ring(
		commands,
		meshes,
		materials,
		pos,
		radius + 3.4 * scale,
		radius + 5.6 * scale,
		rgb(visual::CAPTURE_GLOW_RGB),
		visual::Z_HIGHLIGHT + 0.01,
	);
}

fn spawn_tile(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<ColorMaterial>,
	pos: Vec2,
	tile: Tile,
	highlight: bool,
	just_captured: bool,
	radius: f32,
	art: &art::TileArt,
	role: Option<crate::puzzle::opponents::Kind>,
) {
	if art.solo {
		if let Some(face) = puzzle_view::face(tile, role) {
			for (index, (mut poly, ink)) in face.into_iter().enumerate() {
				for pt in &mut poly {
					*pt = (pos + radius * Vec2::from_array(*pt)).to_array();
				}
				spawn_filled_poly(
					commands,
					meshes,
					materials,
					&poly,
					rgb(ink),
					visual::Z_TILE + index as f32 * 0.01,
				);
			}
			if highlight {
				spawn_ring(
					commands,
					meshes,
					materials,
					pos,
					radius * 1.08,
					radius * 1.22,
					rgb(visual::HIGHLIGHT_RGB),
					visual::Z_HIGHLIGHT,
				);
			}
			return;
		}
	}

	let fill =
		if art.solo { rgb(visual::owner_fill_rgb(tile.owner)) } else { art::owner(tile.owner) };
	let primary = art.ring(tile.owner, tile.primary());
	let z = visual::Z_TILE;
	let e = commands
		.spawn((
			DynamicView,
			Mesh2d(meshes.add(Circle::new(radius))),
			MeshMaterial2d(materials.add(ColorMaterial::from(fill))),
			Transform::from_translation(pos.extend(z)),
		))
		.id();
	camera::attach_view(commands, e);
	let mut draw = visual::TileRingDraw::for_radius(radius);
	if !art.solo {
		spawn_ring(
			commands,
			meshes,
			materials,
			pos,
			radius * 0.96,
			radius,
			art::rim(tile.owner),
			z + 0.01,
		);
		// Leave a paper gap between the rim and the outermost stroke. At
		// bench scale the default pixel floors would merge adjacent rings.
		draw.stroke = radius * 0.10;
		draw.zag_stroke = radius * 0.066;
		draw.bead_r = radius * 0.068;
	}
	let ring_half = draw.stroke * 0.5;
	let marks = visual::capture_mark_count(tile);
	let down = visual::CAPTURE_DOWN_BEVY;
	let notches = if art.solo {
		visual::tile_notches(tile, down)
	} else {
		art::notches(tile, art.characters)
	};
	if art.characters {
		// Keep portraits inside every ring, including beads and zag peaks.
		let fit = draw.character_fit_radius(tile, radius) - ring_half * 0.5;
		art.portrait(commands, pos, tile, fit.min(radius * 0.67).max(0.0));
	}
	let strokes = tile.ring_strokes();
	for k in 0..strokes {
		if tile.stroke_is_braid(k) {
			continue;
		}
		let r = draw.ring_radius(radius, k);
		if r > 6.0 * draw.scale {
			let color = tile.stroke_color(k);
			let z = visual::Z_TILE_RING + f32::from(k) * 0.02;
			let center = [f64::from(pos.x), f64::from(pos.y)];
			if tile.stroke_is_zag(k) {
				for zig in visual::zigzag_notched(
					center,
					f64::from(r - ring_half * 0.5),
					f64::from(draw.zag_amp),
					draw.zag_teeth,
					&notches,
				) {
					spawn_stroke_capped(
						commands,
						meshes,
						materials,
						&zig,
						draw.zag_stroke.max(0.45),
						art.ring(tile.owner, color),
						z,
					);
				}
			} else if tile.stroke_is_bead(k) {
				let bead_r = f64::from(draw.bead_r.max(0.7));
				let pinch = if art.solo {
					f64::from(visual::bead_pinch(bead_r as f32))
				} else {
					bead_r * 0.48
				};
				let rr = f64::from(r - ring_half * 0.5);
				let color = art.ring(tile.owner, color);
				let tris = visual::bead_chain_notched(
					center,
					rr,
					draw.bead_count,
					bead_r,
					pinch,
					visual::TILE_BEAD_SAMPLES,
					&notches,
				);
				spawn_filled_tris(commands, meshes, materials, &tris, color, z);
				let cap = (pinch as f32).max(0.4);
				for rim in
					visual::tile_ring_notched(center, rr, &notches, visual::TILE_BEAD_SAMPLES)
				{
					for p in [rim.first(), rim.last()].into_iter().flatten() {
						let e = commands
							.spawn((
								DynamicView,
								Mesh2d(meshes.add(Circle::new(cap))),
								MeshMaterial2d(materials.add(ColorMaterial::from(color))),
								Transform::from_translation(
									Vec2::new(p[0] as f32, p[1] as f32).extend(z),
								),
							))
							.id();
						camera::attach_view(commands, e);
					}
				}
			} else {
				for rim in visual::tile_ring_notched(
					center,
					f64::from(r - ring_half * 0.5),
					&notches,
					visual::TILE_RING_ARC_SAMPLES,
				) {
					spawn_stroke_capped(
						commands,
						meshes,
						materials,
						&rim,
						draw.stroke.max(0.8),
						art.ring(tile.owner, color),
						z,
					);
				}
			}
		}
	}
	// A 1-slot braid (`allow_single_braids`) is one strand; `>= 2` left
	// those singles ringless on the board and bench.
	if tile.braid_ring_count() >= 1 {
		let r = f64::from(draw.ring_radius(radius, 0) - ring_half * 0.5);
		if r > 6.0 * f64::from(draw.scale) {
			let center = [f64::from(pos.x), f64::from(pos.y)];
			let amp = f64::from(draw.braid_amp);
			let w = draw.braid_stroke.max(0.28);
			for rim in visual::tile_ring_notched(center, r, &notches, draw.braid_samples) {
				let sweep = visual::polyline_angular_sweep(&rim, center);
				let turns = visual::tile_braid_turns(r) * sweep / (2.0 * std::f64::consts::PI);
				for thread in visual::braid_threads(&rim, amp, turns, tile.braid_colors()) {
					let color = art.ring(tile.owner, thread.color);
					spawn_braid_strand(
						commands,
						meshes,
						materials,
						&thread.pts,
						&thread.phase,
						w,
						color,
						visual::Z_TILE_RING,
						visual::Z_TILE_RING + 0.08,
					);
					let cap = (w * 0.5).max(0.28);
					for p in [thread.pts.first(), thread.pts.last()].into_iter().flatten() {
						let e = commands
							.spawn((
								DynamicView,
								Mesh2d(meshes.add(Circle::new(cap))),
								MeshMaterial2d(materials.add(ColorMaterial::from(color))),
								Transform::from_translation(
									Vec2::new(p[0] as f32, p[1] as f32)
										.extend(visual::Z_TILE_RING + 0.08),
								),
							))
							.id();
						camera::attach_view(commands, e);
					}
				}
			}
		}
	}
	let mark_ink =
		if art.solo || art.characters { primary } else { art::owner(tile.owner.other()) };
	for i in 0..marks {
		let poly = if art.solo {
			draw.capture_mark_poly(
				[pos.x, pos.y],
				radius,
				i,
				marks,
				down,
				matches!(tile.capture, CaptureMark::Triangle),
			)
		} else {
			art::mark(tile, pos, radius, i, art.characters)
		};
		spawn_filled_poly(commands, meshes, materials, &poly, mark_ink, visual::Z_TILE_DOT);
	}
	let up = [-down[0], -down[1]];
	let glyph = draw.emblem_glyph(tile.emblem, [pos.x, pos.y], radius, up);
	for fill in glyph.fills {
		match fill {
			visual::EmblemFill::Tris(tris) => {
				spawn_filled_tris(commands, meshes, materials, &tris, primary, visual::Z_TILE_DOT);
			}
			visual::EmblemFill::Poly(poly) => {
				spawn_filled_poly(commands, meshes, materials, &poly, primary, visual::Z_TILE_DOT);
			}
		}
	}
	for stroke in glyph.strokes {
		let pts: Vec<[f64; 2]> =
			stroke.pts.iter().map(|p| [f64::from(p[0]), f64::from(p[1])]).collect();
		spawn_stroke_capped(
			commands,
			meshes,
			materials,
			&pts,
			stroke.width.max(0.7),
			primary,
			visual::Z_TILE_DOT,
		);
	}
	if highlight {
		spawn_ring(
			commands,
			meshes,
			materials,
			pos,
			radius + 2.0 * draw.scale,
			radius + 5.0 * draw.scale,
			if art.solo { rgb(visual::HIGHLIGHT_RGB) } else { Color::srgb_u8(14, 111, 102) },
			visual::Z_HIGHLIGHT,
		);
	} else if just_captured {
		spawn_capture_glow(commands, meshes, materials, pos, radius);
	}
}

fn spawn_label(commands: &mut Commands, font: &UiFont, pos: Vec2, text: &str) {
	let e = commands
		.spawn((
			DynamicView,
			Text2d::new(text),
			ui_text_font(font, 12.0),
			TextColor(Color::srgb(0.57, 0.20, 0.10)),
			Transform::from_translation(pos.extend(visual::Z_MARKER)),
		))
		.id();
	camera::attach_view(commands, e);
}

fn rgb(c: [f32; 3]) -> Color {
	Color::srgb(c[0], c[1], c[2])
}

fn screenshot_capture(
	mut commands: Commands,
	cfg: Res<ConfigRes>,
	mut shot: ResMut<ShotState>,
	views: Query<Entity, With<DynamicView>>,
	capturing: Query<Entity, With<Capturing>>,
	mut exit: MessageWriter<AppExit>,
	time: Res<Time>,
) {
	let Some(path) = cfg.screenshot.clone() else {
		return;
	};
	shot.frames = shot.frames.saturating_add(1);
	if time.elapsed_secs() > 20.0 && !shot.finished {
		eprintln!("screenshot timed out before capture finished");
		exit.write(AppExit::error());
		shot.finished = true;
		return;
	}
	if shot.requested {
		if shot.finished {
			return;
		}
		if capturing.is_empty() && shot.frames > shot.requested_at.saturating_add(12) {
			shot.finished = true;
			exit.write(AppExit::Success);
		}
		return;
	}
	if time.elapsed_secs() < cfg.screenshot_wait || shot.frames < 8 || views.iter().next().is_none()
	{
		return;
	}
	commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
	shot.requested = true;
	shot.requested_at = shot.frames;
}

fn fmt_clock(ms: u64) -> String {
	let secs = ms / 1000;
	format!("{}:{:02}", secs / 60, secs % 60)
}

fn view_fingerprint(play: &PlayState, layout: &ViewLayout) -> u64 {
	use std::collections::hash_map::DefaultHasher;
	use std::hash::{Hash, Hasher};
	let mut h = DefaultHasher::new();
	play.game.turn_count().hash(&mut h);
	play.deal.hash(&mut h);
	play.game.current_player().hash(&mut h);
	play.game.extra_convert_active().hash(&mut h);
	play.game.extra_swap_active().hash(&mut h);
	play.selection.hash(&mut h);
	((layout.width * 10.0) as i32).hash(&mut h);
	((layout.height * 10.0) as i32).hash(&mut h);
	((layout.scale * 100.0) as i32).hash(&mut h);
	for (n, t) in play.game.tiles() {
		n.hash(&mut h);
		t.id.hash(&mut h);
	}
	for p in [Player::One, Player::Two] {
		for t in play.game.bench(p) {
			t.id.hash(&mut h);
		}
		play.game.budget(p).hash(&mut h);
		for token in play.game.budget_tokens(p) {
			match token {
				BudgetToken::Blank => 0u8.hash(&mut h),
				BudgetToken::Captured(t) => {
					1u8.hash(&mut h);
					t.id.hash(&mut h);
				}
			}
		}
	}
	if let Some(session) = &play.setup {
		1u8.hash(&mut h);
		session.stage.hash(&mut h);
		session.selected.hash(&mut h);
		session.pick7.hash(&mut h);
		session.extend.hash(&mut h);
	} else {
		0u8.hash(&mut h);
	}
	play.flash.mover.hash(&mut h);
	play.flash.dest.hash(&mut h);
	play.flash.tiles.len().hash(&mut h);
	play.history.view.hash(&mut h);
	play.history.entries.len().hash(&mut h);
	if let Some(light) = &play.light {
		light.removed.len().hash(&mut h);
		((visual::capture_light_strength(play.light_t) * 24.0) as i32).hash(&mut h);
	}
	for t in &play.flash.tiles {
		t.id.hash(&mut h);
	}
	h.finish()
}

#[cfg(test)]
mod hosted_tests {
	use super::*;

	#[test]
	fn hosted_bench_keeps_private_picks_and_submits_ordered_deck_indices() {
		check_hosted_indices(None);
		check_hosted_indices(Some([53, 89]));
	}

	#[test]
	fn signed_picker_uses_owned_tile_at_original_index() {
		let rules = RuleSet::default();
		let seeds = [53, 89];
		let starter = deck::starter_decks(&rules, seeds);
		let owned =
			[vec![], vec![apa_kan_view::OwnedSlot { slot: 0, instance_id: 42, generation_id: 4 }]];
		let mut picker = None;
		assert!(SetupSession::hosted_prompt(
			&mut picker,
			rules,
			Player::Two,
			19,
			apa_kan_view::DraftRound::Opening,
			[vec![], vec![]],
			(Some(seeds), &owned)
		));
		let s = picker.expect("hosted draft");
		assert_eq!(s.decks[0], starter[0]);
		assert_eq!(s.decks[1][1..], starter[1][1..]);
		assert_eq!(s.decks[1][0].id, starter[1][0].id);
		assert_eq!(s.pool_tiles()[0].character.as_str(), "merenmarch");
	}

	fn check_hosted_indices(starter_seeds: Option<[u64; 2]>) {
		use apa_kan_view::DraftRound::{Extend, Opening};
		let rules = RuleSet::default();
		let mut picker = None;
		let player = Player::Two;
		let seed = 19;
		let empty = || [vec![], vec![]];
		assert!(SetupSession::hosted_prompt(
			&mut picker,
			rules,
			player,
			seed,
			Opening,
			empty(),
			(starter_seeds, &[vec![], vec![]])
		));
		let Some(s) = picker.as_mut() else { panic!("missing opening prompt") };
		if let Some(seeds) = starter_seeds {
			assert_eq!(s.decks, deck::starter_decks(&rules, seeds));
		}
		let legal = |deck: &[Tile]| {
			let Some(picks) = with_bench_caps(&rules, || deck::find_legal_subset(deck, 11)) else {
				panic!("invalid deck")
			};
			picks.into_iter().map(|i| i as u8).collect::<Vec<_>>()
		};
		let mine = legal(&s.decks[1]);
		let theirs = legal(&s.decks[0]);
		let opening: Vec<_> = mine[..7].iter().rev().copied().collect();
		assert!(s.bench_indices().is_err());
		for &i in &opening {
			assert!(s.toggle(usize::from(i)).is_ok());
		}
		assert_eq!(s.stage, SetupStage::Opening(player));
		assert!(s.visible_bench(Player::One).is_empty());
		assert!(!SetupSession::hosted_prompt(
			&mut picker,
			rules,
			player,
			seed,
			Opening,
			empty(),
			(starter_seeds, &[vec![], vec![]])
		));
		let Some(s) = picker.as_ref() else { panic!("opening lost") };
		assert_eq!(s.bench_indices(), Ok(opening.clone()));

		let public = [theirs[..7].to_vec(), opening];
		assert!(SetupSession::hosted_prompt(
			&mut picker,
			rules,
			player,
			seed,
			Extend,
			public.clone(),
			(starter_seeds, &[vec![], vec![]])
		));
		let Some(s) = picker.as_mut() else { panic!("missing reserve prompt") };
		assert!(s.selected.is_empty());
		for p in [Player::One, Player::Two] {
			let visible = indices_of(&s.decks[p.index()], &s.visible_bench(p));
			assert!(visible.into_iter().eq(public[p.index()].iter().copied().map(usize::from)));
		}
		let pool = s.pool_tiles();
		let reserve: Vec<_> = mine[7..].iter().rev().copied().collect();
		for &i in &reserve {
			let id = s.decks[1][usize::from(i)].id;
			let Some(slot) = pool.iter().position(|tile| tile.id == id) else {
				panic!("missing reserve tile");
			};
			assert!(s.toggle(slot).is_ok());
		}
		assert!(!SetupSession::hosted_prompt(
			&mut picker,
			rules,
			player,
			seed,
			Extend,
			public,
			(starter_seeds, &[vec![], vec![]])
		));
		let Some(s) = picker.as_ref() else { panic!("reserve lost") };
		assert_eq!(s.bench_indices(), Ok(reserve));
		assert_eq!(s.visible_bench(Player::One).len(), 7);
		assert_eq!(s.visible_bench(player).len(), 11);
		assert_eq!(s.stage, SetupStage::Extend(player));
	}

	#[test]
	fn hosted_feedback_precedes_history_and_promotion_preserves_interaction() {
		let cfg = GameConfig { match_id: Some("test".into()), ..default() };
		let mut play = play_state_from_config(&cfg);
		assert!(play.setup.is_none() && play.game_log.is_none());
		assert_eq!(play.game.tiles().count(), 0);
		let start = Game::new(Default::default(), 17);
		record_hosted_position(&mut play, 0, &start);
		show_hosted_position(&mut play, start.clone(), None);
		let mut next = start;
		let action = next.legal_actions()[0];
		let Ok(outcome) = next.apply(action) else { panic!("legal action rejected") };
		play.stamp_board = false;
		show_hosted_position(&mut play, next.clone(), Some(&outcome));
		assert!(play.stamp_board);
		assert_eq!(play.history.entries.len(), 1);
		assert_eq!(play.game.turn_count(), next.turn_count());
		play.stamp_board = false;
		play.light_t = 0.12;
		play.selection = Selection::Bench(0);
		record_hosted_position(&mut play, 1, &next);
		record_hosted_position(&mut play, 1, &next);
		assert_eq!(play.history.entries.len(), 2);
		assert_eq!(play.selection, Selection::Bench(0));
		assert_eq!(play.light_t, 0.12);
		assert!(!play.stamp_board);
	}
}

#[cfg(test)]
mod pattern_local_play {
	use super::*;

	#[test]
	fn human_draft_opening_and_bot_reply() {
		for opponent in ["human", "minimax"] {
			let cfg = GameConfig::parse([
				"--seed",
				"80300",
				"--bot1",
				"human",
				"--bot2",
				opponent,
				"--no-games-log",
			])
			.unwrap();
			let mut play = play_state_from_config(&cfg);
			let session = play.setup.as_mut().unwrap();
			assert_eq!(session.decks[0].len(), 27);
			// Drive the human controls with a legal selection, including the reveal.
			while !session.is_ready() {
				let Some(p) = session.actor_player() else {
					session.confirm_human().unwrap();
					continue;
				};
				if cfg.actor(p).is_human() {
					let mut pool = session.pool_tiles();
					pool.sort_by_key(|t| t.cost());
					for tile in pool {
						let index =
							session.pool_tiles().iter().position(|t| t.id == tile.id).unwrap();
						if session.toggle(index).is_ok() && session.can_confirm() {
							break;
						}
					}
					session.confirm_human().unwrap();
					if session.stage == SetupStage::Opening(Player::Two) {
						assert!(session.visible_bench(Player::One).is_empty());
					}
				} else {
					session.auto_pick(p);
				}
			}
			complete_setup_if_ready(&mut play, None);
			assert_eq!(play.game.bench(Player::Two).len(), 11);
			assert_eq!(play.game.rules(), &cfg.rules);
			let mut rng = StdRng::seed_from_u64(cfg.seed);
			for ply in 0..8 {
				let player = play.game.current_player();
				let actor = cfg.actor(player);
				let actions = play.game.legal_actions();
				let action = if actor.is_human() {
					actions[0]
				} else {
					play.search2.choose_with(
						&play.game,
						actor,
						&mut rng,
						SearchLimit::Work { nodes: 200, iters: 20 },
					)
				};
				assert!(actions.contains(&action));
				apply_action_with_stats(&mut play, action, None);
				assert_eq!(play.game.turn_count(), ply + 1);
				assert_eq!(play.game.current_player(), player.other());
			}
		}
	}
}
