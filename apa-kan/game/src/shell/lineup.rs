//! A deck is an ordered list of physical slots in the player's existing collection.
//! Store only preferences. The signed seat, not the library, authorizes owned copies.
use super::storage;
use crate::deck::{self, SetupRecord, BENCH_OPENING, BENCH_SIZE};
use crate::game::{RuleSet, Tile};
use apa_kan_view::{DraftRound, OwnedSlot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Library {
	pub active: Option<String>,
	pub decks: BTreeMap<String, Lineup>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Lineup {
	pub slots: Vec<u8>,
	copies: Vec<OwnedSlot>,
}
pub(super) fn key(seed: u64, owned: &[OwnedSlot]) -> String {
	let mode = if owned.is_empty() { "starter" } else { "owned" };
	format!("ododo.eleven.v1.{seed:016x}.{mode}")
}

pub(super) fn validate(rules: &RuleSet, pool: &[Tile], slots: &[u8]) -> Result<Vec<Tile>, String> {
	if slots.len() != BENCH_SIZE {
		return Err("Select exactly 11 tiles.".into());
	}
	let mut hand = Vec::new();
	for (i, &slot) in slots.iter().enumerate() {
		if slots[..i].contains(&slot) {
			return Err("A copy can only be used once.".into());
		}
		hand.push(*pool.get(usize::from(slot)).ok_or("This tile is unavailable.")?);
	}
	deck::validate_draft(rules, &hand, &[])?;
	Ok(hand)
}
fn copies(slots: &[u8], owned: &[OwnedSlot]) -> Vec<OwnedSlot> {
	slots
		.iter()
		.filter_map(|s| owned.iter().find(|x| x.slot == *s).copied())
		.collect()
}

impl Library {
	pub fn read(id: &str) -> Self {
		storage::read(id)
			.and_then(|s| serde_json::from_str(&s).ok())
			.unwrap_or_default()
	}
	pub fn store(&self, id: &str) -> Result<bool, String> {
		let data = serde_json::to_string(self).map_err(|e| e.to_string())?;
		Ok(storage::write(id, &data))
	}
	pub fn save(
		&mut self,
		name: &str,
		original: Option<&str>,
		slots: &[u8],
		owned: &[OwnedSlot],
		rules: &RuleSet,
		pool: &[Tile],
	) -> Result<(), String> {
		let name = name.trim();
		if name.is_empty() || name.chars().count() > 24 || name.chars().any(char::is_control) {
			return Err("Use a name of 1 to 24 characters.".into());
		}
		if self.decks.contains_key(name) && original != Some(name) {
			return Err("Choose a different name. That deck already exists.".into());
		}
		validate(rules, pool, slots)?;
		if let Some(old) = original {
			self.decks.remove(old);
		}
		self.decks.insert(
			name.to_string(),
			Lineup { slots: slots.to_vec(), copies: copies(slots, owned) },
		);
		self.active = Some(name.into());
		Ok(())
	}
	pub fn current(
		&self,
		rules: &RuleSet,
		pool: &[Tile],
		owned: &[OwnedSlot],
	) -> Option<(&str, &[u8])> {
		let name = self.active.as_deref()?;
		let hand = self.decks.get(name)?;
		if hand.copies != copies(&hand.slots, owned) {
			return None;
		}
		validate(rules, pool, &hand.slots).ok()?;
		Some((name, &hand.slots))
	}
	pub fn resolved(
		&self,
		rules: &RuleSet,
		pool: &[Tile],
		owned: &[OwnedSlot],
	) -> Result<Vec<u8>, String> {
		if let Some((_, s)) = self.current(rules, pool, owned) {
			return Ok(s.to_vec());
		}
		// A stable legal eleven for first play. No opponent information enters the picker.
		let mut order: Vec<usize> = (0..pool.len()).collect();
		order.sort_by_key(|&i| {
			std::cmp::Reverse((
				owned.iter().any(|o| usize::from(o.slot) == i),
				pool[i].dots,
				pool[i].n_rings,
			))
		});
		let mut hand = Vec::new();
		let mut out = Vec::new();
		for (n, &slot) in order.iter().enumerate() {
			let remaining = order[n + 1..].iter().map(|&i| pool[i]).collect::<Vec<_>>();
			hand.push(pool[slot]);
			if deck::validate_draft(rules, &hand, &remaining).is_err() {
				hand.pop();
				continue;
			}
			out.push(slot as u8);
			if out.len() == BENCH_SIZE {
				break;
			}
		}
		validate(rules, pool, &out)?;
		Ok(out)
	}
}

pub(crate) fn local(
	rules: &RuleSet,
	seeds: [u64; 2],
	game_seed: u64,
) -> Result<SetupRecord, String> {
	let decks = deck::starter_decks(rules, seeds);
	let mut rec = SetupRecord {
		decks,
		pick7: Default::default(),
		extend: Default::default(),
		strategy: deck::PickStrategy::Greedy,
		deck_seed: game_seed,
		starter_seeds: Some(seeds),
		diagnostics: Default::default(),
	};
	for (i, &seed) in seeds.iter().enumerate() {
		let library = if i == 0 { Library::read(&key(seed, &[])) } else { Library::default() };
		let slots = library.resolved(rules, &rec.decks[i], &[])?;
		let mut hand = validate(rules, &rec.decks[i], &slots)?;
		rec.extend[i] = hand.split_off(BENCH_OPENING);
		rec.pick7[i] = hand;
	}
	rec.refresh_bench_stats(rules);
	Ok(rec)
}

fn lock_key(starter: u64, deal: u64) -> String {
	format!("ododo.locked-eleven.v1.{starter:016x}.{deal:016x}")
}

pub(crate) fn unlock(starter: u64, deal: u64) {
	storage::remove(&lock_key(starter, deal));
}

// Preserve one exact eleven across both protocol rounds and browser restarts.
// Older games, missing locks or mismatched commitments retain manual recovery.
pub(crate) fn hosted(
	rules: &RuleSet,
	pool: &[Tile],
	starter: u64,
	owned: &[OwnedSlot],
	deal: u64,
	round: DraftRound,
	opening: &[usize],
) -> Option<Vec<u8>> {
	let lock = lock_key(starter, deal);
	let saved = storage::read(&lock).and_then(|s| serde_json::from_str::<Lineup>(&s).ok());
	let slots = if let Some(hand) = saved {
		if hand.copies != copies(&hand.slots, owned) {
			return None;
		}
		hand.slots
	} else {
		if round != DraftRound::Opening {
			return None;
		}
		let slots = Library::read(&key(starter, owned)).resolved(rules, pool, owned).ok()?;
		let hand = Lineup { slots: slots.clone(), copies: copies(&slots, owned) };
		storage::write(&lock, &serde_json::to_string(&hand).ok()?);
		slots
	};
	validate(rules, pool, &slots).ok()?;
	let (first, last) = slots.split_at(BENCH_OPENING);
	match round {
		DraftRound::Opening => Some(first.to_vec()),
		DraftRound::Extend
			if first.iter().copied().map(usize::from).eq(opening.iter().copied()) =>
		{
			Some(last.to_vec())
		}
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::game::{Player, TileColor};
	#[test]
	fn save_rename_switch_and_restore_in_order() -> Result<(), String> {
		let r = RuleSet::default();
		let [pool, _] = deck::starter_decks(&r, [802, 144]);
		let mut book = Library::default();
		let slots = book.resolved(&r, &pool, &[])?;
		let mut other = slots.clone();
		other.reverse();
		book.save("  Wave ", None, &slots, &[], &r, &pool)?;
		book.save("Rose", None, &other, &[], &r, &pool)?;
		assert!(book.save("Wave", Some("Rose"), &other, &[], &r, &pool).is_err());
		assert_eq!(book.decks.len(), 2);
		let mut copy: Library =
			serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
		assert_eq!(copy.resolved(&r, &pool, &[])?, other);
		copy.active = Some("Wave".into());
		assert_eq!(copy.resolved(&r, &pool, &[])?, slots);
		copy.save("Ebb", Some("Wave"), &slots, &[], &r, &pool)?;
		assert!(!copy.decks.contains_key("Wave"));
		assert_eq!(copy.active.as_deref(), Some("Ebb"));
		Ok(())
	}
	#[test]
	fn illegal_decks_never_displace_a_valid_one() -> Result<(), String> {
		let r = RuleSet::default();
		let [pool, _] = deck::starter_decks(&r, [64, 32]);
		let mut book = Library::default();
		let slots = book.resolved(&r, &pool, &[])?;
		book.save("First", None, &slots, &[], &r, &pool)?;
		let mut bad = slots.clone();
		bad[0] = 255;
		for invalid in [&slots[..10], &bad[..], &[4; 11]] {
			assert!(book.save("Bad", None, invalid, &[], &r, &pool).is_err());
		}
		for name in ["  ", "a\nb", "a name longer than twenty four characters"] {
			assert!(book.save(name, None, &slots, &[], &r, &pool).is_err());
		}
		let mono: Vec<_> =
			(0..11).map(|id| Tile::mono(id, Player::One, TileColor::Green, 1, 1)).collect();
		assert!(validate(&r, &mono, &(0..11).collect::<Vec<_>>()).is_err());
		assert_eq!(book.active.as_deref(), Some("First"));
		Ok(())
	}
	#[test]
	fn owned_instance_must_match_even_for_same_design() -> Result<(), String> {
		let rules = RuleSet::default();
		let mut owned = vec![OwnedSlot { slot: 0, instance_id: 5, generation_id: 4 }];
		let [pool, _] = apa_kan_tx::owned_decks(&rules, [15, 37], &[owned.clone(), vec![]])?;
		let mut library = Library::default();
		let slots = library.resolved(&rules, &pool, &owned)?;
		assert_eq!(slots[0], 0);
		library.save("A", None, &slots, &owned, &rules, &pool)?;
		assert!(library.current(&rules, &pool, &owned).is_some());
		owned[0].instance_id += 1;
		assert!(library.current(&rules, &pool, &owned).is_none());
		assert_ne!(key(15, &owned), key(15, &[]));
		assert_ne!(key(15, &[]), key(37, &[]));
		Ok(())
	}
	#[test]
	fn pinned_eleven_survives_edit_reconnect_and_both_seats() -> Result<(), String> {
		let r = RuleSet::default();
		let seed = rand::random::<u64>();
		let k = key(seed, &[]);
		let [pool, _] = deck::starter_decks(&r, [seed, 77]);
		let [_, away] = deck::starter_decks(&r, [48, seed]);
		let mut library = Library::default();
		let mut slots = library.resolved(&r, &pool, &[])?;
		slots.rotate_left(3);
		library.save("First", None, &slots, &[], &r, &pool)?;
		let put = |v: &Library| {
			storage::FALLBACK
				.lock()
				.unwrap()
				.insert(k.clone(), serde_json::to_string(v).unwrap());
		};
		put(&library);
		let local = local(&r, [seed, 32], 5)?;
		assert_eq!(local.bench(Player::One), validate(&r, &pool, &slots)?);
		let deal = rand::random::<u64>();
		let first = hosted(&r, &away, seed, &[], deal, DraftRound::Opening, &[]).unwrap();
		let open: Vec<_> = first.iter().copied().map(usize::from).collect();
		let mut changed = slots.clone();
		changed.reverse();
		library.save("Next", None, &changed, &[], &r, &pool)?;
		put(&library);
		assert_eq!(hosted(&r, &away, seed, &[], deal, DraftRound::Opening, &[]).unwrap(), first);
		assert!(hosted(&r, &away, seed, &[], deal, DraftRound::Extend, &[0; 7]).is_none());
		let last = hosted(&r, &away, seed, &[], deal, DraftRound::Extend, &open).unwrap();
		assert_eq!([first, last].concat(), slots);
		unlock(seed, deal);
		assert!(storage::read(&lock_key(seed, deal)).is_none());
		assert_eq!(Library::read(&k).current(&r, &pool, &[]).unwrap().1, changed);
		Ok(())
	}
}
