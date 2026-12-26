//! Board annotations read the same directed arc scores and resolved outcomes
//! as search. The two parallel center contacts each get their own marker.
use super::*;
use crate::game::{ActionOutcome, EdgeChannels};

pub(super) fn effects(game: &Game, outcome: &ActionOutcome) -> Option<(String, f32)> {
	if !game.rules().is_pattern() {
		return None;
	}
	let mut notes = Vec::new();
	for (dest, verb) in
		[(CaptureDest::Discard, "discarded"), (CaptureDest::SharedGraveyard, "to shared pile")]
	{
		let count = outcome.removals.iter().filter(|r| r.dest == dest).count();
		if count > 0 {
			notes.push(format!("{count} {verb}"));
		}
	}
	if let [flip] = outcome.flips.as_slice() {
		notes.push(format!("{} flipped to {}", flip.node, flip.to_owner.label()));
	} else if !outcome.flips.is_empty() {
		notes.push(format!("{} flips", outcome.flips.len()));
	}
	if matches!(outcome.action, Action::Recover) {
		notes.push(format!("{} recovered the oldest tile", outcome.player.label()));
	}
	(!notes.is_empty()).then(|| (notes.join(" · "), 2.6))
}

pub(super) fn tile_summary(game: &Game, tile: Tile) -> Option<String> {
	let (node, _) = game.tiles().find(|(_, t)| t.id == tile.id)?;
	let (defense, pressure) = game.tile_score(node)?;
	if game.rules().solo {
		return Some(format!("Site {node}  ·  Defense {defense}  ·  Pressure {pressure}"));
	}
	let support = game.support_count(node);
	let required = tile.n_rings.saturating_sub(1);
	Some(format!("Site {node}  ·  Defense {defense}  ·  Pressure {pressure}  ·  Support {support}/{required}"))
}

pub(super) fn contact(
	commands: &mut Commands,
	font: &UiFont,
	layout: &ViewLayout,
	game: &Game,
	arc: &crate::board::ArcEdge,
	selection: Selection,
	light: Option<&visual::CaptureLight>,
) {
	// During the brief light-up, a casualty is still on screen. Show the
	// pre-removal contact that caused it, including a simultaneous trade.
	let occupant = |id| game.tile_at(id).or_else(|| light?.removed_at(id));
	let (Some(mut a), Some(mut b)) = (occupant(arc.from), occupant(arc.to)) else { return };
	let selected = matches!(selection,Selection::Piece(n) if n==arc.from || n==arc.to);
	if selection == Selection::Piece(arc.to) {
		std::mem::swap(&mut a, &mut b);
	}
	let score = game.edge_score(a, b);
	let zs = (a.emblem.is_two_zag_zs() || b.emblem.is_two_zag_zs())
		&& EdgeChannels::between_without_zs(a, b, game.rules()).extremum_score() != score;
	let affected =
		light.is_some_and(|l| [arc.from, arc.to].iter().any(|&n| l.removed_at(n).is_some()));
	if !selected && !affected && !zs {
		return;
	}
	let (label, bg) = match score {
		(m, _) if m > 0 => (format!("+{m}"), Color::srgb_u8(0, 102, 86)),
		(_, x) if x > 0 => (format!("-{x}"), Color::srgb_u8(149, 50, 21)),
		_ => ("0".into(), Color::srgb_u8(70, 83, 80)),
	};
	let pos = world_v(layout, arc.sample(3)[1]);
	let fs = if game.rules().solo {
		layout.scale * 0.31
	} else {
		(layout.tile_radius * 0.47).clamp(9., 13.)
	};
	let size = Vec2::new(fs * 1.46, fs * 1.18);
	let z = visual::Z_MARKER;
	if zs {
		let e = commands
			.spawn((
				DynamicView,
				Sprite::from_color(desk::GOLD, size + Vec2::splat(3.)),
				Transform::from_translation(pos.extend(z)),
			))
			.id();
		camera::attach_view(commands, e);
	}
	let e = commands
		.spawn((
			DynamicView,
			Sprite::from_color(bg, size),
			Transform::from_translation(pos.extend(z + 0.01)),
		))
		.id();
	camera::attach_view(commands, e);
	let e = commands
		.spawn((
			DynamicView,
			Text2d::new(label),
			ui_text_font(font, fs),
			TextColor(Color::WHITE),
			Transform::from_translation(pos.extend(z + 0.02)),
		))
		.id();
	camera::attach_view(commands, e);
}
