//! # Realtime Session over WebRTC
//!
//! Typed events and audio of one peer connection.

use super::config::RealtimeWebRtcCodec;
use super::g711;
use crate::Timestamp;
use crate::error::{OpenAIError, Result};
use crate::models::realtime::{RealtimeClientEvent, RealtimeServerEvent, RealtimeSessionConfig};
use crate::models::realtime_audio::{AudioBuffer, WebRtcConnectionState, WebRtcStats};
use bytes::Bytes;
use rtc::media::Sample;
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio::task::AbortHandle;
use webrtc::data_channel::DataChannel;
use webrtc::media_stream::track_local::static_sample::TrackLocalStaticSample;
use webrtc::peer_connection::PeerConnection;

/// Length of one audio packet
const FRAME: Duration = Duration::from_millis(20);

/// How far packets may fall behind the pace and still catch up
const MAX_LAG: Duration = Duration::from_millis(100);

/// Samples in one G.711 packet
const G711_FRAME_SAMPLES: usize = 160;

/// Event queue of a session
pub(super) type EventReceiver = mpsc::UnboundedReceiver<Result<RealtimeServerEvent>>;

/// One audio packet as received, for decoding it yourself
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RealtimeAudioPacket {
    /// Encoded audio: one Opus frame, or G.711 bytes
    pub payload: Bytes,
    /// RTP sequence number. Packets can get lost or arrive out of order.
    pub sequence_number: u16,
    /// RTP timestamp, in units of the codec's clock (48 kHz for Opus, 8 kHz for G.711)
    pub timestamp: u32,
}

/// What the WebRTC callbacks and the session share
pub(super) struct Shared {
    /// Codec of the connection
    codec: RealtimeWebRtcCodec,
    /// State of the peer connection as WebRTC reports it
    pub(super) state: watch::Sender<WebRtcConnectionState>,
    /// Whether all ICE candidates are known
    pub(super) gathered: watch::Sender<bool>,
    /// Whether the event channel is open
    pub(super) channel_open: watch::Sender<bool>,
    /// Receiver of decoded audio, if someone listens
    audio: Mutex<Option<mpsc::UnboundedSender<AudioBuffer>>>,
    /// Receiver of undecoded audio, if someone listens
    packets: Mutex<Option<mpsc::UnboundedSender<RealtimeAudioPacket>>>,
    /// Audio counters
    counters: Mutex<Counters>,
}

/// Audio counters, and what it takes to tell a late packet from a repeated one
#[derive(Default)]
struct Counters {
    /// The counters themselves
    stats: WebRtcStats,
    /// Highest sequence number received
    highest: Option<u16>,
    /// Sequence numbers that count as lost
    missing: HashSet<u16>,
}

impl Counters {
    /// Update the number of lost packets with the sequence number of a received one
    fn receive(&mut self, number: u16) {
        let highest = self.highest.unwrap_or_else(|| number.wrapping_sub(1));
        let ahead = number.wrapping_sub(highest);
        if (1..0x8000).contains(&ahead) {
            let skipped = (1..ahead).map(|offset| highest.wrapping_add(offset));
            self.missing.extend(skipped);
            // It may have been missing the last time the numbers went round.
            self.missing.remove(&number);
            self.highest = Some(number);
            self.stats.audio_packets_expected += u64::from(ahead);
            self.stats.audio_packets_lost += u64::from(ahead - 1);
        } else if self.missing.remove(&number) {
            self.stats.audio_packets_lost -= 1;
        }
    }
}

