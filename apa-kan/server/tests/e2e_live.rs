#![allow(clippy::unwrap_used)]
//! Real loopback HTTP + WebSockets. No STUN, browser, or network service required.
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use apa_kan_account::crypto::{generate_keypair, sign_bytes};
use apa_kan_account::{AuthChallengeResponse, Seed};
use apa_kan_ledger::{memory::MemoryLedger, LedgerStore};
use apa_kan_server::mailer::NoopMailer;
use apa_kan_server::testutil::spawn_test_server_with_ledger;
use apa_kan_store::FakeClock;
use apa_kan_tx::live::{ClientFrame as C, ServerFrame as S, Signal};
use apa_kan_tx::{
	account_stream, preview::preview_public, seed_commitment, SignedTx, TxPayload as P, TxResponse,
	TxSigner, GENESIS_PREV,
};
use apa_kan_view::LedgerHead;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
const WAIT: Duration = Duration::from_secs(5);

fn seed(n: u8) -> Seed {
	Seed::from_bytes([n; 32])
}

fn signer(n: u8) -> TxSigner {
	TxSigner::from_seed(&seed(n))
}

async fn start(
	ledger: Arc<dyn LedgerStore>,
	clock: Arc<FakeClock>,
) -> (SocketAddr, tokio::task::JoinHandle<()>) {
	spawn_test_server_with_ledger(clock, Arc::new(NoopMailer), ledger, "live", signer(8))
		.await
		.unwrap()
}

fn genesis() -> LedgerHead {
	LedgerHead {
		stream: "game/example".into(),
		chain: "live".into(),
		seq: 0,
		head: GENESIS_PREV.into(),
	}
}

fn sign(n: u8, h: &LedgerHead, payload: P) -> SignedTx {
	signer(n).sign(&h.chain, &h.stream, h.seq, &h.head, payload).unwrap()
}

async fn post(addr: SocketAddr, tx: &SignedTx) -> reqwest::Response {
	reqwest::Client::new()
		.post(format!("http://{addr}/v1/tx"))
		.json(tx)
		.send()
		.await
		.unwrap()
}

async fn commit(addr: SocketAddr, tx: &SignedTx) -> LedgerHead {
	let res = post(addr, tx).await;
	assert_eq!(res.status(), 200);
	res.json::<TxResponse>().await.unwrap().view.ledger
}

async fn create(addr: SocketAddr) -> LedgerHead {
	commit(
		addr,
		&sign(
			1,
			&genesis(),
			P::GameCreateV3 {
				manual_bench: false,
				seat: 1,
				label: "a".into(),
				seed_commit: seed_commitment("game/example", &[9; 32]),
				preview_pk: Some(preview_public(&[1; 32])),
			},
		),
	)
	.await
}

fn join(h: &LedgerHead) -> SignedTx {
	sign(2, h, P::GameJoin { label: "b".into(), preview_pk: Some(preview_public(&[2; 32])) })
}

async fn send(s: &mut Socket, frame: C) {
	s.send(Message::Text(serde_json::to_string(&frame).unwrap().into()))
		.await
		.unwrap();
}

async fn next(s: &mut Socket) -> S {
	let frame = timeout(WAIT, s.next()).await.unwrap().unwrap().unwrap();
	serde_json::from_str(frame.to_text().unwrap()).unwrap()
}

async fn disconnected(s: &mut Socket) {
	assert!(matches!(
		timeout(WAIT, s.next()).await.unwrap(),
		None | Some(Err(_)) | Some(Ok(Message::Close(_)))
	));
}

async fn subscribe(addr: SocketAddr, h: &LedgerHead) -> Socket {
	let (mut s, _) = connect_async(format!("ws://{addr}/v1/games/example/live")).await.unwrap();
	send(&mut s, C::Subscribe(h.clone())).await;
	s
}

async fn live(addr: SocketAddr, h: &LedgerHead) -> Socket {
	let mut s = subscribe(addr, h).await;
	assert!(matches!(next(&mut s).await, S::Ready(cursor) if cursor==*h));
	s
}

async fn expect_commit(s: &mut Socket, h: &LedgerHead) {
	let S::Commit(c) = next(s).await else { panic!("expected commit") };
	assert_eq!(c.seq + 1, h.seq);
	assert_eq!(c.tx.body.stream, h.stream);
	assert_eq!(c.hash, h.head);
	assert_eq!(c.tx.id_hex().unwrap(), c.hash);
}

