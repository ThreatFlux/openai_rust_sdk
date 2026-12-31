//! Legacy shaped clients on top of `/v1/responses`: `GPT5Api`, and `FunctionsApi` for the
//! models that can't call functions through Chat Completions.

#![allow(clippy::pedantic, clippy::nursery)]

use futures::StreamExt;
use httpmock::Mock;
use httpmock::prelude::*;
use openai_rust_sdk::api::functions::{FunctionConfig, FunctionsApi};
use openai_rust_sdk::api::gpt5::GPT5Api;
use openai_rust_sdk::api::streaming::{FunctionStreamEvent, StreamingApi};
use openai_rust_sdk::client::OpenAIClient;
use openai_rust_sdk::error::OpenAIError;
use openai_rust_sdk::models::functions::{
    CustomTool, FunctionCall, FunctionCallOutput, FunctionTool, Tool, ToolChoice,
};
use openai_rust_sdk::models::gpt5::{ReasoningConfig, ReasoningEffort};
use openai_rust_sdk::models::responses::{Message, ResponseRequest, ResponseResult};
use serde_json::{Value, json};

const RESPONSES: &str = "/v1/responses";
const CHAT: &str = "/v1/chat/completions";

/// A response object with this status and output
fn response(id: &str, status: &str, output: Value) -> Value {
    json!({"id": id, "object": "response", "created_at": 1, "status": status,
        "model": "gpt-6-luna", "error": null, "incomplete_details": null, "output": output,
        "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2}})
}

fn text_item(text: &str) -> Value {
    json!({"type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
        "content": [{"type": "output_text", "text": text, "annotations": []}]})
}

fn function_item(call_id: &str, city: &str) -> Value {
    json!({"type": "function_call", "id": format!("fc_{call_id}"), "call_id": call_id,
        "name": "get_weather", "arguments": format!("{{\"city\":\"{city}\"}}"),
        "status": "completed"})
}

fn custom_item(input: &str) -> Value {
    json!({"type": "custom_tool_call", "id": "ctc_1", "call_id": "call_sql", "name": "run_sql",
        "input": input})
}

/// A chat completion with this message
fn completion(message: Value) -> Value {
    json!({"id": "chatcmpl_1", "object": "chat.completion", "created": 1, "model": "gpt-4.1",
        "choices": [{"index": 0, "message": message, "finish_reason": "stop"}]})
}

fn chat_call(call_id: &str, city: &str) -> Value {
    json!({"id": call_id, "type": "function", "function": {
        "name": "get_weather", "arguments": format!("{{\"city\":\"{city}\"}}")}})
}

async fn expect<'a>(server: &'a MockServer, path: &str, body: Value, reply: Value) -> Mock<'a> {
    server
        .mock_async(|when, then| {
            when.method(POST).path(path).json_body(body);
            then.status(200).json_body(reply);
        })
        .await
}

/// The last event of a function stream that ends with this response
async fn stream_ending(reply: &Value) -> ResponseResult {
    let status = reply["status"].as_str().unwrap();
    let event = json!({"type": format!("response.{status}"), "sequence_number": 1,
        "response": reply});
    let server = MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.method(POST).path(RESPONSES);
            then.status(200)
                .header("Content-Type", "text/event-stream")
                .body(format!("event: response.{status}\ndata: {event}\n\n"));
        })
        .await;
    let mut events = StreamingApi::with_base_url("test-key", &server.base_url())
        .unwrap()
        .call_function_stream("gpt-6-luna", "Hi", vec![weather()], None)
        .await
        .unwrap();
    match events.next().await.unwrap().unwrap() {
        FunctionStreamEvent::Completed { response } => response,
        other => panic!("{other:?}"),
    }
}

async fn gpt5_reply(reply: Value) -> Result<Value, OpenAIError> {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST).path(RESPONSES);
            then.status(200).json_body(reply);
        })
        .await;
    let result = GPT5Api::new_with_base_url("test-key".into(), server.base_url())
        .unwrap()
        .create_response(&ResponseRequest::new_text("gpt-6-luna", "Hi"))
        .await;
    mock.assert_async().await;
    result.map(|result| serde_json::to_value(result).unwrap()["choices"][0].clone())
}

fn weather() -> Tool {
    Tool::function(FunctionTool::new(
        "get_weather",
        "Weather",
        json!({"type": "object"}),
    ))
}

fn sql() -> Tool {
    Tool::custom(CustomTool::new("run_sql", "SQL"))
}

fn responses_weather() -> Value {
    json!({"type": "function", "name": "get_weather", "description": "Weather",
        "parameters": {"type": "object"}, "strict": false})
}

fn chat_weather() -> Value {
    json!({"type": "function", "function": {"name": "get_weather", "description": "Weather",
        "parameters": {"type": "object"}, "strict": null}})
}

fn functions(server: &MockServer) -> FunctionsApi {
    FunctionsApi::with_base_url("test-key", &server.base_url()).unwrap()
}

// GPT5Api

#[tokio::test]
async fn failed_and_cancelled_responses_are_errors() {
    let mut failed = response("resp_1", "failed", json!([]));
    failed["error"] =
        json!({"code": "server_error", "message": "The model failed to generate a response."});
    let error = gpt5_reply(failed).await.unwrap_err().to_string();
    assert!(error.contains("resp_1 failed"), "{error}");
    assert!(error.contains("server_error"), "{error}");
    assert!(
        error.contains("The model failed to generate a response."),
        "{error}"
    );

    let error = gpt5_reply(response("resp_2", "cancelled", json!([])))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("resp_2 was cancelled"));
}

/// Statuses of a response that isn't finished, the last one unknown to the crate
const UNFINISHED: [&str; 3] = ["in_progress", "queued", "something_new"];

