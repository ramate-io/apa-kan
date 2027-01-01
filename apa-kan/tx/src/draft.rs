//! Signed 7+4 bench selection. Picks stay local until both commitments for
//! their round are durable. The order of each player's picks is significant.
use apa_kan_account::AccountId;
use apa_kan_core::deck::{self, SetupRecord, BENCH_EXTEND, BENCH_OPENING};
use apa_kan_core::game::Tile;
use apa_kan_core::{Game, RuleSet};
use apa_kan_view::{BenchDraft, DraftRound, Seat, SeatClaim};
use sha3::{Digest, Sha3_256};

use crate::{game::parse_hash, TxError, TxPayload};

/// Same salted SHA3 commitment convention as the deal, bound to one seat,
/// stream, seed and round. Use a fresh, private 32-byte salt per commitment.
pub fn bench_commitment(
	stream: &str,
	seed: u64,
	seat: Seat,
	round: DraftRound,
	indices: &[u8],
	salt: &[u8; 32],
) -> String {
	let mut h = Sha3_256::new();
	h.update(b"apa-kan/bench-commit/v1");
	h.update((stream.len() as u64).to_le_bytes());
	h.update(stream.as_bytes());
	h.update(seed.to_le_bytes());
	h.update([
		seat,
		match round {
			DraftRound::Opening => 0,
			DraftRound::Extend => 1,
		},
	]);
	h.update((indices.len() as u64).to_le_bytes());
	h.update(indices);
	h.update(salt);
	hex::encode(h.finalize())
}

/// Public deck identity, independent of signing keys, game ids, seats and
/// balances. The account already persists across sign-in and recovery. A
/// starter carries no economic ownership and grants no tradeable inventory.
pub fn starter_seed(account: AccountId) -> u64 {
	let mut h = Sha3_256::new();
	h.update(b"ododo/starter/v1");
	h.update(account.as_bytes());
	let mut bytes = [0; 8];
	bytes.copy_from_slice(&h.finalize()[..8]);
	u64::from_le_bytes(bytes)
}

/// Derive the ordered pair only from the accounts bound to the signed
/// create and join. No extra seed or tile data is accepted from either seat.
pub fn starter_seeds(
	version: u32,
	seats: &[Option<SeatClaim>; 2],
) -> Result<Option<[u64; 2]>, String> {
	if !apa_kan_view::uses_starter_seeds(version) {
		return Ok(None);
	}
	let seed = |i: usize| {
		let claim = seats[i].as_ref().ok_or("missing starter account")?;
		if usize::from(claim.seat) != i + 1 {
			return Err("misplaced starter account");
		}
		let account = AccountId::from_hex(&claim.account).map_err(|_| "invalid starter account")?;
		Ok(starter_seed(account))
	};
	Ok(Some([seed(0)?, seed(1)?]))
}

/// Core's unfiltered collections in absolute index order.
pub fn bench_decks(rules: &RuleSet, seed: u64) -> [Vec<Tile>; 2] {
	let mut next_id = 1;
	deck::generate_both_collections(rules, seed, &mut next_id)
}

fn invalid(reason: &str) -> TxError {
	TxError::Illegal { reason: reason.into() }
}

/// Both the UI before sealing and the fold after opening use this check.
pub fn validate_bench_pick(
	rules: &RuleSet,
	deck: &[Tile],
	opening: &[u8],
	round: DraftRound,
	indices: &[u8],
) -> Result<(), TxError> {
	let expected = match round {
		DraftRound::Opening => (0, BENCH_OPENING),
		DraftRound::Extend => (BENCH_OPENING, BENCH_EXTEND),
	};
	if (opening.len(), indices.len()) != expected {
		return Err(invalid("wrong number of bench tiles"));
	}
	let mut chosen = Vec::with_capacity(deck::BENCH_SIZE);
	for &index in opening.iter().chain(indices) {
		let tile = deck
			.get(usize::from(index))
			.ok_or_else(|| invalid("index outside collection"))?;
		if chosen.contains(tile) {
			return Err(invalid("tile already selected"));
		}
		chosen.push(*tile);
	}
	let reserves = if round == DraftRound::Opening {
		deck.iter().filter(|t| !chosen.contains(t)).copied().collect::<Vec<_>>()
	} else {
		Vec::new()
	};
	deck::validate_draft(rules, &chosen, &reserves).map_err(|reason| TxError::Illegal { reason })
}

