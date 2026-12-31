//! Shared artwork for the interactive board, tile inspector and PNG exports.
use crate::{
	game::Game,
	puzzle::opponents::Kind,
	tree_art::{self, ArtPoly},
	visual::ViewLayout,
};

pub(crate) fn art(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	if !game.rules().solo {
		return Vec::new();
	}
	let mut art = if game.board().name() == "Crown Ascent" {
		tree_art::world_polygons(layout)
	} else {
		crate::puzzle_art::world_polygons(layout, game)
	};
	// One translucent ribbon per active contact. Keep both the bead gaps
	// and the original illustration visible, including on Crown Ascent.
	let mut wash = ArtPoly::new([1., 0.94, 0.78], -0.15);
	wash.opacity = 0.17;
	let mut link = ArtPoly::new([0.54, 1., 0.85], -0.14);
	link.opacity = 0.33;
	let radius = layout.tile_radius / layout.scale;
	for arc in game.board().arcs() {
		let (from, to) = crate::visual::contact_tiles(game, arc);
		let (l, r) = (from.is_some(), to.is_some());
		if !l && !r {
			continue;
		}
		let path = crate::visual::contact::visible_path(&arc.sample(24), radius, l, r);
		let linked =
			game.puzzle_goal() != crate::puzzle::Goal::Crown && game.linked(arc.from, arc.to);
		let (layer, width) = if linked { (&mut link, 0.64) } else { (&mut wash, 0.48) };
		let w = f64::from(radius) * width;
		layer.line(layout, &path, w, w);
	}
	// PNG export splits the ordered layers at the arc plane.
	let at = art.partition_point(|p| p.z < crate::visual::Z_ARC);
	art.splice(at..at, [wash, link].into_iter().filter(|p| !p.tris.is_empty()));
	art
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