#[tokio::test]
async fn finish_reasons_follow_the_response_status() {
    for (reason, expected) in [
        ("max_output_tokens", "length"),
        ("content_filter", "content_filter"),
        ("steered", "steered"),
        ("max_messages", "max_messages"),
        ("reasoning_deadline_exceeded", "reasoning_deadline_exceeded"),
        ("something_new", "something_new"),
        ("stop", "incomplete"),
    ] {
        let mut reply = response("resp_1", "incomplete", json!([text_item("Half an ans")]));
        reply["incomplete_details"] = json!({"reason": reason});
        let ended = stream_ending(&reply).await;
        assert!(ended.is_incomplete(), "{reason}");
        assert_eq!(ended.choices[0].finish_reason.as_deref(), Some(expected));
        let choice = gpt5_reply(reply).await.unwrap();
        assert_eq!(choice["finish_reason"], expected);
        assert_eq!(choice["message"]["content"], "Half an ans");
    }

    // A call that was cut off must not look complete.
    let mut reply = response(
        "resp_1",
        "incomplete",
        json!([function_item("call_1", "Par")]),
    );
    reply["incomplete_details"] = json!({"reason": "max_output_tokens"});
    let choice = gpt5_reply(reply).await.unwrap();
    assert_eq!(choice["finish_reason"], "length");

    // Neither must one of a response that isn't finished.
    for status in UNFINISHED {
        let output = json!([function_item("call_1", "Par")]);
        let choice = gpt5_reply(response("resp_1", status, output)).await;
        assert_eq!(choice.unwrap()["finish_reason"], "incomplete", "{status}");
    }

    let choice = gpt5_reply(response("resp_1", "completed", json!([text_item("Done")])))
        .await
        .unwrap();
    assert_eq!(choice["finish_reason"], "stop");
    let mut reply = response("resp_1", "completed", json!([text_item("Done")]));
    assert!(!stream_ending(&reply).await.is_incomplete());

    // A message can be cut off on its own.
    for status in ["incomplete", "in_progress"] {
        reply["output"][0]["status"] = json!(status);
        let ended = stream_ending(&reply).await;
        assert!(ended.is_incomplete(), "{status}");
        let choice = gpt5_reply(reply.clone()).await.unwrap();
        assert_eq!(choice["finish_reason"], "incomplete");
    }
}

#[tokio::test]
async fn custom_tool_calls_keep_their_id_name_and_raw_input() {
    // Also with input that happens to be JSON
    for input in ["SELECT 1;\n", "42", "{\"a\":1}"] {
        let choice = gpt5_reply(response("resp_1", "completed", json!([custom_item(input)])))
            .await
            .unwrap();
        assert_eq!(choice["finish_reason"], "tool_calls");
        assert_eq!(
            choice["message"]["function_calls"],
            json!([{"call_id": "call_sql", "name": "run_sql", "arguments": input}])
        );
        assert_eq!(
            choice["message"]["tool_calls"],
            json!([{"id": "call_sql", "name": "run_sql", "arguments": input}])
        );
    }
}

#[tokio::test]
async fn calls_keep_the_order_of_the_output() {
    let output = json!([
        function_item("call_z", "Oslo"),
        custom_item("x"),
        function_item("call_a", "Rome")
    ]);
    let choice = gpt5_reply(response("resp_1", "completed", output))
        .await
        .unwrap();
    let ids: Vec<_> = choice["message"]["function_calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| call["call_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["call_z", "call_sql", "call_a"]);
}

#[tokio::test]
async fn streaming_is_refused_with_the_method_to_use() {
    let server = MockServer::start_async().await;
    let any = server
        .mock_async(|when, then| {
            when.method(POST);
            then.status(200)
                .json_body(response("resp_1", "completed", json!([])));
        })
        .await;
    let gpt5 = GPT5Api::new_with_base_url("test-key".into(), server.base_url()).unwrap();
    for model in ["gpt-5.6-sol", "gpt-6-luna"] {
        let request = ResponseRequest::new_text(model, "Hi").with_streaming(true);
        let error = gpt5.create_response(&request).await.unwrap_err();
        assert!(matches!(error, OpenAIError::InvalidRequest(_)));
        assert!(
            error
                .to_string()
                .contains("ResponsesApiV2::stream_response")
        );
    }
    for (model, method) in [
        ("gpt-6-luna", "ResponsesApiV2::stream_response"),
        ("gpt-4.1", "StreamingApi::create_function_stream"),
    ] {
        let request = ResponseRequest::new_text(model, "Hi").with_streaming(true);
        let error = functions(&server)
            .create_function_response(&request, &FunctionConfig::new())
            .await
            .unwrap_err();
        assert!(error.to_string().contains(method), "{error}");
    }
    assert_eq!(any.calls_async().await, 0);
}

// FunctionsApi

#[tokio::test]
async fn gpt6_calls_functions_through_responses_over_several_rounds() {
    let server = MockServer::start_async().await;
    let tools = json!([
        responses_weather(),
        {"type": "custom", "name": "run_sql", "description": "SQL"}
    ]);
    let first = expect(
        &server,
        RESPONSES,
        json!({"model": "gpt-6.1-sol", "input": "Weather?", "instructions": "Be brief",
            "max_output_tokens": 500, "reasoning": {"effort": "low"}, "tools": tools,
            "tool_choice": "required", "parallel_tool_calls": true}),
        response(
            "resp_1",
            "completed",
            json!([{"type": "reasoning", "id": "rs_1", "summary": []},
                function_item("call_1", "Paris"), custom_item("SELECT 1")]),
        ),
    )
    .await;
    let second = expect(
        &server,
        RESPONSES,
        json!({"model": "gpt-6.1-sol", "previous_response_id": "resp_1", "input": [
                {"type": "function_call_output", "call_id": "call_1", "output": "20"},
                {"type": "custom_tool_call_output", "call_id": "call_sql", "output": "1"}],
            "instructions": "Be brief", "max_output_tokens": 500, "reasoning": {"effort": "low"},
            "tools": tools}),
        response(
            "resp_2",
            "completed",
            json!([function_item("call_2", "Rome")]),
        ),
    )
    .await;
    let third = expect(
        &server,
        RESPONSES,
        json!({"model": "gpt-6.1-sol", "previous_response_id": "resp_2", "input": [
                {"type": "function_call_output", "call_id": "call_2", "output": "25"}],
            "instructions": "Be brief", "max_output_tokens": 500, "reasoning": {"effort": "low"},
            "tools": tools}),
        response("resp_3", "completed", json!([text_item("Warm")])),
    )
    .await;

    let mut request = ResponseRequest::new_text("gpt-6.1-sol", "Weather?")
        .with_instructions("Be brief")
        .with_max_tokens(500);
    request.reasoning = Some(ReasoningConfig::new(ReasoningEffort::Minimal));
    let config = FunctionConfig::new().with_tools(vec![weather(), sql()]);
    let mut api = functions(&server);

    let forced = config
        .clone()
        .with_tool_choice(ToolChoice::Required)
        .with_parallel_calls(true);
    let result = api
        .create_function_response(&request, &forced)
        .await
        .unwrap();
    assert_eq!(result.content, None);
    assert_eq!(result.function_calls.len(), 2);
    assert_eq!(result.function_calls[0].arguments, "{\"city\":\"Paris\"}");
    assert_eq!(result.function_calls[1].arguments, "SELECT 1");
    assert_eq!(result.response["id"], "resp_1");
    assert_eq!(api.get_pending_calls().len(), 2);

    let results = vec![
        FunctionCallOutput::new("call_1", "20"),
        FunctionCallOutput::new("call_sql", "1"),
    ];
    let result = api
        .submit_function_results(results, &request, &config)
        .await
        .unwrap();
    assert_eq!(result.function_calls[0].call_id, "call_2");
    assert_eq!(api.get_pending_calls().len(), 1);

    let result = api
        .submit_function_results(
            vec![FunctionCallOutput::new("call_2", "25")],
            &request,
            &config,
        )
        .await
        .unwrap();
    assert_eq!(result.content.as_deref(), Some("Warm"));
    assert!(!api.has_pending_calls());
    for mock in [first, second, third] {
        mock.assert_async().await;
    }
}

