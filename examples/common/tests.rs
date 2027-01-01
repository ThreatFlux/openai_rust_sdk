//! Tests of the helpers

use super::*;
use serde_json::{Value, json};
use std::env;
use std::sync::Mutex;

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn missing_values_are_not_shown_as_zero() {
    assert_eq!(show_bytes(None), "not reported");
    assert_eq!(show_bytes(Some(0)), "0 bytes");
    assert_eq!(show(None::<u32>), "not reported");
    assert_eq!(show_tokens(0), "not reported");
    assert_eq!(show_tokens(7), "7");
    assert_eq!(show(Some(0)), "0");
    assert_eq!(show_time(None), "not reported");
    assert_eq!(show_time(Some(0)), "1970-01-01 00:00:00 UTC");
    assert_eq!(show_time(Some(1_798_700_000)), "2026-12-31 06:53:20 UTC");
    assert_eq!(show_time(Some(u64::MAX)), format!("Unix time {}", u64::MAX));
}

#[test]
fn a_batch_without_counts_is_not_a_success() {
    let _lock = PROBLEMS_LOCK.blocking_lock();
    let mut counts = BatchRequestCounts::default();
    assert_eq!(show_counts(&counts), "not reported");
    (counts.total, counts.completed, counts.failed) = (3, 1, 2);
    assert_eq!(show_counts(&counts), "3 total, 1 completed, 2 failed");

    let mut report = BatchReport::default();
    let none = BatchRequestCounts::default();
    assert!(batch_outcome(&report, &none).starts_with("⚠️"));
    report.add_successful_response(1, false);
    let whole = "🎉 Every request succeeded!";
    assert_eq!(batch_outcome(&report, &none), whole);
    // The files lack the requests that failed.
    assert!(batch_outcome(&report, &counts).starts_with("⚠️"));
    (counts.total, counts.failed) = (1, 0);
    assert_eq!(batch_outcome(&report, &counts), whole);
    report.add_error_response(None);
    assert_eq!(
        batch_outcome(&report, &counts),
        "⚠️ 1 of 2 responses hold no usable answer."
    );
}

/// An answer as the API sends it
fn reply(message: Value, finish_reason: &str) -> ResponseResult {
    let choice = json!({"index": 0, "message": message, "finish_reason": finish_reason});
    serde_json::from_value(json!({"choices": [choice]})).unwrap()
}

#[test]
fn missing_usage_is_not_shown_as_zero() {
    let mut response = reply(json!({"content": "Hi"}), "stop");
    assert_eq!(show_usage(&response), "not reported");
    response.usage = Some(serde_json::from_value(json!({})).unwrap());
    assert_eq!(show_usage(&response), "not reported");
    let usage = json!({"prompt_tokens": 2, "completion_tokens": 1, "total_tokens": 3});
    response.usage = Some(serde_json::from_value(usage).unwrap());
    assert_eq!(show_usage(&response), "3 (prompt: 2, completion: 1)");
}

#[test]
fn a_whole_answer_is_shown_as_it_is() {
    let whole = reply(json!({"content": "Größe"}), "stop");
    assert!(is_whole(&whole));
    assert_eq!(mark(&whole), "✅");
    assert_eq!(answer(&whole), "Größe");
    assert_eq!(answer_start(&whole, 3), "Grö...");
    assert_eq!(answer_start(&whole, 5), "Größe");
}

#[test]
fn an_answer_with_only_calls_is_whole() {
    let call = json!({"id": "1", "call_id": "1", "name": "f", "arguments": "{}"});
    let calls = reply(json!({"function_calls": [call]}), "tool_calls");
    assert!(is_whole(&calls));
    assert_eq!(answer(&calls), "(no text)");
}

