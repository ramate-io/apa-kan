//! Same fixed deal for both clients. No system clock, sockets, or sleeps.
#![allow(clippy::unwrap_used)]
use apa_kan_account::Seed;
use apa_kan_net::{
	simulation::{Request, SimHost, SimPeer},
	Client, HostEvent, HostTransport, NoPeer, PeerEvent, PeerTransport, Session,
};
use apa_kan_tx::{
	game::replay,
	live::{ClientFrame, CommittedTx, ServerFrame, Signal},
	preview::{Preview, PreviewKey, COUNTER_LEN},
	seed_commitment, GameState, SignedTx, TxPayload, TxSigner, GENESIS_PREV,
};
use apa_kan_view::{ActionWire, GamePhase};

const STREAM: &str = "game/bench";
const CHAIN: &str = "apa-kan-local";
const GENERATION: u64 = 42;

fn event(tx: SignedTx) -> CommittedTx {
	CommittedTx { seq: tx.body.seq, hash: tx.id_hex().unwrap(), committed_at_unix: 1234, tx }
}

#[derive(Clone)]
struct Match {
	players: [std::sync::Arc<TxSigner>; 2],
	log: Vec<SignedTx>,
	state: GameState,
}

impl Match {
	fn new() -> Self {
		Self::with_keys([None, None])
	}

	fn with_keys([one, two]: [Option<String>; 2]) -> Self {
		Self::setup(one, two, false)
	}

	fn setup(one: Option<String>, two: Option<String>, manual: bool) -> Self {
		Self::with_creation(
			TxPayload::GameCreateV3 {
				manual_bench: manual,
				seat: 1,
				label: String::new(),
				seed_commit: seed_commitment(STREAM, &[3; 32]),
				preview_pk: one,
			},
			two,
		)
	}

	fn with_creation(create: TxPayload, two: Option<String>) -> Self {
		let players =
			[1, 2].map(|i| std::sync::Arc::new(TxSigner::from_seed(&Seed::from_bytes([i; 32]))));
		let mut log = vec![];
		let mut head = GENESIS_PREV.to_owned();
		for (actor, payload) in [
			(0, create),
			(1, TxPayload::GameJoin { label: "".into(), preview_pk: two }),
			(0, TxPayload::GameReveal { salt: hex::encode([3; 32]) }),
		] {
			let tx = players[actor].sign(CHAIN, STREAM, log.len() as u64, &head, payload).unwrap();
			head = tx.id_hex().unwrap();
			log.push(tx);
		}
		let state = replay(CHAIN, &log).unwrap().unwrap();
		Self { players, log, state }
	}

	fn client(&self, i: usize) -> Session {
		let mut s = Session::new("bench".into(), self.players[i].account().to_hex());
		s.snapshot(&self.state.view()).unwrap();
		s.set_generation(Some(GENERATION));
		s
	}

	fn action(&self, i: usize) -> ActionWire {
		self.state.game.as_ref().unwrap().legal_actions()[i].into()
	}

	fn append(&mut self, tx: SignedTx) -> CommittedTx {
		self.state = GameState::apply(Some(&self.state), &tx, &tx.id().unwrap()).unwrap().0;
		self.log.push(tx.clone());
		event(tx)
	}

	fn actor(&self) -> usize {
		self.state.game.as_ref().unwrap().current_player().index()
	}

	fn proposed(&self, action: ActionWire) -> SignedTx {
		self.players[self.actor()]
			.sign(
				CHAIN,
				STREAM,
				self.state.next_seq,
				&self.state.head,
				TxPayload::GameMove { action },
			)
			.unwrap()
	}

	fn assert_converged(&self, clients: &[Session]) {
		let replayed = replay(CHAIN, &self.log).unwrap().unwrap().view();
		for client in clients {
			assert_eq!(client.view(), Some(&replayed));
			assert!(!client.incoming() && !client.pending() && client.queued().is_none());
			assert_eq!(
				client.game().unwrap().turn_count(),
				self.state.game.as_ref().unwrap().turn_count()
			);
		}
	}
}

