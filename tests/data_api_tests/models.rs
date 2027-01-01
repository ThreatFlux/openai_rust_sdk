//! Models: replies, shutdown dates and classification

use super::*;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::models::ModelsApi;
use openai_rust_sdk::api::models::helpers::ModelUtils;
use openai_rust_sdk::models::models::*;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

type Api = ModelsApi;

fn model(id: &str, shutdown_date: Option<&str>) -> Model {
    serde_json::from_value(
        json!({"id": id, "object": "model", "created": 1, "owned_by": "openai",
        "shutdown_date": shutdown_date}),
    )
    .unwrap()
}

#[tokio::test]
async fn models() {
    let list = check!("GET /v1/models", api => api.list_models());
    assert_eq!(list.first_id.as_deref(), Some("gpt-6.3-astra"));
    check!("GET /v1/models/{model}", api => api.retrieve_model("model"));
    check!("DELETE /v1/models/{model}", api => api.delete_model("model"));
}

#[test]
fn the_date_in_the_reply_decides_when_a_model_shuts_down() {
    let scheduled = model("gpt-6.2-sol", Some("2999-01-01"));
    assert!(scheduled.is_deprecated() && scheduled.is_available());
    assert!(!scheduled.is_shut_down_on("2998-12-31"));
    assert!(scheduled.is_shut_down_on("2999-01-01"));
    assert!(model("gpt-6.2-sol", Some("2020-01-01")).is_shut_down());
    // The API may move a date that this crate knows
    assert!(model("gpt-4.1", Some("2999-01-01")).is_available());
    let current = model("gpt-6.2-sol", None);
    assert!(!current.is_deprecated() && current.is_available());
}

#[test]
fn announced_dates_fill_in_for_replies_without_one() {
    for (id, date) in [
        ("gpt-5", Some("2026-12-11")),
        ("gpt-5-2025-08-07", Some("2026-12-11")),
        ("gpt-4o", Some("2027-01-14")),
        ("gpt-4o-2024-05-13", Some("2026-10-23")),
        ("ft:gpt-4.1-mini-2025-04-14:org::abc", Some("2027-01-14")),
        ("gpt-6-luna", None),
        ("gpt-5.5", None),
    ] {
        assert_eq!(model(id, None).shutdown_date(), date, "{id}");
    }
    assert!(model("gpt-5", None).is_shut_down());
}

#[test]
fn current_models_have_a_family_and_completion_type() {
    use CompletionType::{Audio, Chat, Embeddings, Image, Moderation, Video};
    for (id, family, completion_type) in [
        ("gpt-6.3-astra", ModelFamily::GPT6, Chat),
        ("gpt-6-luna", ModelFamily::GPT6, Chat),
        ("gpt-5.6-terra", ModelFamily::GPT5, Chat),
        (
            "ft:gpt-4.1-mini-2025-04-14:org::abc",
            ModelFamily::GPT4,
            Chat,
        ),
        ("o3-pro", ModelFamily::OSeries, Chat),
        ("gpt-4o-mini", ModelFamily::GPT4o, Chat),
        ("gpt-realtime-2.1-mini", ModelFamily::Realtime, Audio),
        ("gpt-4o-mini-realtime-preview", ModelFamily::Realtime, Audio),
        ("gpt-realtime-whisper", ModelFamily::Transcribe, Audio),
        ("gpt-live-1.2", ModelFamily::Live, Audio),
        ("gpt-live-transcribe", ModelFamily::Transcribe, Audio),
        ("gpt-4o-transcribe-diarize", ModelFamily::Transcribe, Audio),
        ("gpt-transcribe", ModelFamily::Transcribe, Audio),
        ("gpt-4o-mini-tts", ModelFamily::TTS, Audio),
        ("gpt-audio-1.5", ModelFamily::Audio, Audio),
        ("gpt-image-2.6-sunburst", ModelFamily::GPTImage, Image),
        ("chatgpt-image-latest", ModelFamily::GPTImage, Image),
        ("sora-2", ModelFamily::Sora, Video),
        (
            "text-embedding-3-large",
            ModelFamily::Embeddings,
            Embeddings,
        ),
        (
            "omni-moderation-latest",
            ModelFamily::Moderation,
            Moderation,
        ),
    ] {
        let capabilities = ModelCapabilities::from_model_id(id);
        assert_eq!(capabilities.family, family, "{id}");
        assert!(
            capabilities.completion_types.contains(&completion_type),
            "{id}"
        );
    }
    let unknown = ModelCapabilities::from_model_id("something-new");
    assert_eq!(unknown.family, ModelFamily::Unknown);
    assert!(unknown.completion_types.is_empty() && unknown.max_tokens.is_none());
}

