//! Decisions, stored chat completions and legacy completions: exact requests and replies

#![allow(clippy::pedantic, clippy::nursery)]

use futures::StreamExt;
use openai_rust_sdk::api::chat_completions::ListStoredChatCompletionsParams;
use openai_rust_sdk::api::common::{ApiClientConstructors, StandardListParams};
use openai_rust_sdk::models::completions::CompletionRequest;
use openai_rust_sdk::models::decisions::{
    ChoiceValue, DecisionAnswer, DecisionChoice, DecisionInputItem, DecisionPart, DecisionQuestion,
    DecisionRequest,
};
use openai_rust_sdk::{CompletionsApi, DecisionsApi, OpenAIError, StoredChatCompletionsApi};
use serde_json::{Value, json};
use std::collections::HashMap;
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn api<T: ApiClientConstructors>(server: &MockServer) -> T {
    T::new_with_base_url("test-key".to_string(), server.uri()).unwrap()
}

/// Answer one route, and expect one call
async fn answer(server: &MockServer, verb: &str, route: &str, reply: Value) {
    Mock::given(method(verb))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(server)
        .await;
}

/// Answer one route, and expect exactly this JSON body
async fn answer_body(server: &MockServer, route: &str, body: Value, reply: Value) {
    Mock::given(method("POST"))
        .and(path(route))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(server)
        .await;
}

/// Decoded query of the latest request
async fn last_query(server: &MockServer) -> Vec<(String, String)> {
    let requests = server.received_requests().await.unwrap();
    let url = &requests.last().unwrap().url;
    url.query_pairs().into_owned().collect()
}

