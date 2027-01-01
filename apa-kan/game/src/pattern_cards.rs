//! The live guide and PNG rendering use the same canonical site projection.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use image::{Rgba, RgbaImage};

use crate::board::{Board, NodeId};
use crate::game::{Game, Player};
use crate::pattern::{nodes_to_bits, Family, PatternMask, PatternSet};
use crate::pattern_catalog::{card_example, PatternBook};
use crate::visual;

pub fn family_title(family: Family) -> &'static str {
	match family {
		Family::LongCrescent => "Long Crescent",
		Family::Twins => "Twins",
		Family::Crown => "Crown",
		Family::DoubleTriangle => "Double Triangle",
		Family::Wheel => "Wheel",
		Family::Fan => "Fan",
		Family::Arc => "Short Arc",
		Family::Diamond => "Diamond",
		Family::Seed => "Seed",
	}
}

/// Every eligible placement, in engine order starting at the printed example
/// when it is legal for this side. Never infer legality by rotating a diagram.
pub fn placements(family: Family, side: Player) -> &'static [PatternMask] {
	type Catalog = BTreeMap<Family, Vec<PatternMask>>;
	static CATALOG: OnceLock<[Catalog; 2]> = OnceLock::new();
	let catalog = CATALOG.get_or_init(|| {
		let books = [PatternBook::Developed, PatternBook::BookA];
		#[allow(clippy::expect_used)]
		let sets = books.map(|book| {
			PatternSet::compile(&Board::rosette_8(), book)
				.expect("the built-in board supports the printed pattern book")
		});
		[Player::One, Player::Two].map(|side| {
			let mut families = Catalog::new();
			for &mask in sets.iter().flat_map(|set| set.masks(side)) {
				let masks = families.entry(mask.family).or_default();
				if !masks.contains(&mask) {
					masks.push(mask);
				}
			}
			for (&family, masks) in &mut families {
				let example = nodes_to_bits(&card_example(family));
				if let Some(start) = masks.iter().position(|m| m.bits == example) {
					masks.rotate_left(start);
				}
			}
			families
		})
	});
	&catalog[side.index()][&family]
}

/// One family's printed card: glyph, color, instruction, and a sample pose.
#[derive(Clone, Debug)]
pub struct CardTemplate {
	pub family: Family,
	pub nodes: Vec<NodeId>,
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

pub fn live_orientation(game: &Game, family: Family) -> Option<Vec<NodeId>> {
	if let Some(report) = game.pattern_report() {
		if let Some(hit) = report.hits.iter().find(|h| h.mask.family == family) {
			return Some(hit.mask.nodes());
		}
	}
	let set = game.pattern_set()?;
	for player in [Player::One, Player::Two] {
		let threats = set.threats(player, game.pattern_occupancy(player));
		if let Some(t) = threats.iter().find(|t| t.mask.family == family) {
			return Some(t.mask.nodes());
		}
	}
	None
}

pub fn book_cards(book: PatternBook) -> Vec<CardTemplate> {
	book.families().iter().copied().map(CardTemplate::for_family).collect()
}

pub fn live_book_cards(game: &Game) -> Option<Vec<CardTemplate>> {
	let book = game.rules().pattern_book?;
	Some(book_cards(book).into_iter().map(|c| c.with_live_orientation(game)).collect())
}

/// Shared projection keeps the featured board, the guide and its close-up
/// precisely aligned with the engine's intersections and circle provenance.
struct Projection {
	board: Board,
	scale: f32,
	origin: (f32, f32),
}
impl Projection {
	fn new(width: f32, height: f32) -> Self {
		let board = Board::rosette_8();
		let ([x0, y0], [x1, y1]) = board.aabb();
		let scale = width.min(height) * 0.76 / (x1 - x0).max(y1 - y0) as f32;
		let origin = (
			width * 0.5 - (x1 + x0) as f32 * 0.5 * scale,
			height * 0.52 + (y1 + y0) as f32 * 0.5 * scale,
		);
		Self { board, scale, origin }
	}

