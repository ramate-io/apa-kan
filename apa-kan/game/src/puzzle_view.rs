//! Shared artwork for the interactive board, tile inspector and PNG exports.
use crate::{
	game::Game,
	puzzle::opponents::Kind,
	tree_art::{self, ArtPoly},
	visual::ViewLayout,
};

// Starts are controls, so their ink stays independent of the six ring colors.
pub(crate) const START: [f32; 3] = [0.54, 1., 0.87];
const INK: [f32; 3] = [0.025, 0.115, 0.14];

/// Shared artwork replaces the generic node fill for starts and flower
/// centers. Crown Ascent keeps its leaf shapes and smaller color dots.
pub(crate) fn painted_node(game: &Game, mark: crate::visual::NodeMark) -> bool {
	use crate::visual::NodeMark;
	game.rules().solo
		&& (mark == NodeMark::OpenSpawn
			|| (mark == NodeMark::Crown && game.board().name() != "Crown Ascent"))
}

/// The illustration and goal colors are fixed for a given puzzle deal.
pub(crate) fn illustration(
	layout: &ViewLayout,
	game: &Game,
	palette: crate::visual::RingPalette,
) -> Vec<ArtPoly> {
	if game.rules().is_pattern() {
		return crate::rosette_art::guides(layout, game.board());
	}
	if !game.rules().solo {
		return Vec::new();
	}
	if game.board().name() == "Crown Ascent" {
		tree_art::world_polygons(layout)
	} else {
		crate::puzzle_art::paint(layout, game, palette)
	}
}

/// PNG export splits the ordered layers at the arc plane. In Bevy each
/// mesh has its own depth, so only the overlays need updating during play.
pub(crate) fn art(
	layout: &ViewLayout,
	game: &Game,
	palette: crate::visual::RingPalette,
) -> Vec<ArtPoly> {
	let mut art = illustration(layout, game, palette);
	let mut live = overlays(layout, game);
	let at = art.partition_point(|p| p.z < crate::visual::Z_ARC);
	let after = live.split_off(live.partition_point(|p| p.z < crate::visual::Z_ARC));
	art.splice(at..at, live);
	art.extend(after);
	art
}

pub(crate) fn overlays(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	if !game.rules().solo {
		return Vec::new();
	}
	// One translucent ribbon per active contact. Keep both the bead gaps
	// and the original illustration visible, including on Crown Ascent.
	let mut wash = ArtPoly::new([1., 0.94, 0.78], -0.15);
	wash.opacity = 0.17;
	let mut link = ArtPoly::new([0.54, 1., 0.85], -0.14);
	link.opacity = 0.33;
	let radius = layout.tile_radius / layout.scale;
	let mut keyline = ArtPoly::new(INK, 0.5);
	let mut face = ArtPoly::new(START, 0.55);
	let mut glyph = ArtPoly::new(INK, 0.60);
	let solved = crate::puzzle::is_puzzle_win(game.status());
	// Keep the lantern socket when a bridge end is also a start. Once
	// occupied, the tile itself covers the start until it moves away.
	if !solved {
		let r = (f64::from(radius) * 0.54).min(0.30);
		for &node in game.board().spawns() {
			if game.tile_at(node).is_some() {
				continue;
			}
			let [x, y] = game.board().position(node);
			keyline.disc(layout, [x, y], r * 1.16);
			face.disc(layout, [x, y], r);
			let a = r * 0.60;
			let w = r * 0.26;
			glyph.line(layout, &[[x - a, y], [x + a, y]], w, w);
			glyph.line(layout, &[[x, y - a], [x, y + a]], w, w);
		}
	}
	for arc in game.board().arcs() {
		let (from, to) = crate::visual::contact_tiles(game, arc);
		let (l, r) = (from.is_some(), to.is_some());
		if !l && !r {
			continue;
		}
		let points = crate::visual::arc_path(arc);
		let path = crate::visual::contact::visible_path(&points, radius, l, r);
		let linked =
			game.puzzle_goal() != crate::puzzle::Goal::Crown && game.linked(arc.from, arc.to);
		let (layer, width) = if linked { (&mut link, 0.64) } else { (&mut wash, 0.48) };
		let w = f64::from(radius) * width;
		layer.line(layout, &path, w, w);
		// Count only mutual links. Keep the underlying channel visible
		// on either side, and leave the final illustration unobstructed.
		if linked && !solved {
			let ([x, y], _) = crate::visual::polyline_sample(&points, 0.5);
			let r = f64::from(radius) * 0.36;
			keyline.disc(layout, [x, y], r);
			let tick =
				[[x - r * 0.55, y], [x - r * 0.15, y - r * 0.40], [x + r * 0.55, y + r * 0.43]];
			face.line(layout, &tick, r * 0.32, r * 0.32);
		}
	}
	[wash, link, keyline, face, glyph]
		.into_iter()
		.filter(|p| !p.tris.is_empty())
		.collect()
}

