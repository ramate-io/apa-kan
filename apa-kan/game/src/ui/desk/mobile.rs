//! Shared phone geometry for rendering, hitting, swiping and smoke coordinates.
use super::*;

pub(in crate::ui) const RACK_SIZE: usize = 4;
const GUTTER: f32 = 36.;
const TURN_BAR: f32 = 60.;

impl Layout {
	pub(super) fn footer_height(h: f32) -> f32 {
		if h < 700. {
			44.
		} else {
			54.
		}
	}

	pub(super) fn row_height(w: f32, h: f32) -> f32 {
		((w - 2. * GUTTER) / RACK_SIZE as f32).min((h * 0.084).clamp(54., 80.))
	}

	// Both hands have a little air above their tiles. Budget the extra
	// clearance once so the viewport, swipe regions and clocks stay aligned.
	fn name_height(h: f32) -> f32 {
		if h < 700. {
			28.
		} else {
			34.
		}
	}

	fn seat_height(w: f32, h: f32) -> f32 {
		Self::name_height(h) + Self::row_height(w, h) + 4.
	}

	pub(super) fn seat_top(&self, p: Player) -> f32 {
		if p == Player::One {
			self.h - Self::footer_height(self.h) - Self::seat_height(self.w, self.h)
		} else {
			self.top
		}
	}

	pub(super) fn phone_viewport(w: f32, h: f32, top: f32) -> Rect {
		let seat = Self::seat_height(w, h);
		Rect::new(0., top + seat, w, h - Self::footer_height(h) - seat - TURN_BAR)
	}

	// Hit areas are at least 44px wide. Reserve the rest for the turn title.
	fn camera_slots(&self) -> [f32; 3] {
		let label = (self.w * 0.225).clamp(78., 96.);
		[self.right - label - 48., self.right - label, self.right]
	}

	// Bounds in logical screen coordinates. The board root has its own
	// transform, but the controls, hands and clock never move with it.
	pub(in crate::ui) fn viewport(&self) -> Rect {
		if self.phone {
			Self::phone_viewport(self.w, self.h, self.top)
		} else {
			Rect::new(0., self.header, self.split, self.h)
		}
	}

	pub(in crate::ui) fn puzzle_viewport(&self) -> Rect {
		let header = match (self.w < 765., self.h < 480.) {
			(true, false) => 130.,
			(true, true) => 110.,
			(false, true) => 90.,
			(false, false) => 130.,
		};
		let footer = if self.h < 480. { 118. } else { 132. };
		Rect::new(0., header, self.w, self.h - footer)
	}

	pub(in crate::ui) fn board_viewport(&self, solo: bool) -> Rect {
		if solo {
			self.puzzle_viewport()
		} else {
			self.viewport()
		}
	}

	pub(in crate::ui) fn mask_board(&self, c: &mut Commands, game: &Game) {
		let v = self.board_viewport(game.rules().solo);
		let color = if game.rules().solo {
			game.palette().map_or(INK, |p| rgb(p.background.map(|channel| channel * 0.70)))
		} else {
			PAPER
		};
		// Opaque world sprites sit between BoardRoot and screen-space tiles.
		for (point, size) in [
			(Vec2::new(self.w / 2., v.min.y / 2.), Vec2::new(self.w, v.min.y)),
			(Vec2::new(self.w / 2., (v.max.y + self.h) / 2.), Vec2::new(self.w, self.h - v.max.y)),
			(Vec2::new((v.max.x + self.w) / 2., self.h / 2.), Vec2::new(self.w - v.max.x, self.h)),
		] {
			if size.min_element() > 0. {
				c.spawn((
					DynamicView,
					Sprite::from_color(if point.y < v.min.y { PAPER } else { color }, size),
					Transform::from_translation(self.world(point).extend(-50.)),
				));
			}
		}
	}

	fn rack_y(&self, p: Player, solo: bool) -> f32 {
		if solo {
			self.h - 43.
		} else {
			// Center the silhouette including its raised cap in the row and 4px gutter.
			self.seat_top(p)
				+ Self::name_height(self.h)
				+ Self::row_height(self.w, self.h) * 0.56
				+ 2.
		}
	}

	pub(in crate::ui) fn rack_slot(
		&self,
		p: Player,
		i: usize,
		count: usize,
		solo: bool,
		page: usize,
	) -> Option<(Vec2, f32)> {
		if !self.phone {
			return Some(self.rack(p, i, count, solo));
		}
		let first = page.min(count.saturating_sub(1) / RACK_SIZE) * RACK_SIZE;
		if !(first..first + RACK_SIZE).contains(&i) {
			return None;
		}
		let len = (count - first).min(RACK_SIZE);
		let step = ((self.w - 2. * GUTTER) / RACK_SIZE as f32).min(110.);
		let x = self.w / 2. + ((i - first) as f32 - (len - 1) as f32 / 2.) * step;
		let y = self.rack_y(p, solo);
		let r = if solo {
			(step * 0.445).min(32.)
		} else {
			(step * 0.40)
				.min(Self::row_height(self.w, self.h) * 0.42)
				.max(24.)
				.min(step * 0.445)
		};
		Some((self.world(Vec2::new(x, y)), r))
	}

