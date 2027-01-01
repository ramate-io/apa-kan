//! Navigation is independent of move count, par and the puzzle's objective.
use super::{index_of, Choice, Playlist, Scores, PLAYLISTS, PUZZLES};
use rand::seq::SliceRandom;

// Preserve the v1 completion key used by playlists. For revised deals the
// first J7 win archives the old best separately (zero means no previous win).
fn revised(key: &str) -> bool {
	[
		"company",
		"narrows",
		"thorn",
		"morning",
		"dew",
		"moon-pass",
		"threads",
		"weave",
		"bond",
		"night-garden",
		"crown",
	]
	.contains(&key)
}

pub(crate) fn score_label(scores: &Scores, key: &str, moves: usize) -> String {
	if revised(key) {
		match scores.get(&format!("developed:{key}")) {
			None => return format!("Earlier rules  ·  {moves} moves"),
			Some(&old) if old > 0 => return format!("Best  ·  {moves} moves  ·  Earlier {old}"),
			_ => {}
		}
	}
	format!("Best solution  ·  {moves} moves")
}

pub(crate) fn update(scores: &mut Scores, key: &str, moves: usize) -> bool {
	if moves == 0 {
		return false;
	}
	let previous = scores.get(key).copied();
	if revised(key) && !scores.contains_key(&format!("developed:{key}")) {
		scores.insert(format!("developed:{key}"), previous.unwrap_or_default());
	} else if previous.is_some_and(|best| best <= moves) {
		return false;
	}
	scores.insert(key.to_owned(), moves);
	true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Advance {
	Next(Choice),
	StartShuffle,
	Draw,
}

impl Choice {
	/// Plan the win action at launch, before this run can change the best scores.
	pub(crate) fn after_win(self, scores: &Scores) -> Advance {
		let Some(track) = self.playlist else {
			let i = index_of(self.key).expect("catalog choice");
			return Advance::Next(Self::featured(PUZZLES[(i + 1) % PUZZLES.len()].key));
		};
		// Replay stays ordered. Starting partway through an unfinished track
		// circles back to any missing boards before offering shuffle.
		if track.progress(scores) == track.keys.len() {
			return self.next().map_or(Advance::StartShuffle, Advance::Next);
		}
		let i = track.keys.iter().position(|&k| k == self.key).expect("playlist choice");
		track.keys[i + 1..]
			.iter()
			.chain(&track.keys[..i])
			.find(|&&k| !scores.contains_key(k))
			.map_or(Advance::StartShuffle, |&key| Advance::Next(Self { key, ..self }))
	}
}

// Learning boards without a graded playlist belong to Intro. Shared boards
// (First Bloom) appear once, at their published difficulty.
pub(crate) fn levels() -> impl Iterator<Item = (&'static str, &'static str)> {
	std::iter::once(("intro", "Intro"))
		.chain(PLAYLISTS.iter().filter(|t| t.skill.is_none()).map(|t| (t.id, t.title)))
}

#[derive(Clone, Hash)]
pub(crate) struct Levels(std::collections::BTreeSet<String>);

impl Default for Levels {
	fn default() -> Self {
		Self(levels().map(|(id, _)| id.to_owned()).collect())
	}
}

impl Levels {
	pub fn restore(raw: &str) -> Option<Self> {
		let ids: Vec<String> = serde_json::from_str(raw).ok()?;
		Some(Self(ids.into_iter().filter(|id| levels().any(|(k, _)| k == id)).collect()))
	}

	pub fn save(&self) -> serde_json::Result<String> {
		serde_json::to_string(&self.0)
	}

	pub fn includes(&self, id: &str) -> bool {
		self.0.contains(id)
	}

	pub fn toggle(&mut self, id: &str) {
		if !self.0.remove(id) {
			self.0.insert(id.to_owned());
		}
	}

	pub fn toggle_all(&mut self) {
		if self.0.is_empty() {
			*self = Self::default();
		} else {
			self.0.clear();
		}
	}

	pub fn pool(&self) -> Vec<&'static str> {
		PUZZLES
			.iter()
			.map(|p| p.key)
			.filter(|key| {
				let id = PLAYLISTS
					.iter()
					.find(|t| t.skill.is_none() && t.keys.contains(key))
					.map_or("intro", |t| t.id);
				self.includes(id)
			})
			.collect()
	}
}

/// Two bags keep the single-board Expert playlist interesting without
/// giving Crown Ascent three times the weight in mixed pools.
#[derive(Clone, Hash)]
pub(crate) struct Shuffle {
	pool: Vec<&'static str>,
	boards: Vec<&'static str>,
	deals: Vec<usize>,
}

