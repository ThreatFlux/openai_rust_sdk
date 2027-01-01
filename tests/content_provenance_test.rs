//! Content provenance checks

#![allow(clippy::pedantic, clippy::nursery)]

use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::content_provenance::ContentProvenanceApi;
use openai_rust_sdk::api::multipart::FilePart;
use openai_rust_sdk::models::content_provenance::{C2paValidationState, ProvenanceResult};
use serde_json::json;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn api(server: &MockServer) -> ContentProvenanceApi {
    ContentProvenanceApi::new_with_base_url("test-key", &server.uri()).unwrap()
}

#[tokio::test]
async fn a_file_is_uploaded_and_every_result_is_kept() {
    let server = MockServer::start().await;
    let watermark = json!({"type": "watermark2", "outcome": "not_detected"});
    Mock::given(method("POST"))
        .and(path("/v1/content_provenance_checks"))
        .and(header("authorization", "Bearer test-key"))
        .and(body_string_contains(
            "name=\"file\"; filename=\"photo.png\"\r\nContent-Type: image/png\r\n\r\npixels",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "content_provenance_check", "created_at": 7,
            "results": [
                {"type": "c2pa", "outcome": "not_detected", "validation_state": "not_present",
                    "issuer": null, "model": null, "generated_at": null},
                {"type": "synthid", "outcome": "detected", "model": "gpt-image-2.6-flare",
                    "generated_at": null},
                watermark
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let check = api(&server)
        .check(FilePart::new("photo.png", "pixels"))
        .await
        .unwrap();
    assert!(check.is_detected());
    let [
        ProvenanceResult::C2pa(c2pa),
        ProvenanceResult::SynthId(synth_id),
        ProvenanceResult::Other(other),
    ] = &check.results[..]
    else {
        panic!("unexpected results: {check:?}");
    };
    assert_eq!(c2pa.validation_state, C2paValidationState::NotPresent);
    assert_eq!(synth_id.model.as_deref(), Some("gpt-image-2.6-flare"));
    assert_eq!(other, &watermark);
}

#[tokio::test]
async fn errors_are_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": {"code": null, "message": "unsupported file", "param": "file", "type": "invalid_request_error"}
        })))
        .mount(&server)
        .await;
    let error = api(&server)
        .check(FilePart::new("a.txt", "text"))
        .await
        .unwrap_err();
    assert!(
        matches!(&error, OpenAIError::Api { status_code: 400, message } if message == "unsupported file"),
        "{error:?}"
    );
    let empty = api(&server).check(FilePart::new("a.png", "")).await;
    assert!(matches!(empty, Err(OpenAIError::InvalidRequest(_))));
}
