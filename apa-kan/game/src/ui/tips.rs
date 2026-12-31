//! Inline control tips. Only input aimed at a tip is consumed. The camera,
//! board and toolbar stay live, including during keyboard Help.
use super::*;
use crate::control_tips::{Board, Guard, Input, Learned, Topic};
use bevy::input::mouse::MouseWheel;
use bevy::ui::{ComputedNode, UiGlobalTransform};
mod card;

const KEY: &str = "ododo.controls.v1";

#[derive(Resource)]
pub(crate) struct Tips {
	learned: Learned,
	pub touch: bool,
	rim: Handle<Image>,
}

impl FromWorld for Tips {
	fn from_world(world: &mut World) -> Self {
		#[cfg(target_arch = "wasm32")]
		let touch = web_sys::window().is_some_and(|w| w.navigator().max_touch_points() > 0);
		#[cfg(not(target_arch = "wasm32"))]
		let touch = cfg!(any(target_os = "android", target_os = "ios"));
		Self {
			rim: card::rim(&mut world.resource_mut::<Assets<Image>>()),
			learned: Learned::read(preferences::read(KEY).as_deref()),
			touch,
		}
	}
}

impl Tips {
	fn save(&self) {
		if let Ok(json) = serde_json::to_string(&self.learned) {
			preferences::write(KEY, &json);
		}
	}

	pub fn used(&mut self, topic: Topic) {
		if self.learned.seen.insert(topic) {
			self.save();
		}
	}
}

// Track actual devices across the shell → match boundary on hybrids.
pub(super) fn device(
	mut tips: ResMut<Tips>,
	touches: Res<Touches>,
	mouse: Res<ButtonInput<MouseButton>>,
	mut wheel: MessageReader<MouseWheel>,
) {
	if touches.any_just_pressed() || touches.iter().next().is_some() {
		tips.touch = true;
	} else if !wheel.is_empty() || mouse.get_just_pressed().next().is_some() {
		tips.touch = false;
	}
	wheel.clear();
}

#[derive(Default)]
pub(super) struct Visit {
	pub help: bool,
	pub in_header: bool,
	pub topic: Option<Topic>,
	pub input: Input,
	pub undo_used: bool,
	pub performed: Option<Topic>,
	guard: Guard,
	offered: bool,
	settled: f32,
	checked_zoom: Option<f32>,
	pages: [usize; 2],
	manual: bool,
	focus: Control,
}

/// Bevy prefers the mouse cursor when a hybrid device reports both.
/// Hit-test the actual finger on release, including a tap that began
/// and ended during one update. The caller guards pinches and cancels.
pub(super) fn clicked<T: Component + Copy>(
	clicks: &Query<(&T, Ref<Interaction>, &ComputedNode, &UiGlobalTransform)>,
	touches: &Touches,
) -> Option<T> {
	if let Some(t) = touches.iter_just_released().next() {
		let start = t.start_position();
		if start.distance(t.position()) > 8. {
			return None;
		}
		clicks.iter().find_map(|(c, _, node, xf)| {
			let scale = node.inverse_scale_factor();
			(node.contains_point(*xf, start / scale)
				&& node.contains_point(*xf, t.position() / scale))
			.then_some(*c)
		})
	} else if touches.iter().next().is_none() {
		clicks
			.iter()
			.find_map(|(c, i, ..)| (i.is_changed() && *i == Interaction::Pressed).then_some(*c))
	} else {
		None
	}
}

impl Visit {
	pub fn blocked(&self) -> bool {
		self.input != Input::Open
	}

	fn open(&mut self, topic: Topic, manual: bool) {
		self.topic = Some(topic);
		self.focus = Control::Close;
		self.manual = manual;
		self.offered = true;
	}

	fn action(
		&mut self,
		keys: &ButtonInput<KeyCode>,
		clicks: &Query<(&Control, Ref<Interaction>, &ComputedNode, &UiGlobalTransform)>,
		touches: &Touches,
		pointer: bool,
	) -> Option<Control> {
		if keys.just_pressed(KeyCode::Escape) {
			Some(if self.focus.expanded() { Control::Options } else { Control::Close })
		} else if !self.manual {
			if self.input == Input::Open && pointer {
				clicked(clicks, touches)
			} else {
				None
			}
		} else if keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) {
			Some(self.focus)
		} else if keys.any_just_pressed([KeyCode::Tab, KeyCode::ArrowDown, KeyCode::ArrowUp]) {
			let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
				|| keys.just_pressed(KeyCode::ArrowUp);
			self.focus = self.focus.step(back, keys.just_pressed(KeyCode::Tab));
			None
		} else if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowRight]) {
			Some(Control::Next)
		} else if self.input == Input::Open && pointer {
			clicked(clicks, touches)
		} else {
			None
		}
	}

	fn navigate(&mut self, solo: bool, phone: bool, overflow: bool, back: bool) {
		use Topic::*;
		let mut order = vec![Zoom, Pan];
		if solo {
			order.push(Fit);
		}
		order.push(Inspect);
		if overflow {
			order.push(Swipe);
		}
		if solo {
			order.push(Undo);
		} else if phone {
			order.push(Focus);
		}
		let index = order.iter().position(|&t| Some(t) == self.topic).unwrap_or(0);
		let delta = if back { order.len() - 1 } else { 1 };
		self.open(order[(index + delta) % order.len()], true);
	}
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Card {
	menu: bool,
	topic: Topic,
	focus: Control,
	manual: bool,
	touch: bool,
	hidden: bool,
	solo: bool,
	placement: card::Placement,
}

