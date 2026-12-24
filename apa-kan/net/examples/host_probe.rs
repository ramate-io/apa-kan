//! Headless native and browser clients for tests/host_browser.py.
//! Runs the real transport and session. The driver signs synchronously for testing.
#![allow(clippy::unwrap_used)]
use apa_kan_account::Seed;
use apa_kan_net::{Client, HttpWebSocketHost, NoPeer, Session};
use apa_kan_tx::{TxPayload, TxSigner};
use apa_kan_view::GamePhase;
use serde_json::json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

const SALT: [u8; 32] = [7; 32];

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Probe {
	client: Client<HttpWebSocketHost, NoPeer>,
	key: TxSigner,
	seat: u8,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Probe {
	#[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
	pub fn new(base: &str, id: &str, seat: u8) -> Self {
		#[cfg(target_arch = "wasm32")]
		std::panic::set_hook(Box::new(|info| wasm_bindgen::throw_str(&info.to_string())));
		let key = TxSigner::from_seed(&Seed::from_bytes([seat; 32]));
		let session = Session::new(id.into(), key.account().to_hex());
		let host = HttpWebSocketHost::new(base, id);
		Self { key, client: Client::new(session, host, NoPeer, None), seat }
	}

	pub fn view(&self) -> String {
		serde_json::to_string(self.client.session.view().unwrap()).unwrap()
	}

	pub fn step(&mut self, now: u32, act: bool) -> String {
		let c = &mut self.client;
		let update = c.tick(now.into(), Some(&self.key));
		assert!(
			!update.corrected && update.warning.is_none(),
			"correction={} warning={:?}",
			update.corrected,
			update.warning
		);
		let Some(view) = c.session.view() else { return "null".into() };
		let h = view.ledger.clone();
		let state = json!({
			"seq": h.seq, "head": h.head, "ready": c.push && c.online,
			"gets": c.host.snapshot_count(), "done": view.phase == GamePhase::Finished,
			"moves": view.game.as_ref().map(|g| g.seq),
		});
		if act && c.online && c.push && !c.pending() {
			let phase = view.phase;
			let setup = match (phase, self.seat) {
				(GamePhase::Drafting, seat) => {
					// Alternate submissions so any extra GET here is unexpected.
					// Both clients choose from their own local core instance.
					if (h.seq - 3) % 2 != u64::from(seat - 1) {
						return state.to_string();
					}
					if let Some((seed, round, _)) = c.session.bench_prompt() {
						let game = apa_kan_core::Game::new(Default::default(), seed);
						let deal = game.setup_record().unwrap();
						let i = usize::from(seat - 1);
						let picks = match round {
							apa_kan_view::DraftRound::Opening => &deal.pick7[i],
							apa_kan_view::DraftRound::Extend => &deal.extend[i],
						};
						let indices = picks
							.iter()
							.map(|t| deal.decks[i].iter().position(|x| x.id == t.id).unwrap() as u8)
							.collect();
						c.session.choose_bench(indices, rand::random()).unwrap();
					}
					c.session.bench_transaction()
				}
				(GamePhase::Open, 2) => {
					Some(TxPayload::GameJoin { label: String::new(), preview_pk: None })
				}
				(GamePhase::Revealing, 1) => {
					Some(TxPayload::GameReveal { salt: hex::encode(SALT) })
				}
				_ => None,
			};
			if let Some(payload) = setup {
				let tx = self.key.sign(&h.chain, &h.stream, h.seq, &h.head, payload).unwrap();
				assert!(c.submit(tx));
			} else if phase == GamePhase::Playing {
				let game = c.session.view().unwrap().game.as_ref().unwrap();
				if game.to_move == self.seat {
					// One greedy native seat and a first-legal browser opponent.
					// This exercises real formations without a timing budget.
					let action = if self.seat == 1 {
						let position = c.session.game().unwrap();
						let player = position.current_player();
						*game
							.legal
							.iter()
							.max_by_key(|&&action| {
								let mut next = position.clone();
								next.apply(action.into()).unwrap();
								apa_kan_core::ai::evaluate(&next, player, 0)
							})
							.unwrap()
					} else {
						game.legal[0]
					};
					let job = c.play(&self.key, action).unwrap();
					assert!(c.submit(self.key.sign_prepared(job).unwrap()));
				}
			}
		}
		state.to_string()
	}
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
	use apa_kan_tx::{game_stream, seed_commitment, GENESIS_PREV};
	let mut args = std::env::args().skip(1);
	let base = args.next().unwrap();
	assert!(base.starts_with("http://127.0.0.1:"));
	let id = args.next().unwrap();
	let mut probe = Probe::new(&base, &id, 1);
	let stream = game_stream(&id);
	let create = TxPayload::GameCreateV3 {
		manual_bench: args.next().as_deref() == Some("--draft"),
		seat: 1,
		label: String::new(),
		seed_commit: seed_commitment(&stream, &SALT),
		preview_pk: None,
	};
	let tx = probe.key.sign("apa-kan-local", &stream, 0, GENESIS_PREV, create).unwrap();
	let mut req = ehttp::Request::post(format!("{base}/v1/tx"), serde_json::to_vec(&tx).unwrap());
	req.headers = ehttp::Headers::new(&[("Content-Type", "application/json")]);
	assert!(ehttp::fetch_blocking(&req).unwrap().ok);
	println!("created");
	let start = std::time::Instant::now();
	for command in std::io::stdin().lines().map_while(Result::ok) {
		if command == "view" {
			println!("{}", probe.view());
			continue;
		}
		if command == "verify" || command == "audit" {
			let log = ehttp::fetch_blocking(&ehttp::Request::get(format!(
				"{base}/v1/games/{id}/txs?from=0"
			)))
			.unwrap();
			let entries: Vec<apa_kan_tx::live::CommittedTx> =
				serde_json::from_slice(&log.bytes).unwrap();
			let txs: Vec<_> = entries.into_iter().map(|e| e.tx).collect();
			let state = apa_kan_tx::game::replay("apa-kan-local", &txs).unwrap().unwrap();
			assert_eq!(Some(&state.view()), probe.client.session.view());
			println!("{}", probe.view());
			if command == "verify" {
				break;
			}
			continue;
		}
		println!("{}", probe.step(start.elapsed().as_millis() as u32, command == "play"));
	}
}

#[cfg(target_arch = "wasm32")]
fn main() {}
