//! Lesson screens live inside the existing shell. The board is a passive
//! projection of the current exercise. Only the practice layer changes it.
use super::{learn::Screen, page::*, *};
use crate::characters::CharacterId;
use crate::game::{CaptureMark, Player, Tile, TileColor};
use crate::tutorial::{Action, Basic, Course, Practice};
use crate::ui::ui_text_font;

mod edges;

const SAGE: Color = Color::srgb_u8(121, 156, 142);
const FOREST: Color = Color::srgb_u8(15, 59, 53);
const OCHRE: Color = Color::srgb_u8(162, 98, 10);
const MINT: Color = Color::srgb_u8(112, 218, 176);

/// The cover previews the practice characters, independently of any deck.
pub(super) fn cover() -> [Tile; 4] {
	use TileColor::*;
	let portrait = |id| CharacterId::parse(id).unwrap_or_else(CharacterId::faceless);
	[
		Tile::mono(0, Player::One, Green, 1, 2)
			.with_capture(CaptureMark::Dot)
			.with_character(portrait("squib")),
		Tile::with_rings(1, Player::One, &[Green, Orange], 2, 2)
			.with_capture(CaptureMark::Dot)
			.with_character(portrait("harteld")),
		Tile::with_ring_kinds(2, Player::One, &[(Orange, false), (Blue, true)], 2, 1)
			.with_character(portrait("tissen")),
		Tile::mono(3, Player::One, Blue, 1, 1).with_character(portrait("captain")),
	]
}

fn control(c: &mut Commands, font: &UiFont, label: &str, action: Action, style: Style) -> Entity {
	button(c, font, label, ShellBtn::Lesson(action), style)
}

fn rail(c: &mut Commands, height: f32, margin: f32, top: bool) -> Entity {
	c.spawn((
		Node {
			width: percent(100),
			height: px(height),
			flex_shrink: 0.,
			padding: UiRect::horizontal(px(margin)),
			border: if top { UiRect::bottom(px(1)) } else { UiRect::top(px(1)) },
			align_items: AlignItems::Center,
			justify_content: JustifyContent::SpaceBetween,
			..default()
		},
		BorderColor::all(RULE),
	))
	.id()
}

