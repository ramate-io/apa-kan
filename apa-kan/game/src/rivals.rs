//! Practice identities are presentation metadata. The actor remains the source
//! of truth for move selection, saved games, links and ladder history.
use crate::{
	ai::Actor,
	characters::CharacterId,
	game::{Player, Tile, TileColor},
};

pub struct Rival {
	pub actor: Actor,
	pub name: &'static str,
	pub style: &'static str,
	pub opening: &'static str,
	pub broken_hold: &'static str,
	art: &'static str,
	color: TileColor,
}

pub const ROSTER: [Rival; 3] = [
	Rival {
		actor: Actor::Greedy,
		name: "Squib",
		art: "squib",
		color: TileColor::Orange,
		style: "An opportunist who grabs quick gains. Try baiting a capture.",
		opening: "Race you to the center!",
		broken_hold: "Hey, I was using that spot!",
	},
	Rival {
		actor: Actor::Minimax,
		name: "Captain",
		art: "captain",
		color: TileColor::Blue,
		style: "A planner who anticipates your reply. Give Captain two threats at once.",
		opening: "Take your time. I intend to.",
		broken_hold: "Well played. Time to regroup.",
	},
	Rival {
		actor: Actor::Mcts,
		name: "Waking Rose",
		art: "waking-rose",
		color: TileColor::Green,
		style: "An explorer who tries many routes. Watch for a second pattern.",
		opening: "Let’s see what grows at the edge.",
		broken_hold: "A gap. A new way through.",
	},
];

pub fn profile(actor: Actor) -> Option<&'static Rival> {
	ROSTER.iter().find(|r| r.actor == actor)
}

impl Rival {
	/// This portrait never enters the player's collection or either bench.
	pub fn portrait(&self) -> Tile {
		Tile::mono(0, Player::One, self.color, 1, 1)
			.with_character(CharacterId::parse(self.art).unwrap_or_else(CharacterId::faceless))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn practice_roster_has_distinct_painted_characters_and_excludes_humans() {
		let library =
			crate::characters::CharacterLibrary::load().unwrap_or_else(|e| panic!("{e:?}"));
		for (actor, name) in
			[(Actor::Greedy, "Squib"), (Actor::Minimax, "Captain"), (Actor::Mcts, "Waking Rose")]
		{
			let Some(r) = profile(actor) else { panic!("missing rival") };
			assert_eq!(r.name, name);
			assert!(library.all().iter().any(|ch| ch.id.to_string() == r.art && ch.has_art()));
			assert!(r.broken_hold.chars().count() < 36 && r.opening.chars().count() < 36);
		}
		assert!(profile(Actor::Human).is_none());
		assert!(profile(Actor::Random).is_none());
	}
}
