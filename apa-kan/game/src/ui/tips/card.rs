use super::*;

const TEAL: Color = Color::srgb_u8(6, 99, 87);
const INK: Color = Color::srgb_u8(20, 46, 43);
const MINT: Color = Color::srgb_u8(217, 237, 220);
const OCHRE: Color = Color::srgb_u8(160, 91, 10);

impl Card {
	fn copy(self) -> (&'static str, &'static str) {
		if self.menu {
			return (
				"More puzzles",
				if self.touch {
					"Swipe left or right across the featured board, or tap the arrows beside the count."
				} else {
					"Click the arrows beside the count to browse featured puzzles."
				},
			);
		}
		match (self.topic, self.touch) {
			(Topic::Zoom, true) => ("Pinch to zoom", "Spread two fingers on the board to zoom in. Pinch to zoom out."),
			(Topic::Zoom, false) => ("Zoom the board", "Scroll the mouse wheel over the board to zoom in or out."),
			(Topic::Pan, true) if self.solo && !self.narrow =>
				("Look around", "Drag the zoomed board. Tap Recenter to see the whole puzzle."),
			(Topic::Pan, true) if self.solo || self.phone =>
				("Look around", "Drag the zoomed board. Tap Fit to see the whole board."),
			(Topic::Pan, true) => ("Look around", "Drag with one finger to move around the zoomed board."),
			(Topic::Pan, false) => ("Look around", "Drag with the right mouse button to pan. Press F to fit the board."),
			(Topic::Inspect, true) => ("See the rings", "Press and hold a tile to inspect it. Tap Close when you’re done."),
			(Topic::Inspect, false) => ("See the rings", "Double-click a tile to inspect it, or focus it with Tab and press I."),
			(Topic::Swipe, true) => ("More tiles", "Swipe across the hand to see more tiles, or tap the side arrows."),
			(Topic::Swipe, false) => ("More tiles", "Click the arrows beside the hand to see more tiles."),
			(Topic::Undo, true) => ("Try another move", "Undo steps back one move. Retry restarts this puzzle."),
			(Topic::Undo, false) => ("Try another move", "Undo (Z) steps back one move. Retry (R) restarts this puzzle."),
			(Topic::Focus, _) => ("Find the action", "Fit shows the board. Last move finds the latest play. Focus tile follows your selection or becomes Focus Hold during a Hold."),
		}
	}
}

fn label(
	c: &mut Commands,
	font: &UiFont,
	title: bool,
	size: f32,
	text: &str,
	ink: Color,
) -> Entity {
	c.spawn((
		Text::new(text),
		if title { ui_title_font(font, size) } else { ui_text_font(font, size) },
		TextLayout::justify(Justify::Center),
		TextColor(ink),
		Node { max_width: percent(100), ..default() },
	))
	.id()
}

pub(super) fn draw(c: &mut Commands, font: &UiFont, card: Card) {
	let scrim = c
		.spawn((
			card,
			Node {
				position_type: PositionType::Absolute,
				width: percent(100),
				height: percent(100),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				..default()
			},
			GlobalZIndex(100),
			bevy::ui::FocusPolicy::Block,
			BackgroundColor(Color::srgba(0.025, 0.10, 0.11, 0.64)),
		))
		.id();
	if card.menu {
		c.entity(scrim).insert(DespawnOnExit(AppScreen::Shell));
	}
	let short = card.short;
	let body = c
		.spawn((
			Node {
				width: percent(94),
				max_width: px(396),
				padding: UiRect::axes(px(12), px(if short { 7 } else { 18 })),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::Center,
				row_gap: px(if short { 4 } else { 10 }),
				border_radius: BorderRadius::all(px(16)),
				..default()
			},
			BackgroundColor(desk::PAPER),
		))
		.id();
	c.entity(scrim).add_child(body);
	let (heading, copy) = card.copy();
	let title = label(c, font, true, if short { 23. } else { 28. }, heading, INK);
	let drawing = diagram(c, card);
	let message = label(c, font, false, if short { 14. } else { 16. }, copy, INK);
	c.entity(body).add_children(&[title, drawing, message]);
	if !card.solo {
		let warning = label(c, font, false, 13., "Game and clocks keep running.", OCHRE);
		c.entity(body).add_child(warning);
	}
	let controls = Control::order(card.manual);
	for row in controls.chunks(if card.manual { 3 } else { 2 }) {
		let group = c
			.spawn(Node {
				flex_direction: FlexDirection::Row,
				justify_content: JustifyContent::Center,
				column_gap: px(4),
				width: percent(100),
				..default()
			})
			.id();
		c.entity(body).add_child(group);
		for &action in row {
			let main = action == Control::GotIt;
			let selected = controls[card.focus] == action;
			let caption = match action {
				Control::GotIt => "Got it",
				Control::Try => "Try it",
				Control::Next => "Next tip",
				Control::Hide if card.hidden => "Show automatic tips",
				Control::Hide => "Hide automatic tips",
				Control::Reset => "Reset tips",
			};
			let text = label(c, font, false, 14., caption, if main { desk::PAPER } else { TEAL });
			let button = c
				.spawn((
					Button,
					action,
					Node {
						flex_grow: 1.,
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						min_height: px(if short { 38 } else { 44 }),
						border_radius: BorderRadius::all(px(9)),
						border: UiRect::all(px(2)),
						..default()
					},
					BorderColor::all(if selected { OCHRE } else { Color::NONE }),
					BackgroundColor(if main { TEAL } else { MINT }),
				))
				.add_child(text)
				.id();
			c.entity(group).add_child(button);
		}
	}
}