pub(super) fn build(
	c: &mut Commands,
	shell: &ShellState,
	font: &UiFont,
	characters: bool,
	size: Vec2,
	offset: Vec2,
	library: &collection::Library,
	images: &mut Assets<Image>,
) {
	let mobile = size.x < MOBILE_WIDTH;
	let header_h = if mobile { MOBILE_HEADER } else { HEADER };
	let margin = (size.x * 0.043).max((size.x - 1260.) / 2.);
	let width = size.x - 2. * margin;
	let playing = shell.practice.is_some();
	let tutorials = shell.learn.screen == Screen::Help;
	let frame = c
		.spawn((Frame, BackgroundColor(PAPER), Node { height: percent(100), ..column(0.) }))
		.id();
	let header = rail(c, header_h, margin, true);
	let logo = c
		.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() })
		.id();
	let mark = rosette(c, if mobile { 31. } else { 41. });
	let brand = heading(c, font, "Ododo", if mobile { 28. } else { 35. });
	c.entity(logo).add_children(&[mark, brand]);
	c.entity(header).add_child(logo);
	if playing || shell.learn.screen == Screen::Welcome {
		let skip = control(
			c,
			font,
			if playing { "Skip" } else { "Skip tutorial" },
			Action::Skip,
			Style::Link,
		);
		c.entity(header).add_child(skip);
	} else if tutorials {
		let close = control(c, font, "Back to menu", Action::Exit, Style::Link);
		c.entity(header).add_child(close);
	}
	let root = c
		.spawn((
			ShellRoot(shell.page),
			ScrollPosition(offset),
			Node {
				height: px(0),
				min_height: px(0),
				flex_grow: 1.,
				overflow: Overflow::scroll_y(),
				align_items: AlignItems::Center,
				..column(0.)
			},
		))
		.id();
	c.entity(frame).add_children(&[header, root]);
	if playing {
		let footer = rail(c, 52., margin, false);
		let back = control(c, font, "‹   Back", Action::Back, Style::Link);
		let exit = control(c, font, "Exit lesson", Action::Exit, Style::Link);
		c.entity(footer).add_child(back);
		if size.x >= 520. {
			let label = match shell.practice.as_ref().map(|p| p.course) {
				Some(Course::Duel) => "Rosette 8    /    Practice",
				Some(Course::Puzzle) => "Crown Ascent    /    Practice",
				_ => "Learn to play",
			};
			let name = c.spawn((Text::new(label), ui_text_font(font, 15.), TextColor(MUTED))).id();
			c.entity(footer).add_child(name);
		}
		c.entity(footer).add_child(exit);
		c.entity(frame).add_child(footer);
	}

	let available = size.y - header_h - if playing { 52. } else { 0. };
	let gap = if mobile { 10. } else { width * 0.04 };
	let board_width = if mobile { width.min(476.) } else { width * 0.57 - gap };
	let text_width = if mobile { board_width } else { width * 0.43 };
	let small = size.y < 680. || size.x < 360.;
	let landscape = !mobile && size.y < 510.;
	if tutorials {
		let list = gallery(c, font, shell, library, width.min(736.), available);
		c.entity(root).add_child(list);
		return;
	}
	let content = c
		.spawn(Node {
			width: px(if mobile { board_width } else { width }),
			min_height: px(available.max(0.)),
			// Anchor portrait practice to the top. Reflowing feedback below
			// the board must never shift a destination under the next tap.
			padding: UiRect {
				top: px(if mobile && playing {
					8. + ((available - 580.) * 0.35).clamp(0., 64.)
				} else if mobile || landscape {
					8.
				} else {
					20.
				}),
				bottom: px(if mobile || landscape { 8. } else { 20. }),
				..default()
			},
			align_items: AlignItems::Center,
			justify_content: if mobile && playing {
				JustifyContent::FlexStart
			} else {
				JustifyContent::Center
			},
			flex_direction: if mobile { FlexDirection::Column } else { FlexDirection::Row },
			column_gap: px(gap),
			..column(gap)
		})
		.id();
	let panel = c
		.spawn((
			Node {
				width: px(text_width),
				justify_content: JustifyContent::Center,
				min_height: px(if mobile { 0. } else { (available * 0.8).clamp(210., 540.) }),
				border: if mobile { UiRect::top(px(1)) } else { UiRect::left(px(1)) },
				padding: if mobile { UiRect::top(px(10)) } else { UiRect::left(px(gap)) },
				..column(if small {
					7.
				} else if mobile {
					9.
				} else {
					18.
				})
			},
			BorderColor::all(RULE),
		))
		.id();
	let w = if mobile { text_width } else { text_width - gap - 1. };
	let stage = if let Some(p) = &shell.practice {
		let shape = match (p.course, p.basic()) {
			(Course::Duel, _) => 1.,
			(_, Some(Basic::Match | Basic::Join)) | (Course::Tactics, _) => 0.45,
			(_, Some(Basic::Marks)) => 0.85,
			_ => 0.8,
		};
		let h = if mobile && p.course == Course::Duel {
			// Reserve room for the hand and retry controls on short phones.
			board_width.min((available - 271.).max(245.))
		} else if mobile {
			// Leave space for captioned choices and chapter navigation.
			let share = if small && (p.lesson.hand.len() >= 2 || p.basic() == Some(Basic::Owner)) {
				0.31
			} else if small {
				0.38
			} else {
				0.54
			};
			(board_width * shape).min(available * share).max(156.)
		} else {
			(board_width * shape).min((available - if landscape { 16. } else { 52. }).max(222.))
		};
		let dimensions = Vec2::new(board_width, h);
		let stage = canvas(c, dimensions, if p.course == Course::Puzzle { FOREST } else { PAPER });
		if p.basic() == Some(Basic::Marks) {
			anatomy(c, font, library, characters, p, stage, dimensions);
		} else {
			board(c, font, library, p, stage, dimensions, images);
		}
		instructions(c, font, library, p, panel, w, small);
		stage
	} else {
		landing(c, font, shell, panel, w);
		let h = (board_width * 0.77).min(available * if mobile { 0.36 } else { 0.9 }).max(132.);
		let stage = canvas(c, Vec2::new(board_width, h), PAPER);
		let d = (board_width * 0.33).min(h * 0.46);
		let center = Vec2::new(board_width * 0.5, h * 0.5);
		watermark(c, stage, center, h.min(board_width) * 0.95, true);
		let tiles = cover();
		for (i, x, y, scale) in [(0, -1.01, 0.20, 0.62), (2, 1.01, -0.20, 0.62), (1, 0., 0., 1.)] {
			let pos = center + Vec2::new(x, y) * d;
			disc(c, stage, pos, d * scale + 14., PAPER, if i == 1 { GOLD } else { SAGE }, 2.);
			medallion(c, library, stage, pos, tiles[i], d * scale);
		}
		stage
	};
	c.entity(content).add_children(&[stage, panel]);
	c.entity(root).add_child(content);
}

fn watermark(c: &mut Commands, stage: Entity, center: Vec2, span: f32, marks: bool) {
	let radius = span * 0.25;
	for i in 0..8 {
		let angle = std::f32::consts::FRAC_PI_4 * i as f32;
		let offset = Vec2::from_angle(angle + std::f32::consts::FRAC_PI_8);
		disc(
			c,
			stage,
			center + offset * radius,
			radius * 2.,
			Color::NONE,
			if marks { RULE } else { Color::srgb_u8(226, 230, 218) },
			1.,
		);
		if marks {
			disc(
				c,
				stage,
				center + Vec2::from_angle(angle) * span * 0.462,
				span * 0.029,
				PAPER,
				SAGE,
				1.5,
			);
		}
	}
}

