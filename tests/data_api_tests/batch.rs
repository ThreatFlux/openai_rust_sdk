//! Batches

use super::*;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::batch::{
    Batch, BatchApi, BatchEndpoint, BatchStatus, CreateBatchRequest,
};
use openai_rust_sdk::api::common::ApiClientConstructors;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

type Api = BatchApi;

#[tokio::test]
async fn batches() {
    let request =
        CreateBatchRequest::new("file_1", BatchEndpoint::Responses).with_output_expiry(3600);
    let body = json!({"input_file_id": "file_1", "endpoint": "/v1/responses", "completion_window": "24h",
        "output_expires_after": {"anchor": "created_at", "seconds": 3600}});
    check!("POST /v1/batches", body, api => api.create_batch_with_request(&request));
    let body = json!({"input_file_id": "file_1", "endpoint": "/v1/embeddings", "completion_window": "24h"});
    check!("POST /v1/batches", body, api => api.create_batch("file_1", "/v1/embeddings"));
    check!("GET /v1/batches", "limit=2&after=batch_1", api => api.list_batches(Some(2), Some("batch_1")));
    let batch = check!("GET /v1/batches/{batch_id}", api => api.get_batch_status("batch_id"));
    assert_eq!(batch.status, BatchStatus::Completed);
    check!("POST /v1/batches/{batch_id}/cancel", api => api.cancel_batch("batch_id"));
}

#[test]
fn a_batch_with_nulls_and_usage_decodes() {
    let batch: Batch = serde_json::from_value(json!({"id": "batch_1", "object": "batch",
        "endpoint": "/v1/responses", "model": "gpt-6.2-sol", "input_file_id": "file_1",
        "completion_window": "24h", "status": "paused", "created_at": 1, "expires_at": null,
        "usage": {"input_tokens": 10, "input_tokens_details": {"cached_tokens": 4},
            "output_tokens": 5, "output_tokens_details": {"reasoning_tokens": 2}, "total_tokens": 15}}))
    .unwrap();
    assert_eq!(batch.expires_at, None);
    assert_eq!(batch.model.as_deref(), Some("gpt-6.2-sol"));
    assert_eq!(batch.usage.unwrap().input_tokens_details.cached_tokens, 4);
    assert_eq!(batch.status, BatchStatus::Other("paused".to_string()));
}

#[tokio::test]
async fn api_errors_are_reported() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/batches"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error": {
            "message": "Unknown endpoint", "type": "invalid_request_error", "param": "endpoint", "code": null}})))
        .mount(&server)
        .await;
    let api = Api::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    let error = api.create_batch("file_1", "/v1/nope").await.unwrap_err();
    assert!(!matches!(error, OpenAIError::ParseError(_)));
    assert!(error.to_string().contains("Unknown endpoint"), "{error}");
}
