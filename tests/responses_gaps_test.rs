#![allow(clippy::pedantic, clippy::nursery)]
//! Responses fields, options, events and endpoints added for spec 2.3.0

use futures::StreamExt;
use httpmock::{Method, prelude::*};
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::{ApiClientConstructors, StandardListParams};
use openai_rust_sdk::api::responses_v2::{BetaResponsesApi, ResponsesApiV2};
use openai_rust_sdk::models::gpt5::{PromptCacheOptions, PromptCacheTtl, ReasoningConfig};
use openai_rust_sdk::models::responses_v2::{
    AccessPrograms, BackgroundOptions, CacheMissReason, CompactResponseRequest, CompletionWindow,
    CreateResponseRequest, CyberAccessProgram, ImageContextCompression, IncompleteReason,
    ModerationMode, ModerationOptions, ModerationOutcome, MultiAgentAction, MultiAgentConfig,
    MultiAgentItem, PromptCacheDiagnostics, ResponseCreateOptions, ResponseImageOptions,
    ResponseInclude, ResponseItem, ResponseObject, ResponseStatus, ResponseStreamEnvelope,
    ResponseStreamEvent, RetrieveResponseOptions, ServiceTier, ShellOutcome, StorageRouting,
};
use serde_json::{Value, json};

fn stable(server: &MockServer) -> ResponsesApiV2 {
    ResponsesApiV2::new_with_base_url("test-key".to_owned(), server.base_url()).unwrap()
}

fn beta(server: &MockServer) -> BetaResponsesApi {
    BetaResponsesApi::new_with_base_url("test-key".to_owned(), server.base_url()).unwrap()
}

fn sse(events: &[Value]) -> String {
    let mut body: String = events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            )
        })
        .collect();
    body.push_str("data: [DONE]\n\n");
    body
}

/// The documented reply, with only the required fields
fn response() -> Value {
    json!({
        "id": "resp_1", "object": "response", "created_at": 1741476542, "status": "completed",
        "access_programs": null, "error": null, "incomplete_details": null, "instructions": null,
        "model": "gpt-6.2-sol", "parallel_tool_calls": true,
        "output": [{"type": "message", "id": "msg_1", "status": "completed", "role": "assistant",
            "content": [{"type": "output_text", "text": "Hi", "annotations": [], "logprobs": []}]}]
    })
}

fn decode(changes: Value) -> ResponseObject {
    let mut value = response();
    value
        .as_object_mut()
        .unwrap()
        .extend(changes.as_object().unwrap().clone());
    serde_json::from_value(value).unwrap()
}

fn arguments_done() -> Value {
    json!({"type": "response.function_call_arguments.done", "item_id": "fc_1",
        "output_index": 0, "arguments": "{\"city\":\"Oslo\"}", "sequence_number": 5})
}

#[tokio::test]
async fn streamed_function_calls_parse_without_a_name() {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/responses")
                .header("accept", "text/event-stream")
                .json_body(json!({"model": "gpt-6.2-sol", "input": "Weather?", "stream": true}));
            then.status(200)
                .header("content-type", "text/event-stream")
                .body(sse(&[arguments_done()]));
        })
        .await;
    let request = CreateResponseRequest::new_text("gpt-6.2-sol", "Weather?");

    let mut typed = stable(&server).stream_response(&request).await.unwrap();
    let ResponseStreamEvent::FunctionCallArgumentsDone {
        name, arguments, ..
    } = typed.next().await.unwrap().unwrap()
    else {
        panic!("wrong event")
    };
    assert_eq!((name, arguments.as_str()), (None, "{\"city\":\"Oslo\"}"));
    assert!(typed.next().await.is_none());

    let mut envelopes = stable(&server)
        .stream_response_envelopes(&request)
        .await
        .unwrap();
    let envelope = envelopes.next().await.unwrap().unwrap();
    assert_eq!(envelope.payload, arguments_done());
    assert_eq!(envelope.item_id(), Some("fc_1"));
    mock.assert_calls_async(2).await;

    let mut named = arguments_done();
    named["name"] = json!("weather");
    assert!(matches!(
        ResponseStreamEnvelope::from_payload(named).unwrap().event,
        ResponseStreamEvent::FunctionCallArgumentsDone { name: Some(name), .. } if name == "weather"
    ));
}

