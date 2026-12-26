//! Puzzles share one ordered catalog across Featured, Playlists and Completed.
use super::{page::*, ShellBtn, UiFont};
use crate::ui::{ui_text_font, ui_title_font};
use bevy::prelude::*;
use std::collections::BTreeMap;

struct Puzzle {
	key: &'static str,
	name: &'static str,
	hint: &'static str,
	goal: &'static str,
}

// The order matches the medallions painted by render::tests::puzzle_atlas.
const PUZZLES: [Puzzle; 5] = [
	Puzzle {
		key: "crown",
		name: "Crown Ascent",
		hint: "Expert · 3 deals",
		goal: "Match all eight leaves by color as you climb the tree.",
	},
	Puzzle {
		key: "delta",
		name: "Lily Delta",
		hint: "Tricky · Par 16",
		goal: "Reach all four lilies around two fixed guardians.",
	},
	Puzzle {
		key: "plume",
		name: "Peacock Court",
		hint: "Hard · Par 18",
		goal: "Fill the five feathers while the red rival moves.",
	},
	Puzzle {
		key: "bridge",
		name: "Moon Bridge",
		hint: "Tricky · Par 12",
		goal: "Connect the lanterns with a path of five tiles. A braid needs both colors.",
	},
	Puzzle {
		key: "loop",
		name: "Firefly Ring",
		hint: "Hard · Par 13",
		goal: "Link six tiles around the firefly. Match beads and avoid matching zags.",
	},
];

#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(super) enum Tab {
	#[default]
	Featured,
	Playlists,
	Completed,
}

#[derive(Clone, Copy)]
pub(super) enum PuzzleAction {
	Show(Tab),
	Spotlight(usize),
}

#[derive(Clone, Default, Hash)]
pub(super) struct PuzzleMenu {
	tab: Tab,
	spotlight: usize,
}

impl PuzzleMenu {
	pub(super) fn apply(&mut self, action: PuzzleAction) {
		match action {
			PuzzleAction::Show(tab) => self.tab = tab,
			PuzzleAction::Spotlight(index) => self.spotlight = index % PUZZLES.len(),
		}
	}
}

fn show(tab: Tab) -> ShellBtn {
	ShellBtn::Puzzle(PuzzleAction::Show(tab))
}

pub(super) fn register(app: &mut App) {
	use bevy::asset::io::embedded::EmbeddedAssetRegistry;
	app.world().resource::<EmbeddedAssetRegistry>().insert_asset(
		Default::default(),
		std::path::Path::new("puzzle-atlas.png"),
		&include_bytes!("../../assets/puzzle-atlas.png")[..],
	);
}

fn cover(commands: &mut Commands, atlas: &Handle<Image>, i: usize, size: f32) -> Entity {
	let origin = Vec2::new((i % 3) as f32, (i / 3) as f32) * 448.;
	commands
		.spawn((
			ImageNode {
				image: atlas.clone(),
				rect: Some(Rect::from_corners(origin, origin + Vec2::splat(448.))),
				..default()
			},
			Node { width: px(size), height: px(size), flex_shrink: 0., ..default() },
		))
		.id()
}

fn medallion(commands: &mut Commands, atlas: &Handle<Image>, i: usize, size: f32) -> Entity {
	let picture = cover(commands, atlas, i, size * 0.91);
	let rim = cover(commands, atlas, PUZZLES.len(), size);
	commands
		.entity(rim)
		.insert(Node {
			width: px(size),
			height: px(size),
			flex_shrink: 0.,
			align_items: AlignItems::Center,
			justify_content: JustifyContent::Center,
			..default()
		})
		.add_child(picture);
	rim
}

pub(super) fn build(
	commands: &mut Commands,
	font: &UiFont,
	state: &PuzzleMenu,
	width: f32,
	assets: &AssetServer,
) -> Entity {
	let atlas = assets.load("embedded://puzzle-atlas.png");
	let root = commands.spawn(column(0.)).id();
	let title = heading(commands, font, "Puzzles", if width >= 720. { 58. } else { 40. });
	let tabs = tabs(
		commands,
		font,
		&[
			("Featured", show(Tab::Featured), state.tab == Tab::Featured),
			("Playlists", show(Tab::Playlists), state.tab == Tab::Playlists),
			("Completed", show(Tab::Completed), state.tab == Tab::Completed),
		],
	);
	commands.entity(root).add_children(&[title, tabs]);
	if state.tab == Tab::Featured {
		let hero = spotlight(commands, font, &atlas, state.spotlight, width);
		let strip = more(commands, font, &atlas, state.spotlight, width);
		commands.entity(root).add_children(&[hero, strip]);
	} else {
		let list = library(commands, font, &atlas, state.tab, width);
		commands.entity(root).add_child(list);
	}
	root
}