/// Lock a mutex, even if another thread panicked while it held it
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// Start in the state of a new peer connection
    pub(super) fn new(codec: RealtimeWebRtcCodec) -> Self {
        Self {
            codec,
            state: watch::Sender::new(WebRtcConnectionState::New),
            gathered: watch::Sender::new(false),
            channel_open: watch::Sender::new(false),
            audio: Mutex::default(),
            packets: Mutex::default(),
            counters: Mutex::default(),
        }
    }

    /// Whether the connection has ended for good
    pub(super) fn ended(&self) -> bool {
        matches!(
            *self.state.borrow(),
            WebRtcConnectionState::Failed | WebRtcConnectionState::Closed
        )
    }

    /// Listen to audio, unless the connection has ended and none can come any more
    fn listen<T>(
        &self,
        listener: &Mutex<Option<mpsc::UnboundedSender<T>>>,
    ) -> mpsc::UnboundedReceiver<T> {
        let (sender, receiver) = mpsc::unbounded_channel();
        // Under the lock, so that `end_audio` can't slip in between.
        let mut listener = lock(listener);
        *listener = (!self.ended()).then_some(sender);
        drop(listener);
        receiver
    }

    /// The audio counters
    pub(super) fn stats(&self) -> WebRtcStats {
        lock(&self.counters).stats.clone()
    }

    /// Record the state of the peer connection. A closed one stays closed, whatever WebRTC
    /// reports while it shuts down.
    pub(super) fn set_state(&self, state: WebRtcConnectionState) {
        if state == WebRtcConnectionState::Connected {
            lock(&self.counters)
                .stats
                .connected_at
                .get_or_insert_with(Timestamp::now);
        }
        self.state.send_if_modified(|current| {
            let open = *current != WebRtcConnectionState::Closed;
            if open {
                *current = state;
            }
            open
        });
        if self.ended() {
            self.end_audio();
        }
    }

    /// Hand a received audio packet to whoever listens
    pub(super) fn receive_audio(&self, packet: RealtimeAudioPacket) {
        {
            let mut counters = lock(&self.counters);
            counters.stats.audio_bytes_received += packet.payload.len() as u64;
            counters.stats.audio_packets_received += 1;
            counters.receive(packet.sequence_number);
        }
        // A packet with only padding carries no audio, but has a sequence number.
        if packet.payload.is_empty() {
            return;
        }
        let mut audio = lock(&self.audio);
        if let Some(listener) = audio.as_ref()
            && let Some(samples) = g711::decode(self.codec, &packet.payload)
            && listener
                .send(AudioBuffer::new(samples, g711::G711_SAMPLE_RATE, 1))
                .is_err()
        {
            *audio = None;
        }
        drop(audio);
        let mut packets = lock(&self.packets);
        if packets
            .as_ref()
            .is_some_and(|listener| listener.send(packet).is_err())
        {
            *packets = None;
        }
    }

    /// End the audio streams
    pub(super) fn end_audio(&self) {
        *lock(&self.audio) = None;
        *lock(&self.packets) = None;
    }
}

/// The local audio track
pub(super) struct AudioTrack {
    /// Track that packets are written to
    pub(super) track: Arc<TrackLocalStaticSample>,
    /// Its synchronization source
    pub(super) ssrc: u32,
    /// Payload type of the codec
    pub(super) payload_type: u8,
    /// What the next call of `send_audio` goes on with
    pub(super) outgoing: tokio::sync::Mutex<Outgoing>,
}

/// State of the outgoing audio between two calls
#[derive(Default)]
pub(super) struct Outgoing {
    /// Audio that no packet holds yet
    pub(super) rest: Rest,
    /// When the next packet is due
    due: Option<tokio::time::Instant>,
}

/// Audio that didn't fill a packet
#[derive(Clone, Default)]
pub(super) struct Rest {
    /// Converts to 8 kHz
    downsampler: g711::Downsampler,
    /// Converted samples
    pub(super) samples: Vec<i16>,
}

impl Rest {
    /// Add audio and take out the samples that fill packets
    fn push(&mut self, audio: &AudioBuffer) -> Vec<i16> {
        let converted = self.downsampler.push(&audio.to_mono(), audio.sample_rate);
        self.samples.extend(converted);
        let complete = self.samples.len() / G711_FRAME_SAMPLES * G711_FRAME_SAMPLES;
        self.samples.drain(..complete).collect()
    }
}

impl Outgoing {
    /// Send audio in packets, and keep what doesn't fill one
    pub(super) async fn send<W>(
        &mut self,
        codec: RealtimeWebRtcCodec,
        audio: &AudioBuffer,
        mut write: impl FnMut(Vec<u8>) -> W + Send,
    ) -> Result<()>
    where
        W: Future<Output = Result<()>> + Send,
    {
        // Kept only once the packets are out, so that nothing of a cancelled call stays.
        let mut rest = self.rest.clone();
        for frame in rest.push(audio).chunks(G711_FRAME_SAMPLES) {
            let packet = g711::encode(codec, frame)
                .ok_or_else(|| OpenAIError::invalid_request("The SDK can't encode this codec"))?;
            self.pace().await;
            write(packet).await?;
            // The first packet took along what the call before left.
            self.rest = Rest::default();
        }
        self.rest = rest;
        Ok(())
    }