#[test]
fn usage_reports_cache_writes_and_keeps_new_metrics() {
    let usage = json!({
        "input_tokens": 100, "output_tokens": 5, "total_tokens": 105, "future_tokens": 1,
        "input_tokens_details": {"cached_tokens": 10, "cache_write_tokens": 80, "future": 2,
            "cache_write_tokens_details": {"ttl_30m_tokens": 30, "ttl_12h_tokens": 50}},
        "output_tokens_details": {"reasoning_tokens": 3, "future": 4}
    });
    let usage = decode(json!({"usage": usage})).usage.unwrap();
    assert_eq!(usage.extra["future_tokens"], 1);
    let input = usage.input_tokens_details.unwrap();
    assert_eq!(input.cache_write_tokens, Some(80));
    assert_eq!(input.extra["future"], 2);
    let writes = input.cache_write_tokens_details.unwrap();
    assert_eq!((writes.ttl_30m_tokens, writes.ttl_12h_tokens), (30, 50));
    assert_eq!(usage.output_tokens_details.unwrap().extra["future"], 4);
}

#[test]
fn replies_decode_values_that_the_types_do_not_model() {
    let response = decode(json!({"status": "paused", "created_at": 1741476542.5}));
    assert_eq!(response.status, ResponseStatus::Unknown);
    assert_eq!(response.created_at, 1_741_476_542);

    let item = json!({"type": "additional_tools", "id": "at_1", "role": "tool", "tools": []});
    let decoded: ResponseItem = serde_json::from_value(item.clone()).unwrap();
    assert!(decoded.role.is_none());
    assert_eq!(decoded.extra["role"], "tool");
    assert_eq!(serde_json::to_value(decoded).unwrap(), item);

    let reasoning: ResponseItem = serde_json::from_value(
        json!({"type": "reasoning", "id": "rs_1", "summary": [], "content": null}),
    )
    .unwrap();
    assert!(reasoning.content.is_empty());
}

#[test]
fn reply_details_are_typed() {
    let response = decode(json!({
        "status": "incomplete",
        "incomplete_details": {"reason": "content_filter"},
        "completed_at": 1741476543,
        "conversation": {"id": "conv_1"},
        "service_tier": "ultrafast",
        "access_programs": {"cyber": "daybreak_blue"},
        "image": {"context_compression": "enabled"},
        "prompt_cache_diagnostics": {"type": "cache_miss", "reason": "tools_changed",
            "cache_missed_tokens": 900},
        "input_transformations": [{"type": "reasoning", "id": "rs_1", "action": "removed",
            "reason": "model_mismatch"}],
        "moderation": {
            "input": {"type": "moderation_result", "model": "omni-moderation-latest",
                "flagged": false, "categories": {"violence": false},
                "category_scores": {"violence": 0.01},
                "category_applied_input_types": {"violence": ["text"]}},
            "output": {"type": "error", "code": "unavailable", "message": "try again"}
        },
        "tool_usage": {
            "image_gen": {"input_tokens": 1, "output_tokens": 2, "total_tokens": 3,
                "input_tokens_details": {"text_tokens": 1, "image_tokens": 0}},
            "web_search": {"num_requests": 2}
        }
    }));
    assert_eq!(
        response.incomplete_reason(),
        Some(IncompleteReason::ContentFilter)
    );
    assert_eq!(response.completed_at(), Some(1_741_476_543));
    assert_eq!(response.conversation_id(), Some("conv_1"));
    assert_eq!(response.service_tier(), Some("ultrafast"));
    assert_eq!(
        response.access_programs().unwrap().cyber,
        Some(CyberAccessProgram::DaybreakBlue)
    );
    assert_eq!(
        response.image_options().unwrap().context_compression,
        Some(ImageContextCompression::Enabled)
    );
    assert_eq!(
        response.prompt_cache_diagnostics(),
        Some(PromptCacheDiagnostics::CacheMiss {
            reason: CacheMissReason::ToolsChanged,
            cache_missed_tokens: 900,
            comparison_reusable_tokens: None,
        })
    );
    assert_eq!(response.input_transformations()[0].id, "rs_1");
    let moderation = response.moderation().unwrap();
    assert!(matches!(
        moderation.input,
        ModerationOutcome::Result { flagged: false, .. }
    ));
    assert!(matches!(moderation.output, ModerationOutcome::Error { .. }));
    assert_eq!(response.tool_usage().unwrap().web_search.num_requests, 2);

    let empty = decode(json!({}));
    assert!(empty.incomplete_reason().is_none());
    assert!(empty.moderation().is_none());
    assert!(empty.input_transformations().is_empty());
}

