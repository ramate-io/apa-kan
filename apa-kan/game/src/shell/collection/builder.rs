//! The editor operates on physical collection slots. Only Save changes the active deck.
use super::*;
use crate::deck::{self, BENCH_SIZE, RING_TYPE_CAP};
use crate::game::TileColor;
use crate::ui::ui_text_font;

const IVORY: Color = Color::srgb_u8(255, 254, 248);
const SAGE: Color = Color::srgb_u8(237, 241, 229);
const PINE: Color = Color::srgb_u8(13, 61, 55);
fn show(p: Panel) -> ShellBtn {
	ShellBtn::Browse(Action::Show(p))
}
fn row() -> Node {
	Node {
		width: percent(100),
		flex_shrink: 0.,
		align_items: AlignItems::Center,
		justify_content: JustifyContent::SpaceBetween,
		column_gap: px(6),
		..default()
	}
}
fn surface(c: &mut Commands, color: Color, pad: f32, gap: f32) -> Entity {
	c.spawn((
		Node {
			border_radius: BorderRadius::all(px(16)),
			padding: UiRect::all(px(pad)),
			border: UiRect::all(px(1)),
			..column(gap)
		},
		BackgroundColor(color),
		BorderColor::all(RULE),
	))
	.id()
}
fn label(c: &mut Commands, f: &UiFont, text: &str, size: f32, color: Color) -> Entity {
	c.spawn((
		Text::new(text),
		ui_text_font(f, size),
		TextColor(color),
		TextLayout::justify(Justify::Center),
	))
	.id()
}
fn stat(c: &mut Commands, f: &UiFont, key: &str, value: &str) -> Entity {
	let a = label(c, f, key, 15., MUTED);
	let b = label(c, f, value, 15., INK);
	c.spawn(row()).add_children(&[a, b]).id()
}
fn hand(lib: &Library, slots: &[u8]) -> Vec<Tile> {
	slots.iter().map(|&k| lib.tiles[usize::from(k)].tile).collect()
}
fn totals(lib: &Library, e: &Editor) -> String {
	let tiles = hand(lib, &e.slots);
	format!(
		"{}/{BENCH_SIZE} tiles  ·  {}/{} pts  ·  {}/{} move",
		e.slots.len(),
		deck::bench_cost(&tiles),
		lib.rules.bench_ring_cap,
		deck::movement_sum(&tiles),
		lib.rules.bench_movement_cap
	)
}
fn steps(t: Tile) -> String {
	format!("{} step{}", t.dots, if t.dots == 1 { "" } else { "s" })
}
fn points(t: Tile) -> String {
	format!("{} pt{}", t.cost(), if t.cost() == 1 { "" } else { "s" })
}
pub(super) fn summary(t: Tile) -> String {
	format!("{}   ·   {}", points(t), steps(t))
}

pub(in crate::shell) fn editor_header(
	c: &mut Commands,
	f: &UiFont,
	header: Entity,
	b: &Browser,
	mobile: bool,
) {
	let e = b.editor.as_ref().unwrap();
	if !mobile {
		let mark = rosette(c, 41.);
		let brand = heading(c, f, "Ododo", 35.);
		c.entity(header).add_children(&[mark, brand]);
	}
	let main = b.panel == Panel::Gallery;
	let back = button(c, f, if main { "Cancel" } else { "‹ Back" }, b.back(), Style::Link);
	let name = match b.panel {
		Panel::Details(_) => "Tile details",
		Panel::Swap { .. } => "Swap tile",
		Panel::Review => "Your deck",
		_ => &e.name,
	};
	let title = heading(c, f, name, if mobile { 19. } else { 26. });
	c.entity(title).insert((
		Node { flex_grow: 1., min_width: px(0), overflow: Overflow::clip(), ..default() },
		TextLayout::no_wrap(),
	));
	c.entity(header).add_children(&[back, title]);
	if main || b.panel == Panel::Review {
		let slot = c
			.spawn(Node { width: px(if mobile { 105 } else { 151 }), flex_shrink: 0., ..default() })
			.id();
		let save = button(
			c,
			f,
			if mobile { "Save" } else { "Save and use" },
			ShellBtn::Manage(Manage::Save),
			Style::Primary,
		);
		c.entity(slot).add_child(save);
		c.entity(header).add_child(slot);
	}
}

