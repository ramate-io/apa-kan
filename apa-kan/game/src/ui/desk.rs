//! Shared screen geometry for rendering, keyboard traversal, touch and mouse picking.
//! Positions here are logical pixels from the upper left. Only the meshes use world space.
use super::*;
use crate::events;
use crate::puzzle::opponents::Kind;

mod book;
mod draft;
mod mobile;
pub(super) use draft::PhoneDraft;
pub(super) use mobile::RACK_SIZE;
mod status;

pub(super) const PAPER: Color = Color::srgb(0.980, 0.973, 0.937);
pub(super) const INK: Color = Color::srgb(0.078, 0.18, 0.169);
const MUTED: Color = Color::srgb_u8(58, 84, 78);
pub(super) const RULE: Color = Color::srgb(0.76, 0.81, 0.76);
pub(super) const TEAL: Color = Color::srgb_u8(6, 99, 87);
pub(super) const GOLD: Color = Color::srgb(0.99, 0.79, 0.39);
const RUST: Color = Color::srgb(0.62, 0.26, 0.1);

#[derive(Clone, Copy)]
pub(super) struct Layout {
	pub w: f32,
	pub h: f32,
	pub phone: bool,
	header: f32,
	split: f32,
	x: f32,
	right: f32,
	top: f32,
	unit: f32,
	board: Vec2,
	scale: f32,
}
impl Layout {
	pub fn new(w: f32, h: f32) -> Self {
		let phone = w < 790. && h > w * 0.95;
		let header = if phone {
			52.
		} else if h < 580. {
			56.
		} else {
			(h * 0.105).clamp(66., 92.)
		};
		let split = if phone { w } else { (w * 0.62).min(w - 306.).max(w * 0.46) };
		let inset =
			if phone { w * 0.049 } else { (w * 0.045).min((w - split - 264.).max(18.) / 2.) };
		let x = if phone { inset } else { split + inset };
		let right = w - inset;
		let unit = if phone {
			((h - header) / 780.).clamp(0.69, 1.)
		} else {
			((h - header - 40.) / 660.).clamp(0.48, 1.16)
		};
		let top = if phone {
			header + if h < 700. { 6. } else { 12. }
		} else {
			header + (h - header - 610. * unit) * 0.5
		};
		let (board, diameter) = if phone {
			let v = Self::phone_viewport(w, h, top);
			(v.center(), v.size().min_element())
		} else {
			(Vec2::new(split / 2., (h + header) * 0.5), ((h - header) * 0.94).min(split * 0.91))
		};
		Self {
			w,
			h,
			phone,
			header,
			split,
			x,
			right,
			top,
			unit,
			board,
			scale: (diameter / 4.46).max(20.),
		}
	}
	pub fn world(&self, v: Vec2) -> Vec2 {
		Vec2::new(v.x - self.w / 2., self.h / 2. - v.y)
	}
	pub fn view(&self, deck: usize, solo: bool) -> ViewLayout {
		let mut l = ViewLayout::from_window_with_deck(self.w, self.h, deck);
		let center = self.world(self.board);
		let s = self.scale;
		if solo {
			l.origin_x = 0.;
			l.origin_y = 0.;
			crate::tree_art::fit_nodes(&mut l);
			l.p1_bench_y = -self.h / 2. + 43.;
			l.bench_tile_radius = (self.w / 18.).clamp(16., 29.);
			return l;
		}
		l.origin_x = center.x;
		l.origin_y = center.y;
		l.scale = s;
		l.tile_radius = visual::TILE_RADIUS_UNITS * s;
		l.node_radius = (s * 0.066).max(4.);
		l.spawn_radius = (s * 0.080).max(5.);
		l.arc_width = (s * 0.018).max(1.55);
		l.stripe_off = (s * 0.016).max(1.3);
		l.stripe_off_center = (s * 0.013).max(1.);
		l.hitch_r = (s * 0.060).max(4.);
		l.hitch_r_center = (s * 0.052).max(3.);
		l.zag_amp = (s * 0.011).max(0.9);
		l.zag_amp_center = (s * 0.008).max(0.65);
		l.braid_amp = (s * 0.019).max(1.35);
		l.braid_amp_center = (s * 0.014).max(1.);
		l.bench_tile_radius = self.rack_radius();
		l
	}
	fn rack_radius(&self) -> f32 {
		((self.right - self.x) / 13.3)
			.min((if self.phone { 22. } else { 26. }) * self.unit)
			.max(10.)
	}
	fn player_y(&self, p: Player) -> f32 {
		if self.phone {
			self.seat_top(p)
		} else {
			self.top + (if p == Player::One { 160. } else { 362. }) * self.unit
		}
	}
	pub fn rack(&self, p: Player, index: usize, count: usize, solo: bool) -> (Vec2, f32) {
		if solo {
			let step = ((self.w - 28.) / count.max(1) as f32).min(68.);
			return (
				self.world(Vec2::new(
					self.w / 2. + (index as f32 - (count - 1) as f32 / 2.) * step,
					self.h - 43.,
				)),
				step * 0.41,
			);
		}
		let cols = count.clamp(1, 6);
		let rows = count.div_ceil(cols).max(1);
		let step = ((self.right - self.x) / cols as f32).min(66. * self.unit.max(0.8));
		let span = if self.phone { 39. } else { 45. };
		let r = self.rack_radius().min(span * self.unit / rows as f32);
		let y = self.player_y(p)
			+ (if self.phone {
				76.
			} else if rows > 1 {
				137.
			} else {
				127.
			}) * self.unit;
		let row = index / cols;
		// A raised cap adds a quarter radius to the next row.
		let center = y + (row as f32 - (rows - 1) as f32 * 0.5) * (r * 2.36);
		let px = self.x + step * (0.5 + (index % cols) as f32);
		(self.world(Vec2::new(px, center)), r)
	}
	pub fn grid(&self, i: usize, n: usize) -> (Vec2, f32) {
		let cols = 7.min(n.max(1));
		let rows = n.div_ceil(cols).max(1);
		let (top, end) = (self.header + 12., self.h - 20.);
		let step = ((self.split - 32.) / cols as f32)
			.min((end - top) / rows as f32)
			.clamp(18., 104.);
		let row = i / cols;
		let len = (n - row * cols).min(cols);
		let pos = Vec2::new(
			self.split / 2. + (i as f32 % cols as f32 - (len - 1) as f32 / 2.) * step,
			(top + end) / 2. + (row as f32 - (rows - 1) as f32 / 2.) * step,
		);
		(self.world(pos), step * 0.36)
	}
	pub fn confirm(&self) -> Vec2 {
		self.world(Vec2::new(
			(self.x + self.right) / 2.,
			if self.phone { self.h - 36. } else { self.top + 582. * self.unit },
		))
	}
	fn grave_tile(&self, section: usize, i: usize, count: usize, shared: bool) -> (Vec2, f32) {
		let row = i / 5;
		let len = (count - row * 5).min(5);
		let available = (self.w - 44.).min(454.);
		let step = if shared {
			(available / count.min(5) as f32).min(self.h * 0.28).min(204.)
		} else {
			(available / 5.).min(self.h / 8.5)
		};
		let y = if shared {
			self.h * 0.465 + if count > 5 { (row as f32 - 0.5) * step } else { 0. }
		} else {
			self.h * (0.283 + 0.30 * section as f32) + step * row as f32
		};
		let x = self.w / 2. + ((i % 5) as f32 - (len - 1) as f32 * 0.5) * step;
		(self.world(Vec2::new(x, y)), step * 0.395)
	}
	fn enlarged(&self) -> (Vec2, f32) {
		(self.world(Vec2::new(self.w / 2., self.h * 0.42)), (self.h * 0.195).min(self.w * 0.34))
	}
}
pub(super) fn shown(play: &PlayState) -> &Game {
	play.history.viewed().map(|e| &e.game).unwrap_or(&play.game)
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Panel {
	#[default]
	Board,
	Graveyard,
	Patterns,
	Placement(book::Placement),
	Help,
	Leave,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
	Draft(draft::DraftCommand),
	Invite,
	CancelReply,
	Back,
	Forward,
	Live,
	Inspect,
	Controls,
	Toggle,
	Open(Panel),
	Close,
	Leave,
	Recover,
	Page(bool),
	Rack(Player, bool),
	Zoom(camera::Target),
	Confirm,
	Pass,
}
#[derive(Clone, Copy)]
pub(super) struct Piece {
	pub tile: Tile,
	pub pos: Vec2,
	pub r: f32,
	pub selected: bool,
	pub board: bool,
}

#[derive(Resource, Default)]
pub(super) struct Desk {
	pub(super) controls: tips::Visit,
	pub(super) more: bool,
	pub(super) completion: puzzle_bar::Completion,
	panel: Panel,
	page: usize,
	inspecting: bool,
	pub enlarged: Option<Tile>,
	focus: Option<usize>,
	buttons: Vec<(Rect, Command)>,
	press: Option<(Vec2, f64)>,
	swiped: bool,
	pub(super) zoom: Option<camera::Target>,
	recent: Option<RecentTap>,
	pressed_piece: Option<Piece>,
	last_key: u64,
}
impl Desk {
	pub fn idle(&self) -> bool {
		self.press.is_none() && self.recent.is_none() && self.focus.is_none() && !self.inspecting
	}
	pub fn cancel_tap(&mut self) {
		self.recent = None;
		self.press = None;
		self.focus = None;
		self.inspecting = false;
	}
	pub fn covered(&self) -> bool {
		self.panel != Panel::Board || self.enlarged.is_some()
	}
	pub fn show_board(&self) -> bool {
		self.panel == Panel::Board
	}
	// The scrim and card are in screen space, above the live meshes. Reuse
	// the same tile renderer at inspection scale, independent of puzzle zoom.
	pub fn draw_dialog(
		&self,
		commands: &mut Commands,
		meshes: &mut Assets<Mesh>,
		materials: &mut Assets<ColorMaterial>,
		l: Layout,
		art: &art::TileArt,
		game: &Game,
	) {
		if !self.covered() {
			return;
		}
		// The overview fills the screen. Its cards and header share the same paper.
		if self.panel == Panel::Patterns && self.enlarged.is_none() {
			commands.spawn((
				DynamicView,
				Sprite::from_color(PAPER, Vec2::new(l.w, l.h)),
				Transform::from_xyz(0., 0., -10.),
			));
			return;
		}
		let z = if self.enlarged.is_some() { 10. } else { -10. };
		let size = Vec2::new(l.w.min(548.), l.h * 0.924);
		for (i, (bounds, color)) in [
			(Vec2::new(l.w, l.h), Color::srgba(0.055, 0.17, 0.15, 0.48)),
			(size + Vec2::splat(2.), MUTED),
			(size, PAPER),
		]
		.into_iter()
		.enumerate()
		{
			commands.spawn((
				DynamicView,
				Sprite::from_color(color, bounds),
				Transform::from_xyz(0., 0., z + i as f32),
			));
		}
		if let Some(tile) = self.enlarged {
			let parent = commands
				.spawn((DynamicView, Transform::from_xyz(0., 0., z + 3.), Visibility::Visible))
				.id();
			camera::set_board_parent(Some(parent));
			let (center, r) = l.enlarged();
			let detail = art.detail();
			spawn_tile(
				commands,
				meshes,
				materials,
				center,
				tile,
				r,
				if art.solo { art } else { &detail },
				puzzle_view::role(game, tile),
			);
			camera::set_board_parent(None);
		}
	}
	pub fn pieces(&self, play: &PlayState, l: Layout, view: &ViewLayout) -> Vec<Piece> {
		let mut out = Vec::new();
		let game = shown(play);
		let mut add =
			|tile, (pos, r), selected, board| out.push(Piece { tile, pos, r, selected, board });
		if self.panel == Panel::Graveyard {
			for (section, g) in visual::graveyard_sections(game).iter().enumerate() {
				for (i, &tile) in g.tiles.iter().skip(self.page * 10).take(10).enumerate() {
					let count = (g.tiles.len() - self.page * 10).min(10);
					add(
						tile,
						l.grave_tile(section, i, count, game.graveyard_is_shared()),
						false,
						false,
					)
				}
			}
		} else if self.panel == Panel::Board {
			if let Some(session) = &play.setup {
				if l.phone {
					return session.phone_pieces(l);
				}
				let pool = session.pool_tiles();
				for (i, &tile) in pool.iter().enumerate() {
					add(tile, l.grid(i, pool.len()), session.selected.contains(&i), false)
				}
				for p in [Player::One, Player::Two] {
					let bench = session.visible_bench(p);
					for (i, &tile) in bench.iter().enumerate() {
						add(tile, l.rack(p, i, bench.len(), false), false, false)
					}
				}
			} else {
				for (node, tile) in game.tiles() {
					add(
						tile,
						(world_v(view, game.board().position(node)), view.tile_radius),
						play.selection == Selection::Piece(node),
						true,
					)
				}
				for p in [Player::One, Player::Two] {
					if game.rules().solo
						&& (p == Player::Two || crate::puzzle::is_puzzle_win(game.status()))
					{
						continue;
					}
					let bench = game.bench(p);
					for (i, &tile) in bench.iter().enumerate() {
						let Some(slot) = l.rack_slot(
							p,
							i,
							bench.len(),
							game.rules().solo,
							play.rack_page[p.index()],
						) else {
							continue;
						};
						add(
							tile,
							slot,
							game.current_player() == p && play.selection == Selection::Bench(i),
							false,
						)
					}
				}
			}
		}
		out
	}
	// Keep inspection order, then include every empty puzzle site. In
	// particular, a wrong landing is just as reachable as a legal one.
	pub fn focused_site(&self, game: &Game, pieces: usize) -> Option<NodeId> {
		let index = self.focus?.checked_sub(pieces)?;
		(0..game.board().node_count() as NodeId)
			.filter(|&id| game.tile_at(id).is_none())
			.nth(index)
	}
	pub fn highlighted(&self, i: usize) -> bool {
		self.focus == Some(i) && self.enlarged.is_none()
	}
	pub fn draw_key(&self) -> u64 {
		use std::hash::{Hash, Hasher};
		let mut h = std::collections::hash_map::DefaultHasher::new();
		self.panel.hash(&mut h);
		self.controls.in_header.hash(&mut h);
		self.page.hash(&mut h);
		self.focus.hash(&mut h);
		self.enlarged.map(|t| t.id).hash(&mut h);
		h.finish()
	}
}

#[derive(Component)]
pub(super) struct Chrome;

struct Paint<'a, 'w, 's> {
	c: &'a mut Commands<'w, 's>,
	f: &'a UiFont,
	desk: &'a mut Desk,
	local: Option<Player>,
	palette: visual::RingPalette,
	l: Layout,
}
fn area(x: f32, y: f32, w: f32, h: f32) -> Node {
	Node {
		position_type: PositionType::Absolute,
		left: Val::Px(x),
		top: Val::Px(y),
		width: Val::Px(w),
		height: Val::Px(h),
		..default()
	}
}
impl Paint<'_, '_, '_> {
	fn text(
		&mut self,
		x: f32,
		y: f32,
		w: f32,
		s: f32,
		value: impl Into<String>,
		color: Color,
		serif: bool,
		justify: Justify,
	) {
		let font = if serif { ui_title_font(self.f, s) } else { ui_text_font(self.f, s) };
		self.c.spawn((
			Chrome,
			Text::new(value),
			font,
			TextColor(color),
			TextLayout::justify(justify),
			Node { height: Val::Auto, ..area(x, y, w, 0.) },
		));
	}
	fn line(&mut self, x: f32, y: f32, w: f32, h: f32, col: Color) {
		self.c.spawn((Chrome, area(x, y, w, h), BackgroundColor(col)));
	}
	fn disc(&mut self, x: f32, y: f32, r: f32, col: Color) {
		self.c.spawn((
			Chrome,
			Node {
				border_radius: BorderRadius::all(Val::Px(r)),
				..area(x - r, y - r, r * 2., r * 2.)
			},
			BackgroundColor(col),
		));
	}
	fn button(&mut self, x: f32, y: f32, w: f32, value: &str, cmd: Command, primary: bool) {
		let h = if self.l.h < 550. { 34. } else { 44. };
		self.desk.buttons.push((Rect::new(x, y - h / 2., x + w, y + h / 2.), cmd));
		let size = if matches!(cmd, Command::Forward | Command::Back | Command::Rack(..))
			|| (matches!(cmd, Command::Page(_)) && self.desk.panel == Panel::Graveyard)
		{
			26.
		} else if matches!(cmd, Command::Zoom(_)) {
			if self.l.w < 372. {
				12.
			} else {
				13.
			}
		} else if self.l.phone {
			14.
		} else {
			16.
		};
		let col = if primary || (matches!(cmd, Command::Rack(..)) && self.l.h - y < 50.) {
			PAPER
		} else {
			TEAL
		};
		let mut node = area(x, y - h / 2., w, h);
		node.justify_content = JustifyContent::Center;
		node.align_items = AlignItems::Center;
		node.border_radius = BorderRadius::all(Val::Px(8.));
		self.c
			.spawn((
				Chrome,
				Button,
				node,
				BackgroundColor(if primary { TEAL } else { Color::NONE }),
			))
			.with_children(|p| {
				p.spawn((
					Text::new(value),
					ui_text_font(self.f, size),
					TextColor(col),
					TextLayout::no_wrap(),
				));
			});
	}
	fn top_bar(&mut self, play: &PlayState, preferences: &Preferences) {
		let l = self.l;
		let mid = l.header / 2.;
		let m = if l.phone { l.x } else { l.w * 0.045 };
		let size = if l.phone || l.w < 640. { 28. } else { 40. };
		let logo = shell::rosette(self.c, size);
		self.c.spawn((Chrome, area(m, mid - size / 2., size, size))).add_child(logo);
		let rules = match_rules(play);
		let fs = if l.phone { 23. } else { 33. };
		let show_word = if l.phone { l.w >= 366. } else { l.w >= 630. };
		if show_word {
			self.text(m + size + 9., mid - fs * 0.63, 158., fs, "Ododo", INK, true, Justify::Left);
		}
		if rules.is_pattern() {
			let x = m + if show_word {
				if l.phone {
					112.
				} else {
					162.
				}
			} else {
				size + 6.
			};
			self.button(x, mid, 78., "Patterns", Command::Open(Panel::Patterns), false);
		} else if !l.phone && l.w > 850. {
			self.line(m + 192., mid - 13., 1., 26., RULE);
			self.text(
				m + 211.,
				mid - 10.,
				170.,
				16.,
				"Legacy Control",
				MUTED,
				false,
				Justify::Left,
			);
		}
		let close = l.w - m - 46.;
		let inspect = if l.phone { 74. } else { 110. };
		self.button(close, mid, 46., "•••", Command::Open(Panel::Help), false);
		self.button(
			close - inspect,
			mid,
			inspect,
			if self.desk.inspecting {
				"Cancel"
			} else if l.phone {
				"Inspect"
			} else {
				"Inspect tile"
			},
			Command::Inspect,
			false,
		);
		if !l.phone && l.w >= 720. {
			let start = close - inspect - 175.;
			self.button(start, mid, 122., "Characters", Command::Toggle, false);
			let track = start + 122.;
			self.desk
				.buttons
				.push((Rect::new(track, mid - 22., track + 46., mid + 22.), Command::Toggle));
			self.c.spawn((
				Chrome,
				Node {
					border_radius: BorderRadius::all(Val::Px(12.)),
					..area(track, mid - 10., 36., 20.)
				},
				BackgroundColor(if preferences.characters { TEAL } else { MUTED }),
			));
			self.disc(track + if preferences.characters { 26. } else { 10. }, mid, 7.5, PAPER);
		} else if !l.phone {
			let w = 128.;
			self.button(
				close - inspect - w,
				mid,
				w,
				if preferences.characters { "Minimal" } else { "Characters" },
				Command::Toggle,
				false,
			);
		}
		self.line(0., l.header - 1., l.w, 1., RULE);
		if !l.phone {
			self.line(l.split, l.top, 1., 610. * l.unit, RULE);
		}
		if let Some(s) = &play.setup {
			self.draft(play, s);
		}
	}
	fn player(&mut self, p: Player, g: &Game, label: &str, hosted: Option<u64>) {
		let l = self.l;
		let x = l.x;
		let y = l.player_y(p);
		let w = l.right - x;
		let u = l.unit;
		let dark = p == Player::Two;
		let name_width = if l.phone { w - 170. } else { w * 0.60 };
		let name_h = if l.phone {
			(name_width * 1.7 / label.chars().count().max(1) as f32).min(18.)
		} else {
			(28. * u).max(17.)
		};
		let mid = if l.phone { y + 12. } else { y + 37. * u };
		let r = if l.phone { 6. } else { 8. * u };
		if !l.phone {
			self.line(x, y, w, 1., RULE);
		}
		self.disc(x + r, mid, r, INK);
		if !dark {
			self.disc(x + r, mid, r - 1.5, Color::WHITE);
		}
		self.text(
			x + r * 2. + 8.,
			mid - name_h * 0.62,
			name_width,
			name_h,
			label,
			INK,
			true,
			Justify::Left,
		);
		if let Some(ms) = hosted.or_else(|| g.remaining_ms(p)) {
			let s = if l.phone { 16. } else { (22. * u).max(15.) };
			self.text(
				l.right - 78.,
				mid - s * 0.66,
				78.,
				s,
				fmt_clock(if hosted.is_some() { ms.saturating_add(999) } else { ms }),
				if g.current_player() == p { TEAL } else { INK },
				false,
				Justify::Right,
			)
		}
		let st = visual::status_line(g);
		if l.phone {
			let count = g.bench(p).len();
			let hint = if g.rules().is_pattern() && st.scores[p.index()] != "0" {
				format!("{} one away", st.scores[p.index()])
			} else if !g.rules().is_pattern() {
				format!("{} tokens", g.budget(p))
			} else {
				format!("{count} in hand")
			};
			self.text(l.right - 144., mid - 8., 86., 12., hint, MUTED, false, Justify::Right);
			return;
		}
		let (count, target) =
			if g.rules().is_pattern() { (0, 0) } else { (g.control_count(p), g.control_need()) };
		let second = if l.phone { mid } else { y + 73. * u };
		let mut sx = if l.phone { x + (w * 0.44).max(132.) } else { x };
		if !l.phone && (1..=7).contains(&target) && w > 288. {
			for i in 0..target {
				self.disc(
					sx + 5.,
					second,
					4.5,
					if i < count {
						if dark {
							INK
						} else {
							TEAL
						}
					} else {
						MUTED
					},
				);
				if i >= count {
					self.disc(sx + 5., second, 3.6, PAPER)
				}
				sx += 13.;
			}
			sx += 6.;
		}
		let fs = if l.phone { 12. } else { 14. };
		let mode = if g.rules().is_pattern() {
			" one away"
		} else if l.phone && w < 397. {
			""
		} else {
			" control"
		};
		self.text(
			sx,
			second - fs * 0.68,
			118.,
			fs,
			format!("{}{mode}", st.scores[p.index()]),
			MUTED,
			false,
			Justify::Left,
		);
		if !g.rules().is_pattern() {
			let right = if l.phone { l.right - 58. } else { l.right };
			self.text(
				right - 90.,
				second - fs * 0.68,
				90.,
				fs,
				format!("{} tokens", g.budget(p)),
				MUTED,
				false,
				Justify::Right,
			);
		}
	}
	fn game(&mut self, play: &PlayState, cfg: &GameConfig, g: &Game) {
		let l = self.l;
		let x = l.x;
		let width = l.right - x;
		let u = l.unit;
		let p = g.current_player();
		let local = self.local;
		let rival = local
			.filter(|_| play.remote.is_none())
			.and_then(|me| crate::rivals::profile(cfg.actor(me.other())));
		let label = |side: Player| {
			if let Some(me) = local {
				if side == me {
					"You"
				} else {
					rival.map_or("Opponent", |r| r.name)
				}
			} else if side == Player::One {
				"Player 1"
			} else {
				"Player 2"
			}
		};
		let remote = play.remote.as_ref();
		let end = if remote.is_none_or(|r| r.phase == apa_kan_view::GamePhase::Finished) {
			events::end_notice(g)
		} else {
			None
		};
		let queued = remote.is_some_and(|r| r.session.queued().is_some());
		let incoming = remote.is_some_and(|r| r.session.incoming());
		let pending = remote.is_some_and(|r| r.session.pending());
		let result = remote.and_then(|r| r.session.view()).and_then(|v| v.result.as_ref());
		let open = remote.is_some_and(|r| r.phase == apa_kan_view::GamePhase::Open);
		let drafting = remote
			.is_some_and(|r| r.phase == apa_kan_view::GamePhase::Drafting && !r.ranked_over());
		let hold = status::hold_summary(g).filter(|_| result.is_none());
		let mut title = if remote.is_some_and(|r| !r.loaded) {
			"Connecting…".into()
		} else if drafting {
			"Bench selection".into()
		} else if open {
			"Waiting to play".into()
		} else if let Some(e) = &end {
			e.title.clone()
		} else if !play.history.is_live() {
			"History".into()
		} else if let Some(result) = result {
			result
				.winner
				.map_or_else(|| "Draw".to_string(), |winner| format!("P{winner} wins!"))
		} else if queued {
			"Reply queued".into()
		} else if incoming {
			"Provisional move".into()
		} else if pending {
			"Confirming move".into()
		} else if hold.is_some() {
			format!("{} must reply", p.label())
		} else if local == Some(p) {
			"Your turn".into()
		} else if local.is_some() {
			rival.map_or_else(|| "Their turn".to_owned(), |r| format!("{}’s turn", r.name))
		} else {
			format!("{}’s turn", label(p))
		};
		let mut msg = match play.selection {
			Selection::None if l.phone => "",
			Selection::None => "Choose a tile on the board or bench.",
			Selection::Bench(_) => "Choose a gold spot to add your tile.",
			Selection::Spawn(_) => "Choose a tile from your bench.",
			Selection::Piece(_) => "Move to gold or swap with pink.",
		}
		.to_owned();
		if !cfg.actor(p).is_human() {
			msg = "Thinking…".into();
			// Only replace the idle thinking line. Live threats, history and warnings take precedence.
			if let Some(r) = rival {
				if g.turn_count() <= 1 {
					msg = format!("“{}”", r.opening);
				} else if play
					.history
					.entries
					.iter()
					.rev()
					.filter(|e| !e.half)
					.nth(1)
					.and_then(|e| e.game.pattern_hold())
					.is_some_and(|hold| hold.player == p)
					&& !g.status().is_over()
				{
					msg = format!("“{}”", r.broken_hold);
				}
			}
		}
		if g.rules().is_pattern() && cfg.actor(p).is_human() {
			if g.team_opening_forces_add()
				&& !matches!(play.selection, Selection::Bench(_) | Selection::Spawn(_))
			{
				msg = format!("Opening · Add at home ({} left)", g.team_opening_adds_owed(p));
			} else if let Selection::Piece(node) = play.selection {
				msg = status::movement(g, node);
			}
		}
		if let Some(r) = &play.remote {
			if drafting {
				msg = r.status().into();
			} else if let Err(reason) = r.can_act(g) {
				msg = reason.into();
			}
		}
		if let Some(t) = &play.notice {
			if play.selection == Selection::None {
				msg = t.0.clone();
			}
		}
		if open && local.is_some() {
			msg = if remote.is_some_and(|r| r.ranked.is_some()) {
				"Your opponent is connecting…"
			} else {
				"Share the invite with your opponent."
			}
			.into();
		} else if queued && play.selection == Selection::None {
			msg = "Private until confirmed. Play again to edit.".into();
		} else if incoming && g.status().is_over() {
			msg = "Waiting for the server to confirm.".into();
		} else if let Some(result) = result {
			if result.reason == "resign" {
				msg = "Game ended by resignation.".into();
			}
			if result.reason == "no_reveal_forfeit" {
				msg = "The creator did not reveal the deal.".into();
			}
		}
		let warning = !play.warning.is_empty()
			&& !play.warning.starts_with("Waiting")
			&& !play.warning.starts_with("Selected ")
			&& !play.warning.starts_with("Spawn ")
			|| play.warning.contains("no legal");
		if warning {
			msg = events::friendly_error(&play.warning);
		}
		if let Some(e) = end {
			msg = status::winning_summary(g).or(e.subtitle).unwrap_or_default();
		}
		if let Some(entry) = play.history.viewed() {
			msg = format!("{}   ·   {}", play.history.bar_label(), entry.label);
		}
		if self.desk.inspecting {
			msg = "Choose any tile to enlarge it.".into();
		}
		// Preserve network confirmations and history labels in the heading.
		// Neither a transient capture nor "waiting" can hide a live Hold.
		if let Some(summary) = &hold {
			msg = if incoming || pending || queued || !play.history.is_live() {
				format!("{} to reply · {summary}", p.label())
			} else {
				summary.clone()
			};
		}
		if let Some(score) =
			remote.and_then(|r| r.ranked.as_ref()?.score()).filter(|s| s.outcome.is_some())
		{
			let reason = score.outcome.as_deref().unwrap_or_default();
			if matches!(reason, "setup_expired" | "cancelled") {
				title = "Match cancelled".into();
				msg = "No rating change.".into();
			} else {
				let d = if local == Some(Player::Two) { -score.delta } else { score.delta };
				title = score.winner.map_or_else(|| "Draw".into(), |w| format!("P{w} wins!"));
				msg = format!(
					"{}  ·  {:+.1} Elo",
					match reason {
						"timeout" => "Time expired",
						"resign" => "Resignation",
						_ => "Rated match",
					},
					f64::from(d) / 1000.
				);
			}
		}
		let max = if l.phone {
			49
		} else if u < 0.8 {
			39
		} else {
			78
		};
		if hold.is_none() && g.pattern_report().is_none() && msg.chars().count() > max {
			msg = msg.chars().take(max - 1).collect::<String>() + "…";
		}
		let alert = hold.is_some() || warning;
		if l.phone {
			self.turn_bar(play, &title, &msg, alert);
		} else {
			let y = l.top + 23. * u;
			let size = (55. * u).min(width / 5.);
			self.text(
				x,
				l.top,
				width,
				13.,
				remote.map_or_else(
					|| {
						format!(
							"ROSETTE  8    /    TURN  {}",
							g.turn_count() + u32::from(!g.status().is_over())
						)
					},
					|r| {
						if drafting {
							"ONLINE".into()
						} else {
							format!(
								"{}  ·  Turn {}",
								r.status(),
								g.turn_count() + u32::from(!g.status().is_over())
							)
						}
					},
				),
				TEAL,
				false,
				Justify::Left,
			);
			let title_size = size.min(width * 1.82 / title.chars().count().max(1) as f32);
			self.text(x, y, width, title_size, &title, INK, true, Justify::Left);
			let msg_y = y + title_size * 1.26;
			let dot = play.selection != Selection::None && !alert;
			if dot {
				self.disc(x + 7., msg_y + 10., 7., GOLD);
			}
			let offset = if dot { 22. } else { 0. };
			self.text(
				x + offset,
				msg_y,
				width - offset,
				if u >= 0.8 {
					15.
				} else if msg.len() > 45 {
					11.
				} else {
					13.
				},
				msg,
				if alert { RUST } else { MUTED },
				false,
				Justify::Left,
			);
		}
		for side in [Player::One, Player::Two] {
			let name = if !l.phone && rival.is_none() && local.is_some() && g.rules().is_pattern() {
				format!("{} · {}", side.label(), label(side))
			} else {
				label(side).into()
			};
			self.player(side, g, &name, remote.and_then(|r| r.ranked.as_ref()?.time(side)));
			self.rack_buttons(play, side);
		}
		if drafting {
			return;
		}
		let foot = if l.phone { l.h - Layout::footer_height(l.h) / 2. } else { l.top + 589. * u };
		let divider = if l.phone { l.h - Layout::footer_height(l.h) } else { foot - 26. * u };
		self.line(x, divider, width, 1., RULE);
		if remote.is_some_and(|r| r.ranked_over()) {
			self.button(x, foot, 128., "Back to lobby", Command::Leave, true);
		} else if queued {
			self.button(x, foot, 128., "Cancel reply", Command::CancelReply, true);
		} else if open && local == Some(Player::One) && remote.is_some_and(|r| r.invite.is_some()) {
			self.button(x, foot, 128., "Copy invite", Command::Invite, true);
		} else if g.graveyards_live() {
			let n = visual::graveyard_sections(g).iter().map(|s| s.tiles.len()).sum::<usize>();
			self.button(
				x,
				foot,
				128.,
				&format!("Graveyard  {n}"),
				Command::Open(Panel::Graveyard),
				false,
			);
		} else {
			self.text(
				x,
				foot - 10.,
				144.,
				14.,
				if let Some(r) = remote.filter(|_| l.phone) {
					r.status().to_owned()
				} else if l.phone {
					format!("Turn {}", g.turn_count() + u32::from(!g.status().is_over()))
				} else {
					"Move history".into()
				},
				MUTED,
				false,
				Justify::Left,
			);
		}
		if !play.history.is_live() {
			self.button(l.right - 148., foot, 60., "Live", Command::Live, false);
		} else if !g.rules().is_pattern()
			&& !g.rules().no_moves_loses
			&& can_act(play, cfg)
			&& g.legal_actions().contains(&Action::Pass)
		{
			self.button(l.right - 148., foot, 60., "Pass", Command::Pass, false);
		}
		self.button(l.right - 88., foot, 44., "‹", Command::Back, false);
		self.button(l.right - 44., foot, 44., "›", Command::Forward, false);
	}
}

