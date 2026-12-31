//! Calls that read several pages, poll, or take IDs and files from outside

use super::*;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::batch::{BatchApi, BatchStatus};
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::files::FilesApi;
use openai_rust_sdk::api::models::ModelsApi;
use openai_rust_sdk::api::uploads::UploadsApi;
use openai_rust_sdk::api::vector_stores::VectorStoresApi;
use openai_rust_sdk::models::files::{FilePurpose, FileUploadRequest};
use openai_rust_sdk::models::vector_stores::VectorStoreStatus;
use std::time::Duration;
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client<A: ApiClientConstructors>(server: &MockServer) -> A {
    A::new_with_base_url("test-key".to_string(), server.uri()).unwrap()
}

fn store(id: &str, status: &str) -> Value {
    json!({"id": id, "object": "vector_store", "created_at": 1, "name": "n", "usage_bytes": 10,
        "status": status, "expires_at": null, "last_active_at": null, "metadata": {},
        "file_counts": {"in_progress": 0, "completed": 1, "failed": 0, "cancelled": 0, "total": 1}})
}

fn file(id: &str) -> Value {
    json!({"id": id, "object": "file", "bytes": 5, "created_at": 1, "filename": "a.txt",
        "purpose": "user_data", "status": "processed"})
}

fn page(items: &[Value], has_more: bool) -> Value {
    json!({"object": "list", "data": items, "first_id": items[0]["id"],
        "last_id": items[items.len() - 1]["id"], "has_more": has_more})
}

/// Serve a list of two pages: `a` and `b`, then `c`
async fn two_pages(route: &str, item: impl Fn(&str) -> Value) -> MockServer {
    let server = MockServer::start().await;
    let first = page(&[item("a"), item("b")], true);
    Mock::given(path(route))
        .and(query_param_is_missing("after"))
        .respond_with(ResponseTemplate::new(200).set_body_json(first))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path(route))
        .and(query_param("after", "b"))
        .respond_with(ResponseTemplate::new(200).set_body_json(page(&[item("c")], false)))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn statistics_cover_every_page() {
    let server = two_pages("/v1/vector_stores", |id| store(id, "completed")).await;
    let stats = client::<VectorStoresApi>(&server)
        .get_usage_statistics()
        .await
        .unwrap();
    assert_eq!(stats["total_stores"], "3");
    assert_eq!(stats["total_usage_bytes"], "30");
    assert_eq!(stats["total_files"], "3");

    let server = two_pages("/v1/files", file).await;
    let stats = client::<FilesApi>(&server)
        .get_file_usage_stats()
        .await
        .unwrap();
    assert_eq!(stats["user_data"], (3, 15));
}

#[tokio::test]
async fn paging_ends_when_the_server_repeats_itself() {
    let server = MockServer::start().await;
    let same = page(&[store("a", "completed")], true);
    Mock::given(path("/v1/vector_stores"))
        .respond_with(ResponseTemplate::new(200).set_body_json(same))
        .expect(2)
        .mount(&server)
        .await;
    let api: VectorStoresApi = client(&server);
    let outcome = api.get_usage_statistics().await;
    assert!(matches!(outcome, Err(OpenAIError::ParseError(_))));
}

#[tokio::test]
async fn paging_goes_on_without_a_last_id() {
    let server = MockServer::start().await;
    for list in ["/v1/vector_stores", "/v1/files"] {
        let item = |id| {
            if list == "/v1/files" {
                file(id)
            } else {
                store(id, "completed")
            }
        };
        let first = json!({"object": "list", "data": [item("a")], "has_more": true});
        let second = json!({"object": "list", "data": [item("b")], "has_more": false});
        Mock::given(path(list))
            .and(query_param_is_missing("after"))
            .respond_with(ResponseTemplate::new(200).set_body_json(first))
            .mount(&server)
            .await;
        Mock::given(path(list))
            .and(query_param("after", "a"))
            .respond_with(ResponseTemplate::new(200).set_body_json(second))
            .mount(&server)
            .await;
    }
    let stats = client::<VectorStoresApi>(&server)
        .get_usage_statistics()
        .await
        .unwrap();
    assert_eq!(stats["total_stores"], "2");
    let stats = client::<FilesApi>(&server)
        .get_file_usage_stats()
        .await
        .unwrap();
    assert_eq!(stats["user_data"], (2, 10));
}