#[tokio::test]
async fn other_models_call_functions_through_chat_completions_over_several_rounds() {
    let server = MockServer::start_async().await;
    let user = json!({"role": "user", "content": "Weather?"});
    let system = json!({"role": "system", "content": "Be brief"});
    let call = |id: &str, city: &str| json!({"role": "assistant", "content": null, "tool_calls": [chat_call(id, city)]});
    let first = expect(
        &server,
        CHAT,
        json!({"model": "gpt-4.1", "messages": [system, user], "max_tokens": 500,
            "tools": [chat_weather()],
            "tool_choice": {"type": "function", "function": {"name": "get_weather"}}}),
        completion(call("call_1", "Paris")),
    )
    .await;
    let answered = json!([system, user, call("call_1", "Paris"),
        {"role": "tool", "tool_call_id": "call_1", "content": "20"}]);
    let second = expect(
        &server,
        CHAT,
        json!({"model": "gpt-4.1", "messages": answered, "max_tokens": 500,
            "tools": [chat_weather()]}),
        completion(call("call_2", "Rome")),
    )
    .await;
    let mut answered = answered.as_array().unwrap().clone();
    answered.push(call("call_2", "Rome"));
    answered.push(json!({"role": "tool", "tool_call_id": "call_2", "content": "25"}));
    let third = expect(
        &server,
        CHAT,
        json!({"model": "gpt-4.1", "messages": answered, "max_tokens": 500,
            "tools": [chat_weather()]}),
        completion(json!({"role": "assistant", "content": "Warm"})),
    )
    .await;

    // Instructions also go along with message input.
    let request = ResponseRequest::new_messages("gpt-4.1", vec![Message::user("Weather?")])
        .with_instructions("Be brief")
        .with_max_tokens(500);
    let config = FunctionConfig::new().with_tools(vec![weather()]);
    let mut api = functions(&server);
    let forced = config
        .clone()
        .with_tool_choice(ToolChoice::function("get_weather"));
    let result = api
        .create_function_response(&request, &forced)
        .await
        .unwrap();
    assert_eq!(result.function_calls[0].call_id, "call_1");
    for (id, output) in [("call_1", "20"), ("call_2", "25")] {
        let results = vec![FunctionCallOutput::new(id, output)];
        let result = api
            .submit_function_results(results, &request, &config)
            .await
            .unwrap();
        assert_eq!(result.content.is_some(), id == "call_2");
    }
    for mock in [first, second, third] {
        mock.assert_async().await;
    }
}

#[tokio::test]
async fn models_are_sent_to_the_endpoint_that_takes_their_functions() {
    for (model, path) in [
        ("gpt-6.3-astra", RESPONSES),
        ("gpt-6-sol", RESPONSES),
        ("gpt-6-luna", RESPONSES),
        ("gpt-5.4-mini", RESPONSES),
        ("gpt-5.6-sol", RESPONSES),
        ("gpt-5.3-chat-latest", CHAT),
        ("gpt-5", CHAT),
        ("gpt-4.1-mini", CHAT),
        ("o4-mini", CHAT),
    ] {
        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(if path == CHAT {
                    completion(json!({"role": "assistant", "content": "Hi"}))
                } else {
                    response("resp_1", "completed", json!([text_item("Hi")]))
                });
            })
            .await;
        let result = functions(&server)
            .create_function_response(
                &ResponseRequest::new_text(model, "Hi"),
                &FunctionConfig::new(),
            )
            .await
            .unwrap();
        assert_eq!(result.content.as_deref(), Some("Hi"), "{model}");
        mock.assert_async().await;
    }
}

#[tokio::test]
async fn reasoning_models_on_chat_completions_get_their_own_options() {
    let server = MockServer::start_async().await;
    let mock = expect(
        &server,
        CHAT,
        json!({"model": "o4-mini", "messages": [{"role": "user", "content": "Weather?"}],
            "max_completion_tokens": 500, "reasoning_effort": "low", "tool_choice": {
                "type": "allowed_tools", "allowed_tools": {"mode": "auto", "tools": [
                    {"type": "function", "function": {"name": "get_weather"}}]}},
            "tools": [{"type": "function", "function": {"name": "get_weather",
                "description": "Weather", "parameters": {"type": "object"}, "strict": true}}]}),
        completion(json!({"role": "assistant", "content": "Hi"})),
    )
    .await;
    let mut request = ResponseRequest::new_text("o4-mini", "Weather?").with_max_tokens(500);
    request.reasoning = Some(ReasoningConfig::low());
    // Tools of the request count when the configuration has none.
    request.tools = Some(vec![weather()]);
    let config = FunctionConfig::new()
        .with_strict_mode(true)
        .with_tool_choice(ToolChoice::allowed_tools(vec!["get_weather".into()]));
    functions(&server)
        .create_function_response(&request, &config)
        .await
        .unwrap();
    mock.assert_async().await;
}

