//! Shared phone geometry for rendering, hitting, swiping and smoke coordinates.
use super::*;

pub(in crate::ui) const RACK_SIZE: usize = 4;
const GUTTER: f32 = 36.;

impl Layout {
	pub(super) fn row_height(w: f32, h: f32) -> f32 {
		((w - 2. * GUTTER) / RACK_SIZE as f32).min((h * 0.096).clamp(46., 88.))
	}

	pub(super) fn status_height(h: f32) -> f32 {
		if h < 700. {
			28.
		} else {
			56.
		}
	}

	pub(super) fn phone_viewport(w: f32, h: f32, top: f32) -> Rect {
		let seat = 28. + Self::row_height(w, h);
		Rect::new(0., top + seat, w, h - 88. - seat - Self::status_height(h))
	}

	// Bounds in logical screen coordinates. The board root has its own
	// transform, but the controls, hands and clock never move with it.
	pub(in crate::ui) fn viewport(&self) -> Rect {
		if self.phone {
			Self::phone_viewport(self.w, self.h, self.top)
		} else {
			Rect::new(0., self.header + self.strip, self.split, self.h)
		}
	}

	pub(in crate::ui) fn mask_board(&self, c: &mut Commands) {
		let v = self.viewport();
		// Opaque world sprites sit between BoardRoot and screen-space tiles.
		for (point, size) in [
			(Vec2::new(self.w / 2., v.min.y / 2.), Vec2::new(self.w, v.min.y)),
			(Vec2::new(self.w / 2., (v.max.y + self.h) / 2.), Vec2::new(self.w, self.h - v.max.y)),
			(Vec2::new((v.max.x + self.w) / 2., self.h / 2.), Vec2::new(self.w - v.max.x, self.h)),
		] {
			if size.min_element() > 0. {
				c.spawn((
					DynamicView,
					Sprite::from_color(PAPER, size),
					Transform::from_translation(self.world(point).extend(-50.)),
				));
			}
		}
	}

	fn rack_y(&self, p: Player, solo: bool) -> f32 {
		if solo {
			self.h - 43.
		} else {
			self.player_y(p) + 25. + Self::row_height(self.w, self.h) / 2.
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
		let r =
			(step * 0.445).min(if solo { 32. } else { Self::row_height(self.w, self.h) * 0.46 });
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
			let half = if solo { 40. } else { Self::row_height(self.w, self.h) / 2. + 3. };
			if (self.rack_y(p, solo) - start.y).abs() <= half {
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

	pub(super) fn camera_bar(&mut self, play: &PlayState) {
		let l = self.l;
		let y = l.viewport().max.y + 22.;
		let width = (l.w - 2. * l.x) / 3.;
		self.line(0., y - 22., l.w, 1., RULE);
		let focus = if play.selection == Selection::None && shown(play).pattern_hold().is_some() {
			"Focus Hold"
		} else {
			"Focus tile"
		};
		for (i, (label, action)) in [
			("Fit", camera::Target::Fit),
			("Last move", camera::Target::Last),
			(focus, camera::Target::Selection),
		]
		.into_iter()
		.enumerate()
		{
			let x = l.x + i as f32 * width;
			self.button(x, y, width, label, Command::Zoom(action), false);
			if i > 0 {
				self.line(x, y - 10., 1., 20., RULE)
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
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
							assert!(y + r <= l.viewport().min.y || y - r >= l.viewport().max.y);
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
