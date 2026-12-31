#![allow(clippy::pedantic, clippy::nursery)]
//! WebSocket mode of the Responses API, against a scripted server

#[path = "support/ws.rs"]
mod ws;

use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::responses_websocket::{
    BufferAudioFormat, ContentBuffer, ResponsesClientEvent, ResponsesCreate, ResponsesServerEvent,
    ResponsesSteerErrorCode, ResponsesSteerPendingReason, ResponsesWebSocketApi,
};
use openai_rust_sdk::{CreateResponseRequest, OpenAIError, ResponseStreamEvent};
use serde_json::json;

fn api(url: &str) -> ResponsesWebSocketApi {
    ResponsesWebSocketApi::new_with_base_url("test-key", url).unwrap()
}

#[tokio::test]
async fn a_response_streams_in_its_lane_and_is_steered() {
    let (url, server) = ws::serve(|mut peer| async move {
        let create = peer.receive().await;
        peer.send(
            json!({"type": "response.output_text.delta", "stream_id": "agent_1",
            "sequence_number": 1, "item_id": "msg_1", "output_index": 0, "content_index": 0,
            "delta": "Hel", "logprobs": []}),
        )
        .await;
        let steer = peer.receive().await;
        peer.send(
            json!({"type": "response.steer.accepted", "sequence_number": 2,
            "stream_id": "agent_1",
            "steer": {"id": "steer_1", "previous_response_id": "resp_1"}}),
        )
        .await;
        peer.send(json!({"type": "response.brand_new", "stream_id": "agent_1",
            "sequence_number": 3}))
            .await;
        (peer.uri, peer.headers, create, steer)
    })
    .await;

    let mut connection = api(&url).connect().await.unwrap();
    let mut request = CreateResponseRequest::new_text("gpt-6.3-astra", "Say hello.");
    request.stream = Some(true);
    let create = ResponsesCreate::new(&request)
        .unwrap()
        .with_stream_id("agent_1");
    connection.send(&create.into()).await.unwrap();

    let Some(Ok(ResponsesServerEvent::Response(event))) = connection.next().await else {
        panic!("no response event");
    };
    assert_eq!(event.stream_id.as_deref(), Some("agent_1"));
    assert_eq!(event.envelope.sequence_number, Some(1));
    assert!(!event.is_final());
    assert!(!matches!(
        event.envelope.event,
        ResponseStreamEvent::Unknown
    ));

    connection
        .send(&ResponsesClientEvent::steer("resp_1", "In French."))
        .await
        .unwrap();
    let Some(Ok(ResponsesServerEvent::SteerAccepted(accepted))) = connection.next().await else {
        panic!("not accepted");
    };
    assert_eq!(accepted.steer.id.as_deref(), Some("steer_1"));
    let Some(Ok(ResponsesServerEvent::Response(event))) = connection.next().await else {
        panic!("no unknown event");
    };
    assert_eq!(event.envelope.event_type, "response.brand_new");

    let (uri, headers, create, steer) = server.await.unwrap();
    assert_eq!(uri, "/v1/responses");
    assert_eq!(headers["authorization"], "Bearer test-key");
    assert_eq!(create["type"], "response.create");
    assert_eq!(create["stream_id"], "agent_1");
    assert_eq!(create["model"], "gpt-6.3-astra");
    assert_eq!(create["input"], "Say hello.");
    assert!(create.get("stream").is_none());
    assert_eq!(
        steer,
        json!({"type": "response.steer", "previous_response_id": "resp_1",
            "input": "In French."})
    );
}

#[tokio::test]
async fn a_failed_request_is_an_error_of_the_api() {
    let (url, server) = ws::serve(|mut peer| async move {
        peer.receive().await;
        peer.send(json!({"type": "error", "status": 400, "error": {
            "type": "invalid_request_error", "code": "previous_response_not_found",
            "message": "Previous response not found.", "param": "previous_response_id"}}))
            .await;
        peer.headers
    })
    .await;
    let mut connection = api(&url)
        .with_beta("responses_multi_agent=v1")
        .unwrap()
        .connect()
        .await
        .unwrap();
    let create = ResponsesCreate::from_json(json!({"previous_response_id": "resp_0"})).unwrap();
    connection.send(&create.into()).await.unwrap();
    let Some(Ok(ResponsesServerEvent::Error(event))) = connection.next().await else {
        panic!("no error");
    };
    assert_eq!(
        event.error.code.as_deref(),
        Some("previous_response_not_found")
    );
    assert!(matches!(
        OpenAIError::from(event),
        OpenAIError::Api {
            status_code: 400,
            ..
        }
    ));
    assert_eq!(
        server.await.unwrap()["openai-beta"],
        "responses_multi_agent=v1"
    );
}