#[tokio::test]
async fn create_sends_the_current_options() {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST).path("/v1/responses").json_body(json!({
                "model": "gpt-6.2-sol", "input": "Hello", "background": true,
                "service_tier": "fast",
                "reasoning": {"experimental": {"persistent": {"deadline": "24h"}}},
                "prompt_cache_options": {"ttl": "12h", "prewarm": true,
                    "comparison_response_id": "resp_0"},
                "moderation": {"model": "omni-moderation-latest",
                    "policy": {"input": {"mode": "block"}, "output": {"mode": "score"}}},
                "background_options": {"completion_window": "2h", "continuation_id": "nightly"},
                "access_programs": {"cyber": "daybreak_blue"},
                "image": {"context_compression": "disabled"},
                "storage_routing": {"routing_key": "eu"},
                "future_field": [1]
            }));
            then.status(200).json_body(response());
        })
        .await;
    let mut request = CreateResponseRequest::new_text("gpt-6.2-sol", "Hello")
        .with_background(true)
        .with_service_tier(ServiceTier::Fast)
        .with_prompt_cache_options(
            PromptCacheOptions::default()
                .with_ttl(PromptCacheTtl::TwelveHours)
                .with_prewarm(true)
                .with_comparison_response_id("resp_0"),
        );
    request.reasoning = Some(ReasoningConfig::persistent_24h());
    let options = ResponseCreateOptions::new()
        .with_moderation(
            ModerationOptions::new("omni-moderation-latest")
                .with_input_mode(ModerationMode::Block)
                .with_output_mode(ModerationMode::Score),
        )
        .with_background_options(
            BackgroundOptions::new()
                .with_completion_window(CompletionWindow::TwoHours)
                .with_continuation_id("nightly"),
        )
        .with_access_programs(AccessPrograms::new().with_cyber(CyberAccessProgram::DaybreakBlue))
        .with_image(
            ResponseImageOptions::new().with_context_compression(ImageContextCompression::Disabled),
        )
        .with_storage_routing(StorageRouting::new().with_routing_key("eu"))
        .with_extra("future_field", json!([1]));
    let created = stable(&server)
        .create_response_with_options(&request, &options)
        .await
        .unwrap();
    assert_eq!(created.output_text(), "Hi");
    mock.assert_async().await;

    for (tier, wire) in [
        (ServiceTier::Ultrafast, "ultrafast"),
        (ServiceTier::Scale, "scale"),
    ] {
        assert_eq!(serde_json::to_value(tier).unwrap(), wire);
    }
}

#[tokio::test]
async fn compaction_and_counting_send_the_conversation_settings() {
    let server = MockServer::start_async().await;
    let compact = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/responses/compact")
                .json_body(json!({
                    "model": "gpt-6.2-sol", "input": "Hello", "safety_identifier": "user_1",
                    "tools": [{"type": "function", "name": "f"}], "reasoning": {"effort": "low"},
                    "image": {"context_compression": "auto"}
                }));
            then.status(200).json_body(json!({
                "id": "resp_1", "object": "response.compaction", "created_at": 1,
                "safety_identifier": null, "output": [],
                "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2,
                    "input_tokens_details": {"cached_tokens": 0, "cache_write_tokens": 0},
                    "output_tokens_details": {"reasoning_tokens": 0}}
            }));
        })
        .await;
    let count = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/responses/input_tokens")
                .json_body(json!({"model": "gpt-6.2-sol", "input": "Hello",
                    "access_programs": {"cyber": "standard"}}));
            then.status(200)
                .json_body(json!({"object": "response.input_tokens", "input_tokens": 7}));
        })
        .await;
    let api = stable(&server);
    let request = CompactResponseRequest::new("gpt-6.2-sol", "Hello")
        .with_safety_identifier("user_1")
        .with_tools(vec![json!({"type": "function", "name": "f"})])
        .with_reasoning(ReasoningConfig::low())
        .with_image(
            ResponseImageOptions::new().with_context_compression(ImageContextCompression::Auto),
        );
    assert_eq!(api.compact_context(&request).await.unwrap().id, "resp_1");
    let options = ResponseCreateOptions::new()
        .with_access_programs(AccessPrograms::new().with_cyber(CyberAccessProgram::Standard))
        .with_storage_routing(StorageRouting::new().with_routing_key("not counted"));
    let request = CreateResponseRequest::new_text("gpt-6.2-sol", "Hello");
    let counted = api
        .count_input_tokens_with_options(&request, &options)
        .await
        .unwrap();
    assert_eq!(counted.input_tokens, 7);
    compact.assert_async().await;
    count.assert_async().await;

    let mut request = CreateResponseRequest::new_text("gpt-6.2-sol", "Hello")
        .with_safety_identifier("user_1")
        .with_enhanced_tools(vec![
            openai_rust_sdk::models::tools::EnhancedTool::WebSearchPreview,
        ]);
    request.reasoning = Some(ReasoningConfig::high());
    // Compaction has no `prewarm` and `comparison_response_id`.
    request.prompt_cache_options = Some(
        PromptCacheOptions::default()
            .with_ttl(PromptCacheTtl::ThirtyMinutes)
            .with_prewarm(true)
            .with_comparison_response_id("resp_0"),
    );
    let compaction = CompactResponseRequest::try_from(&request).unwrap();
    assert_eq!(
        compaction.to_payload().unwrap(),
        json!({"model": "gpt-6.2-sol", "input": "Hello", "safety_identifier": "user_1",
            "tools": [{"type": "web_search_preview"}], "reasoning": {"effort": "high"},
            "prompt_cache_options": {"ttl": "30m"}})
    );
    // Nor does it take the longer retention.
    request.prompt_cache_options =
        Some(PromptCacheOptions::default().with_ttl(PromptCacheTtl::TwelveHours));
    let compaction = CompactResponseRequest::try_from(&request).unwrap();
    let payload = compaction.to_payload().unwrap();
    assert_eq!(payload["prompt_cache_options"], json!({}));
}