// The board is a placeholder until the signed draft finishes. Prefer the
// authenticated rules even between prompts and on reconnect.
fn match_rules(play: &PlayState) -> RuleSet {
	play.setup
		.as_ref()
		.map(|s| s.rules)
		.or_else(|| play.remote.as_ref()?.session.view()?.rule_set().ok())
		.unwrap_or(*shown(play).rules())
}

fn title(s: &str) -> String {
	s.split('-')
		.map(|word| {
			let mut chars = word.chars();
			chars
				.next()
				.map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
				.unwrap_or_default()
		})
		.collect::<Vec<_>>()
		.join(" ")
}
fn can_act(play: &PlayState, cfg: &GameConfig) -> bool {
	play.history.is_live()
		&& !play.game.status().is_over()
		&& cfg.actor(play.game.current_player()).is_human()
		&& play.remote.as_ref().is_none_or(|r| r.can_act(&play.game).is_ok())
}
impl Paint<'_, '_, '_> {
	fn panel(&mut self, play: &PlayState, cfg: &GameConfig) {
		let l = self.l;
		let g = shown(play);
		let guide = self.desk.panel == Panel::Patterns && self.desk.enlarged.is_none();
		let w = (l.w - 40.).min(if guide { 1250. } else { 460. });
		let x = (l.w - w) / 2.;
		let h = l.h;
		let size = (h * 0.06).clamp(23., 42.);
		let top = (h * 0.08).max(8.);
		self.button(x + w - 60., top + 16., 60., "Close", Command::Close, false);
		if let Some(tile) = self.desk.enlarged {
			let role = puzzle_view::role(g, tile);
			self.text(
				x,
				top,
				w - 68.,
				15.,
				format!(
					"{}    /    TILE DETAILS",
					match role {
						Some(Kind::Fixed) => "CHARCOAL",
						Some(Kind::Bot) => "RED",
						None if g.rules().solo => "YOUR TILE",
						None => tile.owner.label(),
					}
				),
				TEAL,
				false,
				Justify::Left,
			);
			self.text(
				x,
				h * 0.125,
				w,
				size,
				match role {
					Some(Kind::Fixed) => "Fixed guardian".into(),
					Some(Kind::Bot) => "Patrolling rival".into(),
					None if g.rules().solo => {
						format!("{} step{}", tile.dots, if tile.dots == 1 { "" } else { "s" })
					}
					None => title(tile.character.as_str()),
				},
				INK,
				true,
				Justify::Center,
			);
			let rings = tile
				.ring_colors()
				.iter()
				.enumerate()
				.map(|(i, c)| {
					let mut name = title(self.palette.name(*c));
					if tile.ring_type_at(i) != crate::game::RingType::Normal {
						name.push(' ');
						name.push_str(tile.ring_type_at(i).name());
					}
					name
				})
				.collect::<Vec<_>>()
				.join(" + ");
			let marks = format!(
				"{} {}{}",
				tile.dots,
				tile.capture.name(),
				if tile.dots == 1 { "" } else { "s" }
			);
			let emblem = tile.emblem.display_name().to_owned();
			if play.setup.as_ref().is_some_and(|s| s.rules.is_pattern()) {
				let delta = tile.emblem.cost();
				let cost = format!(
					"Cost +{}   ·   {} rings   ·   Emblem {delta:+}",
					tile.cost(),
					tile.n_rings
				);
				self.text(x, h * 0.615, w, 14., cost, TEAL, false, Justify::Center);
			} else if g.rules().developed_contacts() {
				if let Some(summary) = feedback::tile_summary(g, tile) {
					self.text(
						x,
						h * 0.615,
						w,
						(w / 25.).min(14.),
						summary,
						TEAL,
						false,
						Justify::Center,
					);
				}
			}
			let rows = match role {
				Some(Kind::Fixed) => {
					[("Rings", rings), ("Marks", marks), ("Movement", "Stays in place".into())]
				}
				Some(Kind::Bot) => {
					[("Rings", rings), ("Marks", marks), ("Movement", "One step after you".into())]
				}
				None if g.puzzle_goal() != crate::puzzle::Goal::Crown => {
					let clue = if tile.braid_ring_count() > 0 {
						"Match every braid strand"
					} else if tile.bead_ring_count() > 0 {
						"Match the beaded color"
					} else if tile.zag_ring_count() > 0 {
						"Avoid the zigzag color"
					} else {
						"Share a plain color"
					};
					[("Rings", rings), ("Marks", marks), ("Links", clue.into())]
				}
				None if g.rules().solo && tile.emblem.is_none() => [
					("Rings", rings),
					("Marks", marks),
					("Cross", format!("{}+ rings, shared color", tile.n_rings)),
				],
				None => [("Rings", rings), ("Marks", marks), ("Emblem", emblem)],
			};
			let scores = if g.rules().developed_contacts() && play.setup.is_none() {
				feedback::contacts(g, tile).map(|s| ("Contacts", s))
			} else {
				None
			};
			let step = if scores.is_some() { 0.082 } else { 0.106 };
			for (i, (label, value)) in rows.into_iter().chain(scores).enumerate() {
				let y = h * (0.655 + i as f32 * step);
				self.line(x, y, w, 1., RULE);
				let fs = (h * 0.032).clamp(13., 20.);
				self.text(x, y + h * 0.016, 84., fs, label, MUTED, false, Justify::Left);
				self.text(
					x + 80.,
					y + h * 0.016,
					w - 80.,
					if value.len() > 25 { fs * 0.8 } else { fs },
					value,
					INK,
					false,
					Justify::Right,
				);
			}
			return;
		}
		let rules = match_rules(play);
		let heading = match self.desk.panel {
			Panel::Patterns => {
				if let Some(book) = rules.pattern_book {
					self.pattern_guide(book, play, x, w, top);
				}
				return;
			}
			Panel::Placement(placement) => {
				self.pattern_detail(placement, x, w, top);
				return;
			}
			Panel::Graveyard => "Graveyard",
			Panel::Help => "How to play",
			Panel::Leave => "Leave game?",
			_ => return,
		};
		self.text(x, top, w - 66., size, heading, INK, true, Justify::Left);
		match self.desk.panel {
			Panel::Graveyard => {
				let sections = visual::graveyard_sections(g);
				let n = sections.iter().map(|v| v.tiles.len()).max().unwrap_or(0);
				for (index, s) in sections.iter().enumerate() {
					let y = h * (0.180 + index as f32 * 0.30);
					let pile = if g.graveyard_is_shared() { "Shared pile" } else { &s.title };
					let total = s.tiles.len();
					let unit = if total == 1 { "tile" } else { "tiles" };
					self.text(
						x,
						y,
						w,
						16.,
						format!("{pile}   /   {total} {unit}"),
						TEAL,
						false,
						Justify::Left,
					);
					if total == 0 {
						self.text(
							x,
							if g.graveyard_is_shared() { h * 0.445 } else { y + 34. },
							w,
							16.,
							"No tiles yet",
							MUTED,
							false,
							Justify::Center,
						);
					}
				}
				if g.graveyard_is_shared() && n > 0 {
					self.text(
						x,
						h * 0.67,
						w,
						13.,
						"Triangle discards foes and saves allies here. Circle reverses this. Surrounded survivors flip.",
						MUTED,
						false,
						Justify::Center,
					);
				}
				if n > 10 {
					self.text(
						x + w - 100.,
						h * 0.18,
						100.,
						14.,
						format!("{} / {}", self.desk.page + 1, n.div_ceil(10)),
						MUTED,
						false,
						Justify::Right,
					);
					self.button(x, h * 0.85, 48., "‹", Command::Page(false), false);
					self.button(x + w - 48., h * 0.85, 48., "›", Command::Page(true), false);
				}
				if can_act(play, cfg) && !g.legal_recovers().is_empty() {
					self.button(
						x + w * 0.18,
						h * 0.85,
						w * 0.64,
						"Recover oldest",
						Command::Recover,
						true,
					);
				} else {
					self.text(
						x + 50.,
						h * 0.85 - 12.,
						w - 100.,
						14.,
						"Recovery unavailable",
						MUTED,
						false,
						Justify::Center,
					);
				}
			}
			Panel::Help => {
				let goal = if rules.is_pattern() {
					"Own a pattern through one reply. Your four home sites are excluded. Tap Patterns for examples.".into()
				} else {
					format!("Hold {} of the nine central spots for a turn. The control target can drop.",g.control_need())
				};
				let info = if play.setup.is_some()
					|| play
						.remote
						.as_ref()
						.is_some_and(|r| r.phase == apa_kan_view::GamePhase::Drafting)
				{
					if rules.j7() {
						crate::visual::SETUP_HELP_TEXT
					} else if rules.is_pattern() {
						"Pick 7, reveal, then 4. Cost limit 17. Count up to 5 rings per color and 6 each of zag, braid and bead."
					} else {
						"Pick seven tiles in secret, then four reserves. Each special type is capped at six rings."
					}
				} else if rules.is_pattern() {
					"Add at home. Move exactly one step per mark. One plain ring can start an adjacent swap. No return for two actions."
				} else {
					"Choose a bench tile and a gold spot to add. Move by the number of marks. Pink shows swaps."
				};
				let keys = if rules.is_pattern() && play.setup.is_some() {
					"Rosette costs one less. Other emblems cost one extra. Hold a tile to see its rings and cost."
				} else if rules.j7() {
					"Add circles to rings. Diamond pressure must exceed that defense. A capturing MOVE adds 1 defense on landing."
				} else if rules.is_pattern() {
					"Orange marks a Hold. Blue can break it. Diamonds show pressure. Circles show matches or zero."
				} else if play.remote.is_some() {
					"Hold a tile for details. Use Tab and Enter to inspect with the keyboard."
				} else {
					"Hold or double-click a tile for details. Use Tab and Enter to inspect with the keyboard."
				};
				let tips = [goal.as_str(), info, keys];
				for (i, tip) in tips.iter().enumerate() {
					self.text(
						x,
						h * (0.204 + i as f32 * 0.158),
						w,
						if h < 610. || w < 340. { 13. } else { 16. },
						*tip,
						MUTED,
						false,
						Justify::Left,
					);
				}
				if play.setup.is_none() && g.pattern_hold().is_none() && !g.status().is_over() {
					self.button(x, h * 0.735, w * 0.44, "Controls", Command::Controls, false);
					self.button(
						x + w * 0.44,
						h * 0.735,
						w * 0.56,
						"Switch artwork",
						Command::Toggle,
						false,
					);
				} else {
					self.button(
						x,
						h * 0.735,
						w,
						"Switch character artwork",
						Command::Toggle,
						false,
					);
				}
				if play.remote.as_ref().is_some_and(|r| r.ranked_over()) {
					self.button(x, h * 0.86, w, "Back to lobby", Command::Leave, true);
				} else {
					self.button(x, h * 0.86, w, "Leave game", Command::Open(Panel::Leave), true);
				}
			}
			Panel::Leave => {
				let note = if let Some(r) = play.remote.as_ref().filter(|r| r.ranked.is_some()) {
					if r.ranked_over() {
						"This rated match has ended."
					} else if r.seat.is_none()
						|| !matches!(
							r.phase,
							apa_kan_view::GamePhase::Playing | apa_kan_view::GamePhase::Drafting
						) {
						"Leaving this screen does not cancel a reservation. Find match will reopen it."
					} else {
						"Resigning a rated match counts as a loss, including during the draft."
					}
				} else if play.remote.is_some() {
					"Leaving a live hosted game resigns your seat."
				} else {
					"Your current game will end."
				};
				self.text(x, h * 0.32, w, 18., note, MUTED, false, Justify::Left);
				self.button(x, h * 0.58, w, "Leave game", Command::Leave, true);
				self.button(x, h * 0.72, w, "Keep playing", Command::Live, false);
			}
			_ => {}
		}
	}
	fn puzzle(&mut self, g: &Game, play: &PlayState, cfg: &GameConfig) {
		let l = self.l;
		let compact = l.w < 765.;
		let short = l.h < 480.;
		let y = if short { 58. } else { 65. };
		use crate::puzzle::Goal;
		let (filled, total) = g.puzzle_progress();
		let moves = play.history.entries.len().saturating_sub(1);
		let par = play.deal.map(crate::puzzle::crown::par).or_else(|| cfg.puzzle.as_ref()?.par);
		let won = crate::puzzle::is_puzzle_win(g.status());
		let pad = if compact { 16. } else { 22. };
		let w = l.w - 2. * pad;
		let title_size = if short || l.w < 360. {
			19.
		} else if compact {
			22.
		} else {
			27.
		};
		let fs = if l.w < 360. || short {
			13.
		} else if compact {
			14.
		} else {
			16.
		};
		let pointer = self.desk.controls.in_header;
		let single = short && !compact;
		let mut stats = format!("{moves} move{}", if moves == 1 { "" } else { "s" });
		if let Some(par) = par {
			stats.push_str(&format!("  ·  Par {par}"));
		}
		if single && g.puzzle_goal() != Goal::Crown {
			stats = format!("Links {filled}/{total}   ·   {stats}");
		}
		if !pointer || !compact {
			self.text(pad, y, w, title_size, g.board().name(), INK, true, Justify::Left);
		}
		if !pointer || !short {
			let sy = if pointer { 108. } else { y + title_size - fs - 1. };
			self.text(pad, sy, w, fs, stats, TEAL, false, Justify::Right);
		}
		let guidance = crate::puzzle_catalog::guidance(g.board().name());
		let objective = match g.board().name() {
			"First Bloom" => "Match both flower centers.",
			"Twin Buds" => "Help the double ring reach its flower.",
			"Lantern Brook" => "Link both lanterns with 3 tiles.",
			"Heron Ford" => "Match all three flowers.",
			"Sun Fan" => "Guide the triple ring to its flower.",
			"Star Halo" => "Link 4 tiles around the star.",
			"Moon Bridge" => "Link both lanterns with 5 tiles.",
			"Firefly Ring" => "Link 6 tiles around the firefly.",
			"Lily Delta" => "Reach all four lilies.",
			"Peacock Court" => "Fill all five feathers.",
			"Crown Ascent" => "Match each leaf by color.",
			"Blue Crossing" => "Cross the guardian in one move.",
			"Side by Side" => "Guide the double ring to its flower.",
			"Change Places" => "Swap tiles to reach both goals.",
			"Dewdrop" => "Keep the bead and reach both goals.",
			_ => crate::puzzle_catalog::by_name(g.board().name()).map_or_else(
				|| match g.puzzle_goal() {
					Goal::Crown => "Match each goal by color.",
					Goal::Bridge { .. } => "Connect the ends with tiles.",
					Goal::Loop => "Close the loop.",
				},
				|p| p.goal,
			),
		};
		let result = match par {
			Some(p) if moves < p as usize => "Solved under par",
			Some(p) if moves == p as usize => "Solved on par",
			_ => "Solved",
		};
		let line = if won { result } else { objective };
		if !pointer {
			let x = if single { pad + 210. } else { pad };
			let sy = if single {
				y + 5.
			} else if short {
				82.
			} else {
				98.
			};
			self.text(
				x,
				sy,
				if single {
					w - 412.
				} else if g.puzzle_goal() != Goal::Crown {
					w - 68.
				} else if play.deal.is_some() {
					w - 98.
				} else {
					w - 40.
				},
				fs,
				visual::ring_text(self.palette, line),
				if won { TEAL } else { MUTED },
				false,
				Justify::Left,
			);
			if !single {
				let progress = if g.puzzle_goal() != Goal::Crown {
					format!("Links {filled}/{total}")
				} else if let Some(i) = play.deal {
					format!("Deal {}   ·   {filled}/{total}", i + 1)
				} else {
					format!("{filled}/{total}")
				};
				self.text(pad, sy, w, fs, progress, MUTED, false, Justify::Right);
			}
		}
		if won {
			return;
		}
		self.rack_buttons(play, Player::One);
		let missing = crate::puzzle_catalog::missing_link(g);
		let note = if g.status().is_over() && missing.is_none() {
			match g.board().name() {
				"A Helping Hand" | "Side by Side" => "No helper beside the double ring. Try Undo.",
				"Strange Company" => "A double lost its helper. Try Undo.",
				"Loose Threads" => "The double needs a helper to move right. Try Undo.",
				"Woven Bridge" => "A triple needs two helpers. Try Undo.",
				_ => "Run ended. Undo or retry the puzzle.",
			}
			.into()
		} else if let Some((hint, _)) =
			play.notice.as_ref().filter(|(text, _)| text.starts_with("Hint · "))
		{
			visual::ring_text(self.palette, hint)
		} else if !play.warning.is_empty() && !play.warning.starts_with("Selected ") {
			visual::ring_text(self.palette, &events::friendly_error(&play.warning))
		} else if let Selection::Piece(node) = play.selection {
			status::movement(g, node)
		} else if matches!(play.selection, Selection::Bench(_)) {
			"Tap a + to place this tile.".into()
		} else if let Some(reason) = missing {
			visual::ring_text(self.palette, reason)
		} else if let Some((msg, _)) = &play.notice {
			msg.clone()
		} else if moves == 0 {
			visual::ring_text(self.palette, crate::puzzle_catalog::opening(g))
		} else if let Some((rule, _)) = guidance {
			if rule == objective {
				"Tap a tile to move it.".into()
			} else {
				visual::ring_text(self.palette, rule)
			}
		} else {
			match g.board().name() {
				"First Bloom" if moves == 1 => "Tap your tile, then its flower.",
				"Twin Buds" => "Keep a helper beside the double ring.",
				"Lantern Brook" => "A double ring can link two colors.",
				"Heron Ford" => "Cross the guardian on its plain ring.",
				"Sun Fan" => "Keep two helpers beside the triple ring.",
				"Star Halo" => "Link each tile to two neighbors.",
				"Moon Bridge" | "Firefly Ring" if filled >= total => {
					"Connect the links without branches."
				}
				"Moon Bridge" | "Firefly Ring" => "Matches must outweigh conflicts.",
				"Lily Delta" => "The guardians stay in place.",
				"Peacock Court" => "The rival moves after you.",
				_ => "Each mark moves you one step.",
			}
			.into()
		};
		let mut strip =
			area(10., l.puzzle_viewport().max.y, l.w - 20., l.h - l.puzzle_viewport().max.y - 82.);
		strip.align_items = AlignItems::Center;
		strip.justify_content = JustifyContent::Center;
		self.c.spawn((Chrome, strip)).with_children(|bar| {
			bar.spawn((
				Text::new(note),
				ui_text_font(self.f, fs),
				TextColor(PAPER),
				TextLayout::justify(Justify::Center),
				Node { max_width: Val::Percent(100.), ..default() },
			));
		});
	}
}

