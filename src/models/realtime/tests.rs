//! Wire format of the Realtime models

use super::*;
use crate::error::OpenAIError;
use serde_json::{Value, json};

fn round_trip<T: serde::Serialize + serde::de::DeserializeOwned>(value: &Value) -> T {
    let decoded: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(&serde_json::to_value(&decoded).unwrap(), value);
    decoded
}

/// A session config that sets most fields
fn full_session_config() -> RealtimeSessionConfig {
    RealtimeSessionConfig::new()
        .with_model("gpt-realtime-2.1")
        .with_output_modalities([RealtimeModality::Audio])
        .with_audio_formats(RealtimeAudioFormat::pcm(), RealtimeAudioFormat::Pcmu)
        .with_voice("marin")
        .with_speed(1.25)
        .with_input_transcription("gpt-live-transcribe")
        .without_turn_detection()
        .with_tracing(RealtimeTracing::Auto)
        .with_tools([
            RealtimeTool::from(RealtimeFunctionTool::function("f", "d", json!({}))),
            RealtimeMcpTool::server("docs", "https://mcp.example.com")
                .with_require_approval(RealtimeMcpApproval::Never)
                .into(),
        ])
        .with_tool_choice(RealtimeToolChoice::function("f"))
        .with_reasoning(RealtimeReasoningEffort::Low)
        .with_max_output_tokens(500)
        .with_truncation(RealtimeTruncation::RetentionRatio(
            RealtimeRetentionRatio::new(0.8).with_post_instructions_limit(5000),
        ))
}

#[test]
fn session_config_matches_the_published_shape() {
    let expected = json!({
        "type": "realtime",
        "model": "gpt-realtime-2.1",
        "output_modalities": ["audio"],
        "audio": {
            "input": {
                "format": {"type": "audio/pcm", "rate": 24000},
                "transcription": {"model": "gpt-live-transcribe"},
                "turn_detection": null
            },
            "output": {"format": {"type": "audio/pcmu"}, "voice": "marin", "speed": 1.25}
        },
        "tracing": "auto",
        "tools": [
            {"type": "function", "name": "f", "description": "d", "parameters": {}},
            {
                "type": "mcp",
                "server_label": "docs",
                "server_url": "https://mcp.example.com",
                "require_approval": "never"
            }
        ],
        "tool_choice": {"type": "function", "name": "f"},
        "reasoning": {"effort": "low"},
        "max_output_tokens": 500,
        "truncation": {
            "type": "retention_ratio",
            "retention_ratio": 0.8,
            "token_limits": {"post_instructions": 5000}
        }
    });
    let params = RealtimeSessionParams::from(full_session_config());
    assert_eq!(serde_json::to_value(&params).unwrap(), expected);
    assert_eq!(round_trip::<RealtimeSessionParams>(&expected), params);
}

#[test]
fn scalar_settings_keep_their_spelling() {
    round_trip::<RealtimeMaxOutputTokens>(&json!("inf"));
    round_trip::<RealtimeMaxOutputTokens>(&json!(12));
    assert_eq!(
        round_trip::<RealtimeVoice>(&json!({"id": "voice_1"})),
        RealtimeVoice::custom("voice_1")
    );
    assert_eq!(
        round_trip::<RealtimeVoice>(&json!("nova")),
        RealtimeVoice::Other("nova".into())
    );
    assert_eq!(
        round_trip::<RealtimeTruncation>(&json!("disabled")),
        RealtimeTruncation::Disabled
    );
    assert_eq!(
        round_trip::<RealtimeToolChoice>(&json!("required")),
        RealtimeToolChoice::Required
    );
    round_trip::<RealtimeToolChoice>(&json!({"type": "mcp", "server_label": "docs"}));
    round_trip::<RealtimeMcpApproval>(&json!({"always": {"read_only": false}}));
    round_trip::<RealtimeMcpAllowedTools>(&json!(["a", "b"]));
    round_trip::<RealtimeMcpAllowedTools>(&json!({"tool_names": ["a"]}));
    round_trip::<RealtimeAudioFormat>(&json!({"type": "audio/opus", "rate": 48000}));
    let vad: RealtimeTurnDetection = round_trip(
        &json!({"type": "server_vad", "threshold": 0.5, "idle_timeout_ms": null, "new": 1}),
    );
    assert!(matches!(vad, RealtimeTurnDetection::ServerVad(vad) if vad.extra["new"] == 1));
}