fn gallery(
	c: &mut Commands,
	f: &UiFont,
	shell: &ShellState,
	lib: &collection::Library,
	width: f32,
	height: f32,
) -> Entity {
	let compact = width < 490.;
	let tight = height < 630.;
	let panel = c
		.spawn(Node {
			width: px(width),
			padding: UiRect::vertical(px(if tight {
				12.
			} else if compact {
				24.
			} else {
				38.
			})),
			..column(0.)
		})
		.id();
	let title = heading(c, f, "Tutorials", if compact { 38. } else { 52. });
	let intro = copy(c, f, "Progress is saved on this device.", MUTED);
	c.entity(intro).insert(Node {
		margin: UiRect::new(px(0), px(0), px(6), px(if tight { 12. } else { 24. })),
		..default()
	});
	c.entity(panel).add_children(&[title, intro]);
	let tiles = cover();
	for (course, name, topic, tile) in [
		(Course::Basics, "Basics", "Read tiles and chain moves", tiles[1]),
		(Course::Puzzle, "Puzzles", "Reach the last leaf", tiles[0]),
		(Course::Duel, "Head-to-Head", "Break a Seed and defend yours", tiles[3]),
		(Course::Tactics, "Tactics", "Build a deck, recover and match rings", tiles[2]),
	] {
		let flow = &shell.learn;
		let resume = flow.resume(course).filter(|&i| i > 0);
		let complete = flow.complete(course);
		let row = c
			.spawn((
				Node {
					width: percent(100),
					min_height: px(if tight {
						92.
					} else if compact {
						114.
					} else {
						124.
					}),
					flex_shrink: 0.,
					padding: UiRect::vertical(px(if tight { 5. } else { 10. })),
					column_gap: px(if compact { 10. } else { 24. }),
					align_items: AlignItems::Center,
					border: UiRect::top(px(1)),
					..default()
				},
				BorderColor::all(RULE),
			))
			.id();
		let face = lib.face_tile(c, tile, (width * 0.16).clamp(44., 78.));
		let info = c
			.spawn(Node { width: px(0), min_width: px(0), flex_grow: 1., ..column(5.) })
			.id();
		let name = heading(
			c,
			f,
			name,
			if width < 325. {
				19.
			} else if compact {
				22.
			} else {
				28.
			},
		);
		let status = if let Some(i) = resume {
			format!("Step {} of {}", i + 1, course.len())
		} else if complete {
			"Completed".into()
		} else {
			format!("{} steps", course.len())
		};
		let detail = if compact { status } else { format!("{topic}  ·  {status}") };
		let caption = copy(c, f, &detail, if resume.is_some() { TEAL } else { MUTED });
		c.entity(info).add_children(&[name, caption]);
		let actions = c
			.spawn(Node {
				width: px(if compact { 88. } else { 116. }),
				align_items: AlignItems::Center,
				..column(0.)
			})
			.id();
		let (verb, style) = if resume.is_some() {
			("Resume", Style::Primary)
		} else if complete {
			("Replay", Style::Action)
		} else {
			("Start", Style::Action)
		};
		let open = control(c, f, verb, Action::Start(course), style);
		c.entity(actions).add_child(open);
		if resume.is_some() {
			let replay = control(c, f, "Replay", Action::Replay(course), Style::Link);
			c.entity(actions).add_child(replay);
		}
		c.entity(row).add_children(&[face, info, actions]);
		c.entity(panel).add_child(row);
	}
	panel
}

fn landing(c: &mut Commands, f: &UiFont, shell: &ShellState, panel: Entity, width: f32) {
	let flow = &shell.learn;
	let welcome = flow.screen == Screen::Welcome;
	let title = if welcome { "Learn by playing" } else { "What shall we play?" };
	if welcome {
		let eyebrow = caption(c, f, "A first game");
		c.entity(panel).add_child(eyebrow);
	}
	let header = heading(c, f, title, (width * 0.106).clamp(30., 53.));
	c.entity(panel).add_child(header);
	if welcome {
		let text = copy(c, f, "Move one tile to a flower. After three quick moves, try your first puzzle or keep learning.", INK);
		c.entity(panel).add_child(text);
	}
	for (course, name, subtitle) in [
		(Course::Basics, "Learn the basics", "Tiles, captures and movement"),
		(Course::Puzzle, "Puzzles", "Fill the last leaf"),
		(Course::Duel, "Head-to-Head", "Break a Seed and hold your own"),
		(Course::Tactics, "Tactics", "Decks, recovery, rings and emblems"),
	] {
		if (course == Course::Basics) != welcome {
			continue;
		}
		let short = if course == Course::Basics { "Basics" } else { name };
		let resume = flow.resume(course).filter(|&step| step > 0);
		let label = if welcome {
			name.to_owned()
		} else if let Some(index) = resume {
			format!("Resume {short}\nStep {} of {}", index + 1, course.len())
		} else if flow.complete(course) {
			format!("Replay {short}\n{subtitle}")
		} else {
			format!("{name}\n{subtitle}")
		};
		let b = control(
			c,
			f,
			&label,
			Action::Start(course),
			if welcome || resume.is_some() { Style::Primary } else { Style::Action },
		);
		c.entity(panel).add_child(b);
	}
	if welcome {
		let modes = control(c, f, "Choose a mode tutorial", Action::Choose, Style::Action);
		c.entity(panel).add_child(modes);
	} else {
		let end = control(c, f, "Later", Action::Skip, Style::Link);
		c.entity(panel).add_child(end);
	}
}

fn row(c: &mut Commands, gap: f32) -> Entity {
	c.spawn(Node {
		width: percent(100),
		align_items: AlignItems::Center,
		column_gap: px(gap),
		flex_shrink: 0.,
		..default()
	})
	.id()
}

