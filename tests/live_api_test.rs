//! Live API: exact requests, and the documented sample of every event

#![allow(clippy::pedantic, clippy::nursery)]

use httpmock::prelude::*;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::models::decisions::{DecisionInputItem, DecisionKind};
use openai_rust_sdk::models::live::*;
use openai_rust_sdk::{LiveApi, OpenAIError};
use serde_json::{Value, json};

fn api(server: &MockServer) -> LiveApi {
    LiveApi::new_with_base_url("test-key", &server.base_url()).unwrap()
}

#[tokio::test]
async fn webrtc_sessions_exchange_sdp() {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/live/sessions")
                .json_body(json!({
                    "session": {
                        "model": "gpt-live-1.2",
                        "instructions": "Be concise. Ask for clarification when needed."
                    },
                    "transport": {"type": "webrtc", "sdp": "<SDP offer>"}
                }));
            then.status(201).json_body(json!({
                "session": {"id": "live_123"},
                "transport": {"type": "webrtc", "sdp": "<SDP answer>"}
            }));
        })
        .await;

    let session = LiveSessionConfig::new("gpt-live-1.2")
        .with_instructions("Be concise. Ask for clarification when needed.");
    let transport = LiveTransport::webrtc("<SDP offer>");
    let created = api(&server)
        .create_session(&session, &transport)
        .await
        .unwrap();

    mock.assert_async().await;
    assert_eq!(created.session.id, "live_123");
    assert!(
        matches!(created.transport, LiveTransportAnswer::Webrtc { sdp } if sdp == "<SDP answer>")
    );
}

#[tokio::test]
async fn phone_calls_send_the_trunk_and_hide_its_password() {
    let password = format!("p{}", std::process::id());
    let server = MockServer::start_async().await;
    let mock =
        server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/live/sessions").json_body(json!({
                "session": {
                    "model": "gpt-live-1.2",
                    "instructions": "Help the user schedule an appointment.",
                    "audio": {"output": {"voice": "marin"}},
                    "delegation": {"type": "client"}
                },
                "transport": {
                    "type": "sip",
                    "destination": "+14155550123",
                    "trunk": {
                        "provider_url": "sips:sip.example.com:5061",
                        "auth": {"type": "digest", "username": "user", "password": password},
                        "caller_number": "+14155550100"
                    }
                }
            }));
                then.status(201).json_body(json!({
                    "session": {"id": "live_123"}, "transport": {"type": "sip"}
                }));
            })
            .await;

    let session = LiveSessionConfig::new("gpt-live-1.2")
        .with_instructions("Help the user schedule an appointment.")
        .with_audio(LiveAudio::new().with_output(LiveAudioOutput::new().with_voice("marin")))
        .with_delegation(LiveDelegation::Client(LiveClientDelegation::new()));
    let trunk = LiveSipTrunk::new(
        "sips:sip.example.com:5061",
        LiveSipTrunkAuth::digest("user", password.as_str()),
        "+14155550100",
    );
    let transport = LiveTransport::sip("+14155550123", trunk);
    assert!(!format!("{transport:?}").contains(&password));
    let created = api(&server)
        .create_session(&session, &transport)
        .await
        .unwrap();

    mock.assert_async().await;
    assert!(matches!(created.transport, LiveTransportAnswer::Sip));
}

#[tokio::test]
async fn control_calls_accept_empty_answers() {
    let server = MockServer::start_async().await;
    let mut mocks = Vec::new();
    for (action, body) in [
        (
            "accept",
            json!({"session": {"type": "live", "model": "gpt-live-1.2"}}),
        ),
        ("reject", json!({"status_code": 486})),
        ("refer", json!({"target_uri": "tel:+14155550123"})),
    ] {
        mocks.push(
            server
                .mock_async(|when, then| {
                    when.method(POST)
                        .path(format!("/v1/live/sessions/live_1/{action}"))
                        .json_body(body);
                    then.status(200);
                })
                .await,
        );
    }
    mocks.push(
        server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/live/sessions/live_1/hangup");
                then.status(200);
            })
            .await,
    );

    let api = api(&server);
    let session = LiveSessionConfig::new("gpt-live-1.2");
    api.accept_session("live_1", &session).await.unwrap();
    api.reject_session("live_1", 486).await.unwrap();
    api.refer_session("live_1", "tel:+14155550123")
        .await
        .unwrap();
    api.hangup_session("live_1").await.unwrap();
    for mock in mocks {
        mock.assert_async().await;
    }
    assert!(api.hangup_session("").await.is_err());
    assert!(api.hangup_session("..").await.is_err());
}

