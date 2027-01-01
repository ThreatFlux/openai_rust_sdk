//! Replies that lack something must not pass for good ones

#![allow(deprecated)]

use super::*;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::batch::BatchApi;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::containers::ContainersApi;
use openai_rust_sdk::api::embeddings::EmbeddingsApi;
use openai_rust_sdk::api::files::FilesApi;
use openai_rust_sdk::api::fine_tuning::FineTuningApi;
use openai_rust_sdk::api::images::ImagesApi;
use openai_rust_sdk::api::moderations::ModerationsApi;
use openai_rust_sdk::api::vector_stores::VectorStoresApi;
use openai_rust_sdk::models::vector_stores::VectorStoreFileBatch;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A server that gives these replies one after the other, and the last one from then on
async fn server(replies: Vec<Value>) -> MockServer {
    let server = MockServer::start().await;
    let last = replies.len() - 1;
    for (i, reply) in replies.into_iter().enumerate() {
        let mut mock = Mock::given(any())
            .respond_with(ResponseTemplate::new(200).set_body_json(reply))
            .with_priority(u8::try_from(i + 1).unwrap());
        if i < last {
            mock = mock.up_to_n_times(1);
        }
        mock.mount(&server).await;
    }
    server
}

/// A client for a server with these replies
async fn client<T: ApiClientConstructors>(replies: Vec<Value>) -> (MockServer, T) {
    let server = server(replies).await;
    let api = T::new_with_base_url("test-key", &server.uri()).unwrap();
    (server, api)
}

#[tokio::test]
async fn embeddings_follow_the_order_of_the_texts() {
    let reply = |indexes: &[u32]| {
        let data: Vec<_> = indexes
            .iter()
            .map(|i| json!({"object": "embedding", "index": i, "embedding": [i, 1.0]}))
            .collect();
        json!({"object": "list", "model": "m", "data": data,
            "usage": {"prompt_tokens": 1, "total_tokens": 1}})
    };
    let texts = || strings(&["a", "b"]);
    let (_server, api) = client::<EmbeddingsApi>(vec![reply(&[1, 0])]).await;
    let embeddings = api.embed_texts("m", texts()).await.unwrap();
    assert_eq!(embeddings, [[0.0, 1.0], [1.0, 1.0]]);

    for indexes in [&[][..], &[0], &[0, 0], &[0, 2], &[0, 1, 2]] {
        let (_server, api) = client::<EmbeddingsApi>(vec![reply(indexes)]).await;
        let outcome = api.embed_texts("m", texts()).await;
        assert!(
            matches!(outcome, Err(OpenAIError::ParseError(_))),
            "{indexes:?}"
        );
    }
}

