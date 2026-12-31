//! `OpenAIClient`, `ResponsesApi` and `StreamingApi`: which settings reach the API, and that
//! failures, cut-off answers, refusals and calls in its replies reach the caller.

#![allow(clippy::pedantic, clippy::nursery)]

use futures::StreamExt;
use httpmock::Mock;
use httpmock::prelude::*;
use openai_rust_sdk::api::responses_v2::ResponsesApiV2;
use openai_rust_sdk::api::streaming::{FunctionStreamEvent, StreamingApi};
use openai_rust_sdk::client::{ChatBuilder, OpenAIClient};
use openai_rust_sdk::error::OpenAIError;
use openai_rust_sdk::models::functions::{CustomTool, FunctionTool, Tool, ToolChoice};
use openai_rust_sdk::models::gpt5::{
    ReasoningConfig, ReasoningContext, ReasoningMode, ReasoningSummary, TextConfig, Verbosity,
};
use openai_rust_sdk::models::responses::{Message, ResponseInput, ResponseRequest};
use openai_rust_sdk::models::responses_v2::{
    CreateResponseRequest, ResponseCreateOptions, ResponseObject,
};
use serde_json::{Value, json};

const RESPONSES: &str = "/v1/responses";
const CHAT: &str = "/v1/chat/completions";

fn client(server: &MockServer) -> OpenAIClient {
    OpenAIClient::with_base_url("test-key", server.base_url()).unwrap()
}

/// A response object with this status and output
fn response(status: &str, output: Value) -> Value {
    json!({"id": "resp_1", "object": "response", "created_at": 1, "status": status,
        "model": "gpt-6-luna", "error": null, "incomplete_details": null, "output": output})
}

fn message(content: Value) -> Value {
    json!({"type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
        "content": [content]})
}

fn text(text: &str) -> Value {
    message(json!({"type": "output_text", "text": text, "annotations": []}))
}

fn completion(message: Value, finish_reason: &str) -> Value {
    json!({"id": "chatcmpl_1", "object": "chat.completion", "created": 1, "model": "gpt-5.2",
        "choices": [{"index": 0, "message": message, "finish_reason": finish_reason}]})
}

/// Answer any request to `path`
async fn answer<'a>(server: &'a MockServer, path: &str, reply: Value) -> Mock<'a> {
    server
        .mock_async(|when, then| {
            when.method(POST).path(path);
            then.status(200).json_body(reply);
        })
        .await
}

/// Answer the request with this body
async fn expect<'a>(server: &'a MockServer, path: &str, body: Value, reply: Value) -> Mock<'a> {
    server
        .mock_async(|when, then| {
            when.method(POST).path(path).json_body(body);
            then.status(200).json_body(reply);
        })
        .await
}

fn weather() -> Tool {
    let parameters = json!({"type": "object"});
    Tool::function(FunctionTool::new("get_weather", "Weather", parameters))
}

fn sql() -> Tool {
    Tool::custom(CustomTool::new("run_sql", "SQL").with_lark_grammar("start: /.+/"))
}

// Replies of /v1/responses

#[tokio::test]
async fn the_main_client_keeps_the_outcome_of_a_response() {
    async fn choice(reply: Value) -> Result<Value, OpenAIError> {
        let server = MockServer::start_async().await;
        let _mock = answer(&server, RESPONSES, reply).await;
        client(&server)
            .create_response(&ResponseRequest::new_text("gpt-6-luna", "Hi"))
            .await
            .map(|result| serde_json::to_value(result).unwrap()["choices"][0].clone())
    }

    let mut failed = response("failed", json!([]));
    failed["error"] = json!({"code": "server_error", "message": "It broke"});
    let error = choice(failed).await.unwrap_err().to_string();
    assert!(error.contains("It broke"), "{error}");

    let mut cut_off = response("incomplete", json!([text("Half an ans")]));
    cut_off["incomplete_details"] = json!({"reason": "max_output_tokens"});
    let cut_off = choice(cut_off).await.unwrap();
    assert_eq!(cut_off["finish_reason"], "length");
    assert_eq!(cut_off["message"]["content"], "Half an ans");

    let custom = json!([{"type": "custom_tool_call", "id": "ctc_1", "call_id": "call_1",
        "name": "run_sql", "input": "{\"a\": 1}"}]);
    let custom = choice(response("completed", custom)).await.unwrap();
    assert_eq!(custom["finish_reason"], "tool_calls");
    assert_eq!(
        custom["message"]["function_calls"],
        json!([{"call_id": "call_1", "name": "run_sql", "arguments": "{\"a\": 1}"}])
    );

    let refusal = message(json!({"type": "refusal", "refusal": "I can't help with that."}));
    let refusal = choice(response("completed", json!([refusal])))
        .await
        .unwrap();
    assert_eq!(refusal["message"]["content"], Value::Null);
    assert_eq!(refusal["message"]["refusal"], "I can't help with that.");
}