pub(super) fn update_hud(
	mut commands: Commands,
	mut desk: ResMut<Desk>,
	existing: Query<Entity, With<Chrome>>,
	play: Res<PlayState>,
	cfg: Res<ConfigRes>,
	layout: Res<UiLayout>,
	font: Res<UiFont>,
	preferences: Res<Preferences>,
) {
	use std::hash::{Hash, Hasher};
	let g = shown(&play);
	let mut key = std::collections::hash_map::DefaultHasher::new();
	desk.draw_key().hash(&mut key);
	desk.inspecting.hash(&mut key);
	play.fingerprint.hash(&mut key);
	play.warning.hash(&mut key);
	if let Some(r) = &play.remote {
		r.loaded.hash(&mut key);
		r.status().hash(&mut key);
		r.session.incoming().hash(&mut key);
		r.session.pending().hash(&mut key);
		r.session.queued().is_some().hash(&mut key);
		r.seat.hash(&mut key);
		r.invite.is_some().hash(&mut key);
		if let Some(clock) = &r.ranked {
			for p in [Player::One, Player::Two] {
				clock.time(p).map(|v| v.div_ceil(1000)).hash(&mut key);
			}
			clock.score().and_then(|s| s.outcome).hash(&mut key);
		}
		(r.phase as u8).hash(&mut key);
		if r.player() == Some(g.current_player()) {
			r.inflight.hash(&mut key);
		}
	}
	play.notice.as_ref().map(|n| &n.0).hash(&mut key);
	preferences.characters.hash(&mut key);
	preferences.rim_style.hash(&mut key);
	preferences.palette.hash(&mut key);
	g.status().is_over().hash(&mut key);
	for p in [Player::One, Player::Two] {
		g.remaining_ms(p).map(|ms| ms / 1000).hash(&mut key);
	}
	let k = key.finish();
	if !layout.is_changed() && desk.last_key == k && existing.iter().next().is_some() {
		return;
	}
	desk.last_key = k;
	for e in &existing {
		commands.entity(e).despawn();
	}
	desk.buttons.clear();
	let l = Layout::new(layout.width, layout.height);
	let local = if let Some(r) = &play.remote {
		r.player()
	} else {
		match (cfg.bot1.is_human(), cfg.bot2.is_human()) {
			(true, false) => Some(Player::One),
			(false, true) => Some(Player::Two),
			_ => None,
		}
	};
	let mut paint = Paint {
		c: &mut commands,
		f: &font,
		desk: &mut desk,
		local,
		palette: preferences.palette,
		l,
	};
	if paint.desk.covered() {
		paint.panel(&play, &cfg);
	} else if g.rules().solo {
		paint.puzzle(g, &play, &cfg);
	} else {
		paint.top_bar(&play, &preferences);
		if play.setup.is_none() {
			paint.game(&play, &cfg, g);
		}
	}
}