fn instructions(
	c: &mut Commands,
	f: &UiFont,
	lib: &collection::Library,
	p: &Practice,
	panel: Entity,
	w: f32,
	small: bool,
) {
	let name = match p.course {
		Course::Basics => "Basics",
		Course::Puzzle => "Puzzles",
		Course::Duel => "Head-to-Head",
		Course::Tactics => "Tactics",
	};
	let n = p.course.len();
	let (chapter, step, count) = p.basic().map_or((name, p.step, n), Basic::chapter);
	let section = caption(c, f, &format!("{chapter}   /   {} of {count}", step + 1));
	let progress = row(c, 5.);
	for i in 0..count {
		let segment = c
			.spawn((
				Node {
					height: px(4),
					flex_grow: 1.,
					border_radius: BorderRadius::MAX,
					..default()
				},
				BackgroundColor(if i < step || (i == step && p.solved) {
					TEAL
				} else if i == step {
					Color::srgb_u8(217, 124, 17)
				} else {
					RULE
				}),
			))
			.id();
		c.entity(progress).add_child(segment);
	}
	let heading = heading(
		c,
		f,
		&crate::visual::ring_text(
			lib.palette,
			if p.course == Course::Duel && p.step == 2 && p.solved {
				"Your Seed holds."
			} else {
				p.lesson.title
			},
		),
		(w * 0.092).clamp(27., 44.),
	);
	c.entity(panel).add_children(&[progress, section, heading]);
	if let Some(tile) = p.inspect {
		let text = tile
			.ring_colors()
			.iter()
			.enumerate()
			.map(|(i, color)| {
				format!("{} {}", lib.palette.name(*color), tile.ring_type_at(i).name())
			})
			.collect::<Vec<_>>()
			.join("  ·  ");
		let large = lib.face_tile(c, tile, w.min(154.));
		let plural = if tile.dots == 1 { "" } else { "s" };
		let description = copy(
			c,
			f,
			&format!(
				"{text}\n{} {}{plural}  ·  {} step{plural}",
				tile.dots,
				tile.capture.name(),
				tile.dots
			),
			INK,
		);
		let close = control(c, f, "Close", Action::Close, Style::Action);
		c.entity(panel).add_children(&[large, description, close]);
		return;
	}
	let message = if !lib.characters && p.basic() == Some(Basic::Marks) && !p.solved {
		if !p.feedback.is_empty() || p.hint {
			"Count just the dark marks in the middle."
		} else {
			"Count the marks in the middle. Each dot or triangle means one step. How many steps can Harteld take?"
		}
	} else if p.solved {
		p.lesson.success
	} else if !p.feedback.is_empty() {
		p.feedback
	} else if p.hint {
		p.lesson.hint
	} else {
		p.lesson.task
	};
	let displayed = crate::visual::ring_text(lib.palette, message);
	let message = displayed.as_str();
	let (message, prompt) = if !p.solved && !p.hint && p.feedback.is_empty() {
		message
			.split_once(
				"

",
			)
			.map_or((message, None), |(intro, task)| (intro, Some(task)))
	} else {
		(message, None)
	};
	let body = copy(
		c,
		f,
		message,
		if p.solved || p.hint || p.phase != 0 {
			TEAL
		} else if !p.feedback.is_empty() {
			RUST
		} else {
			INK
		},
	);
	c.entity(body).insert(ui_text_font(
		f,
		if small {
			15.
		} else if w > 385. {
			19.
		} else {
			16.
		},
	));
	c.entity(panel).add_child(body);
	if let Some(text) = prompt {
		let prompt = copy(c, f, text, INK);
		c.entity(prompt).insert(
			ui_text_font(
				f,
				if small {
					15.
				} else if w > 385. {
					19.
				} else {
					16.
				},
			)
			.with_font_weight(FontWeight::BOLD),
		);
		c.entity(panel).add_child(prompt);
	}
	if p.solved || p.phase != 0 {
		let label = if p.offers_first_steps() {
			let play = control(c, f, "Play First Steps", Action::FirstSteps, Style::Primary);
			c.entity(panel).add_child(play);
			"Keep learning"
		} else {
			match (p.solved, p.course, p.step + 1 == n) {
				(true, Course::Puzzle, true) => "Open Puzzles",
				(true, Course::Duel, true) => "Open Head-to-Head",
				_ => "Continue",
			}
		};
		let next = control(
			c,
			f,
			label,
			Action::Next,
			if p.offers_first_steps() { Style::Action } else { Style::Primary },
		);
		let retry = control(c, f, "Try again", Action::Retry, Style::Link);
		c.entity(panel).add_children(&[next, retry]);
		return;
	}
	if p.basic() == Some(Basic::Marks) {
		let answers = row(c, 8.);
		for i in 1..=3 {
			let b = control(
				c,
				f,
				&format!("{i} step{}", if i == 1 { "" } else { "s" }),
				Action::Answer(i),
				Style::Choice(p.selected == Some(Action::Answer(i))),
			);
			c.entity(answers).add_child(b);
		}
		c.entity(panel).add_child(answers);
	} else if !p.lesson.hand.is_empty() {
		let hand = row(c, 8.);
		let single = p.lesson.hand.len() == 1;
		let d = ((w - 16.) / 3. - 13.).min(if small {
			56.
		} else if single {
			64.
		} else {
			90.
		});
		for (i, &tile) in p.lesson.hand.iter().enumerate() {
			let action = Action::Hand(i as u8);
			let active = p.selected == Some(action);
			let paint = Paint { normal: if active { WASH } else { PAPER }, hover: WASH };
			let choice = c
				.spawn((
					Button,
					ShellBtn::Lesson(action),
					BorderColor::all(if active { TEAL } else { Color::NONE }),
					BackgroundColor(paint.normal),
					paint,
					Node {
						border: UiRect::all(px(if active { 3 } else { 1 })),
						border_radius: BorderRadius::all(px(9)),
						padding: UiRect::vertical(px(if active { 4 } else { 6 })),
						flex_direction: if single {
							FlexDirection::Row
						} else {
							FlexDirection::Column
						},
						column_gap: px(16.),
						justify_content: JustifyContent::Center,
						align_items: AlignItems::Center,
						flex_basis: px(0),
						flex_grow: 1.,
						min_width: px(0),
						width: Val::Auto,
						..column(3.)
					},
				))
				.id();
			let face = lib.face_tile(c, tile, d);
			let label = if single { "Squib" } else { ["A", "B", "C"][i] };
			let letter = c
				.spawn((
					Text::new(label),
					ui_text_font(f, 15.).with_font_weight(FontWeight::BOLD),
					TextColor(INK),
				))
				.id();
			c.entity(choice).add_children(&[face, letter]);
			if !single {
				let colors = if p.course == Course::Tactics {
					tile.ring_colors()
						.iter()
						.map(|c| lib.palette.name(*c))
						.collect::<Vec<_>>()
						.join(" / ")
				} else if matches!(
					p.basic(),
					Some(Basic::Capture | Basic::Resist | Basic::Trade | Basic::Cancel)
				) {
					let slot = usize::from(tile.n_rings) - 1;
					format!(
						"{} {}",
						lib.palette.name(tile.rings[slot]),
						if tile.ring_is_zag(slot) { "zigzag" } else { "plain" }
					)
				} else {
					format!(
						"{} / {}",
						lib.palette.name(tile.rings[0]),
						lib.palette.name(tile.rings[1])
					)
				};
				let description = c
					.spawn((
						Text::new(colors),
						ui_text_font(f, if w < 320. { 11.5 } else { 13. }),
						TextColor(MUTED),
						TextLayout::justify(Justify::Center),
					))
					.id();
				c.entity(choice).add_child(description);
			}
			c.entity(hand).add_child(choice);
		}
		c.entity(panel).add_child(hand);
	} else if p.course == Course::Duel && p.step == 2 {
		let reply = control(c, f, "Play their reply", Action::Reply, Style::Primary);
		c.entity(panel).add_child(reply);
	}
	let links = row(c, 6.);
	if !p.lesson.hint.is_empty() {
		let hint = control(
			c,
			f,
			if p.hint { "Hide hint" } else { "Show a hint" },
			Action::Hint,
			Style::Link,
		);
		c.entity(links).add_child(hint);
	}
	if matches!(p.selected, Some(Action::Site(_) | Action::Hand(_))) {
		let inspect = control(c, f, "Inspect", Action::Inspect, Style::Link);
		c.entity(links).add_child(inspect);
	}
	c.entity(panel).add_child(links);
}