#[tokio::test]
async fn text_methods_report_failed_responses() {
    let server = MockServer::start_async().await;
    let mut failed = response("failed", json!([]));
    failed["error"] = json!({"code": "server_error", "message": "It broke"});
    let _mock = answer(&server, RESPONSES, failed).await;
    let client = client(&server);
    for result in [
        client.generate_text("gpt-6-luna", "Hi").await,
        client
            .generate_with_instructions("gpt-6-luna", "Hi", "Be brief")
            .await,
        client
            .chat("gpt-6-luna", ChatBuilder::new().user("Hi"))
            .await,
    ] {
        let error = result.unwrap_err().to_string();
        assert!(error.contains("It broke"), "{error}");
    }
}

#[tokio::test]
async fn text_methods_need_a_text_or_a_refusal() {
    let refusal = message(json!({"type": "refusal", "refusal": "No"}));
    let mut without_status = response("completed", json!([text("Hi")]));
    without_status.as_object_mut().unwrap().remove("status");
    for (reply, expected) in [
        (response("completed", json!([text("Hi")])), Some("Hi")),
        (response("completed", json!([refusal])), Some("")),
        (response("completed", json!([])), None),
        (response("queued", json!([])), None),
        (response("something_new", json!([text("Hi")])), None),
        (without_status, None),
    ] {
        let server = MockServer::start_async().await;
        let _mock = answer(&server, RESPONSES, reply.clone()).await;
        let result = client(&server).generate_text("gpt-6-luna", "Hi").await;
        assert_eq!(result.ok().as_deref(), expected, "{reply}");
    }
    let chat = |message: Value| completion(message, "stop");
    for (reply, expected) in [
        (chat(json!({"content": "Hi"})), Some("Hi")),
        (chat(json!({"content": null, "refusal": "No"})), Some("")),
        (chat(json!({"content": null})), None),
    ] {
        let server = MockServer::start_async().await;
        let _mock = answer(&server, CHAT, reply.clone()).await;
        let client = client(&server);
        let result = client
            .responses()
            .create_text_response("gpt-4.1", "Hi")
            .await;
        assert_eq!(result.ok().as_deref(), expected, "{reply}");
    }
}

