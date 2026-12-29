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

#[derive(Clone, Copy)]
pub(super) enum Action {
	Tab(Tab),
	Inspect(usize),
	Page(usize),
	Filter(usize, usize),
}

#[derive(Clone, Default, Hash)]
pub(super) struct Browser {
	tab: Tab,
	tile: usize,
	filter: usize,
	page: usize,
}

impl Browser {
	pub(super) fn in_decks(&self) -> bool {
		self.tab == Tab::Decks
	}
	pub(super) fn in_catalog(&self) -> bool {
		self.tab == Tab::Collection
	}
	pub(super) fn apply(&mut self, a: Action) {
		match a {
			Action::Tab(t) => {
				self.tab = t;
				self.page = 0;
			}
			Action::Page(index) => self.page = index,
			Action::Inspect(i) => self.tile = i,
			Action::Filter(n, i) => {
				self.page = 0;
				self.filter = n;
				self.tile = i;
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
	let seed = if crate::identity::is_locked() {
		const KEY: &str = "ododo.offline-deck.v1";
		static OFFLINE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
		*OFFLINE.get_or_init(|| {
			crate::identity::local_get(KEY).and_then(|s| s.parse().ok()).unwrap_or_else(|| {
				let seed = rand::random::<u64>();
				crate::identity::local_set(KEY, Some(&seed.to_string()));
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
	pub(super) fn deck_name(&self) -> &'static str {
		if self.owned.is_empty() {
			"Starter deck"
		} else {
			"Online deck"
		}
	}
	pub(super) fn refresh(&mut self, rules: &RuleSet, images: &mut Assets<Image>, personal: bool) {
		let account = crate::identity::account();
		let owned = if personal { crate::remote::owned_slots() } else { vec![] };
		if self.account == Some(account) && self.owned == owned {
			return;
		}
		let [pool, _] = if owned.is_empty() {
			self.owned.clear();
			crate::deck::starter_decks(rules, saved_seeds())
		} else {
			self.owned = owned;
			apa_kan_tx::owned_decks(rules, saved_seeds(), &[self.owned.clone(), vec![]])
				.unwrap_or_else(|_| {
					self.owned.clear();
					crate::deck::starter_decks(rules, saved_seeds())
				})
		};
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
	let cols = if mobile {
		if w < 400. {
			3.
		} else {
			4.
		}
	} else if names {
		(w / 105.).floor().clamp(3., 6.)
	} else {
		(w / 74.).floor().clamp(5., 7.)
	};
	let gap = if names || mobile { 6. } else { 3. };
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
	let items = lib.tiles.iter().enumerate().filter(|(_, entry)| {
		!names || state.filter == 0 || entry.tile.n_rings as usize == state.filter
	});
	let count = items.clone().count();
	let capacity = if mobile { cols as usize * 2 } else { count.max(1) };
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
		if names {
			let text = c
				.spawn((
					Text::new(&entry.name),
					crate::ui::ui_text_font(font, if cell < 100. { 12. } else { 14. }),
					TextColor(INK),
					TextLayout::justify(Justify::Center),
				))
				.id();
			c.entity(card).add_child(text);
		}
		c.entity(panel).add_child(card);
	}
	if pages == 1 {
		return panel;
	}
	let previous = page.saturating_sub(1);
	let next = (page + 1).min(pages - 1);
	let go = |i| ShellBtn::Browse(Action::Page(i));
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
	let cost = caption(c, font, &format!("Draft cost   /   {}", t.cost()));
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
	let hint =
		"Pick seven tiles in secret, then four after the reveal. Spend up to 17 points in all.";
	items.push(copy(c, font, hint, MUTED));
	if s.opponent == OpponentKind::Ranked {
		let time = if s.clock == ClockKind::TwoPlusOne { "2 + 1" } else { "5 minutes" };
		items.push(copy(
			c,
			font,
			&format!("Rated · {time}. The clock starts after the draft. Resigning costs rating."),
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
	let title = caption(c, font, &format!("{}   /   {} tiles", lib.deck_name(), lib.tiles.len()));
	let grid = gallery(
		c,
		font,
		&s.collection,
		lib,
		if width >= 810. { width * 0.45 } else { width },
		false,
		width < 630.,
	);
	let info = description(c, font, lib, s.collection.tile, true);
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
		Tab::Decks => {
			let left = c.spawn(column(17.)).id();
			let hint = if !lib.owned.is_empty() {
				"Your swaps apply to new online games on this browser. Offline games and the Collection tab always use your original starter."
			} else {
				"These 27 tiles are yours to draft in Head-to-Head. Starter tiles cannot be traded."
			};
			let items = [
				caption(
					c,
					font,
					if lib.owned.is_empty() {
						"Saved to this account"
					} else {
						"Saved on this browser"
					},
				),
				heading(c, font, lib.deck_name(), 37.),
				copy(c, font, hint, MUTED),
				button(c, font, "Use in Head-to-Head", ShellBtn::UseStarter, Style::Primary),
			];
			c.entity(left).add_children(&items);
			#[cfg(target_arch = "wasm32")]
			if !crate::identity::is_locked() {
				let edit = button(
					c,
					font,
					"Manage owned tiles",
					ShellBtn::Account(AccountAction::MyTiles),
					Style::Action,
				);
				c.entity(left).add_child(edit);
			}
			let grid = pool(c, font, s, width, lib);
			split(c, width, left, grid)
		}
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

#[cfg(test)]
mod tests {
	use super::*;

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
