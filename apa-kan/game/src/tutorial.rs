//! Local, disposable practice. None of these positions are attached to a live match.
use crate::game::Tile;

#[derive(
	Clone, Copy, Hash, PartialEq, Eq, Debug, Ord, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub(crate) enum Course {
	Basics,
	Puzzle,
	Duel,
	Tactics,
}
impl Course {
	pub(crate) fn len(self) -> usize {
		match self {
			Self::Basics => basics::STEPS.len(),
			Self::Puzzle => 2,
			Self::Duel => 3,
			Self::Tactics => 5,
		}
	}
}
#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub(crate) enum Action {
	Help,
	Choose,
	FirstSteps,
	Start(Course),
	Replay(Course),
	Skip,
	Exit,
	Back,
	Next,
	Retry,
	Hint,
	Answer(u8),
	Hand(u8),
	Site(u8),
	Reply,
	Inspect,
	Close,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Lesson {
	pub title: &'static str,
	pub task: &'static str,
	pub hint: &'static str,
	pub success: &'static str,
	pub sites: Vec<(f32, f32)>, // normalized x,y in [0,1], origin top left
	pub edges: Vec<(u8, u8)>,
	pub flowers: Vec<crate::game::CrownSlot>,
	pub pieces: Vec<(u8, Tile)>,
	pub hand: Vec<Tile>,
	pub gold: Vec<u8>,
	pub outline: Vec<u8>,
	pub path: Vec<u8>,
}
#[derive(Clone, Debug)]
pub(crate) struct Practice {
	pub course: Course,
	pub step: usize,
	pub lesson: Lesson,
	pub selected: Option<Action>,
	pub solved: bool,
	pub hint: bool,
	pub feedback: &'static str,
	pub inspect: Option<Tile>,
	pub phase: u8,
	pub contact: Option<basics::Contact>,
	// Keep the engine's return window and support checks between hops.
	chain: Option<Box<crate::game::Game>>,
	pub chain_moves: u8,
}

mod basics;
pub(crate) use basics::Basic;
mod duel;
mod puzzle;
mod tactics;

impl Practice {
	pub fn basic(&self) -> Option<Basic> {
		(self.course == Course::Basics).then(|| basics::STEPS[self.step])
	}

	pub fn offers_first_steps(&self) -> bool {
		self.solved && self.basic() == Some(Basic::Owner)
	}

	pub fn new(course: Course, step: usize) -> Self {
		let lesson = match course {
			Course::Basics => basics::lesson(step),
			Course::Puzzle => puzzle::lesson(step),
			Course::Tactics => tactics::lesson(step),
			Course::Duel => duel::lesson(step),
		};
		Self {
			course,
			step,
			lesson,
			selected: None,
			solved: false,
			hint: false,
			feedback: "",
			inspect: None,
			phase: 0,
			contact: None,
			chain: None,
			chain_moves: 0,
		}
	}
	fn solve(&mut self) {
		self.selected = None;
		self.hint = false;
		self.feedback = "";
		self.phase = 0;
		self.solved = true;
	}
	pub fn input(&mut self, a: Action) {
		if a == Action::Close {
			self.inspect = None;
			return;
		}
		if self.solved || self.inspect.is_some() {
			return;
		}
		if a == Action::Inspect {
			self.inspect = match self.selected {
				Some(Action::Hand(i)) => self.lesson.hand.get(i as usize).copied(),
				Some(Action::Site(i)) => {
					self.lesson.pieces.iter().find(|(id, _)| *id == i).map(|(_, t)| *t)
				}
				_ => None,
			};
			return;
		}
		if a == Action::Hint {
			self.hint = !self.hint || !self.feedback.is_empty();
			self.feedback = "";
			return;
		}
		if self.phase == 1 && a != Action::Next {
			return;
		}
		self.feedback = "";
		match self.course {
			Course::Basics => basics::play(self, a),
			Course::Puzzle => puzzle::play(self, a),
			Course::Tactics => tactics::play(self, a),
			Course::Duel => duel::play(self, a),
		}
	}
}