    /// Wait until the next packet is due
    async fn pace(&mut self) {
        let now = tokio::time::Instant::now();
        // A packet that is a little late doesn't delay the ones after it, but after a pause
        // the clock starts anew.
        let due = self
            .due
            .filter(|due| now.saturating_duration_since(*due) < MAX_LAG)
            .unwrap_or(now);
        tokio::time::sleep_until(due).await;
        self.due = Some(due + FRAME);
    }
}

/// A Realtime session over WebRTC.
///
/// [`RealtimeAudioApi::connect`](super::client::RealtimeAudioApi::connect) opens one.
/// End it with [`close`](Self::close) or
/// [`RealtimeAudioApi::close_session`](super::client::RealtimeAudioApi::close_session).
/// Dropping the last reference closes the connection too, but the client that opened the
/// session keeps one.
pub struct RealtimeSession {
    /// Local ID of the session. [`call_id`](Self::call_id) is the one the API knows.
    pub id: String,
    /// Configuration to start the call with, or `None` if a client secret holds it
    pub(super) config: Option<RealtimeSessionConfig>,
    /// Whether connecting was tried, which works once
    pub(super) used: AtomicBool,
    /// ID of the call, once connected
    pub(super) call_id: OnceLock<String>,
    /// WebRTC peer connection
    pub(super) peer_connection: Arc<dyn PeerConnection>,
    /// Channel for events
    pub(super) data_channel: Arc<dyn DataChannel>,
    /// Outgoing audio
    pub(super) audio_track: AudioTrack,
    /// Runtime that closes the connection when the session is dropped
    pub(super) runtime: tokio::runtime::Handle,
    /// Incoming events, until someone takes them
    pub(super) events: Mutex<Option<EventReceiver>>,
    /// Task that reads the event channel
    pub(super) event_task: AbortHandle,
    /// State shared with the WebRTC callbacks
    pub(super) shared: Arc<Shared>,
    /// When the session was created
    pub(super) started_at: Timestamp,
}

impl std::fmt::Debug for RealtimeSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RealtimeSession")
            .field("id", &self.id)
            .field("call_id", &self.call_id.get())
            .field("state", &*self.shared.state.borrow())
            .finish_non_exhaustive()
    }
}

impl Drop for RealtimeSession {
    fn drop(&mut self) {
        self.event_task.abort();
        // The peer connection's own task keeps the call going until it's told to stop, and
        // closing it twice does no harm.
        let peer_connection = self.peer_connection.clone();
        self.runtime
            .spawn(async move { peer_connection.close().await });
    }
}

impl RealtimeSession {
    /// ID of the call, for hanging up or for a WebSocket to the same call. Known once the
    /// session is connected.
    #[must_use]
    pub fn call_id(&self) -> Option<&str> {
        self.call_id.get().map(String::as_str)
    }

    /// Send an event to the server
    ///
    /// # Errors
    ///
    /// Returns an error if the session isn't connected or the event can't be sent.
    pub async fn send_event(&self, event: &RealtimeClientEvent) -> Result<()> {
        if !*self.shared.channel_open.borrow() {
            return Err(OpenAIError::invalid_request(
                "The Realtime session is not connected",
            ));
        }
        self.data_channel
            .send_text(&serde_json::to_string(event)?)
            .await
            .map_err(crate::streaming_err!("Failed to send event: {}"))
    }

    /// Take the stream of the server's events. `None` if it was already taken.
    ///
    /// Events that arrived before are kept. The stream ends when the connection does. An
    /// event that can't be decoded is an error, after which reading can go on.
    #[must_use]
    pub fn event_stream(&self) -> Option<EventReceiver> {
        lock(&self.events).take()
    }

    /// Speak to the model.
    ///
    /// The audio is converted to mono at 8 kHz and sent in packets of 20 ms, at the pace it
    /// plays, so the call takes about as long as the audio. What doesn't fill a packet goes
    /// out with the next call. A call that fails or is cancelled drops all of its audio that
    /// wasn't sent.
    ///
    /// # Errors
    ///
    /// Returns an error if the session isn't connected or uses Opus, which the SDK can't
    /// encode.
    pub async fn send_audio(&self, audio: AudioBuffer) -> Result<()> {
        let codec = self.shared.codec;
        if codec == RealtimeWebRtcCodec::Opus {
            return Err(OpenAIError::invalid_request(
                "The SDK can't encode Opus; use send_encoded_audio or another codec",
            ));
        }
        self.check_connected()?;
        let write = |packet| self.send_encoded_audio(packet, FRAME);
        let mut outgoing = self.audio_track.outgoing.lock().await;
        // The session may have ended while an earlier call held the lock.
        self.check_connected()?;
        outgoing.send(codec, &audio, write).await
    }