#[tokio::test]
async fn each_text_needs_a_moderation_result() {
    let result = |flagged: bool, categories: Value, scores: Value| json!({"flagged": flagged, "categories": categories, "category_scores": scores});
    let reply = |results: Value| json!({"id": "modr-1", "model": "m", "results": results});
    let one = reply(json!([result(false, json!({}), json!({"hate": 0.1}))]));
    let (_server, api) = client::<ModerationsApi>(vec![one]).await;
    assert_eq!(api.moderate_texts(strings(&["a"])).await.unwrap().len(), 1);
    let outcome = api.moderate_texts(strings(&["a", "b"])).await;
    assert!(matches!(outcome, Err(OpenAIError::ParseError(_))));

    // Flagged for a reason that the reply doesn't name
    let flagged = reply(json!([result(true, json!({}), json!({}))]));
    let (_server, api) = client::<ModerationsApi>(vec![flagged]).await;
    assert_eq!(api.check_violations("a").await.unwrap(), ["other"]);

    let named = json!({"hate": true, "new": true, "newer": false});
    let named = reply(json!([result(true, named, json!({}))]));
    let (_server, api) = client::<ModerationsApi>(vec![named]).await;
    assert_eq!(api.check_violations("a").await.unwrap(), ["hate", "new"]);

    // Without a score for everything that was flagged only the flags tell.
    let (none, hate) = (json!({}), json!({"hate": true}));
    let both = json!({"hate": true, "violence": true});
    // A category that the crate doesn't know
    let new = json!({"hate": true, "new": true});
    for (flagged, categories, scores, safe) in [
        (true, &none, json!({}), false),
        (false, &none, json!({}), false),
        (false, &none, json!({"hate": 0.1}), true),
        (true, &none, json!({"hate": 0.4}), false),
        (false, &none, json!({"hate": 0.6}), false),
        (true, &hate, json!({}), false),
        (true, &hate, json!({"violence": 0.1}), false),
        (true, &hate, json!({"hate": null, "violence": 0.1}), false),
        (false, &hate, json!({"violence": 0.1}), false),
        (true, &hate, json!({"hate": 0.0}), true),
        (true, &hate, json!({"hate": 0.4, "violence": 0.1}), true),
        (true, &hate, json!({"hate": 0.6}), false),
        (true, &new, json!({"hate": 0.4}), false),
        (true, &new, json!({"hate": 0.4, "new": 0.9}), false),
        (true, &new, json!({"hate": 0.4, "new": 0.1}), true),
        (false, &none, json!({"new": 0.9}), false),
        (true, &both, json!({"hate": 0.4}), false),
        (true, &both, json!({"hate": 0.4, "violence": 0.1}), true),
    ] {
        let note = format!("{flagged} {categories} {scores}");
        let replies = vec![reply(json!([result(flagged, categories.clone(), scores)]))];
        let (_server, api) = client::<ModerationsApi>(replies).await;
        let outcome = api.is_safe_with_threshold("a", 0.5).await;
        assert_eq!(outcome.unwrap(), safe, "{note}");
    }
    // Not flagged, although a category says so
    let odd = reply(json!([result(false, hate.clone(), json!({"hate": 0.9}))]));
    let (_server, api) = client::<ModerationsApi>(vec![odd]).await;
    assert!(!api.is_safe("a").await.unwrap());

    let scores = json!({"hate": 0.0});
    let (_server, api) =
        client::<ModerationsApi>(vec![reply(json!([result(true, hate, scores)]))]).await;
    let scores = api.get_scores("a").await.unwrap();
    assert_eq!((scores.hate, scores.violence), (Some(0.0), None));
    assert_eq!(
        scores.scores_above_threshold(0.0),
        [("hate".to_string(), 0.0)]
    );
}

#[tokio::test]
async fn an_item_that_was_not_deleted_is_an_error() {
    for (reply, deleted) in [
        (json!({"id": "cntr_1", "deleted": true}), true),
        (json!({}), true),
        (json!({"id": "cntr_1", "deleted": false}), false),
    ] {
        let (_server, api) = client::<ContainersApi>(vec![reply]).await;
        assert_eq!(api.delete_container("cntr_1").await.is_ok(), deleted);
        assert_eq!(api.delete_file("cntr_1", "cfile_1").await.is_ok(), deleted);
    }
}

#[tokio::test]
async fn an_image_reply_without_images_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("images");
    let (_server, api) = client::<ImagesApi>(vec![json!({"created": 1, "data": []})]).await;
    let outcome = api
        .generate_and_save_images("a cat", &output, None, None, None, None)
        .await;
    assert!(matches!(outcome, Err(OpenAIError::ParseError(_))));
    assert!(!output.exists());
}

