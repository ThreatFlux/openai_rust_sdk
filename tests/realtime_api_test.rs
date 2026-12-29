#![allow(clippy::pedantic, clippy::nursery)]
//! Realtime API: HTTP endpoints, and sessions over a local WebSocket server

#[path = "support/ws.rs"]
mod ws;

use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::realtime::RealtimeApi;
use openai_rust_sdk::models::realtime::{
    RealtimeClientEvent, RealtimeClientSecretRequest, RealtimeItem, RealtimeResponseStatus,
    RealtimeServerEvent, RealtimeSessionConfig, RealtimeSessionParams, RealtimeSessionRequest,
    RealtimeTranscriptionSessionConfig, RealtimeTranslationClientEvent, RealtimeTranslationConfig,
    RealtimeTranslationSecretRequest, RealtimeTranslationServerEvent,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn api(url: &str) -> RealtimeApi {
    RealtimeApi::new_with_base_url("test-key", url).unwrap()
}

/// Answer one `POST` with JSON, after checking its body
async fn post(route: &str, body: Value, reply: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(route))
        .and(header("authorization", "Bearer test-key"))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn client_secrets_carry_a_typed_session() {
    let server = post(
        "/v1/realtime/client_secrets",
        json!({
            "expires_after": {"anchor": "created_at", "seconds": 600},
            "session": {
                "type": "transcription",
                "audio": {"input": {
                    "transcription": {"model": "gpt-live-transcribe"},
                    "turn_detection": null
                }}
            }
        }),
        // Sample reply of the API description
        json!({
            "value": "ek_1234",
            "expires_at": 1_756_310_470,
            "session": {
                "id": "sess_001",
                "object": "realtime.transcription_session",
                "type": "transcription",
                "audio": {"input": {
                    "transcription": {"model": "gpt-live-transcribe"},
                    "turn_detection": null
                }}
            }
        }),
    )
    .await;
    let session = RealtimeTranscriptionSessionConfig::transcribe("gpt-live-transcribe")
        .without_turn_detection();
    let secret = api(&server.uri())
        .with_safety_identifier("hashed-user")
        .unwrap()
        .create_client_secret(
            &RealtimeClientSecretRequest::new(session.clone()).with_expiration_seconds(600),
        )
        .await
        .unwrap();
    assert_eq!(secret.value, "ek_1234");
    assert_eq!(secret.session.id.as_deref(), Some("sess_001"));
    assert_eq!(secret.session.config, RealtimeSessionParams::from(session));
    let request = &server.received_requests().await.unwrap()[0];
    assert_eq!(request.headers["openai-safety-identifier"], "hashed-user");
}

#[tokio::test]
async fn translation_client_secrets() {
    let server = post(
        "/v1/realtime/translations/client_secrets",
        json!({"session": {
            "model": "gpt-realtime-translate",
            "audio": {"output": {"language": "es"}}
        }}),
        json!({
            "value": "ek_1",
            "expires_at": 1_756_310_470,
            "session": {
                "id": "sess_1", "type": "translation", "expires_at": 1_756_310_470,
                "model": "gpt-realtime-translate",
                "audio": {"input": {"transcription": null}, "output": {"language": "es"}}
            }
        }),
    )
    .await;
    let session = RealtimeTranslationConfig::new()
        .with_model("gpt-realtime-translate")
        .with_language("es");
    let secret = api(&server.uri())
        .create_translation_client_secret(&RealtimeTranslationSecretRequest::new(session))
        .await
        .unwrap();
    assert_eq!(secret.value.expose(), "ek_1");
    assert_eq!(secret.session.id, "sess_1");
}

#[tokio::test]
async fn older_sessions_keep_their_format() {
    let server = post(
        "/v1/realtime/sessions",
        json!({"model": "gpt-realtime-1.5", "instructions": "x", "input_audio_format": "pcm16",
            "turn_detection": null}),
        json!({"id": "sess_001", "object": "realtime.session", "model": "gpt-realtime-1.5",
            "turn_detection": null, "temperature": 0.7,
            "client_secret": {"value": "ek_abc123", "expires_at": 1_234_567_890}}),
    )
    .await;
    let request = RealtimeSessionRequest::new()
        .with_model("gpt-realtime-1.5")
        .with_instructions("x")
        .with_input_audio_format("pcm16")
        .without_turn_detection();
    let session = api(&server.uri()).create_session(&request).await.unwrap();
    assert_eq!(session.client_secret.unwrap().value, "ek_abc123");
    assert_eq!(session.extra["temperature"], 0.7);
}

#[tokio::test]
async fn calls_send_the_offer_and_session_as_a_form() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/realtime/calls"))
        .respond_with(
            ResponseTemplate::new(201)
                .insert_header("Location", "/v1/realtime/calls/rtc_123")
                .set_body_raw("v=0\r\nanswer", "application/sdp"),
        )
        .mount(&server)
        .await;
    let session = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    let call = api(&server.uri())
        .create_call("v=0\r\noffer", Some(&session))
        .await
        .unwrap();
    assert_eq!(call.call_id.as_deref(), Some("rtc_123"));
    assert_eq!(call.sdp, "v=0\r\nanswer");

    let request = &server.received_requests().await.unwrap()[0];
    let content_type = request.headers["content-type"].to_str().unwrap();
    let boundary = content_type
        .strip_prefix("multipart/form-data; boundary=")
        .unwrap();
    let body = String::from_utf8(request.body.clone()).unwrap();
    let expected = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"sdp\"\r\n\
         Content-Type: application/sdp\r\n\r\nv=0\r\noffer\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"session\"\r\n\
         Content-Type: application/json\r\n\r\n\
         {{\"type\":\"realtime\",\"model\":\"gpt-realtime-2.1\"}}\r\n--{boundary}--\r\n"
    );
    assert_eq!(body, expected);
}

