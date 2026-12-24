use super::{PeerEvent, Sender, Signal, LABEL, LIMIT};
use std::{future::Future, sync::Arc};
use webrtc::{
	api::APIBuilder,
	data_channel::{data_channel_init::RTCDataChannelInit, RTCDataChannel},
	ice_transport::{ice_candidate::RTCIceCandidateInit, ice_server::RTCIceServer},
	peer_connection::{
		configuration::RTCConfiguration, peer_connection_state::RTCPeerConnectionState as State,
		sdp::session_description::RTCSessionDescription, RTCPeerConnection,
	},
};

pub(super) fn spawn(worker: impl Future<Output = ()> + Send + 'static) {
	// Bevy doesn't require a Tokio runtime. Keep ICE, SCTP and callbacks
	// together on one disposable worker with no blocking join on shutdown.
	let _ = std::thread::Builder::new().name("apa-kan-ice".into()).spawn(move || {
		if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
			rt.block_on(worker);
		}
	});
}

pub(super) struct Channel {
	pc: RTCPeerConnection,
	dc: Arc<RTCDataChannel>,
}

impl Channel {
	pub async fn open(stun: Option<String>, events: Sender<PeerEvent>) -> Result<Self, ()> {
		let ice_servers = stun
			.into_iter()
			.map(|url| RTCIceServer { urls: vec![url], ..Default::default() })
			.collect();
		let pc = APIBuilder::new()
			.build()
			.new_peer_connection(RTCConfiguration { ice_servers, ..Default::default() })
			.await
			.map_err(|_| ())?;
		let tx = events.clone();
		pc.on_ice_candidate(Box::new(move |candidate| {
			let signal = match candidate {
				Some(c) => c.to_json().ok().and_then(|mut init| {
					// A blank MID isn't a browser MID. Use the only media line.
					init.sdp_mid = None;
					serde_json::to_string(&init).ok().map(Signal::Candidate)
				}),
				None => Some(Signal::End),
			};
			if let Some(s) = signal {
				let _ = tx.try_send(PeerEvent::Signal(s));
			}
			Box::pin(async {})
		}));
		let tx = events.clone();
		pc.on_peer_connection_state_change(Box::new(move |state| {
			if matches!(state, State::Failed | State::Closed) {
				let _ = tx.try_send(PeerEvent::Failed);
			}
			Box::pin(async {})
		}));

		let dc = pc
			.create_data_channel(
				LABEL,
				Some(RTCDataChannelInit {
					negotiated: Some(0),
					ordered: Some(false),
					max_retransmits: Some(0),
					..Default::default()
				}),
			)
			.await
			.map_err(|_| ())?;
		let tx = events.clone();
		dc.on_open(Box::new(move || {
			let _ = tx.try_send(PeerEvent::Connected);
			Box::pin(async {})
		}));
		let tx = events.clone();
		dc.on_close(Box::new(move || {
			let _ = tx.try_send(PeerEvent::Failed);
			Box::pin(async {})
		}));
		dc.on_message(Box::new(move |msg| {
			if !msg.is_string && (1..=LIMIT).contains(&msg.data.len()) {
				let _ = events.try_send(PeerEvent::Packet(msg.data.to_vec()));
			}
			Box::pin(async {})
		}));
		Ok(Self { pc, dc })
	}

	pub async fn describe(&self, offer: bool) -> Result<String, ()> {
		let desc = if offer {
			self.pc.create_offer(None).await
		} else {
			self.pc.create_answer(None).await
		}
		.map_err(|_| ())?;
		let sdp = desc.sdp.clone();
		self.pc.set_local_description(desc).await.map_err(|_| ())?;
		Ok(sdp)
	}

	pub async fn remote(&self, offer: bool, sdp: String) -> Result<(), ()> {
		let desc = if offer {
			RTCSessionDescription::offer(sdp)
		} else {
			RTCSessionDescription::answer(sdp)
		}
		.map_err(|_| ())?;
		self.pc.set_remote_description(desc).await.map_err(|_| ())
	}

	pub async fn ice(&self, candidate: Option<String>) {
		let init = match candidate {
			Some(s) => match serde_json::from_str(&s) {
				Ok(init) => init,
				Err(_) => return,
			},
			None => RTCIceCandidateInit::default(),
		};
		// An unsupported candidate (e.g. mDNS) need not spoil the whole path.
		let _ = self.pc.add_ice_candidate(init).await;
	}

	pub async fn send(&self, packet: Vec<u8>) -> Result<(), ()> {
		if self.dc.buffered_amount().await == 0 {
			self.dc.send(&packet.into()).await.map_err(|_| ())?;
		}
		Ok(())
	}

	pub async fn close(self) {
		let _ = self.pc.close().await;
	}
}