#[tokio::test]
async fn a_list_that_breaks_off_is_an_error() {
    let page = |data: Vec<&Value>, has_more: bool| json!({"object": "list", "data": data, "has_more": has_more});
    let file = json!({"id": "file-1", "object": "file", "bytes": 1, "created_at": 1,
        "filename": "a", "purpose": "batch", "status": "processed"});
    let store = &REPLIES["GET /v1/vector_stores/{vector_store_id}"];

    let whole = vec![page(vec![&file], false)];
    let (_server, files) = client::<FilesApi>(whole).await;
    assert_eq!(files.get_file_usage_stats().await.unwrap().len(), 1);

    // The second page is empty, or the first one again.
    for second in [vec![], vec![&file]] {
        let pages = vec![page(vec![&file], true), page(second, true)];
        let (_server, files) = client::<FilesApi>(pages).await;
        assert!(files.get_file_usage_stats().await.is_err());
    }
    let (_server, stores) = client::<VectorStoresApi>(vec![page(vec![store], true)]).await;
    assert!(stores.get_usage_statistics().await.is_err());

    // The pages go round in a circle: a, b, a.
    let circle = |item: &Value| {
        ["a", "b", "a"].map(|id| {
            let mut item = item.clone();
            item["id"] = json!(id);
            page(vec![&item], true)
        })
    };
    let (server, files) = client::<FilesApi>(circle(&file).to_vec()).await;
    assert!(files.get_file_usage_stats().await.is_err());
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
    let (server, stores) = client::<VectorStoresApi>(circle(store).to_vec()).await;
    assert!(stores.get_usage_statistics().await.is_err());
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn waiting_goes_on_at_an_unknown_status() {
    let store = |status: &str| {
        let mut store = REPLIES["GET /v1/vector_stores/{vector_store_id}"].clone();
        store["status"] = json!(status);
        store
    };
    let replies = vec![store("rebalancing"), store("completed")];
    let (_server, api) = client::<VectorStoresApi>(replies).await;
    let early = api.wait_for_vector_store_ready("vs_1", Some(0), None).await;
    assert!(matches!(early, Err(OpenAIError::Timeout(_))));
    let ready = api.wait_for_vector_store_ready("vs_1", Some(0), None).await;
    assert!(ready.unwrap().is_ready());
}

#[test]
fn a_new_file_batch_is_not_done() {
    let batch = |status: &str, completed: u32, total: u32| -> VectorStoreFileBatch {
        serde_json::from_value(json!({"id": "vsfb_1", "object": "vector_store.files_batch",
            "created_at": 1, "vector_store_id": "vs_1", "status": status, "file_counts":
                {"in_progress": 0, "completed": completed, "failed": total - completed,
                    "cancelled": 0, "total": total}}))
        .unwrap()
    };
    for (batch, done, percentage) in [
        (batch("in_progress", 0, 0), false, 0.0),
        (batch("queued", 0, 0), false, 0.0),
        (batch("in_progress", 1, 2), true, 50.0),
        (batch("failed", 0, 0), true, 0.0),
        (batch("completed", 0, 0), true, 100.0),
    ] {
        assert_eq!(batch.all_files_processed(), done);
        assert_eq!(batch.progress_percentage(), percentage);
    }
}

#[tokio::test]
async fn errors_of_a_batch_that_failed_as_a_whole_are_returned() {
    let batch = |errors: Value| {
        json!({"id": "batch_1", "object": "batch", "endpoint": "/v1/responses", "errors": errors,
            "input_file_id": "file-1", "completion_window": "24h", "status": "failed",
            "created_at": 1, "metadata": null})
    };
    let errors = json!({"object": "list", "data": [
        {"code": "invalid_json_line", "line": 3, "message": "m", "param": null}]});
    let (_server, api) = client::<BatchApi>(vec![batch(errors)]).await;
    let text = api.get_batch_errors("batch_1").await.unwrap().unwrap();
    assert_eq!(text.lines().count(), 1);
    let error: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(error["code"], "invalid_json_line");

    let folder = tempfile::tempdir().unwrap();
    let saved = folder.path().join("errors.jsonl");
    let count = api.download_batch_errors("batch_1", &saved).await.unwrap();
    assert_eq!(count, 1);
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), text);

    // The report has the error, with the results file empty.
    let files = folder.path().join("files");
    let counts = api.download_all_batch_files("batch_1", &files).await;
    assert_eq!(counts.unwrap(), (0, 1));
    let results = files.join("batch_1_results.jsonl");
    assert_eq!(std::fs::read_to_string(&results).unwrap(), "");
    for errors in [saved, files.join("batch_1_errors.jsonl")] {
        let report = api
            .generate_batch_report(&results, Some(&errors), &folder.path().join("report.md"))
            .await
            .unwrap();
        assert_eq!((report.total_responses, report.error_responses), (1, 1));
        assert_eq!(report.error_types["invalid_json_line"], 1);
    }

    // A batch that failed isn't one without errors, even if it names none.
    for errors in [Value::Null, json!({"object": "list", "data": []})] {
        let (_server, api) = client::<BatchApi>(vec![batch(errors)]).await;
        let error = api.get_batch_errors("batch_1").await.unwrap_err();
        assert!(error.to_string().contains("batch_1 failed"), "{error}");
        let saved = folder.path().join("none.jsonl");
        assert!(api.download_batch_errors("batch_1", &saved).await.is_err());
        let files = api.download_all_batch_files("batch_1", folder.path()).await;
        assert!(files.is_err());
    }
    let mut done = batch(Value::Null);
    done["status"] = json!("completed");
    let (_server, api) = client::<BatchApi>(vec![done]).await;
    assert_eq!(api.get_batch_errors("batch_1").await.unwrap(), None);
}

