//! Lesson screens live inside the existing shell. The board is a passive
//! projection of the current exercise. Only the practice layer changes it.
use super::{learn::Screen, page::*, *};
use crate::characters::CharacterId;
use crate::game::{CaptureMark, Player, Tile, TileColor};
use crate::tutorial::{Action, Course, Practice};
use crate::ui::ui_text_font;

const SAGE: Color = Color::srgb_u8(121, 156, 142);
const FOREST: Color = Color::srgb_u8(15, 59, 53);
const OCHRE: Color = Color::srgb_u8(162, 98, 10);
const MINT: Color = Color::srgb_u8(112, 218, 176);

/// The cover previews the three practice characters, independently of any deck.
pub(super) fn cover() -> [Tile; 3] {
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
) {
	let mobile = size.x < MOBILE_WIDTH;
	let header_h = if mobile { MOBILE_HEADER } else { HEADER };
	let margin = (size.x * 0.043).max((size.x - 1260.) / 2.);
	let width = size.x - 2. * margin;
	let playing = shell.practice.is_some();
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
	if playing {
		let skip = control(c, font, "Skip", Action::Skip, Style::Link);
		c.entity(header).add_child(skip);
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
		c.entity(footer).add_children(&[back, exit]);
		c.entity(frame).add_child(footer);
	}

	let available = size.y - header_h - if playing { 52. } else { 0. };
	let gap = if mobile { 10. } else { width * 0.04 };
	let board_width = if mobile { width.min(476.) } else { width * 0.57 - gap };
	let text_width = if mobile { board_width } else { width * 0.43 };
	let small = size.y < 680. || size.x < 360.;
	let landscape = !mobile && size.y < 510.;
	let content = c
		.spawn(Node {
			width: px(if mobile { board_width } else { width }),
			min_height: px(available.max(0.)),
			padding: UiRect::vertical(px(if mobile || landscape { 8. } else { 20. })),
			align_items: AlignItems::Center,
			justify_content: JustifyContent::Center,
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
		let shape = match (p.course, p.step) {
			(Course::Duel, _) => 1.,
			(Course::Basics, 1) => 0.45,
			(Course::Basics, 0) => 0.85,
			_ => 0.8,
		};
		let h = if mobile && p.course == Course::Duel {
			// Reserve room for the hand and retry controls on short phones.
			board_width.min((available - 271.).max(245.))
		} else if mobile {
			(board_width * shape).min(available * if small { 0.38 } else { 0.54 }).max(156.)
		} else {
			(board_width * shape).min((available - if landscape { 16. } else { 52. }).max(222.))
		};
		let dimensions = Vec2::new(board_width, h);
		let stage = canvas(c, dimensions, if p.course == Course::Puzzle { FOREST } else { PAPER });
		if p.course == Course::Basics && p.step == 0 {
			anatomy(c, font, library, characters, p, stage, dimensions);
		} else {
			board(c, font, library, p, stage, dimensions);
		}
		instructions(c, font, library, p, panel, w, small);
		stage
	} else {
		landing(c, font, shell, panel, w);
		let h = (board_width * 0.77).min(available * if mobile { 0.36 } else { 0.9 }).max(132.);
		let stage = canvas(c, Vec2::new(board_width, h), PAPER);
		let d = (board_width * 0.39).min(h * 0.54);
		let center = Vec2::new(board_width * 0.5, h * 0.5);
		for i in [1.42, 1.82] {
			disc(c, stage, center, d * i, Color::NONE, RULE, 1.);
		}
		let tiles = cover();
		for (i, x, y, scale) in [(0, -0.83, 0.19, 0.65), (2, 0.83, -0.19, 0.65), (1, 0., 0., 1.)] {
			let pos = center + Vec2::new(x, y) * d;
			disc(c, stage, pos, d * scale + 14., PAPER, if i == 1 { GOLD } else { SAGE }, 2.);
			medallion(c, library, stage, pos, tiles[i], d * scale);
		}
		stage
	};
	c.entity(content).add_children(&[stage, panel]);
	c.entity(root).add_child(content);
}

fn landing(c: &mut Commands, f: &UiFont, shell: &ShellState, panel: Entity, width: f32) {
	let flow = &shell.learn;
	let welcome = flow.screen == Screen::Welcome;
	let help = flow.screen == Screen::Help;
	let title = if welcome {
		"Learn by playing"
	} else if help {
		"Learn to play"
	} else {
		"What shall we play?"
	};
	let header = heading(c, f, title, (width * 0.106).clamp(30., 53.));
	c.entity(panel).add_child(header);
	if welcome {
		let text = copy(c, f, "Start with one tile. In six short lessons, you’ll learn to read a board, make a capture and trade places.", INK);
		c.entity(panel).add_child(text);
	}
	for (course, name, subtitle) in [
		(Course::Basics, "Learn the basics", "Six short lessons"),
		(Course::Puzzle, "Puzzles", "Fill the last leaf"),
		(Course::Duel, "Head-to-Head", "Break a Fan and hold your own"),
	] {
		if (course == Course::Basics && !welcome && !help) || (course != Course::Basics && welcome)
		{
			continue;
		}
		let short = if course == Course::Basics { "Basics" } else { name };
		let label = if welcome {
			name.to_owned()
		} else if let Some(index) = flow.resume(course) {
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
			if welcome { Style::Primary } else { Style::Action },
		);
		c.entity(panel).add_child(b);
	}
	if welcome {
		let modes = control(c, f, "Choose a mode tutorial", Action::Choose, Style::Action);
		c.entity(panel).add_child(modes);
	}
	let close = if help {
		("Back", Action::Exit)
	} else if welcome {
		("Skip tutorial", Action::Skip)
	} else {
		("Later", Action::Skip)
	};
	let end = control(c, f, close.0, close.1, Style::Link);
	c.entity(panel).add_child(end);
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
	};
	let n = p.course.len();
	let section = caption(c, f, &format!("{name}   /   {} of {n}", p.step + 1));
	let progress = row(c, 5.);
	for i in 0..n {
		let segment = c
			.spawn((
				Node {
					height: px(4),
					flex_grow: 1.,
					border_radius: BorderRadius::MAX,
					..default()
				},
				BackgroundColor(if i <= p.step { TEAL } else { RULE }),
			))
			.id();
		c.entity(progress).add_child(segment);
	}
	let heading = heading(c, f, p.lesson.title, (w * 0.092).clamp(27., 44.));
	c.entity(panel).add_children(&[section, progress, heading]);
	if let Some(tile) = p.inspect {
		let text = tile
			.ring_colors()
			.iter()
			.enumerate()
			.map(|(i, color)| format!("{} {}", color.name(), tile.ring_type_at(i).name()))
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
	let message = if !lib.characters && p.course == Course::Basics && p.step == 0 {
		if p.solved {
			"Two dots mean two steps. The back shows who owns the tile. The rings show its colors."
		} else if !p.feedback.is_empty() || p.hint {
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
	if p.solved || p.phase != 0 {
		let label = match (p.solved, p.course, p.step + 1 == n) {
			(true, Course::Puzzle, true) => "Open Puzzles",
			(true, Course::Duel, true) => "Open Head-to-Head",
			_ => "Continue",
		};
		let next = control(c, f, label, Action::Next, Style::Primary);
		let retry = control(c, f, "Try again", Action::Retry, Style::Link);
		c.entity(panel).add_children(&[next, retry]);
		return;
	}
	if p.course == Course::Basics && p.step == 0 {
		let answers = row(c, 8.);
		for i in 1..=3 {
			let b = control(
				c,
				f,
				&i.to_string(),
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
					BorderColor::all(if active { TEAL } else { RULE }),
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
			let letter = caption(c, f, label);
			c.entity(choice).add_children(&[face, letter]);
			if !single {
				let colors = if p.step == 2 {
					format!(
						"{} {}",
						tile.rings[1].name(),
						if tile.ring_is_zag(1) { "zigzag" } else { "plain" }
					)
				} else {
					format!("{} / {}", tile.rings[0].name(), tile.rings[1].name())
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
	c.entity(face).insert(centered(pos, Vec2::splat(d)));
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
	let d = (size.x * 0.54).min(size.y * 0.65);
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
		("Green ring", Vec2::new(0.31, -0.31), Vec2::new(0.85, 0.075), TEAL),
		("Orange ring", Vec2::new(0.32, 0.18), Vec2::new(0.84, 0.85), RUST),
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
		note(c, f, stage, label, text, color, label_size);
	}
	if highlight {
		let marks = c
			.spawn((
				Node {
					border_radius: BorderRadius::MAX,
					border: UiRect::all(px(2.)),
					..centered(
						center + Vec2::Y * (d * if characters { 0.4 } else { 0. }),
						Vec2::new(if characters { 0.56 } else { 0.39 }, 0.22) * d,
					)
				},
				BorderColor::all(OCHRE),
			))
			.id();
		c.entity(stage).add_child(marks);
	}
}

/// Reuse the Grove crown leaf proportions and branch palette on the
/// miniature. Only the thick ivory strokes are playable edges.
fn tree(c: &mut Commands, stage: Entity, centers: &[Vec2], size: Vec2) {
	let [r, g, b] = crate::tree_art::IVORY;
	let ivory = Color::srgb(r, g, b);
	for (i, leaf) in crate::grove_tree::crown_leaves().enumerate() {
		let branch = if i < 4 { 1 } else { 3 };
		let side = if branch == 1 { -1. } else { 1. };
		let at = centers[branch].lerp(centers[if i % 4 < 2 { 0 } else { branch + 1 }], 0.44);
		let angle = if i % 2 == 0 { Vec2::new(side, -0.15) } else { Vec2::new(-side * 0.23, -1.) };
		let span = leaf.length as f32 * size.y * 0.18;
		let width = leaf.width as f32 * size.y * 0.14;
		let blade = c
			.spawn((
				Node {
					border_radius: BorderRadius::px(width, 0., width, 0.),
					..centered(at + angle * span * 0.5, Vec2::new(span, width))
				},
				UiTransform::from_rotation(Rot2::radians(angle.to_angle())),
				BackgroundColor(Color::srgb_u8(71, 128, 94)),
			))
			.id();
		c.entity(stage).add_child(blade);
	}
	for side in [-1., 1.] {
		let tip = centers[0] + Vec2::new(side * 0.18, 0.08) * size;
		line(c, stage, centers[0], tip, 3., ivory);
		line(c, stage, tip, tip + Vec2::new(side * 0.11, 0.) * size, 2., ivory);
	}
}

fn board(
	c: &mut Commands,
	f: &UiFont,
	lib: &collection::Library,
	p: &Practice,
	stage: Entity,
	size: Vec2,
) {
	let puzzle = p.course == Course::Puzzle;
	let duel = p.course == Course::Duel;
	let lesson = &p.lesson;
	// The pattern card leaves space around the rosette for a caption.
	// Scale that projection uniformly and center it within the practice pane.
	let extent = size.min_element() * 1.12;
	let project = |x: f32, y: f32| {
		let point = Vec2::new(x, y);
		if duel {
			(point - Vec2::new(0.5, 0.52)) * extent + size * 0.5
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
		(size.x * 0.22).min(spacing * 0.79).min(size.y * 0.265)
	};
	let label_size = (size.x * 0.039).clamp(13., 18.);
	if duel {
		for (x, y, r) in crate::pattern_cards::mini_circles(1., 1.) {
			disc(
				c,
				stage,
				project(x, y),
				r * 2. * extent,
				Color::NONE,
				SAGE,
				if size.x < 400. { 1. } else { 2. },
			);
		}
		// Join only the four sites in the live Fan. Home sites and the
		// three remaining pieces of a broken Fan stay visually separate.
		let mask = if lesson.gold.contains(&0) { &lesson.gold } else { &lesson.outline };
		if mask.len() == 4 && mask.contains(&0) {
			let color = if lesson.gold.contains(&0) { RUST } else { TEAL };
			for &site in mask.iter().filter(|&&id| id != 0) {
				line(c, stage, point(0), point(site), diameter * 0.32, color);
			}
		}
	} else {
		if puzzle {
			tree(c, stage, &centers, size);
		}
		for &(a, b) in &lesson.edges {
			let path = (p.hint || p.solved || p.phase != 0)
				&& lesson.path.windows(2).any(|pair| pair == [a, b] || pair == [b, a]);
			let (weight, color) =
				if p.course == Course::Basics && p.step == 1 && p.solved {
					let color = if a == 0 || b == 0 { TileColor::Green } else { TileColor::Orange };
					let [r, g, b] = crate::ui::art::pigment_rgb(color, false);
					(7., Color::srgb_u8(r, g, b))
				} else if p.course == Course::Basics
					&& p.step == 2 && p.phase != 0
					&& a.min(b) == 3
					&& a.max(b) == 4
				{
					(7., RUST)
				} else if p.course == Course::Basics
					&& p.step == 4 && (p.selected == Some(Action::Site(1)) || p.hint)
					&& a.min(b) == 0
					&& a.max(b) == 1
				{
					(7., TEAL)
				} else if path {
					(6., if puzzle { MINT } else { TEAL })
				} else if puzzle {
					(5., PAPER)
				} else {
					(3., SAGE)
				};
			line(c, stage, point(a), point(b), weight, color);
		}
	}
	for (index, &center) in centers.iter().enumerate() {
		let i = index as u8;
		let action = Action::Site(i);
		let piece = lesson.pieces.iter().find(|(id, _)| *id == i);
		let gold = lesson.gold.contains(&i);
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
		if outlined || selected || gold {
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
		} else if puzzle && i == 2 {
			disc(c, button, local, diameter - 10., Color::srgb_u8(38, 147, 90), PAPER, 2.);
		} else if gold && p.course == Course::Basics && p.step == 3 {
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
				disc(c, button, local, diameter * 0.66, Color::NONE, OCHRE, 2.);
				disc(c, button, local, diameter * 0.14, OCHRE, Color::NONE, 0.);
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
				Vec2::new(center.x, size.y * 0.067),
				if i == 2 { "Green" } else { "Orange" },
				PAPER,
				label_size,
			);
		}
		if p.course == Course::Basics {
			let message = match (p.step, i) {
				(1, 0) => "Green",
				(1, 2) => "Orange",
				(2, 3 | 4) if p.phase != 0 => "1 hit",
				(2, 4) if p.solved => "Discarded",
				(4, 1) if piece.is_some() => "A",
				(4, 3) => "B",
				(5, 1 | 2) => {
					if piece.is_some_and(|(_, tile)| tile.owner == Player::One) {
						"Ivory"
					} else {
						"Charcoal"
					}
				}
				_ => "",
			};
			if !message.is_empty() {
				let y = if matches!(p.step, 2 | 4) { -1. } else { 1. };
				let pos = center + Vec2::Y * y * (diameter * 0.5 + label_size);
				note(c, f, stage, pos, message, MUTED, label_size);
			}
		}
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
	if duel && p.step > 0 {
		let status = if p.solved && p.step == 2 {
			"Fan held"
		} else if p.phase != 0 {
			"Fan broken"
		} else if p.step == 1 && !p.solved {
			"Your reply"
		} else {
			"Rival’s reply"
		};
		note(c, f, stage, Vec2::new(size.x * 0.15, label_size), status, TEAL, label_size);
	}
}
