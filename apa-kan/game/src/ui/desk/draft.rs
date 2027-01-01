//! Only totals for the acting seat are shown. Bench visibility for both
//! rounds is determined by SetupSession::visible_bench.
use super::*;
use crate::game::TileColor;

impl Paint<'_, '_, '_> {
	pub(super) fn draft(&mut self, play: &PlayState, s: &SetupSession) {
		let l = self.l;
		if l.phone {
			return self.phone_draft(play, s);
		}
		let x = l.x;
		let width = l.right - x;
		let y = l.top;
		let u = l.unit.min(1.);
		let compact = u < 0.84;
		let fs = if compact { 12. } else { 14. };
		let player = s.actor_player().unwrap_or(Player::One);
		let step = if matches!(s.stage, SetupStage::Extend(_)) { "RESERVES" } else { "DRAFT" };
		let choosing = s.actor_player().is_some();
		let label = if choosing {
			format!("{}   /   {step}    {} of {}", player.label(), s.selected.len(), s.need())
		} else {
			"BENCH REVEAL".into()
		};
		self.text(x, y + 1., width, fs, label, TEAL, false, Justify::Left);
		let tiles = s.visible_bench(player);
		if choosing && s.rules.is_pattern() {
			self.text(
				x,
				y - 3.,
				width,
				fs + 6.,
				if s.rules.j7() {
					format!(
						"{} pts · {} move",
						deck::bench_cost(&tiles),
						deck::movement_sum(&tiles)
					)
				} else {
					format!("Cost {}/{}", deck::bench_cost(&tiles), s.rules.bench_ring_cap)
				},
				INK,
				true,
				Justify::Right,
			);
		}
		if !compact {
			let headline =
				if choosing { format!("Choose {} tiles", s.need()) } else { "Both benches".into() };
			self.text(x, y + 21. * u, width, 36. * u, headline, INK, true, Justify::Left);
		}
		let counts = y + if compact { 24. } else { 73. * u };
		if choosing {
			self.text(
				x,
				counts,
				width,
				fs,
				format!(
					"{} rings    Zag {}/6    Braid {}/6    Bead {}/6",
					deck::ring_sum(&tiles),
					deck::zag_ring_count(&tiles),
					deck::braid_ring_count(&tiles),
					deck::bead_ring_count(&tiles)
				),
				INK,
				false,
				Justify::Left,
			);
			if s.rules.is_pattern() {
				self.color_counts(s, &tiles, counts + if compact { 26. } else { 32. }, fs);
				self.tile_costs(s);
			}
		}
		let hint = if self.desk.inspecting {
			"Choose a tile to enlarge."
		} else if !play.warning.is_empty() {
			&play.warning
		} else if !choosing {
			"Both openings are public. Next, choose four reserves."
		} else if play.remote.as_ref().is_some_and(|r| !r.online) {
			"Reconnecting. Your picks stay here."
		} else if play
			.remote
			.as_ref()
			.and_then(|r| r.session.view())
			.and_then(|v| v.draft.as_ref())
			.is_some_and(|d| d.commitments[player.index()].is_some())
		{
			"Repeat your original picks in order."
		} else if matches!(s.stage, SetupStage::Opening(_)) {
			"Pick seven in secret, then four after reveal."
		} else {
			"Add four to your revealed bench."
		};
		let hint_y = if compact { counts + 41. } else { counts + 47. };
		self.text(
			x,
			hint_y,
			width,
			fs,
			hint,
			if play.warning.is_empty() { MUTED } else { RUST },
			false,
			Justify::Left,
		);

		let confirm_y = l.h / 2. - l.confirm().y;
		if s.can_confirm() {
			let text = if play.remote.is_some() { "Lock in picks" } else { "Confirm" };
			self.button(x, confirm_y, width, text, Command::Confirm, true);
		} else {
			self.text(
				x,
				confirm_y - 10.,
				width,
				15.,
				format!("{} left to choose", s.need().saturating_sub(s.selected.len())),
				MUTED,
				false,
				Justify::Center,
			);
		}
		for p in [Player::One, Player::Two] {
			let py = l.player_y(p);
			self.line(x, py, width, 1., RULE);
			self.text(
				x,
				py + 12. * u,
				width,
				24. * u,
				format!("{} bench", p.label()),
				INK,
				true,
				Justify::Left,
			);
		}
	}

	fn color_counts(&mut self, s: &SetupSession, tiles: &[Tile], y: f32, fs: f32) {
		let l = self.l;
		let step = (l.right - l.x + 6.) / 6.;
		let cap = s.rules.bench_color_ring_cap;
		for (i, (color, n)) in
			TileColor::ALL.into_iter().zip(deck::color_ring_counts(tiles)).enumerate()
		{
			let x = l.x + step * i as f32;
			let full = cap > 0 && n >= u32::from(cap);
			let mut row = area(x - 3., y - 10., step - 1., 20.);
			row.align_items = AlignItems::Center;
			row.column_gap = Val::Px(3.);
			row.padding.left = Val::Px(3.);
			row.border_radius = BorderRadius::all(Val::Px(7.));
			self.c
				.spawn((Chrome, row, BackgroundColor(if full { INK } else { Color::NONE })))
				.with_children(|row| {
					row.spawn((
						Node {
							width: Val::Px(12.),
							height: Val::Px(12.),
							border_radius: BorderRadius::all(Val::Px(6.)),
							border: UiRect::all(Val::Px(1.)),
							..default()
						},
						BorderColor::all(INK),
						BackgroundColor(art::pigment(self.palette, color)),
					));
					row.spawn((
						Text::new(format!("{n}/{cap}")),
						ui_text_font(self.f, fs),
						TextColor(if full { PAPER } else { INK }),
						TextLayout::no_wrap(),
					));
				});
		}
	}
	fn tile_costs(&mut self, s: &SetupSession) {
		let l = self.l;
		let pool = s.pool_tiles();
		for (i, tile) in pool.iter().enumerate() {
			let (pos, r) = l.grid(i, pool.len());
			let x = l.w / 2. + pos.x + r * 0.84;
			let y = l.h / 2. - pos.y + r * 0.84;
			let radius = (r * 0.38).clamp(8., 13.);
			let selected = s.selected.contains(&i);
			// Rebuilding the HUD can reverse sibling draw order. Keep the price
			// inside its badge so the background always paints first.
			let mut badge = area(x - radius, y - radius, radius * 2., radius * 2.);
			badge.border_radius = BorderRadius::all(Val::Px(radius));
			badge.justify_content = JustifyContent::Center;
			badge.align_items = AlignItems::Center;
			let fs = (radius * 1.14).min(14.);
			let sign = if selected { "-" } else { "+" };
			self.c
				.spawn((Chrome, badge, BackgroundColor(if selected { TEAL } else { PAPER })))
				.with_children(|p| {
					p.spawn((
						Text::new(format!("{sign}{}", tile.cost())),
						ui_text_font(self.f, fs),
						TextColor(if selected { PAPER } else { INK }),
						TextLayout::no_wrap(),
					));
				});
		}
	}
}