#[test]
fn other_answers_say_what_is_wrong() {
    let cases = [
        (json!({"content": "Rust is"}), "Rust is (cut off: length)"),
        (json!({}), "(cut off: length)"),
        (json!({"refusal": "I can't"}), "(refused: I can't)"),
    ];
    for (message, text) in cases {
        let response = reply(message, "length");
        assert!(!is_whole(&response));
        assert_eq!(mark(&response), "⚠️");
        assert_eq!(answer(&response), text);
    }
    let long = reply(json!({"content": "Rust is"}), "length");
    assert_eq!(answer_start(&long, 4), "Rust... (cut off: length)");
    assert_eq!(answer(&reply(json!({}), "stop")), "(no text)");
    assert!(!is_whole(&reply(json!({}), "stop")));

    let none: ResponseResult = serde_json::from_value(json!({})).unwrap();
    assert!(!is_whole(&none));
    assert_eq!(answer(&none), "(no answer)");
}

#[test]
fn function_answers_say_what_is_wrong() {
    let _lock = PROBLEMS_LOCK.blocking_lock();
    let shown = |content: Option<&str>, refusal: Option<&str>, response: Value| {
        function_answer(&FunctionResponseResult {
            content: content.map(str::to_string),
            refusal: refusal.map(str::to_string),
            function_calls: Vec::new(),
            response,
        })
    };
    let whole = || json!({"choices": [{"finish_reason": "stop"}]});
    assert_eq!(shown(Some("Hi"), None, whole()), "Hi");
    assert_eq!(shown(None, None, whole()), "(no text)");
    assert_eq!(shown(Some(" \n"), None, whole()), "(no text)");
    assert_eq!(shown(None, Some("no"), whole()), "(refused: no)");
    assert_eq!(shown(Some("Hi"), None, json!({})), "Hi (cut off)");
    let cut_off = json!({"status": "incomplete", "output": []});
    assert_eq!(shown(Some("Hi"), None, cut_off), "Hi (cut off)");
}

#[test]
fn events_of_the_responses_api_end_with_an_answer_or_a_problem() {
    let end = |event: Value| stream_end(serde_json::from_value(event).unwrap());
    let ends = |kind: &str, status: &str, parts: Value, more: Value| {
        let mut response = json!({"id": "resp_1", "object": "response", "created_at": 1,
            "status": status, "model": "m", "output": [{"type": "message", "id": "msg_1",
                "role": "assistant", "status": status, "content": parts}]});
        for (name, value) in more.as_object().unwrap() {
            response[name] = value.clone();
        }
        end(json!({"type": kind, "sequence_number": 1, "response": response})).unwrap()
    };
    let part = |text: &str| json!({"type": "output_text", "text": text, "annotations": []});

    let parts = json!([part("One, "), part("two")]);
    let whole = ends("response.completed", "completed", parts, json!({})).unwrap();
    assert_eq!(whole.output_text(), "One, two");
    let refused = json!([{"type": "refusal", "refusal": "No"}]);
    let refused = ends("response.completed", "completed", refused, json!({}));
    assert_eq!(refused.unwrap_err(), "the model refused: No");
    let empty = ends(
        "response.completed",
        "completed",
        json!([part(" ")]),
        json!({}),
    );
    assert_eq!(empty.unwrap_err(), "the answer has no text");

    let reason = json!({"incomplete_details": {"reason": "steered"}});
    let cut = ends(
        "response.incomplete",
        "incomplete",
        json!([part("On")]),
        reason,
    );
    assert_eq!(cut.unwrap_err(), "the answer was cut off: steered");
    let error = json!({"error": {"code": "server_error", "message": "boom"}});
    let failed = ends("response.failed", "failed", json!([]), error);
    assert_eq!(failed.unwrap_err(), "the response failed: boom");
    let queued = ends("response.completed", "queued", json!([]), json!({}));
    assert_eq!(queued.unwrap_err(), "the answer isn't finished: Queued");

    let place = json!({"sequence_number": 1, "item_id": "msg_1", "output_index": 0,
        "content_index": 0, "refusal": "No", "delta": "On", "logprobs": []});
    let event = |kind: &str| {
        let mut event = place.clone();
        event["type"] = json!(kind);
        end(event)
    };
    let refused = event("response.refusal.done").unwrap();
    assert_eq!(refused.unwrap_err(), "the model refused: No");
    assert!(event("response.output_text.delta").is_none());
}

