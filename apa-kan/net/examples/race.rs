//! Local-only integration benchmark. One monotonic clock, two independent
//! clients, real signed POSTs. Reports time to usable game state, not pixels.
#![allow(clippy::unwrap_used)]
#[cfg(target_arch = "wasm32")]
fn main() {}
#[cfg(not(target_arch = "wasm32"))]
fn main() {
	let mode = std::env::args().nth(1).unwrap_or_default();
	match mode.as_str() {
		"direct" => native::run(true, || {
			apa_kan_net::WebRtcPeer::new(std::env::var("APAKAN_STUN_URL").ok())
		}),
		"push" | "poll" => native::run(false, || apa_kan_net::NoPeer),
		_ => panic!("choose direct, push, or poll (poll requires a pre-push server)"),
	}
}
#[cfg(not(target_arch = "wasm32"))]
mod native {
	use apa_kan_account::Seed;
	use apa_kan_net::*;
	use apa_kan_tx::{
		game::replay, preview::PreviewKey, seed_commitment, TxPayload, TxSigner, GENESIS_PREV,
	};
	use apa_kan_view::GamePhase;
	use std::{
		sync::Arc,
		thread,
		time::{Duration, Instant},
	};

	const BASE: &str = "http://127.0.0.1:3123";
	const STREAM: &str = "game/bench";