#[tokio::test]
async fn the_main_client_continues_function_calls_too() {
    let server = MockServer::start_async().await;
    let _first = expect(
        &server,
        RESPONSES,
        json!({"model": "gpt-6-luna", "input": "Weather?", "tools": [responses_weather()]}),
        response(
            "resp_1",
            "completed",
            json!([function_item("call_1", "Paris")]),
        ),
    )
    .await;
    let second = expect(
        &server,
        RESPONSES,
        json!({"model": "gpt-6-luna", "previous_response_id": "resp_1",
            "tools": [responses_weather()], "input": [
                {"type": "function_call_output", "call_id": "call_1", "output": "20"}]}),
        response("resp_2", "completed", json!([text_item("Warm")])),
    )
    .await;
    let client = OpenAIClient::with_base_url("test-key", server.base_url()).unwrap();
    let request = ResponseRequest::new_text("gpt-6-luna", "Weather?");
    let config = FunctionConfig::new().with_tools(vec![weather()]);
    client
        .create_function_response(&request, &config)
        .await
        .unwrap();
    let results = vec![FunctionCallOutput::new("call_1", "20")];
    let result = client
        .submit_function_results(results, &request, &config)
        .await
        .unwrap();
    assert_eq!(result.content.as_deref(), Some("Warm"));
    second.assert_async().await;
}

#[tokio::test]
async fn another_client_can_answer_a_reply_it_is_given() {
    for (model, path, reply) in [
        (
            "gpt-6-luna",
            RESPONSES,
            response(
                "resp_1",
                "completed",
                json!([function_item("call_1", "Paris")]),
            ),
        ),
        (
            "gpt-4.1",
            CHAT,
            completion(json!({"role": "assistant", "content": null,
                "tool_calls": [chat_call("call_1", "Paris")]})),
        ),
    ] {
        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(reply);
            })
            .await;
        let request = ResponseRequest::new_text(model, "Weather?");
        let config = FunctionConfig::new().with_tools(vec![weather()]);
        let first = functions(&server)
            .create_function_response(&request, &config)
            .await
            .unwrap();
        mock.delete_async().await;

        let results = || vec![FunctionCallOutput::new("call_1", "20")];
        let mut other = functions(&server);
        let error = other
            .submit_function_results(results(), &request, &config)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("submit_function_results_to"));

        let (reply, link) = if path == CHAT {
            let reply = completion(json!({"role": "assistant", "content": "Warm"}));
            (reply, "\"tool_call_id\":\"call_1\"")
        } else {
            let reply = response("resp_2", "completed", json!([text_item("Warm")]));
            (reply, "\"previous_response_id\":\"resp_1\"")
        };
        let mock = server
            .mock_async(|when, then| {
                when.method(POST).path(path).body_includes(link);
                then.status(200).json_body(reply);
            })
            .await;
        let result = other
            .submit_function_results_to(&first, results(), &request, &config)
            .await
            .unwrap();
        assert_eq!(result.content.as_deref(), Some("Warm"));
        mock.assert_async().await;
    }
}

#[tokio::test]
async fn function_results_can_be_sent_again_after_an_error() {
    let server = MockServer::start_async().await;
    let first = server
        .mock_async(|when, then| {
            when.method(POST).path(RESPONSES);
            then.status(200).json_body(response(
                "resp_1",
                "completed",
                json!([function_item("call_1", "Paris")]),
            ));
        })
        .await;
    let request = ResponseRequest::new_text("gpt-6-luna", "Weather?");
    let config = FunctionConfig::new().with_tools(vec![weather()]);
    let mut api = functions(&server);
    api.create_function_response(&request, &config)
        .await
        .unwrap();
    first.delete_async().await;

    let mut failed = response("resp_2", "failed", json!([]));
    failed["error"] = json!({"code": "rate_limit_exceeded", "message": "Slow down"});
    let failing = server
        .mock_async(|when, then| {
            when.method(POST).path(RESPONSES);
            then.status(200).json_body(failed);
        })
        .await;
    let results = || vec![FunctionCallOutput::new("call_1", "20")];
    let error = api
        .submit_function_results(results(), &request, &config)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("Slow down"));
    assert!(api.has_pending_calls());
    failing.delete_async().await;

    let retried = server
        .mock_async(|when, then| {
            when.method(POST)
                .path(RESPONSES)
                .body_includes("\"previous_response_id\":\"resp_1\"");
            then.status(200)
                .json_body(response("resp_3", "completed", json!([text_item("Warm")])));
        })
        .await;
    api.submit_function_results(results(), &request, &config)
        .await
        .unwrap();
    retried.assert_async().await;

    let error = api
        .submit_function_results(Vec::new(), &request, &config)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("no function results"));
}

#[tokio::test]
async fn a_function_conversation_answers_every_reply_in_turn() {
    // Through Responses, where each round names the response it answers
    let server = MockServer::start_async().await;
    let tools = json!([responses_weather()]);
    let first = expect(
        &server,
        RESPONSES,
        json!({"model": "gpt-6-luna", "tools": tools, "input": [{"type": "message",
            "role": "user", "content": [{"type": "input_text", "text": "Compare"}]}]}),
        response(
            "resp_1",
            "completed",
            json!([function_item("call_1", "Oslo")]),
        ),
    )
    .await;
    let mut rounds = Vec::new();
    for (id, call, next) in [
        ("resp_1", "call_1", "resp_2"),
        ("resp_2", "call_2", "resp_3"),
    ] {
        let output = if next == "resp_2" {
            json!([function_item("call_2", "Rome")])
        } else {
            json!([text_item("Rome is warmer")])
        };
        rounds.push(
            server
                .mock_async(|when, then| {
                    when.method(POST)
                        .path(RESPONSES)
                        .body_includes(format!("\"previous_response_id\":\"{id}\""))
                        .body_includes(format!("\"call_id\":\"{call}\""));
                    then.status(200)
                        .json_body(response(next, "completed", output));
                })
                .await,
        );
    }
    let client = OpenAIClient::with_base_url("test-key", server.base_url()).unwrap();
    let ask = |max| {
        let question = vec![Message::user("Compare")];
        client.function_conversation("gpt-6-luna", question, vec![weather()], max)
    };
    let results = ask(None).await.unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[2].content.as_deref(), Some("Rome is warmer"));
    assert!(!results.iter().any(|result| result.is_incomplete()));
    first.assert_calls_async(1).await;
    for round in &rounds {
        round.assert_calls_async(1).await;
    }

    // Calls that are left when the rounds are over stay visible.
    let results = ask(Some(1)).await.unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].function_calls[0].call_id, "call_2");
    assert!(ask(Some(0)).await.unwrap().is_empty());
    first.assert_calls_async(2).await;
}

