//! Navigation over the existing shell. Only the first unsolved step is saved,
//! never a board, selection, opponent, account or match configuration.
use crate::route::Route;
use crate::tutorial::{Action, Basic, Course};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const BASICS_VERSION: u8 = 3;
const KEY: &str = "ododo.tutorial.v1";

#[derive(Default, Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Status {
	#[default]
	Never,
	InProgress(usize),
	Skipped,
	Completed,
}

#[derive(Clone, Default, Hash, Serialize, Deserialize)]
#[serde(default)]
struct Progress {
	welcome: bool,
	#[serde(default = "original_basics_len")]
	basics_len: usize,
	basics_version: u8,
	basics: Status,
	puzzle: Status,
	duel: Status,
	tactics: Status,
	// A second run has a checkpoint without losing the completion.
	#[serde(skip_serializing_if = "BTreeMap::is_empty")]
	replays: BTreeMap<Course, usize>,
}

fn original_basics_len() -> usize {
	6
}

impl Progress {
	fn get(&self, course: Course) -> Status {
		match course {
			Course::Basics => self.basics,
			Course::Puzzle => self.puzzle,
			Course::Duel => self.duel,
			Course::Tactics => self.tactics,
		}
	}

	fn read(json: Option<&str>) -> Self {
		let mut progress: Self =
			json.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
		// The first two releases used the length (absent for six lessons)
		// as a format tag. Map both active and replay checkpoints by topic.
		if progress.basics_version == 0 && matches!(progress.basics_len, 6 | 12) {
			use Basic::*;
			let old: &[Basic] = match progress.basics_len {
				6 => &[Marks, Join, Capture, Walk, Helper, Swap],
				12 => &[
					Marks, Owner, Match, Join, Capture, Walk, Helper, Tie, Pair, Route, Swap, Chain,
				],
				_ => unreachable!(),
			};
			let migrate = |step: &mut usize| {
				*step = old.get(*step).map_or(0, |s| s.index());
			};
			if let Status::InProgress(i) = &mut progress.basics {
				migrate(i);
			}
			if let Some(i) = progress.replays.get_mut(&Course::Basics) {
				migrate(i);
			}
		}
		progress.basics_version = BASICS_VERSION;
		progress.basics_len = Course::Basics.len();
		progress
	}
}

#[cfg(not(target_arch = "wasm32"))]
fn path() -> Option<std::path::PathBuf> {
	let dir = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| {
		std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
	})?;
	Some(dir.join("apa-kan").join(KEY))
}

#[derive(Clone, Copy, Default, Debug, Hash, PartialEq, Eq)]
pub(super) enum Screen {
	#[default]
	Closed,
	Welcome,
	Chooser,
	Help,
	Lesson(Course, usize),
}

#[derive(Clone, Default, Hash)]
pub(super) struct Flow {
	pub(super) screen: Screen,
	pub(super) focus: Option<Action>,
	caller: Screen,
	solved: bool,
	progress: Progress,
	// A default shell, e.g. in tests, is entirely in memory.
	persist: bool,
}

impl Flow {
	pub(super) fn load() -> Self {
		#[cfg(target_arch = "wasm32")]
		let raw = crate::identity::local_get(KEY);
		#[cfg(not(target_arch = "wasm32"))]
		let raw = path().and_then(|p| std::fs::read_to_string(p).ok());
		Self { progress: Progress::read(raw.as_deref()), persist: true, ..Self::default() }
	}

