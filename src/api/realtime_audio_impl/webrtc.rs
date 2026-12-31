//! # WebRTC Connection
//!
//! Peer connection setup and the SDP exchange with `/v1/realtime/calls`.

use super::client::RealtimeAudioApi;
use super::config::{RealtimeAudioConfig, RealtimeWebRtcCodec};
use super::session::{AudioTrack, RealtimeAudioPacket, RealtimeSession, Shared};
use crate::Timestamp;
use crate::error::{OpenAIError, Result};
use crate::models::realtime::{RealtimeServerEvent, RealtimeSessionConfig};
use crate::models::realtime_audio::WebRtcConnectionState;
use rtc::peer_connection::configuration::media_engine::{
    MIME_TYPE_OPUS, MIME_TYPE_PCMA, MIME_TYPE_PCMU,
};
use rtc::rtp_transceiver::rtp_sender::{
    RTCRtpCodec, RTCRtpCodecParameters, RTCRtpCodingParameters, RTCRtpEncodingParameters,
    RtpCodecKind,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use webrtc::data_channel::{DataChannel, DataChannelEvent};
use webrtc::media_stream::MediaStreamTrack;
use webrtc::media_stream::track_local::static_sample::TrackLocalStaticSample;
use webrtc::media_stream::track_remote::{TrackRemote, TrackRemoteEvent};
use webrtc::peer_connection::{
    MediaEngine, PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler,
    RTCConfigurationBuilder, RTCIceGatheringState, RTCPeerConnectionState, RTCSessionDescription,
    Registry, register_default_interceptors,
};

/// Label of the data channel that carries the events
const EVENT_CHANNEL: &str = "oai-events";

/// How long to look for further ICE candidates, for example when a STUN server is silent
const GATHERING_TIMEOUT: Duration = Duration::from_secs(5);

impl RealtimeAudioConfig {
    /// Prepare a peer connection with an audio track and the event channel.
    ///
    /// Run this in a task of its own. The peer connection has a task that only `close` ends,
    /// so it would stay for good if a caller gave up half way.
    pub(super) async fn build_session(
        self,
        config: Option<RealtimeSessionConfig>,
    ) -> Result<RealtimeSession> {
        let codec = codec_parameters(self.codec);
        let shared = Arc::new(Shared::new(self.codec));
        let peer_connection = Box::pin(self.build_peer_connection(&codec, shared.clone())).await?;
        let session = fill_session(peer_connection.clone(), config, &codec, shared).await;
        if session.is_err() {
            let _ = peer_connection.close().await;
        }
        session
    }

    /// Create the peer connection
    async fn build_peer_connection(
        &self,
        codec: &RTCRtpCodecParameters,
        shared: Arc<Shared>,
    ) -> Result<Arc<dyn PeerConnection>> {
        let mut media_engine = MediaEngine::default();
        media_engine
            .register_codec(codec.clone(), RtpCodecKind::Audio)
            .map_err(crate::invalid_request_err!("Failed to register codec: {}"))?;
        let registry = register_default_interceptors(Registry::new(), &mut media_engine).map_err(
            crate::invalid_request_err!("Failed to register interceptors: {}"),
        )?;
        let configuration = RTCConfigurationBuilder::default()
            .with_ice_servers(self.ice_servers.clone())
            .build();
        let peer_connection = Box::pin(
            PeerConnectionBuilder::new()
                .with_configuration(configuration)
                .with_media_engine(media_engine)
                .with_interceptor_registry(registry)
                .with_handler(Arc::new(Handler { shared }))
                .with_udp_addrs(self.local_addrs.clone())
                .build(),
        )
        .await
        .map_err(crate::invalid_request_err!(
            "Failed to create peer connection: {}"
        ))?;
        Ok(Arc::new(peer_connection))
    }
}

impl RealtimeAudioApi {
    /// Connect a session that [`create_session`](Self::create_session) prepared.
    ///
    /// Sends the SDP offer to `/v1/realtime/calls`, applies the answer, and returns once the
    /// event channel is open. A session can be connected once. An attempt that fails or is
    /// cancelled closes it, so prepare a new one then.
    ///
    /// # Errors
    ///
    /// Returns the API's error when it refuses the call, and an error when the peers can't
    /// reach each other within
    /// [`connection_timeout`](super::config::RealtimeAudioConfig::connection_timeout).
    pub async fn connect_webrtc(&self, session: &Arc<RealtimeSession>) -> Result<()> {
        if session.used.swap(true, Ordering::Relaxed) {
            return Err(OpenAIError::invalid_request(
                "The Realtime session was connected before; create a new one",
            ));
        }
        let unfinished = CloseOnDrop(Some(session.clone()));
        let limit = self.config.connection_timeout;
        let connected = tokio::time::timeout(limit, self.exchange_sdp(session))
            .await
            .map_err(|_| OpenAIError::Timeout(format!("no WebRTC connection within {limit:?}")))
            .flatten();
        if connected.is_err() {
            self.forget(&session.id).await;
            let _ = session.close().await;
        }
        unfinished.disarm();
        connected
    }

    /// Offer, answer, and wait for the event channel
    async fn exchange_sdp(&self, session: &RealtimeSession) -> Result<()> {
        let peer_connection = &session.peer_connection;
        let offer = peer_connection
            .create_offer(None)
            .await
            .map_err(crate::streaming_err!("Failed to create offer: {}"))?;
        peer_connection
            .set_local_description(offer)
            .await
            .map_err(crate::streaming_err!("Failed to set local description: {}"))?;

        // The API takes one complete offer, so the candidates have to be in it. If gathering
        // doesn't finish, the ones found so far may do.
        let mut gathered = session.shared.gathered.subscribe();
        let _ = tokio::time::timeout(GATHERING_TIMEOUT, gathered.wait_for(|done| *done)).await;
        let offer = peer_connection
            .local_description()
            .await
            .ok_or_else(|| OpenAIError::streaming("WebRTC has no local description"))?;

        let call = self
            .realtime
            .create_call(&offer.sdp, session.config.as_ref())
            .await?;
        let answer = RTCSessionDescription::answer(call.sdp)
            .map_err(crate::parse_err!("Invalid SDP answer: {}"))?;
        if let Some(call_id) = call.call_id {
            let _ = session.call_id.set(call_id);
        }
        peer_connection
            .set_remote_description(answer)
            .await
            .map_err(crate::streaming_err!(
                "Failed to set remote description: {}"
            ))?;

        let mut open = session.shared.channel_open.subscribe();
        tokio::select! {
            _ = open.wait_for(|open| *open) => Ok(()),
            state = wait_for_end(session.shared.state.subscribe()) => Err(OpenAIError::streaming(
                format!("The WebRTC connection could not be established: {state:?}"),
            )),
        }
    }
}

/// Add the event channel and the audio track to a peer connection
async fn fill_session(
    peer_connection: Arc<dyn PeerConnection>,
    config: Option<RealtimeSessionConfig>,
    codec: &RTCRtpCodecParameters,
    shared: Arc<Shared>,
) -> Result<RealtimeSession> {
    let data_channel = peer_connection
        .create_data_channel(EVENT_CHANNEL, None)
        .await
        .map_err(crate::streaming_err!("Failed to create data channel: {}"))?;
    let ssrc = rand::random::<u32>();
    let track = audio_track(codec, ssrc)?;
    peer_connection
        .add_track(track.clone())
        .await
        .map_err(crate::streaming_err!("Failed to add audio track: {}"))?;

    // Last, because it has to end with the session.
    let (event_sender, event_receiver) = mpsc::unbounded_channel();
    let event_task = tokio::spawn(read_events(
        peer_connection.clone(),
        data_channel.clone(),
        shared.clone(),
        event_sender,
    ))
    .abort_handle();

    Ok(RealtimeSession {
        id: uuid::Uuid::new_v4().to_string(),
        config,
        used: AtomicBool::new(false),
        call_id: OnceLock::new(),
        peer_connection,
        data_channel,
        audio_track: AudioTrack {
            track,
            ssrc,
            payload_type: codec.payload_type,
            outgoing: tokio::sync::Mutex::default(),
        },
        runtime: tokio::runtime::Handle::current(),
        events: Mutex::new(Some(event_receiver)),
        event_task,
        shared,
        started_at: Timestamp::now(),
    })
}

/// Closes a session whose connection attempt is cancelled, which nobody else would do
struct CloseOnDrop(Option<Arc<RealtimeSession>>);

impl CloseOnDrop {
    /// Leave the session as it is
    fn disarm(mut self) {
        self.0 = None;
    }
}

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            session.shared.set_state(WebRtcConnectionState::Closed);
            let runtime = session.runtime.clone();
            runtime.spawn(async move { session.close().await });
        }
    }
}