/// A completed response with a whole call of `get_time`, next to a message that isn't whole
fn partial_message(status: &str) -> Value {
    let mut text = text_item("Let me che");
    text["status"] = json!(status);
    let call = json!({"type": "function_call", "id": "fc_1", "call_id": "call_1",
        "name": "get_time", "arguments": "{}", "status": "completed"});
    response("resp_1", "completed", json!([text, call]))
}

/// The same chat completion with a finish reason of null and without one
fn without_finish_reason(reply: &Value) -> [Value; 2] {
    let (mut null, mut missing) = (reply.clone(), reply.clone());
    null["choices"][0]["finish_reason"] = Value::Null;
    let choice = missing["choices"][0].as_object_mut().unwrap();
    choice.remove("finish_reason").unwrap();
    [null, missing]
}

#[tokio::test]
async fn a_function_conversation_does_not_run_the_calls_of_a_cut_off_answer() {
    // The arguments are partial, which `get_time` wouldn't notice.
    let call = json!({"type": "function_call", "id": "fc_1", "call_id": "call_1",
        "name": "get_time", "arguments": "{\"timezone\":\"Eur", "status": "incomplete"});
    let mut replies = Vec::new();
    for reason in ["max_output_tokens", "content_filter"] {
        let mut reply = response("resp_1", "incomplete", json!([call]));
        reply["incomplete_details"] = json!({"reason": reason});
        replies.push(("gpt-6-luna", RESPONSES, reply));
    }
    for status in UNFINISHED {
        let reply = response("resp_1", status, json!([call]));
        replies.push(("gpt-6-luna", RESPONSES, reply));
    }
    for status in ["incomplete", "in_progress"] {
        replies.push(("gpt-6-luna", RESPONSES, partial_message(status)));
    }
    let chat = |arguments: &str| {
        completion(json!({"role": "assistant", "content": null, "tool_calls": [
            {"id": "call_1", "type": "function",
                "function": {"name": "get_time", "arguments": arguments}}]}))
    };
    for reason in ["length", "content_filter"] {
        let mut reply = chat("{\"timezone\":\"Eur");
        reply["choices"][0]["finish_reason"] = json!(reason);
        replies.push(("gpt-4.1", CHAT, reply));
    }
    // The call is whole, but the reply doesn't say so.
    for reply in without_finish_reason(&chat("{}")) {
        replies.push(("gpt-4.1", CHAT, reply));
    }
    for (model, path, reply) in replies {
        let server = MockServer::start_async().await;
        let any = server
            .mock_async(|when, then| {
                when.method(POST);
                then.status(200).json_body(reply);
            })
            .await;
        let time = Tool::function(FunctionTool::simple("get_time", "Time"));
        let results = OpenAIClient::with_base_url("test-key", server.base_url())
            .unwrap()
            .function_conversation(model, vec![Message::user("Time?")], vec![time], None)
            .await
            .unwrap();
        any.assert_calls_async(1).await;
        assert_eq!(results.len(), 1, "{path}");
        assert!(results[0].is_incomplete(), "{path}");
        assert_eq!(results[0].function_calls[0].call_id, "call_1", "{path}");
    }
}

#[tokio::test]
async fn clones_agree_on_the_calls_that_wait() {
    for (model, path, calls, last) in [
        (
            "gpt-6-luna",
            RESPONSES,
            response(
                "resp_1",
                "completed",
                json!([function_item("call_1", "Oslo")]),
            ),
            response("resp_2", "completed", json!([text_item("Warm")])),
        ),
        (
            "gpt-4.1",
            CHAT,
            completion(json!({"role": "assistant", "content": null,
                "tool_calls": [chat_call("call_1", "Oslo")]})),
            completion(json!({"role": "assistant", "content": "Warm"})),
        ),
    ] {
        let server = MockServer::start_async().await;
        let request = ResponseRequest::new_text(model, "Weather?");
        let config = FunctionConfig::new().with_tools(vec![weather()]);
        let mut original = functions(&server);
        let results = || vec![FunctionCallOutput::new("call_1", "20")];
        let asked = server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(calls);
            })
            .await;
        original
            .create_function_response(&request, &config)
            .await
            .unwrap();
        let mut clone = original.clone();
        for api in [&original, &clone] {
            assert!(api.has_pending_calls());
            assert_eq!(api.get_pending_calls()[0].call_id, "call_1");
        }
        asked.delete_async().await;

        let answered = server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(last);
            })
            .await;
        clone
            .submit_function_results(results(), &request, &config)
            .await
            .unwrap();
        for api in [&mut original, &mut clone] {
            assert!(!api.has_pending_calls());
            assert!(api.get_pending_calls().is_empty());
            let error = api
                .submit_function_results(results(), &request, &config)
                .await
                .unwrap_err();
            assert!(error.to_string().contains("no open reply"), "{error}");
        }
        answered.assert_async().await;
        // Each client lists what it did itself.
        assert_eq!(original.get_call_history().len(), 1);
        assert_eq!(clone.get_call_history().len(), 2);
    }
}

