//! Both presentations use the printed book's site sets and Rosette 8
//! projection. A highlighted family in the strip follows the actual Hold.
use super::*;
use crate::pattern::Family;
use crate::pattern_cards::{
	book_cards, family_title, mini_circles, mini_nodes, placements, CardTemplate,
};
use crate::pattern_catalog::PatternBook;

/// Dialog-only state. Neither paging nor switching seat changes active play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::ui) struct Placement {
	family: Family,
	side: Player,
	index: usize,
}

impl Placement {
	fn first(family: Family, play: &PlayState, local: Option<Player>) -> Self {
		let side = local
			.or_else(|| play.setup.as_ref().and_then(SetupSession::actor_player))
			.unwrap_or_else(|| shown(play).current_player());
		Self { family, side, index: 0 }
	}

	pub(super) fn step(self, forward: bool) -> Self {
		let n = placements(self.family, self.side).len();
		let index = (self.index + if forward { 1 } else { n - 1 }) % n;
		Self { index, ..self }
	}
}

impl Paint<'_, '_, '_> {
	fn traces(&mut self, center: Vec2, size: f32, circle: Option<u8>) {
		for (i, (x, y, r)) in mini_circles(size, size).into_iter().enumerate() {
			let focus = circle == Some(i as u8);
			let width = if focus { 2.5 } else { (size * 0.006).clamp(1., 1.5) };
			self.c.spawn((
				Chrome,
				Node {
					border_radius: BorderRadius::all(Val::Px(r)),
					border: UiRect::all(Val::Px(width)),
					..area(
						center.x + x - size * 0.5 - r,
						center.y + y - size * 0.52 - r,
						2. * r,
						2. * r,
					)
				},
				BorderColor::all(if focus {
					INK
				} else {
					rgb(crate::rosette_art::circle_ink(i as u8)).with_alpha(0.76)
				}),
			));
		}
	}

	fn diagram(&mut self, center: Vec2, size: f32, card: &CardTemplate) {
		if size >= 95. {
			self.traces(center, size, None);
		}
		let radius = (size * 0.047).max(2.2);
		for (id, x, y) in mini_nodes(size, size) {
			let x = center.x + x - 0.5 * size;
			let y = center.y + y - 0.52 * size;
			if card.nodes.contains(&id) {
				self.disc(x, y, radius + 0.75, INK);
				self.disc(x, y, radius, rgb(card.rgb));
			} else if id == 0 {
				self.disc(x, y, radius * 0.75, MUTED);
				self.disc(x, y, radius * 0.44, PAPER);
			} else {
				self.disc(x, y, (size * 0.019).max(1.), Color::srgb_u8(155, 178, 169));
			}
		}
	}

	pub(super) fn pattern_strip(&mut self, book: PatternBook, play: &PlayState) {
		let game = shown(play);
		let l = self.l;
		let step = (l.split / book.families().len() as f32).min(162.);
		let left = (l.split - step * book.families().len() as f32) * 0.5;
		let y = l.header;
		let fs = (step / 5.2).clamp(10., 14.);
		let wrap = step < 110.;
		let labels = if wrap { fs * 2.7 } else { fs * 1.5 };
		let size = (l.strip - labels).min(step);
		for (i, mut card) in book_cards(book).into_iter().enumerate() {
			let x = left + i as f32 * step;
			let active = game
				.pattern_report()
				.and_then(|r| {
					r.hits
						.iter()
						.find(|hit| hit.mask.family == card.family)
						.map(|hit| (hit.player, hit.mask))
				})
				.or_else(|| {
					let hold = game.pattern_hold().filter(|_| !game.status().is_over())?;
					hold.masks.iter().find(|m| m.family == card.family).map(|m| (hold.player, *m))
				});
			let mut placement = Placement::first(card.family, play, self.local);
			if let Some((side, mask)) = active {
				placement.side = side;
				placement.index = placements(card.family, side)
					.iter()
					.position(|m| m.bits == mask.bits)
					.unwrap_or(0);
				self.line(x + 2., y + 2., step - 4., 3., TEAL);
			}
			card.nodes = placements(card.family, placement.side)[placement.index].nodes();
			self.desk.buttons.push((
				Rect::new(x, y, x + step, y + l.strip),
				Command::Open(Panel::Placement(placement)),
			));
			let center = Vec2::new(x + step / 2., y + (l.strip - labels) * 0.5);
			self.diagram(center, size, &card);
			let mut name = family_title(card.family).to_owned();
			if wrap {
				name = name.replace(' ', "\n");
			}
			self.text(
				x,
				y + l.strip - labels,
				step,
				fs,
				name,
				if active.is_some() { TEAL } else { INK },
				false,
				Justify::Center,
			);
		}
		self.line(0., y + l.strip, l.split, 1., RULE);
	}

	pub(super) fn pattern_guide(
		&mut self,
		book: PatternBook,
		play: &PlayState,
		x: f32,
		w: f32,
		top: f32,
	) {
		let h = self.l.h;
		let fs = (h * 0.019).clamp(11., 15.).min(w / 23.);
		let heading = (h * 0.048).clamp(21., 34.).min((w - 64.) / 8.);
		self.text(x, top, w - 64., heading, "Winning patterns", INK, true, Justify::Left);
		let y = top + (heading * 1.45).max(38.);
		self.text(
			x,
			y,
			w,
			fs,
			"Hold the same sites through one reply. Your home is excluded. Enemy home counts.",
			MUTED,
			false,
			Justify::Left,
		);
		self.text(
			x,
			y + fs * 3.5,
			w,
			fs,
			"Choose a pattern to explore its placements.",
			TEAL,
			false,
			Justify::Left,
		);
		let start = y + fs * 5.8;
		let cols = if h < 550. && book.families().len() == 6 { 3 } else { 2 };
		let row = (h * 0.94 - start) / book.families().len().div_ceil(cols) as f32;
		let col = w / cols as f32;
		let size = (row - 3.5 * fs).min(col).max(25.);
		for (i, mut card) in book_cards(book).into_iter().enumerate() {
			let left = x + (i % cols) as f32 * col;
			let y = start + (i / cols) as f32 * row;
			let view = Placement::first(card.family, play, self.local);
			let masks = placements(view.family, view.side);
			card.nodes = masks[0].nodes();
			self.line(left + 2., y, col - 4., 1., RULE);
			self.diagram(Vec2::new(left + col / 2., y + size * 0.5), size, &card);
			self.desk.buttons.push((
				Rect::new(left, y, left + col, y + row),
				Command::Open(Panel::Placement(view)),
			));
			// The whole illustrated card is a target, including its count.
			let mut node = area(left, y + size, col, fs * 1.7);
			node.justify_content = JustifyContent::Center;
			node.align_items = AlignItems::Center;
			self.c.spawn((Chrome, Button, node)).with_children(|p| {
				p.spawn((
					Text::new(family_title(card.family)),
					ui_title_font(self.f, (fs * 1.32).min(col / 7.4)),
					TextColor(INK),
				));
			});
			self.text(
				left,
				y + size + fs * 1.75,
				col,
				fs,
				format!("{} placements   ›", masks.len()),
				TEAL,
				false,
				Justify::Center,
			);
		}
	}

	pub(super) fn pattern_detail(&mut self, view: Placement, x: f32, w: f32, top: f32) {
		let h = self.l.h;
		let masks = placements(view.family, view.side);
		let mask = masks[view.index];
		let compact = h < 540.;
		let fs = (h * 0.02).clamp(12., 16.).min(w / 24.);
		self.button(x, top + 16., 108., "All patterns", Command::Open(Panel::Patterns), false);
		let heading = top + 46.;
		self.text(x, heading, w, fs * 2.1, family_title(view.family), INK, true, Justify::Center);
		if !compact {
			self.text(
				x,
				heading + fs * 3.,
				w,
				fs,
				view.family.short_instruction(),
				MUTED,
				false,
				Justify::Center,
			);
		}
		let tabs = if compact { top + 16. } else { heading + fs * 6.4 + 22. };
		let middle = x + w * 0.5;
		let tab_width = if compact { 44. } else { w * 0.24 };
		for side in [Player::One, Player::Two] {
			let left = middle - tab_width
				+ tab_width * side.index() as f32
				+ if compact { 15. } else { 0. };
			let target =
				if side == view.side { view } else { Placement { side, index: 0, ..view } };
			self.button(
				left,
				tabs,
				tab_width,
				side.label(),
				Command::Open(Panel::Placement(target)),
				side == view.side,
			);
		}

		let start = if compact { heading + fs * 2.6 } else { tabs + 30. };
		let footer = h * 0.94 - 23.;
		let legend = footer - 30. - fs * 1.55;
		let size = (legend - start).min(w * 1.08).max(1.);
		let cx = middle - size * 0.5;
		let cy = (start + legend) * 0.5 - size * 0.52;
		let circle = view.family.is_printed_circle().then_some(mask.provenance);
		self.traces(Vec2::new(middle, (start + legend) * 0.5), size, circle);

		let home = if view.side == Player::One {
			crate::pattern::HOME_BOT
		} else {
			crate::pattern::HOME_TOP
		};
		for (id, px, py) in mini_nodes(size, size) {
			let (x, y) = (cx + px, cy + py);
			// A single bordered site owns its label. Independent root nodes
			// can change drawing order when Bevy recycles them between pages.
			let selected = mask.contains(id);
			let excluded = home.contains(&id);
			let (r, border, fill, edge) = if selected {
				(size * 0.054, 1., TEAL, PAPER)
			} else if excluded {
				(size * 0.032, 0., GOLD, GOLD)
			} else {
				(size * if id == 0 { 0.027 } else { 0.018 }, 1.5, PAPER, MUTED)
			};
			let mut site = self.c.spawn((
				Chrome,
				ZIndex(1),
				Node {
					border: UiRect::all(Val::Px(border)),
					border_radius: BorderRadius::MAX,
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					..area(x - r, y - r, r * 2., r * 2.)
				},
				BorderColor::all(edge),
				BackgroundColor(fill),
			));
			if selected && size >= 180. {
				site.with_children(|p| {
					p.spawn((
						Text::new(id.to_string()),
						ui_text_font(self.f, r * 0.9),
						TextColor(PAPER),
					));
				});
			} else if excluded {
				site.with_children(|p| {
					p.spawn((
						Node { width: Val::Px(r), height: Val::Px(2.), ..default() },
						BackgroundColor(RUST),
					));
				});
			}
		}
		let sites = mask.nodes().iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
		self.text(
			x,
			legend,
			w,
			fs,
			format!("Sites {sites}   ·   Home {}–{} excluded", home[0], home[3]),
			MUTED,
			false,
			Justify::Center,
		);
		self.button(x, footer, w * 0.31, "Previous", Command::Page(false), false);
		self.text(
			x + w * 0.31,
			footer - fs * 0.72,
			w * 0.38,
			fs * 1.1,
			format!("{} of {}", view.index + 1, masks.len()),
			INK,
			true,
			Justify::Center,
		);
		self.button(x + w * 0.69, footer, w * 0.31, "Next", Command::Page(true), true);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn browsing_wraps_each_family_independently() {
		for family in Family::ALL {
			for side in [Player::One, Player::Two] {
				let first = Placement { family, side, index: 0 };
				let mut view = first;
				let all = placements(family, side);
				for index in 0..all.len() {
					assert_eq!(view, Placement { family, side, index });
					assert_eq!(view.step(false).step(true), view);
					view = view.step(true);
				}
				assert_eq!(view, first);
				assert_eq!(first.step(false).index, all.len() - 1);
			}
		}
	}
}