/// Wait until the peer connection has failed or is closed
async fn wait_for_end(mut state: watch::Receiver<WebRtcConnectionState>) -> WebRtcConnectionState {
    let ended = |state: &WebRtcConnectionState| {
        matches!(
            state,
            WebRtcConnectionState::Failed | WebRtcConnectionState::Closed
        )
    };
    state
        .wait_for(ended)
        .await
        .map_or(WebRtcConnectionState::Closed, |state| *state)
}

/// Decode the server's events until the channel closes or the connection ends.
///
/// The server closes the channel when it hangs up. WebRTC itself would notice only once ICE
/// times out, so this closes the connection.
async fn read_events(
    peer_connection: Arc<dyn PeerConnection>,
    channel: Arc<dyn DataChannel>,
    shared: Arc<Shared>,
    events: mpsc::UnboundedSender<Result<RealtimeServerEvent>>,
) {
    let mut ended = std::pin::pin!(wait_for_end(shared.state.subscribe()));
    loop {
        // A connection that fails doesn't close its channel, but may have left events in it.
        let event = tokio::select! {
            biased;
            event = channel.poll() => event,
            _ = &mut ended => None,
        };
        let Some(event) = event else { break };
        match event {
            DataChannelEvent::OnOpen => {
                shared.channel_open.send_replace(true);
            }
            DataChannelEvent::OnMessage(message) => {
                let event = serde_json::from_slice::<serde_json::Value>(&message.data)
                    .map_err(Into::into)
                    .and_then(RealtimeServerEvent::try_from);
                // Without a listener the event is dropped, but the channel is still read,
                // because its queue would fill up otherwise.
                let _ = events.send(event);
            }
            DataChannelEvent::OnClose => break,
            _ => {}
        }
    }
    shared.channel_open.send_replace(false);
    drop(events);
    if !shared.ended() {
        shared.set_state(WebRtcConnectionState::Closed);
        let _ = peer_connection.close().await;
    }
}