#[tokio::test]
async fn a_reply_without_an_answer_is_an_error() {
    // Some gateways send errors with the status 200.
    for (reply, message) in [
        (
            json!({"error": {"message": "overloaded", "code": 502}}),
            "overloaded",
        ),
        (json!({"error": "overloaded"}), "overloaded"),
        (json!({}), "No choices"),
        (json!({"choices": []}), "No choices"),
    ] {
        let server = MockServer::start_async().await;
        let _mock = answer(&server, CHAT, reply).await;
        let request = ResponseRequest::new_text("gpt-4.1", "Hi");
        let client = client(&server);
        let result = client.responses().create_response(&request).await;
        let error = result.unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[tokio::test]
async fn requests_that_ask_for_a_stream_are_refused_where_none_can_be_returned() {
    let server = MockServer::start_async().await;
    let any = answer(&server, RESPONSES, response("completed", json!([]))).await;
    let client = client(&server);
    for model in ["gpt-5.6-sol", "gpt-6-luna"] {
        let request = ResponseRequest::new_text(model, "Hi").with_streaming(true);
        let modern = CreateResponseRequest::new_text(model, "Hi").with_streaming(true);
        let plain = CreateResponseRequest::new_text(model, "Hi");
        let stream = ResponseCreateOptions::new().with_extra("stream", true);
        let v2: &ResponsesApiV2 = client.responses_v2();
        for (error, method) in [
            (
                client.create_response(&request).await.map(|_| ()),
                "stream_response_v2",
            ),
            (
                client
                    .responses()
                    .create_response(&request)
                    .await
                    .map(|_| ()),
                "StreamingApi::create_response_stream",
            ),
            (
                client.create_response_v2(&modern).await.map(|_| ()),
                "stream_response",
            ),
            (
                v2.create_response_with_options(&plain, &stream)
                    .await
                    .map(|_| ()),
                "stream_response",
            ),
        ] {
            let error = error.unwrap_err();
            assert!(matches!(error, OpenAIError::InvalidRequest(_)), "{error}");
            assert!(error.to_string().contains(method), "{error}");
        }
    }
    assert_eq!(any.calls_async().await, 0);
}

#[test]
fn output_text_leaves_out_reasoning_and_user_messages() {
    let reasoning = json!({"type": "reasoning", "id": "rs_1", "summary": [],
        "content": [{"type": "reasoning_text", "text": "Let me think."}]});
    let user = json!({"type": "message", "id": "msg_0", "role": "user", "status": "completed",
        "content": [{"type": "input_text", "text": "Hi"}]});
    let decode = |output| -> ResponseObject {
        serde_json::from_value(response("completed", output)).unwrap()
    };
    let answered = decode(json!([user, reasoning, text("Hello")]));
    assert_eq!(answered.output_text(), "Hello");
    assert_eq!(answered.first_text().as_deref(), Some("Hello"));

    let unanswered = decode(json!([reasoning]));
    let legacy = openai_rust_sdk::models::responses_v2::to_legacy_response(&unanswered);
    assert_eq!(legacy.choices[0].message.content, None);
}

#[test]
fn a_forced_custom_tool_is_named_as_one() {
    let request = CreateResponseRequest::new_text("gpt-6-luna", "Hi")
        .with_tools(vec![weather(), sql()])
        .with_tool_choice(ToolChoice::function("run_sql"));
    assert_eq!(
        request.to_payload().unwrap()["tool_choice"],
        json!({"type": "custom", "name": "run_sql"})
    );
    let request = request.with_tool_choice(ToolChoice::function("get_weather"));
    assert_eq!(
        request.to_payload().unwrap()["tool_choice"],
        json!({"type": "function", "name": "get_weather"})
    );
}

#[test]
fn sampling_settings_keep_their_digits() {
    let request = CreateResponseRequest::new_text("gpt-4.1", "Hi")
        .with_temperature(0.7)
        .with_top_p(0.1);
    let payload = request.to_payload().unwrap();
    assert_eq!(payload["temperature"], json!(0.7));
    assert_eq!(payload["top_p"], json!(0.1));
}

// Chat Completions

#[tokio::test]
async fn chat_requests_carry_every_setting_and_read_the_calls() {
    let server = MockServer::start_async().await;
    let mock = expect(
        &server,
        CHAT,
        json!({
            "model": "gpt-5.2",
            "messages": [
                {"role": "system", "content": "Be brief"},
                {"role": "user", "content": "Hi"}
            ],
            "max_completion_tokens": 500, "temperature": 0.7,
            "reasoning_effort": "low", "verbosity": "low", "prompt_cache_key": "key",
            "tools": [
                {"type": "function", "function": {"name": "get_weather",
                    "description": "Weather", "parameters": {"type": "object"}, "strict": null}},
                {"type": "custom", "custom": {"name": "run_sql", "description": "SQL",
                    "format": {"type": "grammar",
                        "grammar": {"syntax": "lark", "definition": "start: /.+/"}}}}
            ],
            "tool_choice": {"type": "custom", "custom": {"name": "run_sql"}},
            "parallel_tool_calls": true
        }),
        completion(
            json!({"role": "assistant", "content": null, "refusal": null, "tool_calls": [
                {"id": "call_1", "type": "function",
                    "function": {"name": "get_weather", "arguments": "{\"city\":\"Oslo\"}"}},
                {"id": "call_2", "type": "custom",
                    "custom": {"name": "run_sql", "input": "SELECT 1"}}]}),
            "tool_calls",
        ),
    )
    .await;

    let mut request = ResponseRequest::new_messages("gpt-5.2", vec![Message::user("Hi")])
        .with_instructions("Be brief")
        .with_max_tokens(500)
        .with_temperature(0.7)
        .with_tools(vec![weather(), sql()])
        .with_tool_choice(ToolChoice::function("run_sql"))
        .with_parallel_tool_calls(true)
        .with_prompt_cache_key("key");
    request.reasoning = Some(ReasoningConfig::low());
    request.text = Some(TextConfig::new(Verbosity::Low));
    let result = client(&server)
        .responses()
        .create_response(&request)
        .await
        .unwrap();
    mock.assert_async().await;

    let choice = serde_json::to_value(result).unwrap()["choices"][0].clone();
    assert_eq!(choice["finish_reason"], "tool_calls");
    assert_eq!(
        choice["message"]["function_calls"],
        json!([
            {"call_id": "call_1", "name": "get_weather", "arguments": "{\"city\":\"Oslo\"}"},
            {"call_id": "call_2", "name": "run_sql", "arguments": "SELECT 1"}
        ])
    );
    assert_eq!(
        choice["message"]["tool_calls"],
        json!([
            {"id": "call_1", "name": "get_weather", "arguments": {"city": "Oslo"}},
            {"id": "call_2", "name": "run_sql", "arguments": "SELECT 1"}
        ])
    );
}

#[tokio::test]
#[allow(deprecated)] // Stored prompts have to be refused, too.
async fn chat_clients_refuse_settings_they_would_drop() {
    let server = MockServer::start_async().await;
    let any = answer(&server, CHAT, completion(json!({"content": "Hi"}), "stop")).await;
    let client = client(&server);
    let new = || ResponseRequest::new_text("gpt-6-luna", "Hi");
    let mut continued = new();
    continued.previous_response_id = Some("resp_1".into());
    for (request, name) in [
        (continued, "previous_response_id"),
        (new().with_web_search(), "enhanced_tools"),
        (new().with_prompt_id("pmpt_1"), "prompt"),
    ] {
        let error = client.responses().create_response(&request).await;
        let error = error.unwrap_err().to_string();
        assert!(error.contains(name), "{error}");
        let error = client.create_response_stream(&request).await;
        let error = error.err().unwrap().to_string();
        assert!(error.contains(name), "{error}");
    }
    assert_eq!(any.calls_async().await, 0);
}

#[tokio::test]
async fn schema_descriptions_are_sent_only_when_there_is_one() {
    let client = OpenAIClient::new("test-key").unwrap();
    let format = |description: Option<&str>| {
        let request = ResponseRequest::new_text("gpt-6-luna", "Hi").with_detailed_json_schema(
            "answer",
            description.map(Into::into),
            json!({"type": "object"}),
            true,
        );
        client.responses().to_openai_format(&request).unwrap()["response_format"].clone()
    };
    let schema = json!({"name": "answer", "schema": {"type": "object"}, "strict": true});
    assert_eq!(
        format(None),
        json!({"type": "json_schema", "json_schema": schema})
    );
    assert_eq!(format(Some("It"))["json_schema"]["description"], "It");
}

#[tokio::test]
async fn structured_responses_have_to_match_their_schema() {
    let server = MockServer::start_async().await;
    let reply = completion(
        json!({"role": "assistant", "content": "{\"b\": 1}"}),
        "stop",
    );
    let _mock = answer(&server, CHAT, reply).await;
    let request = ResponseRequest::new_text("gpt-6-luna", "Hi")
        .with_json_schema("answer", json!({"type": "object", "required": ["a"]}));
    let error = client(&server)
        .responses()
        .create_structured_response::<Value>(&request)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("Schema validation failed"), "{error}");
}

// Streams

/// Frame server-sent events
fn sse(events: &[Value]) -> String {
    events
        .iter()
        .map(|event| format!("data: {event}\n\n"))
        .collect()
}

fn chunk(delta: Value, finish_reason: Value) -> Value {
    json!({"id": "chatcmpl_1", "object": "chat.completion.chunk", "created": 1,
        "model": "gpt-4.1",
        "choices": [{"index": 0, "delta": delta, "finish_reason": finish_reason}]})
}

fn call_delta(index: u32, id: Option<&str>, arguments: &str) -> Value {
    let mut call = json!({"index": index, "function": {"arguments": arguments}});
    if let Some(id) = id {
        call["id"] = json!(id);
        call["type"] = json!("function");
        call["function"]["name"] = json!("get_weather");
    }
    json!({"tool_calls": [call]})
}

/// What a function stream says, one line per event
async fn function_events(
    model: &str,
    path: &str,
    sent: &Value,
    body: String,
) -> Vec<Result<String, String>> {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST).path(path).json_body(sent.clone());
            then.status(200)
                .header("Content-Type", "text/event-stream")
                .body(body);
        })
        .await;
    let stream = StreamingApi::with_base_url("test-key", &server.base_url())
        .unwrap()
        .call_function_stream(model, "Weather?", vec![weather()], Some(ToolChoice::Auto))
        .await
        .unwrap();
    let events = stream
        .map(|event| match event {
            Ok(FunctionStreamEvent::ContentDelta { content }) => Ok(format!("text {content}")),
            Ok(FunctionStreamEvent::FunctionCallStarted {
                call_id,
                function_name,
            }) => Ok(format!("start {call_id} {function_name}")),
            Ok(FunctionStreamEvent::FunctionCallArgumentsDelta {
                call_id,
                arguments_delta,
            }) => Ok(format!("delta {call_id} {arguments_delta}")),
            Ok(FunctionStreamEvent::FunctionCallCompleted { call }) => {
                Ok(format!("call {} {}", call.call_id, call.arguments))
            }
            Ok(FunctionStreamEvent::Completed { response }) => {
                let choice = &response.choices[0];
                let calls = choice.message.function_calls.iter().flatten();
                let calls: Vec<_> = calls.map(|call| call.arguments.as_str()).collect();
                Ok(format!(
                    "{} {} text={:?} calls={}",
                    if response.is_incomplete() {
                        "cut"
                    } else {
                        "end"
                    },
                    choice.finish_reason.as_deref().unwrap(),
                    choice.message.content,
                    calls.join("|"),
                ))
            }
            Ok(FunctionStreamEvent::Error { message }) => Err(message),
            Err(error) => Err(error.to_string()),
        })
        .collect()
        .await;
    mock.assert_async().await;
    events
}

