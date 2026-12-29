//! Retries, timeouts, headers and response metadata of the shared HTTP client

#![allow(clippy::pedantic, clippy::nursery)]

use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::base::{HttpClient, HttpClientBuilder, RetryPolicy};
use reqwest::Method;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn builder(server: &MockServer) -> HttpClientBuilder {
    HttpClient::builder("test-key").base_url(server.uri())
}

fn fast_retries(max_retries: u32) -> RetryPolicy {
    RetryPolicy {
        initial_delay: Duration::from_millis(1),
        ..RetryPolicy::with_max_retries(max_retries)
    }
}

/// Answer `status` for the first `failures` requests, then 200
async fn flaky(server: &MockServer, status: ResponseTemplate, failures: u64) {
    Mock::given(path("/v1/thing"))
        .respond_with(status)
        .up_to_n_times(failures)
        .mount(server)
        .await;
    Mock::given(path("/v1/thing"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true})))
        .mount(server)
        .await;
}

async fn request_count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn sends_organization_project_and_custom_headers() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/thing"))
        .and(header("authorization", "Bearer test-key"))
        .and(header("openai-organization", "org_1"))
        .and(header("openai-project", "proj_1"))
        .and(header("x-extra", "yes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&server)
        .await;

    let http = builder(&server)
        .organization("org_1")
        .project("proj_1")
        .header("X-Extra", "yes")
        .build()
        .unwrap();
    http.get::<Value>("/v1/thing").await.unwrap();
}

#[tokio::test]
async fn does_not_retry_by_default() {
    let server = MockServer::start().await;
    flaky(&server, ResponseTemplate::new(500), 1).await;
    let http = builder(&server).build().unwrap();
    assert!(http.get::<Value>("/v1/thing").await.is_err());
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn retries_rate_limits_and_server_errors() {
    for status in [408, 409, 429, 500, 503] {
        let server = MockServer::start().await;
        flaky(&server, ResponseTemplate::new(status), 2).await;
        let http = builder(&server).retry(fast_retries(2)).build().unwrap();
        let reply: Value = http.post("/v1/thing", &json!({"a": 1})).await.unwrap();
        assert_eq!(reply["ok"], true);
        assert_eq!(request_count(&server).await, 3, "status {status}");
    }
}

#[tokio::test]
async fn returns_the_error_once_retries_run_out() {
    let server = MockServer::start().await;
    flaky(&server, ResponseTemplate::new(503), 5).await;
    let http = builder(&server).retry(fast_retries(1)).build().unwrap();
    let error = http.get::<Value>("/v1/thing").await.unwrap_err();
    assert!(matches!(error, OpenAIError::ApiError { status: 503, .. }));
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn does_not_retry_client_errors_or_when_told_not_to() {
    for template in [
        ResponseTemplate::new(400),
        ResponseTemplate::new(500).insert_header("x-should-retry", "false"),
        ResponseTemplate::new(429).insert_header("retry-after", "3600"),
    ] {
        let server = MockServer::start().await;
        flaky(&server, template, 1).await;
        let http = builder(&server).retry(fast_retries(3)).build().unwrap();
        assert!(http.get::<Value>("/v1/thing").await.is_err());
        assert_eq!(request_count(&server).await, 1);
    }
}

#[tokio::test]
async fn waits_as_long_as_the_server_asks() {
    let server = MockServer::start().await;
    let busy = ResponseTemplate::new(429).insert_header("retry-after-ms", "300");
    flaky(&server, busy, 1).await;
    let http = builder(&server).retry(fast_retries(1)).build().unwrap();
    let started = std::time::Instant::now();
    http.get::<Value>("/v1/thing").await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(300));
}

#[tokio::test]
async fn times_out_with_a_timeout_error() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/thing"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(5)))
        .mount(&server)
        .await;
    let http = builder(&server)
        .timeout(Duration::from_millis(50))
        .build()
        .unwrap();
    let error = http.get::<Value>("/v1/thing").await.unwrap_err();
    assert!(matches!(error, OpenAIError::Timeout(_)), "{error:?}");
    let error = http.post_stream("/v1/thing", &json!({})).await.unwrap_err();
    assert!(matches!(error, OpenAIError::Timeout(_)), "{error:?}");
}

#[tokio::test]
async fn asks_the_token_provider_again_before_a_retry() {
    let server = MockServer::start().await;
    flaky(&server, ResponseTemplate::new(500), 1).await;
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let http = builder(&server)
        .retry(fast_retries(1))
        .token_provider(move || Ok(format!("token-{}", counter.fetch_add(1, Ordering::SeqCst))))
        .build()
        .unwrap();
    http.get::<Value>("/v1/thing").await.unwrap();
    let sent: Vec<_> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| {
            request.headers["authorization"]
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(sent, ["Bearer token-0", "Bearer token-1"]);
}

#[tokio::test]
async fn exposes_status_headers_and_request_id() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/v1/thing"))
        .and(query_param("after", "a b"))
        .and(header("openai-beta", "agents=v1"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("x-request-id", "req_1")
                .insert_header("x-ratelimit-remaining-requests", "9")
                .set_body_json(json!({"ok": true})),
        )
        .mount(&server)
        .await;
    let http = builder(&server).build().unwrap();
    let reply = http
        .request(Method::PATCH, "/v1/thing")
        .query([("after".to_string(), "a b".to_string())])
        .beta("agents=v1")
        .json(&json!({"name": "x"}))
        .unwrap()
        .send::<Value>()
        .await
        .unwrap();
    assert_eq!(reply.request_id(), Some("req_1"));
    assert_eq!(reply.header("x-ratelimit-remaining-requests"), Some("9"));
    assert_eq!(reply.status.as_u16(), 200);
    assert_eq!(reply.data["ok"], true);
}

#[tokio::test]
async fn accepts_an_empty_reply() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let http = builder(&server).build().unwrap();
    http.delete::<()>("/v1/thing").await.unwrap();
}

#[test]
fn rejects_bad_settings_without_sending_anything() {
    assert!(HttpClient::builder(" ").build().is_err());
    assert!(
        HttpClient::builder("k")
            .header("bad name", "v")
            .build()
            .is_err()
    );
    assert!(
        HttpClient::builder("k")
            .organization("a\nb")
            .build()
            .is_err()
    );
}

#[test]
fn debug_output_never_shows_the_key() {
    let builder = HttpClient::builder("top-secret").header("x-token", "hidden-too");
    assert!(!format!("{builder:?}").contains("top-secret"));
    assert!(!format!("{builder:?}").contains("hidden-too"));
    let client = builder.build().unwrap();
    assert!(!format!("{client:?}").contains("top-secret"));
}

#[tokio::test]
async fn a_reply_that_stalls_runs_into_the_timeout() {
    for status in ["200 OK", "500 Internal Server Error"] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
                    let mut request = [0; 4096];
                    let _ = stream.read(&mut request).await.unwrap();
                    let head = format!("HTTP/1.1 {status}\r\nContent-Length: 100\r\n\r\n{{");
                    stream.write_all(head.as_bytes()).await.unwrap();
                    // The rest never comes.
                    let _ = stream.read(&mut request).await;
                });
            }
        });
        let http = HttpClient::builder("test-key")
            .base_url(url)
            .timeout(Duration::from_millis(200))
            .build()
            .unwrap();
        let limit = Duration::from_secs(5);
        let request = http.request(Method::GET, "/v1/thing").send::<Value>();
        let error = tokio::time::timeout(limit, request)
            .await
            .unwrap()
            .unwrap_err();
        if status == "200 OK" {
            assert!(matches!(error, OpenAIError::Timeout(_)), "{error}");
        } else {
            let status = matches!(error, OpenAIError::ApiError { status: 500, .. });
            assert!(status, "{error}");
            // The limit of a streamed request ends with the headers of its reply.
            let request = http.request(Method::GET, "/v1/thing").send_raw();
            let error = tokio::time::timeout(limit, request)
                .await
                .expect("reading the error hangs")
                .unwrap_err();
            let status = matches!(error, OpenAIError::ApiError { status: 500, .. });
            assert!(status, "{error}");
        }
    }
}

#[tokio::test]
async fn credentials_stay_out_of_errors_and_debug_output() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/thing"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"value": "ek_hidden"})))
        .mount(&server)
        .await;
    let http = builder(&server).build().unwrap();
    let error = http.get::<Vec<u8>>("/v1/thing").await.unwrap_err();
    assert!(error.to_string().contains(r#"{"value":"***"}"#), "{error}");

    let request = http
        .request(Method::POST, "/v1/thing")
        .header(
            reqwest::header::AUTHORIZATION,
            reqwest::header::HeaderValue::from_static("Bearer hidden"),
        )
        .json(&json!({"password": "hidden"}))
        .unwrap();
    let debug = format!("{request:?}");
    assert!(debug.contains("/v1/thing"), "{debug}");
    assert!(!debug.contains("hidden"), "{debug}");
}
