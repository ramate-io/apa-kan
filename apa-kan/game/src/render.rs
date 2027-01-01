//! Headless PNG renderer for the geometric board, tiles, and both benches.

use std::path::Path;
use std::sync::OnceLock;

use apa_kan_tile_art::{self as art, FaceLayout, FacePlan};
use image::{Rgba, RgbaImage};

use crate::board::NodeId;
use crate::characters::{CharacterId, CharacterLibrary};
use crate::game::{BudgetToken, CaptureDest, DeckSlot, Game, Player, Tile};
use crate::visual::{self, contact, CaptureFlash, ViewLayout};

pub fn write_png(game: &Game, path: impl AsRef<Path>, caption: &str) -> Result<(), String> {
	write_png_sized(game, path, caption, 1280, 960)
}

pub fn write_png_sized(
	game: &Game,
	path: impl AsRef<Path>,
	caption: &str,
	width: u32,
	height: u32,
) -> Result<(), String> {
	write_png_view(game, path, caption, width, height, None)
}

pub fn write_png_view(
	game: &Game,
	path: impl AsRef<Path>,
	caption: &str,
	width: u32,
	height: u32,
	selected: Option<NodeId>,
) -> Result<(), String> {
	write_png_view_flash(game, path, caption, width, height, selected, None)
}

pub fn write_png_view_flash(
	game: &Game,
	path: impl AsRef<Path>,
	caption: &str,
	width: u32,
	height: u32,
	selected: Option<NodeId>,
	flash: Option<&CaptureFlash>,
) -> Result<(), String> {
	write_png_view_preview(game, path, caption, width, height, selected, flash, &[])
}

fn png_layout(game: &Game, width: u32, height: u32) -> ViewLayout {
	if game.rules().solo {
		let mut layout = ViewLayout::from_window_fitting_board(
			width as f32,
			height as f32,
			game.rules().bag_size as usize,
			game.board(),
		);
		layout.origin_x = 0.;
		if crate::puzzle_catalog::by_name(game.board().name()).is_some() {
			// The outer ring is centered on the origin. The asymmetrical graph
			// bounds omit the lower root ornaments and the tips of the leaves.
			layout.board_origin = [0., 0.];
			layout.origin_y += layout.tile_radius;
		}
		crate::tree_art::fit_nodes(&mut layout);
		crate::puzzle_view::size_tiles(&mut layout, game);
		layout
	} else {
		ViewLayout::from_window_with_deck(
			width as f32,
			height as f32,
			game.rules().bag_size as usize,
		)
	}
}

/// Preview-only board PNG with character medallions in tile centers.
/// Generation and the live painter do not call this.
pub fn write_png_view_preview(
	game: &Game,
	path: impl AsRef<Path>,
	caption: &str,
	width: u32,
	height: u32,
	selected: Option<NodeId>,
	flash: Option<&CaptureFlash>,
	characters: &[(NodeId, &RgbaImage)],
) -> Result<(), String> {
	let layout = png_layout(game, width, height);
	let bg = visual::rgb8(game.palette().map(|p| p.background).unwrap_or(visual::BG_RGB));
	let mut img = RgbaImage::from_pixel(width, height, rgba(bg[0], bg[1], bg[2], 255));
	// Paint the node outlines above the playable edges as in the live camera.
	let art = crate::puzzle_view::art(&layout, game, Default::default());
	let (background, sockets) = art.split_at(art.partition_point(|p| p.z < visual::Z_ARC));
	draw_grove_art(&mut img, background, &layout);
	draw_arcs(&mut img, game, &layout);
	draw_grove_art(&mut img, sockets, &layout);
	draw_nodes(&mut img, game, &layout);
	draw_tiles_preview(&mut img, game, &layout, characters);
	draw_pattern_overlay(&mut img, game, &layout);
	draw_marks(&mut img, game, &layout, selected);
	if !game.rules().solo {
		draw_graveyard_panel(&mut img, game, &layout);
	}
	draw_benches(&mut img, game, &layout, flash);
	if !game.rules().solo {
		draw_history_bar(&mut img, &layout);
	}
	draw_hud(&mut img, game, &layout, caption);
	if game.rules().pattern_book.is_some() {
		crate::pattern_cards::draw_book_rail(&mut img, game);
	}
	img.save(path.as_ref()).map_err(|e| e.to_string())
}

// Preserve stroke depth for both PNGs and transparent lesson layers.
pub(crate) struct ContactLayer<C> {
	strokes: Vec<(f32, Vec<[f64; 2]>, f32, C)>,
	fills: Vec<(f32, Vec<[[f32; 2]; 3]>, C)>,
}
impl<C: contact::Ink> contact::Surface<C> for ContactLayer<C> {
	fn stroke(&mut self, pts: &[[f64; 2]], width: f32, color: C, z: f32) {
		self.strokes.push((z, pts.to_vec(), width, color));
	}
	fn triangles(&mut self, tris: &[[[f32; 2]; 3]], color: C, z: f32) {
		self.fills.push((z, tris.to_vec(), color));
	}
}
impl<C> ContactLayer<C> {
	pub(crate) fn new() -> Self {
		Self { strokes: Vec::new(), fills: Vec::new() }
	}
	pub(crate) fn paint(mut self, img: &mut RgbaImage, rgba: impl Fn(C) -> Rgba<u8>) {
		self.strokes.sort_by(|a, b| a.0.total_cmp(&b.0));
		// Keep the score backgrounds above beads but behind their digits.
		self.fills.sort_by(|a, b| a.0.total_cmp(&b.0));
		let mut fills = self.fills.into_iter().peekable();
		for (z, pts, width, color) in self.strokes {
			while let Some((_, tris, color)) = fills.next_if(|f| f.0 <= z) {
				fill_tris(img, &tris, rgba(color));
			}
			stroke_polyline(img, &pts, rgba(color), f64::from(width));
		}
		for (_, tris, color) in fills {
			fill_tris(img, &tris, rgba(color));
		}
	}
}
impl contact::Ink for Rgba<u8> {
	fn ring([r, g, b]: [u8; 3]) -> Self {
		rgba(r, g, b, 255)
	}
	// The PNG exporter uses a dark board. Use lighter values of the two inks.
	fn score(negative: bool) -> (Self, Self) {
		if negative {
			(Self::ring([228, 186, 181]), Self::ring([54, 43, 44]))
		} else {
			(Self::ring([181, 212, 195]), Self::ring([38, 53, 47]))
		}
	}
}

fn draw_arcs(img: &mut RgbaImage, game: &Game, layout: &ViewLayout) {
	let board = game.board();
	let mut layer = ContactLayer::new();
	for arc in board.arcs() {
		let samples = visual::arc_path(arc);
		let pts: Vec<[f64; 2]> = samples.iter().map(|p| image_pt(layout, *p)).collect();
		let ink = if game.rules().is_pattern() {
			crate::rosette_art::circle_ink(arc.circle)
		} else {
			visual::board_arc_rgb(game.palette())
		};
		let style = contact::Style::new(layout.tile_radius, rgb_of(ink)).on_arc(arc);
		let (from, to) = visual::contact_tiles(game, arc, None);
		contact::draw(&mut layer, &pts, from, to, game.rules(), style);
	}
	layer.paint(img, std::convert::identity);
}

fn draw_nodes(img: &mut RgbaImage, game: &Game, layout: &ViewLayout) {
	let board = game.board();
	for id in 0..board.node_count() as u8 {
		let p = image_pt(layout, board.position(id));
		let mark = visual::node_mark(game, id);
		if game.tile_at(id).is_some() {
			continue;
		}
		if crate::puzzle_view::painted_node(game, mark) {
			continue;
		}
		let fill = visual::node_fill_rgb(mark, game.palette());
		match mark {
			visual::NodeMark::TeamSpawn(team) => {
				let radius =
					f64::from(layout.node_radius * 1.2).max(f64::from(layout.spawn_radius));
				let pip = rgb_of(visual::team_spawn_rgb(team.other()));
				fill_circle(img, tup(p), radius, rgb_of(fill));
				stroke_circle(img, tup(p), radius, pip, 1.25);
				fill_circle(img, tup(p), radius * 0.39, pip);
			}
			visual::NodeMark::OpenSpawn => {
				fill_circle(img, tup(p), f64::from(layout.spawn_radius), rgb_of(fill))
			}
			visual::NodeMark::Center => {
				fill_circle(img, tup(p), f64::from(layout.node_radius + 1.5), rgb_of(fill))
			}
			visual::NodeMark::Crown => {
				if let Some(leaf) = (board.name() == "Crown Ascent")
					.then(|| crate::tree_art::crown_leaf_near(board.position(id)))
					.flatten()
				{
					let pts: Vec<[f32; 2]> = crate::grove_tree::leaf_polygon(&leaf)
						.iter()
						.map(|q| layout.board_to_image(*q))
						.collect();
					fill_polygon(img, &pts, rgb_of(fill));
				} else {
					fill_circle(img, tup(p), f64::from(layout.scale * 0.18), rgb_of(fill));
				}
				if let Some(need) = game.crown_required_color(id) {
					fill_circle(
						img,
						tup(p),
						f64::from((layout.scale * 0.087).max(3.5)),
						rgb_of(visual::tile_rgb(need)),
					);
				}
			}
			visual::NodeMark::Rim => {
				fill_circle(img, tup(p), f64::from(layout.node_radius + 1.2), rgb_of(fill))
			}
			visual::NodeMark::Plain => {
				fill_circle(img, tup(p), f64::from(layout.node_radius), rgb_of(fill))
			}
		}
	}
}

/// Left graveyard panel (same layout and palette as the desktop client).
fn draw_graveyard_panel(img: &mut RgbaImage, game: &Game, layout: &ViewLayout) {
	let sections = visual::graveyard_sections(game);
	let n = sections.len();
	let frame = rgb_of(visual::GRAVEYARD_FRAME_RGB);
	let title = rgb_of(visual::GRAVEYARD_TITLE_RGB);
	let to_img = |pts: Vec<[f32; 2]>| -> Vec<[f32; 2]> {
		pts.into_iter().map(|p| layout.world_to_image(p)).collect()
	};
	let can_recover = !game.legal_recovers().is_empty();
	let me = game.current_player();
	// 5x7 glyphs: scale 3 (18px advance) when the label fits, else 2.
	for (si, section) in sections.iter().enumerate() {
		let r = layout.graveyard_section_rect(si, n);
		let corner = visual::GRAVEYARD_CORNER_PX;
		let body = visual::rounded_rect_points(r, corner);
		fill_polygon(img, &to_img(body.clone()), rgb_of(visual::GRAVEYARD_FILL_RGB));
		let head = layout.graveyard_header_rect(si, n);
		let header = rgb_of(visual::GRAVEYARD_HEADER_RGB);
		fill_polygon(img, &to_img(visual::rounded_rect_points(head, corner)), header);
		let half = [head[0], head[1], head[2], 0.5 * (head[1] + head[3])];
		fill_polygon(img, &to_img(visual::rounded_rect_points(half, 0.0)), header);
		let mut outline: Vec<[f64; 2]> =
			to_img(body).into_iter().map(|p| [f64::from(p[0]), f64::from(p[1])]).collect();
		outline.push(outline[0]);
		stroke_polyline(img, &outline, frame, 1.5);
		let (bc, br) = layout.graveyard_badge(si, n);
		let label_w = f64::from(bc[0] - br - layout.graveyard_label_anchor(si, n)[0] - 4.0);
		let scale = if (section.title.len() as f64) * 18.0 <= label_w { 3 } else { 2 };
		let la = layout.world_to_image(layout.graveyard_label_anchor(si, n));
		let glyph_h = 7.0 * scale as f32;
		draw_text_scaled(
			img,
			la[0].max(0.0) as u32,
			(la[1] - glyph_h / 2.0).max(0.0) as u32,
			&section.title,
			title,
			scale,
		);
		let badge_rgb = if section.live && !section.tiles.is_empty() {
			visual::GRAVEYARD_BADGE_RGB
		} else {
			visual::GRAVEYARD_FRAME_RGB
		};
		let label = section.count_label();
		let bw = if label.len() > 2 { br * 1.1 } else { 0.0 };
		fill_polygon(
			img,
			&to_img(visual::rounded_rect_points(
				[bc[0] - br - bw, bc[1] - br, bc[0] + br, bc[1] + br],
				br,
			)),
			rgb_of(badge_rgb),
		);
		let bci = layout.world_to_image([bc[0] - 0.5 * bw, bc[1]]);
		let text_w = label.len() as f32 * 12.0 - 2.0;
		draw_text(
			img,
			(bci[0] - text_w / 2.0).max(0.0) as u32,
			(bci[1] - 7.0).max(0.0) as u32,
			&label,
			title,
		);
		let count = section.tiles.len();
		let tr = f64::from(layout.graveyard_tile_radius());
		for (i, tile) in section.tiles.iter().enumerate() {
			let q = layout.world_to_image(layout.graveyard_tile_pos(si, n, i, count));
			draw_tile(img, (f64::from(q[0]), f64::from(q[1])), tr, *tile);
		}
		let mover_pile = n == 1 || (si == 0) == (me == Player::Two);
		if can_recover && mover_pile && count > 0 {
			let q = layout.world_to_image(layout.graveyard_tile_pos(si, n, 0, count));
			stroke_circle(
				img,
				(f64::from(q[0]), f64::from(q[1])),
				tr + 3.2,
				rgb_of(visual::HIGHLIGHT_RGB),
				2.5,
			);
			let hint = "RECOVER";
			let hp = layout.world_to_image(layout.graveyard_hint_pos(si, n));
			let w = hint.len() as f32 * 12.0 - 2.0;
			draw_text(
				img,
				(hp[0] - w / 2.0).max(0.0) as u32,
				(hp[1] - 7.0).max(0.0) as u32,
				hint,
				rgb_of(visual::HIGHLIGHT_RGB),
			);
		}
	}
}

fn draw_solo(
	img: &mut RgbaImage,
	[x, y]: [f32; 2],
	r: f32,
	tile: Tile,
	role: Option<crate::puzzle::opponents::Kind>,
) {
	let c = (x.into(), y.into());
	fill_circle(img, c, r.into(), rgb_of(crate::puzzle_view::backing(None)));
	draw_face(
		img,
		c,
		f64::from(r * 0.96),
		tile,
		None,
		Some(FaceLayout {
			characters: false,
			rim_style: visual::RimStyle::Nested,
			diameter: r * 2.,
			radius: r,
		}),
		rgb_of(crate::puzzle_view::backing(role)),
		|color| {
			let [r, g, b] = visual::RingPalette::default().rgb(color);
			rgba(r, g, b, 255)
		},
	);
}

fn draw_tiles_preview(
	img: &mut RgbaImage,
	game: &Game,
	layout: &ViewLayout,
	characters: &[(NodeId, &RgbaImage)],
) {
	let board = game.board();
	for id in 0..board.node_count() as u8 {
		if let Some(tile) = game.tile_at(id) {
			let p = image_pt(layout, board.position(id));
			if game.rules().solo {
				draw_solo(
					img,
					p.map(|v| v as f32),
					layout.tile_radius,
					tile,
					game.opponent_kind(id),
				);
				continue;
			}
			let art = characters
				.iter()
				.find(|(n, _)| *n == id)
				.map(|(_, a)| *a)
				.or_else(|| character_art(tile.character));
			draw_tile_preview(img, tup(p), f64::from(layout.tile_radius), tile, art);
		}
	}
}

fn draw_pattern_overlay(img: &mut RgbaImage, game: &Game, layout: &ViewLayout) {
	let Some(overlay) = visual::pattern_overlay(game) else {
		return;
	};
	let board = game.board();
	if overlay.circle.len() >= 2 {
		let mut pts: Vec<[f64; 2]> =
			overlay.circle.iter().map(|&id| image_pt(layout, board.position(id))).collect();
		pts.push(pts[0]);
		stroke_polyline(img, &pts, rgb_of(visual::PATTERN_CIRCLE_RGB), 2.4);
	}
	let r = f64::from(layout.tile_radius);
	for &id in &overlay.winning {
		let p = image_pt(layout, board.position(id));
		stroke_circle(img, tup(p), r + 7.0, rgb_of(visual::PATTERN_WIN_RGB), 3.4);
	}
	for &id in &overlay.hold_sites {
		if overlay.winning.contains(&id) {
			continue;
		}
		let p = image_pt(layout, board.position(id));
		stroke_circle(img, tup(p), r + 7.0, rgb_of(visual::PATTERN_HOLD_RGB), 3.4);
	}
	for &id in &overlay.hold_breaks {
		let p = image_pt(layout, board.position(id));
		stroke_circle(img, tup(p), r + 8.0, rgb_of(visual::PATTERN_BREAK_RGB), 3.6);
	}
	for &id in &overlay.geometric_gaps {
		let p = image_pt(layout, board.position(id));
		stroke_circle(img, tup(p), r + 6.5, rgb_of(visual::PATTERN_GAP_RGB), 2.0);
	}
	for &id in &overlay.legal_finishes {
		let p = image_pt(layout, board.position(id));
		stroke_circle(img, tup(p), r + 8.0, rgb_of(visual::PATTERN_LEGAL_RGB), 3.6);
	}
}

