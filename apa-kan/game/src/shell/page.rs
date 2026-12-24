//! Menu pages share the match palette, rosette, typography, and roomy controls.

use super::*;
use crate::ui::{ui_text_font, ui_title_font};
use bevy::text::{LetterSpacing, LineBreak};

const PAPER: Color = Color::srgb_u8(250, 248, 239);
const INK: Color = Color::srgb_u8(20, 46, 43);
const MUTED: Color = Color::srgb_u8(70, 95, 89);
const TEAL: Color = Color::srgb_u8(7, 111, 98);
const WASH: Color = Color::srgb_u8(226, 237, 227);
const RULE: Color = Color::srgb_u8(193, 208, 199);
const RUST: Color = Color::srgb_u8(147, 68, 26);
const GOLD: Color = Color::srgb_u8(255, 207, 112);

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
enum Style {
	Primary,
	Choice(bool),
	Action,
	Link,
	Menu,
}

#[derive(Component)]
pub(super) struct Paint {
	normal: Color,
	hover: Color,
}

pub(super) fn hover(
	mut buttons: Query<(&Interaction, &Paint, &mut BackgroundColor), Changed<Interaction>>,
) {
	for (interaction, paint, mut bg) in &mut buttons {
		bg.0 = if *interaction == Interaction::None { paint.normal } else { paint.hover };
	}
}

fn button(
	commands: &mut Commands,
	font: &UiFont,
	label: &str,
	action: ShellBtn,
	style: Style,
) -> Entity {
	let menu = matches!(style, Style::Menu);
	let primary = matches!(style, Style::Primary);
	let choice = matches!(style, Style::Choice(_));
	let link = matches!(style, Style::Link);
	let selected = matches!(style, Style::Choice(true));
	let dark = primary || selected;
	let paint =
		Paint { normal: if dark { TEAL } else { PAPER }, hover: if dark { INK } else { WASH } };
	let color = if dark {
		PAPER
	} else if link {
		TEAL
	} else {
		INK
	};
	let border = if menu {
		UiRect::bottom(px(1))
	} else if link || dark {
		UiRect::default()
	} else {
		UiRect::all(px(1))
	};
	let row = commands
		.spawn((
			Button,
			action,
			Node {
				width: if choice || link { Val::Auto } else { percent(100) },
				flex_basis: if choice { px(0) } else { Val::Auto },
				flex_grow: if choice { 1.0 } else { 0.0 },
				flex_shrink: 0.0,
				min_width: px(0),
				min_height: px(if menu {
					64
				} else if primary {
					52
				} else {
					44
				}),
				padding: UiRect::axes(
					px(if choice {
						4
					} else if menu {
						2
					} else {
						12
					}),
					px(6),
				),
				align_items: AlignItems::Center,
				justify_content: if menu {
					JustifyContent::SpaceBetween
				} else {
					JustifyContent::Center
				},
				border,
				border_radius: if menu { BorderRadius::ZERO } else { BorderRadius::all(px(8)) },
				..default()
			},
			BorderColor::all(RULE),
			BackgroundColor(paint.normal),
			paint,
		))
		.id();
	let face = match style {
		Style::Menu => ui_title_font(font, 27.0),
		Style::Primary => ui_title_font(font, 22.0),
		_ => ui_text_font(font, if choice { 15.0 } else { 16.0 }),
	};
	let text = commands
		.spawn((Text::new(label), face, TextColor(color), TextLayout::justify(Justify::Center)))
		.id();
	commands.entity(row).add_child(text);
	if menu {
		let arrow = commands
			.spawn((
				Node {
					width: px(10),
					height: px(10),
					margin: UiRect::right(px(8)),
					border: UiRect { top: px(2), right: px(2), ..default() },
					..default()
				},
				UiTransform::from_rotation(Rot2::degrees(45.0)),
				BorderColor::all(TEAL),
			))
			.id();
		commands.entity(row).add_child(arrow);
	}
	row
}