fn canvas(c: &mut Commands, size: Vec2, color: Color) -> Entity {
	c.spawn((
		Node {
			width: px(size.x),
			height: px(size.y),
			flex_shrink: 0.,
			border_radius: BorderRadius::all(px(15)),
			..default()
		},
		BackgroundColor(color),
	))
	.id()
}

fn centered(point: Vec2, size: Vec2) -> Node {
	let origin = point - size * 0.5;
	Node {
		position_type: PositionType::Absolute,
		left: px(origin.x),
		top: px(origin.y),
		width: px(size.x),
		height: px(size.y),
		justify_content: JustifyContent::Center,
		align_items: AlignItems::Center,
		..default()
	}
}

fn disc(
	c: &mut Commands,
	parent: Entity,
	pos: Vec2,
	d: f32,
	fill: Color,
	stroke: Color,
	weight: f32,
) {
	let circle = c
		.spawn((
			Node {
				border: UiRect::all(px(weight)),
				border_radius: BorderRadius::MAX,
				..centered(pos, Vec2::splat(d))
			},
			BackgroundColor(fill),
			BorderColor::all(stroke),
		))
		.id();
	c.entity(parent).add_child(circle);
}

fn line(c: &mut Commands, parent: Entity, from: Vec2, to: Vec2, weight: f32, ink: Color) {
	let delta = to - from;
	let stroke = c
		.spawn((
			centered((from + to) * 0.5, Vec2::new(delta.length(), weight)),
			BackgroundColor(ink),
			UiTransform::from_rotation(Rot2::radians(delta.to_angle())),
		))
		.id();
	c.entity(parent).add_child(stroke);
}

fn note(
	c: &mut Commands,
	f: &UiFont,
	parent: Entity,
	pos: Vec2,
	label: &str,
	color: Color,
	size: f32,
) {
	let width = label.chars().count() as f32 * size + 4.;
	let anchor = c.spawn(centered(pos, Vec2::new(width, size * 1.5))).id();
	let text = c
		.spawn((
			Text::new(label),
			ui_text_font(f, size).with_font_weight(FontWeight::BOLD),
			TextColor(color),
		))
		.id();
	c.entity(anchor).add_child(text);
	c.entity(parent).add_child(anchor);
}

fn medallion(
	c: &mut Commands,
	lib: &collection::Library,
	parent: Entity,
	pos: Vec2,
	tile: Tile,
	d: f32,
) {
	let face = lib.face_tile(c, tile, d);
	let rise = if tile.emblem.is_none() { 0. } else { d * apa_kan_tile_art::eclipse::RISE };
	c.entity(face)
		.insert(centered(pos - Vec2::Y * rise * 0.5, Vec2::new(d, d + rise)));
	c.entity(parent).add_child(face);
}

