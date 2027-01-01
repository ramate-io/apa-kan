//! One order for the menu, saved scores and illustrated atlas.
// A 220-point featured cover uses a 91% inset picture, or 601 px at 3×.
// Pack into six columns so the larger covers still fit a 4096² texture.
pub(crate) const CELL: u32 = 608;
const COLUMNS: u32 = 6;

pub(crate) fn atlas_origin(index: usize) -> (u32, u32) {
	let i = index as u32;
	((i % COLUMNS) * CELL, (i / COLUMNS) * CELL)
}

#[cfg(test)]
pub(crate) fn atlas_size() -> (u32, u32) {
	// Reserve the first cell after the last puzzle for the medallion rim.
	(COLUMNS * CELL, atlas_origin(PUZZLES.len()).1 + CELL)
}

pub(crate) struct Puzzle {
	pub key: &'static str,
	pub name: &'static str,
	pub hint: &'static str,
	pub goal: &'static str,
	pub extent: f32,
}

pub(crate) const PUZZLES: &[Puzzle] = &[
	Puzzle {
		key: "petal",
		name: "The First Petal",
		hint: "First Steps · Par 2",
		goal: "Reach the green flower.",
		extent: 4.1,
	},
	Puzzle {
		key: "roads",
		name: "Two Roads",
		hint: "First Steps · Par 4",
		goal: "Cross the guardians to both flowers.",
		extent: 4.1,
	},
	Puzzle {
		key: "helping",
		name: "A Helping Hand",
		hint: "First Steps · Par 4",
		goal: "Fill the green and orange flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "company",
		name: "Strange Company",
		hint: "First Steps · Par 6",
		goal: "Fill all three flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "narrows",
		name: "Thorn Narrows",
		hint: "First Steps · Par 6",
		goal: "Fill both flowers past the sentries.",
		extent: 4.85,
	},
	Puzzle {
		key: "morning",
		name: "Morning Dew",
		hint: "First Steps · Par 5",
		goal: "Fill both blue flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "moon-pass",
		name: "Moon Pass",
		hint: "First Steps · Par 5",
		goal: "Fill both flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "trading",
		name: "Trading Places",
		hint: "First Steps · Par 7",
		goal: "Fill all three lavender-pink flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "threads",
		name: "Loose Threads",
		hint: "First Steps · Par 4",
		goal: "Fill all three lanterns.",
		extent: 4.85,
	},
	Puzzle {
		key: "sisters",
		name: "Three Sisters",
		hint: "First Steps · Par 6",
		goal: "Fill the three flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "bond",
		name: "The Stronger Bond",
		hint: "First Steps · Par 7",
		goal: "Fill all three flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "night-garden",
		name: "The Night Garden",
		hint: "First Steps · Par 6",
		goal: "Fill all four lanterns.",
		extent: 5.15,
	},
	Puzzle {
		key: "sprout",
		name: "Sprout",
		hint: "Warm-ups · Par 2",
		goal: "Move to the flower.",
		extent: 4.1,
	},
	Puzzle {
		key: "stones",
		name: "Stepping Stones",
		hint: "Warm-ups · Par 2",
		goal: "Cross two steps in one move.",
		extent: 4.1,
	},
	Puzzle {
		key: "fork",
		name: "The Fork",
		hint: "Warm-ups · Par 3",
		goal: "Choose the path to the flower.",
		extent: 4.1,
	},
	Puzzle {
		key: "colors",
		name: "Two Colors",
		hint: "Warm-ups · Par 4",
		goal: "Match each tile to its flower.",
		extent: 4.1,
	},
	Puzzle {
		key: "bloom",
		name: "First Bloom",
		hint: "Beginner · Par 4",
		goal: "Match a tile to the center of each flower.",
		extent: 4.85,
	},
	Puzzle {
		key: "twin",
		name: "Twin Buds",
		hint: "Beginner · Par 5",
		goal: "Use a neighbor to help the double ring reach its flower.",
		extent: 4.85,
	},
	Puzzle {
		key: "brook",
		name: "Lantern Brook",
		hint: "Beginner · Par 6",
		goal: "Connect the lanterns with a chain of three tiles.",
		extent: 4.85,
	},
	Puzzle {
		key: "ford",
		name: "Heron Ford",
		hint: "Intermediate · Par 7",
		goal: "Cross the guardian’s path and match all three flowers.",
		extent: 4.85,
	},
	Puzzle {
		key: "fan",
		name: "Sun Fan",
		hint: "Intermediate · Par 8",
		goal: "Bring two helpers alongside the triple ring to reach its flower.",
		extent: 4.85,
	},
	Puzzle {
		key: "halo",
		name: "Star Halo",
		hint: "Intermediate · Par 9",
		goal: "Close a loop of four tiles around the star.",
		extent: 4.85,
	},
	Puzzle {
		key: "delta",
		name: "Lily Delta",
		hint: "Tricky · Par 16",
		goal: "Reach all four lilies around two fixed guardians.",
		extent: 4.87,
	},
	Puzzle {
		key: "bridge",
		name: "Moon Bridge",
		hint: "Tricky · Par 12",
		goal: "Connect the lanterns with a path of five tiles. A braid needs both colors.",
		extent: 4.82,
	},
	Puzzle {
		key: "loop",
		name: "Firefly Ring",
		hint: "Hard · Par 13",
		goal: "Link six tiles around the firefly. Match beads and avoid matching zags.",
		extent: 4.96,
	},
	Puzzle {
		key: "plume",
		name: "Peacock Court",
		hint: "Hard · Par 18",
		goal: "Fill the five feathers while the red rival moves.",
		extent: 5.03,
	},
	Puzzle {
		key: "crown",
		name: "Crown Ascent",
		hint: "Expert · 3 deals",
		goal: "Match all eight leaves by color as you climb the tree.",
		extent: 5.5,
	},
	Puzzle {
		key: "crossing",
		name: "Blue Crossing",
		hint: "One New Rule · Par 2",
		goal: "Cross the occupied site in one move.",
		extent: 4.85,
	},
	Puzzle {
		key: "beside",
		name: "Side by Side",
		hint: "One New Rule · Par 4",
		goal: "Help the double ring reach its flower.",
		extent: 4.85,
	},
	Puzzle {
		key: "exchange",
		name: "Change Places",
		hint: "One New Rule · Par 5",
		goal: "Swap neighbors to reach both goals.",
		extent: 4.85,
	},
	Puzzle {
		key: "thorn",
		name: "Thorn Path",
		hint: "One New Rule · Par 3",
		goal: "Reach the flower past the zigzag.",
		extent: 4.85,
	},
	Puzzle {
		key: "dew",
		name: "Dewdrop",
		hint: "One New Rule · Par 4",
		goal: "Reach both goals without losing the bead.",
		extent: 4.85,
	},
	Puzzle {
		key: "weave",
		name: "Woven Bridge",
		hint: "One New Rule · Par 5",
		goal: "Link both lanterns with a braid.",
		extent: 4.85,
	},
];