fn pairs(query: &[(&str, &str)]) -> Vec<(String, String)> {
    query
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[tokio::test]
async fn decisions_answer_every_kind_of_question() {
    let server = MockServer::start().await;
    let api: DecisionsApi = api(&server);
    answer_body(
        &server,
        "/v1/decisions",
        json!({
            "model": "gpt-6-luna",
            "input": [
                {"type": "message", "role": "user", "content": [
                    {"type": "input_text", "text": "Broken screen"},
                    {"type": "input_image", "image_url": "https://example.com/a.png"},
                    {"type": "input_json", "data": {"order": 7}}]},
                {"type": "function_call_output", "call_id": "c1", "output": "ok"}
            ],
            "questions": [
                {"type": "predicate", "name": "damaged", "instructions": "Is it damaged?"},
                {"type": "choice", "instructions": "Refund?", "choices": [{"value": true}, {"value": "later", "description": "ask again"}]},
                {"type": "score", "instructions": "How angry?", "levels": [{"label": "calm"}, {"label": "angry"}]}
            ],
            "prompt_cache_key": "k"
        }),
        json!({
            "model": "gpt-6-luna",
            "answers": [
                {"type": "predicate", "name": "damaged", "probability": 0.95},
                {"type": "choice", "name": null, "choice": true, "confidence": 0.8,
                    "probabilities": [{"value": true, "probability": 0.8}, {"value": "later", "probability": 0.2}]},
                {"type": "refusal", "name": null}
            ],
            "usage": {"input_tokens": 42, "input_tokens_details": {"cached_tokens": 1, "cache_write_tokens": 2},
                "output_tokens": 0, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 42}
        }),
    )
    .await;
    let parts = vec![
        DecisionPart::text("Broken screen"),
        DecisionPart::image("https://example.com/a.png"),
        DecisionPart::json(json!({"order": 7})),
    ];
    let later = DecisionChoice::from("later").with_description("ask again");
    let request = DecisionRequest::new(
        "gpt-6-luna",
        vec![
            DecisionInputItem::message("user", parts),
            DecisionInputItem::function_call_output("c1", "ok"),
        ],
        vec![
            DecisionQuestion::predicate("Is it damaged?").with_name("damaged"),
            DecisionQuestion::choice("Refund?", [DecisionChoice::from(true), later]),
            DecisionQuestion::score("How angry?", ["calm", "angry"]),
        ],
    )
    .with_prompt_cache_key("k");
    let response = api.create_decision(&request).await.unwrap();
    assert_eq!(response.usage.input_tokens_details.cache_write_tokens, 2);
    assert_eq!(response.answers[0].name(), Some("damaged"));
    let DecisionAnswer::Choice { choice, .. } = &response.answers[1] else {
        panic!("{:?}", response.answers[1]);
    };
    assert_eq!(*choice, ChoiceValue::Bool(true));
    assert!(matches!(
        response.answers[2],
        DecisionAnswer::Refusal { .. }
    ));

    server.reset().await;
    Mock::given(path("/v1/decisions"))
        .respond_with(ResponseTemplate::new(400).set_body_json(
            json!({"error": {"message": "bad model", "type": "invalid_request_error"}}),
        ))
        .mount(&server)
        .await;
    assert!(matches!(
        api.create_decision(&request).await,
        Err(OpenAIError::Api {
            status_code: 400,
            ..
        })
    ));
}

#[tokio::test]
async fn stored_chat_completions_are_managed() {
    let server = MockServer::start().await;
    let api: StoredChatCompletionsApi = api(&server);
    let completion = json!({
        "object": "chat.completion", "id": "chatcmpl-1", "model": "gpt-6.3-astra", "created": 1738960610,
        "request_id": "req_1", "tool_choice": null, "seed": 4944116822809979520_i64, "top_p": 1.0,
        "usage": {"total_tokens": 31, "completion_tokens": 18, "prompt_tokens": 13},
        "system_fingerprint": "fp_1", "service_tier": "default", "metadata": {"foo": "bar"},
        "choices": [{"index": 0, "finish_reason": "stop", "logprobs": null,
            "message": {"content": "Mind of circuits", "role": "assistant", "tool_calls": null, "function_call": null}}]
    });
    answer(
        &server,
        "GET",
        "/v1/chat/completions",
        json!({"object": "list", "data": [completion], "first_id": "chatcmpl-1", "last_id": "chatcmpl-1", "has_more": false}),
    )
    .await;
    let params = ListStoredChatCompletionsParams::new(StandardListParams {
        limit: Some(2),
        ..Default::default()
    })
    .with_model("gpt-6.3-astra")
    .with_metadata("foo", "bar");
    let list = api.list(&params).await.unwrap();
    let stored = &list.data[0];
    assert_eq!(
        stored.choices[0].message.content.as_deref(),
        Some("Mind of circuits")
    );
    assert_eq!(stored.extra["seed"], 4944116822809979520_i64);
    assert_eq!(
        last_query(&server).await,
        pairs(&[
            ("limit", "2"),
            ("model", "gpt-6.3-astra"),
            ("metadata[foo]", "bar")
        ])
    );

    answer(
        &server,
        "GET",
        "/v1/chat/completions/chatcmpl-1",
        completion.clone(),
    )
    .await;
    api.retrieve("chatcmpl-1").await.unwrap();
    answer_body(
        &server,
        "/v1/chat/completions/chatcmpl-1",
        json!({"metadata": {"a": "b"}}),
        completion,
    )
    .await;
    let metadata = HashMap::from([("a".to_string(), "b".to_string())]);
    api.update_metadata("chatcmpl-1", &metadata).await.unwrap();
    answer(
        &server,
        "GET",
        "/v1/chat/completions/chatcmpl-1/messages",
        json!({"object": "list", "first_id": "m-0", "last_id": "m-0", "has_more": false, "data": [
            {"id": "m-0", "role": "user", "content": "write a haiku", "name": null, "content_parts": null}]}),
    )
    .await;
    let messages = api
        .list_messages("chatcmpl-1", &StandardListParams::default())
        .await
        .unwrap();
    assert_eq!(messages.data[0].content.as_deref(), Some("write a haiku"));
    answer(
        &server,
        "DELETE",
        "/v1/chat/completions/chatcmpl-1",
        json!({"object": "chat.completion.deleted", "id": "chatcmpl-1", "deleted": true}),
    )
    .await;
    assert!(api.delete("chatcmpl-1").await.unwrap().deleted);
    assert!(api.retrieve("missing").await.is_err());
}

#[tokio::test]
async fn legacy_completions_are_created_and_streamed() {
    let server = MockServer::start().await;
    let api: CompletionsApi = api(&server);
    let completion = json!({"id": "cmpl-1", "object": "text_completion", "created": 1, "model": "m",
        "choices": [{"text": " test", "index": 0, "logprobs": null, "finish_reason": "length"}],
        "usage": {"prompt_tokens": 5, "completion_tokens": 7, "total_tokens": 12}});
    answer_body(
        &server,
        "/v1/completions",
        json!({"model": "m", "prompt": "Say this is a test", "max_tokens": 7, "temperature": 0.0}),
        completion.clone(),
    )
    .await;
    let request = CompletionRequest::new("m", "Say this is a test")
        .with_max_tokens(7)
        .with_temperature(0.0);
    let reply = api.create_completion(&request).await.unwrap();
    assert_eq!(reply.choices[0].text, " test");
    assert_eq!(reply.usage.unwrap().total_tokens, 12);

    server.reset().await;
    let error = json!({"error": {"message": "overloaded", "type": "server_error"}});
    let stream = format!("data: {completion}\n\ndata: {error}\n\ndata: [DONE]\n\n");
    Mock::given(method("POST"))
        .and(path("/v1/completions"))
        .and(body_json(
            json!({"model": "m", "prompt": ["a", "b"], "stream": true}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_raw(stream, "text/event-stream"))
        .expect(1)
        .mount(&server)
        .await;
    let request = CompletionRequest::new("m", vec!["a".to_string(), "b".to_string()]);
    let parts: Vec<_> = api
        .create_completion_stream(&request)
        .await
        .unwrap()
        .collect()
        .await;
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].as_ref().unwrap().choices[0].text, " test");
    assert!(matches!(&parts[1], Err(OpenAIError::Streaming(m)) if m.contains("overloaded")));
}