impl Shuffle {
	pub fn new(track: Option<&Playlist>, levels: &Levels) -> Option<Self> {
		let pool = track.map_or_else(|| levels.pool(), |t| t.keys.to_vec());
		(!pool.is_empty()).then_some(Self { pool, boards: vec![], deals: vec![] })
	}

	pub fn draw(
		&mut self,
		previous: Option<&'static str>,
		last_deal: Option<usize>,
	) -> (&'static str, usize) {
		let key = pick(&mut self.boards, self.pool.iter().copied(), previous);
		let deal = if key == "crown" {
			pick(&mut self.deals, 0..crate::puzzle::crown::DEALS, last_deal)
		} else {
			0
		};
		(key, deal)
	}
}

fn pick<T: Copy + PartialEq>(
	bag: &mut Vec<T>,
	pool: impl Iterator<Item = T>,
	last: Option<T>,
) -> T {
	if bag.is_empty() {
		bag.extend(pool);
		bag.shuffle(&mut rand::thread_rng());
	}
	let end = bag.len() - 1;
	if end > 0 && bag.last().copied() == last {
		bag.swap(0, end);
	}
	bag.pop().expect("nonempty shuffle pool")
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::puzzle_catalog::FIRST_STEPS;

	#[test]
	fn revised_boards_keep_old_completion_and_start_a_separate_best(
	) -> Result<(), serde_json::Error> {
		let mut scores: Scores = serde_json::from_str(r#"{"threads":4,"bloom":4}"#)?;
		assert!(score_label(&scores, "threads", 4).contains("Earlier rules"));
		assert!(!update(&mut scores, "bloom", 7));
		assert!(update(&mut scores, "threads", 6));
		let mut scores: Scores = serde_json::from_str(&serde_json::to_string(&scores)?)?;
		assert_eq!(scores["developed:threads"], 4);
		assert_eq!(scores["threads"], 6);
		assert!(!update(&mut scores, "threads", 7));
		assert!(update(&mut scores, "threads", 5));
		assert!(score_label(&scores, "threads", 5).contains("Earlier 4"));
		Ok(())
	}

	#[test]
	fn standalone_wraps_and_tracks_fill_gaps_then_unlock() {
		let mut scores = Scores::new();
		for (i, board) in PUZZLES.iter().enumerate() {
			assert_eq!(
				Choice::featured(board.key).after_win(&scores),
				Advance::Next(Choice::featured(PUZZLES[(i + 1) % PUZZLES.len()].key))
			);
		}
		let end = Choice { key: "night-garden", playlist: Some(&FIRST_STEPS) };
		let first = FIRST_STEPS.resume(&scores);
		assert_eq!(end.after_win(&scores), Advance::Next(first));
		for key in FIRST_STEPS.keys {
			scores.insert(key.to_string(), 99);
		}
		scores.remove(first.key);
		assert_eq!(first.after_win(&scores), Advance::StartShuffle);
		scores.insert(first.key.to_owned(), 99);
		assert_eq!(first.after_win(&scores), Advance::Next(first.next().unwrap()));
		assert_eq!(end.after_win(&scores), Advance::StartShuffle);
	}

	#[test]
	fn difficulty_filters_partition_catalog_and_persist() {
		let mut levels = Levels::default();
		assert_eq!(levels.pool().len(), PUZZLES.len());
		levels.toggle_all();
		assert!(Shuffle::new(None, &levels).is_none());
		let mut boards = vec![];
		for (id, _) in super::levels() {
			levels.toggle(id);
			let pool = Levels::restore(&levels.save().unwrap()).unwrap().pool();
			assert!(!pool.is_empty());
			if id == "beginner" {
				assert_eq!(pool, ["bloom", "twin", "brook"]);
			}
			boards.extend(pool);
			levels.toggle(id);
		}
		boards.sort();
		boards.dedup();
		assert_eq!(boards.len(), PUZZLES.len());
	}

	#[test]
	fn shuffled_rounds_exhaust_scope_and_avoid_boundary_repeats() {
		let mut levels = Levels::default();
		levels.toggle_all();
		levels.toggle("expert");
		for track in std::iter::once(None).chain(PLAYLISTS.iter().map(Some)) {
			let mut shuffle = Shuffle::new(track, &levels).unwrap();
			let pool = track.map_or(&["crown"][..], |t| t.keys);
			let mut prev = (pool[0], 0);
			for _ in 0..4 {
				let mut seen = std::collections::BTreeSet::new();
				let count = if pool.len() == 1 { crate::puzzle::crown::DEALS } else { pool.len() };
				for _ in 0..count {
					let next = shuffle.draw(Some(prev.0), Some(prev.1));
					assert_ne!(next, prev);
					assert!(pool.contains(&next.0));
					assert!(seen.insert(next));
					prev = next;
				}
			}
		}
	}
}
