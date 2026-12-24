//! Bevy navigation, match setup, puzzle launch, marketplace links and settings.
//!
//! Buttons follow issue #50. Tile/deck options that are not in core yet are
//! labelled Coming Soon rather than invented.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;

mod page;
pub(crate) use page::rosette;

use crate::ai::Actor;
use crate::clock::TimeControl;
use crate::config::GameConfig;
use crate::divisions::{Division, Ladder, Outcome};
use crate::host::HostConfig;
use crate::platform::{open_url, replace_browser_route, IncomingUrl};
use crate::route::{DeepLink, Route};
use crate::ui::{Preferences, UiFont};

/// Resolved deploy host (public URL, API URL, external links). See [`crate::host`].
#[derive(Resource, Clone, Debug, Default)]
pub struct HostRes(pub HostConfig);

/// The offline Divisions match in flight, if any. Set by Play, cleared when the
/// result is recorded or the player leaves.
#[derive(Resource, Clone, Debug, Default)]
pub struct DivisionMatch {
	pub pending: Option<Division>,
}

/// A puzzle or hosted session replaces the live configuration. Always start
/// the next game from the original lobby options, including CLI overrides.
#[derive(Resource)]
pub(crate) struct LobbyConfig(pub GameConfig);

impl LobbyConfig {
	fn new(config: &GameConfig) -> Self {
		let mut base = config.clone();
		if base.puzzle.take().is_some() || base.rules.solo {
			base.rules = Default::default();
			base.skip_setup = false;
		}
		Self(base)
	}
}

