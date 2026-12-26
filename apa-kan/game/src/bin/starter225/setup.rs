use super::*;
use apa_kan::deck::{self, SetupRecord};
use apa_kan::game::{Player, RingType, Tile};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
	pub pair: u8,
	pub order: String,
	pub size: usize,
	pub profile: String,
	pub seeds: [u64; 2],
	pub extra: [u64; 2],
	pub play: u64,
}
impl Spec {
	pub fn config(&self) -> SetupConfig {
		let mut setup = SetupConfig {
			starter_seeds: Some(self.seeds),
			pick: PickStrategy::Search,
			limit: LIMIT,
			p1_search: SearchConfig::exactplay(),
			p2_search: SearchConfig::exactplay(),
			..Default::default()
		};
		setup.deck_seed = Some(setup.deck_seed(self.play));
		setup
	}
	pub fn decks(&self, rules: &RuleSet) -> Result<[Vec<Tile>; 2]> {
		if !matches!(self.size, 27 | 54) || !matches!(self.order.as_str(), "AB" | "BA") {
			return Err("invalid layout".into());
		}
		let mut decks = deck::starter_decks(rules, self.seeds);
		let mut used: HashSet<u32> = decks.iter().flatten().map(|t| t.id).collect();
		if used.len() != 54 {
			return Err("starter collision".into());
		}
		if self.size == 54 {
			let mut free = 1;
			for (d, tail) in decks.iter_mut().zip(deck::starter_decks(rules, self.extra)) {
				for mut t in tail {
					if !used.insert(t.id) {
						while !used.insert(free) {
							free += 1;
						}
						t.id = free;
					}
					d.push(t)
				}
			}
		}
		for (i, d) in decks.iter_mut().enumerate() {
			let account = if self.order == "AB" { i } else { 1 - i };
			let profile = match self.profile.as_str() {
				"asymmetric" if account == usize::from(self.pair % 2) => "neither",
				"asymmetric" => "natural",
				p => p,
			};
			if !matches!(profile, "natural" | "nobead" | "nobraid" | "neither" | "nozag") {
				return Err("invalid condition".into());
			}
			for tile in d {
				let before = *tile;
				let parts: Vec<_> = before
					.ring_colors()
					.iter()
					.enumerate()
					.map(|(j, &color)| {
						use RingType::*;
						let typ = match (before.ring_type_at(j), profile) {
							(Bead, "nobead" | "neither")
							| (Braid, "nobraid" | "neither")
							| (Zag, "nozag") => Normal,
							(t, _) => t,
						};
						(color, typ)
					})
					.collect();
				*tile = Tile::with_typed_rings(
					before.id,
					before.owner,
					&parts,
					before.weight,
					before.dots,
				)
				.with_capture(before.capture)
				.with_emblem(before.emblem)
				.with_character(before.character);
				assert_eq!(Tile { ring_type: before.ring_type, ..*tile }, before);
				if profile == "natural" {
					assert_eq!(*tile, before)
				}
			}
		}
		Ok(decks)
	}
	pub fn check(
		&self,
		draft: &SetupLog,
		rules: &RuleSet,
		static_only: bool,
	) -> Result<SetupRecord> {
		let mut r = draft.to_record()?;
		let decks = self.decks(rules)?;
		if r.strategy != PickStrategy::Search
			|| r.deck_seed != self.config().deck_seed(self.play)
			|| r.starter_seeds != Some(self.seeds)
			|| (!static_only && decks != r.decks)
		{
			return Err("collection or seed mismatch".into());
		}
		for p in [Player::One, Player::Two] {
			let i = p.index();
			let d = &decks[i];
			if d.len() != self.size || r.pick7[i].len() != 7 || r.extend[i].len() != 4 {
				return Err("truncated draft".into());
			}
			let mut ids = HashSet::new();
			for t in r.pick7[i].iter_mut().chain(&mut r.extend[i]) {
				if static_only {
					*t = *d.iter().find(|u| u.id == t.id).ok_or("unavailable original tile")?
				}
				if !d.contains(t) || !ids.insert(t.id) {
					return Err("foreign or repeated tile".into());
				}
			}
			let rest = d.iter().filter(|t| !r.pick7[i].contains(t)).copied().collect::<Vec<_>>();
			deck::validate_draft(rules, &r.pick7[i], &rest)?;
			deck::validate_draft(rules, &r.bench(p), &[])?;
		}
		r.decks = decks;
		r.refresh_bench_stats(rules);
		if !static_only && SetupLog::from_record(&r) != *draft {
			return Err("draft totals differ".into());
		}
		if self.size == 27 && self.profile == "natural" {
			draft.to_validated_record(rules)?;
		}
		Ok(r)
	}
}
