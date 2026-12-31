//! Search is independent of playlist position. A result launches a standalone board.
use super::*;
use crate::shell::ShellRoot;

#[cfg(target_arch = "wasm32")]
#[derive(Component)]
struct SearchBox;

pub(super) fn register(_app: &mut App) {
	#[cfg(target_arch = "wasm32")]
	_app.add_systems(PostUpdate, position.after(bevy::ui::UiSystems::Layout));
}

pub(super) fn header(c: &mut Commands, f: &UiFont, _state: &PuzzleMenu, width: f32) -> Entity {
	let row = c
		.spawn(Node {
			align_items: AlignItems::Center,
			justify_content: JustifyContent::SpaceBetween,
			..default()
		})
		.id();
	let title = heading(
		c,
		f,
		"Puzzles",
		if width >= 720. {
			58.
		} else if width < 320. {
			34.
		} else {
			40.
		},
	);
	let field = c
		.spawn(Node {
			width: px((width * 0.52).min(320.)),
			height: px(44),
			align_items: AlignItems::Center,
			padding: UiRect::horizontal(px(12)),
			border: UiRect::all(px(1)),
			border_radius: BorderRadius::all(px(22)),
			overflow: Overflow::clip(),
			..default()
		})
		.id();
	#[cfg(target_arch = "wasm32")]
	c.entity(field).insert(SearchBox);
	#[cfg(not(target_arch = "wasm32"))]
	{
		c.entity(field).insert((
			Button,
			ShellBtn::Puzzle(PuzzleAction::Search),
			BorderColor::all(if _state.editing { TEAL } else { RULE }),
			BackgroundColor(PAPER),
		));
		let value = if _state.query.is_empty() && !_state.editing {
			"Search puzzles".to_owned()
		} else {
			format!("{}{}", _state.query, if _state.editing { "|" } else { "" })
		};
		let text = c
			.spawn((Text::new(value), ui_text_font(f, 15.), TextColor(INK), TextLayout::no_wrap()))
			.id();
		c.entity(field).add_child(text);
	}
	c.entity(row).add_children(&[title, field]);
	row
}

pub(super) fn results(
	c: &mut Commands,
	f: &UiFont,
	atlas: &Handle<Image>,
	query: &str,
	width: f32,
) -> Entity {
	let width = width.min(748.);
	let list = c
		.spawn(Node { align_self: AlignSelf::Center, max_width: px(width), ..column(4.) })
		.id();
	let hits = crate::puzzle_catalog::search(query);
	let row = c
		.spawn((
			Node {
				justify_content: JustifyContent::SpaceBetween,
				align_items: AlignItems::Center,
				border: UiRect::bottom(px(1)),
				..default()
			},
			BorderColor::all(RULE),
		))
		.id();
	let label =
		caption(c, f, &format!("{} result{}", hits.len(), if hits.len() == 1 { "" } else { "s" }));
	let clear = button(c, f, "Clear", ShellBtn::Puzzle(PuzzleAction::ClearSearch), Style::Link);
	c.entity(row).add_children(&[label, clear]);
	c.entity(list).add_child(row);
	if hits.is_empty() {
		let message = copy(c, f, "No puzzles found. Try part of a name.", MUTED);
		c.entity(list).add_child(message);
	}
	for puzzle in hits {
		let item = entry(c, f, atlas, Choice::featured(puzzle.key), puzzle.hint, width, true);
		c.entity(list).add_child(item);
	}
	list
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(module = "/web/puzzle-search.js")]
extern "C" {
	fn positionSearch(x: f32, y: f32, width: f32, header: f32, query: &str);
	fn hideSearch();
	fn takeSearch() -> Option<String>;
}

#[cfg(target_arch = "wasm32")]
fn position(
	field: Query<(&ComputedNode, &bevy::ui::UiGlobalTransform), With<SearchBox>>,
	windows: Query<&Window>,
	shell: Res<ShellState>,
	mut shown: Local<bool>,
) {
	if let (Ok((node, xf)), Ok(window)) = (field.single(), windows.single()) {
		let scale = node.inverse_scale_factor();
		let origin = (xf.translation - node.size() * 0.5) * scale;
		let header = if window.width() < MOBILE_WIDTH { MOBILE_HEADER } else { HEADER };
		positionSearch(origin.x, origin.y, node.size().x * scale, header, &shell.puzzles.query);
		*shown = true;
	} else if *shown {
		hideSearch();
		*shown = false;
	}
}

#[cfg(target_arch = "wasm32")]
pub(in crate::shell) fn input(
	mut shell: ResMut<ShellState>,
	mut roots: Query<&mut ScrollPosition, With<ShellRoot>>,
) {
	if let Some(value) = takeSearch() {
		set_query(&mut shell, value, &mut roots);
	}
}

fn set_query(
	shell: &mut ShellState,
	value: String,
	roots: &mut Query<&mut ScrollPosition, With<ShellRoot>>,
) {
	if shell.puzzles.query != value {
		shell.puzzles.query = value;
		shell.puzzles.focus = None;
		for mut scroll in roots.iter_mut() {
			scroll.y = 0.;
		}
	}
}

#[cfg(not(target_arch = "wasm32"))]
pub(in crate::shell) fn input(
	mut shell: ResMut<ShellState>,
	mut roots: Query<&mut ScrollPosition, With<ShellRoot>>,
	mut windows: Query<&mut Window>,
	mut keys: MessageReader<bevy::input::keyboard::KeyboardInput>,
	mut ime: MessageReader<bevy::window::Ime>,
) {
	let editing = shell.can_browse_puzzles() && shell.puzzles.editing;
	for mut window in &mut windows {
		if window.ime_enabled != editing {
			window.ime_enabled = editing;
		}
	}
	if !editing {
		keys.clear();
		ime.clear();
		return;
	}
	let mut value = shell.puzzles.query.clone();
	for event in keys.read().filter(|e| e.state.is_pressed()) {
		match event.key_code {
			KeyCode::Escape => {
				value.clear();
				shell.puzzles.editing = false;
			}
			KeyCode::Enter | KeyCode::Tab => shell.puzzles.editing = false,
			KeyCode::Backspace => {
				value.pop();
			}
			_ => {
				if let Some(text) = &event.text {
					value.extend(text.chars().filter(|ch| !ch.is_control()));
				}
			}
		}
	}
	for event in ime.read() {
		if let bevy::window::Ime::Commit { value: text, .. } = event {
			value.push_str(text);
		}
	}
	set_query(&mut shell, value.chars().take(64).collect(), &mut roots);
}