#[tokio::test]
async fn a_compaction_is_finished() {
    let server = MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.method(POST).path("/v1/responses/compact");
            then.status(200).json_body(json!({
                "id": "resp_1", "object": "response.compaction", "created_at": 1, "output": []}));
        })
        .await;
    let request = CreateResponseRequest::new_text("gpt-6.2-sol", "Hello");
    let reply = stable(&server).compact_response(&request).await.unwrap();
    assert_eq!(reply.status, ResponseStatus::Completed);
}

/// Every hosted tool, audio, annotation, shell and compaction event of the spec
fn hosted_events() -> Vec<Value> {
    let call = json!({"item_id": "item_1", "output_index": 1, "sequence_number": 3});
    let shell = json!({"output_index": 1, "command_index": 0, "sequence_number": 3});
    let shell_output = json!({"item_id": "item_1", "output_index": 1, "command_index": 0,
        "sequence_number": 3});
    let mut events = Vec::new();
    let mut add = |kind: &str, base: &Value, fields: Value| {
        let mut event = base.clone();
        let event_fields = event.as_object_mut().unwrap();
        event_fields.insert("type".into(), format!("response.{kind}").into());
        event_fields.extend(fields.as_object().unwrap().clone());
        events.push(event);
    };
    for (tool, states) in [
        (
            "code_interpreter_call",
            ["in_progress", "interpreting", "completed"],
        ),
        (
            "file_search_call",
            ["in_progress", "searching", "completed"],
        ),
        ("web_search_call", ["in_progress", "searching", "completed"]),
        (
            "image_generation_call",
            ["in_progress", "generating", "completed"],
        ),
        ("mcp_call", ["in_progress", "completed", "failed"]),
        ("mcp_list_tools", ["in_progress", "completed", "failed"]),
    ] {
        for state in states {
            add(&format!("{tool}.{state}"), &call, json!({}));
        }
    }
    add("compaction.compacting", &call, json!({}));
    let delta = json!({"delta": "abc"});
    add("code_interpreter_call_code.delta", &call, delta.clone());
    add("mcp_call_arguments.delta", &call, delta.clone());
    add(
        "code_interpreter_call_code.done",
        &call,
        json!({"code": "print(1)"}),
    );
    add("mcp_call_arguments.done", &call, json!({"arguments": "{}"}));
    add(
        "image_generation_call.partial_image",
        &call,
        json!({"partial_image_index": 0, "partial_image_b64": "aGk=", "size": "1024x1024"}),
    );
    add(
        "output_text.annotation.added",
        &call,
        json!({"content_index": 0, "annotation_index": 0, "annotation": {"type": "url_citation",
            "url": "https://example.com", "title": "Example", "start_index": 0, "end_index": 2}}),
    );
    let audio = json!({"sequence_number": 3});
    add("audio.delta", &audio, delta.clone());
    add("audio.done", &audio, json!({}));
    add("audio.transcript.delta", &audio, delta.clone());
    add("audio.transcript.done", &audio, json!({}));
    add("shell_call_command.added", &shell, json!({"command": "ls"}));
    add("shell_call_command.delta", &shell, delta);
    add("shell_call_command.done", &shell, json!({"command": "ls"}));
    add(
        "shell_call_output_content.delta",
        &shell_output,
        json!({"delta": {"stdout": "a.txt"}}),
    );
    add(
        "shell_call_output_content.done",
        &shell_output,
        json!({"output": [
            {"stdout": "a.txt", "stderr": "", "outcome": {"type": "exit", "exit_code": 0}},
            {"stdout": "", "stderr": "", "outcome": {"type": "timeout"}}
        ]}),
    );
    events
}