fn chat_request() -> Value {
    json!({"model": "gpt-4.1", "messages": [{"role": "user", "content": "Weather?"}],
        "stream": true, "tool_choice": "auto",
        "tools": [{"type": "function", "function": {"name": "get_weather",
            "description": "Weather", "parameters": {"type": "object"}, "strict": null}}]})
}

fn responses_request() -> Value {
    json!({"model": "gpt-6.1-sol", "input": "Weather?", "stream": true,
        "tool_choice": "auto", "tools": [{"type": "function", "name": "get_weather",
            "description": "Weather", "parameters": {"type": "object"}, "strict": false}]})
}

fn ok(lines: &[&str]) -> Vec<Result<String, String>> {
    lines.iter().map(|line| Ok((*line).to_string())).collect()
}

#[tokio::test]
async fn chat_function_streams_send_the_tools_and_keep_the_order_of_calls() {
    // Enough calls that a hash map would hardly keep their order
    let mut events = vec![chunk(
        json!({"role": "assistant", "content": "Hm"}),
        Value::Null,
    )];
    let mut expected = vec!["text Hm".to_string()];
    for index in 0..8 {
        let id = format!("call_{index}");
        events.push(chunk(call_delta(index, Some(&id), ""), Value::Null));
        events.push(chunk(call_delta(index, None, "{}"), Value::Null));
        expected.push(format!("start {id} get_weather"));
        expected.push(format!("delta {id} "));
        expected.push(format!("delta {id} {{}}"));
    }
    events.push(chunk(json!({}), json!("tool_calls")));
    expected.extend((0..8).map(|index| format!("call call_{index} {{}}")));
    let calls = ["{}"; 8].join("|");
    expected.push(format!("end tool_calls text=Some(\"Hm\") calls={calls}"));

    let body = sse(&events) + "data: [DONE]\n\n";
    let events = function_events("gpt-4.1", CHAT, &chat_request(), body).await;
    assert_eq!(events, expected.into_iter().map(Ok).collect::<Vec<_>>());
}