#[tokio::test]
async fn refused_calls_return_the_api_error() {
    let server = MockServer::start_async().await;
    let refused = json!({"error": {
        "message": "Session not found", "type": "invalid_request_error", "code": "not_found"
    }});
    server
        .mock_async(|when, then| {
            // An ID can't lead to another endpoint.
            when.method(POST)
                .path("/v1/live/sessions/a%2F..%2Fb/hangup");
            then.status(404).json_body(refused.clone());
        })
        .await;
    server
        .mock_async(|when, then| {
            when.method(GET).path("/v1/live/sessions/live_1/content");
            then.status(404).json_body(refused.clone());
        })
        .await;

    let api = api(&server);
    for error in [
        api.hangup_session("a/../b").await.unwrap_err(),
        api.download_recording("live_1").await.unwrap_err(),
    ] {
        let OpenAIError::Api {
            status_code,
            message,
        } = error
        else {
            panic!("{error:?}");
        };
        assert_eq!(status_code, 404);
        assert!(message.contains("Session not found"));
    }
}

#[tokio::test]
async fn stored_sessions_can_be_forked_and_downloaded() {
    let server = MockServer::start_async().await;
    let fork = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/live/sessions/live_123/fork")
                .json_body(json!({
                    "session": {}, "transport": {"type": "webrtc", "sdp": "<SDP offer>"}
                }));
            then.status(201).json_body(json!({
                "session": {"id": "live_456"},
                "transport": {"type": "webrtc", "sdp": "<SDP answer>"}
            }));
        })
        .await;
    let recording = server
        .mock_async(|when, then| {
            when.method(GET).path("/v1/live/sessions/live_123/content");
            then.status(200)
                .header("content-type", "audio/wav")
                .body("RIFF");
        })
        .await;

    let api = api(&server);
    let forked = api
        .fork_session("live_123", &LiveForkConfig::new(), "<SDP offer>")
        .await
        .unwrap();
    assert_eq!(forked.session.id, "live_456");
    assert_eq!(api.download_recording("live_123").await.unwrap(), b"RIFF");
    fork.assert_async().await;
    recording.assert_async().await;
}