#[tokio::test]
async fn embeddings_that_cannot_be_compared_are_an_error() {
    let reply = |vectors: &[&[f32]]| {
        let data: Vec<_> = vectors
            .iter()
            .enumerate()
            .map(|(i, vector)| json!({"object": "embedding", "index": i, "embedding": vector}))
            .collect();
        json!({"object": "list", "model": "m", "data": data,
            "usage": {"prompt_tokens": 1, "total_tokens": 1}})
    };
    let query: &[f32] = &[1.0, 0.0];
    for (query, candidates, best) in [
        (query, [&[-1.0, 1.0][..], &[1.0, 0.1]], Some(1)),
        // Other lengths, or only zeros, which would beat the opposite direction
        (query, [&[1.0], &[1.0]], None),
        (query, [&[-1.0, 0.0], &[0.0, 0.0]], None),
        (&[0.0, 0.0], [&[1.0, 0.0], &[0.0, 1.0]], None),
    ] {
        let replies = vec![reply(&[query]), reply(&candidates)];
        let (_server, api) = client::<EmbeddingsApi>(replies).await;
        let found = api.find_most_similar("m", "q", strings(&["a", "b"])).await;
        assert_eq!(found.ok().map(|(i, _)| i), best, "{query:?} {candidates:?}");
    }

    let (_server, api) = client::<EmbeddingsApi>(vec![reply(&[query])]).await;
    assert!(api.embed_with_dimensions("m", "a", 2).await.is_ok());
    let outcome = api.embed_with_dimensions("m", "a", 3).await;
    assert!(matches!(outcome, Err(OpenAIError::ParseError(_))));
}

/// A batch output line with an answer of the Responses API or of Chat Completions
fn answer(body: Value) -> String {
    json!({"custom_id": "a", "error": null, "response": {"status_code": 200, "body": body}})
        .to_string()
}