fn preview(tx: &SignedTx) -> Preview {
	let TxPayload::GameMove { action } = tx.body.payload else { unreachable!() };
	Preview {
		generation: GENERATION,
		seq: tx.body.seq,
		prev: hex::decode(&tx.body.prev).unwrap().try_into().unwrap(),
		id: tx.id().unwrap(),
		action,
	}
}

#[test]
fn complete_match_loss_duplicates_server_first_and_lost_receipts() {
	let mut m = Match::new();
	let mut clients = [m.client(0), m.client(1)];
	let mut shown = [0, 0];
	let mut peer = SimPeer::default();
	peer.connect(1, GENERATION);
	assert!(matches!(peer.poll(), Some((_, PeerEvent::Connected))));
	while m.state.phase == GamePhase::Playing {
		let seq = m.state.next_seq;
		let i = m.actor();
		let j = 1 - i;
		let action = m.action(0);
		let local = clients[i].play(&m.players[i], action, seq * 100).unwrap();
		shown[i] += 1;
		let tx = m.players[i].sign_prepared(local).unwrap();
		let p = preview(&tx);
		// Drop direct connectivity for five actions. Then restart with fresh candidates.
		if seq == 8 {
			peer.signal(GENERATION, Signal::Close);
			assert!(matches!(peer.poll(), Some((_, PeerEvent::Failed))));
			for c in &mut clients {
				c.set_generation(None);
			}
		}
		if seq == 13 {
			peer.connect(1, GENERATION + 1);
			for c in &mut clients {
				c.set_generation(Some(GENERATION + 1));
			}
		}
		let p = Preview { generation: GENERATION + u64::from(seq >= 13), ..p };
		let commit = m.append(tx);
		let first = seq.is_multiple_of(3) || m.state.phase == GamePhase::Finished;
		let ready = !(8..13).contains(&seq);
		if first {
			assert_eq!(clients[j].preview(&p, seq * 100 + 1), ready);
			shown[j] += usize::from(ready);
			assert!(!clients[j].preview(&p, seq * 100 + 2));
		}
		for client in &clients {
			assert!(client.view().unwrap().result.is_none());
		}
		// Alternate HTTP first vs push first. The HTTP response is lost on odd moves.
		if seq.is_multiple_of(2) {
			let change = clients[i].snapshot(&m.state.view()).unwrap();
			assert!(change.changed && !change.present);
		}
		for (k, client) in clients.iter_mut().enumerate() {
			let change = client.commit(&commit).unwrap();
			shown[k] += usize::from(change.present);
			assert!(!change.corrected);
			assert!(!client.commit(&commit).unwrap().changed);
			assert!(!client.snapshot(&m.state.view()).unwrap().changed);
		}
		assert!(!clients[j].preview(&p, seq * 100 + 60));
		assert_eq!(shown, [m.log.len() - 3; 2]);
	}
	assert!(m.state.result().is_some());
	m.assert_converged(&clients);
}

// Check a real handoff before testing a queued response.
fn before_handoff() -> Match {
	let mut m = Match::new();
	loop {
		let mut game = m.state.game.clone().unwrap();
		game.apply(m.action(0).into()).unwrap();
		if game.current_player().index() != m.actor() {
			return m;
		}
		m.append(m.proposed(m.action(0)));
	}
}