/// Passes WebRTC callbacks on to the session
struct Handler {
    /// State shared with the session
    shared: Arc<Shared>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        self.shared
            .gathered
            .send_replace(state == RTCIceGatheringState::Complete);
    }

    async fn on_connection_state_change(&self, state: RTCPeerConnectionState) {
        self.shared.set_state(connection_state(state));
    }

    async fn on_track(&self, track: Arc<dyn TrackRemote>) {
        let shared = self.shared.clone();
        tokio::spawn(async move {
            while let Some(event) = track.poll().await {
                match event {
                    TrackRemoteEvent::OnRtpPacket(packet) => {
                        shared.receive_audio(RealtimeAudioPacket {
                            payload: packet.payload,
                            sequence_number: packet.header.sequence_number,
                            timestamp: packet.header.timestamp,
                        });
                    }
                    TrackRemoteEvent::OnError | TrackRemoteEvent::OnEnded => break,
                    _ => {}
                }
            }
            shared.end_audio();
        });
    }
}

/// SDP parameters of a codec, with its static or customary payload type
fn codec_parameters(codec: RealtimeWebRtcCodec) -> RTCRtpCodecParameters {
    let (mime_type, clock_rate, channels, fmtp, payload_type) = match codec {
        RealtimeWebRtcCodec::Pcmu => (MIME_TYPE_PCMU, 8000, 0, "", 0),
        RealtimeWebRtcCodec::Pcma => (MIME_TYPE_PCMA, 8000, 0, "", 8),
        RealtimeWebRtcCodec::Opus => (MIME_TYPE_OPUS, 48_000, 2, "minptime=10;useinbandfec=1", 111),
    };
    RTCRtpCodecParameters {
        rtp_codec: RTCRtpCodec {
            mime_type: mime_type.to_owned(),
            clock_rate,
            channels,
            sdp_fmtp_line: fmtp.to_owned(),
            rtcp_feedback: Vec::new(),
        },
        payload_type,
    }
}

/// Create the local audio track
fn audio_track(codec: &RTCRtpCodecParameters, ssrc: u32) -> Result<Arc<TrackLocalStaticSample>> {
    let track = MediaStreamTrack::new(
        "realtime-audio".to_owned(),
        "audio".to_owned(),
        "realtime-audio".to_owned(),
        RtpCodecKind::Audio,
        vec![RTCRtpEncodingParameters {
            rtp_coding_parameters: RTCRtpCodingParameters {
                ssrc: Some(ssrc),
                ..Default::default()
            },
            codec: codec.rtp_codec.clone(),
            ..Default::default()
        }],
    );
    TrackLocalStaticSample::new(Instant::now(), track)
        .map(Arc::new)
        .map_err(crate::invalid_request_err!(
            "Failed to create audio track: {}"
        ))
}

/// Translate the state of the peer connection
const fn connection_state(state: RTCPeerConnectionState) -> WebRtcConnectionState {
    match state {
        RTCPeerConnectionState::Connecting => WebRtcConnectionState::Connecting,
        RTCPeerConnectionState::Connected => WebRtcConnectionState::Connected,
        RTCPeerConnectionState::Disconnected => WebRtcConnectionState::Disconnected,
        RTCPeerConnectionState::Failed => WebRtcConnectionState::Failed,
        RTCPeerConnectionState::Closed => WebRtcConnectionState::Closed,
        _ => WebRtcConnectionState::New,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_peer_connection_states() {
        for (state, expected) in [
            (RTCPeerConnectionState::New, WebRtcConnectionState::New),
            (
                RTCPeerConnectionState::Connecting,
                WebRtcConnectionState::Connecting,
            ),
            (
                RTCPeerConnectionState::Connected,
                WebRtcConnectionState::Connected,
            ),
            (
                RTCPeerConnectionState::Disconnected,
                WebRtcConnectionState::Disconnected,
            ),
            (
                RTCPeerConnectionState::Failed,
                WebRtcConnectionState::Failed,
            ),
            (
                RTCPeerConnectionState::Closed,
                WebRtcConnectionState::Closed,
            ),
        ] {
            assert_eq!(connection_state(state), expected);
        }
    }
}