#[tokio::test]
async fn batch_answers_that_are_not_whole_count_as_errors() {
    let rule = "```yara\nrule a { condition: true }\n```";
    let chat = |message: Value, reason: &str| {
        answer(json!({"choices": [{"message": message, "finish_reason": reason}]}))
    };
    let responses = |status: &str, reason: Value, part: Value| {
        answer(
            json!({"status": status, "error": null, "incomplete_details": reason,
            "output": [{"type": "message", "content": [part]}]}),
        )
    };
    let text = || json!({"type": "output_text", "text": rule});
    let call =
        || json!({"id": "c1", "type": "function", "function": {"name": "f", "arguments": "{}"}});
    let lines = [
        chat(json!({"content": rule}), "stop"),
        responses("completed", Value::Null, text()),
        chat(json!({"content": rule}), "length"),
        chat(json!({"content": rule, "refusal": "No"}), "stop"),
        responses("incomplete", json!({"reason": "max_output_tokens"}), text()),
        responses("incomplete", Value::Null, text()),
        responses(
            "completed",
            Value::Null,
            json!({"type": "refusal", "refusal": "No"}),
        ),
        "{\"custom_id\": \"cut".to_string(),
        chat(
            json!({"content": "```yara\nI can't write that rule.\n```"}),
            "stop",
        ),
        "{\"custom_id\": \"a\", \"response\": null, \"error\": null}".to_string(),
        "42".to_string(),
        answer(Value::Null),
        answer(json!({"choices": []})),
        chat(json!({"content": ""}), "stop"),
        answer(json!({"status": "completed", "output": []})),
        answer(json!({"status": "completed", "output": [
            {"type": "function_call", "call_id": "c1", "name": "f", "arguments": "{}"}]})),
        // The same call, cut off and without its arguments
        answer(
            json!({"status": "completed", "output": [{"type": "function_call",
            "call_id": "c1", "name": "f", "arguments": "{", "status": "incomplete"}]}),
        ),
        answer(json!({"status": "completed", "output": [
            {"type": "function_call", "call_id": "c1", "name": "f"}]})),
        answer(json!({"status": "completed", "output": [
            {"type": "function_call", "call_id": "c1", "name": "f", "arguments": "{}"},
            {"type": "function_call", "name": "f", "arguments": "{}"}]})),
        // Two calls with one ID, on their own and next to a text
        answer(json!({"status": "completed", "output": [
            {"type": "function_call", "call_id": "c1", "name": "f", "arguments": "{}"},
            {"type": "custom_tool_call", "call_id": "c1", "name": "g", "input": ""}]})),
        answer(json!({"status": "completed", "output": [
            {"type": "message", "content": [text()]},
            {"type": "function_call", "call_id": "c1", "name": "f", "arguments": "{}"},
            {"type": "function_call", "call_id": "c1", "name": "f", "arguments": "{}"}]})),
        chat(
            json!({"content": rule, "tool_calls": [call(), call()]}),
            "tool_calls",
        ),
        // The older form of a call doesn't make up for them, but is an answer on its own.
        chat(
            json!({"content": null, "tool_calls": [call(), call()],
                "function_call": {"name": "f", "arguments": "{}"}}),
            "tool_calls",
        ),
        chat(
            json!({"content": null, "tool_calls": call(),
                "function_call": {"name": "f", "arguments": "{}"}}),
            "tool_calls",
        ),
        chat(json!({"content": rule, "tool_calls": call()}), "stop"),
        chat(
            json!({"content": null, "tool_calls": [],
                "function_call": {"name": "f", "arguments": "{}"}}),
            "function_call",
        ),
        answer(json!({"status": "completed", "output": [
            {"type": "mcp_approval_request", "id": "mcpr_1", "name": "f"}]})),
        // Items without anything to use or to do
        answer(json!({"object": "response", "status": "completed", "output": [{}]})),
        answer(json!({"object": "response", "status": "completed", "output": [null]})),
        answer(json!({"status": "completed", "output": [{"type": "function_call"}]})),
        answer(json!({"status": "completed", "output": [{"type": "something_new"}]})),
        // The API ran this call itself.
        answer(json!({"status": "completed", "output": [
            {"type": "shell_call", "call_id": "c1"},
            {"type": "shell_call_output", "call_id": "c1"}]})),
        answer(json!({"object": "list", "data": [{"object": "embedding", "embedding": [0.1]}]})),
        answer(
            json!({"object": "list", "data": [{"embedding": [1, -0.5]}, {"embedding": "zcw="}]}),
        ),
        // Replies of the Responses API without an output
        answer(json!({"object": "response", "status": "incomplete", "output": null})),
        answer(json!({"object": "response", "status": "incomplete",
            "incomplete_details": {"reason": "content_filter"}})),
        answer(json!({"object": "response", "status": "completed", "output": null})),
        answer(json!({"object": "response", "status": "completed"})),
        // A video, an image and the result of a moderation
        answer(json!({"object": "video", "status": "completed"})),
        answer(json!({"created": 1, "data": [{"b64_json": "aGk="}]})),
        answer(json!({"id": "modr-1", "results": [{"flagged": false}]})),
        // The same replies without a result
        answer(json!({"object": "list", "data": []})),
        answer(json!({"object": "list", "data": [{"embedding": []}]})),
        answer(json!({"object": "list", "data": [{"embedding": [null]}]})),
        answer(json!({"object": "list", "data": [{"embedding": [0.1, null]}]})),
        answer(json!({"object": "list", "data": [{"embedding": [0.1, "0.2"]}]})),
        answer(json!({"object": "list", "model": "m"})),
        answer(json!({"created": 1, "data": [{"revised_prompt": "a"}]})),
        answer(json!({"id": "modr-1", "results": null})),
        answer(json!({"object": "video", "id": "v"})),
        answer(json!({"object": "chat.completion"})),
        answer(json!({})),
        // Only a tool that prepares an answer ran.
        answer(json!({"status": "completed", "output": [{"type": "web_search_call"}]})),
        answer(json!({"status": "completed", "output": [
            {"type": "image_generation_call", "result": null}]})),
        chat(json!({"content": rule}), "a new reason"),
        chat(
            json!({"content": null, "tool_calls": [call()]}),
            "tool_calls",
        ),
        chat(
            json!({"content": null, "tool_calls": [call(), call()]}),
            "tool_calls",
        ),
        // Calls that nobody can answer
        chat(
            json!({"content": null, "tool_calls": [null, call()]}),
            "tool_calls",
        ),
        chat(json!({"content": null, "tool_calls": [null]}), "tool_calls"),
        chat(
            json!({"content": null, "tool_calls": [{"id": "c1"}]}),
            "tool_calls",
        ),
        chat(
            json!({"content": null, "function_call": {}}),
            "function_call",
        ),
        chat(
            json!({"content": null, "function_call": {"name": "f"}}),
            "function_call",
        ),
        chat(
            json!({"content": rule, "function_call": {"name": "f", "arguments": null}}),
            "stop",
        ),
        // Nothing says that these are whole.
        answer(json!({"choices": [{"message": {"content": rule}, "finish_reason": null}]})),
        answer(json!({"choices": [{"message": {"content": rule}}]})),
        answer(json!({"object": "response", "output": [
            {"type": "message", "content": [text()]}]})),
        // The rule is only a comment.
        chat(
            json!({"content": "// rule demo { condition: true }"}),
            "stop",
        ),
        // A word in a string is no condition.
        chat(
            json!({"content": "```yara\nrule demo { strings: $a = \"condition\" }\n```"}),
            "stop",
        ),
    ];
    let folder = tempfile::tempdir().unwrap();
    let (results, report) = (folder.path().join("r.jsonl"), folder.path().join("r.md"));
    let numbered = lines.iter().enumerate();
    let numbered = numbered.map(|(i, line)| line.replace("\"a\"", &format!("\"a{i}\"")));
    std::fs::write(&results, numbered.collect::<Vec<_>>().join("\n")).unwrap();
    let api = BatchApi::new("test-key").unwrap();
    let report = api.generate_batch_report(&results, None, &report).await;
    let report = report.unwrap();
    assert_eq!(report.total_responses, lines.len());
    assert_eq!(report.successful_responses, 14);
    assert_eq!(report.yara_rules_found, 2);
    let mut types: Vec<_> = report.error_types.into_iter().collect();
    types.sort();
    let expected = [
        ("a new reason", 1),
        ("content_filter", 1),
        ("empty", 24),
        ("incomplete", 5),
        ("invalid_tool_calls", 17),
        ("length", 1),
        ("max_output_tokens", 1),
        ("refusal", 2),
        ("unreadable", 2),
    ];
    assert_eq!(types, expected.map(|(name, n)| (name.to_string(), n)));

    let rules = folder.path().join("rules");
    assert_eq!(api.process_yara_results(&results, &rules).await.unwrap(), 2);
}