// Keep the view local to a single prompt. Indices in the pool and in the
// selected list always refer to the full, unfiltered draft.
#[derive(Clone, Copy, Default, Hash)]
pub(in crate::ui) struct PhoneDraft {
	cost: Option<u8>,
	page: usize,
	hand: [usize; 2],
	opponent: bool,
	limits: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DraftCommand {
	Cost(Option<u8>),
	Pool(usize),
	Hand(Player, bool),
	Switch,
	Limits,
}

const HAND: usize = 4;
const COLUMNS: usize = 3;

#[derive(Clone, Copy)]
struct Gallery {
	l: Layout,
	start: f32,
	end: f32,
	rows: usize,
	step: f32,
	tray: f32,
}

impl Gallery {
	fn new(l: Layout, limits: bool) -> Self {
		let start = l.header + if limits { 179. } else { 139. };
		let tray = ((l.w - 24.) / HAND as f32).min(l.h * 0.128).min(98.);
		let end = l.h - 64. - tray - 38.;
		let height = (end - start).max(1.);
		let width = ((l.w - 24.) / COLUMNS as f32).min(156.);
		let rows = (height / (width * 0.89)).floor().clamp(1., 5.) as usize;
		let step = width.min(height / rows as f32);
		Self { l, start, end, rows, step, tray }
	}
	fn capacity(self) -> usize {
		self.rows * COLUMNS
	}
	fn cell(self, i: usize) -> (Vec2, f32) {
		let x = self.l.w * 0.5 + (i % COLUMNS) as f32 * self.step - self.step;
		let y = (self.start + self.end) * 0.5
			+ ((i / COLUMNS) as f32 - (self.rows - 1) as f32 * 0.5) * self.step;
		(self.l.world(Vec2::new(x, y + self.step * 0.04)), self.step * 0.4)
	}
	fn hand_y(self, p: Player, reveal: bool) -> f32 {
		if reveal {
			self.l.h * if p == Player::One { 0.38 } else { 0.69 }
		} else {
			self.l.h - 64. - self.tray * 0.5
		}
	}
	fn slot(self, p: Player, index: usize, reveal: bool) -> (Vec2, f32) {
		let x = self.l.w * 0.5 + ((index % HAND) as f32 - 1.5) * self.tray;
		(self.l.world(Vec2::new(x, self.hand_y(p, reveal) + self.tray * 0.05)), self.tray * 0.41)
	}
	fn arrow(self, forward: bool) -> Vec2 {
		Vec2::new(self.l.right - if forward { 17. } else { 98. }, self.l.header + 15.)
	}
}

fn shift(page: usize, pages: usize, forward: bool) -> usize {
	if forward {
		(page + 1).min(pages.saturating_sub(1))
	} else {
		page.saturating_sub(1)
	}
}

impl SetupSession {
	fn showing_hand(&self, p: Player) -> bool {
		match self.stage {
			SetupStage::Opening(actor) => actor == p,
			SetupStage::Extend(actor) => (p == actor) != self.phone.opponent,
			SetupStage::Reveal => true,
			SetupStage::Done => false,
		}
	}