	fn point(&self, [x, y]: [f64; 2]) -> (f32, f32) {
		(self.origin.0 + x as f32 * self.scale, self.origin.1 - y as f32 * self.scale)
	}
}

/// Board-space node positions scaled into a card rectangle.
pub fn mini_nodes(width: f32, height: f32) -> Vec<(NodeId, f32, f32)> {
	let p = Projection::new(width, height);
	(0..p.board.node_count() as NodeId)
		.map(|id| {
			let (x, y) = p.point(p.board.position(id));
			(id, x, y)
		})
		.collect()
}

/// Use the actual printed arcs for the playable lesson, including the
/// distinct parallel curves between the center and the inner sites.
#[cfg(feature = "desktop")]
pub(crate) fn mini_arcs() -> Vec<(crate::board::ArcEdge, Vec<(f32, f32)>)> {
	let p = Projection::new(1., 1.);
	p.board
		.arcs()
		.iter()
		.map(|a| {
			let samples =
				a.sample(visual::ARC_SAMPLES).into_iter().map(|point| p.point(point)).collect();
			(a.clone(), samples)
		})
		.collect()
}

/// Projected centers and radii in printed-circle order.
pub fn mini_circles(width: f32, height: f32) -> Vec<(f32, f32, f32)> {
	let p = Projection::new(width, height);
	p.board
		.circles()
		.iter()
		.map(|c| {
			let (x, y) = p.point(c.center);
			(x, y, c.radius as f32 * p.scale)
		})
		.collect()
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
		draw_label(
			img,
			x + 8,
			y + 20,
			&format!("{n}/{}", card.nodes.len()),
			Rgba([200, 204, 190, 255]),
		);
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
	// Tiny 3x5 caps so six cards fit the right rail.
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
	let card_h = (h / 7).clamp(60, 160);
	let gap = 10i32;
	let x = (w as i32 - card_w as i32 - 16).max(0);
	let total_h = cards.len() as i32 * (card_h as i32 + gap) - gap;
	let mut y = ((h as i32 - total_h) / 2).max(72);
	for card in &cards {
		let owned = owned_count_for_family(game, card.family, Player::One)
			.max(owned_count_for_family(game, card.family, Player::Two));
		draw_card(img, card, x, y, card_w, card_h, Some(owned));
		y += card_h as i32 + gap;
	}
}

pub fn owned_count_for_family(game: &Game, family: Family, player: Player) -> u32 {
	let Some(set) = game.pattern_set() else {
		return 0;
	};
	let occ = game.pattern_occupancy(player);
	set.masks(player)
		.iter()
		.filter(|m| m.family == family)
		.map(|m| m.owned_count(occ))
		.max()
		.unwrap_or(0)
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used, clippy::expect_used)]

	use super::*;
	use crate::game::RuleSet;

	#[test]
	fn catalog_matches_both_sides_including_printed_examples() {
		let board = Board::rosette_8();
		for book in [PatternBook::Developed, PatternBook::BookA] {
			let set = PatternSet::compile(&board, book).unwrap();
			for side in [Player::One, Player::Two] {
				let mut seen = std::collections::BTreeSet::new();
				for &family in book.families() {
					let count = set.masks(side).iter().filter(|mask| mask.family == family).count();
					let masks = placements(family, side);
					assert_eq!(masks.len(), count);
					if side == Player::One {
						assert_eq!(masks[0].nodes(), card_example(family));
					}
					for mask in masks {
						assert_eq!(mask.family, family);
						assert!(set.masks(side).contains(mask));
						assert!(seen.insert(mask.bits));
						if family.is_printed_circle() {
							let circle = board.circle_cycle(mask.provenance);
							assert!(mask.nodes().iter().all(|id| circle.contains(id)));
						}
					}
				}
				assert_eq!(seen.len(), set.masks(side).len());
			}
		}
	}

	#[test]
	fn projected_nodes_lie_on_their_printed_circles() {
		let board = Board::rosette_8();
		let nodes = mini_nodes(390., 420.);
		for (i, (cx, cy, r)) in mini_circles(390., 420.).into_iter().enumerate() {
			for &id in board.circle_cycle(i as u8) {
				let (_, x, y) = nodes[id as usize];
				assert!(((cx - x).hypot(cy - y) - r).abs() < 0.001);
			}
		}
	}

	#[test]
	fn cards_include_both_sizes() {
		let empty = Game::empty(RuleSet::developed_c());
		let cards = live_book_cards(&empty).unwrap();
		assert_eq!(cards.iter().filter(|c| c.nodes.len() == 5).count(), 2);
		assert!(live_orientation(&empty, Family::Twins).is_none());
	}
}
