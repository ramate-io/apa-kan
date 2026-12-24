//! Illustrated pattern-book cards. SVG and PNG share the same miniature-board
//! layout so the printable sheet matches the live-game reference.

use std::fmt::Write as _;
use std::path::Path;

use image::{Rgba, RgbaImage};

use crate::board::{Board, NodeId};
use crate::game::{Game, Player};
use crate::pattern::Family;
use crate::pattern_catalog::{card_example, PatternBook};
use crate::visual;

/// One family's printed card: glyph, color, instruction, and a four-node pose.
#[derive(Clone, Copy, Debug)]
pub struct CardTemplate {
	pub family: Family,
	pub nodes: [NodeId; 4],
	pub glyph: &'static str,
	pub rgb: [f32; 3],
	pub title: &'static str,
	pub instruction: &'static str,
}

impl CardTemplate {
	pub fn for_family(family: Family) -> Self {
		Self {
			family,
			nodes: card_example(family),
			glyph: family.glyph(),
			rgb: family.rgb(),
			title: family.id(),
			instruction: family.short_instruction(),
		}
	}

	/// Prefer a live winning (or one-away) orientation when the match has one.
	pub fn with_live_orientation(mut self, game: &Game) -> Self {
		if let Some(nodes) = live_orientation(game, self.family) {
			self.nodes = nodes;
		}
		self
	}
}

pub fn live_orientation(game: &Game, family: Family) -> Option<[NodeId; 4]> {
	if let Some(report) = game.pattern_report() {
		if let Some(hit) = report.hits.iter().find(|h| h.mask.family == family) {
			return Some(hit.mask.nodes);
		}
	}
	let set = game.pattern_set()?;
	for player in [Player::One, Player::Two] {
		let threats = set.threats(game.pattern_occupancy(player));
		if let Some(t) = threats.iter().find(|t| t.mask.family == family) {
			return Some(t.mask.nodes);
		}
	}
	None
}

pub fn book_cards(book: PatternBook) -> [CardTemplate; 3] {
	book.families.map(CardTemplate::for_family)
}

pub fn live_book_cards(game: &Game) -> Option<[CardTemplate; 3]> {
	let book = game.rules().pattern_book?;
	Some(book_cards(book).map(|c| c.with_live_orientation(game)))
}

/// Board-space node positions scaled into a card rectangle.
pub fn mini_nodes(width: f32, height: f32) -> Vec<(NodeId, f32, f32)> {
	let board = Board::rosette_8();
	let mut min_x = f64::INFINITY;
	let mut max_x = f64::NEG_INFINITY;
	let mut min_y = f64::INFINITY;
	let mut max_y = f64::NEG_INFINITY;
	for id in 0..board.node_count() as NodeId {
		let p = board.position(id);
		min_x = min_x.min(p[0]);
		max_x = max_x.max(p[0]);
		min_y = min_y.min(p[1]);
		max_y = max_y.max(p[1]);
	}
	let span = (max_x - min_x).max(max_y - min_y).max(1e-6);
	let pad = 0.12;
	let size = (width.min(height)) * (1.0 - 2.0 * pad);
	let ox = width * 0.5;
	let oy = height * 0.52;
	(0..board.node_count() as NodeId)
		.map(|id| {
			let p = board.position(id);
			let x = ox + ((p[0] - (min_x + max_x) * 0.5) / span) as f32 * size;
			let y = oy - ((p[1] - (min_y + max_y) * 0.5) / span) as f32 * size;
			(id, x, y)
		})
		.collect()
}

