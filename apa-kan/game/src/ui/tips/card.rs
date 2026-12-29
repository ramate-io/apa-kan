//! The rim is a single nine-slice. Only the compact tooltip and its
//! optional Help controls receive pointer events.
use super::*;
use bevy::ui::widget::NodeImageMode;
use bevy::ui::FocusPolicy;

const ORANGE: Color = Color::srgb_u8(181, 65, 10);
const TEAL: Color = Color::srgb_u8(6, 99, 87);
const HEIGHT: f32 = 44.;
const MARGIN: f32 = 12.;
const TAIL: f32 = 11.;
const MENU_WIDTH: f32 = 176.;
const MENU_HEIGHT: f32 = HEIGHT * Control::ITEMS.len() as f32;
const CLOCK_NOTE: f32 = 22.;

pub(super) fn rim(images: &mut Assets<Image>) -> Handle<Image> {
	// Square outer corners. The transparent opening starts 7px in and
	// follows a 22px quarter circle. Only the curved edge is antialiased.
	let img = image::RgbaImage::from_fn(64, 64, |x, y| {
		let inset = Vec2::new(x.min(63 - x) as f32, y.min(63 - y) as f32);
		let d = (Vec2::splat(28.5) - inset).max(Vec2::ZERO).length();
		image::Rgba([198, 76, 12, ((d - 21.5).clamp(0., 1.) * 255.) as u8])
	});
	images.add(Image::from_dynamic(
		image::DynamicImage::ImageRgba8(img),
		true,
		RenderAssetUsages::RENDER_WORLD,
	))
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Placement {
	origin: IVec2,
	size: IVec2,
	pointer: Option<IVec2>,
	tools: Option<IVec2>,
}

impl Card {
	pub(super) fn in_header(self, l: desk::Layout) -> bool {
		self.solo && (self.placement.origin.y as f32) < l.puzzle_viewport().min.y
	}

	fn copy(self) -> (&'static str, f32) {
		if self.menu {
			return if self.touch {
				("Swipe or tap the arrows", 226.)
			} else {
				("Use the arrows to browse", 238.)
			};
		}
		match (self.topic, self.touch) {
			(Topic::Zoom, true) => ("Pinch to zoom", 154.),
			(Topic::Zoom, false) => ("Scroll to zoom", 154.),
			(Topic::Pan, true) => ("Drag to pan", 142.),
			(Topic::Pan, false) => ("Right-drag to pan", 188.),
			(Topic::Fit, _) => ("Fit the whole board", 194.),
			(Topic::Inspect, true) => ("Hold to inspect", 144.),
			(Topic::Inspect, false) => ("Double-click to inspect", 222.),
			(Topic::Swipe, true) => ("Swipe to see more tiles", 225.),
			(Topic::Swipe, false) => ("Use the arrows for more tiles", 265.),
			(Topic::Undo, true) => ("Undo a move. Retry restarts.", 248.),
			(Topic::Undo, false) => ("Undo (Z) or restart (R)", 222.),
			(Topic::Focus, _) => ("Fit, last move or focus tile", 245.),
		}
	}

	pub(super) fn position(mut self, l: desk::Layout, anchor: Option<Rect>) -> Self {
		let bounds = if self.menu {
			Rect::new(0., 56., l.w, l.h - 64.)
		} else {
			l.board_viewport(self.solo)
		};
		let width = self.copy().1 + if self.manual { HEIGHT } else { 0. };
		let size = Vec2::new(width.min(l.w - 2. * MARGIN).max(32.), HEIGHT);
		let viewport = Vec2::new(l.w, l.h);
		let limit = viewport - size - Vec2::splat(MARGIN);
		let center = anchor.map(|a| a.center()).unwrap_or(bounds.center());
		let clamp = |p: Vec2| p.min(limit).max(Vec2::splat(MARGIN));
		let mut pointer = None;
		// Pick the larger gutter around the fitted board. In landscape
		// the bottom edge can run right through the playable center.
		let note = if self.manual && !self.solo { CLOCK_NOTE } else { 0. };
		let edge = bounds.max.y.min(l.h - MARGIN);
		let bottom = edge - HEIGHT - 10. - note;
		let side = bounds.max.x - size.x - 24.;
		let mut pos = if !self.menu && bounds.width() > bounds.height() {
			let y = if side < bounds.center().x + bounds.height() * 0.5 {
				bounds.min.y + 10.
			} else {
				(bounds.center().y - HEIGHT * 0.5).min(bottom)
			};
			Vec2::new(side, y.max(bounds.min.y + 6.))
		} else if self.solo && !self.menu && l.w < 765. && bottom < l.h * 0.5 + l.w * 0.5 - 10. {
			// On a short portrait screen borrow the title row, as for Fit.
			Vec2::new((l.w - size.x) * 0.5, 64.)
		} else {
			Vec2::new(bounds.center().x - size.x * 0.5, bottom)
		};
		if let Some(a) = anchor {
			let left = Vec2::new(a.min.x - TAIL - size.x, center.y - HEIGHT * 0.5);
			let right = Vec2::new(a.max.x + TAIL, left.y);
			let below = Vec2::new(center.x - size.x * 0.5, a.max.y + TAIL);
			let above = Vec2::new(below.x, a.min.y - TAIL - HEIGHT);
			// Favor a lateral label for on-board tiles. Fit and
			// Undo must have a vertical pointer so adjacent controls stay clear.
			let on_board = self.topic == Topic::Inspect && bounds.contains(center);
			if on_board && left.x >= MARGIN {
				pos = clamp(left);
				pointer = Some(pos + Vec2::new(size.x, HEIGHT * 0.5));
			} else if on_board && right.x <= limit.x {
				pos = clamp(right);
				pointer = Some(pos + Vec2::new(0., HEIGHT * 0.5));
			} else {
				let up = above.y >= bounds.min.y
					&& (center.y >= bounds.center().y || below.y + HEIGHT > bounds.max.y);
				pos = clamp(if up { above } else { below });
				pointer = Some(Vec2::new(
					center.x.clamp(pos.x + 16., pos.x + size.x - 16.),
					pos.y + if up { HEIGHT } else { 0. },
				));
			}
		}
		pos = clamp(pos);
		let tools = self.focus.expanded().then(|| {
			// Keep the tip and its pointer stationary while the options open.
			let right = pos.x + size.x;
			let mut x = (right - MENU_WIDTH).max(MARGIN);
			// A landscape toolbar tip can straddle the board. If the caret
			// has room on its right, align the menu with its left edge.
			let board_right = bounds.center().x + bounds.height() * 0.5;
			if right - HEIGHT >= board_right && x < board_right {
				x = (right - HEIGHT).min(l.w - MARGIN - MENU_WIDTH).max(x);
			}
			let below = pos.y + HEIGHT + note + 4.;
			let above = pos.y - MENU_HEIGHT - 4.;
			let points_down = pointer.is_some_and(|tip| tip.y == pos.y + HEIGHT);
			let y = if above >= MARGIN && (points_down || below + MENU_HEIGHT > l.h - MARGIN) {
				above
			} else {
				below
			};
			Vec2::new(x, y).round().as_ivec2()
		});
		self.placement = Placement {
			origin: pos.round().as_ivec2(),
			size: size.as_ivec2(),
			pointer: pointer.map(|v| v.round().as_ivec2()),
			tools,
		};
		self
	}
}

fn area(point: IVec2) -> Node {
	Node {
		position_type: PositionType::Absolute,
		left: px(point.x as f32),
		top: px(point.y as f32),
		..default()
	}
}

fn label(c: &mut Commands, font: &UiFont, caption: &str, size: f32, color: Color) -> Entity {
	c.spawn((Text::new(caption), ui_text_font(font, size), TextColor(color), TextLayout::no_wrap()))
		.id()
}

pub(super) fn draw(c: &mut Commands, font: &UiFont, card: Card, rim: &Handle<Image>) {
	let root = c
		.spawn((
			card,
			Node {
				position_type: PositionType::Absolute,
				width: percent(100),
				height: percent(100),
				..default()
			},
			ImageNode {
				image: rim.clone(),
				image_mode: NodeImageMode::Sliced(TextureSlicer {
					border: BorderRect::all(30.),
					..default()
				}),
				..default()
			},
			GlobalZIndex(100),
			FocusPolicy::Pass,
		))
		.id();
	if card.menu {
		c.entity(root).insert(DespawnOnExit(AppScreen::Shell));
	}
	let Placement { origin, size, pointer, tools } = card.placement;
	if let Some(tip) = pointer {
		let tail = c
			.spawn((
				Node { width: px(14), height: px(14), ..area(tip - IVec2::splat(7)) },
				UiTransform::from_rotation(Rot2::degrees(45.)),
				BackgroundColor(ORANGE),
				FocusPolicy::Pass,
			))
			.id();
		c.entity(root).add_child(tail);
	}
	let tip = c
		.spawn((
			Node {
				width: px(size.x as f32),
				height: px(HEIGHT),
				border_radius: BorderRadius::all(px(9)),
				..area(origin)
			},
			BackgroundColor(ORANGE),
		))
		.id();
	c.entity(root).add_child(tip);
	let close = c
		.spawn((
			Button,
			Control::Close,
			Node {
				flex_grow: 1.,
				height: percent(100),
				padding: UiRect::horizontal(px(11)),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::SpaceBetween,
				..default()
			},
		))
		.id();
	let caption = label(c, font, card.copy().0, 14., Color::WHITE);
	let cross = label(c, font, "×", 22., Color::WHITE);
	c.entity(close).add_children(&[caption, cross]);
	c.entity(tip).add_child(close);
	if !card.manual {
		return;
	}
	// Draw the chevron with strokes so it works with every UI font.
	let caret = c
		.spawn((
			Button,
			Control::Options,
			Name::new("Tip options"),
			Node {
				width: px(HEIGHT),
				height: px(HEIGHT),
				flex_shrink: 0.,
				border_radius: BorderRadius::right(px(9)),
				..default()
			},
			BackgroundColor(if card.focus == Control::Close {
				Color::NONE
			} else {
				Color::srgba(0., 0., 0., 0.16)
			}),
		))
		.id();
	c.entity(tip).add_child(caret);
	let divider = c
		.spawn((
			Node { width: px(1), height: px(22), ..area(IVec2::new(0, 11)) },
			BackgroundColor(Color::srgba(1., 1., 1., 0.42)),
		))
		.id();
	c.entity(caret).add_child(divider);
	for sign in [-1, 1] {
		let angle = if tools.is_some() { 40. } else { -40. };
		let stroke = c
			.spawn((
				Node {
					width: px(9),
					height: px(2),
					border_radius: BorderRadius::MAX,
					..area(IVec2::new(18 + sign * 3, 21))
				},
				UiTransform::from_rotation(Rot2::degrees(angle * sign as f32)),
				BackgroundColor(Color::WHITE),
			))
			.id();
		c.entity(caret).add_child(stroke);
	}
	if !card.solo {
		let warning = label(c, font, "Game and clocks keep running.", 13., desk::INK);
		c.entity(warning).insert((
			Node {
				height: px(CLOCK_NOTE),
				padding: UiRect::horizontal(px(6)),
				..area(origin + IVec2::new(0, size.y))
			},
			BackgroundColor(desk::PAPER),
		));
		c.entity(root).add_child(warning);
	}
	let Some(point) = tools else { return };
	let menu = c
		.spawn((
			Node {
				width: px(MENU_WIDTH),
				height: px(MENU_HEIGHT),
				flex_direction: FlexDirection::Column,
				border_radius: BorderRadius::all(px(8)),
				..area(point)
			},
			BackgroundColor(desk::PAPER),
		))
		.id();
	c.entity(root).add_child(menu);
	for control in Control::ITEMS {
		let text = match control {
			Control::Next => "Next tip",
			Control::Hide if card.hidden => "Show automatic tips",
			Control::Hide => "Hide automatic tips",
			Control::Reset => "Reset tips",
			_ => continue,
		};
		let selected = card.focus == control;
		let caption = label(c, font, text, 14., if selected { Color::WHITE } else { TEAL });
		let button = c
			.spawn((
				Button,
				control,
				Node {
					height: px(HEIGHT),
					padding: UiRect::horizontal(px(12)),
					align_items: AlignItems::Center,
					border_radius: BorderRadius::all(px(7)),
					..default()
				},
				BackgroundColor(if selected { TEAL } else { Color::NONE }),
			))
			.add_child(caption)
			.id();
		c.entity(menu).add_child(button);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn tip(topic: Topic, manual: bool) -> Card {
		Card {
			menu: false,
			topic,
			focus: Control::Close,
			manual,
			touch: true,
			hidden: false,
			solo: true,
			placement: default(),
		}
	}

	#[test]
	fn anchor_leaves_the_guardian_and_edge_gutters_clear() {
		for (w, h) in [(320., 640.), (390., 844.), (844., 390.), (1280., 800.)] {
			let l = desk::Layout::new(w, h);
			let target = Rect::from_center_size(Vec2::new(w, h) * 0.5, Vec2::splat(44.));
			let p = tip(Topic::Inspect, false).position(l, Some(target)).placement;
			let label = Rect::from_corners(p.origin.as_vec2(), (p.origin + p.size).as_vec2());
			assert!(label.min.x >= MARGIN && label.max.x <= w - MARGIN);
			assert!(label.min.y >= MARGIN && label.max.y <= h - MARGIN);
			assert!(label.intersect(target).is_empty());
			assert!(p.pointer.is_some() && p.tools.is_none());
			if w == 390. {
				assert!(label.max.x < target.min.x);
			}
		}
	}

	#[test]
	fn pan_tip_uses_the_margin_after_rotation_and_the_title_on_short_phones() {
		for (w, h) in [(844., 390.), (667., 375.), (320., 640.), (390., 844.)] {
			let l = desk::Layout::new(w, h);
			let p = tip(Topic::Pan, true).position(l, None).placement;
			let label = Rect::from_corners(p.origin.as_vec2(), (p.origin + p.size).as_vec2());
			let v = l.board_viewport(true);
			let board =
				Rect::from_center_size(v.center(), Vec2::splat(v.size().min_element() - 36.));
			assert!(label.intersect(board).is_empty());
			assert!(p.tools.is_none());
			if w > h {
				assert!(label.min.x > board.max.x);
			}
		}
	}

	#[test]
	fn dropdown_fits_above_or_below_without_moving_the_tip() {
		for (w, h) in [(320., 640.), (390., 844.), (844., 390.), (1280., 800.)] {
			let l = desk::Layout::new(w, h);
			for topic in [Topic::Pan, Topic::Undo, Topic::Zoom] {
				let target = (topic == Topic::Undo).then_some(Rect::new(66., 9., 112., 53.));
				let mut card = tip(topic, true).position(l, target);
				let closed = card.placement;
				assert!(closed.tools.is_none());
				card.focus = Control::Next;
				let open = card.position(l, target).placement;
				assert_eq!(closed.origin, open.origin);
				let start = open.tools.unwrap().as_vec2();
				let end = start + Vec2::new(MENU_WIDTH, MENU_HEIGHT);
				assert!(start.min_element() >= MARGIN);
				assert!(end.x <= w - MARGIN && end.y <= h - MARGIN);
				assert!(start.y >= open.origin.y as f32 + HEIGHT || end.y <= open.origin.y as f32);
			}
		}
	}

	#[test]
	fn landscape_dropdown_opens_beside_the_board() {
		let l = desk::Layout::new(844., 390.);
		let mut card = tip(Topic::Undo, true);
		card.focus = Control::Next;
		let undo = Rect::new(398., 9., 466., 53.);
		let open = card.position(l, Some(undo)).placement;
		let board = l.board_viewport(true);
		assert!(open.tools.unwrap().x as f32 > board.center().x + board.height() * 0.5);
	}

	#[test]
	fn toolbar_pointer_clears_the_button_and_stays_inside_the_window() {
		let l = desk::Layout::new(320., 640.);
		let target = Rect::new(66., 9., 112., 53.);
		let p = tip(Topic::Undo, true).position(l, Some(target)).placement;
		assert!(p.origin.x >= 12 && p.origin.x + p.size.x <= 308);
		assert!(p.origin.y > 53 && p.origin.y + p.size.y <= 112);
		assert_eq!(p.pointer, Some(IVec2::new(89, p.origin.y)));
	}
}