pub(in crate::shell) fn review_bar(
	c: &mut Commands,
	f: &UiFont,
	b: &Browser,
	lib: &Library,
) -> Option<Entity> {
	let e = b.editor.as_ref()?;
	if b.panel != Panel::Gallery {
		return None;
	}
	let bar = c
		.spawn((
			Node { height: px(68), padding: UiRect::horizontal(percent(5)), ..row() },
			BackgroundColor(PINE),
		))
		.id();
	let totals = label(c, f, &totals(lib, e), 15., PAPER);
	let open = button(c, f, "Review ›", show(Panel::Review), Style::Link);
	c.entity(bar).add_children(&[totals, open]);
	Some(bar)
}

pub(super) fn view(
	c: &mut Commands,
	f: &UiFont,
	b: &Browser,
	e: &Editor,
	lib: &Library,
	w: f32,
) -> Entity {
	let root = c.spawn(column(10.)).id();
	if !b.message.is_empty() {
		let warning = copy(c, f, &b.message, RUST);
		c.entity(root).add_child(warning);
	}
	let body = match b.panel {
		Panel::Gallery => gallery_view(c, f, b, e, lib, w),
		Panel::Review => roster(c, f, e, lib, true),
		Panel::Details(i) => detail(c, f, b, lib, w, i),
		Panel::Swap { fixed, taking_out, choice } => {
			swap(c, f, e, lib, w, (fixed, taking_out, choice))
		}
	};
	c.entity(root).add_child(body);
	root
}

fn visible(lib: &Library, e: &Editor, scope: Scope) -> Vec<usize> {
	(0..lib.tiles.len())
		.filter(|&i| match scope {
			Scope::All => true,
			Scope::Selected => e.slots.contains(&(i as u8)),
			Scope::Available => !e.slots.contains(&(i as u8)),
		})
		.collect()
}

fn gallery_view(
	c: &mut Commands,
	f: &UiFont,
	b: &Browser,
	e: &Editor,
	lib: &Library,
	w: f32,
) -> Entity {
	let wide = w >= 760.;
	let left = if wide { (w * 0.66).floor() } else { w };
	let gallery = c.spawn(Node { width: px(left), ..column(8.) }).id();
	let top = c.spawn(row()).id();
	let title = heading(c, f, "Collection", if wide { 40. } else { 28. });
	let count = caption(c, f, &format!("{} tiles", lib.tiles.len()));
	c.entity(top).add_children(&[title, count]);
	if !wide && w >= MOBILE_WIDTH * 0.85 {
		let review = button(c, f, "Review ›", show(Panel::Review), Style::Link);
		c.entity(top).add_child(review);
	}
	let filter = |s| (ShellBtn::Browse(Action::Scope(s)), b.scope == s);
	let opts = [
		("All tiles".into(), Scope::All),
		(format!("In deck · {}", e.slots.len()), Scope::Selected),
		(format!("Available · {}", lib.tiles.len() - e.slots.len()), Scope::Available),
	];
	let opts = opts
		.iter()
		.map(|(name, s)| {
			let (a, on) = filter(*s);
			(name.as_str(), a, on)
		})
		.collect::<Vec<_>>();
	let filters = tabs(c, f, &opts);
	let cols = if left < 510. { 2 } else { 3 };
	let capacity = cols * 2;
	let items = visible(lib, e, b.scope);
	let pages = items.len().div_ceil(capacity).max(1);
	let page = b.page.min(pages - 1);
	let cell = ((left - 10. * (cols - 1) as f32) / cols as f32).floor();
	let grid = c
		.spawn(Node {
			flex_wrap: FlexWrap::Wrap,
			row_gap: px(10),
			column_gap: px(10),
			width: percent(100),
			flex_shrink: 0.,
			..default()
		})
		.id();
	for &i in items.iter().skip(page * capacity).take(capacity) {
		let card = tile_card(c, f, e, lib, cell, i);
		c.entity(grid).add_child(card);
	}
	if items.is_empty() {
		let hint = copy(c, f, "Choose All tiles to add your first tile.", MUTED);
		c.entity(grid).add_child(hint);
	}
	let pages = if pages > 1 {
		paged(c, f, grid, page, pages, |p| ShellBtn::Browse(Action::Page(p)))
	} else {
		grid
	};
	c.entity(gallery).add_children(&[top, filters, pages]);
	if !wide {
		return gallery;
	}
	let side = c.spawn(Node { width: px(w - left - 24.), ..column(0.) }).id();
	let list = roster(c, f, e, lib, false);
	c.entity(side).add_child(list);
	c.spawn(Node { align_items: AlignItems::Start, ..row() })
		.add_children(&[gallery, side])
		.id()
}

