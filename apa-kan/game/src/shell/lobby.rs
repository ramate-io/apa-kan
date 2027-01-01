//! Match setup and a guide drawn from the same masks as the live match.
use super::{page::*, *};
use crate::game::Player;
use crate::pattern_cards::{family_title, mini_circles, mini_nodes, placements};
use crate::pattern_catalog::PatternBook;

#[derive(Clone, Copy)]
pub(super) enum Action {
	Family(i32),
	Expand(bool),
	Side(Player),
	Site(i32),
}

#[derive(Clone, Hash)]
pub(super) struct Guide {
	pub(super) open: bool,
	family: usize,
	side: Player,
	site: usize,
}

impl Default for Guide {
	fn default() -> Self {
		Self { open: false, family: 2, side: Player::One, site: 0 }
	}
}

impl Guide {
	fn family(&self) -> crate::pattern::Family {
		PatternBook::BookA.families()[self.family]
	}
	fn count(&self) -> usize {
		placements(self.family(), self.side).len()
	}
	pub(super) fn apply(&mut self, a: Action) {
		match a {
			Action::Family(d) => {
				self.family = (self.family as i32 + d)
					.rem_euclid(PatternBook::BookA.families().len() as i32) as usize;
				self.site = 0;
			}
			Action::Expand(on) => self.open = on,
			Action::Side(side) => {
				self.side = side;
				self.site = 0;
			}
			Action::Site(d) => {
				self.site = (self.site as i32 + d).rem_euclid(self.count() as i32) as usize
			}
		}
	}
}

#[allow(clippy::too_many_arguments)]
fn circle(
	c: &mut Commands,
	parent: Entity,
	x: f32,
	y: f32,
	r: f32,
	border: f32,
	color: Color,
	fill: Color,
) -> Entity {
	let e = c
		.spawn((
			Node {
				position_type: PositionType::Absolute,
				left: px(x - r),
				top: px(y - r),
				width: px(2. * r),
				height: px(2. * r),
				border_radius: BorderRadius::MAX,
				border: UiRect::all(px(border)),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				..default()
			},
			BorderColor::all(color),
			BackgroundColor(fill),
		))
		.id();
	c.entity(parent).add_child(e);
	e
}

fn diagram(
	c: &mut Commands,
	font: &UiFont,
	g: &Guide,
	lib: &collection::Library,
	d: f32,
) -> Entity {
	let board = c.spawn(Node { width: px(d), height: px(d), flex_shrink: 0., ..default() }).id();
	for (i, (x, y, r)) in mini_circles(d, d).into_iter().enumerate() {
		let [r0, g0, b0] = crate::rosette_art::circle_ink(i as u8);
		circle(c, board, x, y, r, (d * 0.0045).max(1.3), Color::srgb(r0, g0, b0), Color::NONE);
	}
	let mask = placements(g.family(), g.side)[g.site].nodes();
	let home = match g.side {
		Player::One => crate::pattern::HOME_BOT,
		Player::Two => crate::pattern::HOME_TOP,
	};
	for (id, x, y) in mini_nodes(d, d) {
		if let Some(i) = mask.iter().position(|n| *n == id) {
			let r = d * 0.058;
			let slot = circle(
				c,
				board,
				x,
				y,
				r,
				if g.open { 0. } else { 2. },
				TEAL,
				if g.open { TEAL } else { PAPER },
			);
			if g.open {
				let num = c
					.spawn((
						Text::new(id.to_string()),
						crate::ui::ui_text_font(font, (d * 0.044).clamp(13., 19.)),
						TextColor(PAPER),
					))
					.id();
				c.entity(slot).add_child(num);
			} else {
				let face = lib.face(c, i, 2. * r - 6.);
				c.entity(slot).add_child(face);
			}
		} else {
			let excluded = g.open && home.contains(&id);
			circle(
				c,
				board,
				x,
				y,
				if excluded { d * 0.021 } else { d * 0.015 },
				1.6,
				if excluded { RUST } else { Color::srgb_u8(127, 158, 147) },
				if excluded { GOLD } else { PAPER },
			);
		}
	}
	board
}

fn guide_steps(site: bool) -> SwipePages {
	let step = |d| ShellBtn::Guide(if site { Action::Site(d) } else { Action::Family(d) });
	SwipePages { previous: step(-1), next: step(1) }
}

fn pager(c: &mut Commands, font: &UiFont, middle: Entity, site: bool) -> Entity {
	let row = c
		.spawn(Node {
			width: percent(100),
			max_width: px(385),
			align_items: AlignItems::Center,
			justify_content: JustifyContent::SpaceBetween,
			..default()
		})
		.id();
	let steps = guide_steps(site);
	let prev = button(c, font, if site { "Previous" } else { "‹" }, steps.previous, Style::Link);
	let next = button(c, font, if site { "Next" } else { "›" }, steps.next, Style::Link);
	c.entity(row).insert(steps).add_children(&[prev, middle, next]);
	row
}