#[tokio::test]
async fn every_call_of_a_reply_is_answered_once_and_together() {
    for (model, path, calls, last) in [
        (
            "gpt-6-luna",
            RESPONSES,
            response(
                "resp_1",
                "completed",
                json!([function_item("a", "Oslo"), function_item("b", "Rome")]),
            ),
            response("resp_2", "completed", json!([text_item("Warm")])),
        ),
        (
            "gpt-4.1",
            CHAT,
            completion(json!({"role": "assistant", "content": null,
                "tool_calls": [chat_call("a", "Oslo"), chat_call("b", "Rome")]})),
            completion(json!({"role": "assistant", "content": "Warm"})),
        ),
    ] {
        let server = MockServer::start_async().await;
        let request = ResponseRequest::new_text(model, "Weather?");
        let config = FunctionConfig::new().with_tools(vec![weather()]);
        let mut original = functions(&server);
        let asked = server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(calls);
            })
            .await;
        let reply = original
            .create_function_response(&request, &config)
            .await
            .unwrap();
        let mut clone = original.clone();
        asked.delete_async().await;
        let answered = server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(last);
            })
            .await;

        let results = |ids: &[&str]| -> Vec<_> {
            let results = ids.iter().map(|id| FunctionCallOutput::new(*id, "20"));
            results.collect()
        };
        for ids in [&["a"][..], &["b"], &["a", "a"], &["a", "b", "a"]] {
            let error = clone
                .submit_function_results(results(ids), &request, &config)
                .await
                .unwrap_err();
            assert!(error.to_string().contains("together: a, b"), "{error}");
            let outcome = clone
                .submit_function_results_to(&reply, results(ids), &request, &config)
                .await;
            assert!(outcome.is_err(), "{ids:?}");
            for api in [&original, &clone] {
                assert_eq!(api.get_pending_calls().len(), 2, "{ids:?}");
            }
        }
        answered.assert_calls_async(0).await;

        // The order doesn't matter.
        original
            .submit_function_results(results(&["b", "a"]), &request, &config)
            .await
            .unwrap();
        answered.assert_calls_async(1).await;
        assert!(!original.has_pending_calls() && !clone.has_pending_calls());
    }
}

/// Replies whose calls have the same IDs are told apart, also while a request is on its way
#[tokio::test]
async fn results_settle_only_the_reply_they_answer() {
    for (model, path) in [("gpt-6-luna", RESPONSES), ("gpt-4.1", CHAT)] {
        let asking = |id: &str, city: &str| {
            if path == RESPONSES {
                return response(id, "completed", json!([function_item("call_1", city)]));
            }
            let mut reply = completion(json!({"role": "assistant", "content": null,
                "tool_calls": [chat_call("call_1", city)]}));
            reply["id"] = json!(id);
            reply
        };
        let last = if path == RESPONSES {
            response("resp_9", "completed", json!([text_item("Warm")]))
        } else {
            completion(json!({"role": "assistant", "content": "Warm"}))
        };
        let server = MockServer::start_async().await;
        // The answer to the results takes longer than the next question.
        server
            .mock_async(|when, then| {
                when.method(POST).path(path).body_includes("_output_text");
                then.status(200)
                    .delay(std::time::Duration::from_millis(400))
                    .json_body(last);
            })
            .await;
        for (question, id, city) in [("First?", "r1", "Oslo"), ("Second?", "r2", "Rome")] {
            server
                .mock_async(|when, then| {
                    when.method(POST)
                        .path(path)
                        .body_includes(question)
                        .body_excludes("_output_text");
                    then.status(200).json_body(asking(id, city));
                })
                .await;
        }
        let first = ResponseRequest::new_text(model, "First?");
        let second = ResponseRequest::new_text(model, "Second?");
        let config = FunctionConfig::new().with_tools(vec![weather()]);
        let results = || vec![FunctionCallOutput::new("call_1", "_output_text")];
        let cities = |api: &FunctionsApi| -> Vec<_> {
            let calls = api.get_pending_calls().into_iter();
            calls.map(|call| call.arguments).collect()
        };
        let (oslo, rome) = ("{\"city\":\"Oslo\"}", "{\"city\":\"Rome\"}");

        // A clone receives a second reply while the first one is answered.
        let mut original = functions(&server);
        let mut clone = original.clone();
        let reply = original
            .create_function_response(&first, &config)
            .await
            .unwrap();
        let (answered, asked) = tokio::join!(
            original.submit_function_results(results(), &first, &config),
            async {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                clone.create_function_response(&second, &config).await
            }
        );
        answered.unwrap();
        asked.unwrap();
        assert_eq!(cities(&original), [rome]);
        assert_eq!(cities(&clone), [rome]);

        // A reply of another client doesn't touch it.
        clone
            .submit_function_results_to(&reply, results(), &first, &config)
            .await
            .unwrap();
        assert_eq!(cities(&original), [rome]);

        // An older reply can be answered first.
        let reply = clone
            .create_function_response(&first, &config)
            .await
            .unwrap();
        clone
            .create_function_response(&second, &config)
            .await
            .unwrap();
        assert_eq!(cities(&original), [rome, oslo, rome]);
        original
            .submit_function_results_to(&reply, results(), &first, &config)
            .await
            .unwrap();
        assert_eq!(cities(&clone), [rome, rome]);
    }
}

#[tokio::test]
async fn clearing_a_client_leaves_no_call_for_its_clones() {
    let server = MockServer::start_async().await;
    let output = json!([function_item("call_1", "Oslo")]);
    server
        .mock_async(|when, then| {
            when.method(POST).path(RESPONSES);
            then.status(200)
                .json_body(response("resp_1", "completed", output));
        })
        .await;
    let request = ResponseRequest::new_text("gpt-6-luna", "Weather?");
    let config = FunctionConfig::new().with_tools(vec![weather()]);
    let mut original = functions(&server);
    let mut clone = original.clone();
    clone
        .create_function_response(&request, &config)
        .await
        .unwrap();
    assert!(original.has_pending_calls());
    original.clear_state();
    assert!(!clone.has_pending_calls());
    // They still share what comes after.
    clone
        .create_function_response(&request, &config)
        .await
        .unwrap();
    assert_eq!(original.get_pending_calls().len(), 1);
}