pub fn card_svg(card: &CardTemplate, width: u32, height: u32) -> String {
	let w = width as f32;
	let h = height as f32;
	let rgb = card.rgb;
	let color = format!(
		"rgb({},{},{})",
		(rgb[0] * 255.0).round() as u8,
		(rgb[1] * 255.0).round() as u8,
		(rgb[2] * 255.0).round() as u8
	);
	let nodes = mini_nodes(w, h * 0.72);
	let highlight: std::collections::BTreeSet<NodeId> = card.nodes.iter().copied().collect();
	let mut body = String::new();
	let _ = write!(
		body,
		r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-label="{title}">
<rect x="1.5" y="1.5" width="{rw}" height="{rh}" rx="14" fill="#14161c" stroke="{color}" stroke-width="3"/>
<text x="18" y="28" font-family="ui-sans-serif, system-ui, sans-serif" font-size="18" font-weight="700" fill="{color}">{glyph} {title}</text>
"##,
		rw = w - 3.0,
		rh = h - 3.0,
		title = card.title,
		glyph = card.glyph,
	);
	for &(id, x, y) in &nodes {
		let on = highlight.contains(&id);
		let r = if id == 0 {
			3.2
		} else if on {
			7.2
		} else {
			4.4
		};
		let fill = if on { color.as_str() } else { "#3a3f4a" };
		let stroke = if on { "#f4f0e4" } else { "#6a7180" };
		let mark = if on {
			format!(
				r##"<text x="{x:.1}" y="{ty:.1}" text-anchor="middle" font-family="ui-sans-serif, system-ui, sans-serif" font-size="9" font-weight="700" fill="#14161c">{glyph}</text>"##,
				ty = y + 3.2,
				glyph = card.glyph
			)
		} else {
			String::new()
		};
		let _ = write!(
			body,
			r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" fill="{fill}" stroke="{stroke}" stroke-width="1.2"/>{mark}
"#
		);
	}
	let _ = write!(
		body,
		r##"<text x="16" y="{iy}" font-family="ui-sans-serif, system-ui, sans-serif" font-size="12" fill="#d8dce6">{instr}</text>
</svg>
"##,
		iy = h - 16.0,
		instr = xml_escape(card.instruction),
	);
	body
}

pub fn sheet_svg(width: u32, height: u32) -> String {
	let cols = 4u32;
	let rows = 2u32;
	let gap = 16.0f32;
	let card_w = ((width as f32) - gap * (cols as f32 + 1.0)) / cols as f32;
	let header = 48.0f32;
	let card_h = ((height as f32) - header - gap * (rows as f32 + 1.0)) / rows as f32;
	let mut body = format!(
		r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">
<rect width="{width}" height="{height}" fill="#0e1014"/>
<text x="24" y="34" font-family="ui-sans-serif, system-ui, sans-serif" font-size="22" font-weight="700" fill="#f0ead8">Apa Kan pattern book  |  {ver}</text>
"##,
		ver = crate::pattern_catalog::CATALOG_VERSION,
	);
	for (i, family) in Family::ALL.into_iter().enumerate() {
		let col = (i as u32) % cols;
		let row = (i as u32) / cols;
		let x = gap + col as f32 * (card_w + gap);
		let y = header + gap + row as f32 * (card_h + gap);
		let inner = card_svg(
			&CardTemplate::for_family(family),
			card_w.round() as u32,
			card_h.round() as u32,
		);
		let inner = inner
			.trim()
			.strip_prefix("<svg")
			.and_then(|s| s.find('>').map(|i| &s[i + 1..]))
			.unwrap_or("")
			.trim_end()
			.strip_suffix("</svg>")
			.unwrap_or("");
		let _ = write!(
			body,
			r#"<g transform="translate({x:.1},{y:.1})">{inner}</g>
"#
		);
	}
	body.push_str("</svg>\n");
	body
}