fn guide(
	c: &mut Commands,
	font: &UiFont,
	g: &Guide,
	lib: &collection::Library,
	width: f32,
) -> Entity {
	let panel = c.spawn(Node { align_items: AlignItems::Center, ..column(7.) }).id();
	let d = if width >= 810. {
		(width * 0.40).min(if g.open { 380. } else { 440. })
	} else {
		width.min(375.)
	};
	let board = diagram(c, font, g, lib, d);
	c.entity(board).insert(guide_steps(g.open));
	let text = c
		.spawn(Node {
			align_items: AlignItems::Center,
			width: Val::Auto,
			flex_basis: px(0),
			min_width: px(0),
			flex_grow: 1.,
			flex_shrink: 1.,
			..column(3.)
		})
		.id();
	let counter = caption(
		c,
		font,
		&format!("Pattern {} of {}", g.family + 1, PatternBook::BookA.families().len()),
	);
	let title = heading(c, font, family_title(g.family()), if width < 400. { 25. } else { 32. });
	c.entity(text).add_children(&[counter, title]);
	let family = pager(c, font, text, false);
	let mut items = vec![board, family];
	if g.open {
		let current = caption(c, font, &format!("{} of {}", g.site + 1, g.count()));
		items.push(pager(c, font, current, true));
		let side = |s| ShellBtn::Guide(Action::Side(s));
		items.push(tabs(
			c,
			font,
			&[
				("Player 1", side(Player::One), g.side == Player::One),
				("Player 2", side(Player::Two), g.side == Player::Two),
			],
		));
		items.push(copy(
			c,
			font,
			"Gold marks your home sites. They cannot be part of your pattern.",
			MUTED,
		));
	} else {
		let msg = c
			.spawn((
				Text::new("Hold these sites through your opponent’s next turn."),
				crate::ui::ui_text_font(font, 15.),
				TextColor(MUTED),
				TextLayout::justify(Justify::Center),
			))
			.id();
		items.push(msg);
	}
	let label = if g.open {
		"Hide placements".to_owned()
	} else {
		format!("Explore all {} placements", g.count())
	};
	items.push(button(c, font, &label, ShellBtn::Guide(Action::Expand(!g.open)), Style::Link));
	c.entity(panel).add_children(&items);
	panel
}

fn opponents(
	c: &mut Commands,
	font: &UiFont,
	current: OpponentKind,
	width: f32,
	assets: &AssetServer,
) -> Entity {
	let group = c.spawn(column(9.)).id();
	let title = heading(c, font, "Opponent", if width >= 810. { 25. } else { 22. });
	let row = c
		.spawn(Node {
			column_gap: px(8),
			row_gap: px(8),
			flex_wrap: FlexWrap::Wrap,
			width: percent(100),
			..default()
		})
		.id();
	for (i, (name, hint, kind)) in [
		("Local", "Hand-off", OpponentKind::Local),
		("Bot", "Practice", OpponentKind::Bot),
		("Online", "Rated", OpponentKind::Ranked),
		("Challenge", "Invite a friend", OpponentKind::Online),
	]
	.into_iter()
	.enumerate()
	{
		let on = kind == current;
		let item = button(c, font, name, ShellBtn::Opponent(kind), Style::Choice(on));
		let glyph = icon(
			c,
			assets,
			[4, 5, 1, 6][i],
			if width >= 810. { 30. } else { 24. },
			if on { TEAL } else { INK },
		);
		c.entity(item)
			.insert(Node {
				flex_basis: if width < 810. { percent(46) } else { px(0) },
				flex_grow: 1.,
				min_width: px(0),
				min_height: px(if width >= 810. { 118. } else { 78. }),
				row_gap: px(5),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				flex_direction: FlexDirection::Column,
				border: UiRect::all(px(if on { 2. } else { 1. })),
				border_radius: BorderRadius::all(px(10)),
				..default()
			})
			.insert_children(0, &[glyph]);
		c.entity(row).add_child(item);
		if width >= 810. {
			let hint = c
				.spawn((Text::new(hint), crate::ui::ui_text_font(font, 13.), TextColor(MUTED)))
				.id();
			c.entity(item).add_child(hint);
		}
	}
	c.entity(group).add_children(&[title, row]);
	group
}