fn copy(commands: &mut Commands, font: &UiFont, text: &str, color: Color) -> Entity {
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

fn caption(commands: &mut Commands, font: &UiFont, text: &str) -> Entity {
	commands
		.spawn((
			Text::new(text.to_uppercase()),
			ui_text_font(font, 13.0).with_font_weight(FontWeight::BOLD),
			LetterSpacing::Px(1.5),
			TextColor(TEAL),
		))
		.id()
}

fn column(gap: f32) -> Node {
	Node {
		width: percent(100),
		flex_shrink: 0.0,
		flex_direction: FlexDirection::Column,
		row_gap: px(gap),
		..default()
	}
}

fn choices(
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

fn lobby(commands: &mut Commands, font: &UiFont, shell: &ShellState, items: &mut Vec<Entity>) {
	let casual = shell.reward == RewardKind::Casual;
	items.push(choices(
		commands,
		font,
		"Match",
		&[
			("Casual", ShellBtn::Reward(RewardKind::Casual), casual),
			("Divisions (offline)", ShellBtn::Reward(RewardKind::Divisions), !casual),
		],
	));
	if casual {
		items.push(choices(
			commands,
			font,
			"Opponent",
			&[
				(
					"Local",
					ShellBtn::Opponent(OpponentKind::Local),
					shell.opponent == OpponentKind::Local,
				),
				("Bot", ShellBtn::Opponent(OpponentKind::Bot), shell.opponent == OpponentKind::Bot),
				(
					"Online",
					ShellBtn::Opponent(OpponentKind::Online),
					shell.opponent == OpponentKind::Online,
				),
			],
		));
		if shell.opponent == OpponentKind::Bot {
			items.push(choices(
				commands,
				font,
				"Bot strategy",
				&[
					("Greedy", ShellBtn::Bot(Actor::Greedy), shell.bot == Actor::Greedy),
					("Minimax", ShellBtn::Bot(Actor::Minimax), shell.bot == Actor::Minimax),
					("MCTS", ShellBtn::Bot(Actor::Mcts), shell.bot == Actor::Mcts),
				],
			));
		}
		if shell.opponent == OpponentKind::Online {
			items.push(choices(
				commands,
				font,
				"Benches",
				&[
					("Auto-deal", ShellBtn::ManualBench(false), !shell.manual_bench),
					("Pick 7 + 4", ShellBtn::ManualBench(true), shell.manual_bench),
				],
			));
			items.push(copy(
				commands,
				font,
				"Play copies an invite link. Picks stay hidden until both players commit.",
				MUTED,
			));
		} else {
			items.push(choices(
				commands,
				font,
				"Objective",
				&[
					("Control", ShellBtn::Capture(false), !shell.capture),
					("Capture", ShellBtn::Capture(true), shell.capture),
				],
			));
		}
	} else {
		items.push(copy(commands, font, &shell.ladder.summary(), INK));
	}
	if !casual || shell.opponent != OpponentKind::Online {
		items.push(choices(
			commands,
			font,
			"Time control",
			&[
				(
					"Unclocked",
					ShellBtn::Clock(ClockKind::Unclocked),
					shell.clock == ClockKind::Unclocked,
				),
				(
					"5-minute",
					ShellBtn::Clock(ClockKind::FiveMin),
					shell.clock == ClockKind::FiveMin,
				),
				(
					"2 + 1",
					ShellBtn::Clock(ClockKind::TwoPlusOne),
					shell.clock == ClockKind::TwoPlusOne,
				),
			],
		));
	}
	if !shell.notice.is_empty() {
		items.push(copy(commands, font, &shell.notice, RUST));
	}
	items.push(button(commands, font, "Play", ShellBtn::Play, Style::Primary));
	items.push(button(
		commands,
		font,
		if shell.show_rules { "Hide match options" } else { "Iye tiles   ·   Part-hand   +" },
		ShellBtn::Rules,
		Style::Link,
	));
	if shell.show_rules {
		items.push(choices(
			commands,
			font,
			"Tiles",
			&[
				("Iye", ShellBtn::Tile(TileKind::Iye), true),
				("Breakwalls — soon", ShellBtn::Tile(TileKind::Breakwalls), false),
				("Fences — soon", ShellBtn::Tile(TileKind::Fences), false),
			],
		));
		items.push(choices(
			commands,
			font,
			"Deck",
			&[
				("Part-hand", ShellBtn::Deck(DeckKind::PartHand), true),
				("Blind — soon", ShellBtn::Deck(DeckKind::Blind), false),
				("Randoms — soon", ShellBtn::Deck(DeckKind::Randoms), false),
			],
		));
		items.push(button(
			commands,
			font,
			"Wagers — soon",
			ShellBtn::Reward(RewardKind::Wagers),
			Style::Action,
		));
	}
}

pub(super) fn build(
	commands: &mut Commands,
	shell: &ShellState,
	host: &HostConfig,
	font: &UiFont,
	characters: bool,
	size: Vec2,
	offset: Vec2,
) {
	let home = shell.page == ShellPage::Home;
	let wide = size.x >= 900.0;
	let header = if home {
		0.0
	} else if wide {
		78.0
	} else {
		56.0
	};
	let pad = if wide { 0.046 * size.x.min(1440.0) } else { 0.055 * size.x };
	let root = commands
		.spawn((
			ShellRoot(shell.page),
			ScrollPosition(offset),
			BackgroundColor(PAPER),
			Node { height: percent(100), overflow: Overflow::scroll_y(), ..column(0.0) },
		))
		.id();
	if !home {
		let nav = commands
			.spawn((
				Node {
					width: percent(100),
					height: px(header),
					flex_shrink: 0.0,
					align_items: AlignItems::Center,
					column_gap: px(12),
					padding: UiRect::horizontal(px(pad)),
					border: UiRect::bottom(px(1)),
					..default()
				},
				BorderColor::all(RULE),
			))
			.id();
		let logo = rosette(commands, if wide { 42.0 } else { 31.0 });
		let name = commands
			.spawn((
				Text::new("Apa Kan"),
				ui_title_font(font, if wide { 35.0 } else { 27.0 }),
				TextColor(INK),
				Node { flex_grow: 1.0, ..default() },
			))
			.id();
		let back = button(commands, font, "Back", ShellBtn::Page(ShellPage::Home), Style::Link);
		commands.entity(nav).add_children(&[logo, name, back]);
		commands.entity(root).add_child(nav);
	}
	let content = commands
		.spawn(Node {
			width: percent(100),
			max_width: px(1440),
			min_height: px((size.y - header).max(0.0)),
			flex_shrink: 0.0,
			align_self: AlignSelf::Center,
			align_items: AlignItems::Center,
			justify_content: JustifyContent::Center,
			flex_direction: if wide { FlexDirection::Row } else { FlexDirection::Column },
			padding: UiRect::axes(px(pad), px(24)),
			row_gap: px(24),
			..default()
		})
		.id();
	commands.entity(root).add_child(content);
	if home || wide {
		let diam = if wide {
			(size.x * 0.425).min((size.y - header - 110.0).max(240.0)).min(610.0)
		} else {
			(size.x * 0.63).min(size.y * 0.32).min(330.0)
		};
		let art = rosette(commands, diam);
		if wide {
			let holder = commands
				.spawn(Node {
					flex_grow: 1.0,
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					padding: UiRect::right(px(pad)),
					..default()
				})
				.id();
			commands.entity(holder).add_child(art);
			commands.entity(content).add_child(holder);
		} else {
			commands.entity(content).add_child(art);
		}
	}
	let panel = commands
		.spawn((
			Node {
				width: if wide { px((size.x * 0.415).clamp(395.0, 575.0)) } else { percent(100) },
				max_width: px(575),
				padding: if wide { UiRect::left(px(pad)) } else { UiRect::default() },
				border: if wide { UiRect::left(px(1)) } else { UiRect::default() },
				..column(if home { 0.0 } else { 14.0 })
			},
			BorderColor::all(RULE),
		))
		.id();
	commands.entity(content).add_child(panel);

	let title = match shell.page {
		ShellPage::Home => "Apa Kan",
		ShellPage::HeadToHead => "Head-to-Head",
		ShellPage::Puzzles => "Puzzles",
		ShellPage::Market => "Market",
		ShellPage::Settings => "Settings",
	};
	let mut items = vec![];
	if shell.page == ShellPage::Puzzles {
		items.push(caption(commands, font, "Solo   /   Five boards"));
	}
	let size = match (home, wide) {
		(true, true) => 78.0,
		(true, false) => 55.0,
		(false, true) => 48.0,
		(false, false) => 34.0,
	};
	items.push(
		commands
			.spawn((
				Text::new(title),
				ui_title_font(font, size),
				TextColor(INK),
				LetterSpacing::Px(-0.8),
			))
			.id(),
	);
	if !shell.notice.is_empty() && shell.page != ShellPage::HeadToHead {
		items.push(copy(commands, font, &shell.notice, RUST));
	}
	match shell.page {
		ShellPage::Home => {
			let sub = copy(commands, font, "A game of color and connection.", MUTED);
			commands
				.entity(sub)
				.insert(Node { margin: UiRect::bottom(px(28)), ..default() });
			items.push(sub);
			for (label, page) in [
				("Head-to-Head", ShellPage::HeadToHead),
				("Puzzles", ShellPage::Puzzles),
				("Market", ShellPage::Market),
				("Settings", ShellPage::Settings),
			] {
				items.push(button(commands, font, label, ShellBtn::Page(page), Style::Menu));
			}
		}
		ShellPage::HeadToHead => lobby(commands, font, shell, &mut items),
		ShellPage::Puzzles => {
			items.push(copy(
				commands,
				font,
				"Start on gold. Each mark counts as one step. Link neighbors by scoring more matches than conflicts. \
				 To pass through a tile, share a color and use the same number of rings or fewer.",
				MUTED,
			));
			for (key, label, description) in [
				("crown", "Crown Ascent", "Match eight leaves by color. Three deals."),
				("delta", "Lily Delta", "Match four lilies around two fixed guardians."),
				("plume", "Peacock Court", "Fill five feathers as a red rival moves."),
				(
					"bridge",
					"Moon Bridge",
					"Link five tiles between the lanterns. A braid needs both colors.",
				),
				(
					"loop",
					"Firefly Ring",
					"Close a loop around the firefly. Match beads and avoid matching zags.",
				),
			] {
				items.push(button(commands, font, label, ShellBtn::PlayPuzzle(key), Style::Menu));
				items.push(copy(commands, font, description, MUTED));
			}
		}
		ShellPage::Market => {
			items.push(copy(
				commands,
				font,
				"Browse listings and sleeves. The market and payment pages open in a new tab.",
				MUTED,
			));
			items.push(button(
				commands,
				font,
				"Open market in a new tab",
				ShellBtn::OpenMarket,
				Style::Primary,
			));
			items.push(button(
				commands,
				font,
				"Open payment in a new tab",
				ShellBtn::OpenPay,
				Style::Action,
			));
		}
		ShellPage::Settings => {
			items.push(choices(
				commands,
				font,
				"Tile display",
				&[
					("Characters", ShellBtn::Characters(true), characters),
					("Minimal", ShellBtn::Characters(false), !characters),
				],
			));
			let help = "Minimal tiles show dots or triangles in the center. Hold or double-click a tile to inspect it.";
			items.push(copy(commands, font, help, MUTED));
			let direct = crate::remote::direct_enabled();
			items.push(choices(
				commands,
				font,
				"New online games",
				&[
					("Server only", ShellBtn::Direct(false), !direct),
					("Direct previews", ShellBtn::Direct(true), direct),
				],
			));
			let privacy = "Both players must opt in. Your opponent may learn your IP address.";
			items.push(copy(commands, font, privacy, MUTED));
			items.push(caption(commands, font, "Account"));
			items.push(copy(commands, font, &crate::keyguard::status_line(), INK));
			for (action, label) in account_buttons() {
				items.push(button(commands, font, label, action, Style::Action));
			}
			items.push(caption(commands, font, "Divisions"));
			items.push(copy(commands, font, &shell.ladder.summary(), MUTED));
			items.push(copy(commands, font, &host.summary(), MUTED));
			items.push(button(
				commands,
				font,
				"Open license in a new tab",
				ShellBtn::OpenLegal,
				Style::Link,
			));
		}
	}
	commands.entity(panel).add_children(&items);
}