fn spotlight(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	i: usize,
	width: f32,
) -> Entity {
	let puzzle = &PUZZLES[i];
	let wide = width >= 720.;
	let row = commands
		.spawn((
			Node {
				flex_direction: if wide { FlexDirection::Row } else { FlexDirection::Column },
				align_items: AlignItems::Center,
				padding: UiRect::vertical(px(if wide { 28. } else { 16. })),
				border: UiRect::bottom(px(1)),
				..column(12.)
			},
			BorderColor::all(RULE),
		))
		.id();
	let size = if wide { (width * 0.35).min(404.) } else { (width * 0.69).min(260.) };
	let frame = commands
		.spawn(Node {
			width: percent(if wide { 50. } else { 100. }),
			justify_content: JustifyContent::Center,
			..default()
		})
		.id();
	let picture = medallion(commands, atlas, i, size);
	commands.entity(frame).add_child(picture);

	let info = commands
		.spawn(Node {
			width: percent(if wide { 46. } else { 100. }),
			margin: if wide { UiRect::left(percent(4)) } else { default() },
			align_items: if wide { AlignItems::Start } else { AlignItems::Center },
			..column(if wide { 14. } else { 8. })
		})
		.id();
	let intro = commands
		.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() })
		.id();
	let diamond = commands
		.spawn((
			Node { width: px(9), height: px(9), ..default() },
			BackgroundColor(Color::srgb_u8(222, 133, 42)),
			UiTransform::from_rotation(Rot2::degrees(45.)),
		))
		.id();
	let label = caption(commands, font, "Puzzle spotlight");
	commands.entity(intro).add_children(&[diamond, label]);
	let align = if wide { Justify::Left } else { Justify::Center };
	let title = commands
		.spawn((
			Button,
			ShellBtn::PlayPuzzle(puzzle.key),
			Node { max_width: percent(100), ..default() },
		))
		.id();
	let size = if wide { (width * 0.055).clamp(40., 64.) } else { (width * 0.113).clamp(30., 42.) };
	let name = commands
		.spawn((
			Text::new(puzzle.name),
			ui_title_font(font, size),
			TextColor(INK),
			TextLayout::justify(align),
		))
		.id();
	commands.entity(title).add_child(name);
	let goal = commands
		.spawn((
			Text::new(puzzle.goal),
			ui_text_font(font, if wide { 19. } else { 16. }),
			TextColor(MUTED),
			TextLayout::justify(align),
			Node { width: percent(100), max_width: px(390.), ..default() },
		))
		.id();
	let action = commands
		.spawn(Node { width: px(178), margin: UiRect::top(px(8)), ..default() })
		.id();
	let play =
		button(commands, font, "Play puzzle", ShellBtn::PlayPuzzle(puzzle.key), Style::Primary);
	commands.entity(action).add_child(play);
	let control = |index| ShellBtn::Puzzle(PuzzleAction::Spotlight(index));
	let steps =
		super::SwipePages { previous: control(i + PUZZLES.len() - 1), next: control(i + 1) };
	let controls = pager(commands, font, i, &steps);
	commands.entity(info).add_children(&[intro, title, goal, action, controls]);
	commands.entity(row).insert(steps).add_children(&[frame, info]);
	row
}

fn pager(
	commands: &mut Commands,
	font: &UiFont,
	current: usize,
	steps: &super::SwipePages,
) -> Entity {
	let len = PUZZLES.len();
	let control = |i| ShellBtn::Puzzle(PuzzleAction::Spotlight(i));
	let row = commands.spawn(Node { align_items: AlignItems::Center, ..default() }).id();
	let prev = button(commands, font, "‹", steps.previous, Style::Link);
	commands.entity(row).add_child(prev);
	for i in 0..len {
		let hit = commands
			.spawn((
				Button,
				control(i),
				Node {
					width: px(26),
					height: px(44),
					align_items: AlignItems::Center,
					justify_content: JustifyContent::Center,
					..default()
				},
			))
			.id();
		let dot = commands
			.spawn((
				Node { width: px(9), height: px(9), border_radius: BorderRadius::MAX, ..default() },
				BackgroundColor(if i == current { TEAL } else { RULE }),
			))
			.id();
		commands.entity(hit).add_child(dot);
		commands.entity(row).add_child(hit);
	}
	let next = button(commands, font, "›", steps.next, Style::Link);
	commands.entity(row).add_child(next);
	row
}

