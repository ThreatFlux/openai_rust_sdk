#![allow(clippy::pedantic, clippy::nursery)]
//! Realtime over WebRTC: the SDP exchange with a local HTTP server, behind which a real
//! peer in this process answers the call

use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::realtime_audio::{
    RealtimeAudioApi, RealtimeAudioConfig, RealtimeSession, RealtimeWebRtcCodec,
};
use openai_rust_sdk::models::realtime::{
    RealtimeClientEvent, RealtimeServerEvent, RealtimeSessionConfig,
};
use openai_rust_sdk::models::realtime_audio::{AudioBuffer, WebRtcConnectionState};
use rtc::media::Sample;
use rtc::rtp_transceiver::rtp_sender::{
    RTCRtpCodec, RTCRtpCodingParameters, RTCRtpEncodingParameters, RtpCodecKind,
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;
use webrtc::data_channel::{DataChannel, DataChannelEvent};
use webrtc::media_stream::MediaStreamTrack;
use webrtc::media_stream::track_local::static_sample::TrackLocalStaticSample;
use webrtc::media_stream::track_remote::{TrackRemote, TrackRemoteEvent};
use webrtc::peer_connection::{
    MediaEngine, PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler,
    RTCIceGatheringState, RTCSessionDescription,
};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

const LIMIT: Duration = Duration::from_secs(20);

/// Events that the server sends when the client clears its audio buffer
const MANY_EVENTS: usize = 1500;

/// The other end of the call, which stands in for OpenAI's server
struct Answerer {
    gathered: watch::Sender<bool>,
    /// Label of the client's data channel, and its messages
    messages: mpsc::UnboundedSender<String>,
    /// Payloads of the client's audio
    audio: mpsc::UnboundedSender<Vec<u8>>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Answerer {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        self.gathered
            .send_replace(state == RTCIceGatheringState::Complete);
    }

    async fn on_data_channel(&self, channel: Arc<dyn DataChannel>) {
        let messages = self.messages.clone();
        messages.send(channel.label().await.unwrap()).unwrap();
        tokio::spawn(async move {
            let created = json!({"type": "session.created", "event_id": "e1",
                "session": {"type": "realtime", "id": "sess_1", "object": "realtime.session"}});
            while let Some(event) = channel.poll().await {
                match event {
                    DataChannelEvent::OnOpen => {
                        channel.send_text(&created.to_string()).await.unwrap();
                        channel.send_text("not json").await.unwrap();
                    }
                    DataChannelEvent::OnMessage(message) => {
                        let text = String::from_utf8(message.data.to_vec()).unwrap();
                        if text.contains("input_audio_buffer.clear") {
                            for number in 0..MANY_EVENTS {
                                let event = json!({"type": "input_audio_buffer.cleared",
                                    "event_id": number.to_string()});
                                channel.send_text(&event.to_string()).await.unwrap();
                            }
                        }
                        let _ = messages.send(text);
                    }
                    DataChannelEvent::OnClose => break,
                    _ => {}
                }
            }
            let _ = messages.send("(closed)".into());
        });
    }

    async fn on_track(&self, track: Arc<dyn TrackRemote>) {
        let audio = self.audio.clone();
        tokio::spawn(async move {
            while let Some(event) = track.poll().await {
                if let TrackRemoteEvent::OnRtpPacket(packet) = event {
                    let _ = audio.send(packet.payload.to_vec());
                }
            }
        });
    }
}

/// What the server saw and holds
struct Server {
    /// Request line and body of the call request
    request: String,
    body: String,
    peer: Arc<dyn PeerConnection>,
    track: Arc<TrackLocalStaticSample>,
    messages: mpsc::UnboundedReceiver<String>,
    audio: mpsc::UnboundedReceiver<Vec<u8>>,
}

/// Read one HTTP request with a `Content-Length`
async fn read_request(stream: &mut tokio::net::TcpStream) -> (String, String) {
    let mut data = Vec::new();
    loop {
        let mut buffer = [0; 4096];
        let read = stream.read(&mut buffer).await.unwrap();
        assert_ne!(read, 0, "request ended early");
        data.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&data);
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length: usize = head
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .map(|n| n.parse().unwrap())
                })
                .unwrap();
            if body.len() >= length {
                return (head.to_string(), body.to_string());
            }
        }
    }
}

