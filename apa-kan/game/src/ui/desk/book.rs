//! The pattern guide and its detail view share the same legal placements.
use super::*;
use crate::pattern::Family;
use crate::pattern_cards::{family_title, mini_circles, mini_nodes, placements};
use crate::pattern_catalog::PatternBook;

/// Dialog-only state. Neither paging nor switching seat changes active play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::ui) struct Placement {
	family: Family,
	side: Player,
	index: usize,
}

impl Placement {
	fn home(self) -> [crate::board::NodeId; 4] {
		if self.side == Player::One {
			crate::pattern::HOME_BOT
		} else {
			crate::pattern::HOME_TOP
		}
	}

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
				BorderColor::all(if focus { Color::srgb_u8(208, 133, 44) } else { RULE }),
			));
		}
	}

	fn diagram(&mut self, view: Placement, center: Vec2, size: f32, numbers: bool) {
		let mask = placements(view.family, view.side)[view.index];
		let cx = center.x - size * 0.5;
		let cy = center.y - size * 0.52;
		let circle = view.family.is_printed_circle().then_some(mask.provenance);
		self.traces(center, size, circle);

		let home = view.home();
		for (id, px, py) in mini_nodes(size, size) {
			let (x, y) = (cx + px, cy + py);
			// A single bordered site owns its label. Independent root nodes
			// can change drawing order when Bevy recycles them between pages.
			let selected = mask.contains(id);
			let excluded = home.contains(&id);
			let (r, border, fill, edge) = if selected {
				(size * 0.048, 1., TEAL, PAPER)
			} else if excluded {
				(size * 0.029, 0., RULE, RULE)
			} else {
				(size * 0.024, 1., PAPER, Color::srgb_u8(131, 158, 145))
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
			if selected && numbers && size >= 180. {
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
						BackgroundColor(MUTED),
					));
				});
			}
		}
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
		let count = book.families().len();
		let stacked = count == 3 && w < 620. && h > w;
		let cols = if stacked {
			1
		} else if count == 3 || w >= 650. || h < 550. {
			3
		} else {
			2
		};
		let gap = (w * 0.014).clamp(8., 16.);
		let width = (w - (cols - 1) as f32 * gap) / cols as f32;
		let fs = (h * 0.019).clamp(11., 16.).min(w / 24.);
		let heading = (h * 0.055).clamp(22., 44.).min((w - 70.) / 8.);
		let title = if count == 3 { "Three ways to win" } else { "Winning patterns" };
		self.text(x, top, w - 64., heading, title, INK, true, Justify::Left);
		let intro = top + (heading * 1.45).max(38.);
		self.text(
			x,
			intro,
			w,
			fs,
			"Keep the same sites through one opposing reply. Your home sites are excluded.",
			MUTED,
			false,
			Justify::Left,
		);
		let start = intro + fs * if w < 560. { 4.6 } else { 3.2 };
		let row = (h * 0.94 - start + gap) / count.div_ceil(cols) as f32;
		let height = row - gap;
		let title_size = (fs * 1.7).min(width / 7.8);
		let padding = if stacked { 12. } else { (width * 0.059).clamp(7., 18.) };
		let caption = if stacked { height >= fs * 11. } else { height > 265. && width >= 148. };
		let body = fs.min(width / 13.);
		let top_space = padding
			+ title_size * 1.55
			+ if caption { body * if width < 200. { 5.6 } else { 4.4 } } else { 0. };
		let bottom_space = padding + fs * 1.8;
		let size = if stacked {
			(height - 8.).min(width * 0.45)
		} else {
			(height - top_space - bottom_space).min(width - 4.).max(0.)
		};
		let text_width = width - 2. * padding - if stacked { size } else { 0. };
		let game = shown(play);
		for (i, &family) in book.families().iter().enumerate() {
			let left = x + (i % cols) as f32 * (width + gap);
			let y = start + (i / cols) as f32 * row;
			let active = game
				.pattern_report()
				.and_then(|r| {
					r.hits
						.iter()
						.find(|hit| hit.mask.family == family)
						.map(|hit| (hit.player, hit.mask))
				})
				.or_else(|| {
					let hold = game.pattern_hold().filter(|_| !game.status().is_over())?;
					hold.masks.iter().find(|m| m.family == family).map(|m| (hold.player, *m))
				});
			let mut view = Placement::first(family, play, self.local);
			if let Some((side, mask)) = active {
				view.side = side;
				view.index =
					placements(family, side).iter().position(|m| m.bits == mask.bits).unwrap_or(0);
			}
			self.desk.buttons.push((
				Rect::new(left, y, left + width, y + height),
				Command::Open(Panel::Placement(view)),
			));
			self.c.spawn((
				Chrome,
				ZIndex(-1),
				Node {
					border: UiRect::all(Val::Px(if active.is_some() { 2. } else { 1. })),
					border_radius: BorderRadius::all(Val::Px(14.)),
					..area(left, y, width, height)
				},
				BorderColor::all(if active.is_some() { TEAL } else { RULE }),
				BackgroundColor(Color::srgb_u8(255, 253, 246)),
			));
			let mut name = area(left + padding, y + padding, text_width, title_size * 1.28);
			name.align_items = AlignItems::Center;
			self.c.spawn((Chrome, Button, name)).with_children(|p| {
				p.spawn((
					Text::new(family_title(family)),
					ui_title_font(self.f, title_size),
					TextColor(INK),
				));
			});
			if caption {
				self.text(
					left + padding,
					y + padding + title_size * 1.5,
					text_width,
					body,
					family.short_instruction(),
					MUTED,
					false,
					Justify::Left,
				);
			}
			if size >= 36. {
				self.diagram(
					view,
					if stacked {
						Vec2::new(left + width - size * 0.5 - padding * 0.5, y + height * 0.5)
					} else {
						Vec2::new(left + 0.5 * width, y + (top_space + height - bottom_space) * 0.5)
					},
					size,
					false,
				);
			}
			let label = if active.is_some() {
				format!("{} · View sites ›", view.side.label())
			} else {
				format!("{} placements   ›", placements(family, view.side).len())
			};
			self.text(
				left + padding,
				y + height - bottom_space,
				text_width,
				fs.min(width / 10.),
				label,
				TEAL,
				false,
				Justify::Left,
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
		self.diagram(view, Vec2::new(middle, (start + legend) * 0.5), size, true);
		let home = view.home();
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