#[tokio::test]
async fn calls_with_a_client_secret_send_the_bare_offer() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/realtime/calls"))
        .and(header("content-type", "application/sdp"))
        .and(header("authorization", "Bearer ek_1"))
        .respond_with(ResponseTemplate::new(201).set_body_string("answer"))
        .expect(1)
        .mount(&server)
        .await;
    let call = RealtimeApi::new_with_base_url("ek_1", server.uri().as_str())
        .unwrap()
        .create_call("offer", None)
        .await
        .unwrap();
    assert_eq!((call.call_id, call.sdp.as_str()), (None, "answer"));
    assert_eq!(
        server.received_requests().await.unwrap()[0].body,
        b"offer".to_vec()
    );
}

#[tokio::test]
async fn sip_calls_are_accepted_rejected_referred_and_ended() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let api = api(&server.uri());
    let session = RealtimeSessionConfig::new()
        .with_model("gpt-realtime-2.1")
        .with_instructions("You are Alex.");
    api.accept_call("rtc/1", &session).await.unwrap();
    api.reject_call("rtc_1", Some(486)).await.unwrap();
    api.reject_call("rtc_1", None).await.unwrap();
    api.refer_call("rtc_1", "tel:+14155550123").await.unwrap();
    api.hang_up_call("rtc_1").await.unwrap();

    let body = |request: &Request| match request.body.as_slice() {
        [] => Value::Null,
        body => serde_json::from_slice(body).unwrap(),
    };
    let requests: Vec<_> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| (request.url.path().to_string(), body(request)))
        .collect();
    let expected = [
        (
            "/v1/realtime/calls/rtc%2F1/accept",
            json!({"type": "realtime", "model": "gpt-realtime-2.1",
                "instructions": "You are Alex."}),
        ),
        (
            "/v1/realtime/calls/rtc_1/reject",
            json!({"status_code": 486}),
        ),
        ("/v1/realtime/calls/rtc_1/reject", json!({})),
        (
            "/v1/realtime/calls/rtc_1/refer",
            json!({"target_uri": "tel:+14155550123"}),
        ),
        ("/v1/realtime/calls/rtc_1/hangup", Value::Null),
    ];
    assert_eq!(
        requests,
        expected.map(|(path, body)| (path.to_string(), body))
    );
}

#[tokio::test]
async fn errors_of_the_api_are_returned() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": {"message": "No such call", "type": "invalid_request_error", "code": null}
        })))
        .mount(&server)
        .await;
    let api = api(&server.uri());
    let config = RealtimeSessionConfig::new();
    for error in [
        api.hang_up_call("rtc_1").await.unwrap_err(),
        api.create_call("offer", Some(&config)).await.unwrap_err(),
        api.create_client_secret(&RealtimeClientSecretRequest::new(config))
            .await
            .unwrap_err(),
    ] {
        assert!(
            matches!(&error, OpenAIError::Api { status_code: 404, message }
                if message == "No such call"),
            "{error}"
        );
    }
}