#[tokio::test]
async fn bulk_delete_covers_every_page_up_to_the_limit() {
    for (most, expected) in [
        (None, vec!["a", "b", "c"]),
        (Some(1), vec!["a"]),
        (Some(0), vec![]),
    ] {
        let server = MockServer::start().await;
        for (after, reply) in [
            (None, page(&[file("a"), file("b")], true)),
            (Some("b"), page(&[file("c")], false)),
        ] {
            let list = Mock::given(method("GET")).and(query_param("purpose", "user_data"));
            let list = match after {
                Some(after) => list.and(query_param("after", after)),
                None => list.and(query_param_is_missing("after")),
            };
            list.respond_with(ResponseTemplate::new(200).set_body_json(reply))
                .mount(&server)
                .await;
        }
        Mock::given(method("DELETE"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"id": "x", "object": "file", "deleted": true})),
            )
            .mount(&server)
            .await;
        let deleted = client::<FilesApi>(&server)
            .bulk_delete_files_by_purpose(FilePurpose::UserData, most)
            .await
            .unwrap();
        assert_eq!(deleted, expected);
    }
}

#[tokio::test]
async fn waiting_for_a_vector_store_ends_with_any_final_status() {
    for status in ["completed", "failed", "cancelled", "expired"] {
        let server = MockServer::start().await;
        Mock::given(path("/v1/vector_stores/vs_1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(store("vs_1", status)))
            .expect(1)
            .mount(&server)
            .await;
        let api: VectorStoresApi = client(&server);
        let done = api.wait_for_vector_store_ready("vs_1", Some(0), Some(0));
        assert_eq!(done.await.unwrap().status, VectorStoreStatus::from(status));
    }
}

/// Wait at most `limit` seconds, with status requests that take `delay` to answer.
/// Returns the result and how many were made, some time after the end.
async fn wait_for_batch(
    status: &str,
    delay: Duration,
    interval: u64,
    limit: u64,
) -> (Result<BatchStatus, OpenAIError>, usize) {
    let server = MockServer::start().await;
    let batch = json!({
        "id": "batch_1", "object": "batch", "endpoint": "/v1/responses", "errors": null,
        "input_file_id": "file_1", "completion_window": "24h", "status": status, "created_at": 1});
    let reply = ResponseTemplate::new(200).set_body_json(batch);
    Mock::given(path("/v1/batches/batch_1"))
        .respond_with(reply.set_delay(delay))
        .mount(&server)
        .await;
    let api: BatchApi = client(&server);
    let wait = api.wait_for_completion("batch_1", Some(interval), Some(limit));
    let result = tokio::time::timeout(Duration::from_secs(limit + 10), wait)
        .await
        .expect("the wait goes past its limit");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let requests = server.received_requests().await.unwrap().len();
    (result.map(|batch| batch.status), requests)
}

#[tokio::test]
async fn a_wait_ends_at_its_limit() {
    let (now, late) = (Duration::ZERO, Duration::from_secs(5));
    // An interval longer than the limit or as long, a request that is still running, and
    // a limit of zero, which checks once
    for (status, delay, interval, limit) in [
        ("in_progress", now, 30, 1),
        ("in_progress", now, 1, 1),
        ("completed", late, 30, 1),
        ("in_progress", now, 30, 0),
    ] {
        let (result, requests) = wait_for_batch(status, delay, interval, limit).await;
        let error = result.unwrap_err();
        assert!(matches!(error, OpenAIError::Timeout(_)), "{error}");
        assert_eq!(requests, 1, "{status} {interval} {limit}");
    }
    let (result, requests) = wait_for_batch("completed", now, 30, 0).await;
    assert_eq!((result.unwrap(), requests), (BatchStatus::Completed, 1));
}

#[tokio::test]
async fn a_batch_without_results_still_gives_its_errors() {
    let server = MockServer::start().await;
    for (id, error_file) in [("batch_1", json!("file-x")), ("batch_2", Value::Null)] {
        Mock::given(path(format!("/v1/batches/{id}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": id, "object": "batch", "endpoint": "/v1/responses", "errors": null,
                "input_file_id": "file_1", "completion_window": "24h", "status": "completed",
                "output_file_id": null, "error_file_id": error_file, "created_at": 1})))
            .mount(&server)
            .await;
    }
    Mock::given(path("/v1/files/file-x/content"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{}\n{}\n"))
        .mount(&server)
        .await;
    let api: BatchApi = client(&server);
    let folder = tempfile::tempdir().unwrap();
    let counts = api.download_all_batch_files("batch_1", folder.path()).await;
    assert_eq!(counts.unwrap(), (0, 2));
    let read = |name: &str| std::fs::read_to_string(folder.path().join(name)).unwrap();
    assert_eq!(read("batch_1_errors.jsonl"), "{}\n{}\n");
    assert_eq!(read("batch_1_results.jsonl"), "");
    let error = api
        .download_all_batch_files("batch_2", folder.path())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("no output file"), "{error}");
}

#[tokio::test]
async fn uploads_start_without_a_concurrency_limit_of_their_own() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(file("file_1")))
        .mount(&server)
        .await;
    let api: FilesApi = client(&server);
    let request = FileUploadRequest::new(b"x".to_vec(), "a.txt".into(), FilePurpose::UserData);
    let uploads = api.upload_files_parallel(vec![request], Some(0));
    let results = tokio::time::timeout(Duration::from_secs(5), uploads)
        .await
        .expect("the uploads never started");
    assert!(results[0].is_ok());
}