fn tile_card(
	c: &mut Commands,
	f: &UiFont,
	e: &Editor,
	lib: &Library,
	cell: f32,
	i: usize,
) -> Entity {
	let entry = &lib.tiles[i];
	let selected = e.slots.contains(&(i as u8));
	let normal = if selected { WASH } else { IVORY };
	let card = c
		.spawn((
			Node {
				width: px(cell),
				border_radius: BorderRadius::all(px(16)),
				border: UiRect::all(px(1)),
				overflow: Overflow::clip(),
				..column(0.)
			},
			BorderColor::all(if selected { TEAL } else { RULE }),
			BackgroundColor(normal),
		))
		.id();
	let paint = Paint { normal, hover: SAGE };
	let inspect = c
		.spawn((
			Button,
			Name::new(format!("Inspect {} {}", i, entry.name)),
			show(Panel::Details(i)),
			Node {
				align_items: AlignItems::Center,
				padding: UiRect::vertical(px(9)),
				border_radius: BorderRadius::top(px(15)),
				..column(3.)
			},
			paint,
			BackgroundColor(normal),
		))
		.id();
	let size = (cell * 0.61).clamp(78., 118.);
	let portrait = c
		.spawn(Node {
			height: px(size + 6.),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		})
		.id();
	let face = lib.face(c, i, if entry.tile.emblem.is_none() { size } else { size * 0.88 });
	c.entity(portrait).add_child(face);
	let meta = c.spawn(Node { align_items: AlignItems::Center, ..column(3.) }).id();
	let name = heading(c, f, &entry.name, if cell < 182. { 17. } else { 21. });
	let info = label(c, f, &summary(entry.tile), 13., MUTED);
	c.entity(meta).add_children(&[name, info]);
	c.entity(inspect).add_children(&[portrait, meta]);
	let (title, action) = if selected {
		("Remove", ShellBtn::Manage(Manage::Toggle(i)))
	} else if e.slots.len() == BENCH_SIZE {
		("Swap in", show(Panel::Swap { fixed: i, taking_out: false, choice: 0 }))
	} else {
		("+ Add", ShellBtn::Manage(Manage::Toggle(i)))
	};
	let quick = c
		.spawn((
			Button,
			action,
			Node {
				height: px(44),
				border_radius: BorderRadius::bottom(px(15)),
				border: UiRect::top(px(1)),
				justify_content: JustifyContent::Center,
				..row()
			},
			BorderColor::all(RULE),
			Paint { normal, hover: SAGE },
			BackgroundColor(normal),
		))
		.id();
	let text = label(c, f, title, 14., TEAL);
	c.entity(quick).add_child(text);
	c.entity(card).add_children(&[inspect, quick]);
	card
}