#[tokio::test]
async fn a_stream_is_whole_only_if_the_model_finished() {
    let _lock = PROBLEMS_LOCK.lock().await;
    let cases = [
        (json!({"content": "Hi"}), Some("stop"), None),
        (
            json!({"content": "Hi"}),
            Some("length"),
            Some("cut off: length"),
        ),
        (json!({"refusal": "No"}), Some("stop"), Some("refused")),
        (json!({}), Some("stop"), Some("no text")),
        (json!({"content": " \n"}), Some("stop"), Some("no text")),
        (
            json!({"content": "Hi"}),
            None,
            Some("the stream ended too early"),
        ),
    ];
    for (delta, finish_reason, problem) in cases {
        let choice = json!({"index": 0, "delta": delta, "finish_reason": finish_reason});
        let chunk = json!({
            "id": "1", "object": "chat.completion.chunk", "created": 0, "model": "m",
            "choices": [choice]
        });
        let chunk = serde_json::from_value(chunk).unwrap();
        let ended = print_stream(Box::pin(futures::stream::iter([Ok(chunk)]))).await;
        assert_eq!(ended.problem.as_deref(), problem);
    }
}

#[test]
fn problems_are_counted() {
    let _lock = PROBLEMS_LOCK.blocking_lock();
    let before = problems();
    print_answer("Answer", &reply(json!({"content": "Rust is"}), "length"));
    print_outcome("Test", &reply(json!({"refusal": "I can't"}), "stop"));
    print_failure("Test", &OpenAIError::streaming("closed"));
    assert_eq!(problems(), before + 3);
    print_problem("⚠️ Test");
    checked_answer(&reply(json!({"content": ""}), "stop"));
    assert_eq!(problems(), before + 5);
    print_outcome("Test", &reply(json!({"content": "Hi"}), "stop"));
    checked_answer(&reply(json!({"content": "Hi"}), "stop"));
    assert_eq!(problems(), before + 5);
    assert!(finish().is_err());
}

#[test]
fn an_example_with_a_failed_step_ends_with_an_error() {
    assert_eq!(outcome(0, true), Ok(()));
    assert_eq!(outcome(0, false), Ok(()));
    let error = "1 step failed or gave no whole answer";
    assert_eq!(outcome(1, true), Err(error.to_string()));
    let error = "3 steps failed or gave no whole answer. OPENAI_API_KEY is not set";
    assert_eq!(outcome(3, false), Err(error.to_string()));
}

#[test]
fn only_a_404_means_that_something_does_not_exist() {
    let api = |status_code| OpenAIError::Api {
        status_code,
        message: "sample".to_string(),
    };
    assert!(is_not_found(&api(404)));
    assert!(!is_not_found(&api(401)));
    assert!(!is_not_found(&OpenAIError::streaming("closed")));
}

#[test]
fn a_page_is_not_shown_as_the_whole_list() {
    assert_eq!(page_note(false), "");
    assert_eq!(page_note(true), " on this page (there are more)");
}

#[test]
fn test_get_api_key_or_default() {
    let _lock = ENV_LOCK.lock().unwrap();
    // Remove the env var if it exists for this test
    let original = env::var("OPENAI_API_KEY").ok();
    // These tests run in isolation and restore the process environment below.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment setup
    unsafe { env::remove_var("OPENAI_API_KEY") };

    let result = get_api_key_or_default("test-key");
    assert_eq!(result, "test-key");

    // Restore original value if it existed
    if let Some(original_key) = original {
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
        unsafe { env::set_var("OPENAI_API_KEY", original_key) };
    }
}

#[test]
fn test_try_get_api_key_with_key() {
    let _lock = ENV_LOCK.lock().unwrap();
    let original = env::var("OPENAI_API_KEY").ok();
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment setup
    unsafe { env::set_var("OPENAI_API_KEY", "test-key") };
    let result = try_get_api_key();
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "test-key");
    match original {
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
        Some(original_key) => unsafe { env::set_var("OPENAI_API_KEY", original_key) },
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
        None => unsafe { env::remove_var("OPENAI_API_KEY") },
    }
}