#[test]
fn edited_reply_is_released_once_only_for_exact_commit() {
	let mut m = before_handoff();
	let j = 1 - m.actor();
	let tx = m.proposed(m.action(0));
	let p = preview(&tx);
	let mut opponent = m.client(j);
	let mut host = SimHost::default();
	let mut peer = SimPeer::default();
	assert!(opponent.preview(&p, 100));
	let actions = opponent.game().unwrap().legal_actions();
	let reply = ActionWire::from(actions[1]);
	opponent.queue(actions[0].into()).unwrap();
	opponent.cancel_reply();
	assert_eq!(opponent.queued(), None);
	opponent.queue(actions[0].into()).unwrap();
	opponent.queue(reply).unwrap();
	assert!(opponent.play(&m.players[j], reply, 101).is_err());
	assert_eq!(opponent.queued(), Some(reply));
	assert!(host.take().is_none() && peer.take().is_none());
	let commit = m.append(tx);
	let change = opponent.commit(&commit).unwrap();
	assert!(!change.present && change.changed);
	assert_eq!(change.reply, Some(reply));
	assert!(opponent.commit(&commit).unwrap().reply.is_none());
	let job = opponent.play(&m.players[j], change.reply.unwrap(), 105).unwrap();
	assert_eq!(job.body().prev, commit.hash);
	host.submit(m.players[j].sign_prepared(job).unwrap());
	let Some(Request::Submit(sent)) = host.take() else { panic!("missing reply") };
	assert!(host.take().is_none());
	assert!(!opponent.commit(&m.append(sent)).unwrap().present);
	m.assert_converged(&[opponent]);
}

#[test]
fn conflict_expiry_resign_or_connection_loss_cancels_reply() {
	let setup = before_handoff();
	let proposed = setup.proposed(setup.action(0));
	for case in 0..7 {
		let mut m = setup.clone();
		let mut clients = [m.client(0), m.client(1)];
		let j = 1 - m.actor();
		let tx = proposed.clone();
		let mut p = preview(&tx);
		match case {
			0 => p.id[0] ^= 1,           // Same move and sequence, wrong ID.
			1 => p.action = m.action(1), // Same ID, different action.
			_ => {}
		}
		let s = &mut clients[j];
		assert!(s.preview(&p, 100));
		s.queue(s.game().unwrap().legal_actions()[0].into()).unwrap();
		let e = match case {
			2 => {
				assert!(s.expire(3100).corrected);
				m.append(tx)
			}
			3 => {
				assert!(s.interrupt().corrected);
				m.append(tx)
			}
			4 => {
				assert!(s.set_generation(Some(66)).corrected);
				m.append(tx)
			}
			5 => m.append(
				m.players[j]
					.sign(CHAIN, STREAM, m.state.next_seq, &m.state.head, TxPayload::GameResign)
					.unwrap(),
			),
			6 => {
				assert!(s.preview(&preview(&m.proposed(m.action(1))), 110));
				m.append(tx)
			}
			_ => m.append(tx),
		};
		for (i, client) in clients.iter_mut().enumerate() {
			let change = client.commit(&e).unwrap();
			if i == j && matches!(case, 0 | 1 | 5) {
				assert!(change.corrected);
			}
			assert!(change.reply.is_none());
		}
		m.assert_converged(&clients);
	}
}

#[test]
fn stale_generation_invalid_parent_wrong_turn_illegal_move_and_signing_failure() {
	let mut m = Match::new();
	let tx = m.proposed(m.action(0));
	let p = preview(&tx);
	let [mut mover, mut opponent] = [m.client(0), m.client(1)];
	for bad in [
		Preview { generation: 1, ..p.clone() },
		Preview { action: ActionWire::Claim { node: 0 }, ..p.clone() },
		Preview { action: ActionWire::Pass, ..p.clone() },
		Preview { prev: [0; 32], ..p.clone() },
		Preview { action: ActionWire::Add { bench_index: usize::MAX, node: 255 }, ..p.clone() },
		Preview { seq: 0, ..p.clone() },
	] {
		assert!(!opponent.preview(&bad, 0));
	}
	assert!(!mover.preview(&p, 0));
	assert!(opponent.play(&m.players[1], p.action, 0).is_err());
	let job = mover.play(&m.players[0], p.action, 1).unwrap();
	assert!(m.players[1].sign_prepared(job).is_err());
	assert!(mover.interrupt().corrected);
	let e = m.append(tx);
	for client in [&mut mover, &mut opponent] {
		assert!(client.commit(&e).unwrap().present);
	}
	m.assert_converged(&[mover, opponent]);
}

