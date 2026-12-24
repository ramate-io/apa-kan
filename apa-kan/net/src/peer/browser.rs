use super::{PeerEvent, Sender, Signal, LABEL, LIMIT};
use js_sys::{Array, ArrayBuffer, Uint8Array, JSON};
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
	Event, MessageEvent, RtcConfiguration, RtcDataChannel, RtcDataChannelInit, RtcDataChannelType,
	RtcIceConnectionState, RtcIceServer, RtcPeerConnection, RtcPeerConnectionIceEvent, RtcSdpType,
	RtcSessionDescriptionInit,
};

pub(super) use wasm_bindgen_futures::spawn_local as spawn;

type Handler = Closure<dyn FnMut(Event)>;

pub(super) struct Channel {
	pc: RtcPeerConnection,
	dc: RtcDataChannel,
	_handlers: [Handler; 5],
}

impl Channel {
	pub async fn open(stun: Option<String>, events: Sender<PeerEvent>) -> Result<Self, ()> {
		let config = RtcConfiguration::new();
		if let Some(url) = stun {
			let server = RtcIceServer::new();
			server.set_urls_str(&url);
			config.set_ice_servers(&Array::of1(&server));
		}
		let pc = RtcPeerConnection::new_with_configuration(&config).map_err(|_| ())?;
		let tx = events.clone();
		let ice = Handler::new(move |event: Event| {
			let event: RtcPeerConnectionIceEvent = event.unchecked_into();
			let signal = match event.candidate() {
				Some(c) if !c.candidate().is_empty() => {
					let Ok(json) = JSON::stringify(&c.to_json()) else { return };
					Signal::Candidate(json.into())
				}
				_ => Signal::End,
			};
			let _ = tx.try_send(PeerEvent::Signal(signal));
		});
		pc.set_onicecandidate(Some(ice.as_ref().unchecked_ref()));
		let tx = events.clone();
		let peer = pc.clone();
		let state = Handler::new(move |_| {
			if matches!(
				peer.ice_connection_state(),
				RtcIceConnectionState::Failed | RtcIceConnectionState::Closed
			) {
				let _ = tx.try_send(PeerEvent::Failed);
			}
		});
		pc.set_oniceconnectionstatechange(Some(state.as_ref().unchecked_ref()));

		let init = RtcDataChannelInit::new();
		init.set_negotiated(true);
		init.set_id(0);
		init.set_ordered(false);
		init.set_max_retransmits(0);
		let dc = pc.create_data_channel_with_data_channel_dict(LABEL, &init);
		dc.set_binary_type(RtcDataChannelType::Arraybuffer);
		let tx = events.clone();
		let open = Handler::new(move |_| {
			let _ = tx.try_send(PeerEvent::Connected);
		});
		dc.set_onopen(Some(open.as_ref().unchecked_ref()));
		let tx = events.clone();
		let close = Handler::new(move |_| {
			let _ = tx.try_send(PeerEvent::Failed);
		});
		dc.set_onclose(Some(close.as_ref().unchecked_ref()));
		dc.set_onerror(Some(close.as_ref().unchecked_ref()));
		let message = Handler::new(move |event: Event| {
			let event: MessageEvent = event.unchecked_into();
			if let Ok(buffer) = event.data().dyn_into::<ArrayBuffer>() {
				if (1..=LIMIT).contains(&(buffer.byte_length() as usize)) {
					let _ = events.try_send(PeerEvent::Packet(Uint8Array::new(&buffer).to_vec()));
				}
			}
		});
		dc.set_onmessage(Some(message.as_ref().unchecked_ref()));
		Ok(Self { pc, dc, _handlers: [ice, state, open, close, message] })
	}

	pub async fn describe(&self, offer: bool) -> Result<String, ()> {
		let description = if offer { self.pc.create_offer() } else { self.pc.create_answer() };
		let desc: RtcSessionDescriptionInit =
			JsFuture::from(description).await.map_err(|_| ())?.unchecked_into();
		JsFuture::from(self.pc.set_local_description(&desc)).await.map_err(|_| ())?;
		desc.get_sdp().ok_or(())
	}

	pub async fn remote(&self, offer: bool, sdp: String) -> Result<(), ()> {
		let desc = RtcSessionDescriptionInit::new(if offer {
			RtcSdpType::Offer
		} else {
			RtcSdpType::Answer
		});
		desc.set_sdp(&sdp);
		JsFuture::from(self.pc.set_remote_description(&desc)).await.map_err(|_| ())?;
		Ok(())
	}

	pub async fn ice(&self, candidate: Option<String>) {
		let init = match candidate {
			Some(s) => match JSON::parse(&s) {
				Ok(init) if init.is_object() => Some(init.unchecked_into()),
				_ => return,
			},
			None => None,
		};
		let _ = JsFuture::from(
			self.pc.add_ice_candidate_with_opt_rtc_ice_candidate_init(init.as_ref()),
		)
		.await;
	}

	pub async fn send(&self, packet: Vec<u8>) -> Result<(), ()> {
		if self.dc.buffered_amount() == 0 {
			self.dc.send_with_u8_array(&packet).map_err(|_| ())?;
		}
		Ok(())
	}

	pub async fn close(self) {
		self.pc.set_onicecandidate(None);
		self.pc.set_oniceconnectionstatechange(None);
		self.dc.set_onopen(None);
		self.dc.set_onmessage(None);
		self.dc.set_onclose(None);
		self.dc.set_onerror(None);
		self.dc.close();
		self.pc.close();
	}
}