#[tokio::test]
async fn calls_that_cannot_be_answered_are_errors() {
    let call = |fields: Value| {
        let mut call = function_item("call_1", "Oslo");
        for (name, value) in fields.as_object().unwrap() {
            call[name] = value.clone();
        }
        json!([call])
    };
    let mut custom = custom_item("x");
    custom["input"] = Value::Null;
    let twice = json!([
        function_item("call_1", "Oslo"),
        function_item("call_1", "Rome")
    ]);
    let mut cases: Vec<_> = [
        twice,
        call(json!({"status": "incomplete"})),
        call(json!({"status": "in_progress"})),
        call(json!({"name": ""})),
        call(json!({"name": null})),
        call(json!({"call_id": ""})),
        // The ID of the item, `fc_call_1`, can't stand in for it.
        call(json!({"call_id": null})),
        call(json!({"arguments": null})),
        json!([custom]),
    ]
    .into_iter()
    .map(|output| {
        (
            "gpt-6-luna",
            RESPONSES,
            response("resp_1", "completed", output),
        )
    })
    .collect();

    let function = json!({"name": "get_weather", "arguments": "{}"});
    let chat = |calls: Value, reason: &str| {
        let mut reply = completion(json!({"content": null, "tool_calls": calls}));
        reply["choices"][0]["finish_reason"] = json!(reason);
        ("gpt-4.1", CHAT, reply)
    };
    let twice = json!([chat_call("call_1", "Oslo"), chat_call("call_1", "Rome")]);
    cases.extend([
        chat(twice, "tool_calls"),
        chat(json!([{"id": "", "function": function}]), "tool_calls"),
        chat(
            json!([{"id": "call_1", "function": {"name": "", "arguments": "{}"}}]),
            "tool_calls",
        ),
        chat(Value::Null, "tool_calls"),
        chat(json!([]), "tool_calls"),
        chat(chat_call("call_1", "Oslo"), "tool_calls"),
        chat(chat_call("call_1", "Oslo"), "stop"),
        chat(Value::Null, "function_call"),
        ("gpt-4.1", CHAT, json!({"error": {"message": "overloaded"}})),
    ]);
    for (model, path, reply) in cases {
        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(reply.clone());
            })
            .await;
        let config = FunctionConfig::new().with_tools(vec![weather()]);
        let mut api = functions(&server);
        let request = ResponseRequest::new_text(model, "Weather?");
        let result = api.create_function_response(&request, &config).await;
        assert!(result.is_err(), "{reply}");
        assert!(!api.has_pending_calls(), "{reply}");
        // Nothing is run, so no result is sent.
        let results = OpenAIClient::with_base_url("test-key", server.base_url())
            .unwrap()
            .function_conversation(
                model,
                vec![Message::user("Weather?")],
                vec![weather()],
                None,
            )
            .await;
        assert!(results.is_err(), "{reply}");
        mock.assert_calls_async(2).await;
        if path == RESPONSES {
            assert!(gpt5_reply(reply.clone()).await.is_err(), "{reply}");
        }
    }
}

#[tokio::test]
async fn cut_off_calls_are_not_pending() {
    let whole_response = response(
        "resp_0",
        "completed",
        json!([function_item("call_0", "Oslo")]),
    );
    let partial = |status| response("resp_1", status, json!([function_item("call_1", "Ro")]));
    let mut cut_response = partial("incomplete");
    cut_response["incomplete_details"] = json!({"reason": "max_output_tokens"});
    let calls = |id: &str| json!({"role": "assistant", "content": null, "tool_calls": [chat_call(id, "Oslo")]});
    let mut cut_completion = completion(calls("call_1"));
    cut_completion["choices"][0]["finish_reason"] = json!("length");
    let mut cuts = vec![cut_completion];
    cuts.extend(without_finish_reason(&completion(calls("call_1"))));
    let mut cases = Vec::new();
    for cut in cuts {
        cases.push(("gpt-4.1", CHAT, completion(calls("call_0")), cut));
    }
    let messages = ["incomplete", "in_progress"].map(partial_message);
    let cuts = UNFINISHED.map(partial).into_iter().chain([cut_response]);
    for cut in cuts.chain(messages) {
        cases.push(("gpt-6-luna", RESPONSES, whole_response.clone(), cut));
    }
    for (model, path, whole, cut) in cases {
        let server = MockServer::start_async().await;
        for (question, reply) in [("Whole?", whole), ("Cut?", cut)] {
            server
                .mock_async(|when, then| {
                    when.method(POST).path(path).body_includes(question);
                    then.status(200).json_body(reply);
                })
                .await;
        }
        let config = FunctionConfig::new().with_tools(vec![weather()]);
        let mut api = functions(&server);
        let cut = ResponseRequest::new_text(model, "Cut?");
        let result = api.create_function_response(&cut, &config).await.unwrap();
        // The call can be looked at, but nobody should run it.
        assert!(result.is_incomplete());
        assert_eq!(result.function_calls[0].call_id, "call_1");
        assert!(!api.has_pending_calls());
        assert!(api.get_call_history().is_empty());

        // An earlier, whole reply keeps its call.
        let whole = ResponseRequest::new_text(model, "Whole?");
        api.create_function_response(&whole, &config).await.unwrap();
        api.create_function_response(&cut, &config).await.unwrap();
        let pending = api.get_pending_calls();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].call_id, "call_0");
    }
}

#[tokio::test]
async fn a_function_conversation_keeps_its_messages_in_chat_completions() {
    let server = MockServer::start_async().await;
    let call = |id: &str, city: &str| json!({"role": "assistant", "content": null, "tool_calls": [chat_call(id, city)]});
    let mocks = [
        (1, completion(call("call_1", "Oslo"))),
        (3, completion(call("call_2", "Rome"))),
        (
            5,
            completion(json!({"role": "assistant", "content": "Rome is warmer"})),
        ),
    ];
    let mut expected = Vec::new();
    for (length, reply) in mocks {
        expected.push(
            server
                .mock_async(|when, then| {
                    when.method(POST).path(CHAT).is_true(move |request| {
                        let body: Value = serde_json::from_slice(request.body_ref()).unwrap();
                        body["messages"].as_array().unwrap().len() == length
                    });
                    then.status(200).json_body(reply);
                })
                .await,
        );
    }
    let results = OpenAIClient::with_base_url("test-key", server.base_url())
        .unwrap()
        .function_conversation(
            "gpt-4.1",
            vec![Message::user("Compare")],
            vec![weather()],
            None,
        )
        .await
        .unwrap();
    assert_eq!(results[2].content.as_deref(), Some("Rome is warmer"));
    for mock in expected {
        mock.assert_async().await;
    }
}