pub(crate) fn by_name(name: &str) -> Option<&'static Puzzle> {
	PUZZLES.iter().find(|p| p.name == name)
}

/// Require every search word, ignoring case, word order and extra whitespace.
pub(crate) fn search(query: &str) -> Vec<&'static Puzzle> {
	let query = query.to_lowercase();
	PUZZLES
		.iter()
		.filter(|p| {
			let name = p.name.to_lowercase();
			query.split_whitespace().all(|word| name.contains(word) || p.key.contains(word))
		})
		.collect()
}

/// Use the same marks for every board, including the root of Crown Ascent.
pub(crate) fn opening(g: &crate::game::Game) -> &'static str {
	use crate::puzzle::Goal;
	match g.board().name() {
		"Two Roads" | "Thorn Narrows" => "Start on +. Open flower centers accept any color.",
		"Strange Company" => "Start on +. Only your own tiles can help a double move.",
		"The Night Garden" => "Start on +. Each zag hits its own color at the left lantern.",
		"The Stronger Bond" => "Start on +. Only the top flower needs green.",
		"Loose Threads" => "Start on +. Three lavender-pink zags guard the middle lantern.",
		"Woven Bridge" => "Start on +. Match both braid colors on the same neighbor.",
		"Lantern Brook" => "Start on +. Each neighboring pair needs a shared color.",
		_ => match g.puzzle_goal() {
			Goal::Crown => "Place a tile on +, then tap it to move.",
			Goal::Bridge { .. } => "Start on +. Use every tile in one chain of checked links.",
			Goal::Loop => "Start on +. Each tile needs two checked links.",
		},
	}
}