// The double-click window only delays actions that would spend a turn.
// Draft picks and selections are already visible when a second tap arrives.
const INSPECT_WINDOW: f64 = 0.34;

struct RecentTap {
	piece: Piece,
	screen: Vec2,
	time: f64,
	turn: u32,
	stage: Option<SetupStage>,
	effect: TapEffect,
}

enum TapEffect {
	InspectOnly,
	Selection { prior: Selection, warning: String },
	Draft { selected: Vec<usize>, phone: PhoneDraft, warning: String, log: String },
	Guard(Action),
}

impl RecentTap {
	fn current(&self, play: &PlayState) -> bool {
		play.remote.is_none()
			&& self.turn == play.game.turn_count()
			&& self.stage == play.setup.as_ref().map(|s| s.stage)
	}

	fn finish(self, play: &mut PlayState, cfg: &GameConfig) {
		if let TapEffect::Guard(action) = self.effect {
			if self.current(play) && can_act(play, cfg) {
				apply_action(play, action);
			}
		}
	}

	fn inspect(self, play: &mut PlayState) -> Tile {
		match self.effect {
			TapEffect::Selection { prior, warning } => {
				play.selection = prior;
				play.warning = warning;
			}
			TapEffect::Draft { selected, phone, warning, log } => {
				if let Some(session) = &mut play.setup {
					session.selected = selected;
					session.phone = phone;
					play.warning = warning;
					play.log = log;
				}
			}
			TapEffect::Guard(_) | TapEffect::InspectOnly => {}
		}
		self.piece.tile
	}
}

