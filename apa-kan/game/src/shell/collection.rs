//! Presentation of the account's playable pool. Nothing here creates tradable assets.
use super::{page::*, *};
use crate::game::{Emblem, RuleSet, Tile};
use bevy::asset::RenderAssetUsages;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Tab {
	#[default]
	Collection,
	Decks,
	Market,
	Sleeves,
}

mod builder;
pub(super) use builder::{editor_header, review_bar};

#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(super) enum Scope {
	#[default]
	All,
	Selected,
	Available,
}
#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(super) enum Panel {
	#[default]
	Gallery,
	Details(usize),
	Review,
	// Keep one side fixed while browsing candidates for the other side.
	Swap {
		fixed: usize,
		taking_out: bool,
		choice: usize,
	},
}

#[derive(Clone, Copy)]
pub(super) enum Action {
	Tab(Tab),
	Inspect(usize),
	Show(Panel),
	Scope(Scope),
	Page(usize),
	Filter(usize, usize),
}

#[derive(Clone, Default, Hash)]
pub(super) struct Browser {
	offline: bool,
	editor: Option<Editor>,
	panel: Panel,
	scope: Scope,
	message: String,
	deleting: Option<String>,
	tab: Tab,
	tile: usize,
	filter: usize,
	page: usize,
}

impl Browser {
	pub(super) fn in_decks(&self) -> bool {
		self.tab == Tab::Decks
	}
	pub(super) fn editing(&self) -> bool {
		self.editor.is_some()
	}
	pub(super) fn back(&self) -> ShellBtn {
		if self.panel == Panel::Gallery {
			ShellBtn::Manage(Manage::Cancel)
		} else {
			ShellBtn::Browse(Action::Show(Panel::Gallery))
		}
	}
	fn reset_gallery(&mut self) {
		self.page = 0;
		self.scope = Scope::All;
		self.panel = Panel::Gallery;
	}
	pub(super) fn apply(&mut self, a: Action) {
		self.message.clear();
		match a {
			Action::Tab(t) => {
				self.tab = t;
				self.editor = None;
				self.deleting = None;
				self.reset_gallery();
			}
			Action::Page(i) => self.page = i,
			Action::Inspect(i) => self.tile = i,
			Action::Show(p) => self.panel = p,
			Action::Scope(scope) => {
				self.page = 0;
				self.scope = scope;
			}
			Action::Filter(n, i) => {
				self.page = 0;
				self.filter = n;
				self.tile = i;
			}
		}
	}
}

#[derive(Clone, Copy)]
pub(super) enum Manage {
	Online(bool),
	New,
	Edit,
	Clear,
	Toggle(usize),
	Replace(usize, usize),
	Cancel,
	Save,
	Choose(usize),
	Delete,
	ConfirmDelete,
}
#[derive(Clone, Default, Hash)]
struct Editor {
	name: String,
	original: Option<String>,
	slots: Vec<u8>,
	source: String,
	owned: Vec<(u8, u64, u32)>,
}
impl Editor {
	fn propose(&self, action: Manage, rules: &RuleSet, pool: &[Tile]) -> Result<Vec<u8>, String> {
		let mut slots = self.slots.clone();
		let slot = |i: usize| {
			u8::try_from(i)
				.ok()
				.filter(|_| i < pool.len())
				.ok_or("This tile is unavailable.")
		};
		match action {
			Manage::Toggle(i) => {
				let k = slot(i)?;
				if let Some(n) = slots.iter().position(|&x| x == k) {
					slots.remove(n);
					return Ok(slots);
				}
				slots.push(k);
			}
			Manage::Replace(out, incoming) => {
				if slots.len() != crate::deck::BENCH_SIZE || slots.contains(&slot(incoming)?) {
					return Err("Choose a replacement outside the full deck.".into());
				}
				let out = slot(out)?;
				let target =
					slots.iter_mut().find(|x| **x == out).ok_or("Select a tile in the deck.")?;
				*target = slot(incoming)?;
			}
			_ => return Err("Choose a tile.".into()),
		}
		if slots.len() == crate::deck::BENCH_SIZE {
			lineup::validate(rules, pool, &slots)?;
		} else {
			let chosen = slots.iter().map(|&i| pool[usize::from(i)]).collect::<Vec<_>>();
			let remaining = pool
				.iter()
				.enumerate()
				.filter_map(|(i, &t)| (!slots.contains(&(i as u8))).then_some(t))
				.collect::<Vec<_>>();
			crate::deck::validate_draft(rules, &chosen, &remaining)?;
		}
		Ok(slots)
	}
}