#[test]
fn delayed_and_reordered_deltas_resync_without_rewind() {
	let mut m = Match::new();
	let mut clients = [m.client(0), m.client(1)];
	let start = m.state.view();
	let a = m.append(m.proposed(m.action(0)));
	let b = m.append(m.proposed(m.action(0)));
	let delivery = |e| HostEvent::Frame(ServerFrame::Commit(Box::new(e)));
	let mut host = SimHost::default();
	host.schedule(95, delivery(a.clone()));
	host.schedule(35, delivery(b.clone()));
	assert!(host.poll(34).is_none());
	let Some(HostEvent::Frame(ServerFrame::Commit(gap))) = host.poll(36) else {
		panic!("missing delivery")
	};
	assert!(clients[0].commit(&gap).is_err());
	host.history(clients[0].view().unwrap().ledger.seq);
	assert!(matches!(host.take(), Some(Request::History(3))));
	for e in [&a, &b] {
		assert!(clients[0].commit(e).unwrap().present);
	}
	clients[1].snapshot(&m.state.view()).unwrap();
	let Some(HostEvent::Frame(ServerFrame::Commit(late))) = host.poll(100) else {
		panic!("missing delivery")
	};
	for c in &mut clients {
		assert!(!c.commit(&late).unwrap().changed);
		assert!(!c.snapshot(&start).unwrap().changed);
		let mut fork = b.clone();
		fork.hash = "ab".repeat(32);
		assert!(c.commit(&fork).is_err());
	}
	m.assert_converged(&clients);
}

#[test]
fn version_or_hold_mismatch_cannot_advance_a_reconnecting_client() {
	let mut m = Match::new();
	let start = m.state.view();
	let mut c = m.client(0);
	m.append(m.proposed(m.action(0)));
	for version in [1, 2, 4] {
		let mut bad = m.state.view();
		bad.v = version;
		assert!(c.snapshot(&bad).is_err());
		assert_eq!(c.view(), Some(&start));
	}
	let mut bad = m.state.view();
	bad.game.as_mut().unwrap().record.v = 1;
	assert!(c.snapshot(&bad).is_err());
	let mut bad = m.state.view();
	bad.game.as_mut().unwrap().hold =
		Some(apa_kan_view::HoldView { claimant: 1, masks: vec![vec![0, 1, 2, 3]] });
	assert!(c.snapshot(&bad).is_err());
	assert_eq!(c.view(), Some(&start));
	c.snapshot(&m.state.view()).unwrap();
	m.assert_converged(&[c]);
}

#[test]
fn reconnect_checks_the_whole_projection_and_accepts_only_a_consistent_resignation() {
	for mut m in [
		Match::new(),
		Match::with_creation(
			TxPayload::GameCreate {
				seat: 1,
				label: String::new(),
				seed_commit: seed_commitment(STREAM, &[3; 32]),
				preview_pk: None,
			},
			None,
		),
	] {
		let mut c = m.client(0);
		let before = m.state.view();
		m.append(m.proposed(m.action(0)));
		for change in 0..4 {
			let mut bad = m.state.view();
			let g = bad.game.as_mut().unwrap();
			match change {
				0 => g.board.clear(),
				1 => g.legal.push(ActionWire::Pass),
				2 => g.status = apa_kan_view::StatusView::Draw { reason: "bad".into() },
				_ => g.turn += 1,
			}
			assert!(c.snapshot(&bad).is_err());
			assert_eq!(c.view(), Some(&before));
			let mut fresh = Session::new("bench".into(), String::new());
			assert!(fresh.snapshot(&bad).is_err());
			assert!(fresh.view().is_none());
		}
		let resign = m.players[0]
			.sign(CHAIN, STREAM, m.state.next_seq, &m.state.head, TxPayload::GameResign)
			.unwrap();
		m.append(resign);
		let mut bad = m.state.view();
		bad.result.as_mut().unwrap().winner = Some(1);
		assert!(c.snapshot(&bad).is_err());
		c.snapshot(&m.state.view()).unwrap();
		m.assert_converged(&[c, m.client(1)]);
	}
}

