//! What the crate doesn't model stays whole for callers but out of `Debug` output, because it can
//! hold a credential

#![allow(clippy::pedantic, clippy::nursery)]

use openai_rust_sdk::api::agents::AgentEventEnvelope;
use openai_rust_sdk::api::base::HttpClient;
use openai_rust_sdk::models::audio::{SpeechStreamEvent, TranscriptionStreamEvent};
use openai_rust_sdk::models::images::ImageStreamEvent;
use openai_rust_sdk::models::live::LiveServerEvent;
use openai_rust_sdk::models::realtime::{RealtimeServerEvent, RealtimeTranslationServerEvent};
use openai_rust_sdk::models::responses_v2::ResponseStreamEnvelope;
use openai_rust_sdk::webhooks::WebhookEvent;
use serde_json::{Value, json};
use std::fmt::Debug;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Check that neither form of `Debug` prints the marker
fn check(value: &impl Debug) {
    for debug in [format!("{value:?}"), format!("{value:#?}")] {
        assert!(!debug.contains("sentinel"), "{debug}");
        assert!(debug.contains("new_token"), "{debug}");
    }
}

/// An event of a type that the crate doesn't know
fn unknown() -> Value {
    json!({"type": "brand.new", "new_token": {"value": "sentinel"}})
}

#[test]
fn unknown_events_keep_their_json_but_dont_print_it() {
    macro_rules! check_events {
        ($($event:ident),+) => {$(
            let event = $event::try_from(unknown()).unwrap();
            check(&event);
            let $event::Unknown(json) = event else {
                panic!("{event:?}");
            };
            assert_eq!(json, unknown());
        )+};
    }
    check_events!(
        RealtimeServerEvent,
        RealtimeTranslationServerEvent,
        TranscriptionStreamEvent,
        SpeechStreamEvent,
        ImageStreamEvent
    );
    let live: LiveServerEvent = serde_json::from_value(unknown()).unwrap();
    check(&live);
    assert_eq!(serde_json::to_value(live).unwrap(), unknown());
}

#[test]
fn event_envelopes_keep_their_json_but_dont_print_it() {
    let envelope = ResponseStreamEnvelope::from_payload(unknown()).unwrap();
    check(&envelope);
    assert_eq!(envelope.payload, unknown());
    let envelope = AgentEventEnvelope::from_payload(unknown()).unwrap();
    check(&envelope);
    assert_eq!(envelope.payload, unknown());

    let json = json!({"id": "evt_1", "object": "event", "type": "brand.new", "created_at": 1,
        "data": {"id": "r", "new_token": "sentinel"}, "extra_token": "sentinel"});
    let event: WebhookEvent = serde_json::from_value(json.clone()).unwrap();
    check(&event);
    assert_eq!(event.data["new_token"], "sentinel");
    assert_eq!(serde_json::to_value(event).unwrap(), json);
}

#[test]
fn new_fields_of_a_known_event_dont_print() {
    let json = json!({"type": "response.output_audio.delta", "event_id": "e", "response_id": "r",
        "item_id": "i", "output_index": 0, "content_index": 0, "delta": "AAE=",
        "new_token": "sentinel"});
    let event = RealtimeServerEvent::try_from(json).unwrap();
    check(&event);
    let RealtimeServerEvent::ResponseOutputAudioDelta(delta) = event else {
        panic!("{event:?}");
    };
    assert_eq!(delta.extra["new_token"], "sentinel");
}

#[tokio::test]
async fn a_reply_that_does_not_fit_stays_out_of_the_error() {
    #[derive(Debug, serde::Deserialize)]
    struct Reply {
        #[allow(dead_code)]
        id: String,
    }
    let server = MockServer::start().await;
    for (at, body) in [
        (
            "/v1/missing",
            json!({"output": "MARKER", "metadata": {"user": "MARKER"}}),
        ),
        ("/v1/type", json!({"id": ["MARKER"]})),
        ("/v1/list", json!("MARKER")),
    ] {
        Mock::given(path(at))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
    }
    let http = HttpClient::builder("test-key")
        .base_url(server.uri())
        .build()
        .unwrap();
    for (at, expected) in [
        ("/v1/missing", "missing field `id` at line 1 column 48"),
        ("/v1/type", "invalid type at line 1 column 6"),
        ("/v1/list", "invalid type at line 1 column 8"),
    ] {
        let error = http.get::<Reply>(at).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("Parse error: Failed to parse response: {expected}")
        );
        assert!(!format!("{error:?}").contains("MARKER"), "{error:?}");
    }
}

/// Refuses every value, and repeats it in the error
#[derive(Debug)]
struct Picky;

impl<'de> serde::Deserialize<'de> for Picky {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let text = value["say"].as_str().unwrap_or("can't use this");
        Err(serde::de::Error::custom(format!("{text} {value}")))
    }
}

impl serde::Serialize for Picky {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("Picky can't be sent"))
    }
}

#[tokio::test]
async fn a_type_with_errors_of_its_own_cannot_repeat_the_reply() {
    let server = MockServer::start().await;
    let http = HttpClient::builder("test-key")
        .base_url(server.uri())
        .build()
        .unwrap();
    for (say, expected) in [
        ("can't use", "the JSON doesn't fit the expected type"),
        ("missing field `MARKER`", "missing field"),
        ("invalid value: string, expected MARKER", "invalid value"),
        ("invalid length 3, expected MARKER", "invalid length"),
    ] {
        let reply = json!({"id": "MARKER", "say": say});
        Mock::given(path("/v1/thing"))
            .respond_with(ResponseTemplate::new(200).set_body_json(reply))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let error = http.get::<Picky>("/v1/thing").await.unwrap_err();
        let expected = format!("Parse error: Failed to parse response: {expected}");
        assert_eq!(error.to_string(), expected);
        assert!(
            !format!("{error} {error:?}").contains("MARKER"),
            "{error:?}"
        );
    }

    // What the crate refuses to send is no reply, so its error stays as it is.
    let request = http.request(reqwest::Method::POST, "/v1/thing");
    let error = request.json(&Picky).unwrap_err();
    assert!(
        error.to_string().ends_with("Picky can't be sent"),
        "{error}"
    );
}