#[tokio::test]
async fn a_streamed_call_starts_once_and_keeps_its_id_and_name() {
    let call = |delta: Value| chunk(json!({"tool_calls": [delta]}), Value::Null);
    let events = [
        // Some servers repeat the ID and the name, or send them empty after the first piece.
        chunk(call_delta(0, Some("call_a"), "{"), Value::Null),
        chunk(call_delta(0, Some("call_a"), "}"), Value::Null),
        call(json!({"index": 0, "id": "", "function": {"name": "", "arguments": " "}})),
        // The ID can come after the first arguments, and on its own.
        call(json!({"index": 1, "function": {"name": "f", "arguments": "[1"}})),
        call(json!({"index": 1, "id": "call_b"})),
        call(json!({"index": 1, "function": {"arguments": "]"}})),
        chunk(json!({}), json!("tool_calls")),
    ];
    let events = function_events("gpt-4.1", CHAT, &chat_request(), sse(&events)).await;
    let expected = [
        "start call_a get_weather",
        "delta call_a {",
        "delta call_a }",
        "delta call_a  ",
        "start call_b f",
        "delta call_b [1",
        "delta call_b ]",
        "call call_a {} ",
        "call call_b [1]",
        "end tool_calls text=None calls={} |[1]",
    ];
    assert_eq!(events, ok(&expected));
}

