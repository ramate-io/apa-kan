//! Recheck two client models against the signed acceptance stream, without sockets.
use apa_kan_core::game::{Game, Player::*};
use apa_kan_net::Session;
use apa_kan_tx::{game::replay, live::CommittedTx, preview::Preview, TxPayload};
fn same(g: &Game, other: &Game) {
	assert!(g.tiles().eq(other.tiles()));
	for p in [One, Two] {
		assert_eq!(g.graveyard(p), other.graveyard(p));
		assert_eq!(g.bench(p), other.bench(p));
	}
	assert_eq!(g.pattern_hold(), other.pattern_hold());
	assert_eq!(g.status(), other.status());
	assert_eq!(g.legal_actions(), other.legal_actions());
}
fn main() {
	let path = std::env::args().nth(1).unwrap();
	let stream: Vec<CommittedTx> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
	let txs: Vec<_> = stream.iter().map(|e| e.tx.clone()).collect();
	let chain = &txs[0].body.chain;
	let final_view = replay(chain, &txs).unwrap().unwrap().view();
	let make = |i: usize| {
		Session::new(final_view.id.clone(), final_view.seats[i].as_ref().unwrap().account.clone())
	};
	let mut clients = [make(0), make(1)];
	let (mut moves, mut holds, mut max_fifo) = (0, 0, 0);
	for (i, e) in stream.iter().enumerate() {
		let next = replay(chain, &txs[..=i]).unwrap().unwrap();
		let view = next.view();
		if let TxPayload::GameMove { action } = e.tx.body.payload {
			let p = Preview {
				generation: 1,
				seq: e.seq,
				prev: hex::decode(&e.tx.body.prev).unwrap().try_into().unwrap(),
				id: e.tx.id().unwrap(),
				action,
			};
			let receiver = &mut clients[1 - moves % 2];
			receiver.set_generation(Some(1));
			let g = next.game.as_ref().unwrap();
			assert!(receiver.preview(&p, 0));
			same(g, receiver.game().unwrap());
			moves += 1;
			max_fifo = max_fifo.max(g.graveyard(One).len());
		}
		for (j, c) in clients.iter_mut().enumerate() {
			c.commit(e).unwrap();
			assert_eq!(c.view().unwrap(), &view);
			if let Some(g) = next.game.as_ref() {
				same(g, c.game().unwrap());
				if g.pattern_hold().is_some() && !g.status().is_over() {
					*c = make(j);
					c.snapshot(&view).unwrap();
					same(g, c.game().unwrap());
					holds += 1;
				}
			}
		}
	}
	println!(
		"{} commits, {} previews, {} snapshot restores, max queue {}",
		stream.len(),
		moves,
		holds,
		max_fifo
	);
}