fn xml_escape(s: &str) -> String {
	s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn write_card_svg(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
	std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
	let mut out = Vec::new();
	for family in Family::ALL {
		let path = dir.join(format!("{}.svg", family.id()));
		std::fs::write(&path, card_svg(&CardTemplate::for_family(family), 280, 340))
			.map_err(|e| e.to_string())?;
		out.push(path);
	}
	let sheet = dir.join("sheet.svg");
	std::fs::write(&sheet, sheet_svg(1280, 720)).map_err(|e| e.to_string())?;
	out.push(sheet);
	Ok(out)
}

/// PNG twins of [`write_card_svg`]: same `draw_card` layout as the live rail.
pub fn write_card_pngs(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
	std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
	let mut out = Vec::new();
	for family in Family::ALL {
		let path = dir.join(format!("{}.png", family.id()));
		let mut img = RgbaImage::from_pixel(280, 340, Rgba([14, 16, 22, 255]));
		draw_card(&mut img, &CardTemplate::for_family(family), 0, 0, 280, 340, None);
		img.save(&path).map_err(|e| e.to_string())?;
		out.push(path);
	}
	Ok(out)
}

fn rgba_of(rgb: [f32; 3]) -> Rgba<u8> {
	let c = visual::rgb8(rgb);
	Rgba([c[0], c[1], c[2], 255])
}

/// Draw a miniature card into `img` with top-left `(x, y)`.
pub fn draw_card(
	img: &mut RgbaImage,
	card: &CardTemplate,
	x: i32,
	y: i32,
	w: u32,
	h: u32,
	owned: Option<u32>,
) {
	let bg = Rgba([18, 20, 26, 255]);
	let border = rgba_of(card.rgb);
	fill_rect(img, x, y, w, h, bg);
	stroke_rect(img, x, y, w, h, border, 2);
	let label = format!("{} {}", card.glyph, card.title);
	draw_label(img, x + 8, y + 6, &label, border);
	if let Some(n) = owned {
		draw_label(img, x + 8, y + 20, &format!("{n}/4"), Rgba([200, 204, 190, 255]));
	}
	let nodes = mini_nodes(w as f32, h as f32 * 0.78);
	let highlight: std::collections::BTreeSet<NodeId> = card.nodes.iter().copied().collect();
	for &(id, px, py) in &nodes {
		let cx = x as f32 + px;
		let cy = y as f32 + py;
		let on = highlight.contains(&id);
		let r = if on { 6.0 } else { 3.4 };
		let fill = if on { border } else { Rgba([58, 63, 74, 255]) };
		fill_disc(img, cx, cy, r, fill);
		if on {
			stroke_disc(img, cx, cy, r + 1.5, Rgba([244, 240, 228, 255]), 1.4);
		}
	}
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, color: Rgba<u8>) {
	let x1 = x.max(0) as u32;
	let y1 = y.max(0) as u32;
	let x2 = (x + w as i32).max(0) as u32;
	let y2 = (y + h as i32).max(0) as u32;
	for yy in y1..y2.min(img.height()) {
		for xx in x1..x2.min(img.width()) {
			img.put_pixel(xx, yy, color);
		}
	}
}

fn stroke_rect(img: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, color: Rgba<u8>, t: i32) {
	for i in 0..t {
		fill_rect(img, x + i, y + i, w.saturating_sub((2 * i) as u32), 1, color);
		fill_rect(img, x + i, y + h as i32 - 1 - i, w.saturating_sub((2 * i) as u32), 1, color);
		fill_rect(img, x + i, y + i, 1, h.saturating_sub((2 * i) as u32), color);
		fill_rect(img, x + w as i32 - 1 - i, y + i, 1, h.saturating_sub((2 * i) as u32), color);
	}
}

fn fill_disc(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Rgba<u8>) {
	let r2 = r * r;
	let x0 = (cx - r).floor() as i32;
	let y0 = (cy - r).floor() as i32;
	let x1 = (cx + r).ceil() as i32;
	let y1 = (cy + r).ceil() as i32;
	for y in y0..=y1 {
		for x in x0..=x1 {
			if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
				continue;
			}
			let dx = x as f32 + 0.5 - cx;
			let dy = y as f32 + 0.5 - cy;
			if dx * dx + dy * dy <= r2 {
				img.put_pixel(x as u32, y as u32, color);
			}
		}
	}
}

fn stroke_disc(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Rgba<u8>, width: f32) {
	let outer = r + width * 0.5;
	let inner = (r - width * 0.5).max(0.0);
	let x0 = (cx - outer).floor() as i32;
	let y0 = (cy - outer).floor() as i32;
	let x1 = (cx + outer).ceil() as i32;
	let y1 = (cy + outer).ceil() as i32;
	for y in y0..=y1 {
		for x in x0..=x1 {
			if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
				continue;
			}
			let dx = x as f32 + 0.5 - cx;
			let dy = y as f32 + 0.5 - cy;
			let d2 = dx * dx + dy * dy;
			if d2 <= outer * outer && d2 >= inner * inner {
				img.put_pixel(x as u32, y as u32, color);
			}
		}
	}
}

fn draw_label(img: &mut RgbaImage, x: i32, y: i32, text: &str, color: Rgba<u8>) {
	// Tiny 3x5 caps so three cards fit the right rail.
	let mut cx = x;
	for ch in text.chars() {
		let g = tiny_glyph(ch);
		for (row, bits) in g.iter().enumerate() {
			for col in 0..3 {
				if bits & (1 << (2 - col)) != 0 {
					let px = cx + col as i32;
					let py = y + row as i32;
					if px >= 0 && py >= 0 && px < img.width() as i32 && py < img.height() as i32 {
						img.put_pixel(px as u32, py as u32, color);
					}
				}
			}
		}
		cx += 4;
	}
}