#[tokio::test]
async fn giving_up_on_parallel_uploads_ends_them() {
    let server = MockServer::start().await;
    let reply = ResponseTemplate::new(200).set_body_json(file("file_1"));
    Mock::given(method("POST"))
        .respond_with(reply.set_delay(Duration::from_millis(300)))
        .mount(&server)
        .await;
    let api: FilesApi = client(&server);
    let request = FileUploadRequest::new(b"x".to_vec(), "a.txt".into(), FilePurpose::UserData);
    let uploads = api.upload_files_parallel(vec![request; 4], Some(1));
    let limit = Duration::from_millis(100);
    assert!(tokio::time::timeout(limit, uploads).await.is_err());
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(server.received_requests().await.unwrap().len() <= 1);
}

#[tokio::test]
async fn ids_stay_one_path_segment() {
    let server = MockServer::start().await;
    let (files, stores, batches, uploads, models) = (
        client::<FilesApi>(&server),
        client::<VectorStoresApi>(&server),
        client::<BatchApi>(&server),
        client::<UploadsApi>(&server),
        client::<ModelsApi>(&server),
    );
    let _ = files.delete_file("f/../g?h#i").await;
    let _ = stores.delete_vector_store("vs_1/files/file_1").await;
    let _ = stores.delete_vector_store_file("vs_1", "a b").await;
    let _ = batches.cancel_batch("b/c").await;
    let _ = uploads.cancel_upload("u/c").await;
    let _ = models.retrieve_model("ft:gpt-6-luna:org::id").await;
    let sent: Vec<_> = server.received_requests().await.unwrap();
    let paths: Vec<_> = sent.iter().map(|request| request.url.path()).collect();
    assert_eq!(
        paths,
        [
            "/v1/files/f%2F..%2Fg%3Fh%23i",
            "/v1/vector_stores/vs_1%2Ffiles%2Ffile_1",
            "/v1/vector_stores/vs_1/files/a%20b",
            "/v1/batches/b%2Fc/cancel",
            "/v1/uploads/u%2Fc/cancel",
            "/v1/models/ft:gpt-6-luna:org::id",
        ]
    );

    for id in ["", ".", ".."] {
        assert!(files.delete_file(id).await.is_err());
        assert!(files.retrieve_file(id).await.is_err());
        assert!(stores.delete_vector_store_file("vs_1", id).await.is_err());
        assert!(batches.get_batch_status(id).await.is_err());
        assert!(uploads.cancel_upload(id).await.is_err());
        assert!(models.delete_model(id).await.is_err());
    }
    assert_eq!(server.received_requests().await.unwrap().len(), paths.len());
}

