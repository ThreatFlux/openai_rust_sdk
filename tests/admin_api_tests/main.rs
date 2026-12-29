//! Every administration operation against a mock server: the exact request, and
//! a reply from OpenAI's API description decoded without losing a field.

#![allow(clippy::pedantic, clippy::nursery)]

use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::admin::AdminApi;
use openai_rust_sdk::api::base::HttpClient;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::models::admin::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::LazyLock;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod access;
mod events;
mod settings;

/// Sample replies, one for each operation
static REPLIES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../fixtures/openai_admin_replies.json")).unwrap()
});

/// A mock server that answers one operation. Path parameters stand for themselves:
/// `{group_id}` is served as `group_id`, which is the ID the calls pass.
async fn serve(op: &str) -> (MockServer, AdminApi) {
    let (verb, route) = op.split_once(' ').unwrap();
    let reply = REPLIES
        .get(op)
        .unwrap_or_else(|| panic!("no reply for {op}"));
    let server = MockServer::start().await;
    Mock::given(method(verb))
        .and(path(route.replace(['{', '}'], "")))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(&server)
        .await;
    let http = HttpClient::builder("admin-key")
        .base_url(server.uri())
        .build()
        .unwrap();
    let api = AdminApi::from_http_client(http);
    (server, api)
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

async fn verify(server: &MockServer, op: &str, query: &str, body: Value, reply: &impl Serialize) {
    let request = server.received_requests().await.unwrap().remove(0);
    assert_eq!(request.url.query().unwrap_or_default(), query, "{op}");
    assert_eq!(request.headers["authorization"], "Bearer admin-key");
    let sent = if request.body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&request.body).unwrap()
    };
    assert_eq!(sent, body, "{op}");
    assert_keeps(op, "", &REPLIES[op], &serde_json::to_value(reply).unwrap());
}

/// Run one call and check its request and reply. A string before the call is the
/// expected query, a JSON value the expected body.
macro_rules! check {
    ($op:literal, $api:ident => $call:expr) => { check!(@ $op, "", Value::Null, $api, $call) };
    ($op:literal, $query:literal, $api:ident => $call:expr) => {
        check!(@ $op, $query, Value::Null, $api, $call)
    };
    ($op:literal, $body:expr, $api:ident => $call:expr) => { check!(@ $op, "", $body, $api, $call) };
    (@ $op:literal, $query:literal, $body:expr, $api:ident, $call:expr) => {{
        let (server, $api) = serve($op).await;
        let reply = $call.await.unwrap_or_else(|error| panic!("{}: {error}", $op));
        verify(&server, $op, $query, $body, &reply).await;
        reply
    }};
}

use check;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[test]
fn unknown_values_and_absent_fields_still_decode() {
    let user: User = serde_json::from_value(json!({"object": "organization.user", "id": "u",
        "name": null, "added_at": 1, "new_field": {"a": 1}}))
    .unwrap();
    assert_eq!((user.name, user.email), (None, None));
    assert_eq!(user.extra["new_field"]["a"], 1);

    let condition: HealthAlertCondition =
        serde_json::from_value(json!({"type": "latency", "threshold": 3})).unwrap();
    assert!(matches!(condition, HealthAlertCondition::Other(_)));
    let tiers: EnabledServiceTiers = serde_json::from_value(json!(["flex", "warp"])).unwrap();
    assert_eq!(
        tiers,
        vec![
            OptionalServiceTier::Flex,
            OptionalServiceTier::Other("warp".to_string())
        ]
        .into()
    );

    let key: ExternalKey =
        serde_json::from_value(json!({"object": "external_key", "id": "k", "type": "aws",
        "name": "n", "api_project_ids": [], "workspace_id": "w", "created_at": 1,
        "role_arn": "r", "kms_arn": "k", "external_id": "e"}))
        .unwrap();
    assert!(matches!(
        key.provider(),
        Some(ExternalKeyProvider::Aws { .. })
    ));
}

#[tokio::test]
async fn ids_stay_one_path_segment() {
    let server = MockServer::start().await;
    let api = AdminApi::new_with_base_url("admin-key".to_string(), server.uri()).unwrap();
    let _ = api.project("proj/1").groups().get("a?b#c").await;
    let request = server.received_requests().await.unwrap().remove(0);
    assert_eq!(
        request.url.path(),
        "/v1/organization/projects/proj%2F1/groups/a%3Fb%23c"
    );
}

#[tokio::test]
async fn api_errors_are_reported() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/organization/webhook_endpoints/missing"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"error": {
            "message": "No such endpoint", "type": "invalid_request_error", "param": null, "code": null}})))
        .mount(&server)
        .await;
    let api = AdminApi::new_with_base_url("admin-key".to_string(), server.uri()).unwrap();
    let error = api.webhook_endpoints().get("missing").await.unwrap_err();
    assert!(error.to_string().contains("No such endpoint"), "{error}");
    assert!(!matches!(error, OpenAIError::ParseError(_)));
}