#[tokio::test]
async fn a_session_exchanges_typed_events() {
    let (url, server) = ws::serve(|mut peer| async move {
        peer.send(json!({"type": "session.created", "event_id": "e1",
            "session": {"type": "realtime", "id": "sess_1", "object": "realtime.session",
                "model": "gpt-realtime-2.1"}}))
            .await;
        let events = [peer.receive().await, peer.receive().await];
        peer.send(json!({"type": "brand.new", "x": 1})).await;
        peer.send(json!({"type": "response.done", "event_id": "e2",
            "response": {"id": "resp_1", "status": "completed", "output": []}}))
            .await;
        (peer.uri, peer.headers, events)
    })
    .await;
    let mut session = api(&url)
        .with_safety_identifier("hashed-user")
        .unwrap()
        .connect("gpt-realtime-2.1")
        .await
        .unwrap();

    let Some(Ok(RealtimeServerEvent::SessionCreated(created))) = session.next().await else {
        panic!("no session.created");
    };
    assert_eq!(created.session.id.as_deref(), Some("sess_1"));
    session
        .send(&RealtimeClientEvent::create_item(RealtimeItem::user_text(
            "hi",
        )))
        .await
        .unwrap();
    session
        .send_with_id("mine", &RealtimeClientEvent::create_response())
        .await
        .unwrap();
    assert!(matches!(
        session.next().await,
        Some(Ok(RealtimeServerEvent::Unknown(event))) if event["x"] == 1
    ));
    let Some(Ok(RealtimeServerEvent::ResponseDone(done))) = session.next().await else {
        panic!("no response.done");
    };
    assert_eq!(
        done.response.status,
        Some(RealtimeResponseStatus::Completed)
    );

    let (uri, headers, events) = server.await.unwrap();
    assert_eq!(uri, "/v1/realtime?model=gpt-realtime-2.1");
    assert_eq!(headers["openai-safety-identifier"], "hashed-user");
    assert!(!headers.contains_key("openai-beta"));
    assert_eq!(events[0]["item"]["content"][0]["text"], "hi");
    assert_eq!(
        events[1],
        json!({"type": "response.create", "event_id": "mine"})
    );
}

#[tokio::test]
async fn sessions_open_for_calls_and_transcription() {
    let (url, server) = ws::serve(|peer| async move { peer.uri }).await;
    let _ = api(&url).connect_call("rtc_1").await.unwrap();
    assert_eq!(server.await.unwrap(), "/v1/realtime?call_id=rtc_1");

    let (url, server) = ws::serve(|peer| async move { peer.uri }).await;
    let _ = api(&url).connect_transcription().await.unwrap();
    assert_eq!(server.await.unwrap(), "/v1/realtime?intent=transcription");
}

#[tokio::test]
async fn a_translation_session_is_drained_before_it_closes() {
    let (url, server) = ws::serve(|mut peer| async move {
        let audio = peer.receive().await;
        assert_eq!(peer.receive().await, json!({"type": "session.close"}));
        peer.send(
            json!({"type": "session.output_audio.delta", "event_id": "e", "delta": "AQI=",
            "sample_rate": 24000, "channels": 1, "format": "pcm16"}),
        )
        .await;
        peer.send(json!({"type": "session.closed", "event_id": "e"}))
            .await;
        (peer.uri, audio)
    })
    .await;
    let mut session = api(&url)
        .connect_translation("gpt-realtime-translate")
        .await
        .unwrap();
    session
        .send(&RealtimeTranslationClientEvent::append_audio([0, 0]))
        .await
        .unwrap();
    session
        .send(&RealtimeTranslationClientEvent::SessionClose)
        .await
        .unwrap();
    let mut translated = Vec::new();
    loop {
        match session.next().await.unwrap().unwrap() {
            RealtimeTranslationServerEvent::OutputAudioDelta(delta) => {
                translated.extend(delta.audio().unwrap());
            }
            RealtimeTranslationServerEvent::SessionClosed(_) => break,
            other => panic!("unexpected event: {other:?}"),
        }
    }
    assert_eq!(translated, [1, 2]);
    let (uri, audio) = server.await.unwrap();
    assert_eq!(
        uri,
        "/v1/realtime/translations?model=gpt-realtime-translate"
    );
    assert_eq!(
        audio,
        json!({"type": "session.input_audio_buffer.append", "audio": "AAA="})
    );
}

#[tokio::test]
async fn calls_are_never_placed_or_transferred_twice() {
    use openai_rust_sdk::api::base::{HttpClient, RetryPolicy};

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(500)
                .insert_header("retry-after-ms", "1")
                .set_body_json(json!({"error": {"message": "try again"}})),
        )
        .mount(&server)
        .await;
    let http = HttpClient::builder("test-key")
        .base_url(server.uri())
        .retry(RetryPolicy::with_max_retries(1))
        .build()
        .unwrap();
    let api = RealtimeApi::from_http_client(http);
    let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
    assert!(api.create_call("offer", None).await.is_err());
    assert!(api.create_call("offer", Some(&config)).await.is_err());
    assert!(api.refer_call("rtc_1", "tel:+14155550123").await.is_err());
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
    // Hanging up twice does no harm.
    assert!(api.hang_up_call("rtc_1").await.is_err());
    assert_eq!(server.received_requests().await.unwrap().len(), 5);
}