/// OpenAI's own example of every server event.
fn server_events() -> Vec<Value> {
    vec![
        json!({"type": "session.started", "event_id": "evt_started_001", "client_event_id": "evt_start_001", "session": {"id": "live_abc123", "model": "gpt-live-1.2", "status": "active", "expires_at": 1788555600, "instructions": "Help the caller plan a restaurant reservation. Confirm details before booking.", "speech_eagerness": "medium", "input": [], "audio": {"format": {"type": "audio/pcm", "rate": 24000}, "output": {"voice": "marin"}}, "delegation": {"type": "client"}}}),
        json!({"type": "session.updated", "event_id": "evt_updated_001", "client_event_id": "evt_update_001", "session": {"id": "live_def456", "model": "gpt-live-1.2", "status": "active", "expires_at": 1788555600, "instructions": "Help the caller plan a restaurant reservation. Confirm details before booking.", "speech_eagerness": "medium", "input": [], "audio": {"format": {"type": "audio/pcm", "rate": 24000}, "output": {"voice": "marin"}}, "delegation": {"type": "responses", "responses": {"model": "gpt-6.3-astra", "instructions": "Check restaurant availability. Ask before confirming a booking.", "max_output_tokens": 1024, "tools": []}}}}),
        json!({"type": "session.resumed", "event_id": "evt_resumed_001"}),
        json!({"type": "session.paused", "event_id": "evt_paused_001"}),
        json!({"type": "session.input_audio.muted", "event_id": "evt_muted_001", "client_event_id": "evt_mute_001"}),
        json!({"type": "session.input_audio.unmuted", "event_id": "evt_unmuted_001", "client_event_id": "evt_unmute_001"}),
        json!({"type": "session.output_audio.fixture.playing", "event_id": "evt_playing_001", "client_event_id": "evt_play_001"}),
        json!({"type": "session.output_audio.fixture.played", "event_id": "evt_played_001", "client_event_id": "evt_play_001"}),
        json!({"type": "session.instructions.appended", "event_id": "evt_instructions_002", "client_event_id": "evt_instructions_001", "start_ms": 1200, "end_ms": 1400}),
        json!({"type": "session.thinking.appended", "event_id": "evt_thinking_002", "client_event_id": "evt_thinking_001", "start_ms": 4600, "end_ms": 4800}),
        json!({"type": "session.commentary.appended", "event_id": "evt_commentary_002", "client_event_id": "evt_commentary_001", "start_ms": 5200, "end_ms": 5400}),
        json!({"type": "session.input_audio.append", "audio": "AACAAIAAAIAAAP9/AIAAgA=="}),
        json!({"type": "session.output_audio.delta", "delta": "AACAAIAAAIAAAP9/AIAAgA==", "start_ms": 1000, "end_ms": 1200}),
        json!({"type": "session.input_transcript.delta", "event_id": "evt_input_transcript_001", "delta": "A table for two at seven, please.", "start_ms": 1600, "end_ms": 3400}),
        json!({"type": "session.output_transcript.delta", "event_id": "evt_output_transcript_001", "delta": "Would you like me to reserve that table?", "start_ms": 5400, "end_ms": 7200}),
        json!({"type": "session.delegation.created", "event_id": "evt_delegation_001", "offset_ms": 3600, "delegation": {"id": "del_abc123", "type": "delegation", "target": "client"}}),
        json!({"type": "session.delegation.video.delta", "event_id": "evt_video_001", "delegation_id": "del_abc123", "frame_index": 0, "offset_ms": 3400, "mime_type": "image/jpeg", "chunk_index": 0, "chunk_count": 1, "delta": "/9j/2Q=="}),
        json!({"type": "decision.event", "event_id": "evt_decision_1", "delegation_id": "del_abc123", "trigger_id": null, "source_event_type": null, "source_event_id": null, "event": {"type": "decision.completed", "decision": {"model": "gpt-6-luna", "answers": [{"type": "predicate", "name": "damaged", "probability": 0.95}], "usage": {"input_tokens": 42, "input_tokens_details": {"cached_tokens": 0, "cache_write_tokens": 0}, "output_tokens": 0, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 42}}}}),
        json!({"type": "decision.item.created", "event_id": "evt_item_1", "client_event_id": "browser_1", "item": {"id": "msg_browser_1", "type": "message", "role": "user", "content": [{"type": "input_text", "text": "Wikipedia is open."}]}}),
        json!({"type": "decision.item.deleted", "event_id": "evt_item_deleted_1", "client_event_id": "remove_browser_1", "item_id": "msg_browser_1"}),
        json!({"type": "response.event", "event_id": "evt_response_002", "delegation_id": "del_responses123", "event": {"type": "response.output_text.delta", "item_id": "msg_abc123", "output_index": 0, "content_index": 0, "delta": "An outdoor table is available at 7 PM.", "sequence_number": 3, "logprobs": []}}),
        json!({"type": "session.usage.updated", "event_id": "evt_usage_001", "usage": {"seconds": 32}, "context_window": {"usage_ratio": 0.12}}),
        json!({"type": "session.closed", "event_id": "evt_closed_001", "client_event_id": "evt_close_001", "reason": "close_requested", "session": {"id": "live_abc123", "model": "gpt-live-1.2", "status": "active", "expires_at": 1788555600, "instructions": "Help the caller plan a restaurant reservation. Confirm details before booking.", "speech_eagerness": "medium", "input": [], "audio": {"format": {"type": "audio/pcm", "rate": 24000}, "output": {"voice": "marin"}}, "delegation": {"type": "client"}}, "usage": {"seconds": 45}}),
        json!({"type": "error", "event_id": "evt_error_001", "error": {"type": "invalid_request_error", "code": "unknown_parameter", "message": "Unknown parameter: 'session.voice'.", "param": "session.voice", "client_event_id": "evt_invalid_001"}}),
        json!({"type": "info", "event_id": "evt_info_001", "code": "data_channel_permissions", "message": "The frontend data channel is configured with restricted event permissions."}),
        json!({"type": "transport.dtmf.received", "event_id": "event_dtmf_1", "event": "5"}),
        json!({"type": "transport.dtmf.sent", "event_id": "event_dtmf_2", "event": "#"}),
        json!({"type": "transport.ringing", "event_id": "event_call_1", "session_id": "live_u0_123"}),
        json!({"type": "transport.answered", "event_id": "event_call_2", "session_id": "live_u0_123"}),
        json!({"type": "transport.failed", "event_id": "event_call_4", "session_id": "live_u0_123", "error": {"type": "call_error", "code": "provider_invite_failed", "message": "provider rejected the call", "param": ""}}),
    ]
}