/// Answer one call. Returns the base URL and, once the call is answered, the server.
async fn serve(payload_type: u8) -> (String, tokio::task::JoinHandle<Server>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (request, body) = read_request(&mut stream).await;
        let start = body.find("v=0").unwrap();
        let end = body[start..].find("--").map_or(body.len(), |at| start + at);
        let offer = format!("{}\r\n", body[start..end].trim_end());

        let (message_sender, messages) = mpsc::unbounded_channel();
        let (audio_sender, audio) = mpsc::unbounded_channel();
        let gathered = watch::Sender::new(false);
        let mut done = gathered.subscribe();
        let mut media_engine = MediaEngine::default();
        media_engine.register_default_codecs().unwrap();
        let peer: Arc<dyn PeerConnection> = Arc::new(
            PeerConnectionBuilder::new()
                .with_media_engine(media_engine)
                .with_handler(Arc::new(Answerer {
                    gathered,
                    messages: message_sender,
                    audio: audio_sender,
                }))
                .with_udp_addrs(vec!["127.0.0.1:0"])
                .build()
                .await
                .unwrap(),
        );
        let (mime_type, clock_rate, channels) = match payload_type {
            0 => ("audio/PCMU", 8000, 0),
            111 => ("audio/opus", 48_000, 2),
            other => panic!("no codec for {other}"),
        };
        let track = MediaStreamTrack::new(
            "openai".into(),
            "audio".into(),
            "openai".into(),
            RtpCodecKind::Audio,
            vec![RTCRtpEncodingParameters {
                rtp_coding_parameters: RTCRtpCodingParameters {
                    ssrc: Some(7),
                    ..Default::default()
                },
                codec: RTCRtpCodec {
                    mime_type: mime_type.into(),
                    clock_rate,
                    channels,
                    ..Default::default()
                },
                ..Default::default()
            }],
        );
        let track = Arc::new(TrackLocalStaticSample::new(Instant::now(), track).unwrap());

        peer.set_remote_description(RTCSessionDescription::offer(offer).unwrap())
            .await
            .unwrap();
        peer.add_track(track.clone()).await.unwrap();
        let answer = peer.create_answer(None).await.unwrap();
        peer.set_local_description(answer).await.unwrap();
        timeout(LIMIT, done.wait_for(|done| *done))
            .await
            .unwrap()
            .unwrap();
        let answer = peer.local_description().await.unwrap().sdp;
        let reply = format!(
            "HTTP/1.1 201 Created\r\nContent-Type: application/sdp\r\n\
             Location: /v1/realtime/calls/rtc_1\r\nContent-Length: {}\r\n\r\n{answer}",
            answer.len()
        );
        stream.write_all(reply.as_bytes()).await.unwrap();
        Server {
            request,
            body,
            peer,
            track,
            messages,
            audio,
        }
    });
    (url, task)
}

fn api(key: &str, url: &str, codec: RealtimeWebRtcCodec) -> RealtimeAudioApi {
    RealtimeAudioApi::new_with_base_url(key, url)
        .unwrap()
        .with_config(RealtimeAudioConfig {
            ice_servers: Vec::new(),
            local_addrs: vec!["127.0.0.1:0".into()],
            connection_timeout: LIMIT,
            codec,
            ..Default::default()
        })
}

/// Let the server speak until the client has heard something
async fn speak<T>(
    server: &Server,
    payload_type: u8,
    payload: &[u8],
    heard: &mut mpsc::Receiver<T>,
) -> T {
    let deadline = Instant::now() + LIMIT;
    while Instant::now() < deadline {
        let sample = Sample {
            data: payload.to_vec().into(),
            duration: Duration::from_millis(20),
            ..Sample::new(Instant::now())
        };
        server
            .track
            .sample_writer(7, payload_type)
            .write_sample(&sample)
            .await
            .unwrap();
        if let Ok(heard) = timeout(Duration::from_millis(20), heard.recv()).await {
            return heard.expect("audio stream ended");
        }
    }
    panic!("no audio arrived");
}