fn tiny_glyph(c: char) -> [u8; 5] {
	match c.to_ascii_uppercase() {
		'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
		'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
		'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
		'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
		'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
		'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
		'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
		'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
		'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
		'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
		'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
		'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
		'N' => [0b101, 0b111, 0b111, 0b101, 0b101],
		'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
		'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
		'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
		'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
		'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
		'U' => [0b101, 0b101, 0b101, 0b101, 0b011],
		'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
		'W' => [0b101, 0b101, 0b101, 0b111, 0b101],
		'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
		'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
		'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
		'=' => [0b000, 0b111, 0b000, 0b111, 0b000],
		'/' => [0b001, 0b001, 0b010, 0b100, 0b100],
		'-' => [0b000, 0b000, 0b111, 0b000, 0b000],
		'.' => [0b000, 0b000, 0b000, 0b000, 0b010],
		' ' => [0; 5],
		'0' => [0b010, 0b101, 0b101, 0b101, 0b010],
		'1' => [0b010, 0b110, 0b010, 0b010, 0b111],
		'2' => [0b110, 0b001, 0b010, 0b100, 0b111],
		'3' => [0b111, 0b001, 0b011, 0b001, 0b111],
		'4' => [0b101, 0b101, 0b111, 0b001, 0b001],
		_ => [0b111, 0b101, 0b111, 0b101, 0b111],
	}
}

pub fn draw_book_rail(img: &mut RgbaImage, game: &Game) {
	let Some(cards) = live_book_cards(game).or_else(|| game.rules().pattern_book.map(book_cards))
	else {
		return;
	};
	let w = img.width();
	let h = img.height();
	let card_w = 168u32;
	let card_h = 188u32;
	let gap = 10i32;
	let x = (w as i32 - card_w as i32 - 16).max(0);
	let total_h = 3 * card_h as i32 + 2 * gap;
	let mut y = ((h as i32 - total_h) / 2).max(72);
	for card in &cards {
		let owned = owned_count_for_family(game, card.family, Player::One)
			.max(owned_count_for_family(game, card.family, Player::Two));
		draw_card(img, card, x, y, card_w, card_h, Some(owned.min(4)));
		y += card_h as i32 + gap;
	}
}

pub fn write_sheet_png(path: impl AsRef<Path>) -> Result<(), String> {
	let width = 1280u32;
	let height = 720u32;
	let bg = visual::rgb8(visual::BG_RGB);
	let mut img = RgbaImage::from_pixel(width, height, Rgba([bg[0], bg[1], bg[2], 255]));
	draw_label(&mut img, 24, 18, "APA KAN PATTERN BOOK", Rgba([240, 234, 216, 255]));
	draw_label(
		&mut img,
		24,
		30,
		crate::pattern_catalog::CATALOG_VERSION,
		Rgba([160, 166, 176, 255]),
	);
	let cols = 4i32;
	let gap = 16i32;
	let card_w = 292u32;
	let card_h = 310u32;
	for (i, family) in Family::ALL.into_iter().enumerate() {
		let col = (i as i32) % cols;
		let row = (i as i32) / cols;
		let x = 16 + col * (card_w as i32 + gap);
		let y = 48 + row * (card_h as i32 + gap);
		draw_card(&mut img, &CardTemplate::for_family(family), x, y, card_w, card_h, None);
	}
	img.save(path.as_ref()).map_err(|e| e.to_string())
}

pub fn owned_count_for_family(game: &Game, family: Family, player: Player) -> u32 {
	let Some(set) = game.pattern_set() else {
		return 0;
	};
	let occ = game.pattern_occupancy(player);
	set.family_masks(family).map(|m| m.owned_count(occ)).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::RuleSet;
	use crate::pattern_catalog::Catalog;

	#[test]
	fn svg_cards_name_every_family_and_use_glyph_plus_color() {
		for family in Family::ALL {
			let svg = card_svg(&CardTemplate::for_family(family), 280, 340);
			assert!(svg.contains(family.id()), "{svg}");
			assert!(svg.contains(family.glyph()), "{svg}");
			assert!(svg.contains("rgb("), "{svg}");
			assert!(svg.contains(family.short_instruction()) || svg.contains("&amp;"), "{svg}");
			assert_eq!(Catalog::get().family_count(family), family.expected_count());
		}
		let sheet = sheet_svg(1280, 720);
		for family in Family::ALL {
			assert!(sheet.contains(family.id()), "sheet missing {}", family.id());
		}
	}

	#[test]
	fn live_orientation_follows_the_winning_mask() {
		let mut game = crate::pattern_catalog::fixtures::challenger_bridge();
		game.refresh_pattern_from_board();
		let nodes = live_orientation(&game, Family::Bridge).unwrap();
		assert_eq!(nodes, [1, 12, 13, 24]);
		let empty = Game::empty(RuleSet::pattern_book());
		assert!(live_orientation(&empty, Family::Crescent).is_none());
	}
}
