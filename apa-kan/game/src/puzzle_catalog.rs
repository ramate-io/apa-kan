//! One order for the menu, saved scores and illustrated atlas.
pub(crate) struct Puzzle {
	pub key: &'static str,
	pub name: &'static str,
	pub hint: &'static str,
	pub goal: &'static str,
	pub extent: f32,
}

pub(crate) const PUZZLES: [Puzzle; 11] = [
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
];

pub(crate) fn by_name(name: &str) -> Option<&'static Puzzle> {
	PUZZLES.iter().find(|p| p.name == name)
}