/// An output message that holds a rule
fn message(role: Value, status: Value) -> Value {
    let text = "```yara\nrule a { condition: true }\n```";
    json!({"type": "message", "role": role, "status": status,
        "content": [{"type": "output_text", "text": text}]})
}

#[tokio::test]
async fn a_batch_answer_with_a_partial_message_counts_as_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let results = folder.path().join("results");
    let rules = folder.path().join("rules");
    let api = BatchApi::new("test-key").unwrap();
    let whole = || message(json!("assistant"), json!("completed"));
    let partial = |status: &str| message(json!("assistant"), json!(status));
    let computer =
        |status: &str| json!({"type": "computer_call", "call_id": "c", "status": status});
    let done = || json!({"type": "computer_call_output", "call_id": "c"});
    let image = |status: Value, result: Value| json!({"type": "image_generation_call", "id": "ig", "status": status, "result": result});
    let untyped = |status: &str| json!({"type": "message", "role": "assistant", "status": status, "content": [{}]});
    let drawn = |status: &str| image(json!(status), json!("aW1n"));
    for (output, problem) in [
        (vec![whole()], None),
        (vec![message(Value::Null, Value::Null)], None),
        (vec![partial("incomplete")], Some("incomplete")),
        (vec![partial("in_progress")], Some("incomplete")),
        (vec![whole(), partial("incomplete")], Some("incomplete")),
        (vec![partial("in_progress"), whole()], Some("incomplete")),
        // A part without a type can't be read, but the status still counts.
        (vec![untyped("incomplete"), whole()], Some("incomplete")),
        (vec![whole(), untyped("incomplete")], Some("incomplete")),
        (vec![untyped("completed"), whole()], Some("unreadable")),
        (vec![whole(), untyped("completed")], Some("unreadable")),
        // Only the messages of the assistant are its answer.
        (
            vec![message(json!("user"), json!("incomplete")), whole()],
            None,
        ),
        (
            vec![message(json!("user"), json!("completed"))],
            Some("empty"),
        ),
        (
            vec![message(json!("tool"), json!("completed"))],
            Some("empty"),
        ),
        (vec![computer("incomplete")], Some("incomplete")),
        (vec![whole(), computer("incomplete")], Some("incomplete")),
        (vec![computer("in_progress")], Some("incomplete")),
        (vec![whole(), computer("in_progress")], Some("incomplete")),
        (vec![whole(), computer("in_progress"), done()], None),
        (vec![whole(), computer("completed")], None),
        (vec![drawn("incomplete")], Some("incomplete")),
        (vec![whole(), drawn("incomplete")], Some("incomplete")),
        (vec![drawn("generating"), whole()], Some("incomplete")),
        (
            vec![whole(), image(json!("failed"), Value::Null)],
            Some("incomplete"),
        ),
        (vec![whole(), drawn("completed")], None),
        (vec![whole(), image(Value::Null, json!("aW1n"))], None),
    ] {
        let line = answer(json!({"object": "response", "status": "completed", "output": output}));
        std::fs::write(&results, line).unwrap();
        let report = folder.path().join("report");
        let report = api.generate_batch_report(&results, None, &report).await;
        let report = report.unwrap();
        let types: Vec<_> = report.error_types.keys().map(String::as_str).collect();
        assert_eq!(types, Vec::from_iter(problem), "{output:?}");

        let count = usize::from(problem.is_none());
        assert_eq!(report.successful_responses, count);
        assert_eq!(report.yara_rules_found, count);
        let written = api.process_yara_results(&results, &rules).await.unwrap();
        assert_eq!(written, count, "{output:?}");
        assert_eq!(std::fs::read_dir(&rules).unwrap().count(), count);
        std::fs::remove_dir_all(&rules).unwrap();
    }
}

