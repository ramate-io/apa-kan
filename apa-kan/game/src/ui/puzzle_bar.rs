//! Puzzle actions share the match header's typography and rosette.
//! The overflow row replaces the toolbar so it never covers a site.
use super::*;
use crate::puzzle_catalog::{index_of, progression::Advance, Playlist, PUZZLES};
use desk::{INK, PAPER, RULE, TEAL};
use PuzzleBtn::*;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) struct PuzzleHudRoot {
	pub won: bool,
	pub over: bool,
	pub next: Option<Advance>,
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
		if let Some(next) = self.next {
			let (caption, label) = match next {
				Advance::Next(choice) => {
					let name = PUZZLES[index_of(choice.key).expect("catalog choice")].name;
					let caption = if let Some(t) = choice.playlist {
						let n =
							t.keys.iter().position(|k| *k == choice.key).unwrap_or_default() + 1;
						format!("{}   ·   {n} of {}", t.title, t.keys.len())
					} else {
						"Up next".to_owned()
					};
					(caption, name)
				}
				Advance::StartShuffle => (
					format!("{} complete", self.playlist.map_or("Playlist", |t| t.title)),
					"Shuffle",
				),
				Advance::Draw => (self.playlist.map_or("Shuffle", |t| t.title).to_owned(), "Next"),
			};
			let footer_y = desk::Layout::new(w, h).puzzle_viewport().max.y;
			let width = (w - 2. * pad).min(350.);
			let foot = c
				.spawn(Node {
					position_type: PositionType::Absolute,
					left: px((w - width) * 0.5 - pad),
					top: px(footer_y - 7.),
					width: px(width),
					height: px(h - footer_y),
					flex_direction: FlexDirection::Column,
					align_items: AlignItems::Center,
					justify_content: JustifyContent::Center,
					row_gap: px(12),
					..default()
				})
				.id();
			let title = c.spawn((Text::new(caption), ui_text_font(f, 15.), TextColor(PAPER))).id();
			let button = c
				.spawn((
					Button,
					Next,
					Node {
						width: percent(100),
						height: px(54),
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						column_gap: px(12),
						border_radius: BorderRadius::all(px(10)),
						..default()
					},
					BackgroundColor(PAPER),
				))
				.id();
			let text = c.spawn((Text::new(label), ui_title_font(f, 21.), TextColor(INK))).id();
			let arrow = symbol(c, Next);
			c.entity(button).add_children(&[text, arrow]);
			c.entity(foot).add_children(&[title, button]);
			c.entity(root).add_child(foot);
		}
	}
}

pub(super) fn hover(
	mut items: Query<(&Interaction, &mut BackgroundColor, &PuzzleBtn), Changed<Interaction>>,
) {
	for (interaction, mut color, btn) in &mut items {
		color.0 = match interaction {
			Interaction::None if *btn == Next => PAPER,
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
				BackgroundColor(if ring { PAPER } else { TEAL }),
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