fn binding(owned: &[apa_kan_view::OwnedSlot]) -> Vec<(u8, u64, u32)> {
	owned.iter().map(|s| (s.slot, s.instance_id, s.generation_id)).collect()
}
fn source(rules: &RuleSet, personal: bool) -> (u64, Vec<Tile>, Vec<apa_kan_view::OwnedSlot>) {
	let mut seeds = saved_seeds();
	if personal && !crate::identity::is_locked() {
		seeds[0] = apa_kan_tx::starter_seed(crate::identity::account());
	}
	let owned = if personal { crate::remote::owned_slots() } else { vec![] };
	if !owned.is_empty() {
		if let Ok([pool, _]) = apa_kan_tx::owned_decks(rules, seeds, &[owned.clone(), vec![]]) {
			return (seeds[0], pool, owned);
		}
	}
	let [pool, _] = crate::deck::starter_decks(rules, seeds);
	(seeds[0], pool, vec![])
}

impl Browser {
	pub(super) fn personal(&self) -> bool {
		self.in_decks() && !self.offline
	}
	pub(super) fn manage(&mut self, action: Manage, rules: &RuleSet) {
		self.message.clear();
		if let Err(msg) = self.change(action, rules) {
			self.message = msg;
		}
	}
	fn change(&mut self, action: Manage, rules: &RuleSet) -> Result<(), String> {
		if !matches!(action, Manage::Toggle(_) | Manage::Replace(..) | Manage::Save) {
			self.reset_gallery();
		}
		let (seed, pool, owned) =
			source(rules, self.personal() && !crate::remote::owned_slots().is_empty());
		let key = lineup::key(seed, &owned);
		if matches!(action, Manage::Save | Manage::Toggle(_) | Manage::Replace(..)) {
			let Some(e) = &mut self.editor else { return Ok(()) };
			if e.source != key || e.owned != binding(&owned) {
				return Err("Collection changed. Cancel and reopen the editor.".into());
			}
			if !matches!(action, Manage::Save) {
				e.slots = e.propose(action, rules, &pool)?;
				if self.panel != Panel::Review {
					self.panel = Panel::Gallery;
				}
				return Ok(());
			}
		}
		let mut book = lineup::Library::read(&key);
		let active = book.active.clone();
		match action {
			Manage::Toggle(_) | Manage::Replace(..) => unreachable!(),
			Manage::Online(on) => {
				self.offline = !on;
				self.editor = None;
				self.deleting = None;
				return Ok(());
			}
			Manage::Cancel => {
				self.editor = None;
				self.deleting = None;
				return Ok(());
			}
			Manage::Clear => {
				if let Some(e) = &mut self.editor {
					e.slots.clear();
				}
				return Ok(());
			}
			Manage::Edit | Manage::New => {
				let edit = matches!(action, Manage::Edit);
				let original = active.filter(|_| edit);
				let slots = if edit { book.resolved(rules, &pool, &owned)? } else { vec![] };
				let mut n = 1;
				while book.decks.contains_key(&format!("Deck {n}")) {
					n += 1;
				}
				let name = original.clone().unwrap_or_else(|| format!("Deck {n}"));
				self.editor =
					Some(Editor { name, original, slots, source: key, owned: binding(&owned) });
				self.deleting = None;
				return Ok(());
			}
			Manage::Save => {
				let Some(e) = &self.editor else { return Ok(()) };
				lineup::validate(rules, &pool, &e.slots)?;
				#[cfg(target_arch = "wasm32")]
				let Some(name) = web_sys::window().and_then(|w| {
					w.prompt_with_message_and_default("Name this deck", &e.name).ok().flatten()
				}) else {
					return Ok(());
				};
				#[cfg(not(target_arch = "wasm32"))]
				let name = e.name.clone();
				book.save(&name, e.original.as_deref(), &e.slots, &owned, rules, &pool)?;
				self.editor = None;
				self.reset_gallery();
			}
			Manage::Choose(i) => {
				book.active = book.decks.keys().nth(i).cloned();
				if book.current(rules, &pool, &owned).is_none() {
					return Err(
						"This deck needs a copy that is no longer in this collection.".into()
					);
				}
			}
			Manage::Delete => {
				self.deleting = active;
				return Ok(());
			}
			Manage::ConfirmDelete => {
				let Some(name) = self.deleting.take().filter(|n| Some(n) == active.as_ref()) else {
					return Ok(());
				};
				book.decks.remove(&name);
				book.active = None;
			}
		}
		self.deleting = None;
		if !book.store(&key)? {
			self.message = "Storage unavailable. Changes last only for this session.".into();
		}
		Ok(())
	}
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn type_name(
	mut events: MessageReader<bevy::input::keyboard::KeyboardInput>,
	mut shell: ResMut<ShellState>,
) {
	if shell.page != ShellPage::Tiles || shell.learn.screen != Screen::Closed {
		events.clear();
		return;
	}
	let Some(edit) = &mut shell.collection.editor else {
		events.clear();
		return;
	};
	for event in events.read().filter(|e| e.state.is_pressed()) {
		if event.key_code == KeyCode::Backspace {
			edit.name.pop();
		} else if let Some(text) = &event.text {
			for ch in text.chars().filter(|x| !x.is_control()) {
				if edit.name.chars().count() < 24 {
					edit.name.push(ch);
				}
			}
		}
	}
}

#[derive(Default)]
struct Face {
	large: Handle<Image>,
	small: Option<Handle<Image>>,
}

impl Face {
	fn spawn(&self, c: &mut Commands, tile: Tile, d: f32) -> Entity {
		let image = self.small.as_ref().filter(|_| d < 61.).unwrap_or(&self.large);
		let height =
			if tile.emblem.is_none() { d } else { d * (1. + apa_kan_tile_art::eclipse::RISE) };
		c.spawn((
			ImageNode::new(image.clone()),
			Node { width: px(d), height: px(height), flex_shrink: 0., ..default() },
		))
		.id()
	}
}

struct Entry {
	name: String,
	tile: Tile,
	image: Face,
}

#[derive(Default)]
pub(super) struct Library {
	book: lineup::Library,
	rules: RuleSet,
	active: Option<String>,
	slots: Vec<u8>,
	seed: Option<u64>,
	account: Option<apa_kan_account::AccountId>,
	tiles: Vec<Entry>,
	owned: Vec<apa_kan_view::OwnedSlot>,
	faces: std::collections::HashMap<(Tile, bool, RimStyle), Face>,
	rim_style: RimStyle,
	pub(super) palette: RingPalette,
	pub(super) characters: bool,
	atlas: Option<image::RgbaImage>,
}

/// The v1 generator and account ID uniquely identify the initial saved deck.
/// The other local seat uses a separate, stable guest identity tied to the host.
pub(super) fn saved_seeds() -> [u64; 2] {
	// The offline web handoff has no account. A local seed keeps the same
	// deck across games without generating credentials for an anonymous player.
	let seed = if crate::identity::is_locked() || storage::guest() {
		const KEY: &str = "ododo.offline-deck.v1";
		static OFFLINE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
		*OFFLINE.get_or_init(|| {
			storage::read(KEY).and_then(|s| s.parse().ok()).unwrap_or_else(|| {
				let seed = if crate::identity::is_locked() {
					rand::random::<u64>()
				} else {
					apa_kan_tx::starter_seed(crate::identity::account())
				};
				storage::write(KEY, &seed.to_string());
				seed
			})
		})
	} else {
		apa_kan_tx::starter_seed(crate::identity::account())
	};
	[seed, seed ^ 0xa643_1d28_7f32_42ba]
}

impl Library {
	pub(super) fn set_rim_style(&mut self, style: RimStyle) {
		if self.rim_style != style {
			self.rim_style = style;
			// Rebuild the account gallery on its next visit. Lesson and settings
			// thumbnails can coexist because the style is part of their key.
			self.account = None;
		}
	}