#[tokio::test]
async fn streamed_calls_that_cannot_be_told_apart_are_an_error() {
    let call = |index, id| chunk(call_delta(index, Some(id), "{}"), Value::Null);
    let last = |reason: &str| chunk(json!({}), json!(reason));
    let no_arguments = || {
        let call = json!({"index": 0, "id": "a", "function": {"name": "get_weather"}});
        chunk(json!({"tool_calls": [call]}), Value::Null)
    };
    let cases = [
        (
            vec![call(0, "a"), call(0, "b"), last("tool_calls")],
            "same index",
        ),
        (
            vec![call(0, "a"), call(1, "a"), last("tool_calls")],
            "same ID",
        ),
        (vec![last("tool_calls")], "has none"),
        (vec![last("function_call")], "has none"),
        (vec![no_arguments(), last("tool_calls")], "or arguments"),
        (vec![no_arguments(), last("stop")], "or arguments"),
    ];
    for (events, message) in cases {
        let events = function_events("gpt-4.1", CHAT, &chat_request(), sse(&events)).await;
        assert!(!events.iter().flatten().any(|line| line.starts_with("call")));
        let error = events.last().unwrap().as_ref().unwrap_err();
        assert!(error.contains(message), "{error}");
    }
    // An answer can be cut off before the arguments begin.
    let events = sse(&[no_arguments(), last("length")]);
    let events = function_events("gpt-4.1", CHAT, &chat_request(), events).await;
    let end = "cut length text=None calls=";
    assert_eq!(events, ok(&["start a get_weather", end]));
}

#[tokio::test]
async fn a_finished_item_without_a_whole_call_is_no_completed_call() {
    let events = |fields: Value| {
        let mut item = json!({"type": "function_call", "id": "fc_1", "status": "completed"});
        let fields = fields.as_object().unwrap().clone();
        item.as_object_mut().unwrap().extend(fields);
        let done = json!({"type": "response.output_item.done", "output_index": 0,
            "sequence_number": 1, "item": item});
        let last = json!({"type": "response.completed", "sequence_number": 2,
            "response": response("completed", json!([item]))});
        sse(&[done, last])
    };
    let request = responses_request();
    for fields in [
        json!({"call_id": "call_1", "name": "get_weather"}),
        json!({"call_id": "call_1", "name": "get_weather", "arguments": null}),
        json!({"call_id": "call_1", "arguments": "{}"}),
        json!({"type": "custom_tool_call", "call_id": "call_1", "name": "run_sql"}),
    ] {
        let events = function_events("gpt-6.1-sol", RESPONSES, &request, events(fields)).await;
        assert_eq!(events.len(), 1, "{events:?}");
        let error = events[0].as_ref().unwrap_err();
        assert!(error.contains("no ID, name or arguments"), "{error}");
    }
    let call = json!({"call_id": "call_1", "name": "get_weather", "arguments": "{}"});
    let whole = events(call.clone());
    let events = function_events("gpt-6.1-sol", RESPONSES, &request, whole).await;
    let end = "end tool_calls text=None calls={}";
    assert_eq!(events, ok(&["call call_1 {}", end]));

    // Two items with one ID: the second call isn't passed on.
    let done = |index: u32| {
        let mut item = call.clone();
        item["type"] = json!("function_call");
        json!({"type": "response.output_item.done", "output_index": index,
            "sequence_number": index, "item": item})
    };
    let twice = sse(&[done(0), done(1)]);
    let events = function_events("gpt-6.1-sol", RESPONSES, &request, twice).await;
    assert_eq!(events[..1], ok(&["call call_1 {}"])[..]);
    assert_eq!(events.len(), 2);
    let error = events[1].as_ref().unwrap_err();
    assert!(error.contains("same ID"), "{error}");
}

#[tokio::test]
async fn chat_streams_follow_the_first_answer() {
    let other = |mut piece: Value| {
        piece["choices"][0]["index"] = json!(1);
        piece
    };
    let events = [
        chunk(json!({"content": "A"}), Value::Null),
        other(chunk(json!({"content": "B"}), json!("stop"))),
        chunk(json!({"content": "a"}), json!("stop")),
    ];
    let events = function_events("gpt-4.1", CHAT, &chat_request(), sse(&events)).await;
    let end = "end stop text=Some(\"Aa\") calls=";
    assert_eq!(events, ok(&["text A", "text a", end]));
}