pub(crate) fn apply(
	rules: &RuleSet,
	draft: &mut BenchDraft,
	starter_seeds: Option<[u64; 2]>,
	owned: Option<&[Vec<crate::OwnedSlot>; 2]>,
	stream: &str,
	seat: Seat,
	payload: &TxPayload,
) -> Result<Option<Game>, TxError> {
	let i = apa_kan_view::player_of(seat).ok_or(TxError::Unauthorized)?.index();
	let seed = draft.seed.ok_or_else(|| invalid("deal not revealed"))?;
	let (indices, salt) = match payload {
		TxPayload::GameBenchCommit { commitment } => {
			if parse_hash(commitment).is_none() || draft.commitments[i].is_some() {
				return Err(invalid("malformed or duplicate bench commitment"));
			}
			draft.commitments[i] = Some(commitment.clone());
			return Ok(None);
		}
		TxPayload::GameBenchReveal { indices, salt } => (indices, salt),
		_ => return Err(invalid("expected bench transaction")),
	};
	if draft.commitments.iter().any(Option::is_none) || draft.picks[i].is_some() {
		return Err(invalid("both commitments required and each may open only once"));
	}
	let salt = parse_hash(salt).ok_or_else(|| invalid("invalid bench salt"))?;
	let commitment = bench_commitment(stream, seed, seat, draft.round, indices, &salt);
	if draft.commitments[i].as_ref() != Some(&commitment) {
		return Err(invalid("bench commitment mismatch"));
	}
	let decks = if let Some(owned) = owned {
		crate::owned_decks(
			rules,
			starter_seeds.ok_or_else(|| invalid("owned draft missing starters"))?,
			owned,
		)
		.map_err(|reason| TxError::Illegal { reason })?
	} else {
		deck::collections_for_setup(rules, starter_seeds, seed, &mut 1)
	};
	validate_bench_pick(rules, &decks[i], &draft.opening[i], draft.round, indices)?;
	draft.picks[i] = Some(indices.clone());
	let [Some(a), Some(b)] = &draft.picks else { return Ok(None) };
	if draft.round == DraftRound::Opening {
		draft.opening = [a.clone(), b.clone()];
		draft.round = DraftRound::Extend;
		draft.commitments = [None, None];
		draft.picks = [None, None];
		return Ok(None);
	}

	// Also validate the opposite pick when reconstructing from a snapshot.
	let picks = [a, b];
	let other = 1 - i;
	validate_bench_pick(
		rules,
		&decks[other],
		&draft.opening[other],
		DraftRound::Extend,
		picks[other],
	)?;
	let tiles = |i: usize, ids: &[u8]| ids.iter().map(|&j| decks[i][usize::from(j)]).collect();
	let record = SetupRecord {
		pick7: [0, 1].map(|i| tiles(i, &draft.opening[i])),
		extend: [0, 1].map(|i| tiles(i, picks[i])),
		decks,
		strategy: Default::default(),
		deck_seed: seed,
		starter_seeds,
		diagnostics: Default::default(),
	};
	Ok(Some(Game::from_setup_record(*rules, seed, record)))
}

#[cfg(test)]
mod tests {
	use super::*;
	use apa_kan_core::game::{Player, RingType, TileColor};

	#[test]
	fn starter_v1_is_stable_across_seats_and_independent_of_opponent() {
		let rules = RuleSet::pattern_maker();
		let [a, b, c] = [1, 2, 3].map(|n| starter_seed(AccountId::from_bytes([n; 32])));
		assert_eq!(a, 4_545_154_807_103_343_138);
		let [deck, rival] = deck::starter_decks(&rules, [a, b]);
		assert_eq!(deck.len(), 27);
		// Any generator or catalog change that alters existing starters must
		// preserve the old generator under its signed version.
		let tiles: Vec<_> =
			deck.iter().copied().map(apa_kan_core::bench_log::TileLog::from_tile).collect();
		let Ok(bytes) = serde_json::to_vec(&tiles) else { panic!("starter fixture") };
		assert_eq!(
			hex::encode(Sha3_256::digest(bytes)),
			"8969be9f8b93bde967d22324fa2a734dc25294a2fdb183d485c15719e85c8dc8"
		);
		assert_eq!(deck, bench_decks(&rules, a)[0]);
		assert_ne!(deck, deck::starter_decks(&rules, [b, c])[0]);
		let [first, second] = deck::starter_decks(&rules, [b, a]);
		let switch = |t: &Tile| Tile { owner: t.owner.other(), ..*t };
		assert!(first.iter().copied().eq(rival.iter().map(switch)));
		assert!(second.iter().copied().eq(deck.iter().map(switch)));
		assert_eq!(deck, deck::starter_decks(&rules, [a, c])[0]);
		// Even a coincident pair of seeds must not alias pieces during play.
		let both = deck::starter_decks(&rules, [a, a]);
		let ids: std::collections::HashSet<_> = both.iter().flatten().map(|t| t.id).collect();
		assert_eq!(ids.len(), 54);
		for pool in both {
			assert!(deck::with_bench_caps(&rules, || deck::has_legal_subset(&pool, 11)));
		}
	}