	pub(super) fn swipe_row(&self, play: &mut PlayState, start: Vec2, forward: bool) -> bool {
		if let Some(session) = play.setup.as_mut() {
			return session.swipe_draft(*self, start, forward);
		}
		let solo = play.game.rules().solo;
		for p in [Player::One, Player::Two] {
			if solo && p == Player::Two {
				continue;
			}
			let band = if solo {
				self.h - 86. ..self.h
			} else {
				let top = self.seat_top(p);
				top..top + Self::seat_height(self.w, self.h)
			};
			if band.contains(&start.y) {
				page_rack(play, p, forward);
				return true;
			}
		}
		false
	}
}

pub(super) fn page_rack(play: &mut PlayState, p: Player, forward: bool) {
	let max = shown(play).bench(p).len().saturating_sub(1) / RACK_SIZE;
	let page = &mut play.rack_page[p.index()];
	*page = if forward { (*page + 1).min(max) } else { (*page).min(max).saturating_sub(1) };
}

impl Paint<'_, '_, '_> {
	pub(super) fn rack_buttons(&mut self, play: &PlayState, p: Player) {
		let g = shown(play);
		let count = g.bench(p).len();
		if !self.l.phone || count <= RACK_SIZE {
			return;
		}
		let y = self.l.rack_y(p, g.rules().solo);
		let max = (count - 1) / RACK_SIZE;
		let page = play.rack_page[p.index()].min(max);
		for (forward, x, label) in [(false, 0., "‹"), (true, self.l.w - GUTTER, "›")] {
			if (forward && page < max) || (!forward && page > 0) {
				self.button(x, y, GUTTER, label, Command::Rack(p, forward), false);
			}
		}
	}

	pub(super) fn turn_bar(&mut self, play: &PlayState, title: &str, message: &str, alert: bool) {
		let l = self.l;
		let top = l.viewport().max.y;
		let slots = l.camera_slots();
		// Keep the board stationary as selection changes. Without guidance
		// the title and shortcuts sit together in the middle of this band.
		let mid = top + if message.is_empty() { TURN_BAR * 0.5 } else { 22. };
		self.line(l.x, top, l.right - l.x, 1., RULE);
		let space = slots[0] - l.x;
		let size = (space * 1.78 / title.chars().count().max(1) as f32).min(21.);
		self.text(l.x, mid - size * 0.64, space, size, title, INK, true, Justify::Left);
		let context = match play.selection {
			Selection::None if shown(play).pattern_hold().is_some() => {
				Some(("Focus Hold", camera::Target::Selection))
			}
			Selection::None if play.history.is_live() && play.last_board_node.is_some() => {
				Some(("Last move", camera::Target::Last))
			}
			Selection::None => None,
			_ => Some(("Focus tile", camera::Target::Selection)),
		};
		let fit = if context.is_some() { slots[0] } else { l.right - 48. };
		self.button(fit, mid, 48., "Fit", Command::Zoom(camera::Target::Fit), false);
		if let Some((label, target)) = context {
			self.button(slots[1], mid, slots[2] - slots[1], label, Command::Zoom(target), false);
		}
		if !message.is_empty() {
			let size = if message.chars().count() > 44 { 11. } else { 13. };
			self.text(
				l.x,
				top + 36.,
				l.right - l.x,
				size,
				message,
				if alert { RUST } else { MUTED },
				false,
				Justify::Left,
			);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn turn_and_controls_share_one_row_above_the_hand() {
		for (w, h) in [(320., 568.), (375., 667.), (390., 844.), (430., 932.)] {
			let l = Layout::new(w, h);
			let slots = l.camera_slots();
			assert!(slots[0] - l.x >= 110.);
			assert!(slots.windows(2).all(|x| x[1] - x[0] >= 43.99));
			assert!((l.seat_top(Player::One) - l.viewport().max.y - TURN_BAR).abs() < 0.01);
			assert!(l.viewport().height() >= w * 0.72);
		}
	}

	#[test]
	fn phone_benches_use_four_slots_without_overlapping_the_board() {
		for (w, h) in [(320., 568.), (390., 844.), (430., 932.), (768., 1024.)] {
			let l = Layout::new(w, h);
			assert!(l.phone);
			for player in [Player::One, Player::Two] {
				for count in 1usize..=12 {
					for i in 0..count {
						let mut visible = 0;
						for page in 0..count.div_ceil(RACK_SIZE) {
							let Some((pos, r)) = l.rack_slot(player, i, count, false, page) else {
								continue;
							};
							let y = h * 0.5 - pos.y;
							let x = w * 0.5 + pos.x;
							assert!(r >= 24. && x - r >= GUTTER && x + r <= w - GUTTER);
							let top = y - r * (1. + 2. * apa_kan_tile_art::eclipse::RISE);
							assert!(top >= l.seat_top(player) + Layout::name_height(h));
							assert!(y + r <= l.seat_top(player) + Layout::seat_height(w, h));
							assert!(y + r <= l.viewport().min.y || top >= l.viewport().max.y);
							visible += 1;
						}
						assert_eq!(visible, 1);
					}
				}
			}
		}
	}

	#[test]
	fn removing_the_last_item_on_a_page_reveals_the_previous_page() {
		let l = Layout::new(390., 844.);
		assert!(l.rack_slot(Player::One, 3, 5, false, 1).is_none());
		assert_eq!(
			l.rack_slot(Player::One, 3, 4, false, 1),
			l.rack_slot(Player::One, 3, 4, false, 0)
		);
	}
}