pub(super) fn build(
	c: &mut Commands,
	font: &UiFont,
	s: &ShellState,
	width: f32,
	lib: &collection::Library,
	assets: &AssetServer,
) -> Entity {
	let left = c.spawn(column(if width >= 810. { 18. } else { 14. })).id();
	let division = s.reward == RewardKind::Divisions;
	let mut controls =
		vec![heading(c, font, "Head-to-Head", if width >= 810. { 55. } else { 38. })];
	if division {
		controls.push(caption(c, font, "Offline divisions"));
		controls.push(copy(c, font, &s.ladder.summary(), INK));
	} else {
		controls.push(opponents(c, font, s.opponent, width, assets));
		match s.opponent {
			OpponentKind::Bot => {
				let row =
					c.spawn(Node { width: percent(100), column_gap: px(8), ..default() }).id();
				for rival in &crate::rivals::ROSTER {
					let on = rival.actor == s.bot;
					let item =
						button(c, font, rival.name, ShellBtn::Bot(rival.actor), Style::Choice(on));
					let face =
						lib.face_tile(c, rival.portrait(), if width < 400. { 44. } else { 58. });
					c.entity(item)
						.insert(Node {
							flex_basis: px(0),
							flex_grow: 1.,
							min_width: px(0),
							min_height: px(100),
							row_gap: px(5),
							align_items: AlignItems::Center,
							justify_content: JustifyContent::Center,
							flex_direction: FlexDirection::Column,
							border: UiRect::all(px(if on { 2. } else { 1. })),
							border_radius: BorderRadius::all(px(10)),
							..default()
						})
						.insert_children(0, &[face]);
					c.entity(row).add_child(item);
				}
				controls.push(row);
				if let Some(r) = crate::rivals::profile(s.bot) {
					controls.push(copy(c, font, r.style, MUTED));
					controls.push(copy(c, font, &format!("“{}”", r.opening), TEAL));
				}
			}
			OpponentKind::Ranked => controls.push(copy(
				c,
				font,
				"Find a player near your Elo. Your clock starts once both decks are ready.",
				MUTED,
			)),
			OpponentKind::Local => controls.push(copy(
				c,
				font,
				"Hand off this device between turns. Player 2 gets a guest deck.",
				MUTED,
			)),
			OpponentKind::Online => controls.push(copy(
				c,
				font,
				"Invite a friend with a private link. Challenges are untimed.",
				MUTED,
			)),
		}
	}
	if s.opponent != OpponentKind::Online || division {
		let clock = |name, kind| (name, ShellBtn::Clock(kind), s.clock == kind);
		let n = if s.opponent == OpponentKind::Ranked { 2 } else { 3 };
		controls.push(choices(
			c,
			font,
			"Time control",
			&[
				clock("5 minutes", ClockKind::FiveMin),
				clock("2 + 1", ClockKind::TwoPlusOne),
				clock("Untimed", ClockKind::Unclocked),
			][..n],
		));
		if s.clock == ClockKind::TwoPlusOne {
			controls.push(copy(c, font, "Two minutes each, plus one second per move.", MUTED));
		}
	}

	let summary = c
		.spawn((
			Node {
				width: percent(100),
				align_items: AlignItems::Center,
				column_gap: px(10),
				padding: UiRect::top(px(12)),
				border: UiRect::top(px(1)),
				..default()
			},
			BorderColor::all(RULE),
		))
		.id();
	let face = lib.face(c, lib.first_slot(), 44.);
	let description = c
		.spawn((
			Text::new(lib.deck_name()),
			crate::ui::ui_text_font(font, if width < 380. { 14. } else { 16. }),
			TextColor(INK),
			Node { flex_grow: 1., ..default() },
		))
		.id();
	let deck = button(c, font, "View deck", ShellBtn::Review(true), Style::Link);
	c.entity(summary).add_children(&[face, description, deck]);
	controls.push(summary);
	let (primary, action) = match s.opponent {
		OpponentKind::Online => ("Create challenge", ShellBtn::Play),
		OpponentKind::Ranked => ("Review deck", ShellBtn::Review(true)),
		_ => ("Lock in and play", ShellBtn::Play),
	};
	controls.push(button(c, font, primary, action, Style::Primary));
	if s.opponent == OpponentKind::Bot || division {
		controls.push(button(
			c,
			font,
			if division { "Back to casual play" } else { "Play offline divisions" },
			ShellBtn::Reward(if division { RewardKind::Casual } else { RewardKind::Divisions }),
			Style::Link,
		));
	}
	c.entity(left).add_children(&controls);
	let right = guide(c, font, &s.patterns, lib, width);
	split(c, width, left, right)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn all_placements_are_reachable_in_both_directions() {
		let mut g = Guide::default();
		for side in [Player::One, Player::Two] {
			g.apply(Action::Side(side));
			let mut total = 0;
			for _ in PatternBook::BookA.families() {
				let count = g.count();
				total += count;
				g.apply(Action::Site(-1));
				assert_eq!(g.site, count - 1);
				g.apply(Action::Site(1));
				for i in 0..count {
					assert_eq!(g.site, i);
					g.apply(Action::Site(1));
				}
				g.apply(Action::Family(1));
				assert_eq!(g.site, 0);
			}
			assert_eq!(total, 30);
		}
	}
}
