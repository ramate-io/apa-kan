//! Derived recording data. All decisions use the engine's current state,
//! including opening debt, deployment bans and the two-turn return window.
use super::{Cell, Site};
use crate::board::NodeId;
use crate::game::{Action, ActionOutcome, EndReason, Game, GameStatus};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "UPPERCASE")]
enum Lost {
	Add { bench_index: usize, to: NodeId },
	Move { from: NodeId, to: NodeId },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
	add_options: usize,
	suicide_bans: usize,
	owned_multi: usize,
	unsupported: usize,
	support_lost: usize,
	lost_actions: Vec<Lost>,
	#[serde(skip_serializing_if = "Option::is_none")]
	defenses: Option<usize>,
	#[serde(skip_serializing_if = "Option::is_none")]
	sites: Option<Vec<Site>>,
}

impl Game {
	pub fn study_decision(&self, action: Option<Action>) -> Result<Decision, String> {
		let mut active = self.clone();
		if action.is_none() {
			if !matches!(active.status,GameStatus::Won{reason:EndReason::LockedOut,winner} if winner!=active.current_player())
			{
				return Err("expected stranded seat".into());
			}
			active.status = GameStatus::InProgress;
		}
		let actor = active.current_player();
		let legal = active.legal_actions();
		if action.is_none() != legal.is_empty() {
			return Err("lockout disagrees with generator".into());
		}
		let mut c = active.clone();
		c.study = Cell::C;
		let mut d = Decision {
			add_options: 0,
			suicide_bans: 0,
			owned_multi: 0,
			unsupported: 0,
			support_lost: 0,
			lost_actions: vec![],
			defenses: action.map(|_| active.pattern_hold_break_actions().len()),
			sites: action.map(|a| active.study_sites(a)),
		};
		for &node in active.add_spawns(actor) {
			if active.tile_at(node).is_some() {
				continue;
			}
			for i in 0..active.bench(actor).len() {
				d.add_options += 1;
				d.suicide_bans += usize::from(active.add_is_banned_suicide(i, node));
			}
		}
		if d.add_options - d.suicide_bans != active.legal_adds().len() {
			return Err("ADD counts disagree".into());
		}
		for (n, t) in active.tiles().filter(|(_, t)| t.owner == actor && t.n_rings > 1) {
			d.owned_multi += 1;
			if !active.move_is_supported(n, t) {
				d.unsupported += 1;
				d.support_lost += usize::from(c.move_is_supported(n, t));
			}
		}
		if active.study != Cell::C {
			let (mut add, mut mv) = (false, false);
			for a in c.legal_actions() {
				if legal.contains(&a) {
					continue;
				}
				match a {
					Action::Add { bench_index, node } if !add => {
						add = true;
						d.lost_actions.push(Lost::Add { bench_index, to: node })
					}
					Action::Move { from, to } if !mv => {
						mv = true;
						d.lost_actions.push(Lost::Move { from, to })
					}
					_ => {}
				}
				if add && mv {
					break;
				}
			}
		}
		Ok(d)
	}
}

impl Decision {
	pub fn verify_removals(&self, cell: Cell, outcome: &ActionOutcome) -> Result<(), String> {
		let sites = self.sites.as_ref().ok_or("missing snapshot")?;
		let expected: Vec<_> = sites
			.iter()
			.filter(|s| match cell {
				Cell::C => s.c,
				Cell::D => s.d,
				Cell::E => s.e,
				Cell::F => s.f,
			})
			.map(|s| s.node)
			.collect();
		if outcome.removals.len() != expected.len()
			|| outcome.removals.iter().any(|r| !expected.contains(&r.node))
		{
			return Err("snapshot does not predict simultaneous removal set".into());
		}
		Ok(())
	}
}