fn draw_marks(
	img: &mut RgbaImage,
	game: &Game,
	layout: &ViewLayout,
	selected: Option<crate::board::NodeId>,
) {
	let Some(from) = selected else {
		return;
	};
	let board = game.board();
	// Destinations follow RuleSet movement (pass-through default, hops optional).
	for id in game.legal_destinations(from) {
		let p = image_pt(layout, board.position(id));
		stroke_circle(
			img,
			tup(p),
			f64::from(layout.tile_radius + 5.0),
			rgb_of(visual::DEST_RGB),
			3.2,
		);
	}
	for id in game.legal_swap_partners(from) {
		let p = image_pt(layout, board.position(id));
		stroke_circle(
			img,
			tup(p),
			f64::from(layout.tile_radius + 5.0),
			rgb_of(visual::SWAP_RGB),
			3.2,
		);
	}
	let p = image_pt(layout, board.position(from));
	stroke_circle(
		img,
		tup(p),
		f64::from(layout.tile_radius + 7.0),
		rgb_of(visual::HIGHLIGHT_RGB),
		3.6,
	);
}

fn draw_benches(
	img: &mut RgbaImage,
	game: &Game,
	layout: &ViewLayout,
	flash: Option<&CaptureFlash>,
) {
	if game.rules().solo {
		// The single-player hand has no budget stacks or vacant opponent seat.
		let hand = game.bench(Player::One);
		let slots = layout.n_deck_slots.max(hand.len()) as f32;
		let r = (layout.height * 0.028).min(layout.width / (2.5 * slots));
		let count = hand.len().saturating_sub(1) as f32;
		for (i, tile) in hand.iter().enumerate() {
			let x = layout.width * 0.5 + (i as f32 - count * 0.5) * 2.45 * r;
			let y = (layout.height * 0.925).min(layout.height - 29. - r);
			draw_solo(img, [x, y], r, *tile, None);
		}
		return;
	}
	for player in [Player::Two, Player::One] {
		let deck = game.deck_slots(player);
		let n = deck.len();
		for (i, slot) in deck.iter().enumerate() {
			let p = layout.bench_pos(player, i, n);
			let q = layout.world_to_image(p);
			let c = (f64::from(q[0]), f64::from(q[1]));
			let r = f64::from(layout.bench_tile_radius);
			match slot {
				DeckSlot::Empty => draw_solid_token(img, c, r, player),
				DeckSlot::Live(tile) => {
					draw_tile(img, c, r, *tile);
					if flash.is_some_and(|f| f.highlights_tile(tile.id, CaptureDest::Bench)) {
						draw_capture_glow(img, c, r);
					}
				}
				DeckSlot::Spent(_) => {}
			}
		}
		let tokens = game.budget_tokens(player);
		let n = tokens.len();
		// Painter's algorithm matches Bevy `token_stack_*_z`: index 0 is the
		// back of the pile; each later disc's opaque fill covers the previous
		// rim so stacked edges show, not rims shining through the front face.
		for i in 0..n {
			let p = layout.budget_stack_pos(player, i, n);
			let q = layout.world_to_image(p);
			let c = (f64::from(q[0]), f64::from(q[1]));
			let r = f64::from(layout.bench_tile_radius);
			draw_solid_token(img, c, r, player);
			if let BudgetToken::Captured(tile) = tokens[i] {
				if flash.is_some_and(|f| f.highlights_tile(tile.id, CaptureDest::Tokens)) {
					draw_capture_glow(img, c, r);
				}
			}
		}
	}
}

/// Lower-left history bar, as the desktop client draws it at the live
/// position (PNG snapshots are always live).
fn draw_history_bar(img: &mut RgbaImage, layout: &ViewLayout) {
	let to_img = |pts: Vec<[f32; 2]>| -> Vec<[f32; 2]> {
		pts.into_iter().map(|p| layout.world_to_image(p)).collect()
	};
	let bar = layout.history_bar_rect();
	fill_polygon(
		img,
		&to_img(visual::rounded_rect_points(bar, 8.0)),
		rgb_of(visual::GRAVEYARD_FILL_RGB),
	);
	for (rect, fwd) in [(layout.history_back_rect(), false), (layout.history_fwd_rect(), true)] {
		fill_polygon(
			img,
			&to_img(visual::rounded_rect_points(rect, 8.0)),
			rgb_of(visual::GRAVEYARD_HEADER_RGB),
		);
		fill_polygon(
			img,
			&to_img(visual::history_arrow(rect, fwd)),
			rgb_of(visual::GRAVEYARD_EMPTY_RGB),
		);
	}
	let lp = layout.world_to_image(layout.history_label_pos());
	let label = "LIVE";
	let w = label.len() as f32 * 12.0 - 2.0;
	draw_text(
		img,
		(lp[0] - w / 2.0).max(0.0) as u32,
		(lp[1] - 7.0).max(0.0) as u32,
		label,
		rgb_of(visual::GRAVEYARD_EMPTY_RGB),
	);
}

fn draw_capture_glow(img: &mut RgbaImage, c: (f64, f64), r: f64) {
	let scale = (r / f64::from(visual::PREV_TILE_RADIUS_PX)).max(0.4);
	stroke_circle(img, c, r + 2.4 * scale, rgb_of(visual::CAPTURE_GLOW_INNER_RGB), 1.6 * scale);
	stroke_circle(img, c, r + 4.6 * scale, rgb_of(visual::CAPTURE_GLOW_RGB), 2.2 * scale);
}

fn draw_hud(img: &mut RgbaImage, game: &Game, layout: &ViewLayout, caption: &str) {
	let hi = rgba(230, 230, 220, 255);
	let mid = rgba(200, 204, 190, 255);
	let lo = rgba(140, 146, 156, 255);
	let title = if game.rules().solo {
		format!("Ododo    {}", game.board().name())
	} else {
		"Ododo    8-petal rosette".into()
	};
	draw_text(img, 16, 12, &title, hi);
	let turn = visual::format_turn_line(game, "human");
	let mut y = 30u32;
	if !caption.is_empty() && !caption.eq_ignore_ascii_case(&turn) {
		draw_text(img, 16, y, caption, mid);
		y += 18;
	}
	draw_text(img, 16, y, &turn, mid);
	draw_text(img, 16, (layout.height - 22.0) as u32, &visual::help_text(game.rules()), lo);
}

fn draw_grove_art(img: &mut RgbaImage, art: &[crate::tree_art::ArtPoly], layout: &ViewLayout) {
	for poly in art {
		let tris: Vec<[[f32; 2]; 3]> = poly
			.tris
			.iter()
			.map(|t| {
				[
					layout.world_to_image(t[0]),
					layout.world_to_image(t[1]),
					layout.world_to_image(t[2]),
				]
			})
			.collect();
		let c = visual::rgb8(poly.color);
		fill_tris(img, &tris, rgba(c[0], c[1], c[2], (255. * poly.opacity).round() as u8));
	}
}

fn draw_solid_token(img: &mut RgbaImage, c: (f64, f64), r: f64, player: Player) {
	fill_circle(img, c, r, rgb_of(visual::owner_fill_rgb(player)));
	stroke_circle(img, c, r, rgb_of(visual::BLANK_TOKEN_RIM_RGB), (r * 0.10).max(1.4));
}

fn draw_tile(img: &mut RgbaImage, c: (f64, f64), r: f64, tile: Tile) {
	draw_tile_preview(img, c, r, tile, character_art(tile.character));
}

fn character_art(id: CharacterId) -> Option<&'static RgbaImage> {
	if id.is_faceless() {
		return None;
	}
	let idx = id.index()?;
	let cache = character_art_cache();
	cache.get(idx).and_then(|img| img.as_ref())
}

fn character_art_cache() -> &'static [Option<RgbaImage>] {
	static CACHE: OnceLock<Vec<Option<RgbaImage>>> = OnceLock::new();
	CACHE.get_or_init(|| {
		let Ok(lib) = CharacterLibrary::load() else {
			return Vec::new();
		};
		lib.all()
			.iter()
			.map(|ch| {
				let path = lib.asset_path(ch)?;
				std::fs::read(&path).ok().and_then(|bytes| {
					image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok().map(
						|img| {
							let img = img.to_rgba8();
							let max_dim = 768u32;
							let dim = img.width().max(img.height());
							if dim <= max_dim {
								return img;
							}
							let scale = max_dim as f32 / dim as f32;
							let w = (img.width() as f32 * scale).round().max(1.0) as u32;
							let h = (img.height() as f32 * scale).round().max(1.0) as u32;
							image::imageops::resize(
								&img,
								w,
								h,
								image::imageops::FilterType::Triangle,
							)
						},
					)
				})
			})
			.collect()
	})
}

fn draw_tile_preview(
	img: &mut RgbaImage,
	c: (f64, f64),
	r: f64,
	tile: Tile,
	character: Option<&RgbaImage>,
) {
	draw_face(
		img,
		c,
		r,
		tile,
		character,
		None,
		rgb_of(visual::owner_fill_rgb(tile.owner)),
		|color| rgb_of(visual::tile_rgb(color)),
	);
}

/// Reuse the PNG renderer's actual ring, mark and emblem geometry, including
/// every special ring, with the live match's palette and embedded portraits.
#[cfg(test)]
fn menu_face(
	tile: Tile,
	atlas: Option<&RgbaImage>,
	characters: bool,
	style: visual::RimStyle,
) -> RgbaImage {
	menu_face_at(tile, atlas, characters, style, visual::RingPalette::default(), 192.)
}

#[cfg(any(test, feature = "desktop"))]
pub(crate) fn menu_face_at(
	tile: Tile,
	atlas: Option<&RgbaImage>,
	characters: bool,
	rim_style: visual::RimStyle,
	palette: visual::RingPalette,
	diameter: f32,
) -> RgbaImage {
	let portrait = atlas.filter(|_| characters).and_then(|atlas| {
		let index = tile.character.index()?.checked_sub(1)? as u32;
		Some(
			image::imageops::crop_imm(atlas, index % 5 * 160, index / 5 * 160, 160, 160).to_image(),
		)
	});
	// Give the rim a smooth alpha mask.
	let radius = art::MENU_RADIUS;
	let size = (radius * 2.) as u32;
	let top = if tile.emblem.is_none() { 0 } else { (size as f32 * art::eclipse::RISE) as u32 };
	let mut img = RgbaImage::from_fn(size, size + top, |x, y| {
		let d = (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - top as f32 - radius);
		let [r, g, b] = art::LIGHT_RIM;
		Rgba([r, g, b, ((radius - d).clamp(0., 1.) * 255.) as u8])
	});
	let center = (f64::from(radius), f64::from(radius) + f64::from(top));
	draw_face(
		&mut img,
		center,
		f64::from(art::MENU_INNER),
		tile,
		portrait.as_ref(),
		Some(FaceLayout::menu(characters, rim_style, diameter)),
		if tile.owner == Player::Two {
			let [r, g, b] = visual::DARK_BACK;
			Rgba([r, g, b, 255])
		} else {
			Rgba([255, 255, 255, 255])
		},
		|color| {
			let [r, g, b] = palette.rgb(color);
			Rgba([r, g, b, 255])
		},
	);
	img
}

#[allow(clippy::too_many_arguments)]
fn draw_face(
	img: &mut RgbaImage,
	c: (f64, f64),
	r: f64,
	tile: Tile,
	character: Option<&RgbaImage>,
	menu: Option<FaceLayout>,
	paper: Rgba<u8>,
	ink: impl Fn(crate::game::TileColor) -> Rgba<u8>,
) {
	fill_circle(img, c, r, paper);
	let primary = ink(tile.primary());
	let down = visual::CAPTURE_DOWN_IMAGE;
	let FacePlan { rim, marks, cap } = if let Some(layout) = &menu {
		layout.plan(tile, [c.0, c.1], r as f32, down)
	} else {
		// Borderless board exports retain their polar, ring-colored marks.
		let radius = r as f32;
		let pos = [c.0 as f32, c.1 as f32];
		let draw = visual::TileRingDraw::for_radius(radius);
		let count = visual::capture_mark_count(tile);
		let triangle = tile.capture == crate::game::CaptureMark::Triangle;
		FacePlan {
			rim: art::RimPlan::new(
				[c.0, c.1],
				radius,
				tile,
				Default::default(),
				down,
				&visual::tile_notches(tile, down),
			),
			marks: (0..count)
				.map(|i| draw.capture_mark_poly(pos, radius, i, count, down, triangle))
				.collect(),
			cap: art::eclipse::plan(tile.emblem, pos, radius, [-down[0], -down[1]], 2. * radius),
		}
	};
	if let Some(art) = character {
		blit_character_medallion(img, c, f64::from(rim.portrait_radius), art);
	}
	for stroke in rim.strokes {
		stroke_polyline(img, &stroke.points, ink(stroke.color), stroke.width.into());
	}
	for (color, tris) in rim.beads {
		fill_tris(img, &tris, ink(color));
	}
	let ink = match (&menu, tile.owner) {
		(None, _) => primary,
		(_, Player::One) => {
			let [r, g, b] = art::LIGHT_MARK;
			Rgba([r, g, b, 255])
		}
		(_, Player::Two) => Rgba([255; 4]),
	};
	for poly in marks {
		fill_polygon(img, &poly, ink);
	}
	if let Some(cap) = cap {
		let [r, g, b] = art::LIGHT_RIM;
		let dark = Rgba([r, g, b, 255]);
		let glyph = if paper[1] < 128 { Rgba([255; 4]) } else { dark };
		fill_polygon(img, &cap.backing, paper);
		// The border follows the backing in borderless board exports.
		let border = if menu.is_none() { paper } else { dark };
		stroke_polyline(img, &cap.border, border, cap.width.into());
		fill_tris(img, &cap.ink, glyph);
	}
}

fn image_pt(layout: &ViewLayout, p: [f64; 2]) -> [f64; 2] {
	let q = layout.board_to_image(p);
	[f64::from(q[0]), f64::from(q[1])]
}

fn tup(p: [f64; 2]) -> (f64, f64) {
	(p[0], p[1])
}

fn rgb_of(rgb: [f32; 3]) -> Rgba<u8> {
	let c = visual::rgb8(rgb);
	rgba(c[0], c[1], c[2], 255)
}

pub(crate) fn stroke_polyline(img: &mut RgbaImage, pts: &[[f64; 2]], color: Rgba<u8>, width: f64) {
	for w in pts.windows(2) {
		draw_line(img, (w[0][0], w[0][1]), (w[1][0], w[1][1]), color, width);
	}
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba<u8> {
	Rgba([r, g, b, a])
}

fn blend(dst: &mut Rgba<u8>, src: Rgba<u8>, a: f64) {
	if a <= 0.0 {
		return;
	}
	let a = a.min(1.0);
	// Lesson strokes are composited over a transparent layer so the tree,
	// highlighted paths and Fan mask remain visible underneath.
	let a = if dst[3] == 255 {
		a
	} else {
		let alpha = a + (1. - a) * f64::from(dst[3]) / 255.;
		dst[3] = (alpha * 255.).round() as u8;
		a / alpha
	};
	let ia = 1.0 - a;
	for i in 0..3 {
		dst.0[i] = (f64::from(dst.0[i]) * ia + f64::from(src.0[i]) * a) as u8;
	}
}

fn put(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>, a: f64) {
	if x < 0 || y < 0 {
		return;
	}
	let (w, h) = (img.width() as i32, img.height() as i32);
	if x >= w || y >= h {
		return;
	}
	blend(&mut img.get_pixel_mut(x as u32, y as u32), color, a);
}

fn fill_polygon(img: &mut RgbaImage, pts: &[[f32; 2]], color: Rgba<u8>) {
	fill_tris(img, &visual::polygon_triangles(pts), color);
}

pub(crate) fn fill_tris(img: &mut RgbaImage, tris: &[[[f32; 2]; 3]], color: Rgba<u8>) {
	for tri in tris {
		fill_triangle(
			img,
			(f64::from(tri[0][0]), f64::from(tri[0][1])),
			(f64::from(tri[1][0]), f64::from(tri[1][1])),
			(f64::from(tri[2][0]), f64::from(tri[2][1])),
			color,
		);
	}
}

fn fill_triangle(
	img: &mut RgbaImage,
	a: (f64, f64),
	b: (f64, f64),
	c: (f64, f64),
	color: Rgba<u8>,
) {
	let minx = a.0.min(b.0).min(c.0).floor() as i32 - 1;
	let maxx = a.0.max(b.0).max(c.0).ceil() as i32 + 1;
	let miny = a.1.min(b.1).min(c.1).floor() as i32 - 1;
	let maxy = a.1.max(b.1).max(c.1).ceil() as i32 + 1;
	let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
	if area.abs() < 1e-6 {
		return;
	}
	for y in miny..=maxy {
		for x in minx..=maxx {
			let px = f64::from(x) + 0.5;
			let py = f64::from(y) + 0.5;
			let w0 = ((b.0 - px) * (c.1 - py) - (c.0 - px) * (b.1 - py)) / area;
			let w1 = ((c.0 - px) * (a.1 - py) - (a.0 - px) * (c.1 - py)) / area;
			let w2 = 1.0 - w0 - w1;
			if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
				put(img, x, y, color, f64::from(color[3]) / 255.);
				continue;
			}
			// Translucent wash ribbons share edges. Feathering individual
			// triangles would draw the internal seams twice.
			if color[3] < 255 {
				continue;
			}
			let d = (-w0).max(-w1).max(-w2);
			let alpha = (0.55 - d * 8.0).clamp(0.0, 1.0);
			if alpha > 0.0 {
				put(img, x, y, color, alpha);
			}
		}
	}
}

