//! Board annotations read the same directed arc scores and resolved outcomes
//! as search. The two parallel center contacts each get their own marker.
use super::*;
use crate::game::{ActionOutcome, EdgeChannels};

/// A goal may also be a starting site. Handle those taps as placements.
pub(super) fn site_role(g: &Game, node: NodeId) -> String {
	if let Some(need) = g.crown_required_color(node) {
		return format!("Start on +. Move a tile with a {} ring here.", need.name());
	}
	if g.is_crown_node(node) {
		if matches!(g.board().name(), "Loose Threads" | "The Night Garden") {
			return "Start on +. Move a tile into this lantern.".into();
		}
		return "Start on +. Any of your tiles can fill this goal.".into();
	}
	match g.puzzle_goal() {
		crate::puzzle::Goal::Bridge { ends } if ends.contains(&node) => {
			"Start on +. Move a tile here to end the chain.".into()
		}
		_ => "This is a path. Start on +, then move here.".into(),
	}
}

// Use resolved contacts so the same landing explains both sides of a lesson.
// Solo notices share the existing status line and clear on the next action.
fn lesson(g: &Game, outcome: &ActionOutcome) -> Option<&'static str> {
	let node = match outcome.action {
		Action::Add { node, .. } | Action::Move { to: node, .. } => node,
		Action::Swap { .. } if g.board().name() == "Trading Places" => {
			return Some("The plain single started the swap.");
		}
		_ => return None,
	};
	let tile = g.tile_at(node)?;
	let moved = matches!(outcome.action, Action::Move { .. });
	let neighbors = || g.board().neighbors(node).iter().filter_map(|&n| g.tile_at(n));
	let message = match g.board().name() {
		"Two Roads" if moved => "Shared color. The guardian counted as one step.",
		"A Helping Hand" if tile.n_rings == 2 && g.support_count(node) > 0 => {
			"One helper. The double can move."
		}
		"Strange Company"
			if matches!(node, 0 | 1)
				&& g.tile_at(0).is_some_and(|t| t.has_color(crate::game::TileColor::Orange))
				&& g.tile_at(1).is_some() =>
		{
			if g.support_count(0) == 0 {
				"Support 0/1. Both survive, but the unmatched bead can’t help."
			} else {
				"Support 1/1. The plain miss adds pressure and still helps."
			}
		}
		"Thorn Narrows"
			if moved
				&& neighbors().any(|t| {
					t.owner == Player::Two && g.edge_channels(tile, t).zag_mismatch == 0
				}) =>
		{
			"The zags miss. Finish crossing before adding another tile."
		}
		"Morning Dew" if moved => {
			let guard = neighbors().find(|t| t.owner == Player::Two)?;
			let edge = g.edge_channels(tile, guard);
			if tile.bead_ring_count() > 0 && edge.bead_mismatch == 0 && edge.normal_match > 0 {
				"Blue satisfies the bead. The plain ring adds one defense."
			} else if tile.bead_ring_count() == 0 && edge.bead_mismatch == 1 {
				"One unmatched bead. One pressure ties one defense."
			} else {
				return None;
			}
		}
		"Moon Pass" if outcome.emblem.crescent_saves > 0 => {
			"Two zags. The crescent raises defense to two."
		}
		"Trading Places" => {
			let other = neighbors().find(|other| tile.n_rings != other.n_rings)?;
			if tile.bead_ring_count() + other.bead_ring_count() > 0 {
				"A bead can receive a swap, but can’t start one."
			} else {
				"The plain single can swap with the double."
			}
		}
		"Loose Threads" => {
			let other = neighbors().find(|t| t.owner == tile.owner && t.n_rings != tile.n_rings)?;
			if g.edge_channels(tile, other).braid_match > 0 {
				"Both colors match. A full braid scores two."
			} else {
				"One shared color. The failed braid adds pressure but still helps."
			}
		}
		"Woven Bridge" if node == 0 && tile.braid_ring_count() > 0 && g.support_count(0) == 1 => {
			"No link yet. The single helps the braid move to the other lantern."
		}
		"Three Sisters" if neighbors().any(|other| g.edge_score(tile, other).0 == 2) => {
			"Two matches on one tile count as one helper."
		}
		"The Stronger Bond" if moved && g.tile_score(node) == Some((4, 4)) => {
			"Two rings plus a full braid. Four defense ties four pressure."
		}
		"The Night Garden" if node == 0 && g.tile_score(node) == Some((4, 3)) => {
			"The braid adds two defense. Four beats three pressure."
		}
		_ => return None,
	};
	Some(message)
}

pub(super) fn effects(game: &Game, outcome: &ActionOutcome) -> Option<(String, f32)> {
	if game.rules().solo {
		return lesson(game, outcome).map(|text| (text.into(), 5.));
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
	if game.rules().solo && tile.n_rings == 1 {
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

/// A guardian can add pressure, but only allies can support a move.
pub(super) fn company_block(g: &Game, node: NodeId) -> Option<&'static str> {
	if g.board().name() != "Strange Company" {
		return None;
	}
	let tile = g.tile_at(node)?;
	if g.move_is_supported(node, tile) {
		return None;
	}
	let mut neighbors = g.board().neighbors(node).iter().filter_map(|&n| g.tile_at(n));
	if neighbors
		.clone()
		.any(|other| other.owner == tile.owner && g.edge_channels(tile, other).bead_mismatch > 0)
	{
		Some("Support 0/1. An unmatched bead gives no support.")
	} else if neighbors.any(|other| other.owner != tile.owner) {
		Some("The guardian can’t help you move. Add a friendly neighbor.")
	} else {
		None
	}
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
	} else if g.board().name() == "Two Roads" && g.is_crown_node(to) {
		"That guardian shares no color with your tile.".into()
	} else if !g.move_is_supported(from, tile) {
		if let Some(reason) = company_block(g, from) {
			return Some(reason.into());
		}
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

/// Describe the decisive contact while the captured tile returns to hand.
pub(super) fn returned(g: &Game, outcome: &ActionOutcome) -> String {
	let [r] = outcome.removals.as_slice() else {
		return "Captured tiles return to your hand.".into();
	};
	let cause = match g.board().name() {
		"Loose Threads" if r.node == 1 && g.tile_at(0).is_some() && g.tile_at(2).is_some() => {
			"Partial braid"
		}
		"Moon Pass" if r.tile.emblem.is_crescent() && r.matches == 2 => "Three zags",
		"Moon Pass" if r.tile.emblem.is_crescent() => "Crescent needs one neighbor",
		"Thorn Narrows" if matches!(outcome.action, Action::Add { .. }) => "Extra neighbor",
		"Thorn Narrows" | "Thorn Path" => "Zigzag hit",
		"The Night Garden" if r.node == 0 && r.mismatches == 6 => "Six zag hits",
		"The Stronger Bond" if r.node == 1 => "Exposed braid",
		_ if r.bead_needed => "Unmatched bead",
		_ => "Returned",
	};
	format!("{cause} · {} pressure vs {} defense. Back in hand. Try Undo.", r.mismatches, r.matches)
}