#[derive(Component, Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum Control {
	#[default]
	Close,
	Options,
	Next,
	Hide,
	Reset,
}

impl Control {
	const ITEMS: [Self; 3] = [Self::Next, Self::Hide, Self::Reset];

	// The menu is open exactly while an item has focus. This also keeps
	// hidden actions out of the keyboard cycle.
	fn expanded(self) -> bool {
		Self::ITEMS.contains(&self)
	}

	fn step(self, back: bool, tab: bool) -> Self {
		use Control::*;
		match (self, back) {
			(Close, _) if tab => Options,
			(Options, _) if tab => Close,
			(Close | Options | Next, true) => Reset,
			(Close | Options | Reset, false) | (Hide, true) => Next,
			(Next, false) | (Reset, true) => Hide,
			(Hide, false) => Reset,
		}
	}
}

// A long press over a tip must never reach the tile underneath it. Guard from
// the press, even when a hybrid device reports a different mouse position.
fn pressing_tip(
	clicks: &Query<(&Control, Ref<Interaction>, &ComputedNode, &UiGlobalTransform)>,
	touches: &Touches,
) -> bool {
	touches.iter().chain(touches.iter_just_released()).any(|t| {
		clicks.iter().any(|(_, _, node, xf)| {
			node.contains_point(*xf, t.start_position() / node.inverse_scale_factor())
		})
	})
}

fn anchor(
	topic: Topic,
	desk: &Desk,
	play: &PlayState,
	layout: &UiLayout,
	cam: &camera::BoardCamera,
	toolbar: &Query<(&PuzzleBtn, &ComputedNode, &UiGlobalTransform)>,
) -> Option<Rect> {
	let l = desk::Layout::new(layout.width, layout.height);
	let solo = play.game.rules().solo;
	match topic {
		Topic::Fit | Topic::Undo => {
			let target = if topic == Topic::Fit { PuzzleBtn::Recenter } else { PuzzleBtn::Undo };
			let (_, n, xf) = toolbar.iter().find(|(b, ..)| **b == target)?;
			let scale = n.inverse_scale_factor();
			Some(Rect::from_center_size(xf.translation * scale, n.size() * scale))
		}
		Topic::Inspect => {
			let viewport = l.board_viewport(solo);
			let center = Vec2::new(l.w, l.h) * 0.5;
			desk.pieces(play, l, layout)
				.into_iter()
				// A pointer above the hand would obscure the move instruction.
				// Keep it on a visible board piece, or use the unanchored tip.
				.filter(|p| p.board)
				.filter_map(|p| {
					let pos = cam.to_world(p.pos);
					let r = p.r * cam.view.zoom;
					let screen = center + Vec2::new(pos.x, -pos.y);
					if !viewport.contains(screen) {
						return None;
					}
					let priority = (p.selected, p.tile.owner == Player::Two, p.tile.n_rings > 1);
					Some((priority, Rect::from_center_size(screen, Vec2::splat(2. * r))))
				})
				.max_by_key(|(key, _)| *key)
				.map(|(_, rect)| rect)
		}
		_ => None,
	}
}

