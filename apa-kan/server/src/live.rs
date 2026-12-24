//! Ordered game delivery. Local notifications are a fast path. The durable log
//! also repairs gaps, including writes on other hosts and commit-before-notify
//! crashes. Only this process's two consenting sockets can exchange signaling.
mod signaling;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use apa_kan_tx::live::{ClientFrame, CommittedTx, ServerFrame};
use apa_kan_tx::{game_id_of, game_stream};
use apa_kan_view::LedgerHead;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::Response;
use tokio::sync::{broadcast, mpsc};
use tokio::time::{timeout, Instant, MissedTickBehavior};

use crate::games::GameHost;
use crate::AppState;
use signaling::{Pair, Signaling};

const MAX_FRAME: usize = 16 * 1024;
const BACKLOG: u64 = 48;
const IO_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct LiveGames(Mutex<HashMap<String, Weak<Room>>>);

struct Room {
	commits: broadcast::Sender<Arc<CommittedTx>>,
	pair: Mutex<Pair>,
}

impl LiveGames {
	fn room(&self, stream: &str) -> Arc<Room> {
		let mut rooms = self.0.lock().unwrap_or_else(|e| e.into_inner());
		if let Some(room) = rooms.get(stream).and_then(Weak::upgrade) {
			return room;
		}
		rooms.retain(|_, room| room.strong_count() > 0);
		let room = Arc::new(Room { commits: broadcast::channel(32).0, pair: Mutex::default() });
		rooms.insert(stream.into(), Arc::downgrade(&room));
		room
	}

	pub(crate) fn publish(&self, commit: CommittedTx) {
		let room = self
			.0
			.lock()
			.ok()
			.and_then(|rooms| rooms.get(&commit.tx.body.stream).and_then(Weak::upgrade));
		if let Some(room) = room {
			let _ = room.commits.send(Arc::new(commit));
		}
	}
}

fn origin_allowed(headers: &HeaderMap, configured: &str) -> bool {
	// Native clients send no Origin. Browser WebSockets aren't covered by CORS.
	let Some(origin) = headers.get(header::ORIGIN) else { return true };
	let Ok(origin) = origin.to_str() else { return false };
	if headers.get_all(header::ORIGIN).iter().count() != 1 {
		return false;
	}
	let Ok(uri) = origin.parse::<Uri>() else { return false };
	let Some(authority) = uri.authority() else { return false };
	if !matches!(uri.scheme_str(), Some("https" | "http"))
		|| authority.as_str().contains('@')
		|| uri.query().is_some()
		|| uri.path() != "/"
	{
		return false;
	}
	if !configured.trim().is_empty() {
		return configured.split(',').any(|s| s.trim() == origin);
	}
	match uri.scheme_str() {
		Some("https") => headers.get(header::HOST).is_some_and(|host| host == authority.as_str()),
		Some("http") => matches!(uri.host(), Some("127.0.0.1" | "localhost" | "[::1]")),
		_ => false,
	}
}

pub(super) async fn upgrade(
	State(state): State<AppState>,
	Path(id): Path<String>,
	headers: HeaderMap,
	ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
	if !origin_allowed(&headers, &std::env::var("APAKAN_CORS_ORIGINS").unwrap_or_default()) {
		return Err(StatusCode::FORBIDDEN);
	}
	if game_id_of(&game_stream(&id)).is_none() {
		return Err(StatusCode::NOT_FOUND);
	}
	Ok(ws.max_frame_size(MAX_FRAME).max_message_size(MAX_FRAME).on_upgrade(
		move |socket| async move {
			let _ = serve(socket, state, id).await;
		},
	))
}

// Errors intentionally close the connection without logging client payloads.
// A stalled reader must never retain a subscription indefinitely.
async fn send(socket: &mut WebSocket, frame: ServerFrame) -> Option<()> {
	let text = serde_json::to_string(&frame).ok()?;
	timeout(IO_TIMEOUT, socket.send(Message::Text(text.into()))).await.ok()?.ok()
}

async fn deliver(socket: &mut WebSocket, head: &mut LedgerHead, commit: CommittedTx) -> Option<()> {
	let body = &commit.tx.body;
	if head.stream != body.stream
		|| head.chain != body.chain
		|| head.seq != commit.seq
		|| body.seq != head.seq
		|| head.head != body.prev
	{
		send(socket, ServerFrame::Resync).await?;
		return None;
	}
	head.seq += 1;
	head.head.clone_from(&commit.hash);
	send(socket, ServerFrame::Commit(Box::new(commit))).await
}

async fn catch_up(
	socket: &mut WebSocket,
	host: &GameHost,
	id: &str,
	head: &mut LedgerHead,
) -> Option<()> {
	let tip = host.ledger().head(&head.stream).await.ok()?;
	if tip.next_seq < head.seq
		|| tip.next_seq - head.seq > BACKLOG
		|| (tip.next_seq == head.seq && tip.head != head.head)
	{
		send(socket, ServerFrame::Resync).await?;
		return None;
	}
	if tip.next_seq > head.seq {
		for commit in host.log(id, head.seq).await.ok()? {
			deliver(socket, head, commit).await?;
		}
		if head.seq < tip.next_seq {
			send(socket, ServerFrame::Resync).await?;
			return None;
		}
	}
	Some(())
}