/// Preview-only: circular-clip `art` into the tile center, scaled to
/// [`visual::TileRingDraw::character_fit_radius`]. Aspect ratio is preserved
/// by mapping the source's inscribed circle onto that disc.
fn blit_character_medallion(img: &mut RgbaImage, c: (f64, f64), fit: f64, art: &RgbaImage) {
	if fit < 2.0 {
		return;
	}
	let sw = f64::from(art.width());
	let sh = f64::from(art.height());
	let src_r = sw.min(sh) * 0.5;
	if src_r < 1.0 {
		return;
	}
	let minx = (c.0 - fit - 1.0).floor() as i32;
	let maxx = (c.0 + fit + 1.0).ceil() as i32;
	let miny = (c.1 - fit - 1.0).floor() as i32;
	let maxy = (c.1 + fit + 1.0).ceil() as i32;
	for y in miny..=maxy {
		for x in minx..=maxx {
			let px = f64::from(x) + 0.5;
			let py = f64::from(y) + 0.5;
			let dx = px - c.0;
			let dy = py - c.1;
			let dist = dx.hypot(dy);
			let dest_edge = (fit - dist + 0.55).clamp(0.0, 1.0);
			if dest_edge <= 0.0 {
				continue;
			}
			let sx = sw * 0.5 + dx * src_r / fit;
			let sy = sh * 0.5 + dy * src_r / fit;
			let sdx = sx - sw * 0.5;
			let sdy = sy - sh * 0.5;
			let src_edge = (src_r - sdx.hypot(sdy) + 0.55).clamp(0.0, 1.0);
			if src_edge <= 0.0 {
				continue;
			}
			let sample = sample_bilinear(art, sx, sy);
			let a = dest_edge * src_edge * f64::from(sample.0[3]) / 255.0;
			put(img, x, y, sample, a);
		}
	}
}

fn sample_bilinear(img: &RgbaImage, x: f64, y: f64) -> Rgba<u8> {
	let w = img.width();
	let h = img.height();
	if w == 0 || h == 0 {
		return Rgba([0, 0, 0, 0]);
	}
	if w == 1 && h == 1 {
		return *img.get_pixel(0, 0);
	}
	let x = x.clamp(0.0, f64::from(w.saturating_sub(1)));
	let y = y.clamp(0.0, f64::from(h.saturating_sub(1)));
	let x0 = x.floor() as u32;
	let y0 = y.floor() as u32;
	let x1 = (x0 + 1).min(w - 1);
	let y1 = (y0 + 1).min(h - 1);
	let fx = x - f64::from(x0);
	let fy = y - f64::from(y0);
	let p00 = img.get_pixel(x0, y0).0;
	let p10 = img.get_pixel(x1, y0).0;
	let p01 = img.get_pixel(x0, y1).0;
	let p11 = img.get_pixel(x1, y1).0;
	let mut out = [0u8; 4];
	for i in 0..4 {
		let v0 = f64::from(p00[i]) * (1.0 - fx) + f64::from(p10[i]) * fx;
		let v1 = f64::from(p01[i]) * (1.0 - fx) + f64::from(p11[i]) * fx;
		out[i] = (v0 * (1.0 - fy) + v1 * fy).round().clamp(0.0, 255.0) as u8;
	}
	Rgba(out)
}

fn fill_circle(img: &mut RgbaImage, c: (f64, f64), r: f64, color: Rgba<u8>) {
	let r2 = r + 0.5;
	let minx = (c.0 - r2 - 1.0).floor() as i32;
	let maxx = (c.0 + r2 + 1.0).ceil() as i32;
	let miny = (c.1 - r2 - 1.0).floor() as i32;
	let maxy = (c.1 + r2 + 1.0).ceil() as i32;
	for y in miny..=maxy {
		for x in minx..=maxx {
			let dx = f64::from(x) + 0.5 - c.0;
			let dy = f64::from(y) + 0.5 - c.1;
			let d = (dx * dx + dy * dy).sqrt();
			let a = (r2 - d + 0.5).clamp(0.0, 1.0);
			put(img, x, y, color, a);
		}
	}
}

fn stroke_circle(img: &mut RgbaImage, c: (f64, f64), r: f64, color: Rgba<u8>, width: f64) {
	let outer = r + width / 2.0;
	let inner = (r - width / 2.0).max(0.0);
	let minx = (c.0 - outer - 1.0).floor() as i32;
	let maxx = (c.0 + outer + 1.0).ceil() as i32;
	let miny = (c.1 - outer - 1.0).floor() as i32;
	let maxy = (c.1 + outer + 1.0).ceil() as i32;
	for y in miny..=maxy {
		for x in minx..=maxx {
			let dx = f64::from(x) + 0.5 - c.0;
			let dy = f64::from(y) + 0.5 - c.1;
			let d = (dx * dx + dy * dy).sqrt();
			let a = (outer + 0.5 - d).clamp(0.0, 1.0) * (d - inner + 0.5).clamp(0.0, 1.0);
			put(img, x, y, color, a);
		}
	}
}

fn draw_line(img: &mut RgbaImage, a: (f64, f64), b: (f64, f64), color: Rgba<u8>, width: f64) {
	let dx = b.0 - a.0;
	let dy = b.1 - a.1;
	let len = (dx * dx + dy * dy).sqrt().max(1.0);
	let n = (len.ceil() as i32).max(1);
	for i in 0..=n {
		let t = f64::from(i) / f64::from(n);
		fill_circle(img, (a.0 + dx * t, a.1 + dy * t), width / 2.0, color);
	}
}

fn draw_text(img: &mut RgbaImage, x: u32, y: u32, text: &str, color: Rgba<u8>) {
	draw_text_scaled(img, x, y, text, color, 2);
}

/// 5x7 glyph text with `scale` px per glyph pixel (advance `6 * scale`).
fn draw_text_scaled(img: &mut RgbaImage, x: u32, y: u32, text: &str, color: Rgba<u8>, scale: i32) {
	let mut cx = x as i32;
	let cy = y as i32;
	for ch in text.chars() {
		let g = glyph(ch);
		for (row, bits) in g.iter().enumerate() {
			for col in 0..5 {
				if bits & (1 << (4 - col)) != 0 {
					for oy in 0..scale {
						for ox in 0..scale {
							put(
								img,
								cx + col as i32 * scale + ox,
								cy + row as i32 * scale + oy,
								color,
								1.0,
							);
						}
					}
				}
			}
		}
		cx += 6 * scale;
	}
}

