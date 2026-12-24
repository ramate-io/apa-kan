//! Historical delivery control. Run against a fresh, local test ledger.
use apa_kan_account::Seed;
use apa_kan_tx::{seed_commitment, TxPayload, TxResponse, TxSigner, GENESIS_PREV};
use apa_kan_view::HostedGameView;
use std::time::{Duration, Instant};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	let base = "http://127.0.0.1:3123/v1";
	let stream = "game/bench";
	let players = [1, 2].map(|n| TxSigner::from_seed(&Seed::from_bytes([n; 32])));
	let http = [reqwest::Client::new(), reqwest::Client::new()];
	let mut seq = 0;
	let mut prev = GENESIS_PREV.to_owned();
	let mut view: Option<HostedGameView> = None;
	println!("move,sign_us,post_us,visible_state_us");
	for i in 0..27 {
		let (seat, payload) = match i {
			0 => (
				0,
				TxPayload::GameCreateV3 {
					manual_bench: false,
					seat: 1,
					label: String::new(),
					seed_commit: seed_commitment(stream, &[3; 32]),
					preview_pk: std::env::var("PK0").ok(),
				},
			),
			1 => (
				1,
				TxPayload::GameJoin { label: String::new(), preview_pk: std::env::var("PK1").ok() },
			),
			2 => (0, TxPayload::GameReveal { salt: hex::encode([3; 32]) }),
			_ => {
				let g = view.as_ref().unwrap().game.as_ref().unwrap();
				if g.legal.is_empty() {
					break;
				}
				(g.to_move as usize - 1, TxPayload::GameMove { action: g.legal[0] })
			}
		};
		let next_poll = Instant::now() + Duration::from_millis(1500);
		if i >= 3 {
			tokio::time::sleep(Duration::from_millis((i * 593 + 149) % 1500)).await;
		}
		let start = Instant::now();
		let tx = players[seat].sign("apa-kan-local", stream, seq, &prev, payload)?;
		let signed = start.elapsed();
		let reply: TxResponse = http[seat]
			.post(format!("{base}/tx"))
			.json(&tx)
			.send()
			.await?
			.error_for_status()?
			.json()
			.await?;
		let ack = start.elapsed();
		seq = reply.view.ledger.seq;
		prev = reply.view.ledger.head.clone();
		if i >= 3 {
			let mut poll = next_poll;
			while poll < Instant::now() {
				poll += Duration::from_millis(1500);
			}
			tokio::time::sleep_until(poll.into()).await;
			let opponent: HostedGameView = http[1 - seat]
				.get(format!("{base}/games/bench"))
				.send()
				.await?
				.error_for_status()?
				.json()
				.await?;
			assert_eq!(opponent, reply.view);
			opponent.game.as_ref().unwrap().replay()?;
			println!(
				"{},{},{},{}",
				i - 2,
				signed.as_micros(),
				ack.as_micros(),
				start.elapsed().as_micros()
			);
		}
		view = Some(reply.view);
	}
	Ok(())
}
