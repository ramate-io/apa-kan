//! Menu pages share the match palette, rosette, typography, and roomy controls.

use super::*;
use crate::ui::{ui_text_font, ui_title_font};
use bevy::text::{LetterSpacing, LineBreak};

pub(super) const MOBILE_WIDTH: f32 = 740.;
pub(super) const MOBILE_HEADER: f32 = 56.;
pub(super) const HEADER: f32 = 80.;
pub(super) fn content_width(w: f32) -> f32 {
	(w * if w < MOBILE_WIDTH { 0.90 } else { 0.85 }).min(1220.)
}

pub(super) const PAPER: Color = Color::srgb_u8(250, 248, 239);
pub(super) const INK: Color = Color::srgb_u8(20, 46, 43);
pub(super) const MUTED: Color = Color::srgb_u8(58, 84, 78);
pub(super) const TEAL: Color = Color::srgb_u8(6, 99, 87);
pub(super) const WASH: Color = Color::srgb_u8(226, 237, 227);
pub(super) const RULE: Color = Color::srgb_u8(193, 208, 199);
pub(super) const RUST: Color = Color::srgb_u8(147, 68, 26);
pub(super) const GOLD: Color = Color::srgb_u8(255, 207, 112);

/// Eight circles meeting at the center. At illustration size include the
/// intersections, with one emphasized petal to suggest the path of a move.
pub(crate) fn rosette(commands: &mut Commands, size: f32) -> Entity {
	let mark = size < 100.0;
	let center = Vec2::splat(size / 2.0);
	let r = size * 0.245;
	let root = commands
		.spawn(Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() })
		.id();
	let mut disc = |pos: Vec2, rad: f32, fill: Color, line: Color, weight: f32| {
		let p = center + pos - Vec2::splat(rad);
		let circle = commands
			.spawn((
				Node {
					position_type: PositionType::Absolute,
					left: px(p.x),
					top: px(p.y),
					width: px(2.0 * rad),
					height: px(2.0 * rad),
					border_radius: BorderRadius::MAX,
					border: UiRect::all(px(weight)),
					..default()
				},
				BackgroundColor(fill),
				BorderColor::all(line),
			))
			.id();
		commands.entity(root).add_child(circle);
	};
	let unit = |i: f32| Vec2::from_angle(i * std::f32::consts::FRAC_PI_4);
	for i in 0..8 {
		let accent = i == 7 && !mark;
		disc(
			unit(i as f32 + 0.5) * r,
			r,
			Color::NONE,
			if mark {
				TEAL
			} else if accent {
				INK
			} else {
				RULE
			},
			if mark {
				1.35
			} else if accent {
				size * 0.007
			} else {
				(size * 0.004).max(1.2)
			},
		);
	}
	if !mark {
		for i in 0..8 {
			let axis = unit(i as f32);
			for p in [
				axis * r * 0.765367,
				axis * r * 1.847759,
				unit(i as f32 + 0.5) * r * std::f32::consts::SQRT_2,
			] {
				let highlighted = ((p - unit(7.5) * r).length() - r).abs() < 0.01;
				if highlighted {
					let gold = p.y.abs() > r * 1.1;
					disc(
						p,
						r * 0.148,
						if gold { GOLD } else { TEAL },
						if gold { RUST } else { TEAL },
						(size * 0.004).max(1.0),
					);
				} else {
					disc(
						p,
						r * 0.061,
						PAPER,
						Color::srgb_u8(129, 159, 149),
						(size * 0.004).max(1.2),
					);
				}
			}
		}
	}
	disc(Vec2::ZERO, r * 0.21, INK, INK, 0.0);
	if !mark {
		disc(Vec2::ZERO, r * 0.078, PAPER, PAPER, 0.0);
	}
	root
}

#[derive(Clone, Copy)]
pub(super) enum Style {
	Primary,
	Choice(bool),
	Action,
	Link,
}

#[derive(Component)]
pub(super) struct Paint {
	pub(super) normal: Color,
	pub(super) hover: Color,
}