fn glyph(c: char) -> [u8; 7] {
	match c.to_ascii_uppercase() {
		'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
		'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
		'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
		'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
		'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
		'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
		'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
		'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
		'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
		'J' => [0b01111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
		'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
		'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
		'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
		'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
		'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
		'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
		'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
		'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
		'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
		'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
		'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
		'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
		'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010],
		'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
		'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
		'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
		'0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
		'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
		'2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
		'3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
		'4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
		'5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
		'6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
		'7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
		'8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
		'9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
		'-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
		'.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100],
		',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
		':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
		'=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
		'+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
		'/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
		'|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
		'(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
		')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
		'\'' => [0b00100, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
		' ' | _ => [0; 7],
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::{CaptureMark, Emblem, Game, Player, RingType, RuleSet, TileColor};

	#[test]
	fn all_fifteen_color_pairs_keep_distinct_rings_on_both_backings() {
		for palette in visual::RingPalette::ALL {
			for owner in [Player::One, Player::Two] {
				let dark = owner == Player::Two;
				let draw = visual::TileRingDraw::medallion(91.);
				let mut pairs = 0;
				for (i, a) in TileColor::ALL.into_iter().enumerate() {
					for &b in &TileColor::ALL[i + 1..] {
						let tile = Tile::with_rings(3, owner, &[a, b], 2, 2);
						let face =
							menu_face_at(tile, None, true, visual::RimStyle::Nested, palette, 192.);
						let on_right = |d: f32| {
							let pixel = face.get_pixel(96 + d.round() as u32, 96).0;
							[pixel[0], pixel[1], pixel[2]]
						};
						let r = draw.ring_radius(91., 0);
						assert_eq!(on_right(r), palette.rgb(a));
						assert_eq!(on_right(r - draw.gap), palette.rgb(b));
						assert_ne!(on_right(r), on_right(r - draw.gap));
						assert_eq!(
							on_right(r - draw.gap * 0.5),
							if dark { visual::DARK_BACK } else { [255; 3] }
						);
						pairs += 1;
					}
				}
				assert_eq!(pairs, 15);
			}
		}
	}

	#[test]
	fn special_rings_have_no_ink_flooding_the_gaps() {
		use RingType::*;
		use TileColor::*;
		for kind in [Zag, Braid, Bead] {
			let tile =
				Tile::with_typed_rings(1, Player::One, &[(Blue, kind), (Orange, Normal)], 2, 1);
			let face = menu_face(tile, None, true, visual::RimStyle::Nested);
			let ink = visual::DARK_BACK;
			assert!(!face.enumerate_pixels().any(|(x, y, p)| {
				let radius = (x as f32 - 96.).hypot(y as f32 - 96.);
				(52.0..82.).contains(&radius) && p.0[..3] == ink
			}));
		}
	}

	#[test]
	fn diamond_fills_stay_on_the_correct_side_of_the_curves() {
		let game = Game::new(RuleSet::pattern_maker(), 17);
		let layout = png_layout(&game, 1280, 960);
		let mut img = RgbaImage::new(1280, 960);
		let art = crate::puzzle_view::art(&layout, &game, Default::default());
		assert_eq!(art.len(), 1);
		assert_eq!(art[0].color, crate::rosette_art::circle_ink(0));
		assert!(art[0].z < visual::Z_ARC);
		assert_eq!(art[0].tris.len(), 8 * (4 + 2) * 24);
		draw_grove_art(&mut img, &art, &layout);
		let sample = |p| {
			let [x, y] = layout.board_to_image(p);
			*img.get_pixel(x.round() as u32, y.round() as u32)
		};
		// On the inner side of a diamond the straight chord is outside
		// the green region. On the outer side it is inside. Reversing
		// the arc sweeps would paint the opposite on both sides.
		use crate::pattern_catalog::{RING_I, RING_O, RING_S};
		for i in 0..8 {
			let board = game.board();
			assert_ne!(
				crate::rosette_art::circle_ink(i as u8),
				crate::rosette_art::circle_ink(((i + 1) % 8) as u8)
			);
			let [x, y] = board.position(RING_I[i]);
			assert!(sample([x * 0.5, y * 0.5])[3] > 0, "petal {i}");
			for shoulder in [RING_S[i], RING_S[(i + 7) % 8]] {
				let [u, v] = board.position(shoulder);
				let chord = |id| {
					let [x, y] = board.position(id);
					sample([(u + x) / 2., (v + y) / 2.])
				};
				assert_eq!(chord(RING_I[i]), Rgba([0; 4]));
				assert!(chord(RING_O[i])[3] > 0);
			}
		}
	}

	#[test]
	fn puzzle_and_j7_draw_identical_numbers_and_channels() {
		use RingType::*;
		use TileColor::*;
		let tile = |ring| Tile::with_typed_rings(1, Player::One, &[ring], 1, 1);
		let blue = tile((Blue, Normal));
		for path in [[[0., 0.], [60., 0.], [120., 0.]], [[0., 0.], [60., -15.], [120., 0.]]] {
			for other in [blue, tile((Green, Normal)), tile((Blue, Zag)), tile((Green, Zag))] {
				let draw = |rules| {
					let mut layer = ContactLayer::new();
					contact::draw(
						&mut layer,
						&path,
						Some(blue),
						Some(other),
						&rules,
						contact::Style::new(20., rgba(0, 0, 0, 255)),
					);
					assert_eq!(layer.fills.len(), 1);
					assert!(
						layer.strokes.iter().any(|(z, ..)| *z > layer.strokes.last().unwrap().0),
						"the number must be drawn above its outline"
					);
					(layer.strokes, layer.fills)
				};
				assert_eq!(draw(RuleSet::puzzle()), draw(RuleSet::pattern_maker()));
			}
		}
	}

	#[test]
	fn curved_scores_clear_the_lane_in_both_directions() {
		let tile =
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Blue, RingType::Normal)], 1, 1);
		let mut path = [[0., 0.], [60., -15.], [120., 0.]];
		for _ in 0..2 {
			let mut layer = ContactLayer::new();
			let style = contact::Style::new(20., rgba(0, 0, 0, 255));
			contact::draw(
				&mut layer,
				&path,
				Some(tile),
				Some(tile),
				&RuleSet::pattern_maker(),
				style,
			);
			let (_, line, _, _) = &layer.strokes[0];
			assert!((line.first().unwrap()[0] - 60.) * (line.last().unwrap()[0] - 60.) < 0.);
			let (_, outline, width, _) = layer.strokes.last().unwrap();
			assert!(outline.iter().all(|p| p[1] + f64::from(*width + style.width) * 0.5 < -15.));
			path.reverse();
		}
	}

	#[test]
	fn even_a_full_rosette_keeps_adjacent_score_outlines_apart() {
		// Stress every arc at once. Mismatch diamonds extend farther than circles.
		let game = Game::new(RuleSet::pattern_maker(), 17);
		let a = Tile::with_typed_rings(1, Player::One, &[(TileColor::Blue, RingType::Zag)], 1, 1);
		let b =
			Tile::with_typed_rings(2, Player::Two, &[(TileColor::Blue, RingType::Normal)], 1, 1);
		for (w, h) in [(390., 844.), (1280., 800.)] {
			let layout = ViewLayout::from_window_with_deck(w, h, 11);
			let mut badges: Vec<(f64, f64, f64)> = Vec::new();
			for arc in game.board().arcs() {
				let mut layer = ContactLayer::new();
				let path: Vec<_> =
					visual::arc_path(arc).iter().map(|p| image_pt(&layout, *p)).collect();
				let style = contact::Style::new(layout.tile_radius, rgba(0, 0, 0, 255)).on_arc(arc);
				contact::draw(&mut layer, &path, Some(a), Some(b), game.rules(), style);
				let (_, outline, width, _) = layer.strokes.last().unwrap();
				assert_eq!(outline.len(), 5);
				let [x, y] = [outline[1][0], outline[0][1]];
				let r = x - outline[0][0] + f64::from(*width) * 0.5;
				for &(u, v, other) in &badges {
					assert!(
						(x - u).hypot(y - v) >= r + other,
						"overlap at {}–{} on {w}px",
						arc.from,
						arc.to
					);
				}
				badges.push((x, y, r));
			}
		}
	}

	#[test]
	fn contact_symbols_are_outlines_and_preview_strokes_stop_halfway() {
		use RingType::*;
		use TileColor::*;
		let tile =
			|rings: &[(TileColor, RingType)]| Tile::with_typed_rings(1, Player::One, rings, 1, 1);
		let plain = tile(&[(Blue, Normal)]);
		let accent = tile(&[(Blue, Zag)]);
		let other = tile(&[(Orange, Normal)]);
		let triple = tile(&[(Blue, Normal), (Green, Normal), (Orange, Normal)]);
		let path = [[0., 0.], [60., 0.], [120., 0.]];
		let render = |a, b| {
			let mut layer = ContactLayer::new();
			contact::draw(
				&mut layer,
				&path,
				Some(a),
				b,
				&RuleSet::pattern_maker(),
				contact::Style::new(20., rgba(0, 0, 0, 255)),
			);
			layer
		};
		let neutral = tile(&[(Orange, Zag)]);
		for (b, n) in [(plain, 5), (other, 5), (neutral, 33)] {
			let layer = render(accent, Some(b));
			let (_, shape, width, ink) = layer.strokes.last().unwrap();
			assert_eq!(shape.len(), n);
			if n == 5 {
				assert!(ink[0] > ink[1], "negative diamonds use red");
			} else {
				assert!(ink[1] > ink[0], "zero circles use green");
			}
			assert!(visual::polyline_length(&[shape[0], shape[n - 1]]) < 1e-8);
			assert_eq!(layer.fills.len(), 1, "only the badge fill");
			let (z, tris, tint) = &layer.fills[0];
			assert_eq!(tris.len(), n - 1);
			assert!(*z < layer.strokes.last().unwrap().0);
			assert_eq!(tint[0] > tint[1], n == 5);
			assert!(tint[0].abs_diff(tint[1]) < ink[0].abs_diff(ink[1]));
			assert!(shape.iter().all(|[x, y]| (x - 60.).hypot(*y) > f64::from(*width)));
		}
		let hint = render(triple, None);
		assert_eq!(hint.strokes.len(), 4, "three stripes and the empty half");
		let split = hint.strokes[0].1[0][0];
		assert!((split - (19.2 + 115.) / 2.).abs() < 1e-5);
		assert!(hint.strokes[1..]
			.iter()
			.all(|(_, p, _, _)| (p.last().unwrap()[0] - split).abs() < 1e-5));
		let positive = render(triple, Some(triple));
		let (_, shape, _, ink) = positive.strokes.last().unwrap();
		assert_eq!(shape.len(), 33);
		assert!(ink[1] > ink[0], "positive circles use green");
		let beads = render(tile(&[(Green, Bead)]), None);
		assert_eq!(beads.strokes.len(), 1, "no line through the discs");
		assert_eq!(beads.fills.len(), 1);
	}

	#[test]
	#[ignore = "writes matched and failed contacts for art review"]
	fn edge_review() {
		use RingType::*;
		use TileColor::*;

		#[derive(Clone, Copy)]
		struct Light(Rgba<u8>);
		impl contact::Ink for Light {
			fn ring([r, g, b]: [u8; 3]) -> Self {
				Self(rgba(r, g, b, 255))
			}
		}
		let face =
			|rings: &[(TileColor, RingType)]| Tile::with_typed_rings(1, Player::One, rings, 1, 1);
		let blue = face(&[(Blue, Normal)]);
		let orange = face(&[(Orange, Normal)]);
		let zag = face(&[(Blue, Zag)]);
		let bead = face(&[(Blue, Bead)]);
		let braid = face(&[(Blue, Braid), (Orange, Braid)]);
		let tie = face(&[(Blue, Normal), (Orange, Bead)]);
		let style = contact::Style::new(54., Light(rgba(178, 198, 187, 255)));
		let paper = rgba(250, 248, 239, 255);
		let mut sheet = RgbaImage::from_pixel(960, 720, paper);
		for (row, cols) in [
			[(blue, Some(blue)), (blue, Some(orange))],
			[(zag, Some(blue)), (zag, Some(orange))],
			[(bead, Some(blue)), (bead, Some(orange))],
			[(braid, Some(braid)), (braid, Some(face(&[(Green, Normal)])))],
			[(tie, Some(blue)), (braid, None)],
		]
		.into_iter()
		.enumerate()
		{
			for (col, (a, b)) in cols.into_iter().enumerate() {
				let x = 78 + 480 * col as i64;
				let y = 80 + 144 * row as i64;
				let b = b.map(|mut t| {
					t.owner = Player::Two;
					t
				});
				let points = (0..=96)
					.map(|i| {
						let t = f64::from(i) / 96.;
						[x as f64 + 324. * t, y as f64 - 26. * (std::f64::consts::PI * t).sin()]
					})
					.collect::<Vec<_>>();
				let mut layer = ContactLayer::new();
				contact::draw(&mut layer, &points, Some(a), b, &RuleSet::pattern_maker(), style);
				layer.paint(&mut sheet, |c| c.0);
				for (at, t) in [(x, Some(a)), (x + 324, b)] {
					if let Some(tile) = t {
						let image = menu_face(tile, None, false, visual::RimStyle::Nested);
						let icon = image::imageops::resize(
							&image,
							108,
							108,
							image::imageops::FilterType::Triangle,
						);
						image::imageops::overlay(&mut sheet, &icon, at - 54, y - 54);
					} else {
						let center = (at as f64, y as f64);
						fill_circle(&mut sheet, center, 12., paper);
						stroke_circle(&mut sheet, center, 12., rgba(117, 150, 139, 255), 3.);
					}
				}
			}
		}
		sheet.save("screenshots/edge-review.png").unwrap();
	}

	#[test]
	#[ignore = "writes a contact sheet for art review"]
	fn ring_review() {
		use RingType::*;
		use TileColor::*;
		let atlas = image::open("assets/character-atlas.png").unwrap().to_rgba8();
		let mut sheet = RgbaImage::from_pixel(1096, 880, Rgba([250, 248, 239, 255]));
		use visual::RimStyle::*;
		for (j, (owner, style, characters)) in [
			(Player::One, Nested, true),
			(Player::Two, Nested, false),
			(Player::One, Split, true),
			(Player::Two, Split, false),
		]
		.into_iter()
		.enumerate()
		{
			for (i, (character, parts)) in [
				("captain", [(Blue, Zag), (Orange, Normal)]),
				("harteld", [(Green, Normal), (Blue, Zag)]),
				("cadredl", [(Maroon, Bead), (Orange, Normal)]),
				("hartish", [(Teal, Braid), (Maroon, Braid)]),
				("cosam", [(Orange, Normal), (LavenderPink, Normal)]),
			]
			.into_iter()
			.enumerate()
			{
				let mut tile = Tile::with_typed_rings(1, owner, &parts, 2, 1);
				tile.character = CharacterId::parse(character).unwrap();
				let face = menu_face(tile, Some(&atlas), characters, style);
				image::imageops::overlay(
					&mut sheet,
					&face,
					20 + 216 * i as i64,
					20 + 216 * j as i64,
				);
			}
		}
		sheet.save("screenshots/ring-review.png").unwrap();
	}

	fn px_near(img: &RgbaImage, c: [f32; 2], want: [f32; 3], r: i32) -> usize {
		let w = visual::rgb8(want);
		let mut n = 0;
		for dy in -r..=r {
			for dx in -r..=r {
				let (x, y) = (c[0] as i32 + dx, c[1] as i32 + dy);
				if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
					continue;
				}
				let p = img.get_pixel(x as u32, y as u32);
				if (0..3).map(|i| (i32::from(p[i]) - i32::from(w[i])).abs()).sum::<i32>() < 24 {
					n += 1;
				}
			}
		}
		n
	}

	#[test]
	fn flower_centers_show_the_required_ring_or_an_open_socket() -> Result<(), String> {
		let game = crate::puzzle::PuzzleSpec::load("bond")?.build_game()?;
		let layout = png_layout(&game, 480, 480);
		let center = |id| layout.board_to_image(game.board().position(id)).map(|v| v as u32);
		let [x, y] = center(2);
		for palette in visual::RingPalette::ALL {
			let mut img = RgbaImage::new(480, 480);
			draw_grove_art(&mut img, &crate::puzzle_view::art(&layout, &game, palette), &layout);
			draw_nodes(&mut img, &game, &layout);
			assert_eq!(img.get_pixel(x, y).0[..3], palette.rgb(TileColor::Green));
			for id in [3, 6] {
				let [x, y] = center(id);
				assert!(img.get_pixel(x, y).0[..3].iter().all(|&v| v < 60));
			}
		}
		Ok(())
	}

	#[test]
	fn puzzle_starts_and_links_follow_the_live_position() -> Result<(), String> {
		use crate::{
			game::Action,
			puzzle::PuzzleSpec,
			puzzle_view::{art, START},
		};
		let mut g = PuzzleSpec::load("threads")?.build_game()?;
		let l = png_layout(&g, 640, 640);
		let paint = |g: &Game| {
			let mut img = RgbaImage::new(640, 640);
			draw_grove_art(&mut img, &art(&l, g, Default::default()), &l);
			draw_nodes(&mut img, g, &l);
			img
		};
		let [left, top, right] = [0, 1, 2].map(|id| l.board_to_image(g.board().position(id)));
		let mid = l.board_to_image(g.board().arcs()[0].sample(3)[1]);
		let start = paint(&g);
		// Two mint starts with dark centers (+). The third lantern needs a move.
		for point in [left, top] {
			assert_eq!(px_near(&start, point, START, 0), 0);
			assert!(px_near(&start, point, START, 10) > 40);
		}
		assert_eq!(px_near(&start, right, START, 10), 0);
		let add = |bench_index, node| Action::Add { bench_index, node };
		g.apply(add(0, 1))?;
		assert_eq!(px_near(&paint(&g), top, START, 10), 0);
		// Lantern occupancy has no scoring checks, even on a full braid.
		g.apply(add(1, 0))?;
		assert!(g.linked(0, 1));
		assert_eq!(px_near(&paint(&g), mid, START, 10), 0);
		g.apply(Action::Move { from: 1, to: 2 })?;
		assert!(px_near(&paint(&g), top, START, 10) > 40);
		g.apply(add(0, 1))?;
		assert_eq!(g.puzzle_progress(), (2, 3));
		assert!(px_near(&paint(&g), top, START, 10) > 40);

		// A mutual bridge link has a mint ribbon, with no extra glyph over the score.
		let mut bridge = PuzzleSpec::load("weave")?.build_game()?;
		let mid = l.board_to_image(bridge.board().arcs()[0].sample(3)[1]);
		bridge.apply(add(0, 0))?;
		bridge.apply(Action::Move { from: 0, to: 1 })?;
		bridge.apply(add(1, 0))?;
		assert!(bridge.linked(0, 1));
		assert!(crate::puzzle_view::overlays(&l, &bridge)
			.iter()
			.any(|layer| layer.color == crate::puzzle_view::LINK));
		assert_eq!(px_near(&paint(&bridge), mid, START, 10), 0);
		let mut bridge = PuzzleSpec::load("weave")?.build_game()?;
		for action in [
			add(0, 0),
			Action::Move { from: 0, to: 1 },
			add(0, 0),
			Action::Move { from: 0, to: 2 },
			add(0, 0),
		] {
			bridge.apply(action)?;
		}
		assert!(crate::puzzle::is_puzzle_win(bridge.status()));
		assert_eq!(px_near(&paint(&bridge), mid, START, 10), 0);
		Ok(())
	}

	/// Rebuild the shell's transparent medallions from the actual puzzle boards.
	/// cargo test -p apa-kan --no-default-features --lib puzzle_atlas -- --ignored
	#[test]
	#[ignore = "regenerates assets/puzzle-atlas.png"]
	fn puzzle_atlas() {
		use crate::puzzle_catalog::{atlas_origin, atlas_size, CELL, PUZZLES};
		let canvas = CELL * 2;
		let radius = canvas as f32 / 2.;
		let (width, height) = atlas_size();
		let mut atlas = RgbaImage::new(width, height);
		for (i, puzzle) in PUZZLES.iter().enumerate() {
			let key = puzzle.key;
			let extent = puzzle.extent;
			let game = crate::puzzle::PuzzleSpec::load(key).unwrap().build_game().unwrap();
			let mut layout = png_layout(&game, canvas, canvas);
			layout.origin_y = 0.;
			layout.scale = radius / extent;
			layout.pixel_ratio = CELL as f32 / canvas as f32;
			if key == "bridge" {
				layout.board_origin[1] = 0.22;
			}
			crate::tree_art::fit_nodes(&mut layout);
			crate::puzzle_view::size_tiles(&mut layout, &game);
			let mut img =
				RgbaImage::from_pixel(canvas, canvas, rgb_of(game.palette().unwrap().background));
			let art = crate::puzzle_view::art(&layout, &game, Default::default());
			let (back, front) = art.split_at(art.partition_point(|p| p.z < visual::Z_ARC));
			draw_grove_art(&mut img, back, &layout);
			draw_arcs(&mut img, &game, &layout);
			draw_grove_art(&mut img, front, &layout);
			draw_nodes(&mut img, &game, &layout);
			draw_tiles_preview(&mut img, &game, &layout, &[]);
			for (x, y, pixel) in img.enumerate_pixels_mut() {
				if (x as f32 - radius + 0.5).hypot(y as f32 - radius + 0.5) > radius - 1. {
					*pixel = rgba(0, 0, 0, 0);
				}
			}
			let thumb =
				image::imageops::resize(&img, CELL, CELL, image::imageops::FilterType::CatmullRom);
			let (x, y) = atlas_origin(i);
			image::imageops::replace(&mut atlas, &thumb, i64::from(x), i64::from(y));
		}
		// Use the spare cell for the fine radial ticks around the featured board.
		let mut rim = RgbaImage::new(canvas, canvas);
		let sage = rgba(123, 165, 153, 255);
		for (x, y, pixel) in rim.enumerate_pixels_mut() {
			let x = x as f32 - radius + 0.5;
			let y = y as f32 - radius + 0.5;
			let r = x.hypot(y) / radius;
			if (r - 0.94).abs() < 0.0025 {
				*pixel = rgba(218, 165, 83, 255);
			} else if (r - 0.97).abs() < 0.002 {
				*pixel = sage;
			} else if r > 0.97 {
				let tick = y.atan2(x) * 120. / std::f32::consts::TAU;
				let end = if tick.round() as i32 % 5 == 0 { 0.997 } else { 0.988 };
				if r < end && (tick - tick.round()).abs() < 0.05 {
					*pixel = sage;
				}
			}
		}
		let rim = image::imageops::resize(&rim, CELL, CELL, image::imageops::FilterType::Triangle);
		let (x, y) = atlas_origin(PUZZLES.len());
		image::imageops::replace(&mut atlas, &rim, i64::from(x), i64::from(y));
		// This atlas ships in the WASM bundle. Pay for compression at build time.
		use image::codecs::png::{CompressionType, FilterType, PngEncoder};
		use image::ImageEncoder;
		let mut bytes = Vec::new();
		PngEncoder::new_with_quality(&mut bytes, CompressionType::Best, FilterType::Adaptive)
			.write_image(atlas.as_raw(), width, height, image::ExtendedColorType::Rgba8)
			.unwrap();
		std::fs::write("assets/puzzle-atlas.png", bytes).unwrap();
	}

	#[test]
	fn grove_png_paints_the_tree_of_life_and_the_puzzle_name() {
		let spec = crate::puzzle::PuzzleSpec::grove();
		let bundled =
			crate::puzzle::PuzzleSpec::from_toml_str(include_str!("../assets/boards/grove.toml"))
				.unwrap();
		assert_eq!(&bundled, spec, "the packaged Grove must match the built-in puzzle");
		let mut game = spec.build_game().unwrap();
		let dir = std::env::temp_dir().join("apa-kan-grove-png");
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("grove.png");
		write_png_sized(&game, &path, "", 1280, 900).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let bg = visual::rgb8(spec.theme.background);
		let ivory = visual::rgb8(crate::tree_art::IVORY);
		assert_eq!(img.get_pixel(8, 8).0[0..3], bg);
		let layout = png_layout(&game, 1280, 900);
		// No opponent stack in a single-player puzzle.
		let upper = layout.world_to_image(layout.budget_stack_pos(Player::Two, 0, 8));
		assert_eq!(img.get_pixel(upper[0] as u32, upper[1] as u32).0[0..3], bg);
		// The open spaces around the branches should stay forest green.
		let void = layout.board_to_image([1.22, 0.77]);
		let vp = img.get_pixel(void[0] as u32, void[1] as u32);
		assert!(
			(0..3).map(|i| (i32::from(vp[i]) - i32::from(bg[i])).abs()).sum::<i32>() < 30,
			"circle interior should stay green, got {:?}",
			&vp.0[0..3]
		);
		let mut ivory_n = 0usize;
		for p in img.pixels() {
			if (0..3).map(|i| (i32::from(p[i]) - i32::from(ivory[i])).abs()).sum::<i32>() < 20 {
				ivory_n += 1;
			}
		}
		assert!(ivory_n > 2_000, "tree silhouette should cover the board, ivory={ivory_n}");
		assert_eq!(img.get_pixel(16, 12).0[3], 255);
		let plan = crate::puzzle::solve_crown(&game).expect("solvable");
		let mid = plan.len() / 2;
		for a in &plan[..mid] {
			game.apply(*a).unwrap();
		}
		write_png_sized(&game, dir.join("grove-mid.png"), "", 1280, 900).unwrap();
		for a in &plan[mid..] {
			game.apply(*a).unwrap();
		}
		assert!(crate::puzzle::is_crown_win(game.status()));
		write_png_sized(&game, dir.join("grove-complete.png"), "Crown complete!", 1280, 900)
			.unwrap();
	}

	#[test]
	fn png_shows_team_spawn_zones_and_the_graveyard_panel() {
		let mut game = Game::new(RuleSet::pattern_maker(), 300);
		let gy = crate::game::Tile::mono(900, Player::Two, TileColor::Orange, 1, 0);
		game.push_graveyard_for_test(Player::One, gy);
		let dir = std::env::temp_dir().join("apa-kan-spawn-png");
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("cd.png");
		write_png_sized(&game, &path, "spawn zones", 1280, 900).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let layout =
			ViewLayout::from_window_with_deck(1280.0, 900.0, game.rules().bag_size as usize);
		let at = |id: NodeId| layout.board_to_image(game.board().position(id));
		// Sample the inverted center and the face separately. No team
		// outline should extend to the old tile-sized radius.
		let mut sites = RgbaImage::new(1280, 900);
		draw_nodes(&mut sites, &game, &layout);
		for (team, ids) in [(Player::One, [17, 18, 19, 20]), (Player::Two, [5, 6, 7, 8])] {
			for id in ids {
				let [x, y] = at(id);
				let sample = |d: f32| *sites.get_pixel((x + d) as u32, y as u32);
				assert_eq!(sample(0.), rgb_of(visual::team_spawn_rgb(team.other())));
				// The annulus is only a few pixels across. Count full face
				// pixels to avoid sampling a blended edge at fractional centers.
				assert!(
					px_near(
						&sites,
						at(id),
						visual::team_spawn_rgb(team),
						layout.spawn_radius.ceil() as i32
					) > 10,
					"site {id}"
				);
				assert_eq!(sample(layout.tile_radius + 2.5)[3], 0);
				assert_eq!(
					layout.board_to_world(game.board().position(id))[1] < layout.origin_y,
					team == Player::One
				);
			}
		}
		for id in [2, 11, 14, 23] {
			assert_eq!(
				px_near(&img, at(id), visual::SPAWN_RGB, 3),
				0,
				"open spawn {id} not yellow"
			);
		}
		// Graveyard tile drawn in the left panel, left of the board.
		let q = layout.world_to_image(layout.graveyard_tile_pos(0, 1, 0, 1));
		assert!(q[0] < layout.board_to_image([-2.0, 0.0])[0]);
		let tr = layout.graveyard_tile_radius() as i32;
		assert!(px_near(&img, q, visual::P2_FILL_RGB, tr / 2) > 4, "graveyard tile fill");
		assert!(
			px_near(&img, q, visual::tile_rgb(TileColor::Orange), tr + 2) > 4,
			"graveyard tile ring"
		);
		// Control rules keep the yellow open spawns.
		let ctl = Game::new(RuleSet::legacy_control(), 300);
		let path2 = dir.join("ctl.png");
		write_png_sized(&ctl, &path2, "control", 1280, 900).unwrap();
		let img2 = image::open(&path2).unwrap().to_rgba8();
		let at2 = |id: NodeId| layout.board_to_image(ctl.board().position(id));
		for &id in ctl.board().spawns() {
			if ctl.tile_at(id).is_none() {
				assert!(px_near(&img2, at2(id), visual::SPAWN_RGB, 3) > 10, "control spawn {id}");
			}
		}
	}

	fn ring_colored_pixels(tile: crate::game::Tile) -> usize {
		let mut img = RgbaImage::from_pixel(120, 120, rgba(20, 20, 24, 255));
		draw_tile(&mut img, (60.0, 60.0), 40.0, tile);
		let want = visual::rgb8(visual::tile_rgb(TileColor::Orange));
		img.pixels()
			.filter(|p| {
				(0..3).map(|i| (i32::from(p[i]) - i32::from(want[i])).abs()).sum::<i32>() < 60
			})
			.count()
	}

	#[test]
	fn one_slot_braid_single_draws_a_ring() {
		let normal =
			Tile::with_typed_rings(1, Player::One, &[(TileColor::Orange, RingType::Normal)], 1, 1);
		let braid =
			Tile::with_typed_rings(2, Player::One, &[(TileColor::Orange, RingType::Braid)], 1, 1);
		assert_eq!(braid.n_rings, 1);
		assert_eq!(braid.braid_ring_count(), 1);
		let n = ring_colored_pixels(normal);
		let b = ring_colored_pixels(braid);
		assert!(n > 100, "normal single ring pixels: {n}");
		assert!(b > n / 4, "1-slot braid single must draw its strand: {b} vs normal {n}");
	}

	#[test]
	fn raised_cap_keeps_full_diameter_and_contrast() {
		for owner in [Player::One, Player::Two] {
			let tile = Tile::mono(1, owner, TileColor::Blue, 1, 1);
			let plain = menu_face(tile, None, false, visual::RimStyle::Split);
			assert_eq!(plain.dimensions(), (192, 192));
			for emblem in [Emblem::CrescentMoon, Emblem::TwoZagZs, Emblem::Blocker, Emblem::Rosette]
			{
				let face = menu_face_at(
					tile.with_emblem(emblem),
					None,
					false,
					visual::RimStyle::Split,
					visual::RingPalette::default(),
					40.,
				);
				assert_eq!(face.dimensions(), (192, 216));
				assert_eq!(face.get_pixel(96, 1)[3], 255);
				assert_eq!(face.get_pixel(0, 0)[3], 0);
				let paper = plain.get_pixel(96, 60);
				assert_eq!(face.get_pixel(96, 6), paper);
				let contrast = (15..54)
					.flat_map(|y| (67..125).map(move |x| (x, y)))
					.filter(|&(x, y)| face.get_pixel(x, y)[1].abs_diff(paper[1]) > 160)
					.count();
				assert!(contrast > 300, "{owner:?} {emblem:?} lost its ink");
				// Ring sampling can vary with the notch. The capture mark and
				// the backing at the foot must stay put.
				for y in [96, 189, 191] {
					assert_eq!(face.get_pixel(96, y + 24), plain.get_pixel(96, y));
				}
			}
		}
	}

	#[test]
	#[ignore = "writes a contact sheet for art review"]
	fn emblem_review() {
		use visual::RimStyle::*;
		use RingType::*;
		use TileColor::*;
		let atlas = image::open("assets/character-atlas.png").unwrap().to_rgba8();
		let mut sheet = RgbaImage::from_pixel(904, 628, Rgba([250, 248, 239, 255]));
		for (i, (name, style, rings, emblem)) in [
			("captain", Nested, vec![(Blue, Normal), (Orange, Normal)], Emblem::CrescentMoon),
			("hartish", Split, vec![(Blue, Braid), (Orange, Zag)], Emblem::TwoZagZs),
			(
				"squib",
				Nested,
				vec![(Teal, Braid), (Maroon, Braid), (Green, Normal)],
				Emblem::Blocker,
			),
			("tissen", Nested, vec![(Green, Normal), (Blue, Normal)], Emblem::Rosette),
		]
		.into_iter()
		.enumerate()
		{
			for (j, owner) in [Player::One, Player::Two].into_iter().enumerate() {
				let mut tile = Tile::with_typed_rings(1, owner, &rings, rings.len() as u8, 2)
					.with_emblem(emblem);
				tile.character = CharacterId::parse(name).unwrap();
				if i % 2 == 1 {
					tile = tile.with_capture(CaptureMark::Triangle);
				}
				let x = 32 + 216 * i as i64;
				let face = menu_face(tile, Some(&atlas), true, style);
				image::imageops::overlay(&mut sheet, &face, x, 24 + 240 * j as i64);
				for (k, characters) in [true, false].into_iter().enumerate() {
					let face = menu_face_at(
						tile,
						Some(&atlas),
						characters,
						style,
						visual::RingPalette::default(),
						40.,
					);
					let small = image::imageops::resize(
						&face,
						40,
						45,
						image::imageops::FilterType::Lanczos3,
					);
					image::imageops::overlay(
						&mut sheet,
						&small,
						x + 42 + 68 * j as i64,
						503 + 58 * k as i64,
					);
				}
			}
		}
		sheet.save("screenshots/emblem-review.png").unwrap();
	}

	fn emblem_closeup_tiles(game: &mut Game) -> Vec<(crate::game::Tile, &'static str)> {
		let rings_moon = [
			(TileColor::Green, RingType::Normal),
			(TileColor::Blue, RingType::Normal),
			(TileColor::Orange, RingType::Zag),
		];
		let rings_zs = [
			(TileColor::Orange, RingType::Zag),
			(TileColor::Blue, RingType::Zag),
			(TileColor::Green, RingType::Normal),
		];
		let rings_block = [
			(TileColor::Blue, RingType::Normal),
			(TileColor::Green, RingType::Normal),
			(TileColor::Orange, RingType::Normal),
		];
		let rings_rose = [
			(TileColor::Green, RingType::Braid),
			(TileColor::Blue, RingType::Braid),
			(TileColor::Orange, RingType::Normal),
		];
		vec![
			(
				game.alloc_typed_rings(Player::One, &rings_moon, 1, 3)
					.with_capture(CaptureMark::Dot)
					.with_emblem(Emblem::CrescentMoon),
				"emblem_crescent_dot.png",
			),
			(
				game.alloc_typed_rings(Player::One, &rings_moon, 1, 3)
					.with_capture(CaptureMark::Triangle)
					.with_emblem(Emblem::CrescentMoon),
				"emblem_crescent_triangle.png",
			),
			(
				game.alloc_typed_rings(Player::One, &rings_zs, 1, 3)
					.with_capture(CaptureMark::Dot)
					.with_emblem(Emblem::TwoZagZs),
				"emblem_zs_dot.png",
			),
			(
				game.alloc_typed_rings(Player::One, &rings_zs, 1, 3)
					.with_capture(CaptureMark::Triangle)
					.with_emblem(Emblem::TwoZagZs),
				"emblem_zs_triangle.png",
			),
			(
				game.alloc_typed_rings(Player::One, &rings_block, 1, 3)
					.with_capture(CaptureMark::Dot)
					.with_emblem(Emblem::Blocker),
				"emblem_blocker_dot.png",
			),
			(
				game.alloc_typed_rings(Player::One, &rings_block, 1, 3)
					.with_capture(CaptureMark::Triangle)
					.with_emblem(Emblem::Blocker),
				"emblem_blocker_triangle.png",
			),
			(
				game.alloc_typed_rings(Player::One, &rings_rose, 1, 3)
					.with_capture(CaptureMark::Dot)
					.with_emblem(Emblem::Rosette),
				"emblem_rosette_dot.png",
			),
			(
				game.alloc_typed_rings(Player::One, &rings_rose, 1, 3)
					.with_capture(CaptureMark::Triangle)
					.with_emblem(Emblem::Rosette),
				"emblem_rosette_triangle.png",
			),
		]
	}

	#[test]
	fn write_emblem_closeups() {
		let mut game = Game::empty(RuleSet::default());
		let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots");
		std::fs::create_dir_all(&dir).unwrap();
		let art_dir = std::path::Path::new("/opt/cursor/artifacts");
		let _ = std::fs::create_dir_all(art_dir);
		for (tile, name) in emblem_closeup_tiles(&mut game) {
			write_tile_closeup(tile, dir.join(name), 880, 330.0);
			if art_dir.is_dir() {
				let _ = std::fs::copy(dir.join(name), art_dir.join(name));
			}
		}
	}

	#[test]
	fn write_extremum_otb_renders() {
		use crate::visual::{demo_extremum_tie_and_extreme, demo_typed_pair_with};

		let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots");
		std::fs::create_dir_all(&dir).unwrap();
		let art_dir = std::path::Path::new("/opt/cursor/artifacts");
		let _ = std::fs::create_dir_all(art_dir);
		let rules = RuleSet::pattern_maker();
		let save = |game: &Game, name: &str, caption: &str| {
			let path = dir.join(name);
			write_png_sized(game, &path, caption, 1280, 800).unwrap();
			if art_dir.is_dir() {
				let _ = std::fs::copy(&path, art_dir.join(name));
			}
		};
		save(
			&demo_typed_pair_with(
				rules,
				&[(TileColor::Orange, RingType::Bead), (TileColor::Green, RingType::Bead)],
				1,
				&[(TileColor::Orange, RingType::Normal)],
				1,
			),
			"extremum_positive_tie.png",
			"extremum: mixed beads vs orange is a positive tie (quiet contact)",
		);
		save(
			&demo_typed_pair_with(
				rules,
				&[
					(TileColor::Orange, RingType::Bead),
					(TileColor::Orange, RingType::Bead),
					(TileColor::Orange, RingType::Bead),
				],
				1,
				&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
				1,
			),
			"extremum_winning_extreme.png",
			"extremum: unmatched beads 3 beat failed-braid 1 → mismatch 3",
		);
		save(
			&demo_extremum_tie_and_extreme(),
			"extremum_tie_and_extreme.png",
			"extremum OTB: left pair is a positive tie; right pair is mismatch 3",
		);
	}

	#[test]
	fn write_character_tile_previews() {
		use crate::characters::CharacterLibrary;
		use std::path::PathBuf;

		let lib = CharacterLibrary::load().unwrap();
		assert_eq!(lib.len(), 26);
		let mut game = Game::empty(RuleSet::default());
		let specs = character_preview_specs(&mut game);
		assert_eq!(specs.len(), 25);

		let shot_dir =
			std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots/characters");
		std::fs::create_dir_all(&shot_dir).unwrap();
		let art_dir = PathBuf::from("/opt/cursor/artifacts");
		let _ = std::fs::create_dir_all(&art_dir);

		let mut arts: Vec<RgbaImage> = Vec::with_capacity(specs.len());
		for spec in &specs {
			let ch = lib.get(spec.id).unwrap_or_else(|| panic!("missing character {}", spec.id));
			arts.push(load_preview_art(
				&lib.asset_path(ch).unwrap_or_else(|| panic!("character {} has no PNG", spec.id)),
			));
		}

		for (i, spec) in specs.iter().enumerate() {
			let name = format!("character_{:02}_{}.png", i + 1, spec.id.replace('-', "_"));
			write_tile_closeup_with_character(
				spec.tile,
				&arts[i],
				shot_dir.join(&name),
				880,
				330.0,
			);
			if art_dir.is_dir() {
				let _ = std::fs::copy(shot_dir.join(&name), art_dir.join(&name));
			}
		}

		let sheet = write_character_contact_sheet(&specs, &arts);
		sheet.save(shot_dir.join("character_contact_sheet.png")).unwrap();
		if art_dir.is_dir() {
			sheet.save(art_dir.join("character_contact_sheet.png")).unwrap();
		}

		let source = write_source_character_sheet(&specs, &arts);
		if art_dir.is_dir() {
			source.save(art_dir.join("character_library_contact_sheet.png")).unwrap();
		}

		let (neighbors, overlays) = character_neighbor_board(&specs, &arts);
		write_character_board_crop(
			&neighbors,
			&overlays,
			shot_dir.join("character_board_neighbors.png"),
			"preview: two neighboring tiles with character medallions",
			36.0,
		);
		if art_dir.is_dir() {
			let _ = std::fs::copy(
				shot_dir.join("character_board_neighbors.png"),
				art_dir.join("character_board_neighbors.png"),
			);
		}

		let (cluster, cluster_overlays) = character_cluster_board(&specs, &arts);
		write_png_view_preview(
			&cluster,
			shot_dir.join("character_board_cluster.png"),
			"preview: character medallions in tile centers (not generation)",
			1280,
			800,
			None,
			None,
			&cluster_overlays,
		)
		.unwrap();
		if art_dir.is_dir() {
			let _ = std::fs::copy(
				shot_dir.join("character_board_cluster.png"),
				art_dir.join("character_board_cluster.png"),
			);
		}

		assert!(shot_dir.join("character_contact_sheet.png").is_file());
		assert!(shot_dir.join("character_board_neighbors.png").is_file());
	}

	#[test]
	fn write_generated_character_batch() {
		use crate::core_pass::{CorePass, TileId};
		use crate::game::{sample_tile_from_pass, Player};
		use std::path::PathBuf;

		let cfg = CorePass::base();
		let pass = crate::character_pass::CharacterPass::v1().unwrap();
		let mut tiles = Vec::new();
		let mut labels = Vec::new();
		for i in 0..24u32 {
			let id = 1000 + i * 17;
			let core = cfg.run(TileId(id));
			let ch = pass.assign(&core, id);
			let tile = sample_tile_from_pass(Player::One, id, &cfg);
			assert_eq!(tile.character, ch);
			labels.push(ch.as_str().to_string());
			tiles.push(tile);
		}
		// Always include an explicit faceless tile so the sheet shows the
		// empty-center outcome next to painted faces.
		let faceless_core = crate::core_pass::CoreTile {
			ring_type: vec![crate::game::RingType::Zag],
			rings: vec![crate::game::TileColor::Maroon],
			dots: 3,
			capture: crate::game::CaptureMark::Dot,
			emblem: crate::game::Emblem::None,
		};
		let faceless_id = 0u32;
		assert_eq!(pass.assign(&faceless_core, faceless_id).as_str(), "faceless");
		tiles.push(faceless_core.into_tile(
			faceless_id,
			Player::One,
			crate::characters::CharacterId::faceless(),
		));
		labels.push("faceless".into());

		let shot_dir =
			std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots/generation");
		std::fs::create_dir_all(&shot_dir).unwrap();
		let art_dir = PathBuf::from("/opt/cursor/artifacts");
		let _ = std::fs::create_dir_all(&art_dir);

		let sheet = write_generated_contact_sheet(&tiles, &labels);
		sheet.save(shot_dir.join("generated_character_contact_sheet.png")).unwrap();
		if art_dir.is_dir() {
			sheet.save(art_dir.join("generated_character_contact_sheet.png")).unwrap();
			sheet.save(art_dir.join("generated_tile_contact_sheet.png")).unwrap();
		}

		let mut game = Game::empty(RuleSet::default());
		let board = game.board().clone();
		let center = board.center();
		let mut placed = 0usize;
		game.place_tile(center, tiles[0]);
		placed += 1;
		for id in 0..board.node_count() as NodeId {
			if placed >= tiles.len() {
				break;
			}
			if id == center || board.is_spawn(id) || game.tile_at(id).is_some() {
				continue;
			}
			game.place_tile(id, tiles[placed]);
			placed += 1;
		}
		write_png_view(
			&game,
			shot_dir.join("generated_character_board.png"),
			"generated tiles with assigned characters (core + character pass)",
			1280,
			800,
			None,
		)
		.unwrap();
		if art_dir.is_dir() {
			let _ = std::fs::copy(
				shot_dir.join("generated_character_board.png"),
				art_dir.join("generated_character_board.png"),
			);
			let _ = std::fs::copy(
				shot_dir.join("generated_character_board.png"),
				art_dir.join("generated_tile_board.png"),
			);
		}
		assert!(shot_dir.join("generated_character_contact_sheet.png").is_file());
		assert!(shot_dir.join("generated_character_board.png").is_file());
	}

	#[test]
	fn opening_deck_paints_every_unplaced_tile() {
		use crate::game::Player;
		use crate::visual::{self, ViewLayout};
		let game = Game::new(RuleSet::default(), 1);
		let slots = game.deck_slots(Player::One);
		assert_eq!(slots.len(), 11);
		assert_eq!(slots.iter().filter(|s| s.is_live()).count(), 11);
		assert_eq!(slots.iter().filter(|s| s.shows_blank_face()).count(), 0);
		let w = 1280u32;
		let h = 800u32;
		let path = std::env::temp_dir().join("apa-kan-opening-deck.png");
		write_png_sized(&game, &path, "opening deck", w, h).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let layout = ViewLayout::from_window_with_deck(w as f32, h as f32, 11);
		let p = layout.world_to_image(layout.bench_pos(Player::One, 10, 11));
		let fill = visual::rgb8(visual::owner_fill_rgb(Player::One));
		let tile = slots[10].tile().expect("last opening slot is a live tile");
		let draw = visual::TileRingDraw::for_radius(layout.bench_tile_radius);
		let mark = draw.capture_mark_pos(
			p,
			layout.bench_tile_radius,
			0,
			visual::capture_mark_count(tile),
			visual::CAPTURE_DOWN_IMAGE,
		);
		let px = img.get_pixel(mark[0] as u32, mark[1] as u32);
		assert!(
			!channel_near(px[0], fill[0], 18)
				|| !channel_near(px[1], fill[1], 18)
				|| !channel_near(px[2], fill[2], 18),
			"last deck slot should show a capture mark in the ring notch, not a blank face, got {px:?}"
		);
	}

	#[test]
	fn writes_a_png() {
		let game = Game::new(RuleSet::default(), 1);
		let path = std::env::temp_dir().join("apa-kan-render-test.png");
		write_png(&game, &path, "test").unwrap();
		assert!(path.is_file());
		let bytes = std::fs::read(&path).unwrap();
		assert!(bytes.len() > 100);
		assert_eq!(&bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
	}

	#[test]
	fn writes_midgame_at_window_sizes() {
		let game = crate::visual::demo_midgame();
		for (w, h) in [(1024_u32, 728_u32), (1280, 800), (1920, 1080)] {
			let path = std::env::temp_dir().join(format!("apa-kan-render-{w}x{h}.png"));
			write_png_sized(&game, &path, "mid-game visual fixture", w, h).unwrap();
			let bytes = std::fs::read(&path).unwrap();
			assert!(bytes.len() > 100);
			assert_eq!(&bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
		}
	}

	#[test]
	fn budget_stack_is_left_and_empty_slots_are_opaque_blank() {
		use crate::game::Player;
		use crate::visual::{self, ViewLayout};
		let game = visual::demo_midgame_with(RuleSet::legacy_control());
		let w = 1280u32;
		let h = 800u32;
		let path = std::env::temp_dir().join("apa-kan-budget-stack-left.png");
		write_png_sized(&game, &path, "budget stack left", w, h).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let layout =
			ViewLayout::from_window_with_deck(w as f32, h as f32, game.rules().bag_size as usize);
		for player in [Player::One, Player::Two] {
			let tokens = game.budget_tokens(player);
			let usable = game.budget(player);
			let n = tokens.len();
			let deck_n = game.deck_slots(player).len();
			assert_eq!(deck_n, game.bench(player).len());
			assert!(deck_n < game.rules().bag_size as usize);
			let bench0 = layout.world_to_image(layout.bench_pos(player, 0, deck_n));
			let stack0 = layout.world_to_image(layout.budget_stack_pos(player, 0, n));
			assert!(
				stack0[0] < bench0[0],
				"{player:?}: stack x {} should be left of bench {}",
				stack0[0],
				bench0[0]
			);
			assert!(stack0[0] < w as f32 * 0.45, "{player:?}: stack not on the left side");
			let i = n - 1;
			assert!(visual::budget_slot_is_blank_face(&tokens[i], i, usable));
			let p = layout.world_to_image(layout.budget_stack_pos(player, i, n));
			let px = img.get_pixel(p[0] as u32, p[1] as u32);
			let fill = visual::rgb8(visual::owner_fill_rgb(player));
			assert!(
				channel_near(px[0], fill[0], 18)
					&& channel_near(px[1], fill[1], 18)
					&& channel_near(px[2], fill[2], 18),
				"{player:?}: empty-slot center should be opaque owner fill {fill:?}, got {px:?}"
			);
			let r = layout.bench_tile_radius * 0.35;
			let ring_px = img.get_pixel((p[0] + r) as u32, p[1] as u32);
			assert!(
				channel_near(ring_px[0], fill[0], 40)
					&& channel_near(ring_px[1], fill[1], 40)
					&& channel_near(ring_px[2], fill[2], 40),
				"{player:?}: empty slot must not show rings/dots, got {ring_px:?} vs fill {fill:?}"
			);
		}
	}

	#[test]
	fn budget_stack_front_disc_occludes_rear_rims() {
		use crate::game::Player;
		use crate::visual::{self, ViewLayout};
		let game = Game::new(RuleSet::legacy_control(), 1);
		let w = 1280u32;
		let h = 800u32;
		let path = std::env::temp_dir().join("apa-kan-budget-stack-occlude.png");
		write_png_sized(&game, &path, "opening token stacks", w, h).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let layout =
			ViewLayout::from_window_with_deck(w as f32, h as f32, game.rules().bag_size as usize);
		let rim = visual::rgb8(visual::BLANK_TOKEN_RIM_RGB);
		for player in [Player::One, Player::Two] {
			let n = game.budget_tokens(player).len();
			assert!(n >= 2, "{player:?}: need a stack to test occlusion");
			let fill = visual::rgb8(visual::owner_fill_rgb(player));
			let back = layout.world_to_image(layout.budget_stack_pos(player, n - 2, n));
			let front = layout.world_to_image(layout.budget_stack_pos(player, n - 1, n));
			let dx = front[0] - back[0];
			let dy = front[1] - back[1];
			let dist = (dx * dx + dy * dy).sqrt();
			assert!(dist > 1.0, "{player:?}: stacked discs should be offset");
			let r = layout.bench_tile_radius;
			let t = r / dist;
			let on_back_rim = [back[0] + dx * t, back[1] + dy * t];
			let px = img.get_pixel(on_back_rim[0] as u32, on_back_rim[1] as u32);
			assert!(
				channel_near(px[0], fill[0], 24)
					&& channel_near(px[1], fill[1], 24)
					&& channel_near(px[2], fill[2], 24),
				"{player:?}: front disc must hide the rear rim at {on_back_rim:?}; want fill {fill:?}, not rim {rim:?}, got {px:?}"
			);
			let front_c = img.get_pixel(front[0] as u32, front[1] as u32);
			assert!(
				channel_near(front_c[0], fill[0], 18)
					&& channel_near(front_c[1], fill[1], 18)
					&& channel_near(front_c[2], fill[2], 18),
				"{player:?}: front face should be opaque owner fill {fill:?}, got {front_c:?}"
			);
		}
	}

	#[test]
	fn usable_captured_budget_token_is_a_solid_disc() {
		use crate::game::{BudgetToken, Player, TileColor};
		use crate::visual::{self, ViewLayout};
		let mut game = Game::empty(RuleSet::default());
		let bench_tile = game.alloc_tile(Player::One, TileColor::Blue, 1, 1);
		game.set_bench(Player::One, vec![bench_tile]);
		let cap = game.alloc_tile(Player::Two, TileColor::Orange, 2, 1);
		game.set_budget_tokens(Player::One, vec![BudgetToken::Captured(cap), BudgetToken::Blank]);
		assert_eq!(game.budget(Player::One), 1);
		assert!(!visual::budget_slot_is_blank_face(&game.budget_tokens(Player::One)[0], 0, 1));
		let w = 1280u32;
		let h = 800u32;
		let path = std::env::temp_dir().join("apa-kan-budget-captured.png");
		write_png_sized(&game, &path, "usable captured token", w, h).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let layout =
			ViewLayout::from_window_with_deck(w as f32, h as f32, game.rules().bag_size as usize);
		let p = layout.world_to_image(layout.budget_stack_pos(Player::One, 0, 2));
		let px = img.get_pixel(p[0] as u32, p[1] as u32);
		let fill = visual::rgb8(visual::owner_fill_rgb(Player::One));
		assert!(
			channel_near(px[0], fill[0], 18)
				&& channel_near(px[1], fill[1], 18)
				&& channel_near(px[2], fill[2], 18),
			"usable captured token center should be a solid owner fill {fill:?}, got {px:?}"
		);
		let r = layout.bench_tile_radius * 0.35;
		let ring_px = img.get_pixel((p[0] + r) as u32, p[1] as u32);
		assert!(
			channel_near(ring_px[0], fill[0], 40)
				&& channel_near(ring_px[1], fill[1], 40)
				&& channel_near(ring_px[2], fill[2], 40),
			"captured token must not show tile rings, got {ring_px:?} vs fill {fill:?}"
		);
	}

	fn channel_near(got: u8, want: u8, tol: u8) -> bool {
		got.abs_diff(want) <= tol
	}

	#[test]
	fn capture_marks_leave_the_tile_center_empty() {
		use crate::game::Player;
		use crate::visual::{self, ViewLayout};
		let game = crate::visual::demo_zag_tile();
		let w = 1280u32;
		let h = 800u32;
		let path = std::env::temp_dir().join("apa-kan-edge-marks.png");
		write_png_sized(&game, &path, "edge marks", w, h).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let layout =
			ViewLayout::from_window_with_deck(w as f32, h as f32, game.rules().bag_size as usize);
		let (id, tile) = game.tiles().next().expect("zag tile");
		let p = layout.board_to_image(game.board().position(id));
		let px = img.get_pixel(p[0] as u32, p[1] as u32);
		let fill = visual::rgb8(visual::owner_fill_rgb(Player::One));
		assert!(
			channel_near(px[0], fill[0], 28)
				&& channel_near(px[1], fill[1], 28)
				&& channel_near(px[2], fill[2], 28),
			"tile center must stay empty for artwork, fill {fill:?} got {px:?}"
		);
		let draw = visual::TileRingDraw::for_radius(layout.tile_radius);
		let mark = draw.capture_mark_pos(
			p,
			layout.tile_radius,
			0,
			visual::capture_mark_count(tile),
			visual::CAPTURE_DOWN_IMAGE,
		);
		assert!(
			mark[1] > p[1] + layout.tile_radius * 0.4,
			"PNG mark sits toward the bottom of the tile"
		);
		assert!(
			mark[1] < p[1] + layout.tile_radius,
			"PNG mark must stay inside the tile, not hang below it"
		);
	}

	#[test]
	fn bead_pinches_stay_inked_at_board_scale() {
		use crate::game::TileColor;
		use crate::visual::{self, ViewLayout};
		let layout = ViewLayout::from_window(1280.0, 800.0);
		let peak = f64::from(visual::arc_bead_radius(layout.arc_width));
		let pinch = f64::from(visual::bead_pinch(visual::arc_bead_radius(layout.arc_width)));
		let period = visual::ARC_BEAD_SPACING_UNITS * f64::from(layout.scale);
		let y = 24.5;
		let pts: Vec<[f64; 2]> = (0..=220).map(|i| [f64::from(i), y]).collect();
		let bg = visual::rgb8(visual::BG_RGB);
		let mut img = image::RgbaImage::from_pixel(240, 48, rgba(bg[0], bg[1], bg[2], 255));
		fill_tris(
			&mut img,
			&visual::bead_chain_triangles(&pts, period, peak, pinch),
			rgb_of(visual::tile_rgb(TileColor::Orange)),
		);
		for k in 1..=8 {
			let x = (period * f64::from(k)).round() as u32;
			let px = img.get_pixel(x, 24);
			assert!(
				px[0] > 80,
				"pinch {k} at x={x} must stay connected at board scale, pixel={px:?} peak={peak:.2} pinch={pinch:.2}"
			);
		}
	}

	#[test]
	fn last_capture_glows_on_the_landing_without_a_freeze_column() {
		use crate::game::CaptureDest;
		use crate::visual::{self, ViewLayout};
		let (game, flash) = visual::demo_midgame_capture_flash(CaptureDest::Tokens);
		assert!(!flash.is_empty());
		let w = 1280u32;
		let h = 800u32;
		let path = std::env::temp_dir().join("apa-kan-capture-flash.png");
		write_png_view_flash(&game, &path, "flash", w, h, None, Some(&flash)).unwrap();
		let img = image::open(&path).unwrap().to_rgba8();
		let layout =
			ViewLayout::from_window_with_deck(w as f32, h as f32, game.rules().bag_size as usize);
		// The right-gutter freeze-frame column is gone (t302u): the gutter
		// stays background; the landing glow below still marks the capture.
		let gx = (w as f32 - visual::SIDE_MARGIN_PX - 14.0) as u32;
		let px = img.get_pixel(gx, h / 2);
		let bg = visual::rgb8(visual::BG_RGB);
		assert!(
			channel_near(px[0], bg[0], 12)
				&& channel_near(px[1], bg[1], 12)
				&& channel_near(px[2], bg[2], 12),
			"no freeze-frame column in the right gutter, got {px:?}"
		);
		let glow = visual::rgb8(visual::CAPTURE_GLOW_RGB);
		let tokens = game.budget_tokens(crate::game::Player::One);
		let n = tokens.len();
		let mut found_glow = false;
		for i in 0..n {
			if let crate::game::BudgetToken::Captured(tile) = tokens[i] {
				if flash.contains_id(tile.id) {
					let q = layout.world_to_image(layout.budget_stack_pos(
						crate::game::Player::One,
						i,
						n,
					));
					let r = layout.bench_tile_radius;
					for extra in [3.0, 4.0, 5.0, 6.0, 7.0] {
						let gx = (q[0] + r + extra).clamp(0.0, w as f32 - 1.0) as u32;
						let gy = q[1].clamp(0.0, h as f32 - 1.0) as u32;
						let gpx = img.get_pixel(gx, gy);
						if channel_near(gpx[0], glow[0], 48)
							&& channel_near(gpx[1], glow[1], 60)
							&& channel_near(gpx[2], glow[2], 60)
						{
							found_glow = true;
						}
					}
				}
			}
		}
		assert!(found_glow, "triangle-capture landing should glow on the token stack");
	}

	#[test]
	fn dump_hitch_and_zag_artifacts() {
		let dir = std::path::Path::new("/opt/cursor/artifacts");
		if !dir.is_dir() {
			return;
		}
		use crate::game::{
			CaptureDest, CaptureMark, Player, RingType, RuleSet, TileColor, ZagMismatchCount,
		};
		use crate::visual::{
			demo_center_inner_pair, demo_hop_turn, demo_left_cluster, demo_midgame,
			demo_midgame_capture_flash, demo_pair, demo_pair_with, demo_typed_pair,
			demo_typed_tile, demo_zag_color_exclusion_board, demo_zag_tile,
		};
		let board = demo_midgame();
		write_png_sized(
			&board,
			dir.join("zag_board_1280x800.png"),
			"diamonds + realised-state edges",
			1280,
			800,
		)
		.unwrap();
		write_png_sized(
			&board,
			dir.join("capture_budget_stack_1280x800.png"),
			"left stacks, unplaced-only decks, solid token discs",
			1280,
			800,
		)
		.unwrap();
		write_png_sized(
			&board,
			dir.join("capture_budget_stack_390x844.png"),
			"left stacks and 11-tile decks on a mobile portrait window",
			390,
			844,
		)
		.unwrap();
		write_png_sized(
			&Game::new(RuleSet::default(), 1),
			dir.join("opening_deck_1280x800.png"),
			"opening: 11 live deck tiles, spawn-token stacks on the left",
			1280,
			800,
		)
		.unwrap();
		write_png_sized(
			&Game::new(RuleSet::default(), 1),
			dir.join("bigger_tiles_opening.png"),
			"1.1x tiles, solid token discs, full 11-tile opening deck",
			1280,
			800,
		)
		.unwrap();
		{
			let mut after = Game::new(RuleSet::default(), 1);
			let add = after.legal_adds().into_iter().next().expect("opening ADD");
			after.apply(add).unwrap();
			write_png_sized(
				&after,
				dir.join("deck_after_add_placed_removed.png"),
				"placed tile leaves the deck row",
				1280,
				800,
			)
			.unwrap();
		}
		write_png_sized(
			&board,
			dir.join("thicker_rim_braid_zag.png"),
			"1.3x thicker tile-rim braids and zags; solid token discs",
			1280,
			800,
		)
		.unwrap();
		write_png_sized(
			&board,
			dir.join("solid_token_discs.png"),
			"token stacks as solid filled discs",
			1280,
			800,
		)
		.unwrap();
		write_png_sized(
			&board,
			dir.join("diamond_board_1280x800.png"),
			"conflict diamonds, full board",
			1280,
			800,
		)
		.unwrap();
		write_cropped(
			&demo_pair(
				&[(TileColor::Blue, false), (TileColor::Green, false)],
				2,
				&[(TileColor::Orange, false), (TileColor::Teal, false)],
				2,
			),
			dir.join("diamond_blue_green_vs_orange_teal.png"),
			"A blue+green vs B orange+teal diamond",
			36.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Blue, false)], 2, &[(TileColor::Orange, false)], 2),
			dir.join("diamond_blue_vs_orange.png"),
			"blue vs orange diamond",
			36.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				1,
				&[(TileColor::Orange, RingType::Normal), (TileColor::Green, RingType::Normal)],
				1,
			),
			dir.join("braid_orange_green_satisfied.png"),
			"orange+green braid vs both colors: old conflict weave",
			40.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Orange, RingType::Braid)],
				1,
				&[(TileColor::Orange, RingType::Normal), (TileColor::Orange, RingType::Normal)],
				1,
			),
			dir.join("braid_orange_orange_satisfied.png"),
			"orange+orange braid: two orange threads",
			40.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Braid),
				],
				1,
				&[
					(TileColor::Orange, RingType::Normal),
					(TileColor::Green, RingType::Normal),
					(TileColor::Blue, RingType::Normal),
				],
				1,
			),
			dir.join("braid_three_threads_satisfied.png"),
			"3-braid: three woven threads",
			40.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				1,
				&[(TileColor::Blue, RingType::Normal)],
				1,
			),
			dir.join("braid_failed_hitch.png"),
			"failed braid lane plus leftover-normal hitch on its own lane",
			40.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Normal),
				],
				1,
				&[(TileColor::Teal, RingType::Normal)],
				1,
			),
			dir.join("braid_failed_hitch_with_leftover.png"),
			"failed braid lane beside leftover blue vs teal hitch",
			40.0,
		);
		write_cropped(
			&demo_typed_tile(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				1,
			),
			dir.join("braid_one_ended.png"),
			"unconnected edge still shows the would-be braid weave",
			28.0,
		);
		write_cropped(
			&demo_pair(
				&[(TileColor::Blue, false), (TileColor::Orange, true)],
				2,
				&[(TileColor::Green, false)],
				2,
			),
			dir.join("diamond_next_to_zags.png"),
			"diamond next to a non-hitting orange zag",
			48.0,
		);
		write_cropped(
			&demo_pair(
				&[(TileColor::Orange, false), (TileColor::Green, true)],
				2,
				&[(TileColor::Orange, false), (TileColor::Green, false)],
				2,
			),
			dir.join("zag_only_vs_orange_holder.png"),
			"green zag vs orange holder: zag only",
			48.0,
		);
		write_cropped(
			&demo_pair(
				&[(TileColor::Blue, true)],
				3,
				&[(TileColor::Orange, false), (TileColor::Green, false)],
				2,
			),
			dir.join("grey_no_effect_edge.png"),
			"blue zag vs orange+green: grey, no effect",
			48.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Blue, true)], 3, &[(TileColor::Blue, true)], 3),
			dir.join("extra_weight_strokes_one_ring_zag.png"),
			"one-ring zags: one stroke each (weight = ring count)",
			36.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Orange, false)], 3, &[(TileColor::Green, false)], 1),
			dir.join("extra_weight_strokes_one_ring_normal.png"),
			"one-ring orange vs green: one stroke each (weight = ring count)",
			36.0,
		);
		write_cropped(
			&demo_zag_tile(),
			dir.join("one_ended_potential_zags.png"),
			"one-ended potential zags",
			28.0,
		);
		write_png_sized(
			&demo_left_cluster(),
			dir.join("left_cluster_realized.png"),
			"left cluster, realized-state edges",
			1280,
			800,
		)
		.unwrap();
		let (hop, from) = demo_hop_turn();
		write_png_view(
			&hop,
			dir.join("hop_multidir_highlights.png"),
			"d=1 hop turns at center",
			1280,
			800,
			Some(from),
		)
		.unwrap();
		write_cropped(
			&demo_pair(
				&[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)],
				3,
				&[(TileColor::Orange, true), (TileColor::Orange, true), (TileColor::Orange, true)],
				3,
			),
			dir.join("zag_thickness_arc.png"),
			"thicker zag strokes",
			48.0,
		);
		write_cropped(
			&demo_zag_tile(),
			dir.join("zag_thickness_tile.png"),
			"thicker tile zags",
			28.0,
		);
		write_png_sized(
			&board,
			dir.join("zag_edge_board_1280x800.png"),
			"undirected zag mismatches on the center line",
			1280,
			800,
		)
		.unwrap();
		write_cropped(
			&demo_pair(&[(TileColor::Orange, true)], 1, &[(TileColor::Orange, true)], 1),
			dir.join("orange_zag_vs_orange_zag_sum.png"),
			"SUM: orange zag vs orange zag = 2 center squiggles",
			48.0,
		);
		let mut max = RuleSet::default();
		max.zag_mismatch = ZagMismatchCount::Max;
		let three_blue =
			[(TileColor::Blue, true), (TileColor::Blue, true), (TileColor::Blue, true)];
		write_cropped(
			&demo_pair(&three_blue, 3, &three_blue, 3),
			dir.join("three_blue_zags_vs_three_blue_zags_sum.png"),
			"SUM: 3 blue zags vs 3 blue zags = 6 center squiggles",
			48.0,
		);
		write_cropped(
			&demo_pair_with(max, &three_blue, 3, &three_blue, 3),
			dir.join("three_blue_zags_vs_three_blue_zags_max.png"),
			"MAX: 3 blue zags vs 3 blue zags = 3 center squiggles",
			48.0,
		);
		let two_orange = [(TileColor::Orange, true), (TileColor::Orange, true)];
		let one_orange = [(TileColor::Orange, true)];
		write_cropped(
			&demo_pair(&two_orange, 2, &one_orange, 1),
			dir.join("two_orange_zags_vs_one_orange_zag_sum.png"),
			"SUM: 2 orange zags vs 1 orange zag = 3 center squiggles",
			48.0,
		);
		write_cropped(
			&demo_pair_with(max, &two_orange, 2, &one_orange, 1),
			dir.join("two_orange_zags_vs_one_orange_zag_max.png"),
			"MAX: 2 orange zags vs 1 orange zag = 2 center squiggles",
			48.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Orange, true)], 1, &[(TileColor::Orange, false)], 1),
			dir.join("one_sided_zag_hit_center.png"),
			"one-sided orange zag hit on the center line",
			48.0,
		);
		write_cropped(
			&demo_pair(
				&[(TileColor::Blue, false), (TileColor::Orange, true)],
				2,
				&[(TileColor::Green, false), (TileColor::Orange, false)],
				2,
			),
			dir.join("zag_and_normal_mismatch_same_edge.png"),
			"zag hit plus hitch: orange zag is not a match for the orange normal",
			48.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Orange, false)], 1, &[(TileColor::Orange, false)], 1),
			dir.join("lane_normal_match.png"),
			"normal match lane: highway in the matched color",
			36.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Blue, false)], 1, &[(TileColor::Orange, false)], 1),
			dir.join("lane_normal_mismatch.png"),
			"normal mismatch lane: diamond of unmatched colors",
			36.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Orange, true)], 1, &[(TileColor::Orange, true)], 1),
			dir.join("lane_zag.png"),
			"zag lane: each triggered zag between the tiles",
			48.0,
		);
		write_cropped(
			&demo_pair(&[(TileColor::Orange, true)], 1, &[(TileColor::Orange, false)], 1),
			dir.join("lane_zag_plus_normal.png"),
			"independent-max HUD: hitch wins the tied mismatch, zag lane omitted",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Orange, RingType::Normal),
				],
				1,
				&[(TileColor::Orange, RingType::Normal), (TileColor::Green, RingType::Normal)],
				1,
			),
			dir.join("lane_braid_plus_normal.png"),
			"independent-max HUD: braid match 2 beats leftover normal match 1",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Zag),
				],
				1,
				&[
					(TileColor::Orange, RingType::Normal),
					(TileColor::Green, RingType::Normal),
					(TileColor::Blue, RingType::Normal),
				],
				1,
			),
			dir.join("lane_all_three.png"),
			"independent-max HUD: braid match + zag mismatch; leftover normal omitted",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				1,
				&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
				1,
			),
			dir.join("lane_braid_failed.png"),
			"failed braid: each side weaves its own colors into a midpoint diamond",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				1,
				&[(TileColor::Blue, RingType::Normal)],
				1,
			),
			dir.join("lane_braid_failed_one_side.png"),
			"one-sided failed braid: only that braid reaches the diamond",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				1,
				&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
				1,
			),
			dir.join("lane_braid_failed_both.png"),
			"both-sided failed braids: orange+green meets blue+teal at the diamond",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[
					(TileColor::Orange, RingType::Braid),
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Zag),
				],
				1,
				&[(TileColor::Blue, RingType::Normal), (TileColor::Teal, RingType::Normal)],
				1,
			),
			dir.join("lane_braid_failed_plus_lanes.png"),
			"independent-max HUD: hitch wins tied mismatch 1; failed braid and zag omitted",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[
					(TileColor::Orange, RingType::Bead),
					(TileColor::Orange, RingType::Bead),
					(TileColor::Orange, RingType::Bead),
				],
				1,
				&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
				1,
			),
			dir.join("lane_bead_bomb_vs_braid.png"),
			"independent-max HUD: bead mismatch 3 beats failed-braid 1",
			48.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Bead), (TileColor::Orange, RingType::Bead)],
				2,
				&[(TileColor::Orange, RingType::Normal)],
				1,
			),
			dir.join("lane_bead_match.png"),
			"independent-max HUD: tied match 1 prefers the normal highway",
			48.0,
		);
		write_png_sized(
			&demo_center_inner_pair(
				&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
				1,
				&[(TileColor::Blue, RingType::Braid), (TileColor::Teal, RingType::Braid)],
				1,
			),
			dir.join("center_petal_both_failed_braids.png"),
			"both inner↔center petals paint the failed-braid lane",
			1280,
			800,
		)
		.unwrap();
		write_png_sized(
			&demo_center_inner_pair(
				&[(TileColor::Orange, RingType::Normal)],
				1,
				&[(TileColor::Orange, RingType::Normal)],
				1,
			),
			dir.join("center_petal_both_normal_match.png"),
			"both inner↔center petals paint the match highway",
			1280,
			800,
		)
		.unwrap();
		let (flash_game, token_flash) = demo_midgame_capture_flash(CaptureDest::Tokens);
		write_png_view_flash(
			&flash_game,
			dir.join("capture_flash_tokens.png"),
			"freeze-frame of last captures between the token stacks",
			1280,
			800,
			None,
			Some(&token_flash),
		)
		.unwrap();
		let (flash_game, bench_flash) = demo_midgame_capture_flash(CaptureDest::Bench);
		write_png_view_flash(
			&flash_game,
			dir.join("capture_flash_bench.png"),
			"dot-capture landing glow on the mover bench",
			1280,
			800,
			None,
			Some(&bench_flash),
		)
		.unwrap();
		write_cropped(
			&demo_zag_tile(),
			dir.join("edge_capture_marks.png"),
			"dot/triangle marks in the bottom ring notch",
			28.0,
		);
		write_cropped(
			&demo_typed_tile(
				&[(TileColor::Orange, RingType::Bead), (TileColor::Blue, RingType::Bead)],
				2,
			),
			dir.join("bead_ring_tile.png"),
			"two-bead tile: connected swelling/pinching chains",
			28.0,
		);
		write_cropped(
			&demo_typed_tile(
				&[(TileColor::Orange, RingType::Bead), (TileColor::Blue, RingType::Bead)],
				2,
			),
			dir.join("two_bead_tile.png"),
			"two concentric bead rings, connected ribbon style",
			28.0,
		);
		write_cropped(
			&demo_typed_tile(
				&[
					(TileColor::Blue, RingType::Bead),
					(TileColor::Orange, RingType::Bead),
					(TileColor::Teal, RingType::Bead),
				],
				3,
			),
			dir.join("three_bead_tile.png"),
			"three concentric bead rings, connected ribbon style",
			28.0,
		);
		write_cropped(
			&demo_typed_tile(
				&[(TileColor::Blue, RingType::Bead), (TileColor::Blue, RingType::Bead)],
				2,
			),
			dir.join("double_blue_bead_tile.png"),
			"two concentric same-color bead rings stay distinguishable",
			28.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Blue, RingType::Bead), (TileColor::Blue, RingType::Bead)],
				2,
				&[
					(TileColor::Teal, RingType::Normal),
					(TileColor::Orange, RingType::Normal),
					(TileColor::Blue, RingType::Zag),
				],
				3,
			),
			dir.join("two_blue_beads_vs_teal_orange_blue_zag.png"),
			"2 blue beads vs teal+orange+blue zag: unmatched beads + hitch + zag",
			28.0,
		);
		write_cropped(
			&demo_typed_tile(
				&[
					(TileColor::Orange, RingType::Bead),
					(TileColor::Blue, RingType::Bead),
					(TileColor::Green, RingType::Normal),
				],
				3,
			),
			dir.join("bead_and_plate_tile.png"),
			"two connected bead chains with a bottom ring notch",
			28.0,
		);
		{
			let mut g = crate::game::Game::empty(RuleSet::default());
			let dot = g
				.alloc_typed_rings(
					Player::One,
					&[
						(TileColor::Orange, RingType::Bead),
						(TileColor::Blue, RingType::Bead),
						(TileColor::Green, RingType::Normal),
					],
					1,
					3,
				)
				.with_capture(CaptureMark::Dot);
			let tri = g
				.alloc_typed_rings(
					Player::One,
					&[
						(TileColor::Orange, RingType::Braid),
						(TileColor::Green, RingType::Braid),
						(TileColor::Blue, RingType::Zag),
					],
					1,
					3,
				)
				.with_capture(CaptureMark::Triangle);
			write_tile_closeup(dot, dir.join("closeup_notch_dot.png"), 880, 330.0);
			write_tile_closeup(tri, dir.join("closeup_notch_triangle.png"), 880, 330.0);
			for (tile, name) in emblem_closeup_tiles(&mut g) {
				write_tile_closeup(tile, dir.join(name), 880, 330.0);
			}
			write_cropped(
				&demo_typed_pair(
					&[(TileColor::Orange, RingType::Bead), (TileColor::Blue, RingType::Bead)],
					2,
					&[(TileColor::Orange, RingType::Braid), (TileColor::Green, RingType::Braid)],
					1,
				),
				dir.join("board_ring_notch.png"),
				"normal-zoom board crop: C-notch rings, no plate",
				36.0,
			);
			write_arc_bead_closeup(
				&demo_typed_pair(
					&[(TileColor::Orange, RingType::Bead), (TileColor::Blue, RingType::Bead)],
					2,
					&[(TileColor::Orange, RingType::Normal)],
					1,
				),
				dir.join("closeup_bead_arc.png"),
				dir.join("bead_arc_normal_zoom.png"),
			);
		}
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Zag)],
				1,
				&[(TileColor::Orange, RingType::Normal)],
				1,
			),
			dir.join("zag_vs_same_color_normal.png"),
			"orange zag vs orange normal: hitch + zag hit, no match credit",
			28.0,
		);
		write_cropped(
			&demo_typed_pair(
				&[(TileColor::Orange, RingType::Zag)],
				1,
				&[(TileColor::Orange, RingType::Bead), (TileColor::Orange, RingType::Bead)],
				2,
			),
			dir.join("zag_vs_same_color_bead.png"),
			"orange zag vs two orange beads: unmatched beads + zag hit, no match",
			28.0,
		);
		write_png_sized(
			&demo_zag_color_exclusion_board(),
			dir.join("zag_color_exclusion_board.png"),
			"board: zag vs same-color normal and bead; zag-on-zag still hits",
			1280,
			800,
		)
		.unwrap();
	}

	struct CharacterPreview {
		id: &'static str,
		label: String,
		tile: crate::game::Tile,
	}

	fn character_display_name(id: &str) -> String {
		id.split('-')
			.map(|word| {
				let mut chars = word.chars();
				match chars.next() {
					Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
					None => String::new(),
				}
			})
			.collect::<Vec<_>>()
			.join(" ")
	}

	fn character_preview_specs(game: &mut Game) -> Vec<CharacterPreview> {
		use crate::game::{Player, RingType, TileColor};
		let mut t = |owner, rings: &[(TileColor, RingType)], dots, capture, emblem| {
			game.alloc_typed_rings(owner, rings, rings.len() as u8, dots)
				.with_capture(capture)
				.with_emblem(emblem)
		};
		let templates: [(Player, &[(TileColor, RingType)], u8, CaptureMark, Emblem); 14] = [
			(
				Player::One,
				&[
					(TileColor::Green, RingType::Normal),
					(TileColor::Blue, RingType::Normal),
					(TileColor::Orange, RingType::Normal),
				],
				2,
				CaptureMark::Dot,
				Emblem::None,
			),
			(
				Player::Two,
				&[(TileColor::Green, RingType::Normal)],
				1,
				CaptureMark::Triangle,
				Emblem::CrescentMoon,
			),
			(
				Player::One,
				&[
					(TileColor::Orange, RingType::Zag),
					(TileColor::Blue, RingType::Zag),
					(TileColor::Green, RingType::Normal),
				],
				3,
				CaptureMark::Dot,
				Emblem::TwoZagZs,
			),
			(
				Player::Two,
				&[(TileColor::Teal, RingType::Normal), (TileColor::Orange, RingType::Normal)],
				2,
				CaptureMark::Triangle,
				Emblem::None,
			),
			(
				Player::One,
				&[
					(TileColor::Blue, RingType::Normal),
					(TileColor::Green, RingType::Normal),
					(TileColor::Orange, RingType::Normal),
				],
				1,
				CaptureMark::Dot,
				Emblem::Blocker,
			),
			(
				Player::Two,
				&[
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Braid),
					(TileColor::Orange, RingType::Normal),
				],
				2,
				CaptureMark::Triangle,
				Emblem::Rosette,
			),
			(
				Player::One,
				&[
					(TileColor::Orange, RingType::Bead),
					(TileColor::Blue, RingType::Bead),
					(TileColor::Green, RingType::Normal),
				],
				3,
				CaptureMark::Dot,
				Emblem::None,
			),
			(
				Player::Two,
				&[(TileColor::Teal, RingType::Normal)],
				1,
				CaptureMark::Triangle,
				Emblem::CrescentMoon,
			),
			(
				Player::One,
				&[
					(TileColor::Maroon, RingType::Normal),
					(TileColor::Teal, RingType::Normal),
					(TileColor::Green, RingType::Normal),
				],
				2,
				CaptureMark::Dot,
				Emblem::None,
			),
			(
				Player::Two,
				&[(TileColor::LavenderPink, RingType::Zag), (TileColor::Orange, RingType::Zag)],
				2,
				CaptureMark::Triangle,
				Emblem::TwoZagZs,
			),
			(
				Player::One,
				&[
					(TileColor::Green, RingType::Braid),
					(TileColor::Blue, RingType::Braid),
					(TileColor::Orange, RingType::Braid),
				],
				1,
				CaptureMark::Dot,
				Emblem::Rosette,
			),
			(
				Player::Two,
				&[(TileColor::Orange, RingType::Normal)],
				3,
				CaptureMark::Triangle,
				Emblem::Blocker,
			),
			(
				Player::One,
				&[(TileColor::LavenderPink, RingType::Normal), (TileColor::Teal, RingType::Normal)],
				1,
				CaptureMark::Dot,
				Emblem::None,
			),
			(
				Player::Two,
				&[
					(TileColor::Green, RingType::Bead),
					(TileColor::Blue, RingType::Normal),
					(TileColor::Orange, RingType::Normal),
				],
				2,
				CaptureMark::Triangle,
				Emblem::None,
			),
		];
		const IDS: &[&str] = &[
			"cadredl",
			"captain",
			"cosam",
			"harteld",
			"hartish",
			"lanyan",
			"magrenedl",
			"melets",
			"merenmarch",
			"nocunfall",
			"nocunist",
			"ocunbun",
			"sam",
			"savist",
			"skulkenflock",
			"springfall",
			"squib",
			"tellbrok",
			"tiblone",
			"tissen",
			"toppenpol",
			"waking-rose",
			"warsam",
			"westerlit",
			"zaster",
		];
		IDS.iter()
			.enumerate()
			.map(|(i, id)| {
				let (owner, rings, dots, capture, emblem) = templates[i % templates.len()];
				CharacterPreview {
					id,
					label: character_display_name(id),
					tile: t(owner, rings, dots, capture, emblem),
				}
			})
			.collect()
	}

	fn load_preview_art(path: &std::path::Path) -> RgbaImage {
		let img = image::open(path).unwrap().to_rgba8();
		let max_dim = 768u32;
		let dim = img.width().max(img.height());
		if dim <= max_dim {
			return img;
		}
		let scale = max_dim as f32 / dim as f32;
		let w = (img.width() as f32 * scale).round().max(1.0) as u32;
		let h = (img.height() as f32 * scale).round().max(1.0) as u32;
		image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle)
	}

	fn write_tile_closeup_with_character(
		tile: crate::game::Tile,
		art: &RgbaImage,
		path: impl AsRef<std::path::Path>,
		size: u32,
		radius: f64,
	) {
		let bg = visual::rgb8(visual::BG_RGB);
		let mut img = image::RgbaImage::from_pixel(size, size, rgba(bg[0], bg[1], bg[2], 255));
		let c = (f64::from(size) * 0.5, f64::from(size) * 0.5);
		draw_tile_preview(&mut img, c, radius, tile, Some(art));
		img.save(path.as_ref()).unwrap();
	}

	fn wrap_catalog_label(text: &str, max_chars: usize) -> Vec<String> {
		let upper = text.to_ascii_uppercase();
		if upper.chars().count() <= max_chars {
			return vec![upper];
		}
		let bytes = upper.as_bytes();
		let mut split = None;
		for (i, &b) in bytes.iter().enumerate() {
			if (b == b'-' || b == b' ') && i > 0 && i < max_chars {
				split = Some(i);
			}
		}
		if let Some(i) = split {
			vec![upper[..i].to_string(), upper[i + 1..].to_string()]
		} else {
			vec![upper.chars().take(max_chars).collect()]
		}
	}

	fn write_generated_contact_sheet(tiles: &[crate::game::Tile], labels: &[String]) -> RgbaImage {
		let cols = 5u32;
		let rows = 5u32;
		let cell = 340u32;
		let label_h = 48u32;
		let pad = 16u32;
		let tile_r = 132.0;
		let w = pad + cols * (cell + pad);
		let h = pad + rows * (cell + label_h + pad);
		let bg = visual::rgb8(visual::BG_RGB);
		let mut img = image::RgbaImage::from_pixel(w, h, rgba(bg[0], bg[1], bg[2], 255));
		let label = rgba(230, 230, 220, 255);
		for (i, tile) in tiles.iter().enumerate() {
			let r = (i as u32) / cols;
			let c = (i as u32) % cols;
			if r >= rows {
				break;
			}
			let x = pad + c * (cell + pad);
			let y = pad + r * (cell + label_h + pad);
			let cx = f64::from(x) + f64::from(cell) * 0.5;
			let cy = f64::from(y) + f64::from(cell) * 0.5;
			draw_tile(&mut img, (cx, cy), tile_r, *tile);
			let text = labels.get(i).map(String::as_str).unwrap_or("");
			for (line_i, line) in wrap_catalog_label(text, 22).into_iter().enumerate() {
				draw_text(&mut img, x + 8, y + cell + 4 + (line_i as u32) * 16, &line, label);
			}
		}
		img
	}

	fn write_source_character_sheet(specs: &[CharacterPreview], arts: &[RgbaImage]) -> RgbaImage {
		let cols = 5u32;
		let rows = 5u32;
		let cell = 280u32;
		let label_h = 28u32;
		let pad = 16u32;
		let w = pad + cols * (cell + pad);
		let h = pad + rows * (cell + label_h + pad);
		let bg = visual::rgb8(visual::BG_RGB);
		let mut img = image::RgbaImage::from_pixel(w, h, rgba(bg[0], bg[1], bg[2], 255));
		let label = rgba(230, 230, 220, 255);
		for (i, spec) in specs.iter().enumerate() {
			let r = (i as u32) / cols;
			let c = (i as u32) % cols;
			let x = pad + c * (cell + pad);
			let y = pad + r * (cell + label_h + pad);
			let art = &arts[i];
			let fit = cell - 16;
			let scale = fit as f32 / art.width().max(art.height()) as f32;
			let dw = (art.width() as f32 * scale).round().max(1.0) as u32;
			let dh = (art.height() as f32 * scale).round().max(1.0) as u32;
			let resized =
				image::imageops::resize(art, dw, dh, image::imageops::FilterType::Triangle);
			let ox = x + (cell - dw) / 2;
			let oy = y + (cell - dh) / 2;
			image::imageops::overlay(&mut img, &resized, i64::from(ox), i64::from(oy));
			draw_text(&mut img, x + 8, y + cell + 6, &spec.label, label);
		}
		img
	}

	fn write_character_contact_sheet(specs: &[CharacterPreview], arts: &[RgbaImage]) -> RgbaImage {
		let cols = 5u32;
		let rows = 5u32;
		let cell = 340u32;
		let label_h = 28u32;
		let pad = 16u32;
		let tile_r = 132.0;
		let w = pad + cols * (cell + pad);
		let h = pad + rows * (cell + label_h + pad);
		let bg = visual::rgb8(visual::BG_RGB);
		let mut img = image::RgbaImage::from_pixel(w, h, rgba(bg[0], bg[1], bg[2], 255));
		let label = rgba(230, 230, 220, 255);
		for (i, spec) in specs.iter().enumerate() {
			let r = (i as u32) / cols;
			let c = (i as u32) % cols;
			let x = pad + c * (cell + pad);
			let y = pad + r * (cell + label_h + pad);
			let cx = f64::from(x) + f64::from(cell) * 0.5;
			let cy = f64::from(y) + f64::from(cell) * 0.5;
			draw_tile_preview(&mut img, (cx, cy), tile_r, spec.tile, Some(&arts[i]));
			draw_text(&mut img, x + 8, y + cell + 6, &spec.label, label);
		}
		img
	}

	fn empty_inner_pair(game: &Game) -> (NodeId, NodeId) {
		let board = game.board();
		let center = board.center();
		for id in 0..board.node_count() as NodeId {
			if game.tile_at(id).is_some() || board.is_spawn(id) || id == center {
				continue;
			}
			for &nb in board.neighbors(id) {
				if game.tile_at(nb).is_none() && !board.is_spawn(nb) && nb != center {
					return (id, nb);
				}
			}
		}
		panic!("expected an empty inner-ring neighbor pair");
	}

	fn character_neighbor_board<'a>(
		specs: &[CharacterPreview],
		arts: &'a [RgbaImage],
	) -> (Game, Vec<(NodeId, &'a RgbaImage)>) {
		let mut game = Game::empty(RuleSet::default());
		let (a, b) = empty_inner_pair(&game);
		// Tissen (old lattice) beside Tiblone (updated bird).
		game.place_tile(a, specs[19].tile);
		game.place_tile(b, specs[18].tile);
		(game, vec![(a, &arts[19]), (b, &arts[18])])
	}

	fn character_cluster_board<'a>(
		specs: &[CharacterPreview],
		arts: &'a [RgbaImage],
	) -> (Game, Vec<(NodeId, &'a RgbaImage)>) {
		let mut game = Game::empty(RuleSet::default());
		let board = game.board().clone();
		let center = board.center();
		game.place_tile(center, specs[6].tile);
		let mut overlays = vec![(center, &arts[6])];
		let picks = [1usize, 14, 15, 18, 21, 22];
		let mut pi = 0;
		for id in 0..board.node_count() as NodeId {
			if id == center || board.is_spawn(id) || game.tile_at(id).is_some() {
				continue;
			}
			if pi >= picks.len() {
				break;
			}
			let spec_i = picks[pi];
			game.place_tile(id, specs[spec_i].tile);
			overlays.push((id, &arts[spec_i]));
			pi += 1;
		}
		(game, overlays)
	}

	fn write_character_board_crop(
		game: &Game,
		characters: &[(NodeId, &RgbaImage)],
		path: impl AsRef<std::path::Path>,
		caption: &str,
		pad: f32,
	) {
		let w = 1280u32;
		let h = 800u32;
		let tmp = std::env::temp_dir().join("apa-kan-character-crop-src.png");
		write_png_view_preview(game, &tmp, caption, w, h, None, None, characters).unwrap();
		let img = image::open(&tmp).unwrap().to_rgba8();
		let layout = crate::visual::ViewLayout::from_window(w as f32, h as f32);
		let (x, y, cw, ch) = occupied_crop(game, &layout, pad, w, h);
		image::imageops::crop_imm(&img, x, y, cw, ch)
			.to_image()
			.save(path.as_ref())
			.unwrap();
	}

	fn write_tile_closeup(
		tile: crate::game::Tile,
		path: impl AsRef<std::path::Path>,
		size: u32,
		radius: f64,
	) {
		let bg = visual::rgb8(visual::BG_RGB);
		let mut img = image::RgbaImage::from_pixel(size, size, rgba(bg[0], bg[1], bg[2], 255));
		let c = (f64::from(size) * 0.5, f64::from(size) * 0.5);
		draw_tile(&mut img, c, radius, tile);
		img.save(path.as_ref()).unwrap();
	}

	fn write_arc_bead_closeup(
		game: &Game,
		closeup: impl AsRef<std::path::Path>,
		normal: impl AsRef<std::path::Path>,
	) {
		use crate::visual::ViewLayout;
		let layout = ViewLayout::from_window(1280.0, 800.0);
		let board = game.board();
		let mut line: Option<Vec<[f64; 2]>> = None;
		let mut color = crate::game::TileColor::Orange;
		for arc in board.arcs() {
			let paint = visual::arc_paint_for_rules(
				game.tile_at(arc.from),
				game.tile_at(arc.to),
				game.rules(),
			);
			if !paint.has_bead_lane() {
				continue;
			}
			let samples = arc.sample(visual::ARC_SAMPLES);
			let pts: Vec<[f64; 2]> = samples.iter().map(|p| image_pt(&layout, *p)).collect();
			let stripe_off = if visual::arc_touches_center(arc, board.center()) {
				f64::from(layout.stripe_off_center)
			} else {
				f64::from(layout.stripe_off)
			};
			let lanes = paint.lane_offsets(visual::channel_lane_pitch(stripe_off));
			let bead_lane = lanes[3].unwrap_or(0.0);
			line = Some(visual::offset_polyline(&pts, bead_lane));
			if let Some(c) = paint.bead_match {
				color = c;
			} else if let Some(c) = paint.beads_from.iter().copied().flatten().next() {
				color = c;
			}
			break;
		}
		let pts = line.expect("bead arc for close-up");
		let minx = pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
		let maxx = pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
		let miny = pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
		let maxy = pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
		let bw = (maxx - minx).max(1.0);
		let bh = (maxy - miny).max(1.0);
		let mag = (920.0 / bw).min(380.0 / bh);
		let pad = 36.0;
		let w = (bw * mag + 2.0 * pad).ceil() as u32;
		let h = (bh * mag + 2.0 * pad).ceil() as u32;
		let mapped: Vec<[f64; 2]> = pts
			.iter()
			.map(|p| [(p[0] - minx) * mag + pad, (p[1] - miny) * mag + pad])
			.collect();
		let peak = f64::from(visual::arc_bead_radius(layout.arc_width)) * mag;
		let pinch = f64::from(visual::bead_pinch(visual::arc_bead_radius(layout.arc_width))) * mag;
		let spacing = visual::ARC_BEAD_SPACING_UNITS * f64::from(layout.scale) * mag;
		let bg = visual::rgb8(visual::BG_RGB);
		let mut img =
			image::RgbaImage::from_pixel(w.max(8), h.max(8), rgba(bg[0], bg[1], bg[2], 255));
		fill_tris(
			&mut img,
			&visual::bead_chain_triangles(&mapped, spacing, peak, pinch),
			rgb_of(visual::tile_rgb(color)),
		);
		img.save(closeup.as_ref()).unwrap();
		write_png_sized(
			game,
			&std::env::temp_dir().join("apa-kan-bead-arc-src.png"),
			"bead arc",
			1280,
			800,
		)
		.unwrap();
		let src = image::open(std::env::temp_dir().join("apa-kan-bead-arc-src.png"))
			.unwrap()
			.to_rgba8();
		let pad = 18.0;
		let nx = (minx - pad).max(0.0).floor() as u32;
		let ny = (miny - pad).max(0.0).floor() as u32;
		let nw =
			((maxx + pad).min(f64::from(src.width() - 1)) - f64::from(nx)).ceil().max(8.0) as u32;
		let nh =
			((maxy + pad).min(f64::from(src.height() - 1)) - f64::from(ny)).ceil().max(8.0) as u32;
		image::imageops::crop_imm(
			&src,
			nx,
			ny,
			nw.min(src.width() - nx),
			nh.min(src.height() - ny),
		)
		.to_image()
		.save(normal.as_ref())
		.unwrap();
	}

	fn write_cropped(game: &Game, path: impl AsRef<std::path::Path>, caption: &str, pad: f32) {
		let w = 1280u32;
		let h = 800u32;
		let tmp = std::env::temp_dir().join("apa-kan-crop-src.png");
		write_png_sized(game, &tmp, caption, w, h).unwrap();
		let img = image::open(&tmp).unwrap().to_rgba8();
		let layout = crate::visual::ViewLayout::from_window(w as f32, h as f32);
		let (x, y, cw, ch) = occupied_crop(game, &layout, pad, w, h);
		image::imageops::crop_imm(&img, x, y, cw, ch)
			.to_image()
			.save(path.as_ref())
			.unwrap();
	}

	fn occupied_crop(
		game: &Game,
		layout: &crate::visual::ViewLayout,
		pad: f32,
		width: u32,
		height: u32,
	) -> (u32, u32, u32, u32) {
		let board = game.board();
		let mut minx = f32::MAX;
		let mut miny = f32::MAX;
		let mut maxx = f32::MIN;
		let mut maxy = f32::MIN;
		let bump = |x: f32,
		            y: f32,
		            r: f32,
		            minx: &mut f32,
		            miny: &mut f32,
		            maxx: &mut f32,
		            maxy: &mut f32| {
			*minx = minx.min(x - r);
			*miny = miny.min(y - r);
			*maxx = maxx.max(x + r);
			*maxy = maxy.max(y + r);
		};
		for id in 0..board.node_count() as u8 {
			if game.tile_at(id).is_none() {
				continue;
			}
			let p = layout.board_to_image(board.position(id));
			bump(p[0], p[1], layout.tile_radius + pad, &mut minx, &mut miny, &mut maxx, &mut maxy);
		}
		for arc in board.arcs() {
			if game.tile_at(arc.from).is_none() && game.tile_at(arc.to).is_none() {
				continue;
			}
			for p in arc.sample(24) {
				let q = layout.board_to_image(p);
				bump(q[0], q[1], pad, &mut minx, &mut miny, &mut maxx, &mut maxy);
			}
		}
		if !minx.is_finite() {
			return (0, 0, width, height);
		}
		let x = minx.max(0.0).floor() as u32;
		let y = miny.max(0.0).floor() as u32;
		let x2 = maxx.min(width as f32).ceil() as u32;
		let y2 = maxy.min(height as f32).ceil() as u32;
		(x, y, x2.saturating_sub(x).max(1), y2.saturating_sub(y).max(1))
	}
}