fn tap_effect(
	play: &mut PlayState,
	l: &ViewLayout,
	cfg: &GameConfig,
	pos: Vec2,
	board: Vec2,
	inspectable: bool,
) -> Option<TapEffect> {
	let local_tile = inspectable && play.remote.is_none();
	if let Some(s) = &play.setup {
		if play.remote.is_none() && s.actor_player().is_some_and(|p| !cfg.actor(p).is_human()) {
			return local_tile.then_some(TapEffect::InspectOnly);
		}
		let before = local_tile.then(|| TapEffect::Draft {
			selected: s.selected.clone(),
			phone: s.phone,
			warning: play.warning.clone(),
			log: play.log.clone(),
		});
		try_click_setup(play, l, pos);
		complete_setup_if_ready(play, cfg.time_control);
		return before;
	}
	if !play.history.is_live() {
		play.history.go_live();
		return None;
	}
	if !can_act(play, cfg) {
		return local_tile.then_some(TapEffect::InspectOnly);
	}
	let before = local_tile
		.then(|| TapEffect::Selection { prior: play.selection, warning: play.warning.clone() });
	if let Some(action) = click_action(play, l, pos, board) {
		if local_tile {
			return Some(TapEffect::Guard(action));
		}
		apply_action(play, action);
	}
	before
}