#[cfg(feature = "desktop")]
pub(crate) fn role(game: &Game, tile: crate::game::Tile) -> Option<Kind> {
	if tile.owner == crate::game::Player::One {
		return None;
	}
	game.tiles()
		.find(|(_, t)| t.id == tile.id)
		.and_then(|(id, _)| game.opponent_kind(id))
}

/// Use the extra room on open boards, while keeping space for the cap
/// and the contact glyph on dense boards such as Lily Delta.
pub(crate) fn size_tiles(layout: &mut ViewLayout, game: &Game) {
	if game.rules().solo && crate::puzzle_catalog::by_name(game.board().name()).is_some() {
		let spacing = crate::visual::min_node_distance(game.board()) as f32;
		// The tree has 71 closely spaced branch sites. Keep its original
		// legibility while leaving clearance for two neighboring caps.
		let radius = (spacing * 0.38).clamp(0.235, 0.56).min(spacing * 0.45);
		layout.tile_radius = layout.scale * radius;
	}
}

/// The player, guardian and patrol share the same ring and stride geometry.
pub(crate) fn backing(role: Option<Kind>) -> [f32; 3] {
	match role {
		Some(Kind::Fixed) => [0.065, 0.105, 0.15],
		Some(Kind::Bot) => [0.66, 0.08, 0.25],
		None => [1., 0.978, 0.902],
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn illustration_detail_changes_without_moving_the_sites() -> Result<(), String> {
		let game = crate::puzzle::PuzzleSpec::load("night-garden")?.build_game()?;
		let mut fit = ViewLayout::from_window_with_deck(390., 844., 7);
		size_tiles(&mut fit, &game);
		let dense = ViewLayout { pixel_ratio: 3., ..fit };
		let triangles = |layout| {
			illustration(layout, &game, Default::default())
				.iter()
				.map(|layer| layer.tris.len())
				.sum::<usize>()
		};
		assert!(triangles(&dense) > triangles(&fit));
		for &site in game.board().positions() {
			assert_eq!(fit.board_to_world(site), dense.board_to_world(site));
		}
		Ok(())
	}

	#[test]
	fn fit_keeps_a_gap_between_capped_tiles_on_every_puzzle() {
		for puzzle in crate::puzzle_catalog::PUZZLES.iter() {
			let game = crate::puzzle::PuzzleSpec::load(puzzle.key).unwrap().build_game().unwrap();
			let mut layout = ViewLayout::from_window_with_deck(390., 844., 7);
			size_tiles(&mut layout, &game);
			let radius = layout.tile_radius / layout.scale;
			let span = radius * (2. + apa_kan_tile_art::eclipse::RISE);
			let spacing = crate::visual::min_node_distance(game.board()) as f32;
			assert!(span < spacing, "{} overlaps at fit", puzzle.key);
			let previous = if puzzle.key == "crown" {
				2. * crate::visual::PREV_TILE_RADIUS_PX / crate::visual::PREV_SCALE * 1.1
			} else {
				0.345
			};
			assert!(radius > previous, "{} shrank to {radius}", puzzle.key);
		}
	}

	#[test]
	fn each_role_has_a_distinct_backing() {
		let [player, guardian, patrol] = [None, Some(Kind::Fixed), Some(Kind::Bot)].map(backing);
		assert_ne!(player, guardian);
		assert_ne!(player, patrol);
		assert_ne!(guardian, patrol);
	}
}
