//! No game state belongs to a control tip. Only the learned controls and
//! opt-out survive a visit. The input guard lasts through pointer release.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Topic {
	Zoom,
	Pan,
	Fit,
	Inspect,
	Swipe,
	Undo,
	Focus,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Learned {
	pub hidden: bool,
	pub seen: BTreeSet<Topic>,
}

impl Learned {
	pub fn read(raw: Option<&str>) -> Self {
		raw.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
	}

	pub fn offer(&self, board: &Board) -> Option<Topic> {
		use Topic::*;
		if self.hidden || !board.solo || board.timed || board.hold || !board.safe {
			return None;
		}
		[
			(board.cropped, Pan),
			(board.large, Zoom),
			(board.overflow, Swipe),
			(board.unfamiliar, Inspect),
		]
		.into_iter()
		.find_map(|(useful, topic)| (useful && !self.seen.contains(&topic)).then_some(topic))
	}
}

#[derive(Default)]
pub(crate) struct Board {
	pub solo: bool,
	pub timed: bool,
	pub hold: bool,
	pub safe: bool,
	pub cropped: bool,
	pub large: bool,
	pub overflow: bool,
	pub unfamiliar: bool,
}

#[derive(Default)]
pub(crate) struct Guard {
	pinched: bool,
	consuming: bool,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) enum Input {
	#[default]
	Open,
	Pinch,
	Blocked,
}

impl Guard {
	pub fn consume(&mut self) {
		self.consuming = true;
	}

	/// Include releases in the contact count. A render frame may contain
	/// both the second finger's press and the first finger's release.
	pub fn frame(&mut self, contacts: usize, cancelled: bool, held: bool) -> Input {
		self.pinched |= contacts > 1;
		self.consuming |= cancelled;
		if !held && contacts == 0 && !cancelled {
			self.pinched = false;
			self.consuming = false;
		}
		if self.consuming {
			Input::Blocked
		} else if self.pinched {
			Input::Pinch
		} else {
			Input::Open
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn camera_only_until_the_last_finger_lifts() {
		let mut guard = Guard::default();
		assert_eq!(guard.frame(1, false, false), Input::Open);
		assert_eq!(guard.frame(2, false, false), Input::Pinch);
		assert_eq!(guard.frame(1, false, false), Input::Pinch);
		assert_eq!(guard.frame(0, false, true), Input::Pinch);
		assert_eq!(guard.frame(0, false, false), Input::Open);
		guard.consume();
		assert_eq!(guard.frame(2, false, false), Input::Blocked);
		assert_eq!(guard.frame(1, true, false), Input::Blocked);
		assert_eq!(guard.frame(0, false, true), Input::Blocked);
		assert_eq!(guard.frame(0, false, false), Input::Open);
		assert_eq!(guard.frame(1, true, false), Input::Blocked);
	}

	#[test]
	fn automatic_cards_respect_holds_clocks_and_other_ui() {
		let learned = Learned::default();
		let mut board = Board { large: true, solo: true, safe: true, ..Board::default() };
		assert_eq!(learned.offer(&board), Some(Topic::Zoom));
		board.hold = true;
		assert_eq!(learned.offer(&board), None);
		board.hold = false;
		board.timed = true;
		assert_eq!(learned.offer(&board), None);
		board.solo = false;
		board.timed = false;
		assert_eq!(learned.offer(&board), None);
		board.solo = true;
		board.safe = false;
		assert_eq!(learned.offer(&board), None);
	}

	#[test]
	fn mastery_survives_reload_and_denied_storage_only_loses_it_on_restart() {
		let board =
			Board { solo: true, safe: true, large: true, overflow: true, ..Board::default() };
		let mut learned = Learned::read(None);
		learned.seen.insert(Topic::Zoom);
		assert_eq!(learned.offer(&board), Some(Topic::Swipe));
		learned.hidden = true;
		assert_eq!(learned.offer(&board), None);
		let saved = serde_json::to_string(&learned).ok();
		assert_eq!(Learned::read(saved.as_deref()), learned);
		assert_eq!(Learned::read(Some("invalid")).offer(&board), Some(Topic::Zoom));
	}
}
