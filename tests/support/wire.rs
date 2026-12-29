//! Checks one API operation against a mock server: the exact request, and a
//! documented reply decoded without losing a field. The test crate provides the
//! replies as `REPLIES`, keyed by method and path.

use openai_rust_sdk::api::base::HttpClient;
use openai_rust_sdk::api::common::ApiClientConstructors;
use serde::Serialize;
use serde_json::Value;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A mock server that answers one operation. Path parameters stand for themselves:
/// `{group_id}` is served as `group_id`, which is the ID the calls pass.
pub async fn serve<A: ApiClientConstructors>(op: &str) -> (MockServer, A) {
    let (verb, route) = op.split_once(' ').unwrap();
    let reply = crate::REPLIES
        .get(op)
        .unwrap_or_else(|| panic!("no reply for {op}"));
    let server = MockServer::start().await;
    Mock::given(method(verb))
        .and(path(route.replace(['{', '}'], "")))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(&server)
        .await;
    let http = HttpClient::builder("test-key")
        .base_url(server.uri())
        .build()
        .unwrap();
    (server, A::from_http_client(http))
}

/// Assert that `got` has everything in `sample`; absent counts as null
fn assert_keeps(op: &str, at: &str, sample: &Value, got: &Value) {
    match (sample, got) {
        (Value::Object(sample), Value::Object(got)) => {
            for (key, value) in sample {
                let got = got.get(key).unwrap_or(&Value::Null);
                assert_keeps(op, &format!("{at}.{key}"), value, got);
            }
        }
        (Value::Array(sample), Value::Array(got)) => {
            assert_eq!(sample.len(), got.len(), "{op}: {at}");
            for (sample, got) in sample.iter().zip(got) {
                assert_keeps(op, at, sample, got);
            }
        }
        (Value::Number(sample), Value::Number(got)) => {
            assert_eq!(sample.as_f64(), got.as_f64(), "{op}: {at}");
        }
        _ => assert_eq!(sample, got, "{op}: {at}"),
    }
}

pub async fn verify(
    server: &MockServer,
    op: &str,
    query: &str,
    body: Value,
    reply: &impl Serialize,
) {
    let request = server.received_requests().await.unwrap().remove(0);
    assert_eq!(request.url.query().unwrap_or_default(), query, "{op}");
    assert_eq!(request.headers["authorization"], "Bearer test-key");
    let sent = if request.body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&request.body).unwrap()
    };
    assert_eq!(sent, body, "{op}");
    assert_keeps(
        op,
        "",
        &crate::REPLIES[op],
        &serde_json::to_value(reply).unwrap(),
    );
}

/// Run one call of the API that `Api` names, and check its request and reply. A string before the call is the
/// expected query, a JSON value the expected body.
macro_rules! check {
    ($op:literal, $api:ident => $call:expr) => { check!(@ $op, "", Value::Null, $api, $call) };
    ($op:literal, $query:literal, $api:ident => $call:expr) => {
        check!(@ $op, $query, Value::Null, $api, $call)
    };
    ($op:literal, $body:expr, $api:ident => $call:expr) => { check!(@ $op, "", $body, $api, $call) };
    (@ $op:literal, $query:literal, $body:expr, $api:ident, $call:expr) => {{
        let (server, $api) = serve::<Api>($op).await;
        let reply = $call.await.unwrap_or_else(|error| panic!("{}: {error}", $op));
        verify(&server, $op, $query, $body, &reply).await;
        reply
    }};
}

pub(crate) use check;