pub(super) fn hover(
	mut buttons: Query<(&Interaction, &Paint, &mut BackgroundColor), Changed<Interaction>>,
) {
	for (interaction, paint, mut bg) in &mut buttons {
		bg.0 = if *interaction == Interaction::None { paint.normal } else { paint.hover };
	}
}

pub(super) fn button(
	commands: &mut Commands,
	font: &UiFont,
	label: &str,
	action: ShellBtn,
	style: Style,
) -> Entity {
	let primary = matches!(style, Style::Primary);
	let choice = matches!(style, Style::Choice(_));
	let link = matches!(style, Style::Link);
	let arrow = link && matches!(label, "‹" | "›");
	let selected = matches!(style, Style::Choice(true));
	let stacked = matches!(action, ShellBtn::Rims(_) | ShellBtn::Palette(_));

	let paint = Paint {
		normal: if primary {
			TEAL
		} else if selected {
			WASH
		} else {
			PAPER
		},
		hover: if primary { INK } else { WASH },
	};
	let color = if primary {
		PAPER
	} else if link || selected {
		TEAL
	} else {
		INK
	};
	let border = if link || primary { UiRect::default() } else { UiRect::all(px(1)) };
	let row = commands
		.spawn((
			Button,
			action,
			Node {
				width: if choice || link { Val::Auto } else { percent(100) },
				flex_direction: if stacked { FlexDirection::Column } else { FlexDirection::Row },
				row_gap: px(4),
				flex_basis: if choice { px(0) } else { Val::Auto },
				flex_grow: if choice { 1.0 } else { 0.0 },
				flex_shrink: 0.0,
				min_width: px(if arrow { 44 } else { 0 }),
				min_height: px(if primary { 52 } else { 44 }),
				padding: UiRect::axes(px(if choice { 4 } else { 12 }), px(6)),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				border,
				border_radius: BorderRadius::all(px(8)),
				..default()
			},
			BorderColor::all(if selected { TEAL } else { RULE }),
			BackgroundColor(paint.normal),
			paint,
		))
		.id();
	let face = match style {
		Style::Link if arrow => ui_text_font(font, 26.),
		Style::Primary => ui_text_font(font, 17.0).with_font_weight(FontWeight::BOLD),
		_ => ui_text_font(font, if choice { 14.0 } else { 16.0 }),
	};
	let text = commands
		.spawn((Text::new(label), face, TextColor(color), TextLayout::justify(Justify::Center)))
		.id();
	commands.entity(row).add_child(text);
	row
}

pub(super) fn copy(commands: &mut Commands, font: &UiFont, text: &str, color: Color) -> Entity {
	commands
		.spawn((
			Text::new(text),
			ui_text_font(font, 16.0),
			TextColor(color),
			TextLayout::linebreak(LineBreak::WordOrCharacter),
			Node { width: percent(100), flex_shrink: 0.0, ..default() },
		))
		.id()
}

pub(super) fn caption(commands: &mut Commands, font: &UiFont, text: &str) -> Entity {
	commands
		.spawn((
			Text::new(text.to_uppercase()),
			ui_text_font(font, 13.0).with_font_weight(FontWeight::BOLD),
			LetterSpacing::Px(1.5),
			TextColor(TEAL),
		))
		.id()
}

pub(super) fn column(gap: f32) -> Node {
	Node {
		width: percent(100),
		flex_shrink: 0.0,
		flex_direction: FlexDirection::Column,
		row_gap: px(gap),
		..default()
	}
}

pub(super) fn choices(
	commands: &mut Commands,
	font: &UiFont,
	label: &str,
	options: &[(&str, ShellBtn, bool)],
) -> Entity {
	let group = commands.spawn(column(6.0)).id();
	let title = caption(commands, font, label);
	let row = commands
		.spawn(Node { column_gap: px(6), width: percent(100), ..default() })
		.id();
	for &(name, action, on) in options {
		let btn = button(commands, font, name, action, Style::Choice(on));
		commands.entity(row).add_child(btn);
	}
	commands.entity(group).add_children(&[title, row]);
	group
}