#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum AppScreen {
	#[default]
	Shell,
	Match,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ShellPage {
	#[default]
	Home,
	HeadToHead,
	Puzzles,
	Market,
	Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum OpponentKind {
	#[default]
	Local,
	Bot,
	Online,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum TileKind {
	#[default]
	Iye,
	Breakwalls,
	Fences,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum DeckKind {
	#[default]
	PartHand,
	Blind,
	Randoms,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum RewardKind {
	#[default]
	Casual,
	Divisions,
	Wagers,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum ClockKind {
	Unclocked,
	#[default]
	FiveMin,
	TwoPlusOne,
}

#[derive(Resource, Clone)]
pub struct ShellState {
	page: ShellPage,
	opponent: OpponentKind,
	bot: Actor,
	tile: TileKind,
	deck: DeckKind,
	reward: RewardKind,
	clock: ClockKind,
	capture: bool,
	show_rules: bool,
	notice: String,
	ladder: Ladder,
}

impl Default for ShellState {
	fn default() -> Self {
		Self {
			page: ShellPage::Home,
			opponent: OpponentKind::Bot,
			bot: Actor::Greedy,
			tile: TileKind::Iye,
			deck: DeckKind::PartHand,
			reward: RewardKind::Casual,
			clock: ClockKind::FiveMin,
			capture: false,
			show_rules: false,
			notice: String::new(),
			ladder: Ladder::default(),
		}
	}
}

#[derive(Message, Clone)]
pub struct StartMatch {
	pub cfg: GameConfig,
}

#[derive(Message, Clone, Copy)]
pub struct LeaveMatch;

#[derive(Component)]
struct ShellRoot(ShellPage);

#[derive(Component, Clone, Copy)]
enum ShellBtn {
	Page(ShellPage),
	Opponent(OpponentKind),
	Bot(Actor),
	Tile(TileKind),
	Deck(DeckKind),
	Reward(RewardKind),
	Clock(ClockKind),
	Capture(bool),
	Rules,
	Characters(bool),
	Play,
	PlayPuzzle,
	OpenMarket,
	OpenLegal,
	OpenPay,
	Account(AccountAction),
}

/// Settings → account buttons ([`crate::keyguard`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccountAction {
	Protect,
	Unlock,
	RestorePasskey,
	ShowPhrase,
	RestorePhrase,
}

pub fn plugin(app: &mut App) {
	let base = LobbyConfig::new(&app.world().resource::<crate::ui::ConfigRes>().0);
	let capture = base.0.rules.is_capture_score();
	app.insert_resource(base)
		.insert_resource(ShellState { ladder: Ladder::load(), capture, ..ShellState::default() })
		.init_resource::<HostRes>()
		.init_resource::<DivisionMatch>()
		.add_message::<StartMatch>()
		.add_message::<LeaveMatch>()
		.add_systems(OnExit(AppScreen::Shell), despawn_root)
		.add_systems(
			Update,
			(handle_clicks, apply_deep_links, rebuild_if_needed, page::hover)
				.chain()
				.run_if(in_state(AppScreen::Shell)),
		)
		.add_systems(Update, apply_keyguard_notices);
}

fn despawn_root(mut commands: Commands, roots: Query<Entity, With<ShellRoot>>) {
	for e in &roots {
		commands.entity(e).despawn();
	}
}

#[allow(clippy::too_many_arguments)]
fn rebuild_if_needed(
	mut commands: Commands,
	shell: Res<ShellState>,
	prefs: Res<Preferences>,
	host: Res<HostRes>,
	font: Res<UiFont>,
	windows: Query<&Window, With<PrimaryWindow>>,
	roots: Query<(Entity, &ShellRoot, &ScrollPosition)>,
	mut last: Local<Option<(u64, bool, Vec2)>>,
) {
	let Ok(window) = windows.single() else { return };
	let size = window.resolution.size();
	let key = (shell_fingerprint(&shell), prefs.characters, size);
	if *last == Some(key) && !roots.is_empty() {
		return;
	}
	*last = Some(key);
	let mut offset = Vec2::ZERO;
	for (entity, root, scroll) in &roots {
		if root.0 == shell.page {
			offset = scroll.0;
		}
		commands.entity(entity).despawn();
	}
	page::build(&mut commands, &shell, &host.0, &font, prefs.characters, size, offset);
}

fn shell_fingerprint(shell: &ShellState) -> u64 {
	use std::hash::{Hash, Hasher};
	let mut h = std::collections::hash_map::DefaultHasher::new();
	(shell.page as u8).hash(&mut h);
	(shell.opponent as u8).hash(&mut h);
	shell.bot.name().hash(&mut h);
	(shell.tile as u8).hash(&mut h);
	(shell.deck as u8).hash(&mut h);
	(shell.reward as u8).hash(&mut h);
	(shell.clock as u8).hash(&mut h);
	shell.capture.hash(&mut h);
	shell.show_rules.hash(&mut h);
	shell.notice.hash(&mut h);
	shell.ladder.elo.hash(&mut h);
	shell.ladder.games().hash(&mut h);
	crate::keyguard::revision().hash(&mut h);
	h.finish()
}

/// Account buttons for the current identity state.
fn account_buttons() -> Vec<(ShellBtn, &'static str)> {
	use crate::identity::{self, Protection};
	let passkeys = crate::keyguard::passkey_supported();
	let mut out = Vec::new();
	if identity::is_locked() {
		out.push((ShellBtn::Account(AccountAction::Unlock), "Unlock with passkey"));
	} else {
		if passkeys && identity::protection() == Protection::Plain {
			out.push((ShellBtn::Account(AccountAction::Protect), "Protect with passkey"));
		}
		out.push((ShellBtn::Account(AccountAction::ShowPhrase), "Show recovery phrase"));
	}
	if passkeys {
		out.push((ShellBtn::Account(AccountAction::RestorePasskey), "Restore with passkey"));
	}
	if cfg!(target_arch = "wasm32") {
		out.push((ShellBtn::Account(AccountAction::RestorePhrase), "Restore from recovery phrase"));
	}
	out
}

fn apply_keyguard_notices(mut shell: ResMut<ShellState>) {
	if let Some(msg) = crate::keyguard::drain_notices().pop() {
		shell.notice = msg;
	}
}

/// Keep swipe scrolling over a button from activating it. TouchInput also
/// handles a quick press and release delivered in a single browser frame.
#[derive(Default)]
struct Swipe {
	start: Option<(u64, Vec2)>,
	last_y: f32,
	moved: bool,
}

impl Swipe {
	fn update(&mut self, touch: &TouchInput, offset: &mut f32) -> Option<Vec2> {
		if touch.phase == TouchPhase::Started {
			self.start = Some((touch.id, touch.position));
			self.last_y = touch.position.y;
			self.moved = false;
		}
		let (id, start) = self.start?;
		if id != touch.id {
			return None;
		}
		self.moved |= touch.position.distance(start) > 8.0;
		if self.moved {
			*offset += self.last_y - touch.position.y;
			self.last_y = touch.position.y;
		}
		if matches!(touch.phase, TouchPhase::Ended | TouchPhase::Canceled) {
			self.start = None;
			if !self.moved && touch.phase == TouchPhase::Ended {
				return Some(start);
			}
		}
		None
	}
}

#[allow(clippy::too_many_arguments)]
fn handle_clicks(
	mut shell: ResMut<ShellState>,
	mut start: MessageWriter<StartMatch>,
	base: Res<LobbyConfig>,
	host: Res<HostRes>,
	mut division: ResMut<DivisionMatch>,
	mut prefs: ResMut<Preferences>,
	buttons: Query<(&ShellBtn, &Interaction, &ComputedNode, &UiGlobalTransform)>,
	mut roots: Query<(&mut ScrollPosition, &ComputedNode), With<ShellRoot>>,
	mut wheel: MessageReader<MouseWheel>,
	mut touches: MessageReader<TouchInput>,
	mut swipe: Local<Swipe>,
	mouse: Res<ButtonInput<MouseButton>>,
	keys: Res<ButtonInput<KeyCode>>,
) {
	let Ok((mut scroll, bounds)) = roots.single_mut() else { return };
	let mut offset = scroll.y;
	for ev in wheel.read() {
		offset -= ev.y * if ev.unit == MouseScrollUnit::Line { 38.0 } else { 1.0 };
	}
	let mut tap = None;
	for touch in touches.read() {
		tap = swipe.update(touch, &mut offset);
	}
	let limit = (bounds.content_size().y - bounds.size().y) * bounds.inverse_scale_factor();
	let offset = offset.clamp(0.0, limit.max(0.0));
	if scroll.y != offset {
		scroll.y = offset;
	}
	let action = if keys.just_pressed(KeyCode::Escape) && shell.page != ShellPage::Home {
		Some(ShellBtn::Page(ShellPage::Home))
	} else if let Some(pos) = tap {
		buttons
			.iter()
			.find(|(_, _, node, xf)| node.contains_point(**xf, pos / node.inverse_scale_factor()))
			.map(|(btn, ..)| *btn)
	} else if mouse.just_pressed(MouseButton::Left) {
		buttons
			.iter()
			.find(|(_, interaction, ..)| **interaction == Interaction::Pressed)
			.map(|(btn, ..)| *btn)
	} else {
		None
	};
	if let Some(btn) = action {
		match btn {
			ShellBtn::Characters(on) => prefs.characters = on,
			ShellBtn::Capture(on) => {
				shell.capture = on;
				shell.notice.clear();
			}
			ShellBtn::Rules => shell.show_rules = !shell.show_rules,
			ShellBtn::Page(page) => {
				shell.page = page;
				shell.show_rules = false;
				shell.notice.clear();
				replace_browser_route(&page_route(page));
			}
			ShellBtn::Opponent(OpponentKind::Online) => {
				if online_available(&host.0) {
					shell.opponent = OpponentKind::Online;
					shell.notice.clear();
				} else {
					shell.notice = OFFLINE_NOTICE.into();
				}
			}
			ShellBtn::Opponent(kind) => {
				shell.opponent = kind;
				shell.notice.clear();
			}
			ShellBtn::Bot(actor) => {
				shell.bot = actor;
				if shell.opponent != OpponentKind::Bot {
					shell.opponent = OpponentKind::Bot;
				}
				shell.notice.clear();
			}
			ShellBtn::Tile(TileKind::Iye) => {
				shell.tile = TileKind::Iye;
				shell.notice.clear();
			}
			ShellBtn::Tile(_) => {
				shell.notice = "Breakwalls and Fences are coming soon.".into();
			}
			ShellBtn::Deck(DeckKind::PartHand) => {
				shell.deck = DeckKind::PartHand;
				shell.notice.clear();
			}
			ShellBtn::Deck(_) => {
				shell.notice = "Blind and Randoms decks are coming soon.".into();
			}
			ShellBtn::Reward(kind @ (RewardKind::Casual | RewardKind::Divisions)) => {
				shell.reward = kind;
				shell.notice.clear();
			}
			ShellBtn::Reward(RewardKind::Wagers) => {
				shell.notice = "Wagers are coming soon.".into();
			}
			ShellBtn::Clock(kind) => {
				shell.clock = kind;
				shell.notice.clear();
			}
			ShellBtn::Account(action) => {
				let msg = match action {
					AccountAction::Protect => crate::keyguard::protect(&host.0),
					AccountAction::Unlock => crate::keyguard::unlock(&host.0),
					AccountAction::RestorePasskey => crate::keyguard::restore_with_passkey(&host.0),
					AccountAction::ShowPhrase => crate::keyguard::show_phrase(),
					AccountAction::RestorePhrase => crate::keyguard::restore_from_phrase(&host.0),
				};
				if !msg.is_empty() {
					shell.notice = msg;
				}
			}
			ShellBtn::Play
				if shell.opponent == OpponentKind::Online
					&& shell.reward == RewardKind::Casual
					&& crate::identity::is_locked() =>
			{
				shell.notice = "Unlock your account with a passkey in Settings.".into();
			}
			ShellBtn::Play
				if shell.opponent == OpponentKind::Online && shell.reward == RewardKind::Casual =>
			{
				if crate::remote::request_create(&host.0) {
					division.pending = None;
					shell.notice =
						"Creating a hosted game… the invite link is copied when it is ready."
							.into();
				} else {
					shell.notice = OFFLINE_NOTICE.into();
				}
			}
			ShellBtn::Play => match start_cfg(&shell, &base.0) {
				Ok((cfg, div)) => {
					division.pending = div;
					replace_browser_route(&Route::HeadToHead);
					start.write(StartMatch { cfg });
				}
				Err(msg) => shell.notice = msg,
			},
			ShellBtn::PlayPuzzle => match start_puzzle_cfg(&base.0) {
				Ok(cfg) => {
					division.pending = None;
					replace_browser_route(&Route::Puzzles);
					start.write(StartMatch { cfg });
				}
				Err(msg) => shell.notice = msg,
			},
			ShellBtn::OpenMarket => {
				let _ = open_url(&host.0.market_url);
			}
			ShellBtn::OpenLegal => {
				let _ = open_url(&host.0.legal_url);
			}
			ShellBtn::OpenPay => {
				let _ = open_url(&host.0.payment_url);
			}
		}
	}
}

const OFFLINE_NOTICE: &str =
	"Online invitations need a connected server. Choose Local or Bot to play offline.";

fn online_available(host: &HostConfig) -> bool {
	host.api_url.is_some() && crate::remote::HTTP_AVAILABLE
}

impl ShellState {
	/// Show a message on the lobby (used by server replies).
	pub fn set_notice(&mut self, msg: impl Into<String>) {
		self.notice = msg.into();
	}
}

fn page_route(page: ShellPage) -> Route {
	match page {
		ShellPage::Home => Route::Home,
		ShellPage::HeadToHead => Route::HeadToHead,
		ShellPage::Puzzles => Route::Puzzles,
		ShellPage::Market => Route::Market,
		ShellPage::Settings => Route::Settings,
	}
}

/// Match config for the lobby selection, plus the division being played when
/// Reward is Divisions.
fn start_cfg(
	shell: &ShellState,
	base: &GameConfig,
) -> Result<(GameConfig, Option<Division>), String> {
	if shell.tile != TileKind::Iye {
		return Err("Only Iye is playable in this build.".into());
	}
	if shell.deck != DeckKind::PartHand {
		return Err("Only Part-hand is playable in this build.".into());
	}
	if shell.reward == RewardKind::Wagers {
		return Err("Wagers are coming soon.".into());
	}
	let division = (shell.reward == RewardKind::Divisions).then(|| shell.ladder.division());
	if division.is_none() && shell.opponent == OpponentKind::Online {
		return Err(OFFLINE_NOTICE.into());
	}
	let mut cfg = base.clone();
	if division.is_none() && shell.capture != cfg.rules.is_capture_score() {
		use crate::game::RulesetPreset;
		cfg.rules.apply_preset(if shell.capture {
			RulesetPreset::CaptureE
		} else {
			RulesetPreset::Control
		});
	}
	cfg.show_shell = false;
	cfg.bot1 = Actor::Human;
	cfg.bot2 = match (division, shell.opponent) {
		(Some(d), _) => d.bot,
		(None, OpponentKind::Local | OpponentKind::Online) => Actor::Human,
		(None, OpponentKind::Bot) => shell.bot,
	};
	if let Some(d) = division {
		cfg.think = d.think();
		cfg.seed = rand::random();
		cfg.setup.deck_seed = Some(cfg.seed);
		cfg.match_id = None;
	}
	cfg.time_control = match shell.clock {
		ClockKind::Unclocked => None,
		ClockKind::FiveMin => Some(TimeControl::FiveMin),
		ClockKind::TwoPlusOne => Some(TimeControl::TwoPlusOne),
	};
	Ok((cfg, division))
}

/// Outcome for the human seat (P1) once the game is over.
pub fn division_outcome(status: crate::game::GameStatus) -> Option<Outcome> {
	use crate::game::{GameStatus, Player};
	match status {
		GameStatus::InProgress => None,
		GameStatus::Won { winner: Player::One, .. } => Some(Outcome::Win),
		GameStatus::Won { .. } => Some(Outcome::Loss),
		GameStatus::Draw { .. } => Some(Outcome::Draw),
	}
}

/// Record a finished Divisions match on the local ladder and save it.
/// Returns the HUD/lobby message.
pub fn record_division(shell: &mut ShellState, outcome: Outcome) -> String {
	let update = shell.ladder.record(outcome);
	let mut msg = update.message();
	if let Err(err) = shell.ladder.save() {
		msg.push_str(&format!(" (not saved: {err})"));
	}
	shell.notice = msg.clone();
	msg
}

pub fn apply_link_to_shell(shell: &mut ShellState, link: &DeepLink) {
	match &link.route {
		Route::Home => shell.page = ShellPage::Home,
		Route::HeadToHead => {
			shell.page = ShellPage::HeadToHead;
			if let Some(v) = link.query.get("opponent") {
				match v.as_str() {
					"local" => shell.opponent = OpponentKind::Local,
					"bot" => shell.opponent = OpponentKind::Bot,
					"online" => {
						shell.opponent = OpponentKind::Online;
					}
					_ => {}
				}
			}
			if let Some(v) = link.query.get("bot") {
				if let Ok(actor) = Actor::parse(v) {
					if !actor.is_human() {
						shell.bot = actor;
						shell.opponent = OpponentKind::Bot;
					}
				}
			}
			if let Some(v) = link.query.get("reward") {
				match v.to_ascii_lowercase().as_str() {
					"casual" => shell.reward = RewardKind::Casual,
					"divisions" | "division" => shell.reward = RewardKind::Divisions,
					_ => {}
				}
			}
			if let Some(mode) = link.query.get("objective") {
				match mode.as_str() {
					"capture" => shell.capture = true,
					"control" => shell.capture = false,
					_ => {}
				}
			}
			if let Some(v) = link.query.get("time") {
				match TimeControl::parse(v) {
					Ok(TimeControl::FiveMin) => shell.clock = ClockKind::FiveMin,
					Ok(TimeControl::TwoPlusOne) => shell.clock = ClockKind::TwoPlusOne,
					Err(_) if v.eq_ignore_ascii_case("off") => {
						shell.clock = ClockKind::Unclocked;
					}
					Err(_) => {}
				}
			}
		}
		Route::Puzzles => shell.page = ShellPage::Puzzles,
		Route::Market => shell.page = ShellPage::Market,
		Route::Settings => shell.page = ShellPage::Settings,
		Route::Game { .. } => {}
	}
}

fn apply_deep_links(
	mut shell: ResMut<ShellState>,
	mut links: MessageReader<IncomingUrl>,
	base: Res<LobbyConfig>,
	mut start: MessageWriter<StartMatch>,
) {
	for IncomingUrl { uri } in links.read() {
		let link = DeepLink::parse(uri);
		if matches!(link.route, Route::Game { .. }) {
			continue;
		}
		apply_link_to_shell(&mut shell, &link);
		if matches!(link.route, Route::Puzzles) {
			if let Some(name) = link.query.get("play") {
				match start_puzzle_named(&base.0, name) {
					Ok(cfg) => {
						start.write(StartMatch { cfg });
					}
					Err(_) => shell.notice = "That puzzle is unavailable.".into(),
				}
			}
		}
	}
}

fn start_puzzle_cfg(base: &GameConfig) -> Result<GameConfig, String> {
	start_puzzle_named(base, "grove")
}

fn start_puzzle_named(base: &GameConfig, name: &str) -> Result<GameConfig, String> {
	let mut cfg = base.clone();
	cfg.apply_puzzle(name)?;
	Ok(cfg)
}

/// Seed a local match from `/game/<id>` until the server hosts real ids.
pub fn seed_from_match_id(id: &str) -> u64 {
	use std::hash::{Hash, Hasher};
	let mut h = std::collections::hash_map::DefaultHasher::new();
	id.hash(&mut h);
	let n = h.finish();
	if n == 0 {
		1
	} else {
		n
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]

	use super::*;
	use crate::game::{EndReason, GameStatus, Player};

	#[test]
	fn divisions_play_uses_the_division_bot_and_budget() {
		let shell = ShellState {
			reward: RewardKind::Divisions,
			opponent: OpponentKind::Local,
			..ShellState::default()
		};
		let (cfg, div) = start_cfg(&shell, &GameConfig::default()).unwrap();
		let div = div.unwrap();
		assert_eq!(div, shell.ladder.division());
		assert!(cfg.bot1.is_human());
		assert_eq!(cfg.bot2, div.bot);
		assert_eq!(cfg.think, div.think());
	}

	#[test]
	fn casual_play_has_no_division() {
		let shell = ShellState::default();
		let (cfg, div) = start_cfg(&shell, &GameConfig::default()).unwrap();
		assert!(div.is_none());
		assert_eq!(cfg.bot2, shell.bot);
		let wagers = ShellState { reward: RewardKind::Wagers, ..ShellState::default() };
		assert!(start_cfg(&wagers, &GameConfig::default()).is_err());
	}

	#[test]
	fn outcome_is_from_the_human_seat() {
		assert_eq!(division_outcome(GameStatus::InProgress), None);
		assert_eq!(
			division_outcome(GameStatus::Won {
				winner: Player::One,
				reason: EndReason::DoublePass
			}),
			Some(Outcome::Win)
		);
		assert_eq!(
			division_outcome(GameStatus::Won {
				winner: Player::Two,
				reason: EndReason::DoublePass
			}),
			Some(Outcome::Loss)
		);
		assert_eq!(
			division_outcome(GameStatus::Draw { reason: EndReason::DoublePass }),
			Some(Outcome::Draw)
		);
	}

	#[test]
	fn capture_lobby_has_a_graveyard_without_changing_the_ladder() {
		let base = GameConfig::default();
		let mut shell = ShellState::default();
		apply_link_to_shell(&mut shell, &DeepLink::parse("#/h2h?objective=capture&opponent=local"));
		let (capture, _) = start_cfg(&shell, &base).unwrap();
		assert_eq!(capture.rules, crate::game::RuleSet::capture_e());
		assert!(capture.rules.graveyard);
		assert!(capture.bot2.is_human());
		shell.reward = RewardKind::Divisions;
		let (ranked, _) = start_cfg(&shell, &base).unwrap();
		assert_eq!(ranked.rules, base.rules);
	}

	#[test]
	fn puzzle_launch_never_replaces_the_regular_deal() {
		let puzzle = start_puzzle_cfg(&GameConfig::default()).unwrap();
		let base = LobbyConfig::new(&puzzle);
		let (cfg, _) = start_cfg(&ShellState::default(), &base.0).unwrap();
		assert!(!cfg.skip_setup && !cfg.rules.solo);
		assert!(cfg.puzzle.is_none());
	}

	#[test]
	fn swipe_over_a_button_scrolls_without_selecting() {
		let mut swipe = Swipe::default();
		let mut offset = 0.0;
		let touch = |phase, y| TouchInput {
			phase,
			position: Vec2::new(50.0, y),
			window: Entity::PLACEHOLDER,
			force: None,
			id: 1,
		};
		use TouchPhase::{Canceled, Ended, Moved, Started};
		swipe.update(&touch(Started, 140.0), &mut offset);
		swipe.update(&touch(Moved, 90.0), &mut offset);
		assert_eq!(swipe.update(&touch(Ended, 60.0), &mut offset), None);
		assert_eq!(offset, 80.0);
		swipe.update(&touch(Started, 140.0), &mut offset);
		assert_eq!(swipe.update(&touch(Canceled, 140.0), &mut offset), None);
		swipe.update(&touch(Started, 140.0), &mut offset);
		assert_eq!(swipe.update(&touch(Ended, 137.0), &mut offset), Some(Vec2::new(50.0, 140.0)));
		assert_eq!(offset, 80.0);
	}

	#[test]
	fn reward_deep_link() {
		let mut shell = ShellState::default();
		apply_link_to_shell(&mut shell, &DeepLink::parse("#/h2h?reward=divisions"));
		assert_eq!(shell.page, ShellPage::HeadToHead);
		assert_eq!(shell.reward, RewardKind::Divisions);
	}
}