	fn page_items(&self) -> Vec<(usize, Tile)> {
		self.pool_tiles()
			.into_iter()
			.enumerate()
			.filter(|(_, t)| self.phone.cost.is_none_or(|cost| t.cost() == cost))
			.collect()
	}

	fn pages(&self, g: Gallery) -> (usize, usize) {
		let count = self.page_items().len().div_ceil(g.capacity()).max(1);
		(self.phone.page.min(count - 1), count)
	}

	fn hand_pages(&self, p: Player) -> (usize, usize) {
		let count = self.visible_bench(p).len().div_ceil(HAND).max(1);
		(self.phone.hand[p.index()].min(count - 1), count)
	}

	fn cells(&self, g: Gallery) -> impl Iterator<Item = (usize, Tile, (Vec2, f32))> {
		let skip = self.pages(g).0 * g.capacity();
		self.page_items()
			.into_iter()
			.skip(skip)
			.take(g.capacity())
			.enumerate()
			.map(move |(cell, (i, t))| (i, t, g.cell(cell)))
	}

	pub(super) fn phone_pieces(&self, l: Layout) -> Vec<Piece> {
		let g = Gallery::new(l, self.phone.limits);
		let mut out = Vec::new();
		// Selection lives on the card so it cannot be mistaken for a third ring.
		for (_, tile, (pos, r)) in self.cells(g) {
			out.push(Piece { tile, pos, r, selected: false, board: false });
		}
		for p in [Player::One, Player::Two] {
			if !self.showing_hand(p) {
				continue;
			}
			let skip = self.hand_pages(p).0 * HAND;
			for (i, tile) in self.visible_bench(p).into_iter().skip(skip).take(HAND).enumerate() {
				let (pos, r) = g.slot(p, i, self.stage == SetupStage::Reveal);
				out.push(Piece { tile, pos, r, selected: false, board: false });
			}
		}
		out
	}

	pub(in crate::ui) fn draft_hit(&self, l: Layout, pos: Vec2) -> Option<usize> {
		let g = Gallery::new(l, self.phone.limits);
		if let Some((i, ..)) = self.cells(g).find(|(_, _, (p, r))| p.distance(pos) <= r + 4.) {
			return Some(i);
		}
		// Only this round's picks can be undone. Never toggle a committed
		// opening, including when it has identical art to a reserve.
		let p = self.actor_player()?;
		if !self.showing_hand(p) {
			return None;
		}
		let skip = self.hand_pages(p).0 * HAND;
		let opening = self.committed_tiles(p).len();
		(0..HAND).find_map(|slot| {
			let (point, r) = g.slot(p, slot, false);
			if pos.distance(point) > r + 4. {
				return None;
			}
			self.selected.get((skip + slot).checked_sub(opening)?).copied()
		})
	}

	pub(in crate::ui) fn follow_pick(&mut self) {
		if let Some(p) = self.actor_player() {
			self.phone.opponent = false;
			self.phone.hand[p.index()] = self.visible_bench(p).len().saturating_sub(1) / HAND;
		}
	}

	pub(super) fn draft_command(&mut self, cmd: DraftCommand) {
		match cmd {
			DraftCommand::Cost(cost) => {
				self.phone.cost = cost;
				self.phone.page = 0;
			}
			DraftCommand::Pool(page) => self.phone.page = page,
			DraftCommand::Hand(p, forward) => {
				let (page, count) = self.hand_pages(p);
				self.phone.hand[p.index()] = shift(page, count, forward);
			}
			DraftCommand::Limits => self.phone.limits = !self.phone.limits,
			DraftCommand::Switch => self.phone.opponent = !self.phone.opponent,
		}
	}