	pub(super) fn set_palette(&mut self, palette: RingPalette) {
		if self.palette != palette {
			self.palette = palette;
			// Drop old textures instead of retaining four galleries of identical tiles.
			self.faces.clear();
			self.tiles.clear();
			self.account = None;
		}
	}

	fn render_face(
		&mut self,
		tile: Tile,
		characters: bool,
		style: RimStyle,
		images: &mut Assets<Image>,
	) -> Face {
		if characters && self.atlas.is_none() {
			self.atlas = image::load_from_memory_with_format(
				include_bytes!("../../assets/character-atlas.png"),
				image::ImageFormat::Png,
			)
			.ok()
			.map(|a| a.to_rgba8());
		}
		let mut render = |d| {
			let face = crate::render::menu_face_at(
				tile,
				self.atlas.as_ref(),
				characters,
				style,
				self.palette,
				d,
			);
			images.add(Image::from_dynamic(
				image::DynamicImage::ImageRgba8(face),
				true,
				RenderAssetUsages::RENDER_WORLD,
			))
		};
		Face {
			large: render(192.),
			small: matches!(tile.emblem, Emblem::TwoZagZs | Emblem::Rosette).then(|| render(40.)),
		}
	}

	fn prepare_face(&mut self, tile: Tile, style: RimStyle, images: &mut Assets<Image>) {
		let key = (tile, self.characters, style);
		if !self.faces.contains_key(&key) {
			let image = self.render_face(tile, self.characters, style, images);
			self.faces.insert(key, image);
		}
	}

