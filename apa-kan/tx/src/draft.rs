//! Signed 7+4 bench selection. Picks stay local until both commitments for
//! their round are durable. The order of each player's picks is significant.
use apa_kan_core::deck::{self, SetupConfig, SetupRecord, BENCH_EXTEND, BENCH_OPENING};
use apa_kan_core::game::Tile;
use apa_kan_core::{Game, RuleSet};
use apa_kan_view::{BenchDraft, DraftRound, Seat};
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

/// Core's unfiltered collections in absolute index order.
pub fn bench_decks(seed: u64) -> [Vec<Tile>; 2] {
	let mut next_id = 1;
	deck::generate_both_collections(
		&RuleSet::default(),
		&SetupConfig::for_seed(seed),
		seed,
		&mut next_id,
	)
}

fn invalid(reason: &str) -> TxError {
	TxError::Illegal { reason: reason.into() }
}

/// Both the UI before sealing and the fold after opening use this check.
pub fn validate_bench_pick(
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
	if !deck::respects_type_cap(&chosen) {
		return Err(invalid("bench exceeds ring type cap"));
	}
	if round == DraftRound::Opening {
		let reserves: Vec<_> = deck.iter().filter(|t| !chosen.contains(t)).copied().collect();
		if !can_complete(&mut chosen, &reserves) {
			return Err(invalid("opening leaves no legal extension"));
		}
	}
	Ok(())
}

// At most C(20,4) extensions, normally done on the first legal four.
fn can_complete(chosen: &mut Vec<Tile>, rest: &[Tile]) -> bool {
	if chosen.len() == deck::BENCH_SIZE {
		return true;
	}
	for (i, tile) in rest.iter().enumerate() {
		chosen.push(*tile);
		let ok = deck::respects_type_cap(chosen) && can_complete(chosen, &rest[i + 1..]);
		chosen.pop();
		if ok {
			return true;
		}
	}
	false
}

pub(crate) fn apply(
	draft: &mut BenchDraft,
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
	let decks = bench_decks(seed);
	validate_bench_pick(&decks[i], &draft.opening[i], draft.round, indices)?;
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
	validate_bench_pick(&decks[other], &draft.opening[other], DraftRound::Extend, picks[other])?;
	let tiles = |i: usize, ids: &[u8]| ids.iter().map(|&j| decks[i][usize::from(j)]).collect();
	let setup = SetupConfig::for_seed(seed);
	let record = SetupRecord {
		pick7: [0, 1].map(|i| tiles(i, &draft.opening[i])),
		extend: [0, 1].map(|i| tiles(i, picks[i])),
		decks,
		strategy: setup.pick,
		deck_seed: seed,
		deck_noise: setup.deck_noise,
		p1_deck: setup.p1_deck,
		p2_deck: setup.p2_deck,
	};
	Ok(Some(Game::from_setup_record(RuleSet::default(), seed, record)))
}

#[cfg(test)]
mod tests {
	use super::*;
	use apa_kan_core::game::{Player, RingType, TileColor};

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
	fn validates_sizes_distinct_indices_and_combined_ring_cap() {
		let mut deck: Vec<_> = (0..12)
			.map(|i| {
				let kind = if i < 6 || i == 11 { RingType::Zag } else { RingType::Normal };
				Tile::with_typed_rings(i + 1, Player::One, &[(TileColor::ALL[0], kind)], 1, 1)
			})
			.collect();
		let opening = [0, 1, 2, 3, 4, 5, 6];
		for bad in [
			&[0, 1, 2, 3][..],
			&[0, 1, 2, 3, 4, 5, 0],
			&[0, 1, 2, 3, 4, 5, 12],
			&[0, 1, 2, 3, 4, 5, 11],
		] {
			assert!(validate_bench_pick(&deck, &[], DraftRound::Opening, bad).is_err());
		}
		assert!(validate_bench_pick(&deck, &[], DraftRound::Opening, &opening).is_ok());
		assert!(validate_bench_pick(&deck, &opening, DraftRound::Extend, &[7, 8, 9, 10]).is_ok());
		for bad in [&[7, 8, 9][..], &[7, 8, 9, 11], &[6, 7, 8, 9], &[7, 8, 9, 9], &[7, 8, 9, 255]] {
			assert!(validate_bench_pick(&deck, &opening, DraftRound::Extend, bad).is_err());
		}
		deck.remove(10);
		assert!(validate_bench_pick(&deck, &[], DraftRound::Opening, &opening).is_err());
	}
}