	pub(super) fn swipe_draft(&mut self, l: Layout, start: Vec2, forward: bool) -> bool {
		if !l.phone {
			return false;
		}
		let g = Gallery::new(l, self.phone.limits);
		let reveal = self.stage == SetupStage::Reveal;
		for p in [Player::One, Player::Two] {
			let top = g.hand_y(p, reveal) - g.tray / 2.;
			if self.showing_hand(p) && (top - 38. ..top + g.tray + 5.).contains(&start.y) {
				self.draft_command(DraftCommand::Hand(p, forward));
				return true;
			}
		}
		if !reveal && (l.header..g.end).contains(&start.y) {
			let (page, count) = self.pages(g);
			self.phone.page = shift(page, count, forward);
			return true;
		}
		false
	}

	// The local smoke driver must exercise the real navigation controls.
	// The hosted smoke hook never publishes these suggested actions.
	pub(in crate::ui) fn draft_clicks(&self, l: Layout) -> Vec<Vec2> {
		let g = Gallery::new(l, self.phone.limits);
		let mut order: Vec<_> = self.page_items().into_iter().enumerate().collect();
		let page = self.pages(g).0;
		order.sort_by_key(|(index, (_, tile))| {
			((index / g.capacity()).abs_diff(page), std::cmp::Reverse(tile.cost()))
		});
		for (index, (i, _)) in order {
			if self.selected.contains(&i) || self.clone().toggle(i).is_err() {
				continue;
			}
			let target = index / g.capacity();
			let mut clicks = vec![l.world(g.arrow(target > page)); page.abs_diff(target)];
			clicks.push(g.cell(index % g.capacity()).0);
			return clicks;
		}
		Vec::new()
	}
}

impl Paint<'_, '_, '_> {
	fn draft_button(
		&mut self,
		center: Vec2,
		width: f32,
		text: &str,
		command: DraftCommand,
		active: bool,
	) {
		let x = center.x - width / 2.;
		let y = center.y;
		self.desk
			.buttons
			.push((Rect::new(x, y - 18., x + width, y + 18.), Command::Draft(command)));
		let mut n = area(x, y - 16., width, 32.);
		n.border_radius = BorderRadius::all(Val::Px(16.));
		n.align_items = AlignItems::Center;
		n.justify_content = JustifyContent::Center;
		let arrow = matches!(command, DraftCommand::Pool(_) | DraftCommand::Hand(..));
		if !arrow {
			n.border = UiRect::all(Val::Px(1.));
		}
		self.c
			.spawn((
				Chrome,
				Button,
				n,
				BorderColor::all(if active { TEAL } else { RULE }),
				BackgroundColor(if active {
					TEAL
				} else if arrow {
					Color::NONE
				} else {
					Color::srgb_u8(255, 254, 247)
				}),
			))
			.with_children(|p| {
				p.spawn((
					Text::new(text.to_string()),
					ui_text_font(self.f, if arrow { 23. } else { 14. }),
					TextColor(if active { PAPER } else { TEAL }),
					TextLayout::no_wrap(),
				));
			});
	}

	fn draft_arrows(&mut self, y: f32, page: usize, pages: usize, hand: Option<Player>) {
		let g = Gallery::new(self.l, false);
		if pages == 1 {
			return;
		}
		for (forward, arrow) in [(false, "‹"), (true, "›")] {
			if (forward && page + 1 == pages) || (!forward && page == 0) {
				continue;
			}
			let cmd = hand.map_or(DraftCommand::Pool(shift(page, pages, forward)), |p| {
				DraftCommand::Hand(p, forward)
			});
			self.draft_button(Vec2::new(g.arrow(forward).x, y), 34., arrow, cmd, false);
		}
		self.text(
			self.l.right - 79.,
			y - 9.,
			43.,
			13.,
			format!("{}/{}", page + 1, pages),
			MUTED,
			false,
			Justify::Center,
		);
	}