fn more(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	current: usize,
	width: f32,
) -> Entity {
	let root = commands.spawn(Node { margin: UiRect::top(px(15)), ..column(9.) }).id();
	let header = commands
		.spawn(Node {
			align_items: AlignItems::Center,
			justify_content: JustifyContent::SpaceBetween,
			..default()
		})
		.id();
	let title = heading(
		commands,
		font,
		"More puzzles",
		if width >= 720. {
			31.
		} else if width < 320. {
			20.
		} else {
			24.
		},
	);
	let all = button(commands, font, "View playlists", show(Tab::Playlists), Style::Link);
	commands.entity(header).add_children(&[title, all]);
	let columns = if width >= 960. {
		4
	} else if width >= 480. {
		2
	} else {
		1
	};
	let strip = commands
		.spawn(Node { width: percent(100), flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..default() })
		.id();
	for (i, puzzle) in PUZZLES.iter().enumerate().filter(|(i, _)| *i != current) {
		let item = entry(commands, font, atlas, i, puzzle.hint, width / columns as f32, false);
		commands.entity(strip).add_child(item);
	}
	commands.entity(root).add_children(&[header, strip]);
	root
}

fn library(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	tab: Tab,
	width: f32,
) -> Entity {
	let list = commands
		.spawn(Node { align_self: AlignSelf::Center, max_width: px(748), ..column(0.) })
		.id();
	let mut group = |label: &str, entries: Vec<(usize, String)>| {
		let block = commands.spawn(Node { margin: UiRect::top(px(30)), ..column(0.) }).id();
		let name = heading(commands, font, label, if width >= 720. { 34. } else { 27. });
		commands.entity(block).add_child(name);
		for (i, line) in entries {
			let item = entry(commands, font, atlas, i, &line, width.min(748.), true);
			commands.entity(block).add_child(item);
		}
		commands.entity(list).add_child(block);
	};
	if tab == Tab::Playlists {
		for (label, range) in [("Patterns in nature", 0..3), ("Paths of light", 3..5)] {
			let total = range.len();
			group(
				label,
				range
					.enumerate()
					.map(|(n, i)| (i, format!("{} of {total}  ·  {}", n + 1, PUZZLES[i].hint)))
					.collect(),
			);
		}
	} else {
		let scores = load();
		let entries: Vec<_> = PUZZLES
			.iter()
			.enumerate()
			.filter_map(|(i, p)| {
				let moves = scores.get(p.key)?;
				Some((i, format!("Best solution  ·  {moves} moves")))
			})
			.collect();
		let empty = entries.is_empty();
		group("Completed", entries);
		if empty {
			let help = copy(commands, font, "Solve a puzzle to see your best result here.", MUTED);
			let browse =
				button(commands, font, "Browse playlists", show(Tab::Playlists), Style::Link);
			commands.entity(list).add_children(&[help, browse]);
		}
	}
	list
}

fn entry(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	i: usize,
	hint: &str,
	width: f32,
	list: bool,
) -> Entity {
	let puzzle = &PUZZLES[i];
	let diameter = if width >= 300. { 80. } else { 62. };
	let height = diameter + if list { 32. } else { 12. };
	let gap = diameter + 14.;
	let card = commands
		.spawn((
			Button,
			ShellBtn::PlayPuzzle(puzzle.key),
			Node {
				width: px(width - 1.),
				height: px(height),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::Center,
				padding: UiRect::left(px(gap)),
				border: if list { UiRect::bottom(px(1)) } else { default() },
				row_gap: px(3),
				..default()
			},
			BorderColor::all(RULE),
			BackgroundColor(PAPER),
			Paint { normal: PAPER, hover: WASH },
		))
		.id();
	let art = cover(commands, atlas, i, diameter);
	commands.entity(art).insert(Node {
		position_type: PositionType::Absolute,
		top: px((height - diameter) * 0.5),
		left: px(0),
		width: px(diameter),
		height: px(diameter),
		..default()
	});
	let name = commands
		.spawn((
			Text::new(puzzle.name),
			ui_title_font(font, if width >= 300. { 22. } else { 19. }),
			TextColor(INK),
		))
		.id();
	let desc = commands
		.spawn((Text::new(hint), ui_text_font(font, 14.), TextColor(MUTED)))
		.id();
	commands.entity(card).add_children(&[art, name, desc]);
	card
}