pub(super) fn help_available(play: &PlayState, queued: bool) -> bool {
	play.setup.is_none()
		&& !queued
		&& play.game.pattern_hold().is_none()
		&& (play.game.rules().solo || !play.game.status().is_over())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn input(
	mut commands: Commands,
	font: Res<UiFont>,
	mut tips: ResMut<Tips>,
	mut desk: ResMut<Desk>,
	play: Res<PlayState>,
	layout: Res<UiLayout>,
	cam: Res<camera::BoardCamera>,
	keys: Res<ButtonInput<KeyCode>>,
	mouse: Res<ButtonInput<MouseButton>>,
	touches: Res<Touches>,
	mut wheel: MessageReader<MouseWheel>,
	time: Res<Time<Real>>,
	clicks: Query<(&Control, Ref<Interaction>, &ComputedNode, &UiGlobalTransform)>,
	cards: Query<(Entity, &Card)>,
	toolbar: Query<(&PuzzleBtn, &ComputedNode, &UiGlobalTransform)>,
) {
	let game = &play.game;
	let solo = game.rules().solo;
	let l = desk::Layout::new(layout.width, layout.height);
	let overflow = l.phone
		&& [Player::One, Player::Two]
			.into_iter()
			.any(|p| (!solo || p == Player::One) && game.bench(p).len() > desk::RACK_SIZE);
	let queued = play.remote.as_ref().is_some_and(|r| r.session.queued().is_some());
	let available = !desk.covered() && !desk.completion.open() && help_available(&play, queued);
	let idle = !desk.more
		&& desk.idle()
		&& play.selection == Selection::None
		&& play.light.is_none()
		&& play.notice.is_none()
		&& play.warning.is_empty();
	if desk.enlarged.is_some() {
		desk.controls.performed = Some(Topic::Inspect);
	}
	if play.rack_page != desk.controls.pages {
		desk.controls.pages = play.rack_page;
		desk.controls.performed = Some(Topic::Swipe);
	}
	let active = touches.iter().count();
	let contacts = active + touches.iter_just_released().count();
	let held = mouse.get_pressed().next().is_some()
		|| mouse.get_just_released().next().is_some()
		|| keys.get_pressed().next().is_some();
	let moving = held
		|| contacts > 0
		|| !wheel.is_empty()
		|| cam.dragging
		|| keys.get_just_pressed().next().is_some();
	wheel.clear();
	let v = &mut desk.controls;
	if std::mem::take(&mut v.undo_used) {
		v.performed = Some(Topic::Undo);
	}
	v.input = v.guard.frame(contacts, touches.any_just_canceled(), held);
	let manual =
		std::mem::take(&mut v.help) || keys.any_just_pressed([KeyCode::F1, KeyCode::Slash]);
	let ready = !cam.fit_pending && !cam.intro_active() && !layout.is_changed();
	if let Some(performed) = v.performed.take() {
		tips.used(performed);
		if v.topic == Some(performed) {
			v.topic = None;
		}
	}
	if !available || (solo && game.status().is_over() && !v.manual) {
		v.topic = None;
	}
	if available && manual {
		if ready {
			v.open(Topic::Zoom, true);
		} else {
			v.help = true;
		}
	} else if v.topic.is_some() {
		let action = v.action(&keys, &clicks, &touches, !layout.is_changed());
		if let Some(action) = action {
			if action == Control::Options {
				v.focus = if v.focus.expanded() { Control::Options } else { Control::Next };
			} else if action == Control::Next {
				v.navigate(solo, l.phone, overflow, keys.just_pressed(KeyCode::ArrowLeft));
			} else if let Some(topic) = v.topic.take() {
				match action {
					Control::Reset => tips.learned = Learned::default(),
					Control::Hide => tips.learned.hidden = !tips.learned.hidden,
					_ => {
						tips.learned.seen.insert(topic);
					}
				}
				tips.save();
			}
			v.guard.consume();
			v.input = Input::Blocked;
		} else if v.input == Input::Open
			&& (pressing_tip(&clicks, &touches)
				|| (v.manual
					&& keys.any_just_pressed([KeyCode::Tab, KeyCode::ArrowDown, KeyCode::ArrowUp])))
		{
			v.input = Input::Blocked;
		} else if v.focus.expanded()
			&& (mouse.get_just_pressed().next().is_some() || touches.any_just_pressed())
		{
			// An outside press folds the menu without swallowing the move.
			v.focus = Control::Close;
		}
	} else if !v.offered
		&& available
		&& solo
		&& ready
		&& idle
		&& !moving
		&& !v.blocked()
		&& !game.status().is_over()
		&& !tips.learned.hidden
	{
		v.settled += time.delta_secs().min(0.1);
		if v.settled >= 0.35 && v.checked_zoom != Some(cam.view.zoom) {
			v.checked_zoom = Some(cam.view.zoom);
			let board = Board {
				solo,
				timed: game.clock().is_some(),
				hold: game.pattern_hold().is_some() || queued,
				safe: !matches!(
					game.board().name(),
					"Sprout" | "Stepping Stones" | "The First Petal" | "Two Roads"
				),
				cropped: camera::cropped(&cam, &play, &layout),
				large: game.board().node_count() > 7,
				overflow,
				unfamiliar: game.tiles().any(|(_, t)| t.owner == Player::Two)
					|| game.bench(Player::One).iter().any(|t| t.n_rings > 1),
			};
			if let Some(topic) = tips.learned.offer(&board) {
				v.open(topic, false);
			}
		}
	} else {
		v.settled = 0.;
	}
	// A rotated layout may no longer expose a paged rack or focus buttons.
	if (v.topic == Some(Topic::Swipe) && !overflow) || (v.topic == Some(Topic::Focus) && !l.phone) {
		v.open(Topic::Zoom, true);
	}
	let v = &desk.controls;
	let next = v.topic.map(|topic| {
		Card {
			menu: false,
			topic,
			focus: v.focus,
			manual: v.manual,
			touch: tips.touch,
			hidden: tips.learned.hidden,
			solo,
			placement: default(),
		}
		.position(l, anchor(topic, &desk, &play, &layout, &cam, &toolbar))
	});
	desk.controls.in_header = next.is_some_and(|card| card.in_header(l));
	render(&mut commands, &font, &cards, next, &tips.rim);
}

fn render(
	commands: &mut Commands,
	font: &UiFont,
	cards: &Query<(Entity, &Card)>,
	next: Option<Card>,
	rim: &Handle<Image>,
) {
	for (entity, card) in cards.iter() {
		if Some(*card) == next {
			return;
		}
		commands.entity(entity).despawn();
	}
	if let Some(card) = next {
		card::draw(commands, font, card, rim);
	}
}

/// Featured has its own pager. Its swipe tooltip is only shown on request.
#[derive(Resource, Default)]
pub(crate) struct Carousel {
	pub request: bool,
	pub browsed: bool,
	pub blocked: bool,
	visit: Visit,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn carousel(
	mut commands: Commands,
	font: Res<UiFont>,
	mut tips: ResMut<Tips>,
	mut menu: ResMut<Carousel>,
	shell: Res<shell::ShellState>,
	windows: Query<&Window>,
	keys: Res<ButtonInput<KeyCode>>,
	mouse: Res<ButtonInput<MouseButton>>,
	touches: Res<Touches>,
	clicks: Query<(&Control, Ref<Interaction>, &ComputedNode, &UiGlobalTransform)>,
	cards: Query<(Entity, &Card)>,
) {
	if std::mem::take(&mut menu.browsed) {
		menu.visit.topic = None;
		tips.used(Topic::Swipe);
	}
	let requested = std::mem::take(&mut menu.request);
	let v = &mut menu.visit;
	let held = mouse.get_pressed().next().is_some()
		|| mouse.get_just_released().next().is_some()
		|| keys.get_pressed().next().is_some();
	v.input = v.guard.frame(
		touches.iter().count() + touches.iter_just_released().count(),
		touches.any_just_canceled(),
		held,
	);
	if !shell.can_browse_puzzles() {
		v.topic = None;
	} else if v.topic.is_some() {
		if v.action(&keys, &clicks, &touches, true).is_some() {
			tips.used(Topic::Swipe);
			v.topic = None;
			v.guard.consume();
			v.input = Input::Blocked;
		} else if pressing_tip(&clicks, &touches) {
			v.input = Input::Blocked;
		}
	} else if requested {
		v.open(Topic::Swipe, false);
	}
	let Some(window) = windows.iter().next() else { return };
	let l = desk::Layout::new(window.width(), window.height());
	let next = v.topic.map(|topic| {
		Card {
			menu: true,
			topic,
			focus: v.focus,
			manual: false,
			touch: tips.touch,
			hidden: tips.learned.hidden,
			solo: true,
			placement: default(),
		}
		.position(l, None)
	});
	menu.blocked = shell.can_browse_puzzles() && v.blocked();
	render(&mut commands, &font, &cards, next, &tips.rim);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn tip_options_keep_hidden_items_out_of_the_tab_order() {
		use Control::*;
		assert_eq!(Close.step(false, true), Options);
		assert_eq!(Options.step(false, true), Close);
		assert!(!Options.expanded());
		assert_eq!(Options.step(false, false), Next);
		assert_eq!(Next.step(true, false), Reset);
		assert_eq!(Reset.step(true, true), Hide);
		let mut visit = Visit { focus: Hide, ..default() };
		visit.navigate(true, true, false, false);
		assert!(!visit.focus.expanded());
	}

	#[test]
	fn replay_tracks_only_controls_on_this_surface() {
		let mut visit = Visit::default();
		visit.open(Topic::Zoom, false);
		assert!(visit.offered);
		visit.navigate(true, false, false, true);
		assert_eq!(visit.topic, Some(Topic::Undo));
		visit.navigate(false, true, true, false);
		assert_eq!(visit.topic, Some(Topic::Pan));
		visit.navigate(false, true, true, false);
		visit.navigate(false, true, true, false);
		assert_eq!(visit.topic, Some(Topic::Swipe));
		visit.navigate(false, true, true, false);
		assert_eq!(visit.topic, Some(Topic::Focus));
	}
}