    /// Refuse to send audio without a connection
    fn check_connected(&self) -> Result<()> {
        if self.connection_state() == WebRtcConnectionState::Connected {
            Ok(())
        } else {
            Err(OpenAIError::invalid_request(
                "The Realtime session is not connected",
            ))
        }
    }

    /// Send one packet of audio that is already encoded with the session's codec.
    ///
    /// `duration` is the length of the audio in it, usually 20 ms. Send packets at the pace
    /// they play.
    ///
    /// # Errors
    ///
    /// Returns an error if the session isn't connected or the packet can't be sent.
    pub async fn send_encoded_audio(
        &self,
        payload: impl Into<Bytes> + Send,
        duration: Duration,
    ) -> Result<()> {
        self.check_connected()?;
        let data = payload.into();
        let bytes = data.len() as u64;
        let sample = Sample {
            data,
            duration,
            ..Sample::new(Instant::now())
        };
        self.audio_track
            .track
            .sample_writer(self.audio_track.ssrc, self.audio_track.payload_type)
            .write_sample(&sample)
            .await
            .map_err(crate::streaming_err!("Failed to send audio: {}"))?;
        let mut counters = lock(&self.shared.counters);
        counters.stats.audio_bytes_sent += bytes;
        counters.stats.audio_packets_sent += 1;
        drop(counters);
        Ok(())
    }

    /// Listen to the model, as mono samples at 8 kHz.
    ///
    /// Only audio that arrives after the call is delivered, so call this before connecting.
    /// `None` if the session uses Opus, which the SDK can't decode. Another call replaces the
    /// earlier stream. The stream ends when the connection does.
    #[must_use]
    pub fn audio_stream(&self) -> Option<mpsc::UnboundedReceiver<AudioBuffer>> {
        if self.shared.codec == RealtimeWebRtcCodec::Opus {
            return None;
        }
        Some(self.shared.listen(&self.shared.audio))
    }

    /// Receive the model's audio packets without decoding them.
    ///
    /// Only audio that arrives after the call is delivered, so call this before connecting.
    /// Another call replaces the earlier stream. The stream ends when the connection does.
    #[must_use]
    pub fn encoded_audio_stream(&self) -> mpsc::UnboundedReceiver<RealtimeAudioPacket> {
        self.shared.listen(&self.shared.packets)
    }

    /// Get the audio counters and connection state. Round-trip time and jitter aren't measured.
    #[must_use]
    pub fn get_stats(&self) -> WebRtcStats {
        WebRtcStats {
            connection_state: self.connection_state(),
            ..self.shared.stats()
        }
    }

    /// State of the peer connection as WebRTC reports it
    #[must_use]
    pub fn connection_state(&self) -> WebRtcConnectionState {
        *self.shared.state.borrow()
    }

    /// Whether the session is connected or can still become so
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.shared.ended()
    }

    /// Get session start time
    #[must_use]
    pub const fn started_at(&self) -> Timestamp {
        self.started_at
    }

    /// Get the underlying WebRTC peer connection
    #[must_use]
    pub fn peer_connection(&self) -> &Arc<dyn PeerConnection> {
        &self.peer_connection
    }

    /// Close the connection, which ends the call
    ///
    /// # Errors
    ///
    /// Returns an error if the peer connection can't be closed.
    pub async fn close(&self) -> Result<()> {
        self.shared.channel_open.send_replace(false);
        self.peer_connection
            .close()
            .await
            .map_err(crate::streaming_err!("Failed to close peer connection: {}"))?;
        self.shared.set_state(WebRtcConnectionState::Closed);
        self.event_task.abort();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packet_with_only_padding_is_counted_but_not_heard() {
        let shared = Shared::new(RealtimeWebRtcCodec::Pcmu);
        let mut packets = shared.listen(&shared.packets);
        for (sequence_number, payload) in [(1, "a"), (2, ""), (3, "b")] {
            shared.receive_audio(RealtimeAudioPacket {
                sequence_number,
                timestamp: 0,
                payload: payload.into(),
            });
        }
        let stats = shared.stats();
        assert_eq!(
            (stats.audio_packets_received, stats.audio_packets_expected),
            (3, 3)
        );
        assert_eq!(packets.try_recv().unwrap().sequence_number, 1);
        assert_eq!(packets.try_recv().unwrap().sequence_number, 3);
        assert!(packets.try_recv().is_err());
    }
}