#[tokio::test]
async fn custom_tools_keep_their_input_in_chat_completions() {
    let server = MockServer::start_async().await;
    let custom = json!({"id": "call_sql", "type": "custom",
        "custom": {"name": "run_sql", "input": "SELECT 1"}});
    let tools = json!([{"type": "custom", "custom": {"name": "run_sql", "description": "SQL"}}]);
    let question = json!({"role": "user", "content": "How many?"});
    let asked = json!({"role": "assistant", "content": null, "tool_calls": [custom]});
    let first = expect(
        &server,
        CHAT,
        json!({"model": "gpt-5.2", "messages": [question], "tools": tools}),
        completion(asked.clone()),
    )
    .await;
    let second = expect(
        &server,
        CHAT,
        json!({"model": "gpt-5.2", "tools": tools, "messages": [question, asked,
            {"role": "tool", "tool_call_id": "call_sql", "content": "1"}]}),
        completion(json!({"role": "assistant", "content": "One"})),
    )
    .await;
    let request = ResponseRequest::new_text("gpt-5.2", "How many?");
    let config = FunctionConfig::new().with_tools(vec![sql()]);
    let mut api = functions(&server);
    let result = api
        .create_function_response(&request, &config)
        .await
        .unwrap();
    assert_eq!(result.function_calls[0].name, "run_sql");
    assert_eq!(result.function_calls[0].arguments, "SELECT 1");
    let result = api
        .submit_function_results(
            vec![FunctionCallOutput::new("call_sql", "1")],
            &request,
            &config,
        )
        .await
        .unwrap();
    assert_eq!(result.content.as_deref(), Some("One"));
    first.assert_async().await;
    second.assert_async().await;
}

#[tokio::test]
async fn structured_output_is_parsed_and_checked() {
    let choice = |answer: &str| response("resp_1", "completed", json!([text_item(answer)]));
    let schema = json!({"type": "object", "properties": {"a": {"type": "integer"}},
        "required": ["a"]});
    let request =
        ResponseRequest::new_text("gpt-6-luna", "Hi").with_strict_json_schema("answer", schema);
    for (answer, data, valid) in [
        ("{\"a\":1}", Some(json!({"a": 1})), true),
        ("{}", Some(json!({})), false),
        ("{\"a\":", None, false),
    ] {
        let server = MockServer::start_async().await;
        server
            .mock_async(|when, then| {
                when.method(POST).path(RESPONSES);
                then.status(200).json_body(choice(answer));
            })
            .await;
        let client = OpenAIClient::with_base_url("test-key", server.base_url()).unwrap();
        let api = GPT5Api::new_with_base_url("test-key".into(), server.base_url()).unwrap();
        for result in [
            client.create_response(&request).await.unwrap(),
            api.create_response(&request).await.unwrap(),
        ] {
            assert_eq!(result.structured_data(), data.as_ref(), "{answer}");
            assert_eq!(result.has_valid_structured_data(), valid, "{answer}");
        }
    }
}

#[tokio::test]
async fn a_refusal_is_not_an_empty_answer() {
    let refused = json!({"type": "message", "id": "msg_1", "role": "assistant",
        "status": "completed", "content": [{"type": "refusal", "refusal": "No way"}]});
    let server = MockServer::start_async().await;
    for (path, reply) in [
        (
            CHAT,
            completion(json!({"role": "assistant", "content": null, "refusal": "No way"})),
        ),
        (RESPONSES, response("resp_1", "completed", json!([refused]))),
    ] {
        server
            .mock_async(|when, then| {
                when.method(POST).path(path);
                then.status(200).json_body(reply);
            })
            .await;
    }
    let config = FunctionConfig::new().with_tools(vec![weather()]);
    for model in ["gpt-4.1", "gpt-6-luna"] {
        let request = ResponseRequest::new_text(model, "Weather?");
        let result = functions(&server)
            .create_function_response(&request, &config)
            .await
            .unwrap();
        assert_eq!(result.content, None, "{model}");
        assert_eq!(result.refusal.as_deref(), Some("No way"), "{model}");
    }
}

#[tokio::test]
async fn minimal_effort_becomes_low_where_the_model_has_no_minimal() {
    let server = MockServer::start_async().await;
    let api = GPT5Api::new_with_base_url("test-key".into(), server.base_url()).unwrap();
    for (model, effort) in [("gpt-5-mini", "minimal"), ("gpt-5.6-sol", "low")] {
        let mock = expect(
            &server,
            RESPONSES,
            json!({"model": model, "input": "x", "stream": false,
                "reasoning": {"effort": effort}, "text": {"verbosity": "low"}}),
            response("resp_1", "completed", json!([text_item("y")])),
        )
        .await;
        api.create_minimal_response(model, "x").await.unwrap();
        mock.assert_async().await;
    }
}

#[test]
fn calls_are_checked_against_the_tool_that_was_sent() {
    let mut api = FunctionsApi::new("test-key").unwrap();
    let number = || CustomTool::new("number", "A number");
    let digits = number().with_regex_grammar(r"^\d+$", None);
    let check = |api: &FunctionsApi, tool: &CustomTool, input: &str| {
        let call = FunctionCall::new("call_1", "number", input);
        api.validate_function_call(&call, &[Tool::custom(tool.clone())])
            .is_ok()
    };
    let inputs = |api: &FunctionsApi, tool: &CustomTool| {
        ["12", "12x", "abc"].map(|input| check(api, tool, input))
    };
    // The tool isn't registered.
    assert_eq!(inputs(&api, &digits), [true, false, false]);
    // It is registered, and then another one has its name.
    api.register_custom_tool(digits.clone()).unwrap();
    assert_eq!(inputs(&api.clone(), &digits), [true, false, false]);
    let letters = number().with_regex_grammar("[a-z]+", None);
    assert_eq!(inputs(&api, &letters), [false, false, true]);
    assert_eq!(inputs(&api, &number()), [true; 3]);
    // No parser for Lark
    let lark = number().with_lark_grammar("start: /[0-9]+/");
    assert_eq!(inputs(&api, &lark), [false; 3]);
}

#[test]
fn function_arguments_are_checked_against_the_schema() {
    let api = FunctionsApi::new("test-key").unwrap();
    let schema = json!({"type": "object", "properties": {"city": {"type": "string"}},
        "required": ["city"], "additionalProperties": false});
    let tools = [Tool::function(FunctionTool::new(
        "weather", "Weather", schema,
    ))];
    for (arguments, fits) in [
        (r#"{"city":"Rome"}"#, true),
        (r#"{"city":1}"#, false),
        ("{}", false),
        ("[]", false),
        ("{", false),
    ] {
        let call = FunctionCall::new("call_1", "weather", arguments);
        let result = api.validate_function_call(&call, &tools);
        assert_eq!(result.is_ok(), fits, "{arguments}");
    }
}