#[test]
fn sessions_of_every_type_decode() {
    let realtime: RealtimeSessionInfo = round_trip(&json!({
        "id": "sess_1", "object": "realtime.session", "expires_at": 1_756_310_470,
        "type": "realtime", "model": "gpt-realtime-2.1", "tool_choice": "auto",
        "audio": {"input": {"noise_reduction": null, "turn_detection": null}},
        "tracing": null, "newer_field": {"a": 1}
    }));
    let RealtimeSessionParams::Realtime(config) = realtime.config else {
        panic!("not a realtime session");
    };
    assert_eq!(config.extra["newer_field"]["a"], 1);
    assert!(!config.extra.contains_key("id"));

    let transcription: RealtimeSessionInfo = round_trip(&json!({
        "id": "sess_2", "object": "realtime.transcription_session", "type": "transcription",
        "audio": {"input": {"transcription": {"model": "gpt-live-transcribe"}}}
    }));
    assert!(matches!(
        transcription.config,
        RealtimeSessionParams::Transcription(_)
    ));

    let unknown: RealtimeSessionInfo =
        round_trip(&json!({"id": "sess_3", "type": "something_new", "x": [1]}));
    assert!(matches!(unknown.config, RealtimeSessionParams::Other(_)));
}

#[test]
fn items_of_every_type_round_trip() {
    let items = json!([
        {"type": "message", "id": "i1", "object": "realtime.item", "status": "completed",
         "role": "user", "content": [
            {"type": "input_text", "text": "hi"},
            {"type": "input_audio", "transcript": "hello"},
            {"type": "input_image", "image_url": "data:image/png;base64,AA==", "detail": "auto"}]},
        {"type": "message", "role": "assistant", "content": [
            {"type": "output_text", "text": "a"}, {"type": "output_audio", "transcript": "b"}]},
        {"type": "function_call", "id": "i2", "call_id": "c1", "name": "f", "arguments": "{}"},
        {"type": "function_call_output", "call_id": "c1", "output": "ok"},
        {"type": "mcp_list_tools", "id": "i3", "server_label": "docs",
         "tools": [{"name": "search", "input_schema": {"type": "object"}}]},
        {"type": "mcp_call", "id": "i4", "server_label": "docs", "name": "search",
         "arguments": "{}", "error": {"type": "http_error", "code": 502, "message": "bad"}},
        {"type": "mcp_approval_request", "id": "i5", "server_label": "docs", "name": "search",
         "arguments": "{}"},
        {"type": "mcp_approval_response", "id": "i6", "approval_request_id": "i5", "approve": true},
        {"type": "item_reference", "id": "i1"},
        {"type": "brand_new", "id": "i7"}
    ]);
    let items: Vec<RealtimeItem> = round_trip(&items);
    assert!(matches!(items[9], RealtimeItem::Other(_)));
    assert_eq!(items[9].id(), Some("i7"));
    assert!(
        items[..9]
            .iter()
            .all(|item| !matches!(item, RealtimeItem::Other(_)))
    );
}

/// Check how client events are written
fn assert_written<const N: usize>(cases: [(RealtimeClientEvent, Value); N]) {
    for (event, expected) in cases {
        assert_eq!(serde_json::to_value(event).unwrap(), expected);
    }
}