// Static diagrams stay legible with reduced motion and on a paused frame.
// Rounded strokes form the finger pads, mouse wheel and direction arrows.
fn diagram(c: &mut Commands, card: Card) -> Entity {
	let root = c
		.spawn((
			Node { width: px(168), height: px(54), border_radius: BorderRadius::MAX, ..default() },
			BackgroundColor(MINT),
		))
		.id();
	let mut mark = |x: f32, y: f32, w: f32, h: f32, angle: f32, color| {
		let part = c
			.spawn((
				Node {
					position_type: PositionType::Absolute,
					left: px(x - w / 2.),
					top: px(y - h / 2.),
					width: px(w),
					height: px(h),
					border_radius: BorderRadius::MAX,
					..default()
				},
				UiTransform::from_rotation(Rot2::degrees(angle)),
				BackgroundColor(color),
			))
			.id();
		c.entity(root).add_child(part);
	};
	let mouse = !card.touch && matches!(card.topic, Topic::Pan | Topic::Zoom | Topic::Inspect);
	let pinch = card.touch && card.topic == Topic::Zoom;
	if mouse {
		mark(84., 27., 28., 42., 0., TEAL);
		mark(84., 27., 23., 37., 0., desk::PAPER);
		let x = match card.topic {
			Topic::Pan => 90.,
			Topic::Inspect => 78.,
			_ => 84.,
		};
		mark(x, 18., 6., 14., 0., OCHRE);
	} else if pinch || matches!(card.topic, Topic::Inspect | Topic::Pan | Topic::Swipe) {
		let offsets: &[f32] = if pinch { &[-1., 1.] } else { &[0.] };
		for &dx in offsets {
			mark(84. + dx * 20., 18., 26., 26., 0., TEAL);
			mark(84. + dx * 20., 18., 21., 21., 0., desk::PAPER);
			mark(84. + dx * 17., 31., 14., 33., dx * 14., OCHRE);
			mark(84. + dx * 17., 31., 10., 29., dx * 14., desk::GOLD);
		}
	} else {
		for r in [30., 21., 10.] {
			mark(84., 27., r, r, 0., if r == 21. { desk::PAPER } else { TEAL });
		}
	}
	for sign in [-1., 1.] {
		if card.topic == Topic::Undo && sign > 0. {
			continue;
		}
		let x = 84. + sign * 62.;
		if card.topic == Topic::Inspect {
			for dy in [-1., 0., 1.] {
				mark(84. + sign * 31., 27. + dy * 11., 10., 3., sign * dy * 32., TEAL);
			}
		} else {
			mark(x - sign * 10., 27., 22., 3., 0., TEAL);
			for dy in [-1., 1.] {
				mark(x - sign * 4., 27. + dy * 4., 14., 3., -sign * dy * 45., TEAL);
			}
		}
	}
	root
}