fn roster(c: &mut Commands, f: &UiFont, e: &Editor, lib: &Library, review: bool) -> Entity {
	let panel = surface(c, SAGE, if review { 14. } else { 16. }, 4.);
	let title = heading(c, f, &e.name, 26.);
	let stats = label(c, f, &totals(lib, e), 15., MUTED);
	c.entity(panel).add_children(&[title, stats]);
	#[cfg(not(target_arch = "wasm32"))]
	{
		let hint = caption(c, f, "Type to name · Backspace to erase");
		c.entity(panel).add_child(hint);
	}
	let full = e.slots.len() == BENCH_SIZE;
	for &k in &e.slots {
		let i = usize::from(k);
		let entry = &lib.tiles[i];
		let btn = if full {
			show(Panel::Swap { fixed: i, taking_out: true, choice: 0 })
		} else {
			ShellBtn::Manage(Manage::Toggle(i))
		};
		let item = c
			.spawn((
				Button,
				btn,
				Node {
					height: px(if review { 46. } else { 39. }),
					border: UiRect::top(px(1)),
					..row()
				},
				BorderColor::all(RULE),
				Paint { normal: SAGE, hover: WASH },
				BackgroundColor(SAGE),
			))
			.id();
		let face = lib.face(c, i, 30.);
		c.entity(item)
			.insert(Name::new(format!("{} slot {i}", if full { "Swap" } else { "Remove" })));
		let name = label(c, f, &entry.name, 14., INK);
		let space = c.spawn(Node { flex_grow: 1., ..default() }).id();
		let cost = label(
			c,
			f,
			&format!("{}   {}", entry.tile.cost(), if full { "Swap ›" } else { "Remove" }),
			14.,
			TEAL,
		);
		let line = c.spawn(row()).add_children(&[face, name, space, cost]).id();
		c.entity(item).add_child(line);
		c.entity(panel).add_child(item);
	}
	if review {
		let tiles = hand(lib, &e.slots);
		let colors = TileColor::ALL
			.into_iter()
			.zip(deck::color_ring_counts(&tiles))
			.map(|(col, n)| format!("{} {n}", lib.palette.name(col)))
			.collect::<Vec<_>>()
			.join("   ·   ");
		let types = deck::capped_ring_types()
			.iter()
			.map(|&kind| format!("{} {}", kind.name(), deck::type_ring_count(&tiles, kind)))
			.collect::<Vec<_>>()
			.join("   ·   ");
		for (title, counts) in [
			(format!("Per color   /   {}", lib.rules.bench_color_ring_cap), colors),
			(format!("Per special type   /   {RING_TYPE_CAP}"), types),
		] {
			let title = caption(c, f, &title);
			let info = copy(c, f, &counts, INK);
			c.entity(panel).add_children(&[title, info]);
		}
		let clear = button(c, f, "Clear deck", ShellBtn::Manage(Manage::Clear), Style::Action);
		c.entity(panel).add_child(clear);
	} else {
		let bottom = c.spawn(row()).id();
		let status = label(c, f, if full { "Ready to play" } else { "Choose 11 tiles" }, 14., TEAL);
		let review = button(c, f, "Limits ›", show(Panel::Review), Style::Link);
		c.entity(bottom).add_children(&[status, review]);
		c.entity(panel).add_child(bottom);
	}
	panel
}