pub(super) fn heading(c: &mut Commands, font: &UiFont, text: &str, size: f32) -> Entity {
	c.spawn((Text::new(text), ui_title_font(font, size), TextColor(INK), LetterSpacing::Px(-0.6)))
		.id()
}

pub(super) fn tabs(c: &mut Commands, font: &UiFont, options: &[(&str, ShellBtn, bool)]) -> Entity {
	let row = c
		.spawn((
			Node {
				width: percent(100),
				flex_shrink: 0.,
				flex_wrap: FlexWrap::Wrap,
				column_gap: px(if options.len() > 3 { 9 } else { 16 }),
				border: UiRect::bottom(px(1)),
				..default()
			},
			BorderColor::all(RULE),
		))
		.id();
	for &(label, btn, active) in options {
		let tab = nav_button(c, font, label, btn, active, 14., 48.);
		c.entity(row).add_child(tab);
	}
	row
}

pub(super) fn icon(
	c: &mut Commands,
	assets: &AssetServer,
	index: usize,
	d: f32,
	ink: Color,
) -> Entity {
	let origin = Vec2::new(72. * index as f32, 0.);
	c.spawn((
		ImageNode {
			image: assets.load("embedded://menu-icons.png"),
			rect: Some(Rect::from_corners(origin, origin + Vec2::splat(72.))),
			color: ink,
			..default()
		},
		Node { width: px(d), height: px(d), flex_shrink: 0., ..default() },
	))
	.id()
}
fn nav_button(
	c: &mut Commands,
	font: &UiFont,
	label: &str,
	btn: ShellBtn,
	active: bool,
	size: f32,
	height: f32,
) -> Entity {
	let paint = Paint { normal: PAPER, hover: WASH };
	let item = c
		.spawn((
			Button,
			btn,
			Node {
				height: px(height),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				padding: UiRect::horizontal(px(2)),
				border: UiRect::bottom(px(3)),
				..default()
			},
			BorderColor::all(if active { TEAL } else { PAPER }),
			BackgroundColor(PAPER),
			paint,
		))
		.id();
	let text = c
		.spawn((
			Text::new(label),
			ui_text_font(font, size).with_font_weight(if active {
				FontWeight::BOLD
			} else {
				FontWeight::NORMAL
			}),
			TextColor(if active { TEAL } else { INK }),
		))
		.id();
	c.entity(item).add_child(text);
	item
}

pub(super) fn split(c: &mut Commands, width: f32, a: Entity, b: Entity) -> Entity {
	let wide = width >= 810.;
	let section = c
		.spawn(Node {
			flex_direction: if wide { FlexDirection::Row } else { FlexDirection::Column },
			..column(0.)
		})
		.id();
	for (i, content) in [a, b].into_iter().enumerate() {
		let separator = if i == 0 {
			UiRect::default()
		} else if wide {
			UiRect::left(px(1))
		} else {
			UiRect::top(px(1))
		};
		let padding = if wide && i == 0 {
			UiRect::right(px(width * 0.047))
		} else if wide {
			UiRect::left(px(width * 0.047))
		} else if i == 0 {
			UiRect::bottom(px(24))
		} else {
			UiRect::top(px(20))
		};
		let side = c
			.spawn((
				Node {
					width: if wide { percent(50) } else { percent(100) },
					border: separator,
					padding,
					..column(0.)
				},
				BorderColor::all(RULE),
			))
			.id();
		c.entity(side).add_child(content);
		c.entity(section).add_child(side);
	}
	section
}

fn rim_choices(
	c: &mut Commands,
	font: &UiFont,
	library: &collection::Library,
	selected: RimStyle,
) -> Entity {
	let group = c.spawn(column(6.)).id();
	let title = caption(c, font, "Rim style");
	let row = c.spawn(Node { column_gap: px(6), width: percent(100), ..default() }).id();
	for (name, style) in [("Nested bands", RimStyle::Nested), ("Split rims", RimStyle::Split)] {
		let btn = button(c, font, name, ShellBtn::Rims(style), Style::Choice(selected == style));
		let image = library.rim_preview(c, style);
		c.entity(btn).insert_child(0, image);
		c.entity(row).add_child(btn);
	}
	c.entity(group).add_children(&[title, row]);
	group
}