#[tokio::test]
async fn chat_function_streams_deliver_custom_tool_calls() {
    let custom = |delta: Value| chunk(json!({"tool_calls": [delta]}), Value::Null);
    let events = [
        custom(
            json!({"index": 0, "id": "call_sql", "type": "custom", "custom": {"name": "run_sql", "input": ""}}),
        ),
        custom(json!({"index": 0, "custom": {"input": "SELECT "}})),
        chunk(call_delta(1, Some("call_1"), "{}"), Value::Null),
        custom(json!({"index": 0, "custom": {"input": "1"}})),
        chunk(json!({}), json!("tool_calls")),
    ];
    let events = function_events("gpt-4.1", CHAT, &chat_request(), sse(&events)).await;
    let expected = [
        "start call_sql run_sql",
        "delta call_sql ",
        "delta call_sql SELECT ",
        "start call_1 get_weather",
        "delta call_1 {}",
        "delta call_sql 1",
        "call call_sql SELECT 1",
        "call call_1 {}",
        "end tool_calls text=None calls=SELECT 1|{}",
    ];
    assert_eq!(events, ok(&expected));
}

#[tokio::test]
async fn chat_function_streams_report_errors_and_cut_off_calls() {
    let start = chunk(call_delta(0, Some("call_1"), "{\"ci"), Value::Null);
    let begun = ok(&["start call_1 get_weather", "delta call_1 {\"ci"]);

    let failed = json!({"error": {"message": "The server had an error", "type": "server_error",
        "param": null, "code": null}});
    let events = function_events(
        "gpt-4.1",
        CHAT,
        &chat_request(),
        sse(&[start.clone(), failed]),
    )
    .await;
    assert_eq!(events[..2], begun[..]);
    assert_eq!(events.len(), 3);
    let error = events[2].as_ref().unwrap_err();
    assert!(error.contains("The server had an error"), "{error}");

    let events = function_events(
        "gpt-4.1",
        CHAT,
        &chat_request(),
        sse(std::slice::from_ref(&start)),
    )
    .await;
    let error = events.last().unwrap().as_ref().unwrap_err();
    assert!(error.contains("ended before"), "{error}");

    let cut_off = sse(&[start, chunk(json!({}), json!("length"))]);
    let events = function_events("gpt-4.1", CHAT, &chat_request(), cut_off).await;
    assert_eq!(events[2..], ok(&["cut length text=None calls={\"ci"])[..]);
}

#[tokio::test]
async fn current_models_stream_function_calls_through_responses() {
    let request = responses_request();
    let item = |status: &str, arguments: &str| {
        json!({"type": "function_call", "id": "fc_1", "call_id": "call_1",
            "name": "get_weather", "arguments": arguments, "status": status})
    };
    let added = json!({"type": "response.output_item.added", "output_index": 1,
        "sequence_number": 1, "item": item("in_progress", "")});
    let delta = json!({"type": "response.function_call_arguments.delta", "item_id": "fc_1",
        "output_index": 1, "sequence_number": 2, "delta": "{}"});
    let ended = |kind: &str, response: Value| json!({"type": format!("response.{kind}"), "sequence_number": 9, "response": response});
    let begun = ["start call_1 get_weather", "delta call_1 {}"];

    let done = json!({"type": "response.output_item.done", "output_index": 1,
        "sequence_number": 3, "item": item("completed", "{}")});
    let completed = ended(
        "completed",
        response("completed", json!([item("completed", "{}")])),
    );
    let events = function_events(
        "gpt-6.1-sol",
        RESPONSES,
        &request,
        sse(&[added.clone(), delta.clone(), done, completed]),
    )
    .await;
    let end = "end tool_calls text=None calls={}";
    assert_eq!(events, ok(&[begun[0], begun[1], "call call_1 {}", end]));

    let done = json!({"type": "response.output_item.done", "output_index": 1,
        "sequence_number": 3, "item": item("incomplete", "{")});
    let mut cut_off = response("incomplete", json!([item("incomplete", "{")]));
    cut_off["incomplete_details"] = json!({"reason": "max_output_tokens"});
    let events = function_events(
        "gpt-6.1-sol",
        RESPONSES,
        &request,
        sse(&[
            added.clone(),
            delta.clone(),
            done,
            ended("incomplete", cut_off),
        ]),
    )
    .await;
    let end = "cut length text=None calls={";
    assert_eq!(events, ok(&[begun[0], begun[1], end]));

    let mut failed = response("failed", json!([]));
    failed["error"] = json!({"code": "server_error", "message": "It broke"});
    for (last, message) in [
        (Some(ended("failed", failed)), "It broke"),
        (
            Some(
                json!({"type": "error", "code": null, "message": "Overloaded", "param": null,
                "sequence_number": 9}),
            ),
            "Overloaded",
        ),
        (None, "ended before"),
    ] {
        let events: Vec<_> = [added.clone(), delta.clone()]
            .into_iter()
            .chain(last)
            .collect();
        let events = function_events("gpt-6.1-sol", RESPONSES, &request, sse(&events)).await;
        assert_eq!(events[..2], ok(&begun)[..]);
        assert_eq!(events.len(), 3);
        let error = events[2].as_ref().unwrap_err();
        assert!(error.contains(message), "{error}");
    }
}