	fn save(&self) {
		if !self.persist {
			return;
		}
		let Ok(json) = serde_json::to_string(&self.progress) else { return };
		#[cfg(target_arch = "wasm32")]
		crate::identity::local_set(KEY, Some(&json));
		#[cfg(not(target_arch = "wasm32"))]
		if let Some(path) = path() {
			if let Some(dir) = path.parent() {
				let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, json));
			}
		}
	}

	fn record(&mut self, course: Course, status: Status) {
		let slot = match course {
			Course::Basics => &mut self.progress.basics,
			Course::Puzzle => &mut self.progress.puzzle,
			Course::Duel => &mut self.progress.duel,
			Course::Tactics => &mut self.progress.tactics,
		};
		if *slot == Status::Completed {
			match status {
				Status::InProgress(i) if i > 0 => {
					self.progress.replays.insert(course, i);
				}
				Status::Completed => {
					self.progress.replays.remove(&course);
				}
				_ => return,
			}
			self.save();
		} else if *slot != status {
			*slot = status;
			self.save();
		}
	}

	pub(super) fn complete(&self, course: Course) -> bool {
		self.progress.get(course) == Status::Completed
	}

	pub(super) fn resume(&self, course: Course) -> Option<usize> {
		match self.progress.get(course) {
			Status::InProgress(i) => Some(if i < course.len() { i } else { 0 }),
			Status::Completed => {
				self.progress.replays.get(&course).copied().filter(|i| *i < course.len())
			}
			_ => None,
		}
	}

	fn show(&mut self, screen: Screen) {
		self.screen = screen;
		self.focus = None;
		self.solved = false;
	}

	/// Called only for menu navigation, after explicit play and invite handling.
	pub(super) fn enter(&mut self, route: &Route) {
		// A browser hash replacement can echo the same entry on the next frame.
		if matches!(
			(route, self.screen),
			(Route::Home, Screen::Welcome)
				| (Route::Puzzles, Screen::Lesson(Course::Puzzle, _))
				| (Route::HeadToHead, Screen::Lesson(Course::Duel, _))
		) {
			return;
		}
		self.exit();
		match route {
			Route::Home if !self.progress.welcome => {
				self.progress.welcome = true;
				self.save();
				self.show(Screen::Welcome);
			}
			Route::Puzzles if self.progress.puzzle == Status::Never => self.start(Course::Puzzle),
			Route::HeadToHead if self.progress.duel == Status::Never => self.start(Course::Duel),
			_ => {}
		}
	}

	pub(super) fn help(&mut self) {
		self.show(Screen::Help);
	}

	pub(super) fn choose(&mut self) {
		self.show(Screen::Chooser);
	}

	pub(super) fn start(&mut self, course: Course) {
		self.begin(course, self.resume(course).unwrap_or_default());
	}

	pub(super) fn replay(&mut self, course: Course) {
		self.begin(course, 0);
	}

	fn begin(&mut self, course: Course, step: usize) {
		if matches!(self.screen, Screen::Lesson(..)) {
			return;
		}
		self.caller = self.screen;
		if self.resume(course).is_none() {
			self.record(course, Status::InProgress(0));
		}
		self.show(Screen::Lesson(course, step));
	}

	pub(super) fn solved(&mut self) {
		let Screen::Lesson(course, step) = self.screen else { return };
		self.solved = true;
		if step + 1 == course.len() {
			self.record(course, Status::Completed);
		} else if self.resume(course).unwrap_or_default() <= step {
			self.record(course, Status::InProgress(step + 1));
		}
	}

	pub(super) fn retry(&mut self) {
		self.show(self.screen);
	}

	pub(super) fn back(&mut self) {
		match self.screen {
			Screen::Lesson(_, 0) => self.show(self.caller),
			Screen::Lesson(course, step) => self.show(Screen::Lesson(course, step - 1)),
			_ => self.exit(),
		}
	}

	pub(super) fn exit(&mut self) {
		self.caller = Screen::Closed;
		self.show(Screen::Closed);
	}

	/// A destination changes only the shell menu. Returning to a lobby never
	/// restarts a game or performs the automatic offer a second time.
	fn leave(&mut self, course: Course) -> Option<Route> {
		self.exit();
		match course {
			Course::Basics | Course::Tactics => {
				self.choose();
				None
			}
			Course::Puzzle => Some(Route::Puzzles),
			Course::Duel => Some(Route::HeadToHead),
		}
	}

	pub(super) fn skip(&mut self) -> Option<Route> {
		match self.screen {
			Screen::Lesson(course, _) => {
				if self.resume(course) == Some(0) {
					self.record(course, Status::Skipped);
				}
				self.leave(course)
			}
			Screen::Welcome | Screen::Chooser => {
				if !self.progress.welcome {
					self.progress.welcome = true;
					self.save();
				}
				self.exit();
				Some(Route::Home)
			}
			Screen::Help | Screen::Closed => {
				self.exit();
				None
			}
		}
	}

	pub(super) fn next(&mut self) -> Option<Route> {
		let Screen::Lesson(course, step) = self.screen else { return None };
		if !self.solved {
			return None;
		}
		if step + 1 == course.len() {
			return self.leave(course);
		}
		self.show(Screen::Lesson(course, step + 1));
		None
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use Course::*;
	use Screen::*;

	fn finish(flow: &mut Flow, course: Course) -> Option<Route> {
		let mut destination = None;
		for i in 0..course.len() {
			assert_eq!(flow.screen, Lesson(course, i));
			assert!(!flow.complete(course));
			flow.solved();
			assert_eq!(flow.complete(course), i + 1 == course.len());
			destination = flow.next();
		}
		destination
	}

	#[test]
	fn welcome_to_either_mode_then_the_other_menu() {
		for (first, first_page, second, second_page) in [
			(Puzzle, Route::Puzzles, Duel, Route::HeadToHead),
			(Duel, Route::HeadToHead, Puzzle, Route::Puzzles),
		] {
			let mut flow = Flow::default();
			flow.enter(&Route::Home);
			assert_eq!(flow.screen, Welcome);
			flow.start(Basics);
			assert_eq!(finish(&mut flow, Basics), None);
			assert_eq!(flow.screen, Chooser);
			flow.start(first);
			assert_eq!(finish(&mut flow, first), Some(first_page.clone()));
			flow.enter(&first_page);
			assert_eq!(flow.screen, Closed);
			flow.enter(&second_page);
			assert_eq!(finish(&mut flow, second), Some(second_page.clone()));
			flow.enter(&second_page);
			assert_eq!(flow.screen, Closed);
		}
	}

	#[test]
	fn dismissals_do_not_spend_other_offers_even_without_storage() {
		for via in [Welcome, Chooser, Lesson(Basics, 0)] {
			let mut flow = Flow::default();
			flow.enter(&Route::Home);
			match via {
				Chooser => flow.choose(),
				Lesson(..) => {
					flow.start(Basics);
					assert_eq!(flow.skip(), None);
					assert_eq!(flow.screen, Chooser);
					assert_eq!(flow.progress.basics, Status::Skipped);
				}
				_ => {}
			}
			assert_eq!(flow.skip(), Some(Route::Home));
			flow.enter(&Route::Home);
			assert_eq!(flow.screen, Closed);
			for (route, course) in [(Route::Puzzles, Puzzle), (Route::HeadToHead, Duel)] {
				flow.enter(&route);
				assert_eq!(flow.screen, Lesson(course, 0));
				assert_eq!(flow.skip(), Some(route.clone()));
				assert_eq!(flow.progress.get(course), Status::Skipped);
				flow.enter(&route);
				assert_eq!(flow.screen, Closed);
			}
		}
	}

	#[test]
	fn chooser_offer_survives_an_early_skip_and_an_echoed_menu_route() {
		for placed in [false, true] {
			let mut flow = Flow::default();
			flow.enter(&Route::Home);
			flow.choose();
			flow.start(Puzzle);
			if placed {
				flow.solved();
				flow.next();
				assert_eq!(flow.screen, Lesson(Puzzle, 1));
			}
			assert_eq!(flow.skip(), Some(Route::Puzzles));
			flow.enter(&Route::Puzzles);
			assert_eq!(flow.screen, Closed);
			flow.help();
			flow.start(Puzzle);
			assert_eq!(flow.screen, Lesson(Puzzle, usize::from(placed)));
			flow.exit();
			flow.enter(&Route::HeadToHead);
			flow.enter(&Route::HeadToHead);
			assert_eq!(flow.screen, Lesson(Duel, 0));
		}
	}

	#[test]
	fn in_progress_is_voluntary_and_completed_replay_is_monotonic() -> serde_json::Result<()> {
		for (route, course) in [(Route::Puzzles, Puzzle), (Route::HeadToHead, Duel)] {
			let mut flow = Flow::default();
			flow.enter(&route);
			flow.solved();
			let saved = serde_json::to_string(&flow.progress)?;
			let mut flow = Flow { progress: Progress::read(Some(&saved)), ..Flow::default() };
			flow.enter(&route);
			assert_eq!(flow.screen, Closed);
			flow.help();
			flow.start(course);
			assert_eq!(flow.screen, Lesson(course, 1));
			flow.back();
			flow.solved();
			flow.retry();
			assert_eq!(flow.next(), None);
			assert_eq!(flow.screen, Lesson(course, 0));
			finish(&mut flow, course);
			flow.help();
			flow.start(course);
			assert_eq!(flow.screen, Lesson(course, 0));
			flow.solved();
			flow.skip();
			assert!(flow.complete(course));
			assert!(!flow.progress.welcome);
		}
		Ok(())
	}

	#[test]
	fn back_returns_to_caller_and_exit_keeps_progress() {
		let mut flow = Flow::default();
		flow.enter(&Route::Home);
		flow.start(Basics);
		flow.start(Basics);
		flow.back();
		assert_eq!(flow.screen, Welcome);
		flow.choose();
		flow.start(Puzzle);
		flow.back();
		assert_eq!(flow.screen, Chooser);
		flow.exit();
		flow.enter(&Route::HeadToHead);
		flow.back();
		assert_eq!(flow.screen, Closed);
		flow.help();
		flow.start(Basics);
		flow.back();
		assert_eq!(flow.screen, Help);
		flow.start(Basics);
		flow.solved();
		flow.exit();
		assert_eq!(flow.screen, Closed);
		assert_eq!(flow.resume(Basics), Some(1));
	}

	#[test]
	fn old_basics_checkpoints_follow_the_same_exercise_once() -> serde_json::Result<()> {
		use crate::tutorial::{
			Basic::{Capture, Helper, Join, Marks, Swap, Walk},
			Practice,
		};
		for (old, exercise) in [Marks, Join, Capture, Walk, Helper, Swap].into_iter().enumerate() {
			let legacy = serde_json::json!({
				"welcome": true,
				"basics": {"in_progress":old},
				"puzzle": "completed",
				"duel": "skipped"
			});
			let progress = Progress::read(Some(&legacy.to_string()));
			let saved = serde_json::to_string(&progress)?;
			let mut flow = Flow { progress: Progress::read(Some(&saved)), ..Flow::default() };
			flow.enter(&Route::Home);
			assert_eq!(flow.screen, Closed);
			let resumed = flow.resume(Basics).map(|step| Practice::new(Basics, step));
			assert_eq!(resumed.and_then(|p| p.basic()), Some(exercise));
			assert!(flow.complete(Puzzle));
			assert_eq!(flow.progress.duel, Status::Skipped);
		}
		Ok(())
	}

	#[test]
	fn both_old_formats_resume_replays_without_erasing_completion() -> serde_json::Result<()> {
		use Basic::*;
		let six: &[Basic] = &[Marks, Join, Capture, Walk, Helper, Swap];
		let twelve: &[Basic] =
			&[Marks, Owner, Match, Join, Capture, Walk, Helper, Tie, Pair, Route, Swap, Chain];
		for steps in [six, twelve] {
			for (i, exercise) in steps.iter().enumerate() {
				for status in [Status::InProgress(i), Status::Completed, Status::Skipped] {
					let legacy = serde_json::json!({
						"basics_len":steps.len(), "basics":status,
						"replays":{"Basics":i,"Duel":1}
					});
					let migrated = Progress::read(Some(&legacy.to_string()));
					let saved = serde_json::to_string(&migrated)?;
					let flow = Flow { progress: Progress::read(Some(&saved)), ..Flow::default() };
					assert_eq!(flow.progress.basics_version, BASICS_VERSION);
					assert_eq!(flow.complete(Basics), status == Status::Completed);
					assert_eq!(flow.progress.replays.get(&Duel), Some(&1));
					if status == Status::Skipped {
						assert_eq!(flow.progress.basics, Status::Skipped);
						assert_eq!(flow.resume(Basics), None);
					} else {
						assert_eq!(flow.resume(Basics), Some(exercise.index()));
					}
				}
			}
		}
		Ok(())
	}

	#[test]
	fn replay_preserves_the_furthest_checkpoint_and_completion() -> serde_json::Result<()> {
		for course in [Basics, Puzzle, Duel, Tactics] {
			let mut flow = Flow::default();
			flow.help();
			flow.start(course);
			for completed in [false, true] {
				flow.solved();
				flow.exit();
				flow.help();
				flow.replay(course);
				assert_eq!(flow.screen, Lesson(course, 0));
				flow.skip();
				let saved = serde_json::to_string(&flow.progress)?;
				flow = Flow { progress: Progress::read(Some(&saved)), ..Flow::default() };
				flow.help();
				flow.start(course);
				assert_eq!(flow.screen, Lesson(course, 1));
				assert_eq!(flow.complete(course), completed);
				for _ in 1..course.len() {
					flow.solved();
					flow.next();
				}
				assert!(flow.complete(course));
				assert_eq!(flow.resume(course), None);
				flow.help();
				flow.start(course);
				assert_eq!(flow.screen, Lesson(course, 0));
			}
		}
		Ok(())
	}

	#[test]
	fn invalid_save_or_step_cannot_create_a_completion() {
		for raw in [None, Some("corrupt"), Some(r#"{"puzzle":{"in_progress":27}}"#)] {
			let mut flow = Flow { progress: Progress::read(raw), ..Flow::default() };
			flow.help();
			flow.start(Puzzle);
			assert_eq!(flow.screen, Lesson(Puzzle, 0));
			assert!(!flow.complete(Puzzle));
		}
	}
}