#[test]
fn a_timestamp_beyond_the_clock_is_shown_as_a_number() {
    let mut far = file("file_1");
    far["created_at"] = json!(u64::MAX);
    let far: openai_rust_sdk::models::files::File = serde_json::from_value(far).unwrap();
    assert_eq!(far.created_at_formatted(), u64::MAX.to_string());
}

/// A line of a batch output file, as OpenAI documents it
fn output_line(custom_id: &str, content: &str) -> String {
    json!({"id": "batch_req_1", "custom_id": custom_id, "error": null,
        "response": {"status_code": 200, "request_id": "r", "body": {"choices": [
            {"index": 0, "message": {"role": "assistant", "content": content},
                "finish_reason": "stop"}]}}})
    .to_string()
}

#[tokio::test]
async fn a_batch_report_counts_each_line_once() {
    let folder = tempfile::tempdir().unwrap();
    let results = folder.path().join("results.jsonl");
    let errors = folder.path().join("errors.jsonl");
    let responses = json!({"custom_id": "b", "error": null, "response": {"status_code": 200,
        "body": {"status": "completed", "output": [{"type": "reasoning", "summary": []}, {"type": "message",
            "content": [{"type": "output_text", "text": "world"}]}]}}});
    let embedding = json!({"custom_id": "e", "error": null, "response": {"status_code": 200,
        "body": {"object": "list", "data": [{"object": "embedding", "embedding": [0.1]}]}}});
    let tool_only = json!({"custom_id": "f", "error": null, "response": {"status_code": 200,
        "body": {"choices": [{"index": 0, "message": {"role": "assistant", "content": null,
            "tool_calls": [{"id": "call_1", "type": "function",
                "function": {"name": "scan", "arguments": "{}"}}]}, "finish_reason": "tool_calls"}]}}});
    // Failed requests count once, also when their line is in the results file or has text,
    // and no rule is taken from it.
    let rule = "```yara\nrule g { condition: true }\n```";
    let failed = json!({"custom_id": "g", "error": {"code": null}, "response": {
        "status_code": 500, "body": {"choices": [{"message": {"content": rule}}],
            "error": {"code": "server_error"}}}});
    // A reply of the Responses API can fail although its HTTP status is fine.
    let refused = json!({"custom_id": "h", "error": null, "response": {"status_code": 200,
        "body": {"status": "failed", "output": [], "error": {"type": "content_filter"}}}});
    let unfinished = |status: &str| {
        json!({"custom_id": status, "error": null, "response": {"status_code": 200, "body": {
            "status": status, "error": null, "output": [{"type": "message", "content": [
                {"type": "output_text", "text": rule}]}]}}})
    };
    let lines = [
        output_line("a", "h\u{e9}llo"),
        responses.to_string(),
        embedding.to_string(),
        tool_only.to_string(),
        failed.to_string(),
        refused.to_string(),
        unfinished("failed").to_string(),
        unfinished("cancelled").to_string(),
        String::new(),
    ];
    std::fs::write(&results, lines.join("\n")).unwrap();
    let refused = json!({"id": "batch_req_2", "custom_id": "c", "error": null, "response": {
        "status_code": 400, "request_id": "r", "body": {"error": {"code": "invalid_model"}}}});
    let expired = json!({"id": "batch_req_3", "custom_id": "d", "response": null,
        "error": {"code": "batch_expired", "message": "m"}});
    std::fs::write(&errors, format!("{refused}\n{expired}\n")).unwrap();

    let api = BatchApi::new("test-key").unwrap();
    let output = folder.path().join("report.md");
    let missing = folder.path().join("missing.jsonl");
    for (results, errors) in [(&missing, &errors), (&results, &missing)] {
        let report = api
            .generate_batch_report(results, Some(errors), &output)
            .await;
        assert!(report.is_err());
        assert!(!output.exists());
    }
    let report = api
        .generate_batch_report(&results, Some(&errors), &output)
        .await
        .unwrap();
    assert_eq!(report.successful_responses, 4);
    assert_eq!(report.error_responses, 6);
    assert_eq!(report.total_responses, 10);
    assert_eq!(report.yara_rules_found, 0);
    assert_eq!(report.total_tokens, "helloworld".len());
    assert_eq!(report.error_types["server_error"], 1);
    assert_eq!(report.error_types["content_filter"], 1);
    assert_eq!(report.error_types["invalid_model"], 1);
    assert_eq!(report.error_types["batch_expired"], 1);

    let rules = folder.path().join("rules");
    assert_eq!(api.process_yara_results(&results, &rules).await.unwrap(), 0);
    assert_eq!(std::fs::read_dir(&rules).unwrap().count(), 0);
}

