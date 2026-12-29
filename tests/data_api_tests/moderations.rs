//! Moderations and embeddings

use super::*;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::embeddings::EmbeddingsApi;
use openai_rust_sdk::api::moderations::ModerationsApi;
use openai_rust_sdk::models::embeddings::EmbeddingRequest;
use openai_rust_sdk::models::moderations::*;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

type Api = ModerationsApi;

#[tokio::test]
async fn text_and_images_are_classified_together() {
    let request = ModerationRequest::new_multi_modal(vec![
        ModerationInputItem::text("What is this?"),
        ModerationInputItem::image_url("https://example.com/a.png"),
    ])
    .with_model(ModerationModels::OMNI_LATEST);
    let reply = check!("POST /v1/moderations", json!({"model": "omni-moderation-latest", "input": [
        {"type": "text", "text": "What is this?"},
        {"type": "image_url", "image_url": {"url": "https://example.com/a.png"}}]}),
        api => api.create_moderation(&request));
    let result = &reply.results[0];
    assert_eq!(
        result.applied_input_types("harassment"),
        [ModerationInputType::Text]
    );
    assert!(result.applied_input_types("unknown").is_empty());
}

#[tokio::test]
async fn plain_text_input_stays_a_string() {
    let (server, api) = serve::<Api>("POST /v1/moderations").await;
    api.moderate_text("hello").await.unwrap();
    let request = server.received_requests().await.unwrap().remove(0);
    assert_eq!(
        request.body_json::<Value>().unwrap(),
        json!({"input": "hello"})
    );
}

fn result(categories: Value, scores: Value) -> ModerationResult {
    serde_json::from_value(
        json!({"flagged": true, "categories": categories, "category_scores": scores}),
    )
    .unwrap()
}

#[test]
fn illicit_content_counts_as_a_violation() {
    let mut categories = serde_json::to_value(ModerationCategories::default()).unwrap();
    categories["illicit"] = json!(true);
    categories["illicit/violent"] = json!(null);
    let flagged = result(categories, json!({"illicit": 0.9}));
    assert_eq!(flagged.violated_categories(), ["illicit"]);
    assert_eq!(flagged.max_confidence_score(), 0.9);
}

#[test]
fn the_csam_model_has_its_own_categories() {
    let flagged = result(
        json!({"likely-csam": true, "likely-csam/gen-ai": false}),
        json!({"likely-csam": 0.8, "likely-csam/gen-ai": 0.1}),
    );
    assert_eq!(flagged.violated_categories(), ["likely-csam"]);
    assert_eq!(flagged.category_scores.likely_csam, Some(0.8));
}

#[tokio::test]
async fn embeddings() {
    let (server, api) = serve::<EmbeddingsApi>("POST /v1/embeddings").await;
    let request = EmbeddingRequest::new("text-embedding-3-small", "food").with_dimensions(3);
    let reply = api.create_embeddings(&request).await.unwrap();
    assert!(reply.dimension().unwrap() > 0);
    let request = server.received_requests().await.unwrap().remove(0);
    assert_eq!(
        request.body_json::<Value>().unwrap(),
        json!({"model": "text-embedding-3-small", "input": "food", "dimensions": 3})
    );
}

#[tokio::test]
async fn api_errors_are_reported() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/moderations"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error": {
            "message": "Bad image", "type": "invalid_request_error", "param": "input", "code": null}})))
        .mount(&server)
        .await;
    let api = Api::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    let error = api
        .moderate_items(vec![ModerationInputItem::image_url("x")])
        .await
        .unwrap_err();
    assert!(!matches!(error, OpenAIError::ParseError(_)));
    assert!(error.to_string().contains("Bad image"), "{error}");
}
