//! Wire format of the Realtime models

use super::*;
use crate::error::OpenAIError;
use serde_json::{Value, json};

fn round_trip<T: serde::Serialize + serde::de::DeserializeOwned>(value: &Value) -> T {
    let decoded: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(&serde_json::to_value(&decoded).unwrap(), value);
    decoded
}

#[test]
fn session_config_matches_the_published_shape() {
    let config = RealtimeSessionConfig::new()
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
        ));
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
    let params = RealtimeSessionParams::from(config);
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

#[test]
fn client_events_match_the_published_shape() {
    let cases = [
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
            RealtimeClientEvent::Other(json!({"type": "future.event"})),
            json!({"type": "future.event"}),
        ),
    ];
    for (event, expected) in cases {
        assert_eq!(serde_json::to_value(event).unwrap(), expected);
    }
}

/// A sample of every GA server event, with the required fields of the published schema
fn server_events() -> Vec<Value> {
    let item = json!({"type": "message", "role": "assistant", "content": []});
    let response = json!({"id": "resp_1", "object": "realtime.response", "status": "completed",
        "output": [], "usage": {"total_tokens": 3, "input_token_details": {"cached_tokens": 0}}});
    let session = json!({"type": "realtime", "id": "sess_1", "object": "realtime.session"});
    let at =
        json!({"response_id": "resp_1", "item_id": "i", "output_index": 0, "content_index": 0});
    let with = |mut base: Value, kind: &str, fields: Value| {
        for (key, value) in fields.as_object().unwrap() {
            base[key] = value.clone();
        }
        base["type"] = kind.into();
        base["event_id"] = "event_1".into();
        base
    };
    let empty = || json!({});
    let mut events = vec![
        with(
            empty(),
            "error",
            json!({"error": {"type": "invalid_request_error", "code": null,
            "message": "bad", "param": null, "event_id": "mine"}}),
        ),
        with(
            empty(),
            "conversation.created",
            json!({"conversation": {"id": "conv_1"}}),
        ),
        with(
            empty(),
            "conversation.item.truncated",
            json!({"item_id": "i", "content_index": 0, "audio_end_ms": 1500}),
        ),
        with(
            empty(),
            "conversation.item.input_audio_transcription.delta",
            json!({"item_id": "i", "content_index": 0, "delta": "x", "logprobs": null}),
        ),
        with(
            empty(),
            "conversation.item.input_audio_transcription.segment",
            json!({"item_id": "i", "content_index": 0, "text": "x", "id": "s", "speaker": "A",
                "start": 0, "end": 1.5}),
        ),
        with(
            empty(),
            "conversation.item.input_audio_transcription.completed",
            json!({"item_id": "i", "content_index": 0, "transcript": "x",
                "usage": {"type": "duration", "seconds": 2},
                "logprobs": [{"token": "x", "logprob": -0.1, "bytes": [120]}]}),
        ),
        with(
            empty(),
            "conversation.item.input_audio_transcription.failed",
            json!({"item_id": "i", "content_index": 0, "error": {"message": "bad"}}),
        ),
        with(empty(), "input_audio_buffer.cleared", empty()),
        json!({"type": "input_audio_buffer.dtmf_event_received", "event": "9",
            "received_at": 1_763_605_109}),
        with(
            empty(),
            "input_audio_buffer.speech_started",
            json!({"audio_start_ms": 1, "item_id": "i"}),
        ),
        with(
            empty(),
            "input_audio_buffer.speech_stopped",
            json!({"audio_end_ms": 2, "item_id": "i"}),
        ),
        with(
            empty(),
            "input_audio_buffer.timeout_triggered",
            json!({"audio_start_ms": 1, "audio_end_ms": 2, "item_id": "i"}),
        ),
        with(
            at.clone(),
            "response.output_text.done",
            json!({"text": "x"}),
        ),
        with(
            at.clone(),
            "response.output_audio_transcript.done",
            json!({"transcript": "x"}),
        ),
        with(at.clone(), "response.output_audio.done", empty()),
        with(
            at.clone(),
            "response.function_call_arguments.delta",
            json!({"call_id": "c", "delta": "{"}),
        ),
        with(
            at.clone(),
            "response.function_call_arguments.done",
            json!({"call_id": "c", "name": "f", "arguments": "{}"}),
        ),
        with(
            at.clone(),
            "response.mcp_call_arguments.delta",
            json!({"delta": "{", "obfuscation": null}),
        ),
        with(
            at.clone(),
            "response.mcp_call_arguments.done",
            json!({"arguments": "{}"}),
        ),
        with(
            empty(),
            "rate_limits.updated",
            json!({"rate_limits": [
            {"name": "requests", "limit": 1000, "remaining": 999, "reset_seconds": 0.06}]}),
        ),
    ];
    let shared = [
        (
            json!({"session": session}),
            empty(),
            &["session.created", "session.updated"][..],
        ),
        (
            json!({"item": item}),
            json!({"previous_item_id": null}),
            &[
                "conversation.item.created",
                "conversation.item.added",
                "conversation.item.done",
                "conversation.item.retrieved",
            ][..],
        ),
        (
            json!({"item_id": "i"}),
            empty(),
            &[
                "conversation.item.deleted",
                "input_audio_buffer.committed",
                "mcp_list_tools.in_progress",
                "mcp_list_tools.completed",
                "mcp_list_tools.failed",
            ][..],
        ),
        (
            json!({"response_id": "resp_1"}),
            empty(),
            &[
                "output_audio_buffer.started",
                "output_audio_buffer.stopped",
                "output_audio_buffer.cleared",
            ][..],
        ),
        (
            json!({"response": response}),
            empty(),
            &["response.created", "response.done"][..],
        ),
        (
            json!({"response_id": "resp_1", "output_index": 0, "item": item}),
            empty(),
            &["response.output_item.added", "response.output_item.done"][..],
        ),
        (
            at.clone(),
            json!({"part": {"type": "audio", "transcript": "x"}}),
            &["response.content_part.added", "response.content_part.done"][..],
        ),
        (
            at,
            json!({"delta": "AAE="}),
            &[
                "response.output_text.delta",
                "response.output_audio_transcript.delta",
                "response.output_audio.delta",
            ][..],
        ),
        (
            json!({"item_id": "i", "output_index": 0}),
            empty(),
            &[
                "response.mcp_call.in_progress",
                "response.mcp_call.completed",
                "response.mcp_call.failed",
            ][..],
        ),
    ];
    for (base, fields, kinds) in shared {
        events.extend(
            kinds
                .iter()
                .map(|kind| with(base.clone(), kind, fields.clone())),
        );
    }
    events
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
    assert!(matches!(decoded, RealtimeServerEvent::Unknown(json) if json == event));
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
    assert!(!debug.contains("hidden"), "{debug}");
    assert!(debug.contains("expires_at: 1"), "{debug}");
}