async fn serve(mut socket: WebSocket, state: AppState, id: String) -> Option<()> {
	let Message::Text(first) = timeout(IO_TIMEOUT, socket.recv()).await.ok()??.ok()? else {
		return None;
	};
	let ClientFrame::Subscribe(mut head) = serde_json::from_str(&first).ok()? else {
		return None;
	};
	if head.chain != state.games.chain() || head.stream != game_stream(&id) {
		send(&mut socket, ServerFrame::Resync).await?;
		return None;
	}
	let room = state.games.live.room(&head.stream);
	// Subscribe before the first ledger read. Any overlap is skipped by seq.
	let mut commits = room.commits.subscribe();
	catch_up(&mut socket, &state.games, &id, &mut head).await?;
	send(&mut socket, ServerFrame::Ready(head.clone())).await?;

	let (out, mut signals) = mpsc::channel(64);
	let mut peer = Signaling::new(&room, &state, &id, out);
	let mut reconcile = tokio::time::interval(Duration::from_secs(1));
	reconcile.set_missed_tick_behavior(MissedTickBehavior::Skip);
	let mut last = Instant::now();
	let mut received = 0;
	loop {
		tokio::select! {
			event = commits.recv() => match event {
				Ok(c) if c.seq < head.seq => {}
				Ok(c) if c.seq == head.seq => deliver(&mut socket, &mut head, (*c).clone()).await?,
				Ok(_) => catch_up(&mut socket, &state.games, &id, &mut head).await?,
				Err(_) => {
					send(&mut socket, ServerFrame::Resync).await?;
					return None;
				}
			},
			_ = reconcile.tick() => {
				if last.elapsed() > Duration::from_secs(90) { return None; }
				received = 0;
				catch_up(&mut socket, &state.games, &id, &mut head).await?;
				peer.check_access().await?;
			}
			frame = signals.recv() => {
				let frame = frame?;
				if peer.can_deliver(&frame).await? {
					send(&mut socket, frame).await?;
				}
			}
			incoming = socket.recv() => {
				last = Instant::now();
				received += 1;
				if received > 96 { return None; }
				let text = match incoming?.ok()? {
					Message::Text(text) => text,
					Message::Ping(_) | Message::Pong(_) => continue,
					_ => return None,
				};
				match serde_json::from_str(&text).ok()? {
					ClientFrame::Ping => send(&mut socket, ServerFrame::Pong).await?,
					ClientFrame::Subscribe(_) => return None,
					frame => peer.receive(frame).await?,
				}
			}
		}
	}
}

#[cfg(test)]
mod tests {
	#![allow(clippy::unwrap_used)]

	use super::*;
	use apa_kan_account::Seed;
	use apa_kan_tx::{TxPayload, TxSigner, GENESIS_PREV};
	use axum::http::HeaderValue;

	#[test]
	fn browser_origin_is_explicit_or_local_or_same_host() {
		let mut headers = HeaderMap::new();
		headers.insert(header::HOST, HeaderValue::from_static("api.example"));
		assert!(origin_allowed(&headers, "")); // native
		headers.insert(header::ORIGIN, HeaderValue::from_static("https://api.example"));
		assert!(origin_allowed(&headers, ""));
		headers.insert(header::ORIGIN, HeaderValue::from_static("https://game.example"));
		assert!(!origin_allowed(&headers, ""));
		assert!(!origin_allowed(&headers, "https://notgame.example"));
		assert!(origin_allowed(&headers, "https://a.example, https://game.example"));
		headers.insert(header::ORIGIN, HeaderValue::from_static("http://localhost:5173"));
		headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:3000"));
		assert!(origin_allowed(&headers, ""));
		headers.insert(header::ORIGIN, HeaderValue::from_static("null"));
		assert!(!origin_allowed(&headers, ""));
	}

	#[tokio::test]
	async fn stalled_subscriber_lags_independently_and_rooms_are_reclaimed() {
		let live = LiveGames::default();
		let room = live.room("game/a");
		let mut slow = room.commits.subscribe();
		let mut fast = room.commits.subscribe();
		let tx = TxSigner::from_seed(&Seed::from_bytes([10; 32]))
			.sign("c", "game/a", 1, GENESIS_PREV, TxPayload::GameResign)
			.unwrap();
		for seq in 0..40 {
			live.publish(CommittedTx {
				seq,
				hash: String::new(),
				committed_at_unix: 0,
				tx: tx.clone(),
			});
			assert_eq!(fast.recv().await.unwrap().seq, seq);
		}
		assert!(matches!(slow.recv().await, Err(broadcast::error::RecvError::Lagged(8))));
		drop(room);
		assert!(live.room("game/a").commits.receiver_count() == 0);
	}
}