#[test]
fn client_events_match_the_published_shape() {
    let buffer = ContentBuffer::new("clip").in_stream("agent_1");
    let cases = [
        (
            ResponsesCreate::from_json(json!({"model": "m", "input": "x", "background": false}))
                .unwrap()
                .with_generate(false)
                .into(),
            json!({"type": "response.create", "generate": false, "model": "m", "input": "x"}),
        ),
        (
            ResponsesClientEvent::create_buffer(buffer.clone(), BufferAudioFormat::pcm(16_000)),
            json!({"type": "content_part_buffer.create", "buffer_id": "clip",
                "stream_id": "agent_1", "content": {"type": "input_audio",
                    "format": {"type": "audio/pcm", "sample_rate": 16000}}}),
        ),
        (
            ResponsesClientEvent::append_buffer(ContentBuffer::new("clip"), [0, 1]),
            json!({"type": "content_part_buffer.append", "buffer_id": "clip", "data": "AAE="}),
        ),
        (
            ResponsesClientEvent::BufferDelete {
                buffer: ContentBuffer::new("clip"),
            },
            json!({"type": "content_part_buffer.delete", "buffer_id": "clip"}),
        ),
        (
            ResponsesClientEvent::Inject {
                response_id: "resp_1".into(),
                input: vec![json!({"type": "function_call_output"})],
            },
            json!({"type": "response.inject", "response_id": "resp_1",
                "input": [{"type": "function_call_output"}]}),
        ),
    ];
    for (event, expected) in cases {
        let event: ResponsesClientEvent = event;
        assert_eq!(serde_json::to_value(event).unwrap(), expected);
    }
    assert_eq!(
        buffer.reference(),
        json!({"type": "content_part_buffer_reference", "buffer_id": "clip"})
    );
    assert_eq!(
        serde_json::to_value(BufferAudioFormat::encoded("audio/wav")).unwrap(),
        json!({"type": "audio/wav"})
    );
}

#[test]
fn background_mode_is_refused() {
    let error = ResponsesCreate::from_json(json!({"background": true})).unwrap_err();
    assert!(matches!(error, OpenAIError::InvalidRequest(_)));
    assert!(ResponsesCreate::from_json(json!([])).is_err());
}

#[test]
fn a_flat_error_keeps_its_message_and_lane() {
    let flat = json!({"type": "error", "code": "server_error", "message": "boom",
        "param": null, "sequence_number": 3, "stream_id": "lane"});
    let mut empty = flat.clone();
    empty["error"] = json!(null);
    for event in [flat, empty] {
        let Ok(ResponsesServerEvent::Error(event)) = ResponsesServerEvent::try_from(event) else {
            panic!("no error event");
        };
        assert_eq!(event.error.message, "boom");
        assert_eq!(event.error.code.as_deref(), Some("server_error"));
        assert_eq!(event.stream_id.as_deref(), Some("lane"));
    }
}

#[test]
fn a_raw_create_event_sends_each_key_once() {
    let raw = json!({"type": "response.create", "model": "m", "stream_id": "lane",
        "generate": false});
    let mut create = ResponsesCreate::from_json(raw).unwrap();
    assert_eq!(create.stream_id.as_deref(), Some("lane"));
    assert_eq!(create.generate, Some(false));
    create.stream_id = Some("other".to_string());
    let sent = serde_json::to_string(&create).unwrap();
    assert_eq!(sent.matches("stream_id").count(), 1, "{sent}");
    assert_eq!(sent.matches("generate").count(), 1, "{sent}");
    assert!(!sent.contains("lane"), "{sent}");
    for wrong in [json!({"generate": "no"}), json!({"stream_id": 1})] {
        assert!(ResponsesCreate::from_json(wrong).is_err());
    }
}

#[test]
fn server_events_beyond_the_http_stream_decode() {
    let decode = |event| ResponsesServerEvent::try_from(event).unwrap();
    let ResponsesServerEvent::SteerPending(pending) = decode(
        json!({"type": "response.steer.pending", "sequence_number": 1,
        "steer": {"id": "s", "previous_response_id": "r"},
        "reason": "waiting_for_required_input",
        "required_input": [{"type": "function_call_output", "call_id": "c", "name": "f"}]}),
    ) else {
        panic!("wrong event");
    };
    assert_eq!(
        pending.reason,
        ResponsesSteerPendingReason::WaitingForRequiredInput
    );
    let ResponsesServerEvent::SteerFailed(failed) = decode(
        json!({"type": "response.steer.failed", "sequence_number": 1,
        "steer": {"previous_response_id": "r", "input": "x"},
        "error": {"type": "invalid_request_error", "code": "brand_new", "message": "no"}}),
    ) else {
        panic!("wrong event");
    };
    assert_eq!(
        failed.error.code,
        ResponsesSteerErrorCode::Other("brand_new".into())
    );
    assert_eq!(failed.steer.input, Some(json!("x")));
    assert!(matches!(
        decode(
            json!({"type": "content_part_buffer.created", "buffer_id": "b", "expires_at": 1,
            "content": {"type": "input_audio", "format": {"type": "audio/wav"}}})
        ),
        ResponsesServerEvent::BufferCreated(event) if event.expires_at == Some(1)
    ));
    assert!(matches!(
        decode(json!({"type": "content_part_buffer.appended", "buffer_id": "b", "expires_at": 1})),
        ResponsesServerEvent::BufferAppended(_)
    ));
    assert!(matches!(
        decode(json!({"type": "content_part_buffer.deleted", "buffer_id": "b"})),
        ResponsesServerEvent::BufferDeleted(_)
    ));
    assert!(matches!(
        decode(
            json!({"type": "response.inject.created", "response_id": "r",
            "sequence_number": 1})
        ),
        ResponsesServerEvent::InjectCreated(_)
    ));
    assert!(matches!(
        decode(
            json!({"type": "response.inject.failed", "response_id": "r", "sequence_number": 1,
            "input": [], "error": {"code": "response_not_found", "message": "no"}})
        ),
        ResponsesServerEvent::InjectFailed(_)
    ));
}
