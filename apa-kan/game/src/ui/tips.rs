//! Contextual control help. Run before click handling. Clocks, bots, networking,
//! effects and the renderer continue updating while a card owns input.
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
}

impl Default for Tips {
	fn default() -> Self {
		#[cfg(target_arch = "wasm32")]
		let touch = web_sys::window().is_some_and(|w| w.navigator().max_touch_points() > 0);
		#[cfg(not(target_arch = "wasm32"))]
		let touch = cfg!(any(target_os = "android", target_os = "ios"));
		Self { learned: Learned::read(preferences::read(KEY).as_deref()), touch }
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
	pub topic: Option<Topic>,
	pub input: Input,
	pub undo_used: bool,
	guard: Guard,
	offered: bool,
	settled: f32,
	checked_zoom: Option<f32>,
	pages: [usize; 2],
	manual: bool,
	focus: usize,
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
		self.focus = 0;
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
		let controls = Control::order(self.manual);
		if keys.just_pressed(KeyCode::Escape) {
			Some(Control::GotIt)
		} else if keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) {
			Some(controls[self.focus])
		} else if keys.any_just_pressed([KeyCode::Tab, KeyCode::ArrowDown, KeyCode::ArrowUp]) {
			let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
				|| keys.just_pressed(KeyCode::ArrowUp);
			self.focus = (self.focus + if back { controls.len() - 1 } else { 1 }) % controls.len();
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
		let mut order = vec![Zoom, Pan, Inspect];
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
	focus: usize,
	manual: bool,
	touch: bool,
	hidden: bool,
	solo: bool,
	phone: bool,
	narrow: bool,
	short: bool,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Control {
	GotIt,
	Try,
	Next,
	Hide,
	Reset,
}

impl Control {
	fn order(manual: bool) -> &'static [Self] {
		use Control::*;
		if manual {
			&[GotIt, Try, Next, Hide, Reset]
		} else {
			&[GotIt, Try, Hide]
		}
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
) {
	let game = &play.game;
	let solo = game.rules().solo;
	let l = desk::Layout::new(layout.width, layout.height);
	let overflow = l.phone
		&& [Player::One, Player::Two]
			.into_iter()
			.any(|p| (!solo || p == Player::One) && game.bench(p).len() > desk::RACK_SIZE);
	let queued = play.remote.as_ref().is_some_and(|r| r.session.queued().is_some());
	let available = !desk.covered() && help_available(&play, queued);
	let idle = desk.idle()
		&& play.selection == Selection::None
		&& play.light.is_none()
		&& play.notice.is_none()
		&& play.warning.is_empty();
	if desk.enlarged.is_some() {
		tips.used(Topic::Inspect);
	}
	if play.rack_page != desk.controls.pages {
		desk.controls.pages = play.rack_page;
		tips.used(Topic::Swipe);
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
		tips.used(Topic::Undo);
	}
	v.input = v.guard.frame(contacts, touches.any_just_canceled(), held);
	let manual =
		std::mem::take(&mut v.help) || keys.any_just_pressed([KeyCode::F1, KeyCode::Slash]);
	let ready = !cam.fit_pending && !cam.intro_active() && !layout.is_changed();
	if available && manual && !ready {
		// A request during the intro waits for the board to settle.
		v.help = true;
	}
	if v.topic.is_some() {
		let action = if available {
			v.action(&keys, &clicks, &touches, !layout.is_changed())
		} else {
			// A new Hold, queued reply or result always wins over manual Help.
			Some(Control::GotIt)
		};
		if let Some(action) = action {
			if action == Control::Next {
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
		}
		v.input = Input::Blocked;
	} else if available && manual && ready {
		v.open(Topic::Zoom, true);
		v.input = Input::Blocked;
		v.guard.consume();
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
				safe: !matches!(game.board().name(), "Sprout" | "Stepping Stones"),
				cropped: camera::cropped(&cam, &play, &layout),
				large: game.board().node_count() > 7,
				overflow,
				unfamiliar: game.tiles().any(|(_, t)| t.owner == Player::Two)
					|| game.bench(Player::One).iter().any(|t| t.n_rings > 1),
			};
			if let Some(topic) = tips.learned.offer(&board) {
				v.open(topic, false);
				v.input = Input::Blocked;
			}
		}
	} else {
		v.settled = 0.;
	}
	// A rotated layout may no longer expose a paged rack or focus buttons.
	if (v.topic == Some(Topic::Swipe) && !overflow) || (v.topic == Some(Topic::Focus) && !l.phone) {
		v.open(Topic::Zoom, true);
	}
	let next = v.topic.map(|topic| Card {
		menu: false,
		topic,
		focus: v.focus,
		manual: v.manual,
		touch: tips.touch,
		hidden: tips.learned.hidden,
		solo,
		phone: l.phone,
		narrow: layout.width < 765.,
		short: layout.height < 440.,
	});
	render(&mut commands, &font, &cards, next);
}

fn render(
	commands: &mut Commands,
	font: &UiFont,
	cards: &Query<(Entity, &Card)>,
	next: Option<Card>,
) {
	for (entity, card) in cards.iter() {
		if Some(*card) == next {
			return;
		}
		commands.entity(entity).despawn();
	}
	if let Some(card) = next {
		card::draw(commands, font, card);
	}
}

/// Featured has its own horizontal pager and no board camera. Its Help
/// button shares the swipe diagram, never an unsolicited onboarding card.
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
		if let Some(action) =
			v.action(&keys, &clicks, &touches, true).filter(|&a| a != Control::Next)
		{
			if action == Control::Hide {
				tips.learned.hidden = !tips.learned.hidden;
				tips.save();
			} else {
				tips.used(Topic::Swipe);
			}
			v.topic = None;
			v.guard.consume();
		}
		v.input = Input::Blocked;
	} else if requested {
		v.open(Topic::Swipe, false);
		v.input = Input::Blocked;
		v.guard.consume();
	}
	let next = v.topic.map(|topic| Card {
		menu: true,
		topic,
		focus: v.focus,
		manual: false,
		touch: tips.touch,
		hidden: tips.learned.hidden,
		solo: true,
		phone: false,
		narrow: false,
		short: windows.iter().any(|w| w.height() < 440.),
	});
	menu.blocked = shell.can_browse_puzzles() && v.blocked();
	render(&mut commands, &font, &cards, next);
}

#[cfg(test)]
mod tests {
	use super::*;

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