	fn phone_tray(&mut self, s: &SetupSession, p: Player) {
		let l = self.l;
		let g = Gallery::new(l, s.phone.limits);
		let reveal = s.stage == SetupStage::Reveal;
		let y = g.hand_y(p, reveal) - g.tray * 0.5 - 19.;
		let bench = s.visible_bench(p);
		let (page, pages) = s.hand_pages(p);
		self.draft_arrows(y, page, pages, Some(p));
		let extend = matches!(s.stage, SetupStage::Extend(_));
		let label = if reveal || s.phone.opponent {
			format!("{} opening", p.label())
		} else {
			format!("YOUR PICKS  ·  {}/{}", s.selected.len(), s.need())
		};
		self.text(
			l.x,
			y - 9.,
			150.,
			if extend { 11. } else { 13. },
			label,
			TEAL,
			false,
			Justify::Left,
		);
		if extend {
			let label = if s.phone.opponent { "My picks" } else { "Opponent" };
			self.draft_button(Vec2::new(l.x + 133., y), 74., label, DraftCommand::Switch, false);
		}
		if !extend && !reveal && pages == 1 {
			self.text(
				l.x,
				y - 9.,
				l.right - l.x,
				13.,
				"Hold to inspect",
				MUTED,
				false,
				Justify::Right,
			);
		}
		let shown = bench.len().saturating_sub(page * HAND).min(HAND);
		let slots = if reveal || s.phone.opponent {
			shown
		} else {
			(s.committed_tiles(p).len() + s.need()).saturating_sub(page * HAND).min(HAND)
		};
		for i in shown..slots {
			let (pos, r) = g.slot(p, i, false);
			let x = l.w * 0.5 + pos.x;
			let y = l.h * 0.5 - pos.y;
			let mut n = area(x - r, y - r, r * 2., r * 2.);
			n.border_radius = BorderRadius::all(Val::Px(r));
			n.border = UiRect::all(Val::Px(1.));
			n.align_items = AlignItems::Center;
			n.justify_content = JustifyContent::Center;
			self.c.spawn((Chrome, n, BorderColor::all(RULE))).with_children(|p| {
				p.spawn((
					Text::new(format!("{}", page * HAND + i + 1)),
					ui_text_font(self.f, 14.),
					TextColor(MUTED),
				));
			});
		}
	}

	// Each color has a single meter. The ticks of the progress bar above
	// count tiles, while these meters count the rings on those tiles.
	fn color_meters(&mut self, s: &SetupSession, tiles: &[Tile], y: f32) {
		let cap = u32::from(s.rules.bench_color_ring_cap);
		if cap == 0 {
			return;
		}
		let step = (self.l.right - self.l.x + 10.) / 6.;
		for (i, (color, n)) in
			TileColor::ALL.into_iter().zip(deck::color_ring_counts(tiles)).enumerate()
		{
			let x = self.l.x + i as f32 * step;
			let ink = art::pigment(self.palette, color);
			let w = step - 25.;
			self.disc(x + 5., y, 5., ink);
			if n >= cap {
				self.disc(x + 5., y, 2.5, PAPER);
			}
			self.line(x + 14., y - 1.5, w, 3., RULE);
			if n > 0 {
				self.line(x + 14., y - 1.5, w * (n.min(cap) as f32 / cap as f32), 3., ink);
			}
		}
	}