#[tokio::test]
async fn each_custom_id_of_a_batch_counts_once() {
    let line = |id: Value, rule: &str| {
        let text = format!("```yara\nrule {rule} {{ condition: true }}\n```");
        json!({"custom_id": id, "error": null, "response": {"status_code": 200, "body":
            {"choices": [{"message": {"content": text}, "finish_reason": "stop"}]}}})
        .to_string()
    };
    let folder = tempfile::tempdir().unwrap();
    let path = |name: &str| folder.path().join(name);
    let results = [
        line(json!("a"), "one"),
        line(json!("a"), "two"),
        line(json!("b"), "three"),
        line(Value::Null, "four"),
        line(json!(""), "five"),
    ];
    std::fs::write(path("results"), results.join("\n")).unwrap();
    let failed = |id: &str| json!({"custom_id": id, "error": {"code": "expired"}}).to_string();
    // The errors of a batch as a whole have no ID.
    let whole = json!({"code": "invalid"}).to_string();
    let errors = [failed("b"), failed("c"), whole.clone(), whole];
    std::fs::write(path("errors"), errors.join("\n")).unwrap();

    let api = BatchApi::new("test-key").unwrap();
    let report = api
        .generate_batch_report(&path("results"), Some(&path("errors")), &path("report"))
        .await
        .unwrap();
    assert_eq!(
        (report.total_responses, report.successful_responses),
        (9, 2)
    );
    let mut types: Vec<_> = report.error_types.into_iter().collect();
    types.sort();
    let expected = [
        ("duplicate", 2),
        ("expired", 1),
        ("invalid", 2),
        ("unreadable", 2),
    ];
    assert_eq!(types, expected.map(|(name, n)| (name.to_string(), n)));

    // Neither rule may replace the other.
    let error = api
        .process_yara_results(&path("results"), &path("rules"))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("\"a\""), "{error}");
    assert_eq!(std::fs::read_dir(path("rules")).unwrap().count(), 0);
}