#[derive(Component)]
pub(super) struct PressHalo;

// A standalone overlay keeps pointer-down off the board rebuild path.
pub(super) fn press_feedback(
	mut commands: Commands,
	desk: Res<Desk>,
	cam: Res<camera::BoardCamera>,
	layout: Res<UiLayout>,
	mut halos: Query<(Entity, &mut Node), With<PressHalo>>,
) {
	let piece = if desk.press.is_some() && !desk.swiped {
		desk.pressed_piece
	} else {
		desk.recent
			.as_ref()
			.filter(|t| matches!(t.effect, TapEffect::Guard(_)))
			.map(|t| t.piece)
	};
	let Some(piece) = piece else {
		for (e, _) in &halos {
			commands.entity(e).despawn();
		}
		return;
	};
	let (p, r) = if piece.board {
		(cam.to_world(piece.pos), piece.r * cam.view.zoom)
	} else {
		(piece.pos, piece.r)
	};
	let r = r + 3.;
	let mut node =
		area(layout.width * 0.5 + p.x - r, layout.height * 0.5 - p.y - r, 2. * r, 2. * r);
	node.border_radius = BorderRadius::MAX;
	node.border = UiRect::all(Val::Px(3.));
	if let Some((_, mut old)) = halos.iter_mut().next() {
		old.set_if_neq(node);
	} else {
		commands.spawn((
			PressHalo,
			node,
			BorderColor::all(TEAL),
			BackgroundColor(Color::srgba(0.2, 0.84, 0.7, 0.18)),
			GlobalZIndex(20),
			Pickable::IGNORE,
		));
	}
}