	fn phone_draft(&mut self, play: &PlayState, s: &SetupSession) {
		let l = self.l;
		let x = l.x;
		let width = l.right - x;
		let y = l.header;
		let g = Gallery::new(l, s.phone.limits);
		if let Some(p) = s.actor_player() {
			let open = matches!(s.stage, SetupStage::Opening(_));
			let tiles = s.visible_bench(p);
			let stage = if open { "SECRET DRAFT   /   1 OF 2" } else { "RESERVES   /   2 OF 2" };
			self.text(
				x,
				y + 7.,
				width,
				if l.w < 350. { 11. } else { 12. },
				format!("{}   /   {stage}", p.label()),
				TEAL,
				false,
				Justify::Left,
			);
			self.text(
				x,
				y + 24.,
				width,
				if l.w < 350. { 24. } else { 28. },
				match s.need() {
					7 => "Choose seven".into(),
					4 => "Choose four".into(),
					n => format!("Choose {n}"),
				},
				INK,
				true,
				Justify::Left,
			);
			if s.rules.is_pattern() {
				self.text(
					x,
					y + 29.,
					width,
					if l.w < 350. { 18. } else { 21. },
					if s.rules.j7() {
						format!(
							"{} pts · {} move",
							deck::bench_cost(&tiles),
							deck::movement_sum(&tiles)
						)
					} else {
						format!("{} / {} pts", deck::bench_cost(&tiles), s.rules.bench_ring_cap)
					},
					TEAL,
					false,
					Justify::Right,
				);
			}
			let step = (width + 4.) / s.need().max(1) as f32;
			for i in 0..s.need() {
				self.line(
					x + i as f32 * step,
					y + 62.,
					step - 4.,
					4.,
					if i < s.selected.len() { TEAL } else { RULE },
				);
			}

			let hint = if self.desk.inspecting {
				"Choose a tile to enlarge.".to_string()
			} else if !play.warning.is_empty() {
				let message = play.warning.trim_start_matches("Pick rejected · ");
				if message.starts_with("no legal extension") {
					"That choice leaves no legal bench.".into()
				} else if message.chars().count() > 42 {
					format!("{}…", message.chars().take(41).collect::<String>())
				} else {
					message.to_string()
				}
			} else if play.remote.as_ref().is_some_and(|r| !r.online) {
				"Reconnecting. Your picks stay here.".into()
			} else if play
				.remote
				.as_ref()
				.and_then(|r| r.session.view())
				.and_then(|v| v.draft.as_ref())
				.is_some_and(|d| d.commitments[p.index()].is_some())
			{
				"Repeat your original picks in order.".into()
			} else {
				String::new()
			};
			let (page, pages) = s.pages(g);
			self.draft_arrows(g.arrow(true).y, page, pages, None);
			let mid = y + 91.;
			let scale = (width / 326.).min(1.);
			for (offset, w, label, cost) in [
				(36., 72., "All tiles", None),
				(108., 56., "1 pt", Some(1)),
				(174., 60., "2 pts", Some(2)),
			] {
				self.draft_button(
					Vec2::new(x + offset * scale, mid),
					w * scale,
					label,
					DraftCommand::Cost(cost),
					s.phone.cost == cost,
				);
			}
			if s.rules.is_pattern() {
				self.draft_button(
					Vec2::new(l.right - 36., mid),
					72.,
					"Limits",
					DraftCommand::Limits,
					s.phone.limits,
				);
				if s.phone.limits {
					self.color_counts(s, &tiles, y + 126., 13.);
					self.text(
						x,
						y + 145.,
						width,
						13.,
						format!(
							"Zag  {}/6      Braid  {}/6      Bead  {}/6",
							deck::zag_ring_count(&tiles),
							deck::braid_ring_count(&tiles),
							deck::bead_ring_count(&tiles)
						),
						MUTED,
						false,
						Justify::Center,
					);
				} else {
					self.color_meters(s, &tiles, y + 124.);
				}
			}
			if !hint.is_empty() {
				let top = if s.phone.limits { y + 141. } else { y + 109. };
				self.line(x, top, width, 29., PAPER);
				self.text(
					x,
					top + 5.,
					width,
					if l.w < 350. { 11. } else { 13. },
					hint,
					if play.warning.is_empty() { MUTED } else { RUST },
					false,
					Justify::Left,
				);
			}
			if s.page_items().is_empty() {
				self.text(
					x,
					(g.start + g.end) / 2. - 12.,
					width,
					15.,
					"No tiles at this cost.",
					MUTED,
					false,
					Justify::Center,
				);
			}
			for (i, tile, (pos, r)) in s.cells(g) {
				let selected = s.selected.contains(&i);
				let cx = l.w / 2. + pos.x;
				let cy = l.h / 2. - pos.y;
				let mut chosen = tiles.clone();
				chosen.push(tile);
				let blocked = !selected
					&& !with_bench_caps(&s.rules, || deck::bench_cap_reason(&chosen)).is_empty();
				if selected {
					let side = r * 2.28;
					let mut n = area(cx - side / 2., cy - side / 2., side, side);
					n.border_radius = BorderRadius::all(Val::Px(13.));
					n.border = UiRect::all(Val::Px(1.));
					self.c.spawn((
						Chrome,
						n,
						BorderColor::all(TEAL),
						BackgroundColor(TEAL.with_alpha(0.075)),
					));
				}
				if blocked {
					self.disc(cx, cy, r, PAPER.with_alpha(0.62));
				}
				self.draft_badge(
					Vec2::new(cx + r * 0.82, cy + r * 0.78),
					if selected { TEAL } else { PAPER },
					if selected { PAPER } else { INK },
					tile.cost().to_string(),
				);
				let badge = Vec2::new(cx - r * 0.86, cy - r * 0.84);
				if selected {
					self.disc(badge.x, badge.y, 10., TEAL);
					// Draw the check in two strokes. The bundled typeface lacks this glyph.
					for (dx, dy, w, angle) in [(-3., 1., 5., 45.), (2., -0.5, 10., -53.)] {
						self.c.spawn((
							Chrome,
							area(badge.x + dx - w * 0.5, badge.y + dy - 1., w, 2.),
							UiTransform::from_rotation(Rot2::degrees(angle)),
							BackgroundColor(PAPER),
						));
					}
				} else if blocked {
					self.draft_badge(badge, RUST, PAPER, "×".into());
				}
			}
			self.line(x, g.end, width, 1., RULE);
		} else {
			self.text(x, y + 14., width, 26., "Both openings", INK, true, Justify::Left);
			self.text(
				x,
				y + 54.,
				width,
				14.,
				"Choose four more after reveal.",
				MUTED,
				false,
				Justify::Left,
			);
		}
		for p in [Player::One, Player::Two] {
			if s.showing_hand(p) {
				self.phone_tray(s, p);
			}
		}
		let cy = l.h / 2. - l.confirm().y;
		if s.can_confirm() {
			let label = if play.remote.is_some() { "Lock in picks" } else { "Confirm" };
			self.button(x, cy, width, label, Command::Confirm, true);
		} else {
			let mut n = area(x, cy - 22., width, 44.);
			n.align_items = AlignItems::Center;
			n.justify_content = JustifyContent::Center;
			n.border_radius = BorderRadius::all(Val::Px(9.));
			self.c
				.spawn((Chrome, n, BackgroundColor(Color::srgb(0.87, 0.91, 0.88))))
				.with_children(|p| {
					p.spawn((
						Text::new(format!(
							"Choose {} more",
							s.need().saturating_sub(s.selected.len())
						)),
						ui_text_font(self.f, 15.),
						TextColor(MUTED),
					));
				});
		}
	}