#[test]
fn setup_via_push_and_bounded_simulated_transports() {
	let m = Match::new();
	let mut spectator = Session::new("bench".to_string(), String::new());
	for tx in &m.log {
		assert!(spectator.commit(&event(tx.clone())).unwrap().changed);
	}
	assert!(!spectator.preview(&preview(&m.proposed(m.action(0))), 1));
	m.assert_converged(&[spectator]);
	let mut peer = SimPeer::default();
	peer.connect(2, 2);
	assert!(!peer.deliver(1, PeerEvent::Packet(vec![1])));
	assert!(peer.send(&[1]));
	assert_eq!(peer.take(), Some((2, vec![1])));
	let mut privacy = NoPeer;
	privacy.connect(1, 1);
	assert!(!privacy.send(&[1]) && privacy.poll().is_none());
	let mut host = SimHost::default();
	for _ in 0..64 {
		assert!(host.schedule(1, HostEvent::Disconnected));
	}
	assert!(!host.schedule(1, HostEvent::Disconnected));
	assert!(matches!(host.poll(0), Some(HostEvent::Unavailable)));
}

type SimClient = Client<SimHost, SimPeer>;

fn send_and_commit(
	m: &mut Match,
	actor: &mut SimClient,
	job: apa_kan_tx::PreparedTx,
) -> CommittedTx {
	assert!(actor.submit(m.players[m.actor()].sign_prepared(job).unwrap()));
	let Some(Request::Submit(tx)) = actor.host.take() else { panic!("missing signed move") };
	m.append(tx)
}