impl Desk {
	fn close(&mut self) {
		if self.enlarged.take().is_none() {
			self.panel = Panel::Board;
			self.focus = None;
		}
		self.inspecting = false;
		self.recent = None;
	}
	fn command(
		&mut self,
		c: Command,
		play: &mut PlayState,
		cfg: &GameConfig,
		prefs: &mut Preferences,
		leave: &mut MessageWriter<LeaveMatch>,
	) {
		self.recent = None;
		self.focus = None;
		match c {
			Command::Back | Command::Forward => step_history(play, c == Command::Forward),
			Command::Close => self.close(),
			Command::CancelReply => {
				if let Some(r) = &mut play.remote {
					r.session.cancel_reply();
					play.selection = Selection::None;
				}
			}
			Command::Invite => {
				if let Some(link) = play.remote.as_ref().and_then(|r| r.invite.as_deref()) {
					share_invite(link);
				}
			}
			Command::Live => {
				self.panel = Panel::Board;
				play.history.go_live();
			}
			Command::Inspect => {
				self.inspecting = !self.inspecting;
				return;
			}
			Command::Controls => {
				self.close();
				self.controls.help = true;
			}
			Command::Toggle => {
				prefs.characters = !prefs.characters;
				self.close();
			}
			Command::Open(p) => {
				self.panel = p;
				self.page = 0;
			}
			Command::Leave => {
				self.close();
				leave.write(LeaveMatch);
			}
			Command::Rack(p, fwd) => mobile::page_rack(play, p, fwd),
			Command::Zoom(target) => self.zoom = Some(target),
			Command::Page(fwd) => {
				if let Panel::Placement(current) = self.panel {
					self.panel = Panel::Placement(current.step(fwd));
					return;
				}
				let max = visual::graveyard_sections(shown(play))
					.iter()
					.map(|g| g.tiles.len().saturating_sub(1) / 10)
					.max()
					.unwrap_or(0);
				self.page =
					if fwd { (self.page + 1).min(max) } else { self.page.saturating_sub(1) };
			}
			Command::Draft(action) => {
				if let Some(session) = play.setup.as_mut() {
					session.draft_command(action);
					play.warning.clear();
				}
			}
			Command::Confirm => {
				if let (Some(remote), Some(setup)) = (&mut play.remote, &play.setup) {
					// Never advance the local draft state machine for a hosted game.
					// The host chooses when the next round or position becomes public.
					match setup.bench_indices().and_then(|picks| remote.choose_bench(picks)) {
						Ok(()) => {
							play.setup = None;
							play.warning.clear();
							play.fingerprint = 0;
						}
						Err(message) => play.warning = message,
					}
				} else if let Some(session) = play.setup.as_mut() {
					if session.can_confirm()
						&& session.actor_player().is_none_or(|p| cfg.actor(p).is_human())
					{
						match session.confirm_human() {
							Ok(()) => play.warning.clear(),
							Err(err) => play.warning = err,
						}
						complete_setup_if_ready(play, cfg.time_control);
					}
				}
			}
			Command::Recover | Command::Pass => {
				if can_act(play, cfg) {
					let action = if c == Command::Pass { Action::Pass } else { Action::Recover };
					if play.game.legal_actions().contains(&action) {
						apply_action(play, action);
						self.close();
					}
				}
			}
		}
		self.inspecting = false;
	}
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_click(
	buttons: Res<ButtonInput<MouseButton>>,
	mut clicks: MessageReader<bevy::input::mouse::MouseButtonInput>,
	windows: Query<&Window>,
	mut play: ResMut<PlayState>,
	cfg: Res<ConfigRes>,
	keys: Res<ButtonInput<KeyCode>>,
	layout: Res<UiLayout>,
	mut cam: ResMut<camera::BoardCamera>,
	mut leave: MessageWriter<LeaveMatch>,
	mut desk: ResMut<Desk>,
	mut prefs: ResMut<Preferences>,
	time: Res<Time<Real>>,
	touches: Res<Touches>,
	mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
) {
	if desk.controls.blocked() || desk.completion.open() {
		// Discard in-flight gestures, not the keyboard focus or selected tile.
		desk.press = None;
		desk.recent = None;
		desk.swiped = false;
		clicks.clear();
		wheel.clear();
		return;
	}
	let Some(window) = windows.iter().next() else { return };
	// ButtonInput merges multiple clicks delivered between frames. Count the
	// raw presses as well so a double-click never becomes a single game action.
	let double = clicks
		.read()
		.filter(|e| e.button == MouseButton::Left && e.state.is_pressed())
		.count()
		> 1;
	let now = time.elapsed_secs_f64();
	let solo = play.game.rules().solo;
	let l = Layout::new(layout.width, layout.height);
	if desk.more && keys.just_pressed(KeyCode::Escape) {
		return;
	}
	if keys.just_pressed(KeyCode::Escape) {
		desk.press = None;
		desk.recent = None;
		if desk.covered() || desk.inspecting || desk.focus.is_some() {
			desk.close();
			return;
		}
		if play.selection != Selection::None
			|| play.setup.as_ref().is_some_and(|s| !s.selected.is_empty())
		{
			if let Some(session) = play.setup.as_mut() {
				session.selected.clear();
			}
			play.selection = Selection::None;
			play.warning.clear();
		} else if play.remote.as_ref().is_some_and(|r| r.session.queued().is_some()) {
			desk.command(Command::CancelReply, &mut play, &cfg, &mut prefs, &mut leave);
		} else if play.from_shell {
			if play.remote.as_ref().is_some_and(|r| {
				!r.ranked_over()
					&& matches!(
						r.phase,
						apa_kan_view::GamePhase::Playing | apa_kan_view::GamePhase::Drafting
					)
			}) {
				desk.panel = Panel::Leave;
			} else {
				leave.write(LeaveMatch);
			}
		}
		return;
	}
	if desk.enlarged.is_none() {
		if keys.just_pressed(KeyCode::Tab)
			|| keys.just_pressed(KeyCode::KeyI)
			|| keys.just_pressed(KeyCode::Enter)
			|| keys.just_pressed(KeyCode::Space)
		{
			desk.recent = None;
			let pieces = desk.pieces(&play, l, &layout);
			if !pieces.is_empty() {
				let empty = if solo {
					play.game.board().node_count() - play.game.tiles().count()
				} else {
					0
				};
				let n = pieces.len() + empty;
				if keys.just_pressed(KeyCode::Tab) {
					let backwards =
						keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
					desk.focus = Some(if backwards {
						(desk.focus.unwrap_or(0) + n - 1) % n
					} else {
						desk.focus.map_or(0, |i| (i + 1) % n)
					});
				} else if solo
					&& !keys.just_pressed(KeyCode::KeyI)
					&& !desk.covered()
					&& can_act(&play, &cfg)
				{
					if let Some(piece) = desk.focus.and_then(|i| pieces.get(i)) {
						if puzzle_view::role(&play.game, piece.tile).is_some() {
							desk.enlarged = Some(piece.tile);
						} else {
							let hud = if piece.board { cam.to_world(piece.pos) } else { piece.pos };
							tap_effect(&mut play, &layout, &cfg, hud, piece.pos, false);
						}
					} else if let Some(id) = desk.focused_site(&play.game, pieces.len()) {
						let pos = world_v(&layout, play.game.board().position(id));
						tap_effect(&mut play, &layout, &cfg, cam.to_world(pos), pos, false);
					}
					desk.focus = None;
				} else if let Some(piece) = desk.focus.and_then(|i| pieces.get(i)) {
					desk.enlarged = Some(piece.tile);
				} else if keys.just_pressed(KeyCode::KeyI) {
					desk.inspecting = !desk.inspecting;
				}
			}
			return;
		}
		if desk.panel == Panel::Graveyard {
			let delta = wheel.read().map(|e| e.x + e.y).sum::<f32>();
			if delta.abs() > 0.01 {
				desk.command(Command::Page(delta < 0.), &mut play, &cfg, &mut prefs, &mut leave);
			}
		}
	}
	let browsing = matches!(desk.panel, Panel::Placement(_));
	if browsing || (!desk.covered() && play.setup.is_none() && !solo) {
		for (key, fwd) in [(KeyCode::ArrowLeft, false), (KeyCode::ArrowRight, true)] {
			if keys.just_pressed(key) {
				if browsing {
					desk.command(Command::Page(fwd), &mut play, &cfg, &mut prefs, &mut leave);
				} else {
					desk.recent = None;
					step_history(&mut play, fwd);
				}
				return;
			}
		}
	}
	if desk.recent.as_ref().is_some_and(|tap| !tap.current(&play)) {
		desk.recent = None;
	}
	if desk.press.is_none()
		&& desk.recent.as_ref().is_some_and(|tap| now - tap.time >= INSPECT_WINDOW)
	{
		if let Some(tap) = desk.recent.take() {
			tap.finish(&mut play, &cfg);
		}
	}
	if touches.iter().count() > 1 || touches.iter_just_canceled().next().is_some() {
		desk.press = None;
		desk.recent = None;
		return;
	}
	let down = touches.iter_just_pressed().next();
	let up = touches.iter_just_released().next();
	let pressed = down.is_some() || buttons.just_pressed(MouseButton::Left);
	let released = up.is_some() || buttons.just_released(MouseButton::Left);
	let cursor = up
		.or(down)
		.or_else(|| touches.iter().next())
		.map(|t| t.position())
		.or_else(|| window.cursor_position());
	let Some(screen) = cursor else {
		desk.press = None;
		return;
	};
	if pressed {
		if cam.intro_active() {
			cam.finish_intro(false);
			desk.press = None;
			return;
		}
		// The puzzle toolbar is handled by Bevy buttons.
		if solo
			&& !desk.covered()
			&& (screen.y < l.puzzle_viewport().min.y
				|| (crate::puzzle::is_puzzle_win(play.game.status())
					&& screen.y >= l.puzzle_viewport().max.y))
		{
			return;
		}
		desk.focus = None;
		desk.swiped = false;
		desk.press = Some((down.map_or(screen, |t| t.start_position()), now));
	}
	let Some((start, when)) = desk.press else { return };
	let pos = l.world(screen);
	let board = cam.to_board(pos);
	let hit_test = |desk: &Desk| {
		desk.pieces(&play, l, &layout).into_iter().find(|item| {
			if item.board && !l.board_viewport(solo).contains(screen) {
				return false;
			}
			let point = if item.board { board } else { pos };
			item.pos.distance(point) <= item.r + 4.
		})
	};
	if pressed && !released {
		desk.pressed_piece =
			if desk.enlarged.is_none() && !desk.buttons.iter().any(|(r, _)| r.contains(screen)) {
				hit_test(&desk)
			} else {
				None
			};
	}
	desk.swiped |= start.distance(screen) > 10.;
	if desk.swiped {
		desk.recent = None;
		if released {
			desk.press = None;
			let delta = start - screen;
			if desk.enlarged.is_none() && delta.x.abs() > 32. && delta.x.abs() > delta.y.abs() {
				if browsing || desk.panel == Panel::Graveyard {
					desk.command(
						Command::Page(delta.x > 0.),
						&mut play,
						&cfg,
						&mut prefs,
						&mut leave,
					);
				} else if !desk.covered() && l.phone {
					l.swipe_row(&mut play, start, delta.x > 0.);
				}
			}
		}
		return;
	}
	// A slow frame can deliver a quick tap’s release more than 500 ms after
	// the press. Only a pointer still held down can start inspection.
	let long = !released && now - when >= 0.5;
	if !released && !long {
		return;
	}
	desk.press = None;
	if let Some(cmd) = desk.buttons.iter().find(|(rect, _)| rect.contains(screen)).map(|b| b.1) {
		if matches!(cmd, Command::Zoom(_)) {
			if let Some(tap) = desk.recent.take() {
				tap.finish(&mut play, &cfg);
			}
		}
		desk.command(cmd, &mut play, &cfg, &mut prefs, &mut leave);
		return;
	}
	if desk.enlarged.is_some() {
		if (screen.x - l.w * 0.5).abs() > 274. || (screen.y - l.h * 0.5).abs() > l.h * 0.462 {
			desk.close();
		}
		return;
	}
	let hit = hit_test(&desk);
	// Removing a pick can shift the entire tray under the pointer. A second
	// press at the original position still inspects the removed tile.
	if desk.recent.as_ref().is_some_and(|tap| {
		(matches!(tap.effect, TapEffect::Draft { .. }) && tap.screen.distance(screen) <= 10.)
			|| hit.is_some_and(|item| item.tile == tap.piece.tile && item.pos == tap.piece.pos)
	}) {
		if let Some(tap) = desk.recent.take() {
			desk.enlarged = Some(tap.inspect(&mut play));
			desk.inspecting = false;
			return;
		}
	}
	if let Some(item) = hit {
		if solo
			&& play.game.board().name() == "Blue Crossing"
			&& matches!(play.selection, Selection::Piece(_))
			&& puzzle_view::role(&play.game, item.tile).is_some()
			&& !long && !double
			&& !desk.inspecting
		{
			play.warning = "The guardian counts as one step. Land on an empty site.".into();
			desk.recent = None;
			return;
		}
		if (solo && puzzle_view::role(&play.game, item.tile).is_some())
			|| long || double
			|| desk.inspecting
			|| desk.panel == Panel::Graveyard
		{
			desk.enlarged = Some(item.tile);
			desk.inspecting = false;
			desk.recent = None;
			return;
		}
	}
	if desk.covered() || desk.inspecting || long {
		return;
	}
	if let Some(previous) = desk.recent.take() {
		previous.finish(&mut play, &cfg);
	}
	let effect = tap_effect(&mut play, &layout, &cfg, pos, board, hit.is_some());
	if let (Some(piece), Some(effect)) = (hit, effect) {
		desk.recent = Some(RecentTap {
			piece,
			screen,
			time: now,
			turn: play.game.turn_count(),
			stage: play.setup.as_ref().map(|s| s.stage),
			effect,
		});
	}
}