#[tokio::test]
async fn the_last_events_of_a_fine_tuning_job_arrive() {
    let job = |status: &str| {
        json!({"id": "ftjob-1", "object": "fine_tuning.job", "created_at": 1, "model": "m",
            "organization_id": "org", "status": status, "training_file": "file-1",
            "result_files": [], "hyperparameters": {"n_epochs": 1}, "seed": 1})
    };
    // Newest first, as the API lists them
    let events = |ids: &[u32], has_more: bool| {
        let data: Vec<_> = ids
            .iter()
            .map(|id| {
                json!({"id": format!("e{id}"), "object": "fine_tuning.job.event",
                    "created_at": id, "level": "info", "message": id.to_string()})
            })
            .collect();
        json!({"object": "list", "data": data, "has_more": has_more})
    };
    let (_server, api) = client::<FineTuningApi>(vec![
        job("running"),
        events(&[3, 2], true),
        events(&[1], false),
        job("succeeded"),
        events(&[5, 4, 3], true),
    ])
    .await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let job = api
        .monitor_fine_tuning_job(
            "ftjob-1",
            Some(Duration::from_millis(1)),
            Some(Box::new(move |event| {
                log.lock().unwrap().push(event.message.clone());
            })),
        )
        .await
        .unwrap();
    assert_eq!(job.id, "ftjob-1");
    assert_eq!(*seen.lock().unwrap(), ["1", "2", "3", "4", "5"]);
}