#[test]
fn encrypted_reply_is_private_through_jitter_and_recovery() {
	// Only the one-shot keys (and thus the deal) vary. The fault schedule
	// and choice of legal action are deterministic.
	let keys = [PreviewKey::fresh(), PreviewKey::fresh()];
	let mut m = Match::with_keys(keys.each_ref().map(|key| Some(key.public())));
	let pair = |i: usize, key| {
		let mut c = Client::new(m.client(i), SimHost::default(), SimPeer::default(), Some(key));
		let signer = Some(m.players[i].as_ref());
		c.host.schedule(1, HostEvent::Frame(ServerFrame::Ready(m.state.view().ledger)));
		c.tick(1, signer);
		assert!(matches!(c.host.take(), Some(Request::History(0))));
		c.host
			.schedule(3, HostEvent::History(m.log.iter().cloned().map(event).collect()));
		c.tick(5, signer);
		assert!(matches!(c.host.take(), Some(Request::Frame(ClientFrame::Direct { .. }))));
		c.host
			.schedule(9, HostEvent::Frame(ServerFrame::Paired { generation: GENERATION }));
		c.tick(10, signer);
		assert!(c.online && c.direct);
		c
	};
	let [first_key, second_key] = keys;
	let (mut a, mut b) = (pair(0, first_key), pair(1, second_key));

	// Peer failure between preparing and submitting must leave the host live.
	let first = a.play(&m.players[0], m.action(0)).unwrap();
	let (_, dropped) = a.peer.take().unwrap();
	for c in [&mut a, &mut b] {
		c.peer_failed();
		assert!(c.online && c.push && !c.direct);
	}
	let one = send_and_commit(&mut m, &mut a, first);
	let push = |e| HostEvent::Frame(ServerFrame::Commit(Box::new(e)));
	for (i, c) in [&mut a, &mut b].into_iter().enumerate() {
		c.host.schedule([57, 38][i], push(one.clone()));
		c.host
			.schedule(63, HostEvent::Frame(ServerFrame::Paired { generation: GENERATION + 1 }));
		let update = c.tick(68, Some(&m.players[i]));
		assert_eq!(update.present, i == 1);
		assert!(matches!(c.host.take(), Some(Request::Subscribe(_))));
		assert!(c.direct && !c.pending());
	}
	// Opening ADDs alternate. Deliver seat two's first response by host
	// only, so seat one's second packet tests its original counter.
	let response = b.play(&m.players[1], m.action(0)).unwrap();
	assert!(b.peer.take().is_some());
	let response = send_and_commit(&mut m, &mut b, response);
	for (i, c) in [&mut a, &mut b].into_iter().enumerate() {
		c.host.schedule(70, push(response.clone()));
		assert_eq!(c.tick(71, Some(&m.players[i])).present, i == 0);
		assert!(matches!(c.host.take(), Some(Request::Subscribe(_))));
	}
	let second = a.play(&m.players[0], m.action(0)).unwrap();
	let (generation, packet) = a.peer.take().unwrap();
	assert_eq!(generation, GENERATION + 1);
	assert!(packet[..COUNTER_LEN] > dropped[..COUNTER_LEN]);
	assert!(!b.peer.deliver(GENERATION, PeerEvent::Packet(dropped)));
	assert!(b.peer.deliver(generation, PeerEvent::Packet(packet.clone())));
	assert!(b.tick(74, Some(&m.players[1])).present);
	let reply = ActionWire::from(b.session.game().unwrap().legal_actions()[0]);
	b.session.queue(reply).unwrap();
	let two = send_and_commit(&mut m, &mut a, second);
	b.host.schedule(129, push(two.clone()));
	b.peer.deliver(generation, PeerEvent::Packet(packet));
	for now in [78, 101, 128] {
		let u = b.tick(now, Some(&m.players[1]));
		assert!(!u.present && u.reply.is_none() && !b.pending());
		assert!(b.host.take().is_none() && b.peer.take().is_none());
	}
	let u = b.tick(130, Some(&m.players[1]));
	assert!(!u.present && u.reply == Some(reply));
	assert!(matches!(b.host.take(), Some(Request::Subscribe(_))));
	let third = b.play(&m.players[1], u.reply.unwrap()).unwrap();
	assert_eq!(third.body().prev, two.hash);
	assert!(b.peer.take().is_some());
	let three = send_and_commit(&mut m, &mut b, third);
	b.host.schedule(146, push(three));
	b.tick(151, Some(&m.players[1]));

	// Seat one lost the HTTP acknowledgement and both pushes after append.
	a.host.schedule(152, HostEvent::Unknown { id: two.hash });
	assert!(a.tick(153, Some(&m.players[0])).corrected);
	assert!(!a.online && !a.direct && !a.push);
	assert!(a.play(&m.players[0], m.action(0)).is_err());
	a.host.schedule(416, HostEvent::Snapshot(Box::new(m.state.view())));
	a.host
		.schedule(449, HostEvent::Frame(ServerFrame::Ready(m.state.view().ledger)));
	a.tick(450, Some(&m.players[0]));
	assert!(a.online && a.push && !a.pending());
	while let Some(request) = a.host.take() {
		assert!(!matches!(request, Request::Submit(_)));
	}
	m.assert_converged(&[a.session, b.session]);
}

#[test]
fn simultaneous_benches_rebase_without_early_disclosure() {
	let m = Match::setup(None, None, true);
	assert!(m.state.view().rule_set().unwrap().is_pattern());
	complete_benches(m);
}

#[test]
fn legacy_draft_resumes_through_push_with_its_original_preview_keys() {
	let key = PreviewKey::fresh();
	let m = Match::with_creation(
		TxPayload::GameCreateDraft {
			seat: 1,
			label: String::new(),
			seed_commit: seed_commitment(STREAM, &[3; 32]),
			preview_pk: Some(key.public()),
		},
		Some(PreviewKey::fresh().public()),
	);
	let mut client = Session::new("bench".into(), m.players[0].account().to_hex());
	let entries: Vec<_> = m.log.iter().cloned().map(event).collect();
	for entry in &entries {
		client.commit(entry).unwrap();
	}
	let view = client.view().unwrap();
	assert_eq!(view, &m.state.view());
	assert_eq!(view.v, apa_kan_view::LEGACY_GAME_SCHEMA);
	assert!(!view.rule_set().unwrap().is_pattern());
	assert!(key.establish(view, 1, &entries).is_some());
	complete_benches(m);
}