fn palette_choices(c: &mut Commands, font: &UiFont, selected: RingPalette) -> Entity {
	let group = c.spawn(column(6.)).id();
	let title = caption(c, font, "Ring palette");
	c.entity(group).add_child(title);
	for pair in RingPalette::ALL.chunks(2) {
		let row = c.spawn(Node { column_gap: px(6), width: percent(100), ..default() }).id();
		for &palette in pair {
			let btn = button(
				c,
				font,
				palette.label(),
				ShellBtn::Palette(palette),
				Style::Choice(selected == palette),
			);
			let samples = c.spawn(Node { column_gap: px(4), ..default() }).id();
			for color in crate::game::TileColor::ALL {
				let [r, g, b] = palette.rgb(color);
				let swatch = c
					.spawn((
						Node {
							width: px(13),
							height: px(13),
							border_radius: BorderRadius::MAX,
							..default()
						},
						BackgroundColor(Color::srgb_u8(r, g, b)),
					))
					.id();
				c.entity(samples).add_child(swatch);
			}
			c.entity(btn).add_child(samples);
			c.entity(row).add_child(btn);
		}
		c.entity(group).add_child(row);
	}
	group
}

fn settings(
	c: &mut Commands,
	font: &UiFont,
	shell: &ShellState,
	host: &HostConfig,
	prefs: &Preferences,
	library: &collection::Library,
	width: f32,
) -> Entity {
	let left = c.spawn(column(16.)).id();
	let right = c.spawn(column(14.)).id();
	let direct = crate::remote::direct_enabled();
	let display = "Hold or double-click a tile in play to inspect it.";
	let privacy =
		"Both players must opt in to direct previews. Your opponent may learn your IP address.";
	let items = [
		choices(
			c,
			font,
			"Tile display",
			&[
				("Characters", ShellBtn::Characters(true), prefs.characters),
				("Minimal", ShellBtn::Characters(false), !prefs.characters),
			],
		),
		rim_choices(c, font, library, prefs.rim_style),
		palette_choices(c, font, prefs.palette),
		copy(c, font, display, MUTED),
		choices(
			c,
			font,
			"New online games",
			&[
				("Server only", ShellBtn::Direct(false), !direct),
				("Direct previews", ShellBtn::Direct(true), direct),
			],
		),
		copy(c, font, privacy, MUTED),
		caption(c, font, "Divisions"),
		copy(c, font, &shell.ladder.summary(), INK),
		button(c, font, "Open license in a new tab", ShellBtn::OpenLegal, Style::Link),
	];
	c.entity(left).add_children(&items);
	let mut account = vec![
		heading(c, font, "Account", 32.),
		copy(c, font, &crate::keyguard::status_line(), MUTED),
	];
	for (action, label) in account_buttons() {
		account.push(button(c, font, label, action, Style::Action));
	}
	account.push(caption(c, font, "Connection"));
	account.push(copy(c, font, &host.summary(), MUTED));
	c.entity(right).add_children(&account);
	let root = c.spawn(column(26.)).id();
	let title = heading(c, font, "Settings", if width >= 810. { 56. } else { 39. });
	let panels = split(c, width, left, right);
	c.entity(root).add_children(&[title, panels]);
	root
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build(
	c: &mut Commands,
	shell: &ShellState,
	host: &HostConfig,
	font: &UiFont,
	prefs: &Preferences,
	size: Vec2,
	offset: Vec2,
	assets: &AssetServer,
	library: &collection::Library,
) {
	let mobile = size.x < MOBILE_WIDTH;
	let width = content_width(size.x);
	let frame = c
		.spawn((Frame, BackgroundColor(PAPER), Node { height: percent(100), ..column(0.) }))
		.id();
	let header = c
		.spawn((
			Node {
				width: percent(100),
				height: px(if mobile { MOBILE_HEADER } else { HEADER }),
				flex_shrink: 0.,
				padding: UiRect::horizontal(px(size.x * 0.05)),
				align_items: AlignItems::Center,
				column_gap: px(12),
				border: UiRect::bottom(px(1)),
				..default()
			},
			BorderColor::all(RULE),
		))
		.id();
	let editing = shell.page == ShellPage::Tiles && shell.collection.editing();
	let footer = if editing {
		collection::editor_header(c, font, header, &shell.collection, mobile);
		if mobile {
			collection::review_bar(c, font, &shell.collection, library)
		} else {
			None
		}
	} else {
		let mark = rosette(c, if mobile { 31. } else { 41. });
		let brand = heading(c, font, "Ododo", if mobile { 28. } else { 35. });
		c.entity(header).add_children(&[mark, brand]);
		let nav = c
			.spawn((
				Node {
					width: if mobile { percent(100) } else { Val::Auto },
					justify_content: if mobile {
						JustifyContent::SpaceEvenly
					} else {
						JustifyContent::Center
					},
					column_gap: px(if mobile { 0. } else { (size.x * 0.025).min(27.) }),
					flex_grow: if mobile { 0. } else { 1. },
					flex_shrink: 0.,
					border: if mobile { UiRect::top(px(1)) } else { UiRect::default() },
					..default()
				},
				BorderColor::all(RULE),
			))
			.id();
		for (i, (name, page)) in [
			("Puzzles", ShellPage::Puzzles),
			("Head-to-Head", ShellPage::HeadToHead),
			("Tiles", ShellPage::Tiles),
			("Settings", ShellPage::Settings),
		]
		.into_iter()
		.enumerate()
		{
			let tab = nav_button(
				c,
				font,
				name,
				ShellBtn::Page(page),
				shell.page == page,
				if size.x < 360. {
					12.
				} else if mobile {
					14.
				} else {
					16.
				},
				if mobile { 56. } else { 78. },
			);
			if mobile {
				let glyph = icon(c, assets, i, 21., if shell.page == page { TEAL } else { MUTED });
				c.entity(tab)
					.insert(Node {
						height: px(62),
						flex_direction: FlexDirection::Column,
						row_gap: px(3),
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						border: UiRect::bottom(px(3)),
						..default()
					})
					.insert_children(0, &[glyph]);
			}
			c.entity(nav).add_child(tab);
		}
		if !mobile {
			c.entity(header).add_child(nav);
		} else {
			let spacer = c.spawn(Node { flex_grow: 1., ..default() }).id();
			c.entity(header).add_child(spacer);
		}
		let tutorials = button(c, font, "Tutorials", ShellBtn::Lesson(Learn::Help), Style::Link);
		c.entity(header).add_child(tutorials);
		mobile.then_some(nav)
	};
	let root = c
		.spawn((
			ShellRoot(shell.page),
			ScrollPosition(offset),
			Node {
				height: px(0),
				min_height: px(0),
				flex_grow: 1.,
				overflow: Overflow::scroll_y(),
				align_items: AlignItems::Center,
				..column(0.)
			},
		))
		.id();
	c.entity(frame).add_children(&[header, root]);
	if let Some(bar) = footer {
		c.entity(frame).add_child(bar);
	}
	let content = c
		.spawn(Node {
			width: px(width),
			padding: UiRect {
				top: px(if editing {
					if mobile {
						10.
					} else {
						22.
					}
				} else if mobile {
					21.
				} else {
					(size.y * 0.052).clamp(24., 58.)
				}),
				bottom: px(42),
				..default()
			},
			..column(16.)
		})
		.id();
	c.entity(root).add_child(content);
	if !shell.notice.is_empty() {
		let notice = copy(c, font, &shell.notice, RUST);
		c.entity(content).add_child(notice);
	}
	let view = match shell.page {
		ShellPage::Puzzles => puzzles::build(c, font, &shell.puzzles, width, assets, prefs.palette),
		ShellPage::HeadToHead if shell.review => collection::review(c, font, shell, width, library),
		ShellPage::HeadToHead => lobby::build(c, font, shell, width, library, assets),
		ShellPage::Tiles => collection::build(c, font, shell, width, library, host),
		ShellPage::Settings => settings(c, font, shell, host, prefs, library, width),
	};
	c.entity(content).add_child(view);
}