#[tokio::test]
async fn collected_text_is_complete_or_an_error() {
    async fn collect(content_type: &str, body: String) -> Result<String, String> {
        let server = MockServer::start_async().await;
        server
            .mock_async(|when, then| {
                when.method(POST).path("/v1/chat/completions");
                then.status(200)
                    .header("Content-Type", content_type)
                    .body(body);
            })
            .await;
        let api = StreamingApi::with_base_url("test-key", &server.base_url()).unwrap();
        let stream = api.create_text_stream("gpt-4.1", "Hi").await;
        StreamingApi::collect_stream_response(stream.map_err(|error| error.to_string())?)
            .await
            .map_err(|error| error.to_string())
    }
    let first = chunk(json!({"content": "Transfer 1"}), Value::Null);
    let last = chunk(json!({"content": "00 dollars"}), json!("stop"));
    let events = "text/event-stream";
    assert_eq!(
        collect(events, sse(&[first.clone(), last.clone()]))
            .await
            .unwrap(),
        "Transfer 100 dollars"
    );
    let error = collect(events, sse(std::slice::from_ref(&first)))
        .await
        .unwrap_err();
    assert!(error.contains("ended before"), "{error}");
    // The server gave up, and says so in a chunk.
    let mut broken = chunk(json!({"content": ""}), json!("error"));
    broken["error"] = json!({"message": "Provider disconnected", "code": 502});
    let error = collect(events, sse(&[first.clone(), broken])).await;
    assert!(error.unwrap_err().contains("Provider disconnected"));
    // The text of a second answer isn't part of the first.
    let mut second = last.clone();
    second["choices"][0]["index"] = json!(1);
    let text = collect(events, sse(&[first.clone(), second, last])).await;
    assert_eq!(text.unwrap(), "Transfer 100 dollars");
    let plain = completion(json!({"role": "assistant", "content": "Hi"}), "stop");
    for mime in ["application/json", "Application/JSON; charset=utf-8"] {
        let error = collect(mime, plain.to_string()).await.unwrap_err();
        assert!(error.contains("plain JSON"), "{error}");
    }
}

#[test]
fn reasoning_settings_reach_chat_completions_or_are_refused() {
    let client = OpenAIClient::new("test-key").unwrap();
    let payload = |model: &str, reasoning: ReasoningConfig| {
        let mut request = ResponseRequest::new_text(model, "Hi");
        request.reasoning = Some(reasoning);
        client.responses().to_openai_format(&request)
    };
    for model in ["gpt-5.1", "ft:o4-mini-2025-04-16:org::id", "a-later-model"] {
        let sent = payload(model, ReasoningConfig::high()).unwrap();
        assert_eq!(sent["reasoning_effort"], "high", "{model}");
    }
    for (name, reasoning) in [
        (
            "summary",
            ReasoningConfig::high().with_summary(ReasoningSummary::Detailed),
        ),
        (
            "mode",
            ReasoningConfig::high().with_mode(ReasoningMode::Pro),
        ),
        (
            "context",
            ReasoningConfig::high().with_context(ReasoningContext::AllTurns),
        ),
    ] {
        let error = payload("gpt-5.1", reasoning).unwrap_err().to_string();
        assert!(error.contains(&format!("reasoning.{name}")), "{error}");
    }
}

#[tokio::test]
async fn a_json_response_is_an_object() {
    for (content, expected) in [("{\"a\":1}", Some(json!({"a": 1}))), ("[1]", None)] {
        let server = MockServer::start_async().await;
        let reply = completion(json!({"role": "assistant", "content": content}), "stop");
        let _mock = answer(&server, CHAT, reply).await;
        let result = client(&server)
            .responses()
            .create_json_response("gpt-4.1", ResponseInput::Text("Hi".into()))
            .await;
        assert_eq!(result.ok(), expected, "{content}");
    }
}
