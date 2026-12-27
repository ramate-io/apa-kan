//! Shared artwork for the interactive board, tile inspector and PNG exports.
use crate::{
	game::Game,
	puzzle::opponents::Kind,
	tree_art::{self, ArtPoly},
	visual::ViewLayout,
};

pub(crate) fn art(layout: &ViewLayout, game: &Game) -> Vec<ArtPoly> {
	if !game.rules().solo {
		Vec::new()
	} else if game.board().name() == "Crown Ascent" {
		tree_art::world_polygons(layout)
	} else {
		crate::puzzle_art::world_polygons(layout, game)
	}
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

/// These boards have more than a board unit between neighboring
/// nodes. Use that space to keep three rings readable at fit zoom.
pub(crate) fn size_tiles(layout: &mut ViewLayout, game: &Game) {
	if game.rules().solo
		&& game.board().name() != "Crown Ascent"
		&& crate::puzzle_catalog::by_name(game.board().name()).is_some()
	{
		layout.tile_radius = layout.scale * 0.345;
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
	fn each_role_has_a_distinct_backing() {
		let [player, guardian, patrol] = [None, Some(Kind::Fixed), Some(Kind::Bot)].map(backing);
		assert_ne!(player, guardian);
		assert_ne!(player, patrol);
		assert_ne!(guardian, patrol);
	}
}