#[test]
fn personal_challenge_carries_both_decks_through_signed_picks_and_reconnect() {
	let key = PreviewKey::fresh();
	let m = Match::with_creation(
		TxPayload::GameCreateStarterV1 {
			seat: 1,
			label: String::new(),
			seed_commit: seed_commitment(STREAM, &[3; 32]),
			preview_pk: Some(key.public()),
		},
		Some(PreviewKey::fresh().public()),
	);
	let view = m.state.view();
	assert_eq!(view.v, apa_kan_view::STARTER_GAME_SCHEMA);
	let entries: Vec<_> = m.log.iter().cloned().map(event).collect();
	assert!(key.establish(&view, 1, &entries).is_some());
	complete_benches(m);
}

#[test]
fn owned_deck_is_frozen_on_join_even_before_the_benches_are_revealed() {
	let slot = apa_kan_view::OwnedSlot { slot: 0, instance_id: 25, generation_id: 4 };
	let m = Match::with_creation(
		TxPayload::GameCreateOwnedV1 {
			seat: 1,
			label: String::new(),
			seed_commit: seed_commitment(STREAM, &[3; 32]),
			preview_pk: None,
			owned: vec![slot],
		},
		None,
	);
	let mut session = m.client(0);
	let mut changed = m.state.view();
	assert_eq!(changed.v, apa_kan_view::OWNED_GAME_SCHEMA);
	assert_eq!(changed.owned, [vec![slot], vec![]]);
	changed.ledger.seq += 1;
	changed.owned[0][0].instance_id += 1;
	assert_eq!(session.snapshot(&changed).err().as_deref(), Some("Changed game identity"));
	assert_eq!(session.view().unwrap(), &m.state.view());
}

fn complete_benches(mut m: Match) {
	use apa_kan_view::DraftRound;
	let mut clients = [m.client(0), m.client(1)];
	let (seed, _, _) = clients[0].bench_prompt().unwrap();
	let rules = m.state.view().rule_set().unwrap();
	let mut setup = apa_kan_core::deck::SetupConfig::for_seed(seed);
	if m.state.view().v == apa_kan_view::STARTER_GAME_SCHEMA {
		setup.starter_seeds =
			Some(m.players.each_ref().map(|p| apa_kan_tx::starter_seed(p.account())));
	}
	let game = apa_kan_core::Game::new_with_setup(rules, seed, setup);
	let canonical = game.setup_record().unwrap();
	for round in [DraftRound::Opening, DraftRound::Extend] {
		for (i, c) in clients.iter_mut().enumerate() {
			assert_eq!(c.bench_prompt().unwrap().1, round);
			assert!(c.choose_bench(vec![0; 7], [0; 32]).is_err());
			let picks = match round {
				DraftRound::Opening => &canonical.pick7[i],
				DraftRound::Extend => &canonical.extend[i],
			};
			let indices = picks
				.iter()
				.rev()
				.map(|t| canonical.decks[i].iter().position(|x| x.id == t.id).unwrap() as u8)
				.collect();
			c.choose_bench(indices, rand::random()).unwrap();
			assert!(c.bench_prompt().is_none());
		}
		for reveal in [false, true] {
			let sign = |m: &Match, i: usize, c: &Session| {
				let payload = c.bench_transaction().unwrap();
				assert_eq!(matches!(payload, TxPayload::GameBenchReveal { .. }), reveal);
				m.players[i]
					.sign(CHAIN, STREAM, m.state.next_seq, &m.state.head, payload)
					.unwrap()
			};
			let stale = sign(&m, 1, &clients[1]);
			let first = m.append(sign(&m, 0, &clients[0]));
			clients[0].commit(&first).unwrap();
			assert!(clients[0].bench_transaction().is_none());
			assert!(GameState::apply(Some(&m.state), &stale, &stale.id().unwrap()).is_err());
			clients[1].interrupt();
			clients[1].snapshot(&m.state.view()).unwrap();
			let retry = sign(&m, 1, &clients[1]);
			assert_eq!(retry.body.payload, stale.body.payload);
			let second = m.append(retry);
			for c in &mut clients {
				c.commit(&second).unwrap();
			}
		}
	}
	assert_eq!(m.state.phase, GamePhase::Playing);
	assert_eq!(m.state.next_seq, 11);
	assert_eq!(m.state.view().game.unwrap().record.rule_set().unwrap(), rules);
	if setup.starter_seeds.is_some() {
		let mut v = m.state.view();
		let mut spectator = Session::new(v.id.clone(), String::new());
		v.seats[0].as_mut().unwrap().account = "12".repeat(32);
		assert!(spectator.snapshot(&v).is_err());
		let mut record = m.state.view().game.unwrap().record;
		assert_eq!(record.setup.starter_seeds, setup.starter_seeds);
		record.v = apa_kan_view::GAME_SCHEMA;
		assert!(record.replay().is_err());
		record.v = apa_kan_view::STARTER_GAME_SCHEMA;
		record.setup.starter_seeds.as_mut().unwrap().swap(0, 1);
		assert!(record.replay().is_err());
	}
	m.assert_converged(&clients);
	m.assert_converged(&[m.client(0), m.client(1)]);
	for p in [apa_kan_core::Player::One, apa_kan_core::Player::Two] {
		let i = p.index();
		let expected: Vec<_> = canonical.pick7[i]
			.iter()
			.rev()
			.chain(canonical.extend[i].iter().rev())
			.copied()
			.collect();
		assert_eq!(clients[i].game().unwrap().bench(p), expected);
	}
}