	pub fn run<P: PeerTransport>(direct: bool, peer: impl Fn() -> P) {
		// Also sample turn-taking with a pause long enough to drain a
		// previous SCTP send. Keep the burst and paced samples separate.
		let paced = std::env::args().nth(2).as_deref() == Some("--paced");
		let start = Instant::now();
		let ms = || start.elapsed().as_millis() as u64;
		let pause = || thread::sleep(Duration::from_micros(500));
		let polling = std::env::args().nth(1).as_deref() == Some("poll");
		let signers = [1, 2].map(|n| Arc::new(TxSigner::from_seed(&Seed::from_bytes([n; 32]))));
		let mut clients = [0, 1].map(|i| {
			Client::new(
				Session::new("bench".into(), signers[i].account().to_hex()),
				HttpWebSocketHost::new(BASE, "bench"),
				peer(),
				direct.then(PreviewKey::fresh),
			)
		});
		let public = [0, 1]
			.map(|i| clients[i].preview_public().or_else(|| std::env::var(format!("PK{i}")).ok()));
		if direct {
			for (i, pk) in public.iter().enumerate() {
				eprintln!("PK{i}={}", pk.as_ref().unwrap());
			}
		}
		let mut genesis = HttpWebSocketHost::new(BASE, "bench");
		let mut prev = GENESIS_PREV.to_string();
		for (n, (i, payload)) in [
			(
				0,
				TxPayload::GameCreateV3 {
					manual_bench: false,
					seat: 1,
					label: String::new(),
					seed_commit: seed_commitment(STREAM, &[3; 32]),
					preview_pk: public[0].clone(),
				},
			),
			(1, TxPayload::GameJoin { label: String::new(), preview_pk: public[1].clone() }),
			(0, TxPayload::GameReveal { salt: hex::encode([3; 32]) }),
		]
		.into_iter()
		.enumerate()
		{
			let tx = signers[i].sign("apa-kan-local", STREAM, n as u64, &prev, payload).unwrap();
			prev = tx.id_hex().unwrap();
			assert!(genesis.submit(tx));
			loop {
				match genesis.poll(ms()) {
					Some(HostEvent::Accepted(_)) => break,
					Some(HostEvent::Rejected { message, .. }) => {
						panic!("use a fresh ledger ({message})")
					}
					_ => {
						assert!(ms() < 20_000, "check test server");
						pause();
					}
				}
			}
		}
		let setup = Instant::now();
		let ready = |c: &Client<HttpWebSocketHost, P>| {
			c.online && (polling || c.push) && (!direct || c.direct)
		};
		let mut reconnect = None;
		let mut peer_recovery = None;
		loop {
			for i in 0..2 {
				clients[i].tick(ms(), Some(&signers[i]));
			}
			if clients.iter().all(&ready) {
				break;
			}
			assert!(setup.elapsed().as_secs() < 25, "setup timeout");
			pause();
		}
		eprintln!("setup_us={}", setup.elapsed().as_micros());
		println!("move,local_and_enqueue_us,sign_us,opponent_state_us,opponent_commit_us,both_confirmed_us,preview,corrections,preview_tick_us");
		let mut n = 0;
		loop {
			let view = clients[0].session.view().unwrap();
			assert_eq!(clients[1].session.view(), Some(view));
			if view.phase == GamePhase::Finished {
				break;
			}
			let g = view.game.as_ref().unwrap();
			let i = (g.to_move - 1) as usize;
			let seq = view.ledger.seq;
			let action = g.legal[0];
			n += 1;
			assert!(n <= 201);
			if n == 25 && direct {
				peer_recovery = Some(Instant::now());
				clients[0].peer_failed();
				clients[1].peer_failed();
			}
			if n == 45 && !polling {
				let timer = Instant::now();
				for c in &mut clients {
					c.network_changed();
				}
				loop {
					for j in 0..2 {
						clients[j].tick(ms(), Some(&signers[j]));
					}
					if clients.iter().all(|c| c.push) {
						break;
					}
					assert!(timer.elapsed().as_secs() < 15);
					pause();
				}
				eprintln!("host_recovery_us={}", timer.elapsed().as_micros());
				reconnect = Some(timer);
			}
			if paced {
				let wait = Instant::now();
				while wait.elapsed() < Duration::from_millis(350) {
					for j in 0..2 {
						clients[j].tick(ms(), Some(&signers[j]));
					}
					pause();
				}
			}
			let t = Instant::now();
			let job = clients[i].play(&signers[i], action).unwrap();
			let local = t.elapsed();
			let signer = signers[i].clone();
			let mut worker = Some(thread::spawn(move || {
				let before = Instant::now();
				let signed = signer.sign_prepared(job).unwrap();
				(signed, before.elapsed())
			}));
			let (mut first, mut confirmed, mut sign) = (None, None, None);
			let mut preview = None;
			let mut corrections = 0;
			loop {
				if worker.as_ref().is_some_and(|w| w.is_finished()) {
					let (signed, duration) = worker.take().unwrap().join().unwrap();
					sign = Some(duration);
					assert!(clients[i].submit(signed));
				}
				for j in [1 - i, i] {
					let drain = Instant::now();
					let update = clients[j].tick(ms(), Some(&signers[j]));
					if update.corrected {
						corrections += 1;
					}
					if j != i {
						if clients[j].session.incoming() {
							preview.get_or_insert(drain.elapsed());
						}
						if update.present {
							first.get_or_insert(t.elapsed());
						}
						if clients[j].session.view().unwrap().ledger.seq > seq {
							confirmed.get_or_insert(t.elapsed());
						}
					}
				}
				if direct && clients.iter().all(|c| c.direct) {
					if let Some(t) = peer_recovery.take() {
						eprintln!("peer_recovery_us={}", t.elapsed().as_micros());
					}
					if let Some(t) = reconnect.take() {
						eprintln!("both_recovery_us={}", t.elapsed().as_micros());
					}
				}
				if clients.iter().all(|c| c.session.view().unwrap().ledger.seq == seq + 1) {
					break;
				}
				assert!(t.elapsed().as_secs() < 20, "timeout on move {n}");
				pause();
			}
			println!(
				"{n},{},{},{},{},{},{},{},{}",
				local.as_micros(),
				sign.unwrap().as_micros(),
				first.unwrap().as_micros(),
				confirmed.unwrap().as_micros(),
				t.elapsed().as_micros(),
				u8::from(preview.is_some()),
				corrections,
				preview.map(|d| d.as_micros().to_string()).unwrap_or_default()
			);
			assert_eq!(corrections, 0);
			if n == 24 && !polling {
				assert!(clients.iter().all(|c| c.host.snapshot_count() == 1));
			}
			if n == 25 && direct {
				let t = Instant::now();
				while !clients.iter().all(&ready) {
					for j in 0..2 {
						clients[j].tick(ms(), Some(&signers[j]));
					}
					assert!(t.elapsed().as_secs() < 25, "peer did not recover");
					pause();
				}
				if let Some(t) = peer_recovery.take() {
					eprintln!("peer_recovery_us={}", t.elapsed().as_micros());
				}
			}
			if (polling || paced) && n == 24 {
				break;
			}
		}
		let mut audit = HttpWebSocketHost::new(BASE, "bench");
		audit.history(0);
		let end = Instant::now();
		loop {
			if let Some(HostEvent::History(log)) = audit.poll(ms()) {
				let txs: Vec<_> = log.into_iter().map(|e| e.tx).collect();
				let state = replay("apa-kan-local", &txs).unwrap().unwrap();
				for c in clients {
					assert_eq!(c.session.view(), Some(&state.view()));
				}
				eprintln!("replay_ok=true moves={n} phase={:?}", state.phase);
				break;
			}
			assert!(end.elapsed().as_secs() < 30);
			pause();
		}
	}
}