	// Show the same two-ring character on both choices so only the rim changes.
	fn sample() -> Tile {
		use crate::characters::CharacterId;
		use crate::game::{CaptureMark, Player, TileColor};
		Tile::with_rings(0, Player::One, &[TileColor::Blue, TileColor::Orange], 2, 2)
			.with_capture(CaptureMark::Dot)
			.with_character(CharacterId::parse("squib").unwrap_or_else(CharacterId::faceless))
	}

	pub(super) fn prepare_rim_choices(&mut self, characters: bool, images: &mut Assets<Image>) {
		self.characters = characters;
		for style in [RimStyle::Nested, RimStyle::Split] {
			self.prepare_face(Self::sample(), style, images);
		}
	}

	pub(super) fn rim_preview(&self, c: &mut Commands, style: RimStyle) -> Entity {
		self.thumbnail(c, Self::sample(), style, 56.)
	}

	pub(super) fn prepare(
		&mut self,
		p: Option<&crate::tutorial::Practice>,
		characters: bool,
		images: &mut Assets<Image>,
	) {
		self.characters = characters;
		let tiles = if let Some(p) = p {
			p.lesson
				.hand
				.iter()
				.copied()
				.chain(p.lesson.pieces.iter().map(|(_, t)| *t))
				.chain(p.inspect)
				.collect::<Vec<_>>()
		} else {
			super::lesson::cover()
				.into_iter()
				.chain(crate::rivals::ROSTER.iter().map(|r| r.portrait()))
				.collect()
		};
		for tile in tiles {
			self.prepare_face(tile, self.rim_style, images);
		}
	}

	pub(super) fn face_tile(&self, c: &mut Commands, tile: Tile, d: f32) -> Entity {
		self.thumbnail(c, tile, self.rim_style, d)
	}

	fn thumbnail(&self, c: &mut Commands, tile: Tile, style: RimStyle, d: f32) -> Entity {
		self.faces
			.get(&(tile, self.characters, style))
			.unwrap_or(&Face::default())
			.spawn(c, tile, d)
	}
	pub(super) fn deck_name(&self) -> &str {
		self.active.as_deref().unwrap_or(if self.owned.is_empty() {
			"Starter eleven"
		} else {
			"Online eleven"
		})
	}
	pub(super) fn first_slot(&self) -> usize {
		self.slots.first().copied().unwrap_or(0) as usize
	}
	pub(super) fn refresh(&mut self, rules: &RuleSet, images: &mut Assets<Image>, personal: bool) {
		let account = crate::identity::account();
		let (seed, pool, owned) = source(rules, personal);
		self.rules = *rules;
		self.book = lineup::Library::read(&lineup::key(seed, &owned));
		self.active = self.book.current(rules, &pool, &owned).map(|(n, _)| n.to_owned());
		self.slots = self.book.resolved(rules, &pool, &owned).unwrap_or_default();
		if self.account == Some(account) && self.owned == owned && self.seed == Some(seed) {
			return;
		}
		self.owned = owned;
		self.seed = Some(seed);
		let manifest = crate::characters::CharacterLibrary::load().ok();
		self.tiles = pool
			.into_iter()
			.map(|tile| {
				let name = manifest
					.as_ref()
					.and_then(|m| m.get_id(tile.character))
					.map(|ch| ch.display_name.clone())
					.unwrap_or_else(|| tile.character.as_str().to_owned());
				let image = self.render_face(tile, true, self.rim_style, images);
				Entry { name, tile, image }
			})
			.collect();
		self.account = Some(account);
	}