fn detail(c: &mut Commands, f: &UiFont, b: &Browser, lib: &Library, w: f32, i: usize) -> Entity {
	let e = b.editor.as_ref().unwrap();
	let entry = &lib.tiles[i];
	let t = entry.tile;
	let items = visible(lib, e, b.scope);
	let index = items.iter().position(|&k| k == i).unwrap_or(0);
	let n = items.len();
	let wide = w >= 810.;
	let d = if wide { (w * 0.21).min(248.) } else { (w * 0.44).min(180.) };
	let stage = c
		.spawn((
			Node {
				height: px(if wide { d * 2.15 } else { d + 120. }),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				border_radius: BorderRadius::all(px(20)),
				overflow: Overflow::clip(),
				..column(0.)
			},
			BackgroundColor(PINE),
		))
		.id();
	let prev = show(Panel::Details(items[(index + n - 1) % n]));
	let next = show(Panel::Details(items[(index + 1) % n]));
	c.entity(stage).insert(SwipePages { previous: prev, next });
	for k in 0..12 {
		let angle = std::f32::consts::TAU * k as f32 / 12.;
		let diameter = d * 1.12;
		let ring = c
			.spawn((
				Node {
					position_type: PositionType::Absolute,
					width: px(diameter),
					height: px(diameter),
					margin: UiRect {
						left: px(d * 0.65 * angle.cos()),
						top: px(d * 0.65 * angle.sin()),
						..default()
					},
					border: UiRect::all(px(1)),
					border_radius: BorderRadius::MAX,
					..default()
				},
				BorderColor::all(GOLD.with_alpha(0.18)),
			))
			.id();
		c.entity(stage).add_child(ring);
	}
	let order = label(c, f, &format!("{}   /   {n}", index + 1), 14., GOLD);
	c.entity(order).insert(Node {
		position_type: PositionType::Absolute,
		right: px(17),
		top: px(13),
		..default()
	});
	let portrait = c.spawn(Node { padding: UiRect::horizontal(px(10)), ..row() }).id();
	let arrow = |c: &mut Commands, s: &str, btn| {
		let text = label(c, f, s, 28., PAPER);
		c.spawn((
			Button,
			btn,
			Node {
				width: px(44),
				height: px(44),
				border_radius: BorderRadius::MAX,
				border: UiRect::all(px(1)),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				..default()
			},
			BorderColor::all(PAPER.with_alpha(0.45)),
			Paint { normal: PINE, hover: TEAL },
			BackgroundColor(PINE),
		))
		.add_child(text)
		.id()
	};
	let left = arrow(c, "‹", prev);
	let face = lib.face(c, i, if t.emblem.is_none() { d } else { d * 0.87 });
	let right = arrow(c, "›", next);
	c.entity(portrait).add_children(&[left, face, right]);
	c.entity(stage).add_children(&[order, portrait]);
	if n > 1 {
		let strip = c
			.spawn(Node {
				position_type: PositionType::Absolute,
				bottom: px(if wide { 18 } else { 8 }),
				column_gap: px(if wide { 10 } else { 3 }),
				align_items: AlignItems::Center,
				..default()
			})
			.id();
		let count = n.min(5);
		for pos in 0..count {
			let k = items[(index + n + pos - count / 2) % n];
			let size = if wide { 52. } else { 44. };
			let item = c
				.spawn((
					Button,
					show(Panel::Details(k)),
					Name::new(format!("View {}", lib.tiles[k].name)),
					Node {
						width: px(size),
						height: px(size),
						border_radius: BorderRadius::MAX,
						border: UiRect::all(px(2)),
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						..default()
					},
					BorderColor::all(if k == i { GOLD } else { PINE }),
					BackgroundColor(PINE),
				))
				.id();
			let face = lib.face(c, k, size - if k == i { 10. } else { 16. });
			c.entity(item).add_child(face);
			c.entity(strip).add_child(item);
		}
		c.entity(stage).add_child(strip);
	}
	let info = c
		.spawn(Node {
			justify_content: JustifyContent::Center,
			..column(if wide { 20. } else { 10. })
		})
		.id();
	let owned = lib
		.owned
		.iter()
		.find(|x| x.slot as usize == i)
		.map(|x| format!("   /   #{}", x.instance_id))
		.unwrap_or_default();
	let cost = caption(
		c,
		f,
		&format!(
			"{} ring{}   /   {}{owned}",
			t.n_rings,
			if t.n_rings == 1 { "" } else { "s" },
			points(t)
		),
	);
	let title = heading(c, f, &entry.name, if wide { 46. } else { 32. });
	let rings = t
		.ring_colors()
		.iter()
		.enumerate()
		.map(|(j, &color)| format!("{} {}", lib.palette.name(color), t.ring_type_at(j).name()))
		.collect::<Vec<_>>()
		.join("   ·   ");
	let rings = copy(c, f, &rings, INK);
	let movement = stat(c, f, "Movement", &steps(t));
	let mark = stat(
		c,
		f,
		"Mark",
		&format!("{} {}{}", t.dots, t.capture.name(), if t.dots == 1 { "" } else { "s" }),
	);
	let emblem =
		stat(c, f, "Emblem", if t.emblem.is_none() { "None" } else { t.emblem.display_name() });
	let stats = copy(c, f, &totals(lib, e), MUTED);
	c.entity(info)
		.add_children(&[cost, title, rings, movement, mark, emblem, stats]);
	let selected = e.slots.contains(&(i as u8));
	if !selected && e.slots.len() == BENCH_SIZE {
		let swap = button(
			c,
			f,
			"Swap into deck",
			show(Panel::Swap { fixed: i, taking_out: false, choice: 0 }),
			Style::Primary,
		);
		c.entity(info).add_child(swap);
	} else {
		let action = Manage::Toggle(i);
		let pool = lib.tiles.iter().map(|x| x.tile).collect::<Vec<_>>();
		let control = match e.propose(action, &lib.rules, &pool) {
			Ok(_) => button(
				c,
				f,
				if selected { "Remove from deck" } else { "Add to deck" },
				ShellBtn::Manage(action),
				Style::Primary,
			),
			Err(msg) => copy(c, f, &format!("Cannot add this tile. {msg}"), RUST),
		};
		c.entity(info).add_child(control);
		if selected && e.slots.len() == BENCH_SIZE {
			let swap = button(
				c,
				f,
				"Replace this tile",
				show(Panel::Swap { fixed: i, taking_out: true, choice: 0 }),
				Style::Action,
			);
			c.entity(info).add_child(swap);
		}
	}
	if wide {
		split(c, w, stage, info)
	} else {
		c.spawn(column(14.)).add_children(&[stage, info]).id()
	}
}