// Best results stay on this device, scoped to the currently selected account.
// Desktop without a persisted key has one guest profile across launches.
type Scores = BTreeMap<String, usize>;

fn storage_key() -> String {
	#[cfg(not(target_arch = "wasm32"))]
	if std::env::var_os("APAKAN_KEY_FILE").is_none()
		&& std::env::var_os("APAKAN_RECOVERY_PHRASE").is_none()
	{
		return "ododo.puzzles.v1.guest".into();
	}
	format!("ododo.puzzles.v1.{}", crate::identity::account_hex())
}

#[cfg(not(target_arch = "wasm32"))]
fn storage_path() -> Option<std::path::PathBuf> {
	let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| {
		std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share"))
	})?;
	Some(base.join("apa-kan").join(format!("{}.json", storage_key())))
}

fn load() -> Scores {
	#[cfg(target_arch = "wasm32")]
	let raw = crate::identity::local_get(&storage_key());
	#[cfg(not(target_arch = "wasm32"))]
	let raw = storage_path().and_then(|path| std::fs::read_to_string(path).ok());
	raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn update(scores: &mut Scores, key: &str, moves: usize) -> bool {
	if moves == 0 || scores.get(key).is_some_and(|&best| best <= moves) {
		return false;
	}
	scores.insert(key.to_owned(), moves);
	true
}

fn completed_key(game: &crate::game::Game) -> Option<&'static str> {
	if !game.rules().solo || !crate::puzzle::is_puzzle_win(game.status()) {
		return None;
	}
	PUZZLES.iter().find(|p| p.name == game.board().name()).map(|p| p.key)
}

pub(crate) fn record_completion(game: &crate::game::Game, moves: usize) {
	let Some(key) = completed_key(game) else { return };
	let mut scores = load();
	if !update(&mut scores, key, moves) {
		return;
	}
	let Ok(json) = serde_json::to_string(&scores) else { return };
	#[cfg(target_arch = "wasm32")]
	crate::identity::local_set(&storage_key(), Some(&json));
	#[cfg(not(target_arch = "wasm32"))]
	if let Some(path) = storage_path() {
		if let Some(dir) = path.parent() {
			if let Err(err) =
				std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, json))
			{
				warn!("Could not save puzzle progress: {err}");
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn spotlight_wraps_and_switching_tabs_remembers_the_board() {
		let mut menu = PuzzleMenu::default();
		menu.apply(PuzzleAction::Spotlight(PUZZLES.len() - 1));
		menu.apply(PuzzleAction::Show(Tab::Completed));
		menu.apply(PuzzleAction::Show(Tab::Featured));
		assert_eq!(PUZZLES[menu.spotlight].key, "loop");
		menu.apply(PuzzleAction::Spotlight(menu.spotlight + 1));
		assert_eq!(PUZZLES[menu.spotlight].key, "crown");
	}

	#[test]
	fn every_puzzle_can_be_loaded_and_recognized_for_completion() -> Result<(), String> {
		for p in PUZZLES {
			let game = crate::puzzle::PuzzleSpec::load(p.key)?.build_game()?;
			assert_eq!(game.board().name(), p.name);
			assert_eq!(completed_key(&game), None);
		}
		Ok(())
	}

	#[test]
	fn only_the_winning_move_qualifies_for_completed() -> Result<(), String> {
		let mut game = crate::puzzle::PuzzleSpec::grove().build_game()?;
		let plan = crate::puzzle::solve_crown(&game).ok_or("missing Crown Ascent route")?;
		for action in plan {
			assert_eq!(completed_key(&game), None);
			game.apply(action).map_err(|err| format!("{err:?}"))?;
		}
		assert_eq!(completed_key(&game), Some("crown"));
		Ok(())
	}

	#[test]
	fn only_better_solutions_replace_persisted_scores() -> Result<(), serde_json::Error> {
		let mut scores = Scores::new();
		assert!(!update(&mut scores, "delta", 0));
		assert!(update(&mut scores, "delta", 18));
		assert!(update(&mut scores, "bridge", 10));
		let mut scores = serde_json::from_str(&serde_json::to_string(&scores)?)?;
		assert!(!update(&mut scores, "delta", 22));
		assert!(update(&mut scores, "delta", 14));
		assert_eq!(scores["delta"], 14);
		assert_eq!(scores["bridge"], 10);
		Ok(())
	}
}