/// A full hand and even a full link count can still miss the pattern.
/// Check the current board so Undo, retries and expired notices stay accurate.
pub(crate) fn missing_link(g: &crate::game::Game) -> Option<&'static str> {
	use crate::{game::Player, puzzle::Goal};
	if g.puzzle_goal() == Goal::Crown
		|| !g.bench(Player::One).is_empty()
		|| crate::puzzle::is_puzzle_win(g.status())
	{
		return None;
	}
	match g.puzzle_goal() {
		Goal::Bridge { ends } => {
			if ends.iter().any(|&end| !g.tile_at(end).is_some_and(|t| t.owner == Player::One)) {
				return Some("Place one end of the chain on each lantern.");
			}
			if g.board().name() == "Woven Bridge" {
				let [left, right] = ends;
				let top = *g.board().neighbors(left).first()?;
				return match (g.linked(left, top), g.linked(top, right)) {
					(true, false) => Some(
						"Right link missing. Match both blue and green in the braid. Try Undo.",
					),
					(false, true) => {
						Some("Left link missing. Match both blue and green in the braid. Try Undo.")
					}
					_ => None,
				};
			}
			let (links, total) = g.puzzle_progress();
			Some(if links < total {
				"Look for a gap. A check means both tiles score a match."
			} else {
				"Use every tile in one unbranched chain between the lanterns."
			})
		}
		Goal::Loop => Some("Link each tile to two others in one loop around the center."),
		Goal::Crown => None,
	}
}

/// On-board reminders stay short enough for the narrow objective line.
/// The second sentence is shown only by the player's Hint command.
pub(crate) fn guidance(name: &str) -> Option<(&'static str, &'static str)> {
	let puzzle = by_name(name)?;
	Some(match puzzle.key {
		"petal" => ("Count both steps.", "Work back two steps from the flower."),
		"roads" => ("Cross a guardian of your color.", "Count the guardian as the first step."),
		"helping" => ("A double needs one helper.", "Which tile can leave the + on its own?"),
		"company" => (
			"Survival and support differ.",
			"Try each blue double in the middle. Can orange leave?",
		),
		"narrows" => ("Zags hit their own color.", "Finish one crossing before starting the next."),
		"morning" => ("An unmatched bead adds pressure.", "Keep the blue and green beads apart."),
		"moon-pass" => {
			("One neighbor gives the crescent +1 defense.", "Count the blue zags on each guardian.")
		}
		"trading" => (
			"A plain single can start a swap.",
			"Which lavender-pink single can trade with the double?",
		),
		"threads" => (
			"A complete braid adds two defense.",
			"Move the double right. Which triple can match both its colors?",
		),
		"sisters" => ("A triple needs two neighbors.", "A full braid still counts as one helper."),
		"bond" => (
			"The braid can add two defense.",
			"Try blue on the right. Move the braid before adding orange.",
		),
		"night-garden" => (
			"Count the zags that match your tile.",
			"Which braid avoids the orange zags on the left?",
		),
		"sprout" => (puzzle.goal, "Place your tile on +, then tap it to move."),
		"stones" => (puzzle.goal, "The middle site counts as one step."),
		"fork" => (puzzle.goal, "Which branch ends next to the flower?"),
		"colors" => (puzzle.goal, "Clear the + for your second tile."),
		"crossing" => {
			("A matching tile counts as a step.", "Cross the tile and land on an empty site.")
		}
		"beside" => ("A double ring needs a helper.", "Move the single ring into place first."),
		"exchange" => {
			("A plain single can start a swap.", "Swap from a flower to move the double ring.")
		}
		"thorn" => ("Blue zigzags hit blue rings.", "Which path stays clear of the guardian?"),
		"dew" => ("An unmatched bead adds pressure.", "Two unmatched beads give two pressure."),
		"weave" => ("A braid needs both colors.", "Match blue and green on the same tile."),
		_ => return None,
	})
}

pub(crate) mod progression;

pub(crate) type Scores = std::collections::BTreeMap<String, usize>;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) struct Playlist {
	pub id: &'static str,
	pub title: &'static str,
	/// Topic cards have a learning objective. Other tracks group by difficulty.
	pub skill: Option<&'static str>,
	pub keys: &'static [&'static str],
}

pub(crate) const FIRST_STEPS: Playlist = Playlist {
	id: "first-steps",
	title: "First Steps",
	skill: Some("Learn to move, match and cross guarded paths"),
	keys: &[
		"petal",
		"roads",
		"helping",
		"company",
		"narrows",
		"morning",
		"moon-pass",
		"trading",
		"threads",
		"sisters",
		"bond",
		"night-garden",
	],
};

const WARM_UPS: Playlist = Playlist {
	id: "warm-ups",
	title: "Warm-ups",
	skill: Some("Move and match plain tiles"),
	keys: &["sprout", "stones", "fork", "colors", "bloom"],
};