#[test]
fn every_documented_server_event_is_typed_and_loses_nothing() {
    for wire in server_events() {
        let event: LiveServerEvent = serde_json::from_value(wire.clone()).unwrap();
        let debug = format!("{event:?}");
        assert!(!debug.contains("Other("), "{debug}");
        // Nothing documented is left to the untyped rest.
        assert!(!debug.contains("extra: {\""), "{debug}");
        let mut expected = wire;
        // An absent field stands for null.
        expected
            .as_object_mut()
            .unwrap()
            .retain(|_, value| !value.is_null());
        assert_eq!(serde_json::to_value(&event).unwrap(), expected);
    }
}

#[test]
fn unknown_server_events_and_fields_are_kept() {
    let wire = json!({"type": "session.future", "x": 1});
    let event: LiveServerEvent = serde_json::from_value(wire.clone()).unwrap();
    assert!(matches!(&event, LiveServerEvent::Other(raw) if *raw == wire));

    let wire = json!({"type": "session.paused", "event_id": "evt_1", "reason": "idle"});
    let LiveServerEvent::SessionPaused(event) = serde_json::from_value(wire).unwrap() else {
        panic!("wrong variant");
    };
    assert_eq!(event.extra["reason"], "idle");
}

#[test]
fn nested_responses_events_can_be_read() {
    let wire = server_events()
        .into_iter()
        .find(|event| event["type"] == "response.event")
        .unwrap();
    let LiveServerEvent::ResponseEvent(event) = serde_json::from_value(wire).unwrap() else {
        panic!("wrong variant");
    };
    let nested = event.response().unwrap();
    assert_eq!(nested.event_type, "response.output_text.delta");
}