#[test]
fn session_and_audio_events_match_the_published_shape() {
    assert_written([
        (
            RealtimeClientEvent::update_session(
                RealtimeSessionConfig::new().with_instructions("x"),
            ),
            json!({"type": "session.update", "session": {"type": "realtime", "instructions": "x"}}),
        ),
        (
            RealtimeClientEvent::append_audio([0_u8, 1]),
            json!({"type": "input_audio_buffer.append", "audio": "AAE="}),
        ),
        (
            RealtimeClientEvent::InputAudioBufferCommit,
            json!({"type": "input_audio_buffer.commit"}),
        ),
        (
            RealtimeClientEvent::InputAudioBufferClear,
            json!({"type": "input_audio_buffer.clear"}),
        ),
        (
            RealtimeClientEvent::OutputAudioBufferClear,
            json!({"type": "output_audio_buffer.clear"}),
        ),
    ]);
}

#[test]
fn item_events_match_the_published_shape() {
    assert_written([
        (
            RealtimeClientEvent::create_item(RealtimeItem::user_text("hi")),
            json!({"type": "conversation.item.create", "item": {"type": "message", "role": "user",
                "content": [{"type": "input_text", "text": "hi"}]}}),
        ),
        (
            RealtimeClientEvent::ConversationItemRetrieve {
                item_id: "i".into(),
            },
            json!({"type": "conversation.item.retrieve", "item_id": "i"}),
        ),
        (
            RealtimeClientEvent::ConversationItemTruncate {
                item_id: "i".into(),
                content_index: 0,
                audio_end_ms: 1500,
            },
            json!({"type": "conversation.item.truncate", "item_id": "i", "content_index": 0,
                "audio_end_ms": 1500}),
        ),
        (
            RealtimeClientEvent::ConversationItemDelete {
                item_id: "i".into(),
            },
            json!({"type": "conversation.item.delete", "item_id": "i"}),
        ),
    ]);
}

#[test]
fn response_events_match_the_published_shape() {
    assert_written([
        (
            RealtimeClientEvent::create_response(),
            json!({"type": "response.create"}),
        ),
        (
            RealtimeClientEvent::create_response_with(
                RealtimeResponseParams::new()
                    .with_conversation("none")
                    .with_output_modalities([RealtimeModality::Text])
                    .with_input([RealtimeItem::ItemReference { id: "i".into() }]),
            ),
            json!({"type": "response.create", "response": {"conversation": "none",
                "output_modalities": ["text"], "input": [{"type": "item_reference", "id": "i"}]}}),
        ),
        (
            RealtimeClientEvent::ResponseCancel { response_id: None },
            json!({"type": "response.cancel"}),
        ),
        (
            RealtimeClientEvent::Other(json!({"type": "future.event"}).into()),
            json!({"type": "future.event"}),
        ),
    ]);
}

/// A sample of every GA server event, with the required fields of the published schema
fn server_events() -> Vec<Value> {
    let samples = include_str!("../../../test_data/realtime_server_events.json");
    serde_json::from_str(samples).unwrap()
}

#[test]
fn every_server_event_has_a_variant() {
    let events = server_events();
    // The number of members of `RealtimeServerEvent` in the API description 2.3.0
    assert_eq!(events.len(), 46);
    for event in events {
        let kind = event["type"].clone();
        let decoded = RealtimeServerEvent::try_from(event)
            .unwrap_or_else(|error| panic!("{kind} doesn't decode: {error}"));
        assert!(
            !matches!(decoded, RealtimeServerEvent::Unknown(_)),
            "{kind} has no variant"
        );
    }
}

#[test]
fn unknown_server_events_keep_their_json() {
    let event = json!({"type": "brand.new", "a": 1});
    let decoded = RealtimeServerEvent::try_from(event.clone()).unwrap();
    let RealtimeServerEvent::Unknown(json) = &decoded else {
        panic!("{decoded:?}");
    };
    assert_eq!(*json, event);
}

#[test]
fn audio_deltas_decode() {
    let RealtimeServerEvent::ResponseOutputAudioDelta(delta) = RealtimeServerEvent::try_from(
        json!({"type": "response.output_audio.delta", "event_id": "e", "response_id": "r",
            "item_id": "i", "output_index": 0, "content_index": 0, "delta": "AAE="}),
    )
    .unwrap() else {
        panic!("wrong variant");
    };
    assert_eq!(delta.audio().unwrap(), [0, 1]);
    let broken = RealtimeDelta {
        delta: "?".into(),
        ..delta
    };
    assert!(matches!(broken.audio(), Err(OpenAIError::ParseError(_))));
}

