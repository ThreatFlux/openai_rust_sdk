//! Every administration operation against a mock server: the exact request, and
//! a reply from OpenAI's API description decoded without losing a field.

#![allow(clippy::pedantic, clippy::nursery)]

use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::admin::AdminApi;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::models::admin::*;
use serde_json::{Value, json};
use std::sync::LazyLock;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

mod access;
mod events;
mod settings;

#[path = "../support/wire.rs"]
mod wire;
use wire::{check, serve, verify};

/// The client under test
type Api = AdminApi;

/// Sample replies, one for each operation
static REPLIES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../fixtures/openai_admin_replies.json")).unwrap()
});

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