#[tokio::test]
async fn an_incomplete_fenced_rule_does_not_write_its_quoted_example() {
    let folder = tempfile::tempdir().unwrap();
    let results = folder.path().join("results.jsonl");
    let rules = folder.path().join("rules");
    let reply = "```yara\nrule outer { strings: $a = \"rule inner { condition: true }\"\n```";
    std::fs::write(&results, output_line("incomplete", reply)).unwrap();

    let api = BatchApi::new("test-key").unwrap();
    assert_eq!(api.process_yara_results(&results, &rules).await.unwrap(), 0);
    assert_eq!(std::fs::read_dir(&rules).unwrap().count(), 0);
}

#[tokio::test]
async fn rules_are_only_written_into_the_output_directory() {
    let folder = tempfile::tempdir().unwrap();
    let results = folder.path().join("results.jsonl");
    let output = folder.path().join("rules");
    let api = BatchApi::new("test-key").unwrap();
    let rule = "```yara\nrule a { condition: true }\n```";

    std::fs::write(&results, output_line("basic_001", rule)).unwrap();
    let written = api.process_yara_results(&results, &output).await.unwrap();
    assert_eq!(written, 1);
    assert!(output.join("basic_001.yar").exists());

    let absolute = folder.path().join("absolute").display().to_string();
    for id in ["../escaped", "a/../../escaped", "..", "", &absolute] {
        std::fs::write(&results, output_line(id, rule)).unwrap();
        let outcome = api.process_yara_results(&results, &output).await;
        assert!(matches!(outcome, Err(OpenAIError::FileError(_))), "{id}");
    }
    assert!(!folder.path().join("escaped.yar").exists());
    assert!(!folder.path().join("absolute.yar").exists());
}

#[tokio::test]
async fn a_repeated_custom_id_gives_neither_a_rule_nor_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let results = folder.path().join("results.jsonl");
    let output = folder.path().join("rules");
    let api = BatchApi::new("test-key").unwrap();
    let prose = output_line("same", "I can't write that rule.");
    let rule = output_line("same", "```yara\nrule a { condition: true }\n```");
    let failed = json!({"custom_id": "same", "error": {"code": "expired"}}).to_string();

    for (lines, rules, successes) in [
        ([&prose, &rule], 0, 1),
        ([&failed, &rule], 0, 0),
        ([&rule, &prose], 1, 1),
    ] {
        let content = lines.map(|line| line.trim()).join("\n");
        std::fs::write(&results, content).unwrap();
        let report = api
            .generate_batch_report(&results, None, &folder.path().join("report"))
            .await
            .unwrap();
        assert_eq!(report.yara_rules_found, rules);
        assert_eq!(report.successful_responses, successes);
        assert_eq!(report.error_types["duplicate"], 1);

        let written = api.process_yara_results(&results, &output).await;
        match rules {
            0 => assert!(written.unwrap_err().to_string().contains("\"same\"")),
            rules => assert_eq!(written.unwrap(), rules),
        }
        assert_eq!(std::fs::read_dir(&output).unwrap().count(), rules);
    }
}