	fn draft_badge(&mut self, pos: Vec2, bg: Color, fg: Color, text: String) {
		let mut n = area(pos.x - 11., pos.y - 11., 22., 22.);
		n.align_items = AlignItems::Center;
		n.justify_content = JustifyContent::Center;
		n.border_radius = BorderRadius::all(Val::Px(11.));
		n.border = UiRect::all(Val::Px(1.));
		self.c
			.spawn((
				Chrome,
				n,
				BorderColor::all(if bg == PAPER { RULE } else { bg }),
				BackgroundColor(bg),
			))
			.with_children(|p| {
				p.spawn((
					Text::new(text),
					ui_text_font(self.f, 14.),
					TextColor(fg),
					TextLayout::no_wrap(),
				));
			});
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::{Emblem, RingType};

	#[test]
	fn reserve_preview_rejects_eighteen_points_and_keeps_the_revealed_seven() {
		// Six doubles and four singles leave one point for the final pick.
		// A single with Zs costs two, a double with Rosette costs one.
		let mut picker = None;
		let p = Player::One;
		let opening = (0..7).collect();
		SetupSession::hosted_prompt(
			&mut picker,
			RuleSet::developed_c(),
			p,
			12,
			apa_kan_view::DraftRound::Extend,
			[opening, Vec::new()],
			(Some([11, 22]), &[vec![], vec![]]),
		);
		let Some(mut s) = picker else { panic!("missing picker") };
		assert_eq!(s.decks, deck::starter_decks(&RuleSet::developed_c(), [11, 22]));
		let tile = |i: usize, n: usize| {
			Tile::with_typed_rings(
				i as u32 + 1,
				p,
				&[(TileColor::ALL[i % 6], RingType::Normal); 3][..n],
				n as u8,
				1,
			)
		};

		s.decks[0] = (0..27)
			.map(|i| match i {
				0..6 => tile(i, 2),
				6..10 => tile(i, 1),
				10 => tile(i, 1).with_emblem(Emblem::TwoZagZs),
				11 => tile(i, 2).with_emblem(Emblem::Rosette),
				_ => tile(i, 3).with_emblem(Emblem::Blocker),
			})
			.collect();
		let before = s.pick7.clone();
		for i in 0..3 {
			assert_eq!(s.toggle(i), Ok(()));
		}
		let mut rejected = s.visible_bench(p);
		rejected.push(s.pool_tiles()[3]);
		assert_eq!((deck::ring_sum(&rejected), deck::bench_cost(&rejected)), (17, 18));
		assert!(s.toggle(3).is_err_and(|reason| reason.contains("cost 18/17")));
		assert_eq!(s.selected, [0, 1, 2]);
		assert!(!s.can_confirm());
		assert_eq!(s.toggle(4), Ok(()));
		let allowed = s.visible_bench(p);
		assert_eq!((deck::ring_sum(&allowed), deck::bench_cost(&allowed)), (18, 17));
		assert_eq!(s.bench_indices(), Ok(vec![7, 8, 9, 11]));
		assert_eq!(s.pick7, before);
	}

	#[test]
	fn phone_pages_keep_the_original_indices_and_fit_above_the_tray() {
		let mut s = SetupSession::begin(&GameConfig::default()).unwrap();
		for (w, h, limits) in [
			(320., 568., false),
			(320., 568., true),
			(390., 844., false),
			(390., 844., true),
			(768., 1024., false),
		] {
			s.phone.limits = limits;
			let l = Layout::new(w, h);
			let g = Gallery::new(l, s.phone.limits);
			for cost in [None, Some(1), Some(2)] {
				s.draft_command(DraftCommand::Cost(cost));
				let filtered = s.page_items();
				let mut seen = Vec::new();
				let (_, pages) = s.pages(g);
				for page in 0..pages {
					assert_eq!(s.pages(g).0, page);
					for (i, tile, (pos, r)) in s.cells(g) {
						assert!(r >= 35.);
						let top = h / 2. - pos.y - r * (1. + 2. * apa_kan_tile_art::eclipse::RISE);
						assert!(top > g.start && h / 2. - pos.y + r < g.end);
						assert_eq!(s.draft_hit(l, pos), Some(i));
						assert_eq!(s.pool_tiles()[i], tile);
						seen.push((i, tile));
					}
					assert!(s.swipe_draft(l, Vec2::new(w / 2., g.start + 16.), true));
				}
				assert_eq!(s.pages(g).0, pages - 1);
				assert_eq!(seen, filtered);
			}
		}
	}

	#[test]
	fn draft_tray_scroll_does_not_leak_secret_picks_or_undo_a_committed_tile() {
		let mut s = SetupSession::begin(&GameConfig::default()).unwrap();
		let p = Player::One;
		let l = Layout::new(320., 568.);
		let g = Gallery::new(l, s.phone.limits);
		assert!(s.swipe_draft(l, g.arrow(true), true));
		assert_eq!(s.pages(g).0, 1);
		assert!(s.swipe_draft(l, g.arrow(false), false));
		assert_eq!(s.pages(g).0, 0);
		// Exercise the same taps as a local smoke run, including page turns.
		while !s.can_confirm() {
			let clicks = s.draft_clicks(l);
			let (tile, arrows) = clicks.split_last().expect("a legal choice exists");
			for &pos in arrows {
				assert!(s.swipe_draft(
					l,
					Vec2::new(50., g.start + 10.),
					pos.x == l.world(g.arrow(true)).x
				));
			}
			let i = s.draft_hit(l, *tile).unwrap();
			s.toggle(i).unwrap();
			s.follow_pick();
		}
		let pool_page = s.pages(g).0;
		assert_eq!(s.hand_pages(p), (1, 2));
		assert_eq!(s.draft_hit(l, g.slot(p, 0, false).0), Some(s.selected[4]));
		assert!(s.swipe_draft(l, Vec2::new(120., g.hand_y(p, false)), false));
		assert_eq!(s.draft_hit(l, g.slot(p, 0, false).0), Some(s.selected[0]));
		assert!(s.swipe_draft(l, Vec2::new(120., g.end + 19.), true));
		assert_eq!(s.hand_pages(p).0, 1);
		assert_eq!(s.pages(g).0, pool_page);
		s.confirm_human().unwrap();
		assert_eq!(s.pages(g).0, 0);
		assert!(s.phone_pieces(l).iter().all(|piece| piece.tile.owner == p.other()));
		s.pick7[p.other().index()] = (0..7).collect();
		s.stage = SetupStage::Extend(p);
		assert!(s.draft_hit(l, g.slot(p, 0, false).0).is_none());
		s.draft_command(DraftCommand::Switch);
		assert!(s.showing_hand(p.other()));
		assert!(s.draft_hit(l, g.slot(p.other(), 0, false).0).is_none());
	}

	#[test]
	fn picker_and_bench_clear_the_header_and_the_confirm_button() {
		for (w, h) in [(960., 540.), (1280., 800.)] {
			let l = Layout::new(w, h);
			assert_eq!(l.board.y, (h + l.header) * 0.5);
			assert!(l.board.y - 2.23 * l.scale >= l.header);
			for n in [27, 20] {
				for i in 0..n {
					let (pos, r) = l.grid(i, n);
					let y = h / 2. - pos.y;
					assert!(y - r > l.header && y + r < h);
					assert_eq!(hit_setup_grid(n, &l.view(n, false), pos), Some(i));
				}
			}
			for p in [Player::One, Player::Two] {
				for i in 0..11 {
					let (pos, r) = l.rack(p, i, 11, false);
					assert!(pos.y - r > l.confirm().y + 22.);
				}
			}
		}
	}
}
