//! Shared tile definitions for the Grove puzzle loader.
use crate::game::{CaptureMark, Emblem, RingType, TileColor, MAX_COLOR_RINGS};
use serde::Deserialize;
/// Materialized bag/bench entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileSpec {
	pub rings: [TileColor; 3],
	pub n_rings: u8,
	pub ring_type: [RingType; 3],
	pub weight: u8,
	pub dots: u8,
	pub capture: CaptureMark,
	pub emblem: Emblem,
}

impl TileSpec {
	pub fn ring_colors(&self) -> &[TileColor] {
		&self.rings[..self.n_rings.clamp(1, MAX_COLOR_RINGS) as usize]
	}

	pub fn primary(self) -> TileColor {
		self.rings[0]
	}

	pub fn parts(&self) -> Vec<(TileColor, RingType)> {
		self.ring_colors()
			.iter()
			.enumerate()
			.map(|(i, &c)| (c, self.ring_type[i]))
			.collect()
	}
}
#[derive(Deserialize)]
pub struct FileTile {
	#[serde(default)]
	color: Option<String>,
	#[serde(default)]
	colors: Option<Vec<String>>,
	#[serde(default)]
	weight: Option<u8>,
	#[serde(default)]
	dots: Option<u8>,
	/// Colors among this tile's rings that are zags.
	#[serde(default)]
	zags: Option<Vec<String>>,
	/// If true, every ring on this tile is a zag.
	#[serde(default)]
	zag: Option<bool>,
	/// Colors among this tile's rings that are braid slots.
	#[serde(default)]
	braids: Option<Vec<String>>,
	/// If true, every ring on this tile is a braid (must be 2 or 3 slots).
	#[serde(default)]
	braid: Option<bool>,
	/// Colors among this tile's rings that are beads.
	#[serde(default)]
	beads: Option<Vec<String>>,
	/// If true, every ring on this tile is a bead.
	#[serde(default)]
	bead: Option<bool>,
	/// `dot` or `triangle`. Default triangle (spawn-token captures).
	#[serde(default)]
	capture: Option<String>,
	/// `none`, `crescent`, `zs`, `blocker`, or `rosette`. Default none.
	#[serde(default)]
	emblem: Option<String>,
}

fn parse_file_rings(t: &FileTile) -> Result<(Vec<TileColor>, [RingType; 3]), String> {
	let mut out = Vec::new();
	if let Some(colors) = &t.colors {
		for c in colors {
			out.push(TileColor::parse(c)?);
		}
	}
	if let Some(color) = &t.color {
		let parsed = TileColor::parse(color)?;
		if !out.contains(&parsed) {
			out.insert(0, parsed);
		}
	}
	if out.is_empty() {
		return Err("tile entries need color or colors".into());
	}
	if out.len() > MAX_COLOR_RINGS as usize {
		return Err("at most 3 ring colors per tile".into());
	}
	let mut types = [RingType::Normal; 3];
	if t.zag.unwrap_or(false) {
		for slot in types.iter_mut().take(out.len()) {
			*slot = RingType::Zag;
		}
	}
	if let Some(names) = &t.zags {
		for name in names {
			let c = TileColor::parse(name)?;
			let mut found = false;
			for (i, &ring) in out.iter().enumerate() {
				if ring == c {
					if !types[i].is_normal() {
						return Err(format!(
							"ring color '{}' cannot be both {} and zag",
							c.name(),
							types[i].name()
						));
					}
					types[i] = RingType::Zag;
					found = true;
				}
			}
			if !found {
				return Err(format!("zag color '{}' is not one of this tile's rings", c.name()));
			}
		}
	}
	if t.braid.unwrap_or(false) {
		for slot in types.iter_mut().take(out.len()) {
			if !slot.is_normal() {
				return Err(format!("a tile cannot be both fully {} and fully braid", slot.name()));
			}
			*slot = RingType::Braid;
		}
	}
	if let Some(names) = &t.braids {
		for name in names {
			let c = TileColor::parse(name)?;
			let mut found = false;
			for (i, &ring) in out.iter().enumerate() {
				if ring == c {
					if !types[i].is_normal() {
						return Err(format!(
							"ring color '{}' cannot be both {} and braid",
							c.name(),
							types[i].name()
						));
					}
					types[i] = RingType::Braid;
					found = true;
				}
			}
			if !found {
				return Err(format!("braid color '{}' is not one of this tile's rings", c.name()));
			}
		}
	}
	if t.bead.unwrap_or(false) {
		for slot in types.iter_mut().take(out.len()) {
			if !slot.is_normal() {
				return Err(format!("a tile cannot be both fully {} and fully bead", slot.name()));
			}
			*slot = RingType::Bead;
		}
	}
	if let Some(names) = &t.beads {
		for name in names {
			let c = TileColor::parse(name)?;
			let mut found = false;
			for (i, &ring) in out.iter().enumerate() {
				if ring == c {
					if !types[i].is_normal() {
						return Err(format!(
							"ring color '{}' cannot be both {} and bead",
							c.name(),
							types[i].name()
						));
					}
					types[i] = RingType::Bead;
					found = true;
				}
			}
			if !found {
				return Err(format!("bead color '{}' is not one of this tile's rings", c.name()));
			}
		}
	}
	let braid_n = types.iter().take(out.len()).filter(|t| t.is_braid()).count();
	if braid_n == 1 {
		return Err("a braid occupies 2 or 3 ring slots".into());
	}
	Ok((out, types))
}

/// Puzzle hands reuse the scenario tile TOML shape (`colors`, `dots`, …).
pub fn tile_spec_from_file(t: &FileTile) -> Result<TileSpec, String> {
	let (rings, types) = parse_file_rings(t)?;
	if t.dots.is_none() {
		return Err("tile entries need dots".into());
	}
	Ok(spec_from_rings(
		&rings,
		types,
		t.weight.unwrap_or(1),
		t.dots.unwrap_or(1),
		parse_file_capture(t)?,
		parse_file_emblem(t)?,
	))
}

fn spec_from_rings(
	colors: &[TileColor],
	types: [RingType; 3],
	_weight: u8,
	dots: u8,
	capture: CaptureMark,
	emblem: Emblem,
) -> TileSpec {
	let first = colors[0];
	let mut rings = [first; 3];
	for (i, &c) in colors.iter().take(3).enumerate() {
		rings[i] = c;
	}
	let n_rings = colors.len().min(3) as u8;
	TileSpec { rings, n_rings, ring_type: types, weight: n_rings.max(1), dots, capture, emblem }
}

fn parse_file_capture(t: &FileTile) -> Result<CaptureMark, String> {
	match &t.capture {
		None => Ok(CaptureMark::Triangle),
		Some(s) => CaptureMark::parse(s),
	}
}

fn parse_file_emblem(t: &FileTile) -> Result<Emblem, String> {
	match &t.emblem {
		None => Ok(Emblem::None),
		Some(s) => Emblem::parse(s),
	}
}
