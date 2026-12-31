//! Puzzle actions share the match header's typography and rosette.
//! The overflow row replaces the toolbar so it never covers a site.
use super::*;
use crate::puzzle_catalog::{index_of, progression::Advance, Playlist, PUZZLES};
use desk::{INK, PAPER, RULE, TEAL};
use web_time::Instant;
use PuzzleBtn::*;

/// A win has a short, uninterrupted reveal. Dismissing the prompt keeps the
/// same solved position available until Retry, Undo or a new match.
#[derive(Default)]
pub(super) enum Completion {
	#[default]
	Playing,
	Waiting(Instant),
	Open,
	Dismissed,
}

impl Completion {
	pub(super) fn update(&mut self, won: bool, available: bool) {
		match *self {
			_ if !won => *self = Self::Playing,
			Self::Playing => *self = Self::Waiting(Instant::now()),
			Self::Waiting(start) if available && start.elapsed() >= Duration::from_secs(1) => {
				*self = Self::Open;
			}
			_ => {}
		}
	}

	pub(super) fn open(&self) -> bool {
		matches!(self, Self::Open)
	}
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) struct PuzzleHudRoot {
	pub won: bool,
	pub over: bool,
	pub next: Option<Advance>,
	pub modal: bool,
	pub hint: bool,
	pub playlist: Option<&'static Playlist>,
	pub deal: bool,
	pub more: bool,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum PuzzleBtn {
	Tips,
	Home,
	Next,
	Dismiss,
	Hint,
	Recenter,
	Undo,
	Deal,
	Retry,
	GiveUp,
	More,
}

impl PuzzleHudRoot {
	fn actions(self, narrow: bool) -> Vec<(PuzzleBtn, &'static str)> {
		let mut actions = Vec::new();
		if self.more {
			if narrow && !self.over {
				actions.push((Retry, "Retry"));
			}
			if self.deal {
				actions.push((Deal, "Next deal"));
			}
			if narrow && (self.hint || self.over) {
				actions.push((Tips, "Help"));
			}
			if !self.over {
				actions.push((GiveUp, "Give up"));
			}
			actions.push((More, "Close"));
			return actions;
		}
		actions.push((Home, if self.playlist.is_some() { "Playlist" } else { "Puzzles" }));
		if !narrow || !self.won {
			actions.push((Undo, "Undo"));
		}
		if !narrow || self.over {
			actions.push((Retry, "Retry"));
		}
		if !narrow || !self.over {
			actions.push((Recenter, if narrow { "Fit" } else { "Recenter" }));
		}
		if self.hint && !self.over {
			actions.push((Hint, "Hint"));
		}
		if !narrow || (!self.hint && !self.over) {
			actions.push((Tips, "Help"));
		}
		if narrow || self.deal || !self.over {
			actions.push((More, "•••"));
		}
		actions
	}

	pub(super) fn draw(self, c: &mut Commands, f: &UiFont, w: f32, h: f32) {
		if let Some(next) = self.next.filter(|_| self.modal) {
			self.dialog(c, f, w, h, next);
			return;
		}
		let narrow = w < 765.;
		let small = w < 360.;
		let pad = if narrow { 12. } else { 22. };
		let brand = w >= 980. && !self.more;
		let root = c
			.spawn((
				self,
				GlobalZIndex(5),
				Node {
					position_type: PositionType::Absolute,
					left: px(pad),
					width: px(w - 2. * pad),
					top: px(7),
					height: px(49),
					align_items: AlignItems::Center,
					justify_content: if narrow {
						JustifyContent::SpaceBetween
					} else if self.more {
						JustifyContent::FlexEnd
					} else {
						JustifyContent::FlexStart
					},
					border: UiRect::bottom(px(1)),
					..default()
				},
				BorderColor::all(RULE),
			))
			.id();
		if brand {
			let mark = shell::rosette(c, 33.);
			let word = c
				.spawn((
					Text::new("Ododo"),
					ui_title_font(f, 28.),
					TextColor(INK),
					Node { margin: UiRect::horizontal(px(10)), ..default() },
				))
				.id();
			let divider = c
				.spawn((
					Node {
						width: px(1),
						height: px(22),
						margin: UiRect::horizontal(px(8)),
						..default()
					},
					BackgroundColor(RULE),
				))
				.id();
			c.entity(root).add_children(&[mark, word, divider]);
		}
		for (action, label) in self.actions(narrow) {
			let icon = !self.more && (!small || action == Recenter || action == Home);
			let s = if small {
				13.
			} else if narrow || w < 980. {
				14.
			} else {
				16.
			};
			let text = c
				.spawn((
					Text::new(label),
					TextColor(if action == Home { INK } else { TEAL }),
					if action == Home && narrow {
						ui_title_font(f, s + 3.)
					} else {
						ui_text_font(f, s)
					},
					TextLayout::no_wrap(),
				))
				.id();
			let button = c
				.spawn((
					Button,
					action,
					Node {
						height: px(44),
						min_width: px(44),
						flex_shrink: 0.,
						padding: UiRect::horizontal(px(if narrow {
							2.
						} else if w < 980. {
							7.
						} else {
							13.
						})),
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						column_gap: px(if narrow { 4 } else { 7 }),
						border_radius: BorderRadius::all(px(6)),
						..default()
					},
					BackgroundColor(Color::NONE),
				))
				.id();
			if icon && !matches!(action, More | Next) {
				let glyph = symbol(c, action);
				c.entity(button).add_child(glyph);
			}
			c.entity(button).add_child(text);
			c.entity(root).add_child(button);
			if !narrow && action == Home {
				let spacer = c.spawn(Node { flex_grow: 1., ..default() }).id();
				c.entity(root).add_child(spacer);
			}
		}
		if self.next.is_some() {
			// The board stays playable for inspection after View board.
			let button = action_button(c, f, Next, "Continue", true);
			let width = (w - 2. * pad).min(300.);
			let footer_y = desk::Layout::new(w, h).puzzle_viewport().max.y;
			let foot = c
				.spawn(Node {
					position_type: PositionType::Absolute,
					left: px((w - width) * 0.5 - pad),
					top: px(footer_y - 7.),
					width: px(width),
					height: px(h - footer_y),
					align_items: AlignItems::Center,
					..default()
				})
				.id();
			c.entity(foot).add_child(button);
			c.entity(root).add_child(foot);
		}
	}

	fn dialog(self, c: &mut Commands, f: &UiFont, w: f32, h: f32, advance: Advance) {
		let (title, note, action) = match advance {
			Advance::Next(choice) => {
				let name = PUZZLES[index_of(choice.key).expect("catalog choice")].name;
				let note = if let Some(track) = choice.playlist {
					let n =
						track.keys.iter().position(|k| *k == choice.key).unwrap_or_default() + 1;
					format!("Up next in {}   ·   {n} of {}", track.title, track.keys.len())
				} else {
					"Up next".to_owned()
				};
				("Puzzle solved", note, name)
			}
			Advance::StartShuffle => {
				let title = self.playlist.map_or("this playlist", |t| t.title);
				("Playlist complete", format!("Shuffle {title} and play again?"), "Shuffle")
			}
			Advance::Draw => ("Puzzle solved", "Ready for another puzzle?".to_owned(), "Next"),
		};
		let root = c
			.spawn((
				self,
				GlobalZIndex(20),
				Node {
					position_type: PositionType::Absolute,
					width: percent(100),
					height: percent(100),
					align_items: AlignItems::Center,
					justify_content: JustifyContent::Center,
					..default()
				},
				BackgroundColor(Color::srgba(0.02, 0.09, 0.11, 0.54)),
			))
			.id();
		let short = h < 430.;
		let card = c
			.spawn((
				Node {
					width: px((w - 32.).min(376.)),
					padding: UiRect::axes(
						px(if w < 360. { 16. } else { 24. }),
						px(if short { 10. } else { 22. }),
					),
					border_radius: BorderRadius::all(px(20)),
					flex_direction: FlexDirection::Column,
					align_items: AlignItems::Center,
					row_gap: px(if short { 6. } else { 12. }),
					..default()
				},
				BackgroundColor(PAPER),
			))
			.id();
		if !short {
			let mark = shell::rosette(c, 44.);
			c.entity(card).add_child(mark);
		}
		let headline = c
			.spawn((
				Text::new(title),
				ui_title_font(f, if w < 360. { 26. } else { 30. }),
				TextColor(INK),
			))
			.id();
		let sub = c
			.spawn((
				Text::new(note),
				ui_text_font(f, 15.),
				TextColor(TEAL),
				TextLayout::justify(Justify::Center),
				Node { margin: UiRect::bottom(px(6)), ..default() },
			))
			.id();
		let primary = action_button(c, f, Next, action, true);
		let secondary = action_button(c, f, Dismiss, "View board", false);
		c.entity(card).add_children(&[headline, sub, primary, secondary]);
		c.entity(root).add_child(card);
	}
}

fn action_button(
	c: &mut Commands,
	f: &UiFont,
	action: PuzzleBtn,
	label: &str,
	primary: bool,
) -> Entity {
	let button = c
		.spawn((
			Button,
			action,
			Node {
				width: percent(100),
				height: px(if primary { 52. } else { 44. }),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				column_gap: px(12),
				border_radius: BorderRadius::all(px(10)),
				..default()
			},
			BackgroundColor(if primary { TEAL } else { Color::NONE }),
		))
		.id();
	let text = c
		.spawn((
			Text::new(label),
			if primary { ui_title_font(f, 21.) } else { ui_text_font(f, 16.) },
			TextColor(if primary { PAPER } else { TEAL }),
		))
		.id();
	c.entity(button).add_child(text);
	if primary {
		let arrow = symbol(c, Next);
		c.entity(button).add_child(arrow);
	}
	button
}

pub(super) fn hover(
	mut items: Query<(&Interaction, &mut BackgroundColor, &PuzzleBtn), Changed<Interaction>>,
) {
	for (interaction, mut color, btn) in &mut items {
		color.0 = match interaction {
			Interaction::None if *btn == Next => TEAL,
			_ if *btn == Next => INK,
			Interaction::None => Color::NONE,
			Interaction::Hovered => Color::srgb_u8(228, 239, 230),
			Interaction::Pressed => Color::srgb_u8(205, 229, 217),
		};
	}
}

// Small line icons use the same logical pixels as the shell rosette, independent
// of the symbols installed in a platform's fonts.
fn symbol(c: &mut Commands, action: PuzzleBtn) -> Entity {
	let node = c
		.spawn(Node {
			width: px(if action == Home { 10 } else { 18 }),
			height: px(18),
			..default()
		})
		.id();
	let mut stroke = |x: f32, y: f32, w: f32, h: f32, angle: f32, ring: bool| {
		let e = c
			.spawn((
				Node {
					position_type: PositionType::Absolute,
					left: px(x - w / 2.),
					top: px(y - h / 2.),
					width: px(w),
					height: px(h),
					border_radius: BorderRadius::MAX,
					border: UiRect::all(px(if ring { 1.7 } else { 0. })),
					..default()
				},
				UiTransform::from_rotation(Rot2::degrees(angle)),
				BorderColor::all(TEAL),
				BackgroundColor(if ring || action == Next { PAPER } else { TEAL }),
			))
			.id();
		c.entity(node).add_child(e);
	};
	match action {
		Home => {
			for sign in [-1., 1.] {
				stroke(5., 9. + 3. * sign, 10., 2., 45. * sign, false);
			}
		}
		Recenter => {
			for x in [-1., 1.] {
				for y in [-1., 1.] {
					stroke(9. + 5. * x, 9. + 7. * y, 6., 2., 0., false);
					stroke(9. + 7. * x, 9. + 5. * y, 2., 6., 0., false);
				}
			}
		}
		Hint => {
			stroke(9., 6.5, 12., 12., 0., true);
			stroke(9., 13., 6., 2., 0., false);
			stroke(9., 16., 4., 2., 0., false);
		}
		Undo | Retry => {
			let undo = action == Undo;
			let center = if undo { Vec2::new(11., 10.) } else { Vec2::new(8., 9.) };
			let (start, end, r) = if undo { (-90., 90., 5.) } else { (15., 315., 7.) };
			for i in 0..=16 {
				let angle: f32 = start + (end - start) * i as f32 / 16.;
				let pos = center + Vec2::from_angle(angle.to_radians()) * r;
				stroke(pos.x, pos.y, 3.3, 1.8, angle + 90., false);
			}
			if undo {
				stroke(7., 5., 9., 2., 0., false);
				stroke(9., 15., 5., 2., 0., false);
				for sign in [-1., 1.] {
					stroke(4., 5. + sign * 2., 7., 2., sign * 45., false);
				}
			} else {
				stroke(14., 3., 2., 6., 0., false);
				stroke(12., 5., 6., 2., 0., false);
			}
		}
		Next => {
			stroke(9., 9., 16., 2., 0., false);
			for sign in [-1., 1.] {
				stroke(14., 9. + sign * 3., 9., 2., sign * -45., false);
			}
		}
		Tips => {
			stroke(9., 9., 17., 17., 0., true);
			stroke(9., 6., 2., 2., 0., false);
			stroke(9., 11., 2., 5., 0., false);
		}
		_ => {}
	}
	node
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_size_exposes_help_retry_and_the_deal_picker() {
		for narrow in [true, false] {
			for over in [false, true] {
				for hint in [true, false] {
					let bar = PuzzleHudRoot {
						won: over,
						over,
						next: over.then_some(Advance::Draw),
						modal: false,
						hint,
						playlist: Some(&crate::puzzle_catalog::FIRST_STEPS),
						deal: true,
						more: false,
					};
					let primary = bar.actions(narrow);
					let extra = PuzzleHudRoot { more: true, ..bar }.actions(narrow);
					for action in [Retry, Deal, Tips] {
						assert!(primary.iter().chain(&extra).any(|(a, _)| *a == action));
					}
					assert!(primary.contains(&(Home, "Playlist")));
					assert!(!primary.iter().any(|(action, _)| *action == Next));
					assert_eq!(extra.contains(&(GiveUp, "Give up")), !over);
				}
			}
		}
	}
}