#[test]
fn prices_are_stated_only_where_they_are_known() {
    let sol = ModelCapabilities::from_model_id("gpt-6.2-sol");
    assert_eq!(
        (sol.max_tokens, sol.max_output_tokens),
        (Some(1_050_000), Some(128_000))
    );
    assert_eq!(sol.cached_input_cost_per_1m_tokens, Some(0.1));
    assert_eq!(sol.estimate_monthly_cost(1_000_000, 500_000), Some(7.0));
    for id in [
        "gpt-6.3-astra",
        "gpt-5.5",
        "gpt-4o",
        "gpt-4.1",
        "text-embedding-3-large",
    ] {
        let capabilities = ModelCapabilities::from_model_id(id);
        assert_eq!(capabilities.estimate_monthly_cost(1, 1), None, "{id}");
    }
    assert_eq!(ModelCapabilities::from_model_id("gpt-4.1").max_tokens, None);
}

#[test]
fn a_current_model_ranks_before_an_old_one_with_a_known_limit() {
    let mut models = [model("gpt-4o", None), model("gpt-6-astra", None)];
    ModelUtils::sort_by_preference(&mut models);
    assert_eq!(models[0].id, "gpt-6-astra");
}

#[test]
fn preference_does_not_depend_on_the_order_of_the_input() {
    // The limit of gpt-4.1 isn't known, and all three share a tier
    let ids = ["gpt-4o", "gpt-4.1", "gpt-4"];
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut models = order.map(|index| Model {
            created: index as u64 + 1,
            ..model(ids[index], None)
        });
        ModelUtils::sort_by_preference(&mut models);
        assert_eq!(models.map(|model| model.id), ["gpt-4", "gpt-4.1", "gpt-4o"]);
    }
}

#[test]
fn the_latest_model_does_not_depend_on_the_order_of_the_list() {
    let aged = |id: &str, created| Model {
        created,
        ..model(id, Some("2020-01-01"))
    };
    let mut data = vec![aged("gpt-4o-2024-08-06", 1), aged("gpt-4o-2024-11-20", 2)];
    for _ in 0..2 {
        let list: ListModelsResponse =
            serde_json::from_value(json!({"object": "list", "data": data})).unwrap();
        let latest = list.latest_models();
        assert_eq!(latest[&ModelFamily::GPT4o].id, "gpt-4o-2024-11-20");
        data.reverse();
    }
}

#[test]
fn unknown_models_are_not_one_family() {
    assert!(!ModelUtils::are_same_family(
        "gpt-oss-120b",
        "something-new"
    ));
    assert!(ModelUtils::are_same_family(
        "something-new",
        "something-new-2026-01-02"
    ));
}

#[tokio::test]
async fn a_missing_model_is_an_error_but_not_available() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/models/nope"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"error": {
            "message": "No such model", "type": "invalid_request_error", "param": null, "code": null}})))
        .mount(&server)
        .await;
    let api =
        <Api as ApiClientConstructors>::new_with_base_url("test-key".to_string(), server.uri())
            .unwrap();
    let error = api.retrieve_model("nope").await.unwrap_err();
    assert!(
        matches!(
            error,
            OpenAIError::Api {
                status_code: 404,
                ..
            }
        ),
        "{error}"
    );
    assert!(!api.is_model_available("nope").await.unwrap());
}
