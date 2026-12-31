//! Board annotations read the same directed arc scores and resolved outcomes
//! as search. The two parallel center contacts each get their own marker.
use super::*;
use crate::game::{ActionOutcome, EdgeChannels};

pub(super) fn effects(game: &Game, outcome: &ActionOutcome) -> Option<(String, f32)> {
	if game.rules().solo && game.board().name() == "Moon Pass" && outcome.emblem.crescent_saves > 0
	{
		return Some(("One zag. The crescent breaks the tie.".into(), 5.));
	}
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

/// Keep values in the inspector so selecting a tile never covers a
/// short arc's marker. Count both petals even for the same neighbor.
pub(super) fn contacts(game: &Game, tile: Tile) -> Option<String> {
	let (node, _) = game.tiles().find(|(_, t)| t.id == tile.id)?;
	let mut scores = std::collections::BTreeMap::new();
	for neighbor in game.board().incident_others(node).filter_map(|n| game.tile_at(n)) {
		let (m, x) = game.edge_score(tile, neighbor);
		*scores.entry(m - x).or_insert(0) += 1;
	}
	let values = scores
		.iter()
		.rev()
		.map(|(value, count)| {
			let label = if *value == 0 { "0".to_owned() } else { format!("{value:+}") };
			if *count > 1 {
				format!("{count} × {label}")
			} else {
				label
			}
		})
		.collect::<Vec<_>>();
	(!values.is_empty()).then(|| values.join("   ·   "))
}

pub(super) fn contact(
	commands: &mut Commands,
	font: &UiFont,
	layout: &ViewLayout,
	game: &Game,
	arc: &crate::board::ArcEdge,
	light: &visual::CaptureLight,
) {
	// During the brief light-up, a casualty is still on screen. Show the
	// pre-removal contact that caused it, including a simultaneous trade.
	if ![arc.from, arc.to].iter().any(|&n| light.removed_at(n).is_some()) {
		return;
	}
	let occupant = |id| game.tile_at(id).or_else(|| light.removed_at(id));
	let (Some(a), Some(b)) = (occupant(arc.from), occupant(arc.to)) else { return };
	let score = game.edge_score(a, b);
	let zs = (a.emblem.is_two_zag_zs() || b.emblem.is_two_zag_zs())
		&& EdgeChannels::between_without_zs(a, b, game.rules()).extremum_score() != score;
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

/// Called only after MOVE, SWAP and return-window checks have rejected
/// the tap. Never intercept a new placement or switching to another tile.
pub(super) fn missed_landing(g: &Game, from: NodeId, to: NodeId) -> Option<String> {
	if !g.rules().solo || g.tile_at(to).is_some() || g.add_target_nodes().contains(&to) {
		return None;
	}
	let tile = g.tile_at(from)?;
	let message = if g.crown_slots().iter().any(|s| s.node == to && !s.accepts(tile)) {
		"That flower needs a ring of its color.".into()
	} else if !g.move_is_supported(from, tile) {
		format!(
			"Needs help before leaving. Friendly neighbors {}/{}.",
			g.support_count(from),
			tile.n_rings - 1
		)
	} else if tile.dots == 2 && g.board().neighbors(from).contains(&to) {
		"That’s one step. Two marks need exactly two steps.".into()
	} else if tile.dots == 1 {
		"One mark reaches an adjacent empty site.".into()
	} else {
		format!("Follow exactly {} steps to an empty site.", tile.dots)
	};
	Some(message)
}

/// Explain a real removal, including the contact that was decisive on
/// the two avoidance boards. The immunity of guardians is unchanged.
pub(super) fn returned(g: &Game, outcome: &ActionOutcome) -> String {
	match (g.board().name(), outcome.removals.as_slice()) {
		("Moon Pass", [removed]) if removed.tile.emblem.is_crescent() => {
			if removed.mismatches > 1 {
				"Two zags beat the crescent. Try Undo.".into()
			} else {
				"The crescent needs just one neighbor. Try Undo.".into()
			}
		}
		("Thorn Path" | "Dewdrop", [removed]) => {
			let cause = if removed.bead_needed { "Unmatched bead" } else { "Zigzag hit" };
			let defense = removed.matches.max(i32::from(removed.tile.n_rings));
			format!(
				"{cause} · {} pressure vs {defense} defense. Back in hand. Try Undo.",
				removed.mismatches
			)
		}
		_ => "Captured tiles return to your hand.".into(),
	}
}