#[tokio::test]
async fn replay_live_race_cross_host_restart_and_rejections() {
	let ledger = Arc::new(MemoryLedger::default());
	let clock = Arc::new(FakeClock::default());
	let (a, first) = start(ledger.clone(), clock.clone()).await;
	let (b, second) = start(ledger.clone(), clock.clone()).await;
	let initial = create(a).await;
	let join_tx = join(&initial);
	// Either push or catch-up can win this race, but never both.
	let start_cursor = genesis();
	let (mut s, joined) = tokio::join!(subscribe(a, &start_cursor), commit(a, &join_tx));
	expect_commit(&mut s, &initial).await;
	match next(&mut s).await {
		S::Ready(h) => {
			assert_eq!(h, initial);
			expect_commit(&mut s, &joined).await;
		}
		S::Commit(c) => {
			assert_eq!(c.hash, joined.head);
			assert!(matches!(next(&mut s).await,S::Ready(h) if h==joined));
		}
		_ => panic!("bad replay sequence"),
	}
	assert_eq!(post(a, &join_tx).await.status(), 409);
	assert_eq!(
		post(a, &sign(2, &joined, P::GameReveal { salt: hex::encode([9; 32]) }))
			.await
			.status(),
		403
	);
	// No process-local broadcast from the other writer. No phantom commits
	// from the rejected duplicate or the wrong signer's attempted reveal.
	let revealed = commit(b, &sign(1, &joined, P::GameReveal { salt: hex::encode([9; 32]) })).await;
	expect_commit(&mut s, &revealed).await;
	assert_eq!(ledger.head("game/example").await.unwrap().head, revealed.head);
	let resigned = commit(a, &sign(1, &revealed, P::GameResign)).await;
	expect_commit(&mut s, &resigned).await;
	send(&mut s, C::Ping).await;
	assert!(matches!(next(&mut s).await, S::Pong));
	drop(s);
	first.abort();
	second.abort();

	let (addr, restarted) = start(ledger, clock).await;
	let mut s = subscribe(addr, &joined).await;
	expect_commit(&mut s, &revealed).await;
	expect_commit(&mut s, &resigned).await;
	assert!(matches!(next(&mut s).await,S::Ready(h) if h==resigned));
	for fork in [
		LedgerHead { stream: "game/wrong".into(), ..joined.clone() },
		LedgerHead { chain: "wrong".into(), ..joined.clone() },
		LedgerHead { head: initial.head, ..joined },
		LedgerHead { seq: u64::MAX, ..resigned },
	] {
		assert!(matches!(next(&mut subscribe(addr, &fork).await).await, S::Resync));
	}
	restarted.abort();
}

async fn request_auth(s: &mut Socket, n: u8) -> AuthChallengeResponse {
	let key = signer(n);
	send(s, C::Direct { account: key.account(), vk: key.verifying_key().clone() }).await;
	let S::Challenge(payload) = next(s).await else { panic!("challenge missing") };
	assert!(payload.challenge_id.starts_with("live/live/game/example/"));
	let signature = sign_bytes(&generate_keypair(&seed(n)).0, &payload.message_id().unwrap());
	AuthChallengeResponse { payload, signature }
}

async fn auth(s: &mut Socket, n: u8) {
	let response = request_auth(s, n).await;
	send(s, C::Authenticate(response)).await;
}

async fn paired(a: &mut Socket, b: &mut Socket) -> u64 {
	let S::Paired { generation } = next(a).await else { panic!("expected paired") };
	assert!(matches!(next(b).await,S::Paired{generation:g} if g==generation));
	generation
}

async fn signal(s: &mut Socket, generation: u64, signal: Signal) {
	send(s, C::Signal { generation, signal }).await;
}