#[test]
fn every_hosted_event_is_typed_and_lossless() {
    let events = hosted_events();
    assert_eq!(events.len(), 34);
    for event in events {
        let envelope = ResponseStreamEnvelope::from_payload(event.clone()).unwrap();
        assert!(
            !matches!(envelope.event, ResponseStreamEvent::Unknown),
            "{}",
            envelope.event_type
        );
        assert_eq!(serde_json::to_value(&envelope.event).unwrap(), event);
        assert_eq!(envelope.sequence_number, Some(3));
        let mut incomplete = event;
        let fields = incomplete.as_object_mut().unwrap();
        fields.retain(|name, _| matches!(name.as_str(), "type" | "sequence_number"));
        let optional =
            envelope.event_type.contains("audio") && envelope.event_type.ends_with("done");
        assert_eq!(
            ResponseStreamEnvelope::from_payload(incomplete).is_ok(),
            optional
        );
    }
}

#[test]
fn hosted_event_payloads_are_readable() {
    let decode = |kind: &str| {
        let event = hosted_events()
            .into_iter()
            .find(|event| event["type"] == format!("response.{kind}"))
            .unwrap();
        ResponseStreamEnvelope::from_payload(event).unwrap().event
    };
    assert!(matches!(
        decode("mcp_call.failed"),
        ResponseStreamEvent::McpCallFailed(call) if call.item_id == "item_1"
    ));
    assert!(matches!(
        decode("image_generation_call.partial_image"),
        ResponseStreamEvent::ImageGenerationCallPartialImage(image)
            if image.partial_image_b64 == "aGk=" && image.size.as_deref() == Some("1024x1024")
    ));
    assert!(matches!(
        decode("output_text.annotation.added"),
        ResponseStreamEvent::OutputTextAnnotationAdded(added)
            if added.annotation.as_ref().unwrap().extra["title"] == "Example"
    ));
    assert!(matches!(
        decode("shell_call_output_content.done"),
        ResponseStreamEvent::ShellCallOutputContentDone(done)
            if done.output[0].outcome == ShellOutcome::Exit { exit_code: 0 }
                && done.output[1].outcome == ShellOutcome::Timeout
    ));
}

#[tokio::test]
async fn a_background_stream_resumes_after_an_event() {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(GET)
                .path("/v1/responses/resp%201")
                .header("accept", "text/event-stream")
                .query_param("stream", "true")
                .query_param("starting_after", "41")
                .query_param("include_obfuscation", "false")
                .query_param("include", "web_search_call.results")
                .query_param("include", "reasoning.encrypted_content");
            then.status(200)
                .header("content-type", "text/event-stream")
                .body(sse(&[
                    json!({"type": "response.completed", "response": response(),
                    "sequence_number": 42}),
                ]));
        })
        .await;
    let options = RetrieveResponseOptions::new()
        .with_include(vec![
            ResponseInclude::WebSearchResults,
            ResponseInclude::EncryptedReasoning,
        ])
        .with_starting_after(41_u64)
        .with_include_obfuscation(false);
    let events: Vec<_> = stable(&server)
        .resume_response_stream("resp 1", &options)
        .await
        .unwrap()
        .collect()
        .await;
    assert_eq!(events.len(), 1);
    let event = events[0].as_ref().unwrap();
    assert_eq!(event.sequence_number, Some(42));
    assert!(matches!(
        event.event,
        ResponseStreamEvent::ResponseCompleted { .. }
    ));
    mock.assert_async().await;

    let missing = stable(&server)
        .resume_response_stream("resp_missing", &RetrieveResponseOptions::new())
        .await;
    assert!(matches!(
        missing.err().unwrap(),
        OpenAIError::ApiError { status: 404, .. }
    ));
}

