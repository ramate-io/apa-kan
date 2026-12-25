//! Private, per-session bench selection. Only the commitment can leave this
//! module until both seats have committed to their choices in the same round.
use crate::Session;
use apa_kan_tx::{
	bench_commitment, bench_decks, owned_decks, starter_decks, starter_seeds, validate_bench_pick,
	TxPayload,
};
use apa_kan_view::{BenchDraft, DraftRound, GamePhase};

pub(crate) struct Selection {
	round: DraftRound,
	indices: Vec<u8>,
	salt: [u8; 32],
	commitment: String,
}

impl Session {
	fn draft(&self) -> Option<(&BenchDraft, usize)> {
		let v = self.view()?;
		if v.phase != GamePhase::Drafting {
			return None;
		}
		Some((v.draft.as_ref()?, usize::from(self.seat()? - 1)))
	}

	/// A pick survives transport loss, a new head from the other seat and a
	/// retry. Forget it on round change, reveal, or a competing local device.
	pub(crate) fn reconcile_bench(&mut self) {
		let Some(choice) = &self.selection else { return };
		if !self.draft().is_some_and(|(d, i)| {
			d.round == choice.round
				&& d.picks[i].is_none()
				&& d.commitments[i].as_ref().is_none_or(|c| *c == choice.commitment)
		}) {
			self.selection = None;
		}
	}

	pub fn bench_prompt(&self) -> Option<(u64, DraftRound, [Vec<u8>; 2])> {
		let (d, i) = self.draft()?;
		if self.selection.is_some() || d.picks[i].is_some() {
			return None;
		}
		Some((d.seed?, d.round, d.opening.clone()))
	}

	pub fn choose_bench(&mut self, indices: Vec<u8>, salt: [u8; 32]) -> Result<(), String> {
		let (seed, round, _) = self.bench_prompt().ok_or("No selection due")?;
		let (d, i) = self.draft().ok_or("No draft")?;
		let v = self.view().ok_or("No game")?;
		let rules = v.rule_set()?;
		let decks = match starter_seeds(v.v, &v.seats)? {
			Some(seeds) if v.v == apa_kan_view::OWNED_GAME_SCHEMA => {
				owned_decks(&rules, seeds, &v.owned)?
			}
			Some(seeds) => starter_decks(&rules, seeds),
			None => bench_decks(&rules, seed),
		};
		validate_bench_pick(&rules, &decks[i], &d.opening[i], round, &indices)
			.map_err(|e| e.to_string())?;
		let commitment = bench_commitment(
			&v.ledger.stream,
			seed,
			self.seat().ok_or("No seat")?,
			round,
			&indices,
			&salt,
		);
		if d.commitments[i].as_ref().is_some_and(|c| *c != commitment) {
			return Err(
				"Select the original tiles in the original order on the same device.".into()
			);
		}
		self.selection = Some(Selection { round, indices, salt, commitment });
		Ok(())
	}

	/// Only for signed submission to the host. Re-evaluate on each new head
	/// because two players can confirm at the same sequence number.
	pub fn bench_transaction(&self) -> Option<TxPayload> {
		let (d, i) = self.draft()?;
		let choice = self.selection.as_ref()?;
		if d.commitments[i].is_none() {
			return Some(TxPayload::GameBenchCommit { commitment: choice.commitment.clone() });
		}
		d.commitments.iter().all(Option::is_some).then(|| TxPayload::GameBenchReveal {
			indices: choice.indices.clone(),
			salt: hex::encode(choice.salt),
		})
	}
}
