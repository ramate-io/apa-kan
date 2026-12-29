use apa_kan_core::game::{
	CaptureMark, Emblem, Player, RingType, Tile, TileColor, KIND_DOTS, MAX_COLOR_RINGS,
};
use serde_json::Value;

pub(super) fn tile(core: &Value) -> Option<Tile> {
	let rings = core["rings"].as_array()?;
	let count = u8::try_from(rings.len()).ok()?;
	let dots = u8::try_from(core["dots"].as_u64()?).ok()?;
	if !(1..=MAX_COLOR_RINGS).contains(&count) || !(1..=KIND_DOTS as u8).contains(&dots) {
		return None;
	}

	// Preserve issued slot order and repeated colors, including both strands of a braid.
	let mut parts = Vec::with_capacity(rings.len());
	for ring in rings {
		let [color, kind] = ring.as_array()?.as_slice() else { return None };
		let color = TileColor::parse(color.as_str()?).ok()?;
		let kind = RingType::parse(kind.as_str()?).ok()?;
		parts.push((color, kind));
	}
	let capture = CaptureMark::parse(core["capture"].as_str()?).ok()?;
	let emblem = Emblem::parse(core["emblem"].as_str()?).ok()?;
	Some(
		Tile::with_typed_rings(0, Player::One, &parts, count, dots)
			.with_capture(capture)
			.with_emblem(emblem),
	)
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn preserves_issued_order_and_duplicate_braid_colors() {
		let face = tile(&json!({
			"rings": [["orange", "braid"], ["orange", "braid"], ["blue", "zag"]],
			"dots": 3, "capture": "triangle", "emblem": "zs"
		}))
		.unwrap();
		assert_eq!(face.ring_colors(), &[TileColor::Orange, TileColor::Orange, TileColor::Blue]);
		assert_eq!(face.ring_type, [RingType::Braid, RingType::Braid, RingType::Zag]);
		assert_eq!((face.dots, face.capture), (3, CaptureMark::Triangle));
		assert_eq!(face.emblem, Emblem::TwoZagZs);
		assert_eq!(face.owner, Player::One);
		assert!(face.character.is_faceless());
	}

	#[test]
	fn supports_dots_without_an_emblem() {
		let face = tile(&json!({
			"rings": [["teal", "bead"], ["green", "normal"]],
			"dots": 1, "capture": "dot", "emblem": "none"
		}))
		.unwrap();
		assert_eq!(face.n_rings, 2);
		assert_eq!(face.ring_type[..2], [RingType::Bead, RingType::Normal]);
		assert_eq!((face.dots, face.capture), (1, CaptureMark::Dot));
		assert_eq!(face.emblem, Emblem::None);
	}

	#[test]
	fn rejects_missing_or_malformed_faces_instead_of_guessing() {
		assert!(tile(&Value::Null).is_none());
		let ring = json!(["blue", "normal"]);
		let valid = json!({"rings": [ring], "dots": 2, "capture": "dot", "emblem": "rosette"});
		assert!(tile(&valid).is_some());
		for (key, value) in [
			("rings", json!([])),
			("rings", json!([ring, ring, ring, ring])),
			("rings", json!([ring, ["green"]])),
			("rings", json!([["unknown", "normal"]])),
			("rings", json!([["blue", "unknown"]])),
			("dots", json!(0)),
			("dots", json!(4)),
			("dots", json!(257)),
			("capture", json!("unknown")),
			("emblem", json!("unknown")),
		] {
			let mut invalid = valid.clone();
			invalid[key] = value;
			assert!(tile(&invalid).is_none(), "{invalid}");
		}
	}
}
