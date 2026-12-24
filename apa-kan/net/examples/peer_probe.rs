//! Local-only smoke driver used by tests/peer_browser.py. No server or accounts.
use apa_kan_net::{PeerEvent, PeerTransport, WebRtcPeer};
use apa_kan_tx::live::Signal;
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;

thread_local! {
	static PLAYER: RefCell<WebRtcPeer> = RefCell::new(WebRtcPeer::new(None));
}

#[derive(Deserialize)]
enum Command {
	Connect(u8),
	Signal(Signal),
	Send(u8),
	Poll,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn step(command: &str) -> String {
	PLAYER.with_borrow_mut(|p| {
		match serde_json::from_str(command) {
			Ok(Command::Connect(seat)) => p.connect(seat, 1),
			Ok(Command::Signal(s)) => p.signal(1, s),
			Ok(Command::Send(value)) => assert!(p.send(&[value; 128])),
			Ok(Command::Poll) => {}
			Err(_) => panic!("bad command"),
		}
		let mut events = Vec::new();
		while let Some((_, e)) = p.poll() {
			events.push(match e {
				PeerEvent::Connected => json!("open"),
				PeerEvent::Packet(bytes) => json!({"packet": bytes}),
				PeerEvent::Signal(s) => json!({"signal": s}),
				PeerEvent::Failed => json!("failed"),
			});
		}
		json!(events).to_string()
	})
}

fn main() {
	#[cfg(not(target_arch = "wasm32"))]
	for line in std::io::stdin().lines().map_while(Result::ok) {
		println!("{}", step(&line));
	}
}