#[tokio::test]
async fn only_opposite_opted_in_seats_negotiate_and_restart() {
	let clock = Arc::new(FakeClock::default());
	let (addr, host) = start(Arc::new(MemoryLedger::default()), clock.clone()).await;
	let key = signer(1);
	let register = key
		.sign(
			"live",
			&account_stream(&key.account()),
			0,
			GENESIS_PREV,
			P::AccountRegister { label: "a".into() },
		)
		.unwrap();
	assert_eq!(post(addr, &register).await.status(), 200);
	let h = commit(addr, &join(&create(addr).await)).await;
	let mut a = live(addr, &h).await;
	let mut b = live(addr, &h).await;
	let mut spectator = live(addr, &h).await;
	auth(&mut a, 1).await;
	send(&mut a, C::Ping).await;
	assert!(matches!(next(&mut a).await, S::Pong)); // opt-in from only one seat
	auth(&mut b, 2).await;
	let g = paired(&mut a, &mut b).await;
	signal(&mut spectator, g, Signal::Candidate("injected".into())).await;
	signal(&mut b, g, Signal::Offer("glare".into())).await;
	for (from, to, frame) in [
		(0, 1, Signal::Offer("offer".into())),
		(1, 0, Signal::Answer("answer".into())),
		(0, 1, Signal::Candidate("{}".into())),
		(1, 0, Signal::End),
	] {
		let sockets = [&mut a, &mut b];
		signal(sockets[from], g, frame.clone()).await;
		assert!(
			matches!(next(sockets[to]).await,S::Signal{generation,signal} if generation==g && signal==frame)
		);
	}
	send(&mut spectator, C::Ping).await;
	assert!(matches!(next(&mut spectator).await, S::Pong));
	signal(&mut a, g, Signal::Restart).await;
	let g2 = paired(&mut a, &mut b).await;
	assert_ne!(g, g2);
	signal(&mut a, g, Signal::Candidate("old".into())).await;
	signal(&mut a, g2, Signal::Close).await;
	assert!(matches!(next(&mut b).await, S::Unpaired));
	send(&mut a, C::Ping).await;
	assert!(matches!(next(&mut a).await, S::Pong));
	clock.advance_secs(86401);
	disconnected(&mut b).await;
	host.abort();
}

#[tokio::test]
async fn rejects_expired_foreign_reused_and_oversized_proofs() {
	let clock = Arc::new(FakeClock::default());
	let (addr, host) = start(Arc::new(MemoryLedger::default()), clock.clone()).await;
	let h = commit(addr, &join(&create(addr).await)).await;
	let mut outsider = live(addr, &h).await;
	auth(&mut outsider, 3).await;
	disconnected(&mut outsider).await;
	let mut a = live(addr, &h).await;
	let mut b = live(addr, &h).await;
	let proof = request_auth(&mut a, 1).await;
	let _other = request_auth(&mut b, 1).await;
	send(&mut b, C::Authenticate(proof.clone())).await;
	disconnected(&mut b).await;
	clock.advance_secs(301);
	send(&mut a, C::Authenticate(proof)).await;
	disconnected(&mut a).await;
	let mut huge = live(addr, &h).await;
	signal(&mut huge, 42, Signal::Offer("x".repeat(16 * 1024))).await;
	disconnected(&mut huge).await;
	host.abort();
}

#[tokio::test]
async fn revocation_disconnects_an_authenticated_signaling_session() {
	let (addr, host) =
		start(Arc::new(MemoryLedger::default()), Arc::new(FakeClock::default())).await;
	let original = signer(1);
	let account = original.account();
	let second = TxSigner::for_account(&seed(3), account);
	let mut head = LedgerHead { stream: account_stream(&account), ..genesis() };
	for payload in [
		P::AccountRegister { label: "a".into() },
		P::AccountLinkKey {
			vk: second.verifying_key().clone(),
			label: "second".into(),
			proof: second.link_proof("live", &account),
		},
	] {
		let response = post(addr, &sign(1, &head, payload)).await;
		assert_eq!(response.status(), 200);
		head = response
			.json::<TxResponse<apa_kan_view::AccountView>>()
			.await
			.unwrap()
			.view
			.ledger;
	}
	let game = commit(addr, &join(&create(addr).await)).await;
	let mut a = live(addr, &game).await;
	let mut b = live(addr, &game).await;
	auth(&mut a, 1).await;
	auth(&mut b, 2).await;
	paired(&mut a, &mut b).await;
	let revoke = P::AccountRevokeKey { vk: original.verifying_key().clone() };
	assert_eq!(post(addr, &sign(1, &head, revoke)).await.status(), 200);
	disconnected(&mut a).await;
	assert!(matches!(next(&mut b).await, S::Unpaired));
	host.abort();
}