/// To add a curated track, insert a row before the difficulty groups, e.g.
/// ```ignore
/// Playlist {
///     id: "helpers",
///     title: "Helping Hands",
///     skill: Some("Support a double ring"),
///     keys: &["beside", "twin"],
/// },
/// ```
/// Reuse stable board keys. The first board supplies the cover. Changing
/// playlist order requires no changes to the atlas, scores or navigation.
pub(crate) const PLAYLISTS: &[Playlist] = &[
	FIRST_STEPS,
	Playlist {
		id: "one-rule",
		title: "One New Rule",
		skill: Some("Try one new trick on each small board"),
		keys: &["crossing", "beside", "exchange", "thorn", "dew", "weave"],
	},
	WARM_UPS,
	Playlist { id: "beginner", title: "Beginner", skill: None, keys: &["bloom", "twin", "brook"] },
	Playlist {
		id: "intermediate",
		title: "Intermediate",
		skill: None,
		keys: &["ford", "fan", "halo"],
	},
	Playlist { id: "tricky", title: "Tricky", skill: None, keys: &["delta", "bridge"] },
	Playlist { id: "hard", title: "Hard", skill: None, keys: &["loop", "plume"] },
	Playlist { id: "expert", title: "Expert", skill: None, keys: &["crown"] },
];

impl Playlist {
	pub fn progress(self, scores: &Scores) -> usize {
		self.keys.iter().filter(|&&key| scores.contains_key(key)).count()
	}

	pub fn resume(&'static self, scores: &Scores) -> Choice {
		let key = self
			.keys
			.iter()
			.copied()
			.find(|&key| !scores.contains_key(key))
			.unwrap_or(self.keys[0]);
		Choice { key, playlist: Some(self) }
	}
}

/// Navigation remembers keys, never indices into the artwork or menu order.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) struct Choice {
	pub key: &'static str,
	pub playlist: Option<&'static Playlist>,
}

impl Default for Choice {
	fn default() -> Self {
		Self::featured(FIRST_STEPS.keys[0])
	}
}

impl Choice {
	pub fn featured(key: &'static str) -> Self {
		Self { key, playlist: None }
	}

	pub fn next(self) -> Option<Self> {
		let keys = self.playlist?.keys;
		let index = keys.iter().position(|&key| key == self.key)?;
		Some(Self { key: *keys.get(index + 1)?, ..self })
	}

	pub fn save(self) -> serde_json::Result<String> {
		serde_json::to_string(&(self.key, self.playlist.map(|p| p.id)))
	}

	pub fn restore(saved: &str) -> Option<Self> {
		let (key, id): (&str, Option<&str>) = serde_json::from_str(saved).ok()?;
		let key = PUZZLES.iter().find(|p| p.key == key)?.key;
		// Before the twelve-board course, First Steps held the five warm-ups.
		let id = if id == Some(FIRST_STEPS.id) && WARM_UPS.keys.contains(&key) {
			Some(WARM_UPS.id)
		} else {
			id
		};
		let playlist = PLAYLISTS.iter().find(|p| Some(p.id) == id && p.keys.contains(&key));
		Some(Self { key, playlist })
	}
}