#[test]
fn client_events_have_the_documented_shape() {
    let settings = LiveResponsesSettingsUpdate::new()
        .with_max_output_tokens(1024)
        .clear_instructions();
    let update = LiveSessionUpdate::new().with_delegation(LiveDelegationUpdate::Responses(
        Box::new(LiveResponsesDelegationUpdate::new().with_responses(settings)),
    ));
    for (event, wire) in [
        (
            LiveClientEvent::start(LiveSessionConfig::new("gpt-live-1.2")),
            json!({"type": "session.start", "session": {"model": "gpt-live-1.2"}}),
        ),
        (
            LiveClientEvent::start_fork(LiveForkConfig::new()),
            json!({"type": "session.start", "session": {}}),
        ),
        (
            LiveClientEvent::update(update),
            json!({
                "type": "session.update",
                "session": {"delegation": {
                    "type": "responses",
                    "responses": {"instructions": null, "max_output_tokens": 1024}
                }}
            }),
        ),
        (
            LiveClientEvent::audio(&[0, 0, 0, 0]),
            json!({"type": "session.input_audio.append", "audio": "AAAAAA=="}),
        ),
        (
            LiveClientEvent::InstructionsAppend(
                LiveContextAppend::session("The caller prefers outdoor seating.")
                    .with_event_id("evt_instructions_001"),
            ),
            json!({
                "type": "session.instructions.append", "event_id": "evt_instructions_001",
                "delegation_id": null, "content": "The caller prefers outdoor seating."
            }),
        ),
        (
            LiveClientEvent::CommentaryAppend(LiveContextAppend::delegation("del_1", "Found it.")),
            json!({
                "type": "session.commentary.append", "delegation_id": "del_1",
                "content": "Found it."
            }),
        ),
        (
            LiveClientEvent::DecisionItemCreate {
                event_id: Some("browser_1".to_string()),
                item: LiveDecisionItem::from(DecisionInputItem::message(
                    "user",
                    "Wikipedia is open.",
                ))
                .with_id("msg_browser_1"),
            },
            json!({
                "type": "decision.item.create", "event_id": "browser_1",
                "item": {
                    "id": "msg_browser_1", "type": "message", "role": "user",
                    "content": "Wikipedia is open."
                }
            }),
        ),
        (
            LiveClientEvent::function_output("call_1", "7 PM"),
            json!({
                "type": "response.item.create",
                "item": {"type": "function_call_output", "call_id": "call_1", "output": "7 PM"}
            }),
        ),
        (
            LiveClientEvent::DtmfSend {
                event_id: None,
                event: "#".to_string(),
            },
            json!({"type": "transport.dtmf.send", "event": "#"}),
        ),
        (LiveClientEvent::close(), json!({"type": "session.close"})),
    ] {
        assert_eq!(serde_json::to_value(&event).unwrap(), wire);
    }
}

#[test]
fn session_settings_have_the_documented_shape() {
    let wire = json!({
        "model": "gpt-live-1.2",
        "speech_eagerness": "high",
        "input": [
            {"type": "message", "role": "developer", "content": [
                {"type": "input_text", "text": "The caller is a member."}
            ]}
        ],
        "delegation": {
            "type": "responses",
            "acknowledgement_delay_ms": 300,
            "responses": {
                "model": "gpt-6.2-sol",
                "include_input_audio": true,
                "tools": [
                    {"type": "function", "name": "book", "parameters": {"type": "object"}},
                    {"type": "web_search"},
                    {
                        "type": "mcp", "server_label": "crm", "server_url": "https://example.com/mcp",
                        "allowed_tools": ["find"], "require_approval": "never"
                    },
                    {"type": "future_tool", "level": 3}
                ],
                "tool_choice": {"type": "allowed_tools", "mode": "auto", "tools": [
                    {"type": "function", "name": "book"}
                ]}
            }
        },
        "triggers": [{
            "type": "decisions", "event_type": "session.input_transcript.delta",
            "decisions": {"questions": [
                {"type": "predicate", "name": "angry", "instructions": "Is the caller angry?"}
            ]}
        }],
        "client": {"data_channel": {
            "allowed_client_events": ["session.input_audio.mute"], "allowed_server_events": "all"
        }},
        "wake_policy": {"type": "speech", "vad_threshold": 0.5},
        "store": true
    });
    let session: LiveSessionConfig = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&session).unwrap(), wire);
    let Some(LiveDelegation::Responses(delegation)) = &session.delegation else {
        panic!("{session:?}");
    };
    let tools = delegation.responses.tools.as_deref().unwrap();
    assert!(matches!(tools[1], LiveTool::WebSearch));
    assert!(matches!(&tools[3], LiveTool::Other(raw) if raw["level"] == 3));
    let triggers = session.triggers.as_deref().unwrap();
    assert!(matches!(
        triggers[0].decisions.questions[0].kind,
        DecisionKind::Predicate
    ));
}