fn swap(
	c: &mut Commands,
	f: &UiFont,
	e: &Editor,
	lib: &Library,
	w: f32,
	(fixed, taking_out, choice): (usize, bool, usize),
) -> Entity {
	let wide = w >= 810.;
	let candidates = visible(lib, e, if taking_out { Scope::Available } else { Scope::Selected });
	let pool = lib.tiles.iter().map(|x| x.tile).collect::<Vec<_>>();
	let pair = |other| if taking_out { (fixed, other) } else { (other, fixed) };
	let select = |choice| show(Panel::Swap { fixed, taking_out, choice });
	let (out, incoming) = pair(candidates[choice]);
	let new = lib.tiles[incoming].tile;
	let action = Manage::Replace(out, incoming);
	let proposal = e.propose(action, &lib.rules, &pool);
	let preview = surface(c, IVORY, if wide { 22. } else { 12. }, if wide { 14. } else { 7. });
	let title = heading(c, f, &e.name, 22.);
	let portraits = c.spawn(row()).id();
	for (tag, i) in [("Out", out), ("In", incoming)] {
		let part = c
			.spawn(Node { width: percent(48), align_items: AlignItems::Center, ..column(3.) })
			.id();
		let direction = caption(c, f, tag);
		let face = lib.face(c, i, if wide { 122. } else { 84. });
		let name = heading(c, f, &lib.tiles[i].name, if wide { 22. } else { 17. });
		let cost = label(c, f, &points(lib.tiles[i].tile), 14., MUTED);
		c.entity(part).add_children(&[direction, face, name, cost]);
		c.entity(portraits).add_child(part);
	}
	let before = hand(lib, &e.slots);
	let after = e
		.slots
		.iter()
		.map(|&k| if k as usize == out { new } else { pool[k as usize] })
		.collect::<Vec<_>>();
	let cost = stat(
		c,
		f,
		"Deck cost",
		&format!(
			"{}   ›   {} / {}",
			deck::bench_cost(&before),
			deck::bench_cost(&after),
			lib.rules.bench_ring_cap
		),
	);
	let movement = stat(
		c,
		f,
		"Movement",
		&format!(
			"{}   ›   {} / {}",
			deck::movement_sum(&before),
			deck::movement_sum(&after),
			lib.rules.bench_movement_cap
		),
	);
	c.entity(preview).add_children(&[title, portraits, cost, movement]);
	for ((col, a), b) in TileColor::ALL
		.into_iter()
		.zip(deck::color_ring_counts(&before))
		.zip(deck::color_ring_counts(&after))
	{
		if a != b {
			let change = stat(
				c,
				f,
				lib.palette.name(col),
				&format!("{a}   ›   {b} / {}", lib.rules.bench_color_ring_cap),
			);
			c.entity(preview).add_child(change);
		}
	}
	for &kind in deck::capped_ring_types() {
		let a = deck::type_ring_count(&before, kind);
		let b = deck::type_ring_count(&after, kind);
		if a != b {
			let change = stat(c, f, kind.name(), &format!("{a}   ›   {b} / {RING_TYPE_CAP}"));
			c.entity(preview).add_child(change);
		}
	}
	let confirm = match proposal {
		Ok(_) => button(c, f, "Confirm swap", ShellBtn::Manage(action), Style::Primary),
		Err(reason) => copy(c, f, &format!("Over limit · {reason}. Pick another tile."), RUST),
	};
	c.entity(preview).add_child(confirm);
	let list = c.spawn(column(4.)).id();
	let title = caption(
		c,
		f,
		if taking_out { "Choose a replacement" } else { "Choose a tile to take out" },
	);
	c.entity(list).add_child(title);
	let capacity = if wide { 6 } else { 3 };
	let page = choice / capacity;
	for (j, &k) in candidates.iter().enumerate().skip(page * capacity).take(capacity) {
		let active = choice == j;
		let t = pool[k];
		let normal = if active { WASH } else { PAPER };
		let line = c
			.spawn((
				Button,
				select(j),
				Node {
					border_radius: BorderRadius::all(px(10)),
					padding: UiRect::all(px(7)),
					border: UiRect::all(px(1)),
					..row()
				},
				Paint { normal, hover: SAGE },
				BackgroundColor(normal),
				BorderColor::all(if active { TEAL } else { RULE }),
			))
			.id();
		let face = lib.face(c, k, if wide { 53. } else { 37. });
		let name = heading(c, f, &lib.tiles[k].name, if wide { 21. } else { 16. });
		let desc = label(c, f, &summary(t), 13., MUTED);
		c.entity(line).add_children(&[face, name, desc]);
		c.entity(list).add_child(line);
	}
	let options =
		paged(c, f, list, page, candidates.len().div_ceil(capacity), |p| select(p * capacity));
	if wide {
		split(c, w, options, preview)
	} else {
		c.spawn(column(6.)).add_children(&[preview, options]).id()
	}
}