pub(crate) fn index_of(key: &str) -> Option<usize> {
	PUZZLES.iter().position(|p| p.key == key)
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::HashSet;

	fn valid(keys: &[&str]) -> bool {
		let mut seen = HashSet::new();
		!keys.is_empty() && keys.iter().all(|&k| seen.insert(k) && index_of(k).is_some())
	}

	#[test]
	fn playlists_are_ordered_sets_of_registered_boards() {
		assert!(!valid(&["sprout", "sprout"]));
		assert!(!valid(&["sprout", "unknown"]));
		assert!(!valid(&[]));
		let mut ids = HashSet::new();
		for p in PLAYLISTS {
			assert!(ids.insert(p.id) && valid(p.keys), "{}", p.title);
		}
		let mut names = HashSet::new();
		let mut keys = HashSet::new();
		for puzzle in PUZZLES {
			assert!(names.insert(puzzle.name) && keys.insert(puzzle.key));
			assert!(PLAYLISTS.iter().any(|p| p.keys.contains(&puzzle.key)));
		}
		assert_eq!(PUZZLES.len(), 33);
		assert_eq!(PUZZLES.len() - 1 + crate::puzzle::crown::DEALS, 35);
	}

	#[test]
	fn search_finds_individual_boards_across_tracks() {
		assert_eq!(search(" BrOoK   lan ")[0].name, "Lantern Brook");
		assert_eq!(search("weave")[0].name, "Woven Bridge");
		assert_eq!(search("first bloom").len(), 1);
		assert_eq!(search("  ").len(), PUZZLES.len());
		assert!(search("Lantern Ascent").is_empty());
	}

	#[test]
	fn one_score_two_tracks_and_independent_next() -> serde_json::Result<()> {
		let mut scores: Scores = serde_json::from_str(r#"{"bloom":4,"crown":35}"#)?;
		let beginner = Choice::restore(r#"["bloom","beginner"]"#).unwrap_or_default();
		assert_eq!(beginner.next().map(|c| c.key), Some("twin"));
		assert_eq!(beginner.playlist.map(|p| p.progress(&scores)), Some(1));
		assert_eq!(WARM_UPS.progress(&scores), 1);
		assert_eq!(
			Choice::restore(r#"["bloom","first-steps"]"#).unwrap().playlist,
			Some(&WARM_UPS)
		);
		assert_eq!(FIRST_STEPS.progress(&scores), 0);
		assert_eq!(FIRST_STEPS.keys.len(), 12);
		let mut choice = FIRST_STEPS.resume(&scores);
		assert_eq!(choice.key, "petal");
		for &key in &FIRST_STEPS.keys[..FIRST_STEPS.keys.len() - 1] {
			assert_eq!(choice.key, key);
			assert_eq!(FIRST_STEPS.resume(&scores), choice);
			scores.insert(key.to_owned(), 4);
			choice = choice.next().unwrap_or_default();
			assert_eq!(Choice::restore(&choice.save()?), Some(choice));
		}
		assert_eq!(choice.key, "night-garden");
		assert_eq!(choice.next(), None);
		scores.insert(choice.key.to_owned(), 6);
		assert_eq!(FIRST_STEPS.progress(&scores), FIRST_STEPS.keys.len());
		assert_eq!(FIRST_STEPS.resume(&scores).key, "petal");
		assert_eq!(Choice::featured("bloom").next(), None);
		assert_eq!(Choice::restore(r#"["unknown","first-steps"]"#), None);
		assert_eq!(Choice::restore(r#"["crown","first-steps"]"#).and_then(Choice::next), None);
		Ok(())
	}

	#[test]
	fn woven_bridge_names_the_unlinked_end() -> Result<(), String> {
		use crate::game::{Action::*, TileColor};
		let mut spec = crate::puzzle::PuzzleSpec::load("weave")?;
		spec.hand[2].rings[2] = TileColor::Orange;
		for (first, second, side) in [(1, 2, "Right"), (2, 1, "Left")] {
			let mut g = spec.build_game()?;
			let place = Add { bench_index: 0, node: 0 };
			for action in
				[place, Move { from: 0, to: first }, place, Move { from: 0, to: second }, place]
			{
				assert_eq!(missing_link(&g), None);
				g.apply(action)?;
			}
			assert!(missing_link(&g).is_some_and(|hint| hint.starts_with(side)));
		}
		Ok(())
	}

	#[test]
	fn threads_names_the_guardian_color_in_every_palette() -> Result<(), String> {
		use crate::{
			game::TileColor,
			puzzle::PuzzleSpec,
			visual::{ring_text, RingPalette},
		};
		let g = PuzzleSpec::load("threads")?.build_game()?;
		for palette in RingPalette::ALL {
			assert!(ring_text(palette, opening(&g)).contains(palette.name(TileColor::LavenderPink)));
		}
		Ok(())
	}

	#[test]
	fn catalog_agrees_with_loader_and_atlas() -> Result<(), String> {
		use crate::puzzle::PuzzleSpec;
		let atlas = image::load_from_memory(include_bytes!("../assets/puzzle-atlas.png"))
			.map_err(|e| e.to_string())?;
		assert_eq!((atlas.width(), atlas.height()), atlas_size());
		assert!(atlas.width().max(atlas.height()) <= 4096);
		let mut covers = HashSet::new();
		let layout = crate::visual::ViewLayout::from_window(CELL as f32, CELL as f32);
		for (i, p) in PUZZLES.iter().enumerate() {
			let spec = PuzzleSpec::load(p.key)?;
			assert_eq!(spec.name, p.name);
			let game = spec.build_game()?;
			assert_eq!(game.board().name(), p.name);
			assert!(
				!crate::puzzle_view::art(&layout, &game, Default::default()).is_empty(),
				"{}",
				p.name
			);
			let (x, y) = atlas_origin(i);
			let cover = atlas.crop_imm(x, y, CELL, CELL).into_rgba8();
			assert_eq!(cover.get_pixel(CELL / 2, CELL / 2).0[3], 255, "{}", p.name);
			assert!(covers.insert(cover.into_raw()), "duplicate cover for {}", p.name);
			if let Some(par) = spec.par {
				if p.key != "crown" {
					assert!(p.hint.ends_with(&format!("Par {par}")), "{}", p.name);
				}
			}
		}
		Ok(())
	}
}