	pub(super) fn face(&self, c: &mut Commands, i: usize, d: f32) -> Entity {
		let entry = &self.tiles[i];
		entry.image.spawn(c, entry.tile, d)
	}
}

fn gallery(
	c: &mut Commands,
	font: &UiFont,
	state: &Browser,
	lib: &Library,
	w: f32,
	names: bool,
	mobile: bool,
) -> Entity {
	let cols = if mobile || w < 399. { 2. } else { 3. };
	let gap = 8.;
	let cell = ((w - gap * (cols - 1.)) / cols).floor() - 1.;
	let size = (cell - 10.).min(if mobile {
		118.
	} else if names {
		96.
	} else {
		82.
	});
	let panel = c
		.spawn(Node {
			width: percent(100),
			flex_wrap: FlexWrap::Wrap,
			column_gap: px(gap),
			row_gap: px(gap),
			flex_shrink: 0.,
			..default()
		})
		.id();
	let items = lib
		.tiles
		.iter()
		.enumerate()
		.filter(|(i, _)| names || lib.slots.contains(&(*i as u8)))
		.filter(|(_, entry)| {
			!names || state.filter == 0 || entry.tile.n_rings as usize == state.filter
		});
	let count = items.clone().count();
	let capacity = cols as usize * 2;
	let pages = count.div_ceil(capacity).max(1);
	let page = state.page.min(pages - 1);
	for (i, entry) in items.skip(page * capacity).take(capacity) {
		let active = i == state.tile;
		let owned = lib.owned.iter().any(|o| usize::from(o.slot) == i);
		let paint = Paint { normal: if active { WASH } else { PAPER }, hover: WASH };
		let card = c
			.spawn((
				Button,
				ShellBtn::Browse(Action::Inspect(i)),
				Node {
					width: px(cell),
					align_items: AlignItems::Center,
					padding: UiRect::vertical(px(5)),
					border: UiRect::all(px(1)),
					border_radius: BorderRadius::all(px(10)),
					..column(5.)
				},
				BorderColor::all(if active {
					TEAL
				} else if owned {
					MUTED
				} else {
					PAPER
				}),
				BackgroundColor(paint.normal),
				paint,
			))
			.id();
		let face = lib.face(c, i, size);
		c.entity(card).add_child(face);
		let title = heading(c, font, &entry.name, if cell < 165. { 16. } else { 18. });
		let cost = caption(c, font, &builder::summary(entry.tile));
		c.entity(card).add_children(&[title, cost]);
		c.entity(panel).add_child(card);
	}
	if pages == 1 {
		return panel;
	}
	paged(c, font, panel, page, pages, |i| ShellBtn::Browse(Action::Page(i)))
}
fn paged(
	c: &mut Commands,
	font: &UiFont,
	panel: Entity,
	page: usize,
	pages: usize,
	go: impl Fn(usize) -> ShellBtn,
) -> Entity {
	let previous = page.saturating_sub(1);
	let next = (page + 1).min(pages - 1);

	let stack = c
		.spawn((column(8.), SwipePages { previous: go(previous), next: go(next) }))
		.id();
	let nav = c
		.spawn(Node {
			width: percent(100),
			align_items: AlignItems::Center,
			justify_content: JustifyContent::SpaceBetween,
			..default()
		})
		.id();
	for (forward, index) in [(false, previous), (true, next)] {
		if forward {
			let index = caption(c, font, &format!("{} / {pages}", page + 1));
			c.entity(nav).add_child(index);
		}

		let slot = c.spawn(Node { width: px(96), height: px(44), ..default() }).id();
		if index != page {
			let btn = button(
				c,
				font,
				if forward { "Next ›" } else { "‹ Previous" },
				go(index),
				Style::Link,
			);
			c.entity(slot).add_child(btn);
		}
		c.entity(nav).add_child(slot);
	}
	c.entity(stack).add_children(&[nav, panel]);
	stack
}

fn description(c: &mut Commands, font: &UiFont, lib: &Library, i: usize, small: bool) -> Entity {
	let panel = c.spawn(Node { align_items: AlignItems::Center, ..column(9.) }).id();
	let entry = &lib.tiles[i];
	let t = entry.tile;
	let face = lib.face(c, i, if small { 94. } else { 201. });
	let label = if let Some(slot) = lib.owned.iter().find(|o| usize::from(o.slot) == i) {
		format!("{}   ·   #{}", entry.name, slot.instance_id)
	} else {
		entry.name.clone()
	};
	let name = heading(c, font, &label, if small { 25. } else { 36. });
	let rings = t
		.ring_colors()
		.iter()
		.enumerate()
		.map(|(j, color)| {
			if t.ring_type_at(j).is_normal() {
				lib.palette.name(*color).to_owned()
			} else {
				format!("{} {}", lib.palette.name(*color), t.ring_type_at(j).name())
			}
		})
		.collect::<Vec<_>>()
		.join("  ·  ");
	let emblem = if t.emblem.is_none() { "No emblem" } else { t.emblem.display_name() };
	let marks = format!(
		"{} {}{}   ·   {}",
		t.dots,
		t.capture.name(),
		if t.dots == 1 { "" } else { "s" },
		emblem
	);
	let info = c
		.spawn((
			Text::new(format!("{rings}\n{marks}")),
			crate::ui::ui_text_font(font, 15.),
			TextColor(MUTED),
			TextLayout::justify(Justify::Center),
		))
		.id();
	let cost = caption(c, font, &format!("Cost   /   {}", t.cost()));
	c.entity(panel).add_children(&[face, name, info, cost]);
	panel
}

pub(super) fn review(
	c: &mut Commands,
	font: &UiFont,
	s: &ShellState,
	width: f32,
	lib: &Library,
) -> Entity {
	let panel = c.spawn(column(16.)).id();
	let online = s.opponent == OpponentKind::Online && s.reward == RewardKind::Casual;
	let mut items = vec![
		button(c, font, "‹   Head-to-Head", ShellBtn::Review(false), Style::Link),
		caption(c, font, "Saved deck"),
		heading(c, font, lib.deck_name(), if width >= 810. { 49. } else { 37. }),
	];
	let hint = "All eleven tiles are ready to play. Open Tiles and choose Decks to make changes.";
	items.push(copy(c, font, hint, MUTED));
	if s.opponent == OpponentKind::Ranked {
		let time = if s.clock == ClockKind::TwoPlusOne { "2 + 1" } else { "5 minutes" };
		items.push(copy(
			c,
			font,
			&format!("Rated · {time}. The clock starts when both decks are ready. Resigning costs rating."),
			MUTED,
		));
	}
	items.push(button(
		c,
		font,
		if crate::remote::ranked::searching() {
			"Cancel search"
		} else if s.opponent == OpponentKind::Ranked {
			"Find match"
		} else if online {
			"Create challenge"
		} else {
			"Lock in deck"
		},
		ShellBtn::Play,
		Style::Primary,
	));
	if let Some(label) = crate::remote::ranked::label() {
		items.push(copy(c, font, &label, TEAL));
	}
	if online {
		items.push(copy(c, font, "The invite link is copied when your game is ready.", MUTED));
	}
	c.entity(panel).add_children(&items);
	let right = pool(c, font, s, width, lib);
	split(c, width, panel, right)
}

fn pool(c: &mut Commands, font: &UiFont, s: &ShellState, width: f32, lib: &Library) -> Entity {
	let panel = c.spawn(column(14.)).id();
	let mut state = s.collection.clone();
	if !lib.slots.contains(&(state.tile as u8)) {
		state.tile = lib.first_slot();
	}
	let title = caption(c, font, &format!("{}   /   11 tiles", lib.deck_name()));
	let grid = gallery(
		c,
		font,
		&state,
		lib,
		if width >= 810. { width * 0.45 } else { width },
		false,
		width < 630.,
	);
	let info = description(c, font, lib, state.tile, true);
	c.entity(panel).add_children(&[title, grid, info]);
	panel
}

pub(super) fn build(
	c: &mut Commands,
	font: &UiFont,
	s: &ShellState,
	width: f32,
	lib: &Library,
	host: &HostConfig,
) -> Entity {
	let state = &s.collection;
	if let Some(edit) = &state.editor {
		return builder::view(c, font, state, edit, lib, width);
	}
	let wide = width >= 810.;
	let root = c.spawn(column(17.)).id();
	let title = heading(c, font, "Tiles", if wide { 56. } else { 39. });
	let mut options = vec![("Collection", Tab::Collection), ("Decks", Tab::Decks)];
	if host.market_url != crate::host::DEFAULT_MARKET_URL || state.tab == Tab::Market {
		options.push(("Market", Tab::Market));
	}
	if host.payment_url != crate::host::DEFAULT_PAYMENT_URL {
		options.push(("Sleeves", Tab::Sleeves));
	}
	let options = options
		.into_iter()
		.map(|(name, t)| (name, ShellBtn::Browse(Action::Tab(t)), t == state.tab))
		.collect::<Vec<_>>();
	#[cfg(target_arch = "wasm32")]
	let options = {
		let mut options = options;
		options.push(("Shop", ShellBtn::Account(AccountAction::Shop), false));
		options
	};
	let nav = tabs(c, font, &options);
	c.entity(root).add_children(&[title, nav]);
	let body = match state.tab {
		Tab::Collection => {
			let catalog = c.spawn(column(13.)).id();
			let mut opts =
				vec![("All", ShellBtn::Browse(Action::Filter(0, state.tile)), state.filter == 0)];
			for (i, name) in [(1, "1 ring"), (2, "2 rings"), (3, "3 rings")] {
				if let Some(first) = lib.tiles.iter().position(|e| usize::from(e.tile.n_rings) == i)
				{
					opts.push((
						name,
						ShellBtn::Browse(Action::Filter(i, first)),
						state.filter == i,
					));
				}
			}
			let filters = choices(c, font, "Starter tiles", &opts);
			let grid = gallery(
				c,
				font,
				state,
				lib,
				if wide { width * 0.45 } else { width },
				true,
				width < 630.,
			);
			c.entity(catalog).add_children(&[filters, grid]);
			let detail = description(c, font, lib, state.tile, !wide);
			if wide {
				split(c, width, catalog, detail)
			} else {
				split(c, width, detail, catalog)
			}
		}
		Tab::Decks => decks(c, font, s, width, lib),
		Tab::Market if host.market_url == crate::host::DEFAULT_MARKET_URL => {
			copy(c, font, "The market is unavailable on this server.", MUTED)
		}
		Tab::Market => {
			button(c, font, "Open market in a new tab", ShellBtn::OpenMarket, Style::Action)
		}
		Tab::Sleeves => {
			button(c, font, "Open sleeves in a new tab", ShellBtn::OpenPay, Style::Action)
		}
	};
	c.entity(root).add_child(body);
	root
}

fn decks(c: &mut Commands, font: &UiFont, s: &ShellState, width: f32, lib: &Library) -> Entity {
	let b = &s.collection;
	let side = c.spawn(column(10.)).id();
	let mut items = Vec::new();
	let btn = |c: &mut Commands, label: &str, a, style| {
		button(c, font, label, ShellBtn::Manage(a), style)
	};
	let data = |slots: &[u8]| {
		slots
			.iter()
			.filter_map(|k| lib.tiles.get(*k as usize).map(|t| t.tile))
			.collect::<Vec<_>>()
	};
	if !crate::remote::owned_slots().is_empty() {
		items.push(choices(
			c,
			font,
			"Collection",
			&[
				("Starter", ShellBtn::Manage(Manage::Online(false)), b.offline),
				("Online", ShellBtn::Manage(Manage::Online(true)), !b.offline),
			],
		));
	}
	items.push(caption(c, font, "Active deck   /   On this device"));
	items.push(heading(c, font, lib.deck_name(), 32.));
	items.push(copy(
		c,
		font,
		&format!(
			"11 tiles  ·  {}/{} pts  ·  {}/{} move",
			crate::deck::bench_cost(&data(&lib.slots)),
			lib.rules.bench_ring_cap,
			crate::deck::movement_sum(&data(&lib.slots)),
			lib.rules.bench_movement_cap
		),
		MUTED,
	));
	if !lib.owned.is_empty() {
		items.push(copy(
			c,
			font,
			"This collection is for online games. Offline play uses your starter collection.",
			MUTED,
		));
	}
	if !b.message.is_empty() {
		items.push(copy(c, font, &b.message, RUST));
	}
	if lib.book.active.is_some() && lib.active.is_none() {
		items.push(copy(
			c,
			font,
			"Your saved deck needs a missing tile. A legal eleven is ready instead.",
			RUST,
		));
	}
	if let Some(name) = &b.deleting {
		items.push(copy(
			c,
			font,
			&format!("Remove “{name}” from this device? Your tiles stay in the collection."),
			INK,
		));
		items.push(btn(c, "Delete deck", Manage::ConfirmDelete, Style::Action));
		items.push(btn(c, "Cancel", Manage::Cancel, Style::Link));
	} else {
		items.push(button(c, font, "Use in Head-to-Head", ShellBtn::UseStarter, Style::Primary));
		items.push(choices(
			c,
			font,
			"Build",
			&[
				("New deck", ShellBtn::Manage(Manage::New), false),
				("Edit active", ShellBtn::Manage(Manage::Edit), false),
			],
		));
		if !lib.book.decks.is_empty() {
			items.push(caption(c, font, "Select a saved deck"));
		}
		for (i, name) in lib.book.decks.keys().enumerate() {
			let label = if lib.active.as_ref() == Some(name) {
				format!("{name}  (active)")
			} else {
				name.clone()
			};
			items.push(btn(c, &label, Manage::Choose(i), Style::Action));
		}
		if lib.book.active.is_some() {
			items.push(btn(c, "Remove saved deck", Manage::Delete, Style::Link));
		}
		#[cfg(target_arch = "wasm32")]
		if !crate::identity::is_locked() {
			items.push(button(
				c,
				font,
				"Manage owned tiles",
				ShellBtn::Account(AccountAction::MyTiles),
				Style::Action,
			));
		}
	}
	c.entity(side).add_children(&items);
	let right = pool(c, font, s, width, lib);
	split(c, width, side, right)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn substitutions_preserve_order_and_never_mutate_the_preview() -> Result<(), String> {
		let rules = RuleSet::pattern_maker();
		let [pool, _] = crate::deck::starter_decks(&rules, [802, 144]);
		let slots = lineup::Library::default().resolved(&rules, &pool, &[])?;
		let edit = Editor { slots: slots.clone(), ..default() };
		let out = usize::from(slots[3]);
		let mut valid = 0;
		let mut blocked = 0;
		for i in 0..pool.len() {
			if i == out {
				continue;
			}
			let mut expected = slots.clone();
			expected[3] = i as u8;
			let preview = edit.propose(Manage::Replace(out, i), &rules, &pool);
			if lineup::validate(&rules, &pool, &expected).is_ok() {
				assert_eq!(preview?, expected);
				valid += 1;
			} else {
				assert!(preview.is_err());
				if !slots.contains(&(i as u8)) {
					blocked += 1;
				}
			}
		}
		assert!(valid > 0 && blocked > 0);
		assert!(edit.propose(Manage::Replace(out, 256), &rules, &pool).is_err());
		assert_eq!(edit.slots, slots);
		Ok(())
	}

	#[test]
	fn inspect_and_back_preserve_both_selection_and_page() {
		let mut b =
			Browser { editor: Some(Editor { slots: vec![2, 7], ..default() }), ..default() };
		b.apply(Action::Scope(Scope::Available));
		b.apply(Action::Page(2));
		b.apply(Action::Show(Panel::Details(8)));
		let ShellBtn::Browse(back) = b.back() else { panic!("expected gallery") };
		b.apply(back);
		assert!(b.panel == Panel::Gallery && b.scope == Scope::Available);
		assert_eq!(b.page, 2);
		assert_eq!(b.editor.as_ref().unwrap().slots, vec![2, 7]);
		b.apply(Action::Tab(Tab::Collection));
		assert!(b.editor.is_none() && b.page == 0 && b.scope == Scope::All);
	}

	#[test]
	fn additions_must_leave_a_legal_eleven() -> Result<(), String> {
		let rules = RuleSet::pattern_maker();
		let [pool, _] = crate::deck::starter_decks(&rules, [64, 32]);
		let slots = lineup::Library::default().resolved(&rules, &pool, &[])?;
		let mut e = Editor::default();
		for &k in &slots {
			e.slots = e.propose(Manage::Toggle(k.into()), &rules, &pool)?;
		}
		assert_eq!(e.slots, slots);
		let extra = (0..pool.len()).find(|&k| !slots.contains(&(k as u8))).unwrap();
		assert!(e.propose(Manage::Toggle(extra), &rules, &pool).is_err());
		let last = usize::from(*slots.last().unwrap());
		e.slots = e.propose(Manage::Toggle(last), &rules, &pool)?;
		assert_eq!(e.propose(Manage::Toggle(last), &rules, &pool)?, slots);
		Ok(())
	}
	#[test]
	fn settings_cache_distinct_rims_and_invalidate_the_deck_on_change() {
		let mut images = Assets::<Image>::default();
		let mut library = Library::default();
		let sample = Library::sample();
		for characters in [true, false] {
			library.prepare_rim_choices(characters, &mut images);
			let pixels = |style| {
				let thumbnail = &library.faces[&(sample, characters, style)];
				images.get(thumbnail.large.id()).unwrap().data.as_deref().unwrap()
			};
			assert!(pixels(RimStyle::Nested) != pixels(RimStyle::Split));
		}
		assert_eq!(library.faces.len(), 4);
		library.account = Some(apa_kan_account::AccountId::from_bytes([1; 32]));
		library.set_rim_style(RimStyle::Nested);
		assert!(library.account.is_some());
		library.set_rim_style(RimStyle::Split);
		assert!(library.account.is_none());
	}
}
