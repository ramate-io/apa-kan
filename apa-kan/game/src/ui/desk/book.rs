//! Both presentations use the printed book's site sets and Rosette 8
//! projection. A highlighted family in the strip follows the actual Hold.
use super::*;
use crate::pattern_cards::{book_cards, mini_nodes, CardTemplate};
use crate::pattern_catalog::PatternBook;

impl Paint<'_, '_, '_> {
	fn diagram(&mut self, center: Vec2, size: f32, card: &CardTemplate) {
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

	pub(super) fn pattern_strip(&mut self, book: PatternBook, game: &Game) {
		let l = self.l;
		let step = (l.split / 6.).min(162.);
		let left = (l.split - step * 6.) * 0.5;
		let y = l.header;
		let fs = (step / 5.2).clamp(10., 14.);
		let wrap = step < 110.;
		let labels = if wrap { fs * 2.7 } else { fs * 1.5 };
		let size = (l.strip - labels).min(step);
		self.desk
			.buttons
			.push((Rect::new(0., y, l.split, y + l.strip), Command::Open(Panel::Patterns)));
		for (i, mut card) in book_cards(book).into_iter().enumerate() {
			let x = left + i as f32 * step;
			let active = game
				.pattern_report()
				.and_then(|r| {
					r.hits.iter().find(|hit| hit.mask.family == card.family).map(|hit| hit.mask)
				})
				.or_else(|| {
					game.pattern_hold()
						.filter(|_| !game.status().is_over())?
						.masks
						.iter()
						.find(|m| m.family == card.family)
						.copied()
				});
			if let Some(mask) = active {
				card.nodes = mask.nodes();
				self.line(x + 2., y + 2., step - 4., 3., TEAL);
			}
			let center = Vec2::new(x + step / 2., y + (l.strip - labels) * 0.5);
			self.diagram(center, size, &card);
			let mut name = title(card.title);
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

	pub(super) fn pattern_guide(&mut self, book: PatternBook, x: f32, w: f32, top: f32) {
		let h = self.l.h;
		let fs = (h * 0.019).clamp(11., 15.).min(w / 23.);
		let heading = (h * 0.048).clamp(21., 34.).min(w / 9.);
		self.text(x, top, w - 64., heading, "Winning patterns", INK, true, Justify::Left);
		let y = top + heading * 1.4;
		self.text(
			x,
			y,
			w,
			fs,
			"Keep the same sites through one reply. Your home is excluded. Enemy home counts.",
			MUTED,
			false,
			Justify::Left,
		);
		self.text(
			x,
			y + fs * 3.8,
			w,
			fs,
			"P1 home 17–20    ·    P2 home 5–8",
			TEAL,
			false,
			Justify::Left,
		);
		let start = y + fs * 5.65;
		let row = (h * 0.94 - start) / 3.;
		let col = w / 2.;
		let size = (row - 5.65 * fs).min(col).max(32.);
		let cards = book_cards(book);
		for (i, card) in cards.iter().enumerate() {
			let left = x + (i % 2) as f32 * col;
			let y = start + (i / 2) as f32 * row;
			self.line(left + 2., y, col - 4., 1., RULE);
			self.diagram(Vec2::new(left + col / 2., y + size * 0.5), size, card);
			self.text(
				left,
				y + size,
				col,
				fs * 1.22,
				title(card.title),
				INK,
				true,
				Justify::Center,
			);
			self.text(
				left + 3.,
				y + size + fs * 1.7,
				col - 6.,
				fs,
				card.instruction,
				MUTED,
				false,
				Justify::Center,
			);
		}
	}
}
