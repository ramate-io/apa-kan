//! Featured, playlists, shuffle and completed puzzles share one catalog and score history.
pub(super) mod search;
use super::{page::*, DivisionMatch, GameConfig, Learn, ShellBtn, ShellState, StartMatch, UiFont};
use crate::ui::{ui_text_font, ui_title_font};
use bevy::prelude::*;
use std::collections::BTreeMap;

use crate::puzzle_catalog::progression::{levels, Advance, Levels, Shuffle};
use crate::puzzle_catalog::{
	atlas_origin, index_of, Choice, Playlist, Scores, CELL, FIRST_STEPS, PLAYLISTS, PUZZLES,
};

#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(super) enum Tab {
	#[default]
	Featured,
	Playlists,
	Shuffle,
	Completed,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum PuzzleAction {
	Show(Tab),
	Spotlight(usize),
	Track(&'static Playlist),
	Level(&'static str),
	AllLevels,
	ClearSearch,
	#[cfg(not(target_arch = "wasm32"))]
	Search,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum Focus {
	Menu(PuzzleAction),
	Play(Choice),
	Shuffle(Option<&'static Playlist>),
	Practice,
	SwipeHelp,
}

impl Focus {
	pub(super) fn from_button(btn: ShellBtn) -> Option<Self> {
		match btn {
			ShellBtn::PlayPuzzle(choice) => Some(Self::Play(choice)),
			ShellBtn::Shuffle(track) => Some(Self::Shuffle(track)),
			ShellBtn::SwipeHelp => Some(Self::SwipeHelp),
			ShellBtn::Puzzle(action) => Some(Self::Menu(action)),
			ShellBtn::Lesson(Learn::Start(crate::tutorial::Course::Basics)) => Some(Self::Practice),
			_ => None,
		}
	}
	pub(super) fn button(self) -> ShellBtn {
		match self {
			Self::Play(choice) => ShellBtn::PlayPuzzle(choice),
			Self::Shuffle(track) => ShellBtn::Shuffle(track),
			Self::Menu(action) => ShellBtn::Puzzle(action),
			Self::SwipeHelp => ShellBtn::SwipeHelp,
			Self::Practice => ShellBtn::Lesson(Learn::Start(crate::tutorial::Course::Basics)),
		}
	}
}

#[derive(Clone, Default, Hash)]
pub(super) struct PuzzleMenu {
	tab: Tab,
	featured: usize,
	query: String,
	#[cfg(not(target_arch = "wasm32"))]
	pub(super) editing: bool,
	pub(super) selection: Choice,
	detail: Option<&'static Playlist>,
	profile: String,
	levels: Levels,
	shuffle: Option<Shuffle>,
	deal: usize,
	advance: Option<Advance>,
	pub(super) focus: Option<Focus>,
}

impl PuzzleMenu {
	pub(super) fn apply(&mut self, action: PuzzleAction) {
		match action {
			PuzzleAction::ClearSearch => self.query.clear(),
			#[cfg(not(target_arch = "wasm32"))]
			PuzzleAction::Search => self.editing = true,
			PuzzleAction::Level(_) | PuzzleAction::AllLevels => {
				if let PuzzleAction::Level(id) = action {
					self.levels.toggle(id);
				} else {
					self.levels.toggle_all();
				}
				if let Ok(raw) = self.levels.save() {
					write(&levels_key(&self.profile), &raw);
				}
			}
			PuzzleAction::Show(tab) => {
				self.query.clear();
				self.tab = tab;
				self.detail = None;
			}
			PuzzleAction::Track(playlist) => {
				self.query.clear();
				self.tab = Tab::Playlists;
				self.detail = Some(playlist);
			}
			PuzzleAction::Spotlight(index) => {
				self.featured = index % PLAYLISTS.len();
			}
		}
	}
	pub(super) fn select(&mut self, choice: Choice) {
		self.shuffle = None;
		self.deal = 0;
		let scores = if choice.playlist.is_some() && !self.profile.is_empty() {
			load()
		} else {
			Scores::new()
		};
		self.advance = Some(choice.after_win(&scores));
		self.remember(choice);
	}

	fn draw(
		&mut self,
		track: Option<&'static Playlist>,
		last: Option<Choice>,
		deal: Option<usize>,
	) -> Option<Choice> {
		let (key, deal) = self.shuffle.as_mut()?.draw(last.map(|c| c.key), deal);
		let choice = Choice { key, playlist: track };
		self.deal = deal;
		self.advance = Some(Advance::Draw);
		self.remember(choice);
		Some(choice)
	}

	pub(super) fn start_shuffle(&mut self, track: Option<&'static Playlist>) -> Option<Choice> {
		if track.is_some_and(|t| t.progress(&load()) < t.keys.len()) {
			return None;
		}
		self.shuffle = Shuffle::new(track, &self.levels);
		self.draw(track, None, None)
	}

	fn remember(&mut self, choice: Choice) {
		self.selection = choice;
		if !self.profile.is_empty() {
			if let Ok(raw) = choice.save() {
				write(&menu_key(&self.profile), &raw);
			}
		}
	}

	pub(super) fn sync_profile(&mut self, profile: String) {
		if profile == self.profile {
			return;
		}
		let selection = read(&menu_key(&profile))
			.as_deref()
			.and_then(Choice::restore)
			.unwrap_or_default();
		let levels = read(&levels_key(&profile))
			.as_deref()
			.and_then(Levels::restore)
			.unwrap_or_default();
		*self = Self { selection, profile, levels, ..default() };
	}

	pub(super) fn direct(&mut self, cfg: &GameConfig) {
		if let Some(puzzle) =
			cfg.puzzle.as_ref().and_then(|spec| crate::puzzle_catalog::by_name(&spec.name))
		{
			self.apply(PuzzleAction::Show(Tab::Featured));
			self.select(Choice { key: puzzle.key, playlist: None });
		}
	}

	pub(super) fn first_steps(&mut self) {
		self.select(FIRST_STEPS.resume(&load()));
		self.apply(PuzzleAction::Track(&FIRST_STEPS));
	}
}

pub(super) fn sync(mut shell: ResMut<ShellState>) {
	shell.puzzles.sync_profile(storage_key());
}

impl ShellState {
	pub(super) fn play_selection(
		&mut self,
		base: &GameConfig,
		start: &mut MessageWriter<StartMatch>,
		division: &mut DivisionMatch,
	) {
		self.enter_lesson(&super::Route::Puzzles);
		if self.practice.is_none() {
			self.launch_puzzle(self.puzzles.selection, base, start, division);
		}
	}

	pub(super) fn launch_puzzle(
		&mut self,
		choice: Choice,
		base: &GameConfig,
		start: &mut MessageWriter<StartMatch>,
		division: &mut DivisionMatch,
	) {
		match super::start_puzzle_named(base, choice.key) {
			Ok(mut cfg) => {
				cfg.puzzle_deal = self.puzzles.deal;
				division.pending = None;
				super::replace_browser_route(&super::Route::Puzzles);
				start.write(StartMatch { cfg });
			}
			Err(msg) => self.notice = msg,
		}
	}

	pub(crate) fn puzzle_navigation(&self, name: &str) -> Option<(Choice, Advance)> {
		let choice = self.puzzles.selection;
		(crate::puzzle_catalog::by_name(name)?.key == choice.key)
			.then_some((choice, self.puzzles.advance?))
	}

	pub(crate) fn back_to_playlist(&mut self, name: &str) {
		if let Some(track) = self.puzzle_navigation(name).and_then(|(c, _)| c.playlist) {
			self.puzzles.apply(PuzzleAction::Track(track));
		} else if self.puzzles.shuffle.is_some() {
			self.puzzles.apply(PuzzleAction::Show(Tab::Shuffle));
		}
	}

	pub(crate) fn next_puzzle(
		&mut self,
		game: &crate::game::Game,
		base: &GameConfig,
		deal: Option<usize>,
	) -> Option<StartMatch> {
		completed_key(game)?;
		let (current, advance) = self.puzzle_navigation(game.board().name())?;
		let next = match advance {
			Advance::Next(choice) => {
				self.puzzles.select(choice);
				choice
			}
			action => {
				if action == Advance::StartShuffle {
					self.puzzles.shuffle = Shuffle::new(current.playlist, &self.puzzles.levels);
				}
				self.puzzles.draw(current.playlist, Some(current), deal)?
			}
		};
		let mut cfg = super::start_puzzle_named(base, next.key).ok()?;
		cfg.puzzle_deal = self.puzzles.deal;
		Some(StartMatch { cfg })
	}
}

fn show(tab: Tab) -> ShellBtn {
	ShellBtn::Puzzle(PuzzleAction::Show(tab))
}

pub(super) fn register(app: &mut App) {
	use bevy::asset::io::embedded::EmbeddedAssetRegistry;
	search::register(app);
	app.world().resource::<EmbeddedAssetRegistry>().insert_asset(
		Default::default(),
		std::path::Path::new("puzzle-atlas.png"),
		&include_bytes!("../../assets/puzzle-atlas.png")[..],
	);
}

fn cover(commands: &mut Commands, atlas: &Handle<Image>, i: usize, size: f32) -> Entity {
	let (x, y) = atlas_origin(i);
	let origin = Vec2::new(x as f32, y as f32);
	commands
		.spawn((
			ImageNode {
				image: atlas.clone(),
				rect: Some(Rect::from_corners(origin, origin + Vec2::splat(CELL as f32))),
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
	palette: crate::visual::RingPalette,
) -> Entity {
	let atlas = assets.load("embedded://puzzle-atlas.png");
	let root = commands.spawn(column(0.)).id();
	let header = search::header(commands, font, state, width);
	commands.entity(root).add_child(header);
	if !state.query.trim().is_empty() {
		let results = search::results(commands, font, &atlas, &state.query, width);
		commands.entity(root).add_child(results);
		return root;
	}
	let tabs = tabs(
		commands,
		font,
		&[
			("Featured", show(Tab::Featured), state.tab == Tab::Featured),
			("Playlists", show(Tab::Playlists), state.tab == Tab::Playlists),
			("Shuffle", show(Tab::Shuffle), state.tab == Tab::Shuffle),
			("Completed", show(Tab::Completed), state.tab == Tab::Completed),
		],
	);
	commands.entity(root).add_child(tabs);
	if state.tab == Tab::Featured {
		let hero = spotlight(commands, font, &atlas, state.featured, width);
		commands.entity(root).add_child(hero);
	} else if state.tab == Tab::Shuffle {
		let panel = shuffle_panel(commands, font, &atlas, state, width);
		commands.entity(root).add_child(panel);
	} else {
		let list = library(commands, font, &atlas, state, width, palette);
		commands.entity(root).add_child(list);
	}
	root
}

fn shuffle_panel(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	state: &PuzzleMenu,
	width: f32,
) -> Entity {
	let pool = state.levels.pool();
	let width = width.min(480.);
	let small = width < 320.;
	let panel = commands
		.spawn(Node {
			align_self: AlignSelf::Center,
			width: px(width),
			padding: UiRect::vertical(px(if small { 8. } else { 20. })),
			..column(if small { 6. } else { 12. })
		})
		.id();
	let art = commands
		.spawn(Node {
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			column_gap: px(12),
			height: px(width * 0.29),
			..default()
		})
		.id();
	let count = pool.len().min(3);
	for i in 0..count {
		let key = pool[(i * 2 + 1) * pool.len() / (count * 2)];
		let size = match count {
			1 => 0.29,
			2 => 0.25,
			_ if i == 1 => 0.29,
			_ => 0.215,
		};
		let image = medallion(commands, atlas, index_of(key).unwrap_or_default(), size * width);
		commands.entity(art).add_child(image);
	}
	let title = heading(commands, font, "Choose difficulties", 26.);
	let description = copy(commands, font, "No repeats until the next round.", MUTED);
	if count == 0 {
		let mark = super::rosette(commands, width * 0.21);
		commands.entity(art).add_child(mark);
	}
	commands.entity(panel).add_children(&[art, title, description]);
	for pair in levels().collect::<Vec<_>>().chunks(2) {
		let row = commands.spawn(Node { column_gap: px(10), ..default() }).id();
		for &(id, label) in pair {
			let selected = state.levels.includes(id);
			let toggle = button(
				commands,
				font,
				label,
				ShellBtn::Puzzle(PuzzleAction::Level(id)),
				Style::Choice(selected),
			);
			if selected {
				let dot = commands
					.spawn((
						Node {
							width: px(7),
							height: px(7),
							border_radius: BorderRadius::MAX,
							margin: UiRect::right(px(6)),
							..default()
						},
						BackgroundColor(TEAL),
					))
					.id();
				commands.entity(toggle).insert_child(0, dot);
			}
			commands.entity(row).add_child(toggle);
		}
		commands.entity(panel).add_child(row);
	}
	let row = commands
		.spawn(Node {
			justify_content: JustifyContent::SpaceBetween,
			align_items: AlignItems::Center,
			..default()
		})
		.id();
	let summary = match pool.len() {
		0 => "Choose at least one".to_owned(),
		1 => format!("1 puzzle · {} deals", crate::puzzle::crown::DEALS),
		n => format!("{n} puzzles"),
	};
	let label = commands
		.spawn((Text::new(summary), ui_text_font(font, 16.), TextColor(MUTED)))
		.id();
	let all = button(
		commands,
		font,
		if pool.is_empty() { "Select all" } else { "Clear all" },
		ShellBtn::Puzzle(PuzzleAction::AllLevels),
		Style::Link,
	);
	commands.entity(row).add_children(&[label, all]);
	commands.entity(panel).add_child(row);
	if !pool.is_empty() {
		let start =
			button(commands, font, "Start shuffle", ShellBtn::Shuffle(None), Style::Primary);
		commands.entity(panel).add_child(start);
	}
	panel
}

fn spotlight(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	i: usize,
	width: f32,
) -> Entity {
	let track = &PLAYLISTS[i];
	let scores = load();
	let count = track.progress(&scores);
	let choice = track.resume(&scores);
	let wide = width >= 720.;
	let compact = width < 320.;
	let row = commands
		.spawn((
			Node {
				flex_direction: if wide { FlexDirection::Row } else { FlexDirection::Column },
				align_items: AlignItems::Center,
				padding: UiRect::vertical(px(if wide {
					28.
				} else if compact {
					10.
				} else {
					16.
				})),
				border: UiRect::bottom(px(1)),
				..column(12.)
			},
			BorderColor::all(RULE),
		))
		.id();
	// Frame the next board with two smaller covers from the same playlist.
	let size = if wide { (width * 0.25).min(304.) } else { (width * 0.52).min(220.) };
	let frame = commands
		.spawn(Node {
			width: percent(if wide { 50. } else { 100. }),
			height: px(size),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		})
		.id();
	for (side, &key) in track.keys.iter().filter(|&&key| key != choice.key).take(2).enumerate() {
		let d = size * 0.62;
		let holder = commands
			.spawn(Node {
				position_type: PositionType::Absolute,
				top: px((size - d) * 0.5),
				left: Val::Percent(50.),
				margin: UiRect::left(px(if side == 0 { -size * 0.93 } else { size * 0.31 })),
				..default()
			})
			.id();
		let image = medallion(commands, atlas, index_of(key).unwrap_or_default(), d);
		commands.entity(holder).add_child(image);
		commands.entity(frame).add_child(holder);
	}
	let picture = medallion(commands, atlas, index_of(choice.key).unwrap_or_default(), size);
	commands.entity(picture).insert(ZIndex(1));
	commands.entity(frame).add_child(picture);

	let info = commands
		.spawn(Node {
			width: percent(if wide { 46. } else { 100. }),
			margin: if wide { UiRect::left(percent(4)) } else { default() },
			align_items: if wide { AlignItems::Start } else { AlignItems::Center },
			..column(if wide {
				14.
			} else if compact {
				5.
			} else {
				8.
			})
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
	let label = caption(commands, font, &format!("{count} of {} complete", track.keys.len()));
	commands.entity(intro).add_children(&[diamond, label]);
	let align = if wide { Justify::Left } else { Justify::Center };
	let title = commands
		.spawn((
			Button,
			ShellBtn::Puzzle(PuzzleAction::Track(track)),
			Node { max_width: percent(100), ..default() },
		))
		.id();
	let size = if wide { (width * 0.055).clamp(40., 64.) } else { (width * 0.113).clamp(30., 42.) };
	let name = commands
		.spawn((
			Text::new(track.title),
			ui_title_font(font, size),
			TextColor(INK),
			TextLayout::justify(align),
		))
		.id();
	commands.entity(title).add_child(name);
	let goal = commands
		.spawn((
			Text::new(track.skill.unwrap_or(match track.id {
				"beginner" => "Pair flowers and link lanterns.",
				"intermediate" => "Cross a guardian’s path and close a loop.",
				"tricky" => "Find a path through lilies and lanterns.",
				"hard" => "Build a ring and outmaneuver a rival.",
				"expert" => "Climb the tree in three different deals.",
				_ => "Play these puzzles in order.",
			})),
			ui_text_font(font, if wide { 19. } else { 16. }),
			TextColor(MUTED),
			TextLayout::justify(align),
			Node { width: percent(100), max_width: px(390.), ..default() },
		))
		.id();
	let action = commands
		.spawn(Node {
			width: px(242),
			margin: UiRect::top(px(if compact { 0 } else { 8 })),
			..default()
		})
		.id();
	let play = button(
		commands,
		font,
		&launch_label(track, count),
		ShellBtn::PlayPuzzle(choice),
		Style::Primary,
	);
	commands.entity(action).add_child(play);
	let control = |index| ShellBtn::Puzzle(PuzzleAction::Spotlight(index));
	let steps =
		super::SwipePages { previous: control(i + PLAYLISTS.len() - 1), next: control(i + 1) };
	let controls = pager(commands, font, i, &steps);
	let view = button(
		commands,
		font,
		"View boards",
		ShellBtn::Puzzle(PuzzleAction::Track(track)),
		Style::Link,
	);
	commands
		.entity(info)
		.add_children(&[intro, title, goal, action, view, controls]);
	commands.entity(row).insert(steps).add_children(&[frame, info]);
	row
}

fn pager(
	commands: &mut Commands,
	font: &UiFont,
	current: usize,
	steps: &super::SwipePages,
) -> Entity {
	let row = commands
		.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() })
		.id();
	let prev = button(commands, font, "‹", steps.previous, Style::Link);
	let count = caption(commands, font, &format!("{} of {}", current + 1, PLAYLISTS.len()));
	let next = button(commands, font, "›", steps.next, Style::Link);
	let help = button(commands, font, "Help", ShellBtn::SwipeHelp, Style::Link);
	commands.entity(row).add_children(&[prev, count, next, help]);
	row
}

fn library(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	state: &PuzzleMenu,
	width: f32,
	palette: crate::visual::RingPalette,
) -> Entity {
	let width = width.min(748.);
	let list = commands
		.spawn(Node { align_self: AlignSelf::Center, max_width: px(width), ..column(10.) })
		.id();
	let scores = load();
	if state.tab == Tab::Completed {
		let title = heading(commands, font, "Completed", 29.);
		commands.entity(list).add_child(title);
		let mut empty = true;
		for p in PUZZLES {
			let Some(moves) = scores.get(p.key) else { continue };
			empty = false;
			let line = format!("Best solution  ·  {moves} moves");
			let choice = Choice { key: p.key, playlist: None };
			let item = entry(commands, font, atlas, choice, &line, width, true);
			commands.entity(list).add_child(item);
		}
		if empty {
			let help = copy(commands, font, "Solve a puzzle to see your best result here.", MUTED);
			let browse =
				button(commands, font, "Browse playlists", show(Tab::Playlists), Style::Link);
			commands.entity(list).add_children(&[help, browse]);
		}
		return list;
	}
	if let Some(track) = state.detail {
		let back = button(commands, font, "All playlists", show(Tab::Playlists), Style::Link);
		let summary = playlist_card(commands, font, atlas, track, &scores, width, true);
		commands.entity(list).add_children(&[back, summary]);
		if track.skill.is_some() {
			let practice =
				button(commands, font, "Practise in Basics", Focus::Practice.button(), Style::Link);
			commands.entity(list).add_child(practice);
		}
		for &key in track.keys {
			let Some(i) = index_of(key) else { continue };
			let p = &PUZZLES[i];
			let line = scores.get(key).map_or_else(
				|| crate::visual::ring_text(palette, p.goal),
				|best| format!("Best solution  ·  {best} moves"),
			);
			let item = entry(
				commands,
				font,
				atlas,
				Choice { key, playlist: Some(track) },
				&line,
				width,
				true,
			);
			commands.entity(list).add_child(item);
		}
	} else {
		for (title, topics) in [("Learn a skill", true), ("By difficulty", false)] {
			let section = heading(commands, font, title, if width >= 720. { 34. } else { 26. });
			commands.entity(list).add_child(section);
			for track in PLAYLISTS.iter().filter(|t| t.skill.is_some() == topics) {
				let summary = playlist_card(commands, font, atlas, track, &scores, width, false);
				commands.entity(list).add_child(summary);
			}
		}
	}
	list
}

fn launch_label(track: &Playlist, count: usize) -> String {
	let verb = if count == 0 {
		"Start"
	} else if count == track.keys.len() {
		"Replay"
	} else {
		"Continue"
	};
	format!("{verb} {}", track.title)
}

fn playlist_card(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	track: &'static Playlist,
	scores: &Scores,
	width: f32,
	detail: bool,
) -> Entity {
	let count = track.progress(scores);
	let choice = track.resume(scores);
	let wide = width >= 570. && (detail || count < track.keys.len() || width >= 735.);
	let card = commands
		.spawn((
			Node { padding: UiRect::vertical(px(10)), border: UiRect::bottom(px(1)), ..column(8.) },
			BorderColor::all(RULE),
		))
		.id();
	let row = commands
		.spawn(Node {
			width: percent(100),
			align_items: AlignItems::Center,
			column_gap: px(12),
			..default()
		})
		.id();
	let size = if wide { 112. } else { 72. };
	let art = medallion(commands, atlas, index_of(track.keys[0]).unwrap_or_default(), size);
	let info = commands.spawn(Node { width: px(width - size - 12.), ..column(3.) }).id();
	let title = heading(commands, font, track.title, if wide { 30. } else { 23. });
	let progress = caption(commands, font, &format!("{count} of {} complete", track.keys.len()));
	commands.entity(info).add_children(&[title, progress]);
	if let Some(skill) = track.skill {
		let text = copy(commands, font, skill, MUTED);
		commands.entity(info).add_child(text);
	}
	commands.entity(row).add_children(&[art, info]);
	let actions = commands
		.spawn(Node {
			flex_direction: if wide { FlexDirection::Row } else { FlexDirection::Column },
			align_items: AlignItems::Center,
			column_gap: px(8),
			padding: UiRect::left(px(if wide { size + 12. } else { 0. })),
			..default()
		})
		.id();
	let holder = commands
		.spawn(Node { width: if wide { px(245) } else { percent(100) }, ..default() })
		.id();
	let launch = button(
		commands,
		font,
		&launch_label(track, count),
		ShellBtn::PlayPuzzle(choice),
		Style::Primary,
	);
	commands.entity(holder).add_child(launch);
	commands.entity(actions).add_child(holder);
	if count == track.keys.len() {
		let mix = button(
			commands,
			font,
			&format!("Shuffle {}", track.title),
			ShellBtn::Shuffle(Some(track)),
			Style::Link,
		);
		commands.entity(actions).add_child(mix);
	}
	if !detail {
		let browse = button(
			commands,
			font,
			&format!(
				"View {} board{}",
				track.keys.len(),
				if track.keys.len() == 1 { "" } else { "s" }
			),
			ShellBtn::Puzzle(PuzzleAction::Track(track)),
			Style::Link,
		);
		commands.entity(actions).add_child(browse);
	}
	commands.entity(card).add_children(&[row, actions]);
	card
}

fn entry(
	commands: &mut Commands,
	font: &UiFont,
	atlas: &Handle<Image>,
	choice: Choice,
	hint: &str,
	width: f32,
	list: bool,
) -> Entity {
	let i = index_of(choice.key).unwrap_or_default();
	let puzzle = &PUZZLES[i];
	let diameter = if width >= 300. { 80. } else { 62. };
	let height = diameter + if list { 32. } else { 12. };
	let gap = diameter + 14.;
	let card = commands
		.spawn((
			Button,
			ShellBtn::PlayPuzzle(choice),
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
pub(super) fn storage_key() -> String {
	#[cfg(not(target_arch = "wasm32"))]
	if std::env::var_os("APAKAN_KEY_FILE").is_none()
		&& std::env::var_os("APAKAN_RECOVERY_PHRASE").is_none()
	{
		return "ododo.puzzles.v1.guest".into();
	}
	format!("ododo.puzzles.v1.{}", crate::identity::account_hex())
}

#[cfg(not(target_arch = "wasm32"))]
fn storage_path(key: &str) -> Option<std::path::PathBuf> {
	let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| {
		std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share"))
	})?;
	Some(base.join("apa-kan").join(format!("{key}.json")))
}

fn levels_key(profile: &str) -> String {
	format!("ododo.shuffle.v1.{}", profile.trim_start_matches("ododo.puzzles.v1."))
}

fn menu_key(profile: &str) -> String {
	format!("ododo.playlist.v1.{}", profile.trim_start_matches("ododo.puzzles.v1."))
}

// Only failed writes use session memory. A denied browser may still allow
// reading a stale score file, so prefer these newer results on the same key.
static FALLBACK: std::sync::Mutex<BTreeMap<String, String>> =
	std::sync::Mutex::new(BTreeMap::new());

fn read(key: &str) -> Option<String> {
	if let Some(raw) = FALLBACK.lock().ok().and_then(|cache| cache.get(key).cloned()) {
		return Some(raw);
	}
	#[cfg(target_arch = "wasm32")]
	let raw = crate::identity::local_get(key);
	#[cfg(not(target_arch = "wasm32"))]
	let raw = storage_path(key).and_then(|path| std::fs::read_to_string(path).ok());
	raw
}

fn write(key: &str, raw: &str) {
	#[cfg(target_arch = "wasm32")]
	let saved = {
		crate::identity::local_set(key, Some(raw));
		crate::identity::local_get(key).as_deref() == Some(raw)
	};
	#[cfg(not(target_arch = "wasm32"))]
	let saved = storage_path(key).is_some_and(|path| {
		path.parent().is_some_and(|dir| {
			std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, raw)).is_ok()
		})
	});
	if let Ok(mut cache) = FALLBACK.lock() {
		if saved {
			cache.remove(key);
		} else {
			cache.insert(key.to_string(), raw.to_string());
		}
	}
}

fn load() -> Scores {
	read(&storage_key())
		.and_then(|s| serde_json::from_str(&s).ok())
		.unwrap_or_default()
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
	write(&storage_key(), &json);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn spotlight_wraps_and_switching_tabs_remembers_the_playlist() {
		let mut menu = PuzzleMenu::default();
		menu.apply(PuzzleAction::Spotlight(PLAYLISTS.len() - 1));
		menu.apply(PuzzleAction::Show(Tab::Completed));
		menu.apply(PuzzleAction::Show(Tab::Featured));
		assert_eq!(menu.featured, PLAYLISTS.len() - 1);
		menu.apply(PuzzleAction::Spotlight(PLAYLISTS.len()));
		assert_eq!(menu.featured, 0);
	}

	#[test]
	fn navigation_requires_a_win_and_stays_in_the_chosen_playlist() -> Result<(), String> {
		use crate::game::Action;
		let mut shell = ShellState::default();
		let base = GameConfig::default();
		let mut game = crate::puzzle::PuzzleSpec::load("bloom")?.build_game()?;
		let warmups = Choice::restore(r#"["bloom","first-steps"]"#).ok_or("bad legacy save")?;
		shell.puzzles.select(warmups);
		assert!(shell.next_puzzle(&game, &base, None).is_none());
		for action in [
			Action::Add { bench_index: 0, node: 0 },
			Action::Move { from: 0, to: 3 },
			Action::Add { bench_index: 0, node: 0 },
			Action::Move { from: 0, to: 4 },
		] {
			game.apply(action).map_err(|e| format!("{e:?}"))?;
		}
		assert_eq!(completed_key(&game), Some("bloom"));
		shell.back_to_playlist(game.board().name());
		assert_eq!(shell.puzzles.detail.map(|t| t.id), Some("warm-ups"));
		let gap = shell.next_puzzle(&game, &base, None).ok_or("missing earlier board")?;
		assert_eq!(gap.cfg.puzzle.as_ref().map(|x| x.name.as_str()), Some("Sprout"));
		shell
			.puzzles
			.select(Choice::restore(r#"["bloom","beginner"]"#).ok_or("bad save")?);
		let next = shell.next_puzzle(&game, &base, None).ok_or("no next puzzle")?;
		assert_eq!(next.cfg.puzzle.as_ref().map(|x| x.name.as_str()), Some("Twin Buds"));
		assert!(shell.next_puzzle(&game, &base, None).is_none());
		for (alias, key) in
			[("first-bloom", "bloom"), ("grove-ascent", "crown"), ("sprout", "sprout")]
		{
			let mut cfg = base.clone();
			cfg.apply_puzzle(alias)?;
			shell.puzzles.direct(&cfg);
			assert_eq!(shell.puzzles.selection, Choice { key, playlist: None });
			assert_eq!(shell.next_puzzle(&game, &base, None).is_some(), key == "bloom");
		}
		Ok(())
	}

	#[test]
	fn unavailable_storage_keeps_profiles_and_their_old_scores_separate() -> Result<(), String> {
		let guest = "guest-test";
		let account = "account-test";
		let mut menu = PuzzleMenu::default();
		{
			let mut fallback = FALLBACK.lock().map_err(|e| e.to_string())?;
			fallback.insert(menu_key(guest), r#"["bloom","first-steps"]"#.to_string());
			fallback.insert(menu_key(account), r#"["exchange","one-rule"]"#.to_string());
			fallback.insert(levels_key(account), r#"["expert"]"#.to_owned());
			fallback.insert(guest.into(), r#"{"bloom":4,"crown":32}"#.to_string());
			fallback.insert(account.into(), r#"{"bloom":6}"#.to_string());
		}
		for (profile, key, best) in
			[(account, "exchange", 6), (guest, "bloom", 4), (account, "exchange", 6)]
		{
			menu.sync_profile(profile.into());
			assert_eq!(menu.selection.key, key);
			assert_eq!(menu.levels.includes("beginner"), profile == guest);
			let mut scores: Scores = serde_json::from_str(&read(profile).ok_or("no scores")?)
				.map_err(|e| e.to_string())?;
			assert!(!update(&mut scores, "bloom", 7));
			assert_eq!(scores["bloom"], best);
			assert_eq!(scores.contains_key("crown"), profile == guest);
		}
		Ok(())
	}

	#[test]
	fn every_puzzle_can_be_loaded_and_recognized_for_completion() -> Result<(), String> {
		for p in PUZZLES {
			let spec = crate::puzzle::PuzzleSpec::load(p.key)?;
			let game = spec.build_game()?;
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
