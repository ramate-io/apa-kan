#![cfg(all(feature = "webrtc", not(target_arch = "wasm32")))]
//! Real LAN-only ICE. Opt in with `cargo test -p apa-kan-net --features webrtc --test peer -- --ignored`.
use apa_kan_net::{PeerEvent, PeerTransport, WebRtcPeer};
use apa_kan_tx::live::Signal;
use std::time::{Duration, Instant};

#[test]
#[ignore = "requires local UDP"]
fn native_data_channel_recovers_with_new_generation() {
	let mut players = [WebRtcPeer::new(None), WebRtcPeer::new(None)];
	assert!(!players[0].send(&[1]));
	for generation in [11, 12] {
		let start = Instant::now();
		for (i, p) in players.iter_mut().enumerate() {
			p.connect(i as u8 + 1, generation);
			p.signal(generation - 1, Signal::Close);
			assert!(!p.send(&[0; 129]));
		}
		let mut connected = [false; 2];
		let mut got = [false; 2];
		let mut sent = false;
		while !got.iter().all(|&v| v) {
			assert!(start.elapsed() < Duration::from_secs(15), "open={connected:?} got={got:?}");
			for i in 0..2 {
				while let Some((g, event)) = players[i].poll() {
					assert_eq!(g, generation);
					match event {
						PeerEvent::Signal(s) => players[1 - i].signal(g, s),
						PeerEvent::Connected => connected[i] = true,
						PeerEvent::Packet(p) => {
							assert_eq!(p, [generation as u8, 1 - i as u8]);
							got[i] = true;
						}
						PeerEvent::Failed => panic!("unexpected ICE failure"),
					}
				}
			}
			if connected == [true, true] && !sent {
				for (i, p) in players.iter_mut().enumerate() {
					assert!(!p.send(&[0; 129]));
					assert!(p.send(&[generation as u8, i as u8]));
				}
				sent = true;
			}
			std::thread::sleep(Duration::from_millis(1));
		}
		eprintln!("native pair bidirectional packets in {:?}", start.elapsed());
	}
	for p in &mut players {
		p.close();
		assert!(!p.send(&[1]));
		assert!(p.poll().is_none());
	}
}
