//! In-match guidance follows the engine's legal destinations, support and
//! recorded Hold. Never announce a geometric near miss as a winning move.
use super::*;
use crate::pattern::PatternMask;

fn formations(masks: &[PatternMask]) -> String {
	if let [mask] = masks {
		return format!("{}  ·  {}", title(mask.family.id()), sites(mask.nodes()));
	}
	let union = masks.iter().flat_map(|m| m.nodes()).collect::<std::collections::BTreeSet<_>>();
	format!("{} patterns  ·  {}", masks.len(), sites(union))
}

fn sites(nodes: impl IntoIterator<Item = NodeId>) -> String {
	nodes.into_iter().map(|id| id.to_string()).collect::<Vec<_>>().join(", ")
}

pub(super) fn hold_summary(g: &Game) -> Option<String> {
	let hold = g.pattern_hold().filter(|_| !g.status().is_over())?;
	Some(format!("{} Hold  ·  {}", hold.player.label(), formations(&hold.masks)))
}

pub(super) fn winning_summary(g: &Game) -> Option<String> {
	let report = g.pattern_report()?;
	let masks = report.hits_for(report.winner?).map(|hit| hit.mask).collect::<Vec<_>>();
	Some(format!("Held {}", formations(&masks)))
}

pub(super) fn movement(g: &Game, node: NodeId) -> String {
	let Some(tile) = g.tile_at(node) else { return "Select one of your tiles.".into() };
	let steps = tile.dots;
	let mv = !g.legal_destinations(node).is_empty();
	let swap = !g.legal_swap_partners(node).is_empty();
	if g.rules().solo {
		match g.board().name() {
			"Trading Places" if tile.bead_ring_count() > 0 => {
				return "A bead can’t start a swap.".into()
			}
			"Trading Places" if swap => {
				return "Tap a neighbor to swap with this plain single.".into()
			}
			"Strange Company"
				if !g.move_is_supported(node, tile) && g.occupied_adjacency_count(node) > 0 =>
			{
				return "An unmatched bead gives no support.".into()
			}
			_ => {}
		}
	}
	match (mv, swap) {
		(false, false) if !g.move_is_supported(node, tile) => {
			format!("Move needs support · {} of {} allies", g.support_count(node), tile.n_rings - 1)
		}
		(false, false) => "No legal landing. Choose another tile.".into(),
		(false, true) => "Swap with a pink neighbor.".into(),
		(true, _) => format!(
			"Move {} step{} to {}{}",
			steps,
			if steps == 1 { "" } else { "s" },
			if g.rules().solo { "a highlighted circle" } else { "gold" },
			if swap { " or swap on pink." } else { "." }
		),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::pattern::Family;

	#[test]
	fn overlapping_holds_list_the_whole_union() {
		let a = PatternMask::from_nodes(Family::Wheel, &[1, 3, 6, 9], 0);
		let b = PatternMask::from_nodes(Family::Fan, &[0, 1, 3, 6], 0);
		assert_eq!(formations(&[a]), "Wheel  ·  1, 3, 6, 9");
		assert_eq!(formations(&[a, b]), "2 patterns  ·  0, 1, 3, 6, 9");
	}
}