fn anatomy(
	c: &mut Commands,
	f: &UiFont,
	lib: &collection::Library,
	characters: bool,
	p: &Practice,
	stage: Entity,
	size: Vec2,
) {
	let center = size * 0.5;
	let d = (size.x * 0.50).min(size.y * 0.61);
	watermark(c, stage, center, size.y.min(size.x) * 0.94, false);
	let label_size = (size.x * 0.04).clamp(13., 18.);
	let highlight = p.hint || !p.feedback.is_empty() || p.solved;
	disc(c, stage, center, d + 12., PAPER, RULE, 1.);
	medallion(c, lib, stage, center, p.lesson.hand[0], d);
	for (text, start, end, color) in [
		(
			if characters { "Portrait" } else { "Ivory back" },
			Vec2::new(-0.12, -0.18),
			Vec2::new(0.16, 0.075),
			MUTED,
		),
		("Green ring", Vec2::new(0.27, -0.27), Vec2::new(0.85, 0.075), TEAL),
		("Orange ring", Vec2::new(0.256, 0.148), Vec2::new(0.84, 0.85), RUST),
		(
			"Marks",
			Vec2::new(0., if characters { 0.51 } else { 0.11 }),
			Vec2::new(0.5, 0.94),
			if highlight { RUST } else { MUTED },
		),
	] {
		let anchor = center + start * d;
		let label = end * size;
		let edge = label + Vec2::new(0., if label.y < center.y { label_size } else { -label_size });
		line(c, stage, anchor, edge, 2., color);
		if text != "Marks" {
			disc(c, stage, anchor, 7., color, PAPER, 1.);
		}
		note(c, f, stage, label, &crate::visual::ring_text(lib.palette, text), color, label_size);
	}
	if highlight {
		let marks = c
			.spawn((
				Node {
					border_radius: BorderRadius::MAX,
					border: UiRect::all(px(2.)),
					..centered(
						center + Vec2::Y * (d * if characters { 0.345 } else { 0. }),
						Vec2::new(if characters { 0.56 } else { 0.39 }, 0.22) * d,
					)
				},
				BorderColor::all(OCHRE),
			))
			.id();
		c.entity(stage).add_child(marks);
	}
}

