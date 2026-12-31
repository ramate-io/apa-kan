//! Responsive launch menus and the boundary between navigation and matches.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;

mod collection;
mod learn;
mod lesson;
pub(crate) mod lineup;
mod storage;
use crate::tutorial::{Action as Learn, Practice};
use learn::Screen;
mod lobby;
mod page;
pub(crate) mod puzzles;
pub(crate) use page::rosette;

use crate::ai::Actor;
use crate::clock::TimeControl;
use crate::config::GameConfig;
use crate::divisions::{Division, Ladder, Outcome};
use crate::host::HostConfig;
use crate::platform::{open_url, replace_browser_route, IncomingUrl};
use crate::route::{DeepLink, Route};
use crate::ui::{tips, Preferences, UiFont};
use crate::visual::{RimStyle, RingPalette};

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
	Puzzles,
	HeadToHead,
	Tiles,
	Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum OpponentKind {
	#[default]
	Local,
	Bot,
	Ranked,
	Online,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum RewardKind {
	#[default]
	Casual,
	Divisions,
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
	learn: learn::Flow,
	pub(crate) practice: Option<Practice>,
	lesson_revision: u64,
	page: ShellPage,
	opponent: OpponentKind,
	bot: Actor,
	puzzles: puzzles::PuzzleMenu,
	collection: collection::Browser,
	patterns: lobby::Guide,
	reward: RewardKind,
	clock: ClockKind,
	review: bool,
	notice: String,
	ladder: Ladder,
}

impl Default for ShellState {
	fn default() -> Self {
		Self {
			page: ShellPage::Puzzles,
			learn: default(),
			practice: None,
			lesson_revision: 0,
			opponent: OpponentKind::Bot,
			bot: Actor::Greedy,
			puzzles: default(),
			collection: default(),
			patterns: default(),
			reward: RewardKind::Casual,
			clock: ClockKind::FiveMin,
			review: false,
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
struct Frame;
#[derive(Component)]
struct ShellRoot(ShellPage);

#[derive(Component, Clone, Copy)]
enum ShellBtn {
	SwipeHelp,
	Lesson(Learn),
	Page(ShellPage),
	Opponent(OpponentKind),
	Bot(Actor),
	Puzzle(puzzles::PuzzleAction),
	Guide(lobby::Action),
	Browse(collection::Action),
	Manage(collection::Manage),
	Reward(RewardKind),
	Clock(ClockKind),
	Review(bool),
	Characters(bool),
	Rims(RimStyle),
	Palette(RingPalette),
	Direct(bool),
	UseStarter,
	Play,
	PlayPuzzle(crate::puzzle_catalog::Choice),
	Shuffle(Option<&'static crate::puzzle_catalog::Playlist>),
	OpenMarket,
	OpenLegal,
	OpenPay,
	Account(AccountAction),
}

/// Browser account controls live in the host page to preserve the user
/// gesture for WebAuthn, keyboard focus and clipboard access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccountAction {
	#[cfg(target_arch = "wasm32")]
	Settings,
	#[cfg(target_arch = "wasm32")]
	Shop,
	#[cfg(target_arch = "wasm32")]
	MyTiles,
	#[cfg(not(target_arch = "wasm32"))]
	ShowPhrase,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
	#[wasm_bindgen(js_name = apakanSettings)]
	fn open_account_settings();
	#[wasm_bindgen(js_name = apakanShop)]
	fn open_shop();
	#[wasm_bindgen(js_name = apakanMyTiles)]
	fn open_my_tiles();
	#[wasm_bindgen(catch, js_name = apakanDeckVersion)]
	fn deck_version() -> Result<u32, wasm_bindgen::JsValue>;
}

pub fn plugin(app: &mut App) {
	#[cfg(not(target_arch = "wasm32"))]
	app.add_systems(
		Update,
		collection::type_name.before(handle_clicks).run_if(in_state(AppScreen::Shell)),
	);
	puzzles::register(app);
	app.world()
		.resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
		.insert_asset(
			default(),
			std::path::Path::new("menu-icons.png"),
			&include_bytes!("../assets/menu-icons.png")[..],
		);
	let cfg = &app.world().resource::<crate::ui::ConfigRes>().0;
	let base = LobbyConfig::new(cfg);
	let mut shell = ShellState { learn: learn::Flow::load(), ladder: Ladder::load(), ..default() };
	// Native --puzzle launches skip the menu and its deep-link handler.
	shell.puzzles.direct(cfg);
	app.insert_resource(base)
		.insert_resource(shell)
		.init_resource::<HostRes>()
		.init_resource::<DivisionMatch>()
		.init_resource::<tips::Carousel>()
		.add_message::<StartMatch>()
		.add_message::<LeaveMatch>()
		.add_systems(OnExit(AppScreen::Shell), despawn_root)
		.add_systems(
			Update,
			(
				puzzles::sync,
				puzzles::search::input,
				tips::carousel,
				handle_clicks,
				apply_deep_links,
				rebuild_if_needed,
				focus_outline,
				page::hover,
			)
				.chain()
				.run_if(in_state(AppScreen::Shell)),
		);
}

fn despawn_root(
	mut commands: Commands,
	roots: Query<Entity, With<Frame>>,
	mut carousel: ResMut<tips::Carousel>,
) {
	*carousel = tips::Carousel::default();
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
	roots: Query<(&ShellRoot, &ScrollPosition)>,
	frames: Query<Entity, With<Frame>>,
	assets: Res<AssetServer>,
	mut images: ResMut<Assets<Image>>,
	mut library: Local<collection::Library>,
	base: Res<LobbyConfig>,
	mut last: Local<Option<(u64, Preferences, Vec2)>>,
) {
	let Ok(window) = windows.single() else { return };
	let size = window.resolution.size();
	let key = (shell_fingerprint(&shell), *prefs, size);
	if *last == Some(key) && !roots.is_empty() {
		return;
	}
	*last = Some(key);
	let mut offset = Vec2::ZERO;
	for (root, scroll) in &roots {
		if root.0 == shell.page {
			offset = scroll.0;
		}
	}
	for entity in &frames {
		commands.entity(entity).despawn();
	}
	library.set_rim_style(prefs.rim_style);
	library.set_palette(prefs.palette);
	if shell.learn.screen != Screen::Closed {
		library.prepare(shell.practice.as_ref(), prefs.characters, &mut images);
		lesson::build(
			&mut commands,
			&shell,
			&font,
			prefs.characters,
			size,
			offset,
			&library,
			&mut images,
		);
		return;
	}
	if matches!(shell.page, ShellPage::HeadToHead | ShellPage::Tiles) {
		let personal = if shell.page == ShellPage::Tiles {
			shell.collection.personal() && !crate::remote::owned_slots().is_empty()
		} else {
			matches!(shell.opponent, OpponentKind::Online | OpponentKind::Ranked)
				&& shell.reward == RewardKind::Casual
		};
		library.refresh(&base.0.rules, &mut images, personal);
		if shell.page == ShellPage::HeadToHead && shell.opponent == OpponentKind::Bot {
			library.prepare(None, true, &mut images);
		}
	}
	if shell.page == ShellPage::Settings {
		library.prepare_rim_choices(prefs.characters, &mut images);
	}
	page::build(&mut commands, &shell, &host.0, &font, &prefs, size, offset, &assets, &library);
}

fn shell_fingerprint(shell: &ShellState) -> u64 {
	use std::hash::{Hash, Hasher};
	let mut h = std::collections::hash_map::DefaultHasher::new();
	shell.learn.hash(&mut h);
	shell.lesson_revision.hash(&mut h);
	(shell.page as u8).hash(&mut h);
	(shell.opponent as u8).hash(&mut h);
	shell.bot.name().hash(&mut h);
	shell.puzzles.hash(&mut h);
	shell.collection.hash(&mut h);
	#[cfg(target_arch = "wasm32")]
	if matches!(shell.page, ShellPage::Tiles | ShellPage::HeadToHead) {
		deck_version().unwrap_or_default().hash(&mut h);
	}
	shell.patterns.hash(&mut h);
	crate::identity::account().hash(&mut h);
	(shell.reward as u8).hash(&mut h);
	(shell.clock as u8).hash(&mut h);
	crate::remote::direct_enabled().hash(&mut h);
	crate::remote::ranked::label().hash(&mut h);
	shell.review.hash(&mut h);
	shell.notice.hash(&mut h);
	shell.ladder.elo.hash(&mut h);
	shell.ladder.games().hash(&mut h);
	h.finish()
}

/// Account buttons for the current identity state.
fn account_buttons() -> Vec<(ShellBtn, &'static str)> {
	#[cfg(target_arch = "wasm32")]
	let button = (AccountAction::Settings, "Account settings");
	#[cfg(not(target_arch = "wasm32"))]
	let button = (AccountAction::ShowPhrase, "Show recovery phrase");
	vec![(ShellBtn::Account(button.0), button.1)]
}

/// Register the same actions as the arrows on the entire page, including gaps.
#[derive(Component)]
struct SwipePages {
	previous: ShellBtn,
	next: ShellBtn,
}

#[derive(Debug, PartialEq)]
enum Gesture {
	Tap(Vec2),
	Page { origin: Vec2, forward: bool },
}

#[derive(Default)]
enum Axis {
	#[default]
	Pending,
	Horizontal,
	Vertical,
}

/// TouchInput also handles a quick press and release in a single browser frame.
#[derive(Default)]
struct Swipe {
	start: Option<(u64, Vec2)>,
	last_y: f32,
	axis: Axis,
}

impl Swipe {
	fn update(&mut self, touch: &TouchInput, offset: &mut f32) -> Option<Gesture> {
		if touch.phase == TouchPhase::Started {
			if self.start.is_some() {
				self.start = None;
				return None;
			}
			self.start = Some((touch.id, touch.position));
			self.last_y = touch.position.y;
			self.axis = Axis::Pending;
		}
		let (id, origin) = self.start?;
		if id != touch.id {
			return None;
		}
		if touch.phase == TouchPhase::Canceled {
			self.start = None;
			return None;
		}
		let delta = origin - touch.position;
		if matches!(self.axis, Axis::Pending) && delta.length() > 8. {
			self.axis =
				if delta.x.abs() > delta.y.abs() { Axis::Horizontal } else { Axis::Vertical };
		}
		if matches!(self.axis, Axis::Vertical) {
			*offset += self.last_y - touch.position.y;
			self.last_y = touch.position.y;
		}
		if touch.phase != TouchPhase::Ended {
			return None;
		}
		self.start = None;
		match self.axis {
			Axis::Pending => Some(Gesture::Tap(origin)),
			Axis::Horizontal if delta.x.abs() > 32. && delta.x.abs() > delta.y.abs() => {
				Some(Gesture::Page { origin, forward: delta.x > 0. })
			}
			_ => None,
		}
	}
}

#[allow(clippy::too_many_arguments)]
fn handle_clicks(
	mut carousel: ResMut<tips::Carousel>,
	mut shell: ResMut<ShellState>,
	mut start: MessageWriter<StartMatch>,
	base: Res<LobbyConfig>,
	host: Res<HostRes>,
	mut division: ResMut<DivisionMatch>,
	mut prefs: ResMut<Preferences>,
	buttons: Query<(&ShellBtn, &Interaction, &ComputedNode, &UiGlobalTransform)>,
	pages: Query<(&SwipePages, &ComputedNode, &UiGlobalTransform)>,
	mut roots: Query<(&mut ScrollPosition, &ComputedNode), With<ShellRoot>>,
	mut wheel: MessageReader<MouseWheel>,
	mut touches: MessageReader<TouchInput>,
	mut swipe: Local<Swipe>,
	mouse: Res<ButtonInput<MouseButton>>,
	keys: Res<ButtonInput<KeyCode>>,
) {
	if carousel.blocked {
		*swipe = Swipe::default();
		wheel.clear();
		touches.clear();
		return;
	}
	let Ok((mut scroll, bounds)) = roots.single_mut() else { return };
	let mut offset = scroll.y;
	for ev in wheel.read() {
		offset -= ev.y * if ev.unit == MouseScrollUnit::Line { 38.0 } else { 1.0 };
	}
	let mut gesture = None;
	let mut touched = false;
	for touch in touches.read() {
		touched = true;
		gesture = swipe.update(touch, &mut offset);
	}
	let y = bounds.size().y * bounds.inverse_scale_factor();
	let mobile = bounds.size().x * bounds.inverse_scale_factor() < page::MOBILE_WIDTH;
	let header = if mobile { page::MOBILE_HEADER } else { page::HEADER };
	let limit = (bounds.content_size().y - bounds.size().y) * bounds.inverse_scale_factor();
	let offset = offset.clamp(0.0, limit.max(0.0));
	if scroll.y != offset {
		scroll.y = offset;
	}
	let learning = shell.learn.screen != Screen::Closed;
	let browsing = shell.can_browse_puzzles();
	let mut keyboard = None;
	#[cfg(not(target_arch = "wasm32"))]
	if browsing && shell.puzzles.editing && keys.get_just_pressed().next().is_some() {
		return;
	}
	if browsing {
		if keys.any_just_pressed([KeyCode::F1, KeyCode::Slash])
			&& buttons.iter().any(|(btn, ..)| matches!(btn, ShellBtn::SwipeHelp))
		{
			carousel.request = true;
			return;
		}
		if keys.any_just_pressed([KeyCode::Tab, KeyCode::ArrowDown, KeyCode::ArrowUp]) {
			let mut order = buttons
				.iter()
				.filter_map(|(btn, _, node, xf)| {
					let action = puzzles::Focus::from_button(*btn)?;
					let pos = xf.translation * node.inverse_scale_factor();
					Some((pos.y.round() as i32, pos.x.round() as i32, action))
				})
				.collect::<Vec<_>>();
			order.sort_by_key(|(y, x, _)| (*y, *x));
			let mut seen = std::collections::HashSet::new();
			order.retain(|(_, _, action)| seen.insert(*action));
			if keys.pressed(KeyCode::ShiftLeft)
				|| keys.pressed(KeyCode::ShiftRight)
				|| keys.just_pressed(KeyCode::ArrowUp)
			{
				order.reverse();
			}
			if !order.is_empty() {
				let i = order
					.iter()
					.position(|(_, _, a)| Some(*a) == shell.puzzles.focus)
					.map_or(0, |i| (i + 1) % order.len());
				let (row, _, focus) = order[i];
				shell.puzzles.focus = Some(focus);
				let row = row as f32;
				scroll.y = (scroll.y + row
					- row.clamp(header + 56., (header + y - 56.).max(header + 56.)))
				.clamp(0., limit.max(0.));
			}
			return;
		}
		if keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) {
			keyboard = shell.puzzles.focus.map(puzzles::Focus::button);
		}
	}
	if learning
		&& (keys.just_pressed(KeyCode::Tab)
			|| keys.just_pressed(KeyCode::ArrowDown)
			|| keys.just_pressed(KeyCode::ArrowUp))
	{
		let mut order: Vec<_> = buttons
			.iter()
			.filter_map(|(btn, _, node, xf)| {
				let ShellBtn::Lesson(a) = *btn else { return None };
				let pos = xf.translation * node.inverse_scale_factor();
				Some((pos.y.round() as i32, pos.x.round() as i32, a))
			})
			.collect();
		order.sort_by_key(|(y, x, _)| (*y, *x));
		let reverse = keys.pressed(KeyCode::ShiftLeft)
			|| keys.pressed(KeyCode::ShiftRight)
			|| keys.just_pressed(KeyCode::ArrowUp);
		if reverse {
			order.reverse()
		}
		if !order.is_empty() {
			let i = order
				.iter()
				.position(|(_, _, a)| Some(*a) == shell.learn.focus)
				.map_or(0, |i| (i + 1) % order.len());
			let (y, _, a) = order[i];
			shell.learn.focus = Some(a);
			if !matches!(a, Learn::Skip | Learn::Back | Learn::Exit) {
				let top = header;
				let bottom = top + bounds.size().y * bounds.inverse_scale_factor();
				scroll.y = (scroll.y + y as f32
					- (y as f32).clamp(top + 20., (bottom - 20.).max(top + 20.)))
				.clamp(0., limit.max(0.));
			}
		}
		return;
	}
	let action = if keyboard.is_some() {
		keyboard
	} else if learning && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space)) {
		shell.learn.focus.map(ShellBtn::Lesson)
	} else if learning && keys.just_pressed(KeyCode::Escape) {
		Some(ShellBtn::Lesson(if shell.practice.as_ref().is_some_and(|p| p.inspect.is_some()) {
			Learn::Close
		} else {
			Learn::Back
		}))
	} else if keys.just_pressed(KeyCode::Escape) {
		Some(if shell.page == ShellPage::Tiles && shell.collection.editing() {
			shell.collection.back()
		} else if shell.review {
			ShellBtn::Review(false)
		} else if shell.patterns.open {
			ShellBtn::Guide(lobby::Action::Expand(false))
		} else {
			ShellBtn::Page(ShellPage::Puzzles)
		})
	} else if let Some(Gesture::Page { origin, forward }) = gesture {
		if !(header..header + y).contains(&origin.y) {
			return;
		}
		pages
			.iter()
			.find(|(_, node, xf)| node.contains_point(**xf, origin / node.inverse_scale_factor()))
			.map(|(actions, ..)| if forward { actions.next } else { actions.previous })
	} else if let Some(Gesture::Tap(pos)) = gesture {
		// A scrolled item can overlap the fixed navigation bar in layout space.
		let nav = if mobile { pos.y >= header + y } else { pos.y < header };
		buttons
			.iter()
			.find(|(btn, _, node, xf)| {
				(if learning {
					match btn {
						ShellBtn::Lesson(Learn::Skip)
							if shell.practice.is_some()
								|| shell.learn.screen == Screen::Welcome =>
						{
							pos.y < header
						}
						ShellBtn::Lesson(Learn::Back | Learn::Exit) if shell.practice.is_some() => {
							pos.y >= header + y
						}
						ShellBtn::Lesson(Learn::Exit) if shell.learn.screen == Screen::Help => {
							pos.y < header
						}
						_ => pos.y >= header && pos.y < header + y,
					}
				} else if shell.page == ShellPage::Tiles && shell.collection.editing() {
					match btn {
						ShellBtn::Manage(collection::Manage::Cancel | collection::Manage::Save)
						| ShellBtn::Browse(collection::Action::Show(collection::Panel::Gallery)) => pos.y < header,
						ShellBtn::Browse(collection::Action::Show(collection::Panel::Review))
							if mobile =>
						{
							pos.y >= header + y
						}
						_ => pos.y >= header && pos.y < header + y,
					}
				} else if matches!(btn, ShellBtn::Lesson(Learn::Help)) {
					pos.y < header
				} else {
					(matches!(btn, ShellBtn::Page(_)) == nav) && (pos.y >= header || nav)
				}) && node.contains_point(**xf, pos / node.inverse_scale_factor())
			})
			.map(|(btn, ..)| *btn)
	} else if !touched && swipe.start.is_none() && mouse.just_pressed(MouseButton::Left) {
		buttons
			.iter()
			.find(|(_, interaction, ..)| **interaction == Interaction::Pressed)
			.map(|(btn, ..)| *btn)
	} else {
		None
	};
	if let Some(btn) = action {
		#[cfg(not(target_arch = "wasm32"))]
		{
			shell.puzzles.editing = false;
		}
		if !matches!(btn, ShellBtn::SwipeHelp) {
			shell.puzzles.focus = None;
		}
		if crate::remote::ranked::searching() {
			if matches!(btn, ShellBtn::Play | ShellBtn::Page(_) | ShellBtn::Review(false)) {
				crate::remote::ranked::cancel();
				if matches!(btn, ShellBtn::Review(false)) {
					shell.review = false;
				}
				if let ShellBtn::Page(page) = btn {
					shell.review = false;
					shell.page = page;
					scroll.y = 0.;
					replace_browser_route(&page_route(page));
				}
			}
			shell.notice.clear();
			return;
		}
		match btn {
			ShellBtn::SwipeHelp => carousel.request = true,
			ShellBtn::Lesson(a) => {
				let old = shell.learn.screen;
				shell.lesson_action(a);
				if matches!(a, Learn::FirstSteps)
					&& shell.practice.is_none()
					&& matches!(old, Screen::Lesson(..))
				{
					let choice = shell.puzzles.selection;
					shell.launch_puzzle(choice, &base.0, &mut start, &mut division);
				}
				if old != shell.learn.screen || matches!(a, Learn::Retry) {
					scroll.y = 0.;
				}
			}
			ShellBtn::Characters(on) => prefs.characters = on,
			ShellBtn::Rims(style) => prefs.rim_style = style,
			ShellBtn::Palette(palette) => prefs.palette = palette,
			ShellBtn::Direct(on) => crate::remote::set_direct(on),
			ShellBtn::Review(on) => {
				shell.review = on;
				shell.notice.clear();
				scroll.y = 0.;
			}
			ShellBtn::Puzzle(action) => {
				carousel.browsed = matches!(action, puzzles::PuzzleAction::Spotlight(_));
				shell.puzzles.apply(action);
				if matches!(
					action,
					puzzles::PuzzleAction::Show(_)
						| puzzles::PuzzleAction::Track(_)
						| puzzles::PuzzleAction::ClearSearch
				) {
					scroll.y = 0.;
				}
			}
			ShellBtn::Guide(action) => {
				shell.patterns.apply(action);
			}
			ShellBtn::Manage(a) => {
				shell.collection.manage(a, &base.0.rules);
				scroll.y = 0.;
			}
			ShellBtn::Browse(action) => {
				shell.collection.apply(action);
				if matches!(action, collection::Action::Page(_)) {
					return;
				}
				if !matches!(action, collection::Action::Inspect(_))
					|| (!shell.review
						&& !shell.collection.in_decks()
						&& page::content_width(bounds.size().x * bounds.inverse_scale_factor())
							< 810.)
				{
					scroll.y = 0.;
				}
			}
			ShellBtn::UseStarter => {
				if !crate::remote::owned_slots().is_empty() {
					if shell.collection.personal() {
						shell.opponent = OpponentKind::Online;
					} else if matches!(shell.opponent, OpponentKind::Online | OpponentKind::Ranked)
					{
						shell.opponent = OpponentKind::Bot;
					}
					shell.reward = RewardKind::Casual;
				}
				shell.review = false;
				shell.page = ShellPage::HeadToHead;
				shell.notice.clear();
				shell.enter_lesson(&Route::HeadToHead);
				replace_browser_route(&Route::HeadToHead);
			}
			ShellBtn::Page(page) => {
				if shell.page == ShellPage::Tiles && shell.collection.in_decks() {
					shell.collection.manage(collection::Manage::Cancel, &base.0.rules);
				}
				shell.page = page;
				scroll.y = 0.;
				shell.patterns.open = false;
				shell.review = false;
				shell.notice.clear();
				shell.enter_lesson(&page_route(page));
				replace_browser_route(&page_route(page));
			}
			ShellBtn::Opponent(kind @ (OpponentKind::Ranked | OpponentKind::Online)) => {
				shell.opponent = kind;
				if kind == OpponentKind::Ranked && shell.clock == ClockKind::Unclocked {
					shell.clock = ClockKind::FiveMin;
				}
				shell.reward = RewardKind::Casual;
				if online_available(&host.0) {
					shell.notice.clear();
				} else {
					shell.notice = OFFLINE_NOTICE.into();
				}
			}
			ShellBtn::Opponent(kind) => {
				shell.opponent = kind;
				shell.reward = RewardKind::Casual;
				shell.notice.clear();
			}
			ShellBtn::Bot(actor) => {
				shell.bot = actor;
				if shell.opponent != OpponentKind::Bot {
					shell.opponent = OpponentKind::Bot;
				}
				shell.notice.clear();
			}
			ShellBtn::Reward(kind) => {
				shell.reward = kind;
				shell.opponent = OpponentKind::Bot;
				shell.notice.clear();
			}
			ShellBtn::Clock(kind) => {
				shell.clock = kind;
				shell.notice.clear();
			}
			#[cfg(target_arch = "wasm32")]
			ShellBtn::Account(AccountAction::Settings) => open_account_settings(),
			#[cfg(target_arch = "wasm32")]
			ShellBtn::Account(AccountAction::Shop) => open_shop(),
			#[cfg(target_arch = "wasm32")]
			ShellBtn::Account(AccountAction::MyTiles) => open_my_tiles(),
			#[cfg(not(target_arch = "wasm32"))]
			ShellBtn::Account(AccountAction::ShowPhrase) => {
				shell.notice = crate::keyguard::show_phrase();
			}
			ShellBtn::Play
				if matches!(shell.opponent, OpponentKind::Online | OpponentKind::Ranked)
					&& shell.reward == RewardKind::Casual
					&& crate::identity::is_locked() =>
			{
				shell.notice = "Open Account settings to resume online play.".into();
			}
			ShellBtn::Play
				if shell.opponent == OpponentKind::Ranked && shell.reward == RewardKind::Casual =>
			{
				if crate::remote::ranked::start(&host.0, shell.clock == ClockKind::TwoPlusOne) {
					replace_browser_route(&Route::HeadToHead);
					division.pending = None;
					shell.notice.clear();
				} else {
					shell.notice = OFFLINE_NOTICE.into();
				}
			}
			ShellBtn::Play
				if shell.opponent == OpponentKind::Online && shell.reward == RewardKind::Casual =>
			{
				let created = crate::remote::request_starter_challenge(&host.0);
				if created {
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
					shell.review = false;
					replace_browser_route(&Route::HeadToHead);
					start.write(StartMatch { cfg });
				}
				Err(msg) => shell.notice = msg,
			},
			ShellBtn::PlayPuzzle(choice) => {
				shell.puzzles.select(choice);
				shell.play_selection(&base.0, &mut start, &mut division);
				scroll.y = 0.;
			}
			ShellBtn::Shuffle(track) => {
				if shell.puzzles.start_shuffle(track).is_some() {
					shell.play_selection(&base.0, &mut start, &mut division);
					scroll.y = 0.;
				}
			}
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
	"Online play needs a connected server. Choose Local or Bot to play offline.";

fn focus_outline(
	mut commands: Commands,
	shell: Res<ShellState>,
	buttons: Query<(Entity, &ShellBtn), Added<ShellBtn>>,
) {
	for (id, btn) in &buttons {
		if let ShellBtn::Lesson(a) = btn {
			commands.entity(id).insert(LessonControl(*a));
		}
		if shell
			.learn
			.focus
			.is_some_and(|focus| matches!(btn,ShellBtn::Lesson(a) if *a==focus))
			|| shell
				.puzzles
				.focus
				.is_some_and(|focus| puzzles::Focus::from_button(*btn) == Some(focus))
		{
			commands
				.entity(id)
				.insert(Outline { width: px(3), offset: px(2), color: page::TEAL });
		}
	}
}

#[derive(Component)]
pub(crate) struct LessonControl(pub Learn);

impl ShellState {
	pub(crate) fn can_browse_puzzles(&self) -> bool {
		self.learn.screen == Screen::Closed && self.page == ShellPage::Puzzles
	}

	fn rebuild_practice(&mut self) {
		self.practice = match self.learn.screen {
			Screen::Lesson(course, step) => Some(Practice::new(course, step)),
			_ => None,
		};
		self.lesson_revision = self.lesson_revision.wrapping_add(1);
	}
	fn enter_lesson(&mut self, route: &Route) {
		if crate::remote::creating() {
			return;
		}
		let old = self.learn.screen;
		self.learn.enter(route);
		if self.learn.screen != old {
			self.rebuild_practice()
		}
	}
	fn dismiss_lesson(&mut self) {
		self.learn.exit();
		self.practice = None;
	}
	pub(crate) fn lesson_focus(&self) -> Option<Learn> {
		self.learn.focus
	}
	fn lesson_action(&mut self, a: Learn) {
		self.learn.focus = None;
		let route = match a {
			Learn::Help => {
				if !crate::remote::creating() {
					self.learn.help();
				}
				None
			}
			Learn::Choose => {
				self.learn.choose();
				None
			}
			Learn::Start(c) => {
				self.learn.start(c);
				None
			}
			Learn::Replay(c) => {
				self.learn.replay(c);
				None
			}
			Learn::Back => {
				self.learn.back();
				None
			}
			Learn::Exit => {
				self.learn.exit();
				None
			}
			Learn::FirstSteps if self.practice.as_ref().is_some_and(|p| p.offers_first_steps()) => {
				self.learn.exit();
				self.puzzles.first_steps();
				Some(Route::Puzzles)
			}
			Learn::Skip => self.learn.skip(),
			Learn::Retry => {
				self.learn.retry();
				None
			}
			Learn::Next if self.practice.as_ref().is_some_and(|p| p.solved) => self.learn.next(),
			_ => {
				if let Some(p) = &mut self.practice {
					p.input(a);
					if p.solved {
						self.learn.solved();
					}
					self.lesson_revision = self.lesson_revision.wrapping_add(1);
				}
				return;
			}
		};
		self.rebuild_practice();
		if let Some(route) = route {
			self.review = false;
			self.patterns.open = false;
			if page_route(self.page) != route && route != Route::Home {
				apply_link_to_shell(self, &DeepLink { route: route.clone(), query: default() });
				replace_browser_route(&route);
			} else if route == Route::Home && self.page != ShellPage::Puzzles {
				self.page = ShellPage::Puzzles;
				replace_browser_route(&route);
			}
		}
	}
}

fn online_available(host: &HostConfig) -> bool {
	host.api_url.is_some()
}

impl ShellState {
	/// Show a message on the lobby (used by server replies).
	pub(crate) fn ranked_lobby(&mut self, blitz: bool) {
		self.dismiss_lesson();
		self.page = ShellPage::HeadToHead;
		self.opponent = OpponentKind::Ranked;
		self.reward = RewardKind::Casual;
		self.clock = if blitz { ClockKind::TwoPlusOne } else { ClockKind::FiveMin };
		self.review = true;
		self.notice.clear();
	}
	pub fn set_notice(&mut self, msg: impl Into<String>) {
		self.notice = msg.into();
	}
}

fn page_route(page: ShellPage) -> Route {
	match page {
		ShellPage::HeadToHead => Route::HeadToHead,
		ShellPage::Puzzles => Route::Puzzles,
		ShellPage::Tiles => Route::Tiles,
		ShellPage::Settings => Route::Settings,
	}
}

/// Match config for the lobby selection, plus the division being played when
/// Reward is Divisions.
fn start_cfg(
	shell: &ShellState,
	base: &GameConfig,
) -> Result<(GameConfig, Option<Division>), String> {
	let division = (shell.reward == RewardKind::Divisions).then(|| shell.ladder.division());
	if division.is_none() && matches!(shell.opponent, OpponentKind::Online | OpponentKind::Ranked) {
		return Err(OFFLINE_NOTICE.into());
	}
	let mut cfg = base.clone();
	cfg.show_shell = false;
	cfg.bot1 = Actor::Human;
	cfg.bot2 = match (division, shell.opponent) {
		(Some(d), _) => d.bot,
		(None, OpponentKind::Local | OpponentKind::Online | OpponentKind::Ranked) => Actor::Human,
		(None, OpponentKind::Bot) => shell.bot,
	};
	if let Some(d) = division {
		cfg.think = d.think();
		cfg.match_id = None;
	}
	// The player's saved starter is account-bound. The second offline seat
	// has no account here, so use this device's persistent guest deck.
	cfg.seed = rand::random();
	cfg.skip_setup = true;
	cfg.setup.deck_seed = Some(cfg.seed);
	let seeds = collection::saved_seeds();
	cfg.setup.starter_seeds = Some(seeds);
	cfg.prebuilt = Some(lineup::local(&cfg.rules, seeds, cfg.seed)?);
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
	shell.review = false;
	shell.patterns.open = false;
	match &link.route {
		Route::Home | Route::Puzzles => shell.page = ShellPage::Puzzles,
		Route::HeadToHead => {
			shell.page = ShellPage::HeadToHead;
			if let Some(v) = link.query.get("opponent") {
				match v.as_str() {
					"local" => shell.opponent = OpponentKind::Local,
					"bot" => shell.opponent = OpponentKind::Bot,
					"online" | "challenge" => {
						shell.opponent =
							if v == "online" { OpponentKind::Ranked } else { OpponentKind::Online };
						shell.reward = RewardKind::Casual;
					}
					_ => {}
				}
			}
			if let Some(v) = link.query.get("bot") {
				if let Ok(actor) = Actor::parse(v).or_else(|e| {
					crate::rivals::ROSTER
						.iter()
						.find(|r| r.name.replace(' ', "-").eq_ignore_ascii_case(v))
						.map(|r| r.actor)
						.ok_or(e)
				}) {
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
			if shell.opponent == OpponentKind::Ranked && shell.clock == ClockKind::Unclocked {
				shell.clock = ClockKind::FiveMin;
			}
		}
		Route::Tiles | Route::Market => {
			shell.page = ShellPage::Tiles;
			shell.collection = default();
			if link.route == Route::Market {
				shell.collection.apply(collection::Action::Tab(collection::Tab::Market));
			}
		}
		Route::Settings => shell.page = ShellPage::Settings,
		Route::Game { .. } => {}
	}
}

fn apply_deep_links(
	#[cfg(target_arch = "wasm32")] host: Res<HostRes>,
	mut shell: ResMut<ShellState>,
	mut links: MessageReader<IncomingUrl>,
	base: Res<LobbyConfig>,
	mut start: MessageWriter<StartMatch>,
) {
	for IncomingUrl { uri } in links.read() {
		let link = DeepLink::parse(uri);
		if crate::remote::ranked::searching() {
			crate::remote::ranked::cancel();
			continue;
		}
		#[cfg(target_arch = "wasm32")]
		if link.route == Route::HeadToHead && link.query.is_empty() {
			if let Some(blitz) = crate::remote::ranked::resume_search(&host.0) {
				shell.ranked_lobby(blitz);
				continue;
			}
		}
		if matches!(link.route, Route::Game { .. }) {
			shell.dismiss_lesson();
			continue;
		}
		apply_link_to_shell(&mut shell, &link);
		if link.query.contains_key("play")
			|| link
				.query
				.keys()
				.any(|k| matches!(k.as_str(), "claim" | "recover" | "recovery" | "token"))
			|| uri.contains("/claim")
			|| uri.contains("/recover")
		{
			shell.dismiss_lesson();
		} else {
			shell.enter_lesson(&link.route);
		}
		if matches!(link.route, Route::Puzzles) {
			if let Some(name) = link.query.get("play") {
				match start_puzzle_named(&base.0, name) {
					Ok(cfg) => {
						shell.puzzles.direct(&cfg);
						start.write(StartMatch { cfg });
					}
					Err(_) => shell.notice = "That puzzle is unavailable.".into(),
				}
			}
		}
	}
}

fn start_puzzle_named(base: &GameConfig, name: &str) -> Result<GameConfig, String> {
	let mut cfg = base.clone();
	cfg.apply_puzzle(name)?;
	Ok(cfg)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]

	use super::*;
	use crate::game::{EndReason, GameStatus, Player};

	#[test]
	fn tutorials_resume_with_a_clean_board_and_leave_the_lobby_intact() {
		use crate::tutorial::Course::Basics;
		let mut shell = ShellState { page: ShellPage::Tiles, ..default() };
		shell.lesson_action(Learn::Help);
		shell.lesson_action(Learn::Start(Basics));
		shell.lesson_action(Learn::Site(0));
		shell.lesson_action(Learn::Site(1));
		shell.lesson_action(Learn::Next);
		shell.lesson_action(Learn::Hint);
		assert!(shell.practice.as_ref().unwrap().hint);
		shell.lesson_action(Learn::Exit);
		assert!(shell.practice.is_none());
		assert_eq!(shell.page, ShellPage::Tiles);
		shell.lesson_action(Learn::Help);
		shell.lesson_action(Learn::Replay(Basics));
		assert_eq!(shell.practice.as_ref().unwrap().step, 0);
		shell.lesson_action(Learn::Back);
		assert_eq!(shell.learn.screen, Screen::Help);
		shell.lesson_action(Learn::Start(Basics));
		let resumed = shell.practice.as_ref().unwrap();
		assert_eq!(resumed.step, 1);
		assert!(!resumed.hint && !resumed.solved && resumed.selected.is_none());
	}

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
		let seeds = cfg.setup.starter_seeds.unwrap();
		assert_eq!(seeds, collection::saved_seeds());
		let (again, _) = start_cfg(&shell, &GameConfig::default()).unwrap();
		assert_eq!(seeds[0], again.setup.starter_seeds.unwrap()[0]);
		assert_eq!(seeds, again.setup.starter_seeds.unwrap());
	}

	#[test]
	fn lock_in_uses_the_starter_shown_in_tiles() {
		let s = ShellState::default();
		let cfg = start_cfg(&s, &GameConfig::default()).unwrap().0;
		let seed = collection::saved_seeds()[0];
		let [expected, _] = crate::deck::starter_decks(&cfg.rules, [seed, seed]);
		let [hand, guest] = crate::deck::collections_for_setup(
			&cfg.rules,
			cfg.setup.starter_seeds,
			cfg.seed,
			&mut 1,
		);
		assert_eq!(hand, expected);
		assert_eq!(hand.len(), 27);
		let ready = cfg.prebuilt.as_ref().unwrap();
		assert_eq!(ready.bench(crate::game::Player::One).len(), 11);
		assert_eq!(ready.bench(crate::game::Player::Two).len(), 11);
		assert!(cfg.skip_setup);
		assert!(hand.iter().all(|a| guest.iter().all(|b| a.id != b.id)));
	}
	#[test]
	fn menu_routes_keep_the_starter_selected() {
		let mut shell = ShellState::default();
		for (link, page) in [
			("/", ShellPage::Puzzles),
			("#/tiles", ShellPage::Tiles),
			("apakan://market", ShellPage::Tiles),
			("#/h2h?opponent=challenge", ShellPage::HeadToHead),
		] {
			apply_link_to_shell(&mut shell, &DeepLink::parse(link));
			assert_eq!(shell.page, page);
			assert!(!shell.review);
		}
		assert_eq!(shell.opponent, OpponentKind::Online);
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
	fn puzzle_launch_never_replaces_the_regular_deal() {
		let puzzle = start_puzzle_named(&GameConfig::default(), "crown").unwrap();
		let base = LobbyConfig::new(&puzzle);
		let (cfg, _) = start_cfg(&ShellState::default(), &base.0).unwrap();
		assert!(cfg.skip_setup && !cfg.rules.solo);
		assert_eq!(cfg.prebuilt.unwrap().bench(Player::One).len(), 11);
		assert!(cfg.puzzle.is_none());
	}

	#[test]
	fn horizontal_flicks_lock_direction_and_cancel_cleanly() {
		use TouchPhase::{Canceled, Ended, Moved, Started};
		let origin = Vec2::new(120., 180.);
		let touch = |phase, x, y| TouchInput {
			phase,
			position: origin + Vec2::new(x, y),
			id: 1,
			window: Entity::PLACEHOLDER,
			force: None,
		};
		let mut swipe = Swipe::default();
		let mut offset = 48.;
		for x in [-80., 80.] {
			swipe.update(&touch(Started, 0., 0.), &mut offset);
			swipe.update(&touch(Moved, x / 2., 15.), &mut offset);
			assert_eq!(
				swipe.update(&touch(Ended, x, 24.), &mut offset),
				Some(Gesture::Page { origin, forward: x < 0. })
			);
		}
		for end in [touch(Canceled, -100., 18.), touch(Ended, -20., 5.), touch(Ended, 0., 0.)] {
			swipe.update(&touch(Started, 0., 0.), &mut offset);
			swipe.update(&touch(Moved, -20., 4.), &mut offset);
			assert_eq!(swipe.update(&end, &mut offset), None);
		}
		swipe.update(&touch(Started, 0., 0.), &mut offset);
		swipe.update(&TouchInput { id: 2, ..touch(Started, 40., 0.) }, &mut offset);
		assert_eq!(swipe.update(&touch(Ended, 110., 8.), &mut offset), None);
		assert_eq!(offset, 48.);
		swipe.update(&touch(Started, 0., 0.), &mut offset);
		swipe.update(&touch(Moved, -2., -12.), &mut offset);
		assert_eq!(swipe.update(&touch(Ended, -90., -30.), &mut offset), None);
		assert_eq!(offset, 78.);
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
		assert_eq!(
			swipe.update(&touch(Ended, 137.0), &mut offset),
			Some(Gesture::Tap(Vec2::new(50.0, 140.0)))
		);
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