#[tokio::test]
async fn include_is_sent_once_per_value() {
    let server = MockServer::start_async().await;
    let retrieve = server
        .mock_async(|when, then| {
            when.method(GET)
                .path("/v1/responses/resp_1")
                .query_param("include", "file_search_call.results")
                .query_param("include", "message.output_text.logprobs");
            then.status(200).json_body(response());
        })
        .await;
    let items = server
        .mock_async(|when, then| {
            when.method(GET)
                .path("/v1/responses/resp_1/input_items")
                .query_param("limit", "2")
                .query_param("include", "message.input_image.image_url");
            then.status(200)
                .json_body(json!({"object": "list", "data": [
                {"type": "message", "id": "msg_1", "role": "user", "content": []}],
                "first_id": "msg_1", "last_id": "msg_1", "has_more": false}));
        })
        .await;
    let api = stable(&server);
    let include = vec![
        ResponseInclude::FileSearchResults.as_str().to_string(),
        ResponseInclude::OutputTextLogprobs.as_str().to_string(),
    ];
    api.retrieve_response("resp_1", Some(include))
        .await
        .unwrap();
    let params = StandardListParams {
        limit: Some(2),
        ..Default::default()
    };
    let page = api
        .list_response_input_items_with_include(
            "resp_1",
            &params,
            &[ResponseInclude::InputImageUrls],
        )
        .await
        .unwrap();
    assert_eq!(page.data.len(), 1);
    retrieve.assert_async().await;
    items.assert_async().await;
}

fn multi_agent_response() -> Value {
    let agent = json!({"agent_name": "/root/reviewer"});
    let mut value = response();
    value["output"] = json!([
        {"type": "multi_agent_call", "id": "mac_1", "call_id": "call_1", "action": "spawn_agent",
            "arguments": "{\"task\":\"review\"}", "agent": {"agent_name": "/root"}},
        {"type": "multi_agent_call_output", "id": "mao_1", "call_id": "call_1",
            "action": "spawn_agent", "output": [{"type": "output_text", "text": "started"}]},
        {"type": "agent_message", "id": "am_1", "author": "/root/reviewer", "recipient": "/root",
            "content": [{"type": "encrypted_content", "encrypted_content": "opaque"}],
            "agent": agent},
        {"type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
            "content": [{"type": "output_text", "text": "Done"}]}
    ]);
    value
}

#[tokio::test]
async fn the_beta_client_creates_multi_agent_responses() {
    let server = MockServer::start_async().await;
    let body = json!({"model": "gpt-6.2-sol", "input": "Review",
        "multi_agent": {"enabled": true, "max_concurrent_subagents": 2}});
    let create = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/responses")
                .query_param("beta", "true")
                .header("openai-beta", "responses_multi_agent=v1")
                .json_body(body.clone());
            then.status(200).json_body(multi_agent_response());
        })
        .await;
    let mut streaming = body.clone();
    streaming["stream"] = json!(true);
    let stream = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/responses")
                .query_param("beta", "true")
                .header("openai-beta", "responses_multi_agent=v1")
                .json_body(streaming.clone());
            then.status(200)
                .header("content-type", "text/event-stream")
                .body(sse(&[json!({"type": "response.output_text.delta",
                    "item_id": "msg_1", "output_index": 3, "content_index": 0, "delta": "Do",
                    "logprobs": [], "sequence_number": 9,
                    "agent": {"agent_name": "/root/reviewer"}})]));
        })
        .await;
    let api = beta(&server);
    let request = CreateResponseRequest::new_text("gpt-6.2-sol", "Review");
    let options = ResponseCreateOptions::new()
        .with_multi_agent(MultiAgentConfig::enabled().with_max_concurrent_subagents(2));

    let created = api.create_response(&request, &options).await.unwrap();
    let items: Vec<_> = created
        .output
        .iter()
        .map(ResponseItem::multi_agent_item)
        .collect();
    assert!(
        matches!(&items[0], Some(MultiAgentItem::MultiAgentCall(call))
        if call.action == MultiAgentAction::SpawnAgent && call.arguments.contains("review"))
    );
    assert!(
        matches!(&items[1], Some(MultiAgentItem::MultiAgentCallOutput(result))
        if result.output[0].text.as_deref() == Some("started"))
    );
    assert!(
        matches!(&items[2], Some(MultiAgentItem::AgentMessage(message))
        if message.recipient == "/root"
            && message.content[0].extra["encrypted_content"] == "opaque")
    );
    assert!(items[3].is_none());
    assert_eq!(created.output[2].agent_name(), Some("/root/reviewer"));
    assert_eq!(
        serde_json::to_value(&created.output).unwrap(),
        multi_agent_response()["output"]
    );

    let mut events = api.stream_response(&request, &options).await.unwrap();
    let event = events.next().await.unwrap().unwrap();
    assert_eq!(event.agent_name(), Some("/root/reviewer"));
    assert_eq!(event.content_index(), Some(0));
    assert_eq!(event.logprobs().map(Vec::len), Some(0));
    create.assert_async().await;
    stream.assert_async().await;
}