	#[test]
	fn commitment_binds_each_field_and_index_order() {
		let opening = DraftRound::Opening;
		let pick = [0, 1, 2, 3, 4, 5, 6];
		let salt = [7; 32];
		let hash = bench_commitment("game/a", 1, 1, opening, &pick, &salt);
		for other in [
			bench_commitment("game/b", 1, 1, opening, &pick, &salt),
			bench_commitment("game/a", 2, 1, opening, &pick, &salt),
			bench_commitment("game/a", 1, 2, opening, &pick, &salt),
			bench_commitment("game/a", 1, 1, DraftRound::Extend, &pick, &salt),
			bench_commitment("game/a", 1, 1, opening, &[1, 0, 2, 3, 4, 5, 6], &salt),
			bench_commitment("game/a", 1, 1, opening, &pick, &[8; 32]),
		] {
			assert_ne!(hash, other);
		}
	}

	#[test]
	fn signed_pick_validation_counts_cost_and_preserves_v1_limits() {
		use apa_kan_core::game::Emblem;
		let rules = RuleSet::developed_c();
		let tiles = |i: usize, n: u8| {
			let parts = vec![(TileColor::ALL[i % 6], RingType::Normal); n as usize];
			Tile::with_typed_rings(i as u32 + 1, Player::One, &parts, n, 1)
		};
		let opening = [0, 1, 2, 3, 4, 5, 6];
		let extension = [7, 8, 9, 10];
		let mut deck: Vec<_> = (0..11).map(|i| tiles(i, if i < 7 { 2 } else { 1 })).collect();
		let validate = |r: &RuleSet, d: &[Tile]| {
			validate_bench_pick(r, d, &opening, DraftRound::Extend, &extension)
		};
		// Seven doubles can only complete with the zero-cost Rosette.
		assert!(validate_bench_pick(&rules, &deck, &[], DraftRound::Opening, &opening).is_err());
		deck[10].emblem = Emblem::Rosette;
		assert_eq!((deck::ring_sum(&deck), deck::bench_cost(&deck)), (18, 17));
		assert!(validate_bench_pick(&rules, &deck, &[], DraftRound::Opening, &opening).is_ok());
		assert!(validate(&rules, &deck).is_ok());
		deck[6] = tiles(6, 1);
		deck[10].emblem = Emblem::Blocker;
		assert_eq!((deck::ring_sum(&deck), deck::bench_cost(&deck)), (17, 18));
		assert_eq!(validate(&rules, &deck), Err(invalid("cost 18/17")));
		let j7 = RuleSet::pattern_maker();
		for t in &mut deck {
			t.dots = 2;
		}
		assert!(validate(&j7, &deck).is_ok());
		deck[10].dots = 3;
		assert_eq!(validate(&j7, &deck), Err(invalid("movement 23/22")));
		assert!(validate_bench_pick(&j7, &deck, &[], DraftRound::Opening, &opening).is_err());
		assert!(validate(&RuleSet::legacy_control(), &deck).is_ok());
	}

	#[test]
	fn validates_sizes_distinct_indices_and_combined_ring_cap() {
		let mut deck: Vec<_> = (0..12)
			.map(|i| {
				let kind = if i < 6 || i == 11 { RingType::Zag } else { RingType::Normal };
				Tile::with_typed_rings(
					i + 1,
					Player::One,
					&[(TileColor::ALL[i as usize % TileColor::ALL.len()], kind)],
					1,
					1,
				)
			})
			.collect();
		let opening = [0, 1, 2, 3, 4, 5, 6];
		for bad in [
			&[0, 1, 2, 3][..],
			&[0, 1, 2, 3, 4, 5, 0],
			&[0, 1, 2, 3, 4, 5, 12],
			&[0, 1, 2, 3, 4, 5, 11],
		] {
			assert!(validate_bench_pick(&RuleSet::default(), &deck, &[], DraftRound::Opening, bad)
				.is_err());
		}
		assert!(validate_bench_pick(
			&RuleSet::default(),
			&deck,
			&[],
			DraftRound::Opening,
			&opening
		)
		.is_ok());
		assert!(validate_bench_pick(
			&RuleSet::default(),
			&deck,
			&opening,
			DraftRound::Extend,
			&[7, 8, 9, 10]
		)
		.is_ok());
		for bad in [&[7, 8, 9][..], &[7, 8, 9, 11], &[6, 7, 8, 9], &[7, 8, 9, 9], &[7, 8, 9, 255]] {
			assert!(validate_bench_pick(
				&RuleSet::default(),
				&deck,
				&opening,
				DraftRound::Extend,
				bad
			)
			.is_err());
		}
		deck.remove(10);
		assert!(validate_bench_pick(
			&RuleSet::default(),
			&deck,
			&[],
			DraftRound::Opening,
			&opening
		)
		.is_err());
	}
}
