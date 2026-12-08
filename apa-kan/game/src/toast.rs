//! Screen-space match toasts (win / fail / info). Independent of board pan.

use bevy::prelude::*;

use crate::shell::AppScreen;
use crate::ui::{ui_title_font, UiFont};

const WIN: Color = Color::srgb(0.93, 0.78, 0.22);
const FAIL: Color = Color::srgb(0.85, 0.42, 0.32);
const INFO: Color = Color::srgb(0.78, 0.82, 0.72);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
	Win,
	Fail,
	Info,
}

#[derive(Clone, Debug)]
struct Toast {
	text: String,
	kind: ToastKind,
	ttl: f32,
}

#[derive(Resource, Default)]
pub struct Toasts {
	queue: Vec<Toast>,
}

impl Toasts {
	pub fn push(&mut self, text: impl Into<String>, kind: ToastKind) {
		self.queue.push(Toast { text: text.into(), kind, ttl: 4.5 });
	}
}

#[derive(Component)]
struct ToastHud;

pub fn plugin(app: &mut App) {
	app.init_resource::<Toasts>()
		.add_systems(OnEnter(AppScreen::Match), spawn_hud)
		.add_systems(OnExit(AppScreen::Match), despawn_hud)
		.add_systems(Update, (tick, draw).chain().run_if(in_state(AppScreen::Match)));
}

fn spawn_hud(mut commands: Commands, font: Res<UiFont>) {
	commands.spawn((
		ToastHud,
		Text::new(""),
		ui_title_font(&font, 28.0),
		TextColor(WIN),
		TextLayout::no_wrap(),
		Node {
			position_type: PositionType::Absolute,
			top: Val::Px(96.0),
			left: Val::Px(24.0),
			right: Val::Px(24.0),
			height: Val::Px(40.0),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		},
	));
}

fn despawn_hud(mut commands: Commands, q: Query<Entity, With<ToastHud>>) {
	for e in &q {
		commands.entity(e).despawn();
	}
}

fn tick(time: Res<Time>, mut toasts: ResMut<Toasts>) {
	let dt = time.delta_secs();
	for t in &mut toasts.queue {
		t.ttl -= dt;
	}
	toasts.queue.retain(|t| t.ttl > 0.0);
}

fn draw(toasts: Res<Toasts>, mut q: Query<(&mut Text, &mut TextColor), With<ToastHud>>) {
	let Ok((mut text, mut color)) = q.single_mut() else {
		return;
	};
	if let Some(t) = toasts.queue.last() {
		text.0 = t.text.clone();
		*color = TextColor(match t.kind {
			ToastKind::Win => WIN,
			ToastKind::Fail => FAIL,
			ToastKind::Info => INFO,
		});
	} else {
		text.0.clear();
	}
}