#[test]
fn a_failed_response_tells_why() {
    let failed: RealtimeResponse = serde_json::from_value(json!({
        "status": "failed",
        "status_details": {"type": "failed", "error": {"code": "server_error", "message": "boom"}}
    }))
    .unwrap();
    assert_eq!(failed.failure().unwrap(), "failed: server_error: boom");
    let done: RealtimeResponse = serde_json::from_value(json!({"status": "completed"})).unwrap();
    assert_eq!(done.failure(), None);
}

#[test]
fn translation_events_match_the_published_shape() {
    let update = RealtimeTranslationClientEvent::update_session(
        RealtimeTranslationConfig::new()
            .with_language("es")
            .with_source_transcription("gpt-realtime-whisper"),
    );
    assert_eq!(
        serde_json::to_value(update).unwrap(),
        json!({"type": "session.update", "session": {"audio": {
            "input": {"transcription": {"model": "gpt-realtime-whisper"}},
            "output": {"language": "es"}}}})
    );
    assert_eq!(
        serde_json::to_value(RealtimeTranslationClientEvent::SessionClose).unwrap(),
        json!({"type": "session.close"})
    );
    let session = json!({"id": "s", "type": "translation", "expires_at": 1,
        "model": "gpt-realtime-translate", "audio": {"output": {"language": "es"}}});
    for event in [
        json!({"type": "session.created", "event_id": "e", "session": session}),
        json!({"type": "session.updated", "event_id": "e", "session": session}),
        json!({"type": "session.closed", "event_id": "e"}),
        json!({"type": "session.input_transcript.delta", "event_id": "e", "delta": "a"}),
        json!({"type": "session.output_transcript.delta", "event_id": "e", "delta": "a",
            "elapsed_ms": null}),
        json!({"type": "session.output_audio.delta", "event_id": "e", "delta": "AAE=",
            "sample_rate": 24000, "channels": 1, "format": "pcm16", "elapsed_ms": 200}),
        json!({"type": "error", "event_id": "e", "error": {"type": "x", "message": "bad"}}),
    ] {
        let decoded = RealtimeTranslationServerEvent::try_from(event).unwrap();
        assert!(!matches!(
            decoded,
            RealtimeTranslationServerEvent::Unknown(_)
        ));
    }
}

#[test]
fn a_failed_transcription_needs_no_message() {
    let event = json!({"type": "conversation.item.input_audio_transcription.failed",
        "event_id": "e", "item_id": "i", "content_index": 0,
        "error": {"type": "transcription_error", "code": "audio_unintelligible"}});
    let RealtimeServerEvent::InputAudioTranscriptionFailed(event) =
        RealtimeServerEvent::try_from(event).unwrap()
    else {
        panic!("another event");
    };
    assert_eq!(
        event.error.to_string(),
        "transcription_error (audio_unintelligible)"
    );
}

#[test]
fn client_secrets_stay_out_of_debug_output() {
    let secret = json!({"value": "ek_hidden", "expires_at": 1, "session": {"type": "realtime"}});
    let secret: RealtimeClientSecretResponse = round_trip(&secret);
    let older = json!({"client_secret": {"value": "ek_hidden", "expires_at": 1}});
    let session: RealtimeSessionResponse = round_trip(&older);
    let transcription: RealtimeTranscriptionSessionResponse = round_trip(&older);
    let debug = format!("{secret:?} {session:?} {transcription:?}");
    assert!(!debug.contains("hidden"));
    assert!(debug.contains("expires_at: 1"));
}

#[test]
fn a_default_expiration_has_its_anchor() {
    let expiration = ClientSecretExpiration {
        seconds: Some(600),
        ..Default::default()
    };
    assert_eq!(expiration, ClientSecretExpiration::seconds(600));
}