#[test]
fn a_saved_result_overwrites_no_file() {
    let directory = tempfile::tempdir().unwrap();
    let name = directory.path().join("my.report.txt");
    let new = || ResultFile::new(name.to_str().unwrap()).unwrap();
    let save = |content: &str| new().save(content.as_bytes()).unwrap();
    let count = || std::fs::read_dir(directory.path()).unwrap().count();
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    assert_eq!(save("first"), name);
    let second = save("second");
    assert_eq!(second, directory.path().join("my.report-2.txt"));
    assert_eq!(save("third"), directory.path().join("my.report-3.txt"));
    assert_eq!(
        (read(&name), read(&second)),
        ("first".into(), "second".into())
    );
    assert_eq!(count(), 3);

    // A file that takes the name while the result is still to come stays as it is.
    std::fs::remove_file(&name).unwrap();
    let pending = new();
    std::fs::write(&name, "yours").unwrap();
    let saved = pending.save(b"fourth").unwrap();
    assert_eq!(saved, directory.path().join("my.report-4.txt"));
    assert_eq!(
        (read(&name), read(&saved)),
        ("yours".into(), "fourth".into())
    );
    std::fs::remove_file(&name).unwrap();
    let pending = new();
    std::fs::write(&name, "yours").unwrap();
    assert_eq!(count(), 5);
    drop(pending);
    assert_eq!((read(&name), count()), ("yours".into(), 4));

    // A result that can't get its name is kept under the random one.
    let mut pending = new();
    pending.path = directory.path().join("no").join("file");
    let saved = pending.save(b"fifth").unwrap();
    assert_eq!((read(&saved), count()), ("fifth".into(), 5));

    let plain = directory.path().join("report");
    let save = || ResultFile::new(plain.to_str().unwrap()).unwrap().save(b"");
    assert_eq!(save().unwrap(), plain);
    assert_eq!(save().unwrap(), directory.path().join("report-2"));
}

#[test]
fn a_result_file_that_cannot_be_created_is_named() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("no").join("file");
    let error = ResultFile::new(missing.to_str().unwrap()).err().unwrap();
    assert_eq!(error.kind(), ErrorKind::NotFound);
    let name = missing.display().to_string();
    assert!(error.to_string().contains(&name), "{error}");

    // Only a directory can have such a name.
    for end in ["", ".", ".."] {
        for name in [end.to_string(), missing.join(end).display().to_string()] {
            let error = ResultFile::new(&name).err().unwrap();
            assert_eq!(error.kind(), ErrorKind::InvalidFilename, "{name:?}");
        }
    }
    let name = directory.path().join("file").join("");
    assert!(ResultFile::new(name.to_str().unwrap()).is_err());
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[test]
fn a_new_directory_is_empty() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("output");
    assert_eq!(new_dir(&output).unwrap(), output);
    std::fs::write(output.join("yours"), "yours").unwrap();
    let second = new_dir(&output).unwrap();
    assert_eq!(second, directory.path().join("output-2"));
    assert_eq!(std::fs::read_dir(second).unwrap().count(), 0);
}

#[test]
fn only_a_partial_message_of_the_assistant_is_a_problem() {
    let message = |role: &str, status: &str| {
        serde_json::json!({"type": "message", "role": role, "status": status,
            "content": [{"type": "output_text", "text": "Hello"}]})
    };
    for (first, second, problem) in [
        ("completed", "completed", None),
        ("incomplete", "completed", None),
        ("completed", "incomplete", Some("the answer was cut off")),
        ("completed", "in_progress", Some("the answer was cut off")),
    ] {
        let response = serde_json::json!({"id": "resp_1", "object": "response",
            "status": "completed", "output": [message("user", first), message("assistant", second)]});
        let response = serde_json::from_value(response).unwrap();
        assert_eq!(response_problem(&response).as_deref(), problem);
    }
}