#[tokio::test]
async fn the_beta_client_covers_stored_responses() {
    let server = MockServer::start_async().await;
    let mock = |method: Method, path: &'static str, reply: Value| {
        server.mock(move |when, then| {
            when.method(method)
                .path(path)
                .query_param("beta", "true")
                .query_param_missing("stream")
                .header("openai-beta", "responses_multi_agent=v1");
            then.status(200).json_body(reply);
        })
    };
    let mocks = [
        mock(GET, "/v1/responses/resp_1", multi_agent_response()),
        mock(
            DELETE,
            "/v1/responses/resp_1",
            json!({"id": "resp_1", "object": "response.deleted", "deleted": true}),
        ),
        mock(POST, "/v1/responses/resp_1/cancel", response()),
        mock(
            POST,
            "/v1/responses/compact",
            json!({"id": "resp_2", "object": "response.compaction", "created_at": 1, "output": [],
                "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2,
                    "input_tokens_details": {}, "output_tokens_details": {}}}),
        ),
        mock(
            POST,
            "/v1/responses/input_tokens",
            json!({"object": "response.input_tokens", "input_tokens": 3}),
        ),
        mock(
            GET,
            "/v1/responses/resp_1/input_items",
            json!({"object": "list", "data": multi_agent_response()["output"], "has_more": false,
                "first_id": "mac_1", "last_id": "msg_1"}),
        ),
    ];
    let resumed = server.mock(|when, then| {
        when.method(GET)
            .path("/v1/responses/resp_1")
            .query_param("beta", "true")
            .query_param("stream", "true")
            .header("openai-beta", "responses_multi_agent=v1");
        then.status(200)
            .header("content-type", "text/event-stream")
            .body(sse(&[arguments_done()]));
    });
    let api = beta(&server);
    let request = CreateResponseRequest::new_text("gpt-6.2-sol", "Hello");
    let stored = api.retrieve_response("resp_1", &[]).await.unwrap();
    assert_eq!(stored.output.len(), 4);
    assert!(api.delete_response("resp_1").await.unwrap().deleted);
    api.cancel_response("resp_1").await.unwrap();
    let compaction = CompactResponseRequest::new("gpt-6.2-sol", "Hello");
    assert_eq!(api.compact_context(&compaction).await.unwrap().id, "resp_2");
    let counted = api
        .count_input_tokens(&request, &ResponseCreateOptions::new())
        .await
        .unwrap();
    assert_eq!(counted.input_tokens, 3);
    let items = api
        .list_response_input_items("resp_1", &StandardListParams::default(), &[])
        .await
        .unwrap();
    assert!(items.data[0].multi_agent_item().is_some());
    let events = api
        .resume_response_stream("resp_1", &RetrieveResponseOptions::new())
        .await
        .unwrap();
    assert_eq!(events.count().await, 1);
    for mock in &mocks {
        mock.assert();
    }
    resumed.assert();
}

#[tokio::test]
async fn beta_errors_keep_their_status() {
    let server = MockServer::start_async().await;
    server.mock(|when, then| {
        when.path("/v1/responses");
        then.status(400)
            .json_body(json!({"error": {"message": "unknown beta",
            "type": "invalid_request_error", "code": null, "param": "multi_agent"}}));
    });
    let request = CreateResponseRequest::new_text("gpt-6.2-sol", "Hello");
    let error = beta(&server)
        .create_response(&request, &ResponseCreateOptions::new())
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        OpenAIError::Api {
            status_code: 400,
            ..
        }
    ));
}