async fn wait_for_state(session: &RealtimeSession, state: WebRtcConnectionState) {
    timeout(LIMIT, async {
        while session.connection_state() != state {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("never became {state:?}"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_connects_and_carries_events_and_audio() {
    let (url, server) = serve(0).await;
    let api = api("test-key", &url, RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.create_session(&config).await.unwrap();
    let mut heard = session.audio_stream().unwrap();
    api.connect_webrtc(&session).await.unwrap();
    let mut server = server.await.unwrap();

    // The offer went out as a form, and the call is known by its ID.
    assert!(server.request.starts_with("POST /v1/realtime/calls "));
    assert!(server.request.contains("Bearer test-key"));
    assert!(
        server
            .body
            .contains(r#"{"type":"realtime","model":"gpt-realtime-2.1"}"#)
    );
    assert!(server.body.contains("a=candidate:"));
    assert!(server.body.contains("m=audio"));
    assert_eq!(session.call_id(), Some("rtc_1"));
    assert_eq!(session.connection_state(), WebRtcConnectionState::Connected);

    // Events go both ways, and a broken one doesn't end the stream.
    let mut events = session.event_stream().unwrap();
    assert!(session.event_stream().is_none());
    let created = timeout(LIMIT, events.recv()).await.unwrap().unwrap();
    assert!(matches!(
        created,
        Ok(RealtimeServerEvent::SessionCreated(_))
    ));
    let broken = timeout(LIMIT, events.recv()).await.unwrap().unwrap();
    assert!(matches!(broken, Err(OpenAIError::Json(_))));
    session
        .send_event(&RealtimeClientEvent::create_response())
        .await
        .unwrap();
    assert_eq!(server.messages.recv().await.unwrap(), "oai-events");
    let message = timeout(LIMIT, server.messages.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&message).unwrap(),
        json!({"type": "response.create"})
    );

    // The model is heard: μ-law 0x80 is the loudest positive sample.
    let audio = speak(&server, 0, &[0x80; 160], &mut heard).await;
    assert_eq!((audio.sample_rate, audio.channels), (8000, 1));
    assert_eq!(audio.samples, [32_124; 160]);

    // The model hears the user: 50 ms at 24 kHz are two packets, and a rest.
    let samples = vec![i16::MIN; 1200];
    session
        .send_audio(AudioBuffer::new(samples, 24_000, 1))
        .await
        .unwrap();
    for _ in 0..2 {
        let packet = timeout(LIMIT, server.audio.recv()).await.unwrap().unwrap();
        assert_eq!(packet, [0x00; 160]);
    }
    let stats = session.get_stats();
    assert!(stats.is_connected());
    assert_eq!((stats.audio_packets_sent, stats.audio_bytes_sent), (2, 320));
    assert!(stats.audio_packets_received > 0);

    // The state is the one of the connection, and closing ends the streams.
    api.close_session(&session.id).await.unwrap();
    wait_for_state(&session, WebRtcConnectionState::Closed).await;
    assert!(!session.is_active());
    assert!(timeout(LIMIT, events.recv()).await.unwrap().is_none());
    assert!(
        session
            .send_event(&RealtimeClientEvent::create_response())
            .await
            .is_err()
    );
    server.peer.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn opus_passes_through_with_a_client_secret() {
    let (url, server) = serve(111).await;
    let api = api("ek_1", &url, RealtimeWebRtcCodec::Opus);
    let session = api.create_session_from_client_secret().await.unwrap();
    assert!(session.audio_stream().is_none());
    let mut heard = session.encoded_audio_stream();
    api.connect_webrtc(&session).await.unwrap();
    let mut server = server.await.unwrap();
    assert!(
        server
            .request
            .to_lowercase()
            .contains("content-type: application/sdp")
    );
    assert!(server.body.starts_with("v=0"));

    let packet = speak(&server, 111, b"opus from the model", &mut heard).await;
    assert_eq!(packet.payload, b"opus from the model".as_slice());
    session
        .send_encoded_audio(b"opus frame".to_vec(), Duration::from_millis(20))
        .await
        .unwrap();
    let received = timeout(LIMIT, server.audio.recv()).await.unwrap().unwrap();
    assert_eq!(received, b"opus frame");
    let error = session
        .send_audio(AudioBuffer::new(vec![0; 480], 24_000, 1))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("Opus"), "{error}");
    session.close().await.unwrap();
}

#[tokio::test]
async fn a_refused_call_returns_the_apis_error_and_never_looks_connected() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": {"message": "Invalid SDP offer", "type": "invalid_request_error"}
        })))
        .mount(&server)
        .await;
    let api = api("test-key", &server.uri(), RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.create_session(&config).await.unwrap();
    let error = api.connect_webrtc(&session).await.unwrap_err();
    assert!(
        matches!(&error, OpenAIError::Api { status_code: 400, message }
            if message == "Invalid SDP offer"),
        "{error}"
    );
    assert_ne!(session.connection_state(), WebRtcConnectionState::Connected);
    // Neither way of connecting leaves a session behind that nobody closes.
    assert_eq!(session.connection_state(), WebRtcConnectionState::Closed);
    assert!(api.connect(&config).await.is_err());
    assert!(api.get_session(&session.id).await.is_none());
    assert!(api.list_sessions().await.is_empty());
    // A session makes one call.
    let again = api.connect_webrtc(&session).await.unwrap_err();
    assert!(matches!(again, OpenAIError::InvalidRequest(_)), "{again}");
}

#[tokio::test]
async fn an_unreachable_peer_runs_into_the_timeout() {
    let server = MockServer::start().await;
    // A well-formed answer from a peer that isn't there
    let (url, answering) = serve(0).await;
    let probe = api("test-key", &url, RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = probe.create_session(&config).await.unwrap();
    probe.connect_webrtc(&session).await.unwrap();
    let answer = {
        let peer = answering.await.unwrap().peer;
        let answer = peer.local_description().await.unwrap().sdp;
        peer.close().await.unwrap();
        answer
    };
    session.close().await.unwrap();
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(201).set_body_string(answer))
        .mount(&server)
        .await;

    let mut api = api("test-key", &server.uri(), RealtimeWebRtcCodec::Pcmu);
    api.config.connection_timeout = Duration::from_millis(500);
    let session = api.create_session(&config).await.unwrap();
    let error = api.connect_webrtc(&session).await.unwrap_err();
    assert!(matches!(error, OpenAIError::Timeout(_)), "{error}");
    assert_ne!(session.connection_state(), WebRtcConnectionState::Connected);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_loop_over_short_chunks_keeps_the_pace_and_loses_nothing() {
    let (url, server) = serve(0).await;
    let api = api("test-key", &url, RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.create_session(&config).await.unwrap();
    // Too short for a packet, but there is no connection to keep it for.
    let short = AudioBuffer::new(vec![0; 100], 24_000, 1);
    assert!(session.send_audio(short).await.is_err());
    api.connect_webrtc(&session).await.unwrap();
    let mut server = server.await.unwrap();

    // 48 chunks of 512 samples at 48 kHz are 25.6 packets of 20 ms.
    let start = Instant::now();
    for _ in 0..48 {
        let chunk = AudioBuffer::new(vec![i16::MIN; 512], 48_000, 1);
        session.send_audio(chunk).await.unwrap();
    }
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_millis(480), "{elapsed:?}");
    assert_eq!(session.get_stats().audio_packets_sent, 25);
    // The rest is still there: 0.4 packets more make the next one.
    let rest = AudioBuffer::new(vec![i16::MIN; 384], 48_000, 1);
    session.send_audio(rest).await.unwrap();
    assert_eq!(session.get_stats().audio_packets_sent, 26);
    let packet = timeout(LIMIT, server.audio.recv()).await.unwrap().unwrap();
    assert_eq!(packet, [0x00; 160]);
    api.close_session(&session.id).await.unwrap();
    server.peer.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelled_audio_does_not_leak_into_the_next_packet() {
    let (url, server) = serve(0).await;
    let api = api("test-key", &url, RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.connect(&config).await.unwrap();
    let mut server = server.await.unwrap();

    // Two seconds of noise and half a packet, cancelled after the first packets
    let noise = AudioBuffer::new(vec![i16::MIN; 100 * 160 + 80], 8000, 1);
    let first_packet = async {
        while session.get_stats().audio_packets_sent == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    tokio::select! {
        sent = session.send_audio(noise) => panic!("not cancelled: {sent:?}"),
        () = first_packet => {}
    }
    let sent = session.get_stats().audio_packets_sent;
    let silence = AudioBuffer::new(vec![0; 160], 8000, 1);
    session.send_audio(silence).await.unwrap();
    assert_eq!(session.get_stats().audio_packets_sent, sent + 1);

    let mut packet = vec![0x00; 160];
    while packet == [0x00; 160] {
        packet = timeout(LIMIT, server.audio.recv()).await.unwrap().unwrap();
    }
    assert_eq!(packet, [0xFF; 160]);
    api.close_session(&session.id).await.unwrap();
    server.peer.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn dropping_a_session_ends_the_call() {
    let (url, server) = serve(0).await;
    let api = api("test-key", &url, RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.connect(&config).await.unwrap();
    let mut server = server.await.unwrap();
    assert_eq!(server.messages.recv().await.unwrap(), "oai-events");
    // The server has sent its greetings, so it isn't cut off in the middle of them.
    let mut events = session.event_stream().unwrap();
    for _ in 0..2 {
        timeout(LIMIT, events.recv()).await.unwrap().unwrap().ok();
    }
    drop(session);
    drop(api);
    let end = timeout(LIMIT, server.messages.recv()).await;
    let end = end.expect("the call went on without a session");
    assert_eq!(end.unwrap(), "(closed)");
    server.peer.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn events_that_nobody_reads_are_limited_and_do_not_block_the_call() {
    let (url, server) = serve(0).await;
    let api = api("test-key", &url, RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.create_session(&config).await.unwrap();
    let mut heard = session.audio_stream().unwrap();
    api.connect_webrtc(&session).await.unwrap();
    let mut server = server.await.unwrap();
    let clear = json!({"type": "input_audio_buffer.clear"});
    let clear: RealtimeClientEvent = serde_json::from_value(clear).unwrap();
    session.send_event(&clear).await.unwrap();
    assert_eq!(server.messages.recv().await.unwrap(), "oai-events");
    let sent = timeout(LIMIT, server.messages.recv()).await;
    sent.expect("the events were not sent").unwrap();
    speak(&server, 0, &[0x80; 160], &mut heard).await;

    // A late reader finds a full queue, which doesn't keep the session from ending.
    let mut events = session.event_stream().unwrap();
    let full = async {
        while events.len() < 1025 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(LIMIT, full).await.expect("the queue never filled");
    server.peer.close().await.unwrap();
    let soon = Duration::from_secs(10);
    while timeout(soon, heard.recv()).await.unwrap().is_some() {}
    assert_eq!(session.connection_state(), WebRtcConnectionState::Closed);

    // It holds the oldest 1024 events, two of which came with the connection, and an error
    // that tells of the lost ones.
    let mut received = Vec::new();
    while let Some(event) = timeout(soon, events.recv()).await.unwrap() {
        received.push(event);
    }
    assert_eq!(received.len(), 1025);
    let Ok(RealtimeServerEvent::InputAudioBufferCleared(last)) = &received[1023] else {
        panic!("{:?}", received[1023]);
    };
    assert_eq!(last.event_id.as_deref(), Some("1021"));
    let gap = received[1024].as_ref().unwrap_err();
    assert!(matches!(gap, OpenAIError::Streaming(_)), "{gap}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_ends_when_the_server_hangs_up() {
    let (url, server) = serve(0).await;
    let api = api("test-key", &url, RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.create_session(&config).await.unwrap();
    let mut heard = session.audio_stream().unwrap();
    api.connect_webrtc(&session).await.unwrap();
    let mut events = session.event_stream().unwrap();
    for _ in 0..2 {
        timeout(LIMIT, events.recv()).await.unwrap().unwrap().ok();
    }
    server.await.unwrap().peer.close().await.unwrap();

    // Sooner than ICE notices, which takes about 30 seconds
    let soon = Duration::from_secs(10);
    assert!(timeout(soon, events.recv()).await.unwrap().is_none());
    assert!(timeout(soon, heard.recv()).await.unwrap().is_none());
    assert_eq!(session.connection_state(), WebRtcConnectionState::Closed);
    let silence = AudioBuffer::new(vec![0; 480], 24_000, 1);
    assert!(session.send_audio(silence).await.is_err());
    assert!(api.list_sessions().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_an_attempt_to_connect_ends_the_session() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(201).set_delay(LIMIT))
        .mount(&server)
        .await;
    let api = api("test-key", &server.uri(), RealtimeWebRtcCodec::Pcmu);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let session = api.create_session(&config).await.unwrap();
    let connecting = api.connect_webrtc(&session);
    assert!(
        timeout(Duration::from_millis(300), connecting)
            .await
            .is_err()
    );
    assert_eq!(session.connection_state(), WebRtcConnectionState::Closed);
    assert!(api.list_sessions().await.is_empty());
    // The next session clears it away.
    api.create_session(&config).await.unwrap();
    assert!(api.get_session(&session.id).await.is_none());
}
