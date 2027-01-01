//! Quiet guides underneath the playable contacts on the H2H rosette.
use crate::{
	board::{Board, NodeId},
	pattern_catalog::{RING_I, RING_O, RING_S},
	tree_art::ArtPoly,
	visual::{ViewLayout, Z_ART_UNDER},
};

/// Keep each circle in a single ink across all seven of its arcs.
pub(crate) fn circle_ink(circle: u8) -> [f32; 3] {
	let rgb = if circle % 2 == 0 { [165u8, 192, 178] } else { [191, 151, 135] };
	rgb.map(|v| f32::from(v) / 255.)
}

pub(crate) fn guides(layout: &ViewLayout, board: &Board) -> Vec<ArtPoly> {
	if board.node_count() != 25 || board.circle_count() != 8 {
		return Vec::new();
	}
	let mut green = ArtPoly::new(circle_ink(0), Z_ART_UNDER);
	green.opacity = 0.32;
	// Fan each region from its long diagonal's midpoint. Use the actual
	// curved edges, including both arcs that join each inner site to zero.
	let fill = |layer: &mut ArtPoly, a: NodeId, b: NodeId, edges: &[(NodeId, NodeId)]| {
		let [x, y] = board.position(a);
		let [u, v] = board.position(b);
		let center = layout.board_to_world([(x + u) * 0.5, (y + v) * 0.5]);
		for &(from, to) in edges {
			for index in board.connecting_arc_indices(from, to) {
				let path = board.arcs()[index].sample(25);
				for pair in path.windows(2) {
					layer.tris.push([
						center,
						layout.board_to_world(pair[0]),
						layout.board_to_world(pair[1]),
					]);
				}
			}
		}
	};

	for i in 0..8 {
		let inner = RING_I[i];
		let tip = RING_O[i];

		let left = RING_S[(i + 7) % 8];
		let right = RING_S[i];
		fill(&mut green, board.center(), inner, &[(board.center(), inner)]);
		fill(&mut green, inner, tip, &[(inner, left), (left, tip), (tip, right), (right, inner)]);
	}
	vec![green]
}