#[test]
fn a_tool_with_settings_this_sdk_does_not_know_keeps_them() {
    let wire = json!({"type": "web_search", "search_context_size": "low"});
    let tool: LiveTool = serde_json::from_value(wire.clone()).unwrap();
    assert!(matches!(&tool, LiveTool::Other(_)));
    assert_eq!(serde_json::to_value(&tool).unwrap(), wire);
    let bare = serde_json::to_value(LiveTool::WebSearch).unwrap();
    assert_eq!(bare, json!({"type": "web_search"}));
}

#[path = "support/ws.rs"]
mod ws;

fn live(url: String) -> LiveApi {
    LiveApi::new_with_base_url("test-key".to_string(), url).unwrap()
}

#[tokio::test]
async fn sessions_run_over_a_websocket() {
    let (url, server) = ws::serve(|mut peer| async move {
        let start = peer.receive().await;
        peer.send(json!({"type": "error", "event_id": "event_1", "error": {
            "type": "invalid_request_error", "code": null, "message": "no", "param": null
        }}))
        .await;
        (peer.uri, peer.headers["authorization"].clone(), start)
    })
    .await;

    let mut session = live(url)
        .connect(LiveSessionConfig::new("gpt-live-1.2"))
        .await
        .unwrap();
    let event = session.next().await.unwrap().unwrap();
    assert!(matches!(event, LiveServerEvent::Error(_)), "{event:?}");

    let (uri, authorization, start) = server.await.unwrap();
    assert_eq!(uri, "/v1/live/sessions");
    assert_eq!(authorization, "Bearer test-key");
    assert_eq!(start["type"], "session.start");
    assert_eq!(start["session"]["model"], "gpt-live-1.2");
}

#[tokio::test]
async fn forks_and_running_sessions_have_their_own_sockets() {
    let (url, server) = ws::serve(|mut peer| async move {
        let start = peer.receive().await;
        (peer.uri, start["type"].clone())
    })
    .await;
    let session = live(url)
        .connect_fork("live_1", LiveForkConfig::default())
        .await
        .unwrap();
    let (uri, first) = server.await.unwrap();
    assert_eq!(uri, "/v1/live/sessions/live_1/fork");
    assert_eq!(first, "session.start");
    drop(session);

    let (url, server) = ws::serve(|mut peer| async move {
        peer.send(json!({"type": "session.future", "event_id": "event_2"}))
            .await;
        peer.uri
    })
    .await;
    let mut session = live(url).attach("live_1").await.unwrap();
    let event = session.next().await.unwrap().unwrap();
    assert!(matches!(event, LiveServerEvent::Other(_)), "{event:?}");
    assert_eq!(server.await.unwrap(), "/v1/live/sessions/live_1/attach");
}

#[tokio::test]
async fn sessions_and_transfers_are_never_repeated() {
    use openai_rust_sdk::api::base::{HttpClient, RetryPolicy};
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(POST);
        then.status(503);
    });
    let http = HttpClient::builder("test-key")
        .base_url(server.base_url())
        .retry(RetryPolicy::with_max_retries(3))
        .build()
        .unwrap();
    let api = LiveApi::from_http_client(http);
    let error = api
        .create_session(
            &LiveSessionConfig::new("gpt-live-1.2"),
            &LiveTransport::webrtc("v=0"),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, OpenAIError::ApiError { status: 503, .. }));
    mock.assert_calls(1);
    let overrides = LiveForkConfig::new();
    assert!(api.fork_session("live_1", &overrides, "v=0").await.is_err());
    mock.assert_calls(2);
    assert!(api.refer_session("live_1", "tel:+1").await.is_err());
    mock.assert_calls(3);
}

#[test]
fn mcp_credentials_stay_out_of_debug_output() {
    let headers = [("X-Api-Key".to_string(), "hidden".into())].into();
    let tool = LiveMcpTool::new()
        .with_authorization("hidden")
        .with_headers(headers);
    assert_eq!(
        serde_json::to_value(&tool).unwrap(),
        json!({"authorization": "hidden", "headers": {"X-Api-Key": "hidden"}})
    );
    assert!(!format!("{tool:?}").contains("hidden"));
}