#[test]
fn exact_hold_survives_or_breaks_after_preview_rollback_and_reconnect() {
	use apa_kan_core::{EndReason, GameStatus, Player};
	use apa_kan_view::HoldView;
	let mut m = Match::new();
	let add = |bench_index, node| ActionWire::Add { bench_index, node };
	let step = |from, to| ActionWire::Move { from, to };
	// Signed deal for game/bench. The last move completes One's Fan.
	for action in [
		add(3, 20),
		add(2, 6),
		add(0, 19),
		add(3, 5),
		add(1, 18),
		add(5, 8),
		step(18, 3),
		add(5, 5),
		ActionWire::Recover,
		step(5, 11),
		step(19, 21),
		add(5, 7),
		add(2, 19),
		step(6, 18),
		add(4, 17),
		step(7, 2),
		step(17, 1),
		add(3, 5),
		add(2, 17),
		add(4, 7),
		step(17, 0),
	] {
		m.append(m.proposed(action));
	}
	let pending = Some(HoldView { claimant: 1, masks: vec![vec![0, 1, 3, 21]] });
	assert_eq!(m.state.view().game.unwrap().hold, pending);
	for (reply, expected) in [
		(step(7, 23), GameStatus::InProgress),
		(add(0, 6), GameStatus::Won { winner: Player::One, reason: EndReason::PatternHold }),
	] {
		let mut branch = m.clone();
		let mut observer = branch.client(0);
		let mut responder = branch.client(1);
		let tx = branch.proposed(reply);
		assert!(observer.preview(&preview(&tx), 100));
		assert_eq!(observer.game().unwrap().status(), expected);
		assert!(observer.view().unwrap().result.is_none());
		assert!(observer.interrupt().corrected);
		assert_eq!(HoldView::from_game(observer.game().unwrap()), pending);

		let entry = branch.append(tx);
		observer.commit(&entry).unwrap();
		responder.snapshot(&branch.state.view()).unwrap();
		assert_eq!(observer.game().unwrap().status(), expected);
		assert!(responder.game().unwrap().pattern_hold().is_none());
		assert_eq!(responder.view().unwrap().result.is_some(), expected.is_over());
		branch.assert_converged(&[observer, responder]);
	}
}