/// A muted canopy behind the five sockets. The ivory graph is drawn last,
/// so the decorative stems never cover a playable route.
fn tree(c: &mut Commands, stage: Entity, centers: &[Vec2], size: Vec2) {
	let h = size.y;
	let bark = Color::srgb_u8(54, 104, 85);
	let vein = Color::srgb_u8(131, 177, 137);
	for i in 0..8 {
		let angle = (i as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
		let center = size * Vec2::new(0.5, 0.48) + Vec2::from_angle(angle) * (h * 0.22);
		disc(c, stage, center, h * 0.44, Color::NONE, Color::srgb_u8(43, 83, 71), 1.);
	}
	for (branch, side) in [(1, -1.), (3, 1.)] {
		let fork = centers[branch];
		let root = centers[0];
		let tip = root + Vec2::new(side * 0.16, 0.09) * size;
		line(c, stage, root, tip, h * 0.025, bark);
		line(c, stage, root, fork, h * 0.055, bark);
		line(c, stage, fork, centers[branch + 1], h * 0.03, bark);

		// Opposite rounded corners leave two fine points on each blade.
		for (base, inclination, length) in [
			(fork.lerp(centers[branch + 1], 0.41), -14., 0.10),
			(fork.lerp(centers[branch + 1], 0.31), 78., 0.11),
			(fork.lerp(root, 0.48), -13., 0.12),
			(fork.lerp(root, 0.36), 84., 0.10),
			(tip, 56., 0.105),
			(tip.lerp(root, 0.32), 26., 0.095),
		] {
			let axis = Rot2::degrees(side * inclination);
			let span = h * length;
			let delta = axis * Vec2::NEG_Y * span;
			let blade = c
				.spawn((
					Node {
						border_radius: BorderRadius::px(0., span, 0., span),
						border: UiRect::all(px(1.)),
						..centered(base + delta * 0.5, Vec2::splat(span * 0.71))
					},
					UiTransform::from_rotation(axis * Rot2::degrees(45.)),
					BackgroundColor(Color::srgb_u8(55, 118, 96)),
					BorderColor::all(Color::srgb_u8(99, 149, 118)),
				))
				.id();
			c.entity(stage).add_child(blade);
			line(c, stage, base, base + delta * 0.76, 1., vein);
		}
	}
}

fn board(
	c: &mut Commands,
	f: &UiFont,
	lib: &collection::Library,
	p: &Practice,
	stage: Entity,
	size: Vec2,
	images: &mut Assets<Image>,
) {
	let puzzle = p.course == Course::Puzzle;
	let duel = p.course == Course::Duel;
	let lesson = &p.lesson;
	// The pattern card leaves space around the rosette for a caption.
	// Scale that projection uniformly and center it within the practice pane.
	let key = (duel && p.step > 0) || matches!(p.basic(), Some(Basic::Owner | Basic::Route));
	let extent = size.min_element() * if key { 1.02 } else { 1.10 };
	let project = |x: f32, y: f32| {
		let point = Vec2::new(x, y);
		if duel {
			(point - Vec2::new(0.5, 0.52)) * extent
				+ size * Vec2::new(0.5, if key { 0.46 } else { 0.5 })
		} else {
			point * size
		}
	};
	let centers = lesson.sites.iter().map(|&(x, y)| project(x, y)).collect::<Vec<_>>();
	let point = |i: u8| centers[usize::from(i)];
	let mut spacing = f32::MAX;
	for (i, &a) in centers.iter().enumerate() {
		for &b in &centers[..i] {
			spacing = spacing.min(a.distance(b));
		}
	}
	let diameter = if duel {
		spacing * 0.92
	} else if puzzle {
		(size.y * 0.21).min(size.x * 0.2)
	} else {
		// A single row has extra room for the ring detail and emblem.
		let height = if centers.len() <= 3 { 0.43 } else { 0.265 };
		(size.x * 0.22).min(spacing * 0.79).min(size.y * height)
	};
	let label_size = (size.x * 0.039).clamp(13., 18.);
	let preview = edges::preview(p);
	if duel {
		// Join only the four sites in the live Seed. Home sites and the
		// three remaining pieces of a broken Seed stay visually separate.
		let mask = if lesson.gold.contains(&0) { &lesson.gold } else { &lesson.outline };
		if mask.len() == 4 && mask.contains(&0) {
			let color = if lesson.gold.contains(&0) { RUST } else { TEAL };
			let shoulder =
				mask.iter().find(|n| crate::pattern_catalog::RING_S.contains(n)).copied();
			for &site in mask.iter().filter(|&&id| id != 0 && Some(id) != shoulder) {
				line(c, stage, point(0), point(site), diameter * 0.32, color);
				if let Some(end) = shoulder {
					line(c, stage, point(end), point(site), diameter * 0.32, color);
				}
			}
		}
	} else {
		if puzzle {
			tree(c, stage, &centers, size);
		}
		if p.hint || p.solved || p.phase != 0 {
			for pair in lesson.path.windows(2) {
				line(
					c,
					stage,
					point(pair[0]),
					point(pair[1]),
					diameter * 0.20,
					if puzzle { MINT } else { GOLD },
				);
			}
		}
	}
	if duel || !lesson.edges.is_empty() {
		let img = edges::layer(p, size, &centers, project, diameter, lib.palette, preview);
		let overlay = c.spawn((ImageNode::new(images.add(img)), centered(size * 0.5, size))).id();
		c.entity(stage).add_child(overlay);
	}
	for (index, &center) in centers.iter().enumerate() {
		let i = index as u8;
		let action = Action::Site(i);
		let piece = lesson
			.pieces
			.iter()
			.find(|(id, _)| *id == i)
			.or_else(|| preview.as_ref().filter(|(id, _)| *id == i));
		let gold = lesson.gold.contains(&i) && !(puzzle && i == 0);
		let outlined = lesson.outline.contains(&i);
		let selected = p.selected == Some(action);
		let rival_fan = duel && p.step == 1 && gold;
		let target = if selected {
			if puzzle {
				MINT
			} else {
				TEAL
			}
		} else if rival_fan {
			RUST
		} else if gold {
			if puzzle {
				GOLD
			} else {
				OCHRE
			}
		} else if outlined {
			if puzzle {
				PAPER
			} else {
				TEAL
			}
		} else {
			Color::NONE
		};
		let hit = (diameter + 8.).max(44.).min(spacing - 1.5);
		let button = c
			.spawn(Node { border_radius: BorderRadius::MAX, ..centered(center, Vec2::splat(hit)) })
			.id();
		if !p.solved && p.phase == 0 && p.inspect.is_none() && !(duel && p.step == 2) {
			c.entity(button).insert((Button, ShellBtn::Lesson(action)));
		}
		c.entity(stage).add_child(button);
		let local = Vec2::splat(hit / 2.);
		if duel && selected {
			disc(c, button, local, diameter + 8., PAPER, OCHRE, 2.);
		}
		if let Some(goal) = lesson.flowers.iter().find(|g| g.node == i) {
			let tint = if goal.color == Some(TileColor::Green) {
				Color::srgb_u8(19, 127, 89)
			} else {
				Color::srgb_u8(204, 91, 25)
			};
			let d = diameter * if piece.is_some() { 1.10 } else { 0.86 };
			for k in 0..8 {
				let offset = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4);
				disc(
					c,
					button,
					local + offset * d * 0.37,
					d * 0.44,
					Color::srgb_u8(255, 226, 159),
					OCHRE,
					1.,
				);
			}
			disc(c, button, local, d * 0.56, tint, if outlined { RUST } else { PAPER }, 2.);
		} else if puzzle && (i == 2 || i == 4) {
			let leaf = c
				.spawn((
					Node {
						border_radius: BorderRadius::px(0., diameter, 0., diameter),
						border: UiRect::all(px(if gold { 3. } else { 1.5 })),
						..centered(local, Vec2::splat(diameter * 0.92))
					},
					UiTransform::from_rotation(Rot2::degrees(45.)),
					BorderColor::all(GOLD),
					BackgroundColor(Color::srgb_u8(56, 103, 69)),
				))
				.id();
			c.entity(button).add_child(leaf);
		} else if puzzle && i == 0 && piece.is_none() {
			let [r, g, b] = crate::puzzle_view::START;
			disc(c, button, local, diameter * 0.74, Color::srgb(r, g, b), INK, 2.);
			for axis in [Vec2::X, Vec2::Y] {
				let arm = axis * diameter * 0.18;
				line(c, button, local - arm, local + arm, diameter * 0.08, INK);
			}
			continue;
		} else if outlined || selected || gold {
			let heavy = selected || outlined || !duel || rival_fan;
			disc(
				c,
				button,
				local,
				diameter,
				if gold {
					GOLD
				} else if puzzle {
					FOREST
				} else {
					PAPER
				},
				target,
				if heavy { 3. } else { 1. },
			);
		}
		if let Some((_, tile)) = piece {
			let inset = if outlined || selected || gold {
				if duel {
					6.
				} else {
					10.
				}
			} else {
				0.
			};
			medallion(c, lib, button, local, *tile, diameter - inset);
		} else if lesson.flowers.iter().any(|g| g.node == i) {
			// Leave the colored flower center visible.
		} else if puzzle && i == 2 {
			let [r, g, b] = lib.palette.rgb(crate::game::TileColor::Green);
			disc(c, button, local, diameter * 0.77, Color::srgb_u8(r, g, b), GOLD, 2.);
		} else if gold
			&& (p.basic() == Some(Basic::Route) || (p.basic() == Some(Basic::Chain) && i != 6))
		{
			let start = local - Vec2::new(0.12, 0.24) * diameter;
			line(c, button, start, start + Vec2::Y * diameter * 0.5, 3., INK);
			line(
				c,
				button,
				start + Vec2::Y * diameter * 0.1,
				start + Vec2::new(0.3, 0.1) * diameter,
				diameter * 0.2,
				INK,
			);
		} else if gold {
			if outlined || !duel {
				let reach = diameter * 0.15;
				for axis in [Vec2::X, Vec2::Y] {
					line(
						c,
						button,
						local - axis * reach,
						local + axis * reach,
						(diameter * 0.045).clamp(2., 4.),
						INK,
					);
				}
				if outlined || !p.solved {
					disc(c, button, local, diameter + 7., Color::NONE, OCHRE, 1.5);
				}
			}
		} else if !outlined {
			let ink = if puzzle { PAPER } else { MUTED };
			let fill = if puzzle { FOREST } else { PAPER };
			disc(c, button, local, diameter * if duel { 0.26 } else { 0.43 }, fill, ink, 2.);
		}
		if puzzle && (i == 2 || i == 4) {
			note(
				c,
				f,
				stage,
				Vec2::new(center.x, size.y * 0.046),
				&crate::visual::ring_text(
					lib.palette,
					if i == 2 { "Green leaf" } else { "Orange leaf" },
				),
				GOLD,
				label_size.min((size.y * 0.055).max(11.)),
			);
		}
		if p.course == Course::Tactics {
			let msg = match (p.step, i) {
				(0, 0) => "Plain",
				(0, 1) => "Rosette",
				(1, 0) if p.solved => "Your bench",
				(1, 0) => "Oldest",
				(1, 1) => "Newest",
				(2, 1) => "Blue + green braid",
				(3, 1) => "Blue bead",
				(4, 1) if p.solved => "Removed",
				(4, 1) => crate::game::Emblem::TwoZagZs.display_name(),
				(_, 0) if p.solved => "Your tile",
				_ => "",
			};
			if !msg.is_empty() {
				note(
					c,
					f,
					stage,
					center + Vec2::Y * (diameter * 0.55 + label_size),
					&crate::visual::ring_text(lib.palette, msg),
					MUTED,
					label_size.min(15.),
				);
			}
		}
		if let Some(exercise) = p.basic() {
			use Basic::*;
			let message = match (exercise, i) {
				(Match | Join, 0) => edges::join_label(p, preview, 0),
				(Match | Join, 1) if preview.is_some() => "Preview",
				(Join, 2) => edges::join_label(p, preview, 2),
				(Trade, 3 | 4) if p.solved => "Removed",
				(Capture, 4) if p.solved => "Discarded",
				(Chain, 0 | 2 | 4) if piece.is_some() => "Harteld",
				(Chain, 5 | 6) if piece.is_some() => "Helper",
				(Helper | Tie | Pair | Route, 1) if piece.is_some() => "A",
				(Helper | Tie | Pair | Route, 3) if piece.is_some() => "B",
				(Owner, 0) if p.solved => "Rival",
				(Owner, 2) if p.solved => "You",
				(Swap, 1 | 2) => "Ivory",
				_ => "",
			};
			if !message.is_empty() {
				let gap = diameter * 0.5 + label_size;
				// Move the captions into the empty interior of the graph,
				// clear of the two sloping contact lanes on narrow screens.
				let offset = match (exercise, i) {
					(Helper | Tie | Pair | Route, _) | (Chain, 0 | 2 | 4) => -Vec2::Y * gap,
					_ => Vec2::Y * gap,
				};
				let pos = center + offset;
				note(
					c,
					f,
					stage,
					pos,
					&crate::visual::ring_text(lib.palette, message),
					MUTED,
					label_size,
				);
			}
		}
	}
	if let Some(contact) = &p.contact {
		let effect = match contact.effect {
			(0, 0) if contact.tied => "1 match and 1 hit cancel".to_owned(),
			(0, 0) => "No link or hit".to_owned(),
			(0, hit) => format!("Hit +{hit}"),
			(value, _) => format!("Match +{value}"),
		};
		note(c, f, stage, size * Vec2::new(0.50, 0.33), &effect, INK, label_size);
		for (i, (defense, pressure)) in contact.scores.into_iter().enumerate() {
			let pos = Vec2::new(centers[3 + i].x, size.y * 0.79);
			let color = if pressure >= defense { RUST } else { TEAL };
			note(c, f, stage, pos, &format!("{pressure} / {defense}"), color, label_size);
		}
		note(c, f, stage, size * Vec2::new(0.5, 0.94), "Pressure / defense", MUTED, label_size);
	}
	if puzzle {
		let moves = p.step + usize::from(p.solved);
		let plural = if moves == 1 { "" } else { "s" };
		note(
			c,
			f,
			stage,
			size * Vec2::new(0.5, 0.20),
			&format!("{moves} action{plural}"),
			PAPER,
			label_size,
		);
		note(c, f, stage, size * Vec2::new(0.5, 0.31), "Par 2", GOLD, label_size);
	}
	if key {
		let center = Vec2::new(size.x * 0.5, size.y - label_size * 0.68);
		let d = label_size * 0.82;
		for (offset, owner, paint) in [(-3.9, "You", PAPER), (0.6, "Rival", INK)] {
			let point = center + Vec2::X * label_size * offset;
			disc(c, stage, point, d, paint, INK, 1.5);
			note(
				c,
				f,
				stage,
				point + Vec2::X * label_size * if owner == "You" { 1.85 } else { 2.1 },
				owner,
				INK,
				label_size,
			);
		}
	}
	if duel && p.step > 0 {
		let status = if p.solved && p.step == 2 {
			"Seed held"
		} else if p.phase != 0 {
			"Seed broken"
		} else if p.step == 1 && !p.solved {
			"Rival’s Seed"
		} else {
			"Your Seed"
		};
		note(c, f, stage, Vec2::new(size.x * 0.15, label_size), status, TEAL, label_size);
	}
}
