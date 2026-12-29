#![allow(clippy::pedantic, clippy::nursery)]
//! WebSocket transport against a local server

#[path = "support/ws.rs"]
mod ws;

use futures::{SinkExt, StreamExt};
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::base::{HttpClient, RetryPolicy};
use openai_rust_sdk::api::websocket::{WebSocketClose, WebSocketConnection};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(url: &str) -> HttpClient {
    HttpClient::builder("test-key")
        .base_url(url)
        .organization("org_1")
        .token_provider(|| Ok("fresh-token".to_string()))
        .build()
        .unwrap()
}

async fn connect(url: &str) -> WebSocketConnection {
    WebSocketConnection::connect(&client(url), "/v1/realtime", &[], HeaderMap::new())
        .await
        .unwrap()
}

#[tokio::test]
async fn the_handshake_uses_the_client_and_json_goes_both_ways() {
    let (url, server) = ws::serve(|mut peer| async move {
        let received = peer.receive().await;
        peer.send(json!({"echo": received})).await;
        peer.socket
            .send(Message::binary(br#"{"binary":true}"#.to_vec()))
            .await
            .unwrap();
        let closing = peer.socket.next().await.unwrap().unwrap();
        assert!(matches!(closing, Message::Close(_)));
        // Reading on sends the confirmation.
        assert!(peer.socket.next().await.is_none());
        (peer.uri, peer.headers)
    })
    .await;

    let mut headers = HeaderMap::new();
    headers.insert("x-extra", HeaderValue::from_static("1"));
    let query = [("model".to_string(), "a b&c".to_string())];
    let mut socket = WebSocketConnection::connect(&client(&url), "/v1/realtime", &query, headers)
        .await
        .unwrap();
    assert!(socket.headers().contains_key("sec-websocket-accept"));

    socket.send(&json!({"a": 1})).await.unwrap();
    assert_eq!(
        socket.next().await.unwrap().unwrap(),
        json!({"echo": {"a": 1}})
    );
    assert_eq!(
        socket.next().await.unwrap().unwrap(),
        json!({"binary": true})
    );
    assert!(socket.close().await.unwrap().is_some());

    let (uri, headers) = server.await.unwrap();
    assert_eq!(uri, "/v1/realtime?model=a+b%26c");
    assert_eq!(headers["authorization"], "Bearer fresh-token");
    assert_eq!(headers["openai-organization"], "org_1");
    assert_eq!(headers["x-extra"], "1");
    assert_eq!(headers["sec-websocket-version"], "13");
}

#[tokio::test]
async fn pings_are_answered_while_reading() {
    let (url, server) = ws::serve(|mut peer| async move {
        peer.socket
            .send(Message::Ping(vec![7].into()))
            .await
            .unwrap();
        // The client only reads until the pong is here.
        let pong = peer.socket.next().await.unwrap().unwrap();
        peer.send(json!({"after": "ping"})).await;
        pong
    })
    .await;
    let mut socket = connect(&url).await;
    assert_eq!(
        socket.next().await.unwrap().unwrap(),
        json!({"after": "ping"})
    );
    assert_eq!(server.await.unwrap(), Message::Pong(vec![7].into()));
}

#[tokio::test]
async fn the_servers_close_reason_is_reported() {
    let (url, _server) = ws::serve(|mut peer| async move {
        let frame = CloseFrame {
            code: 3000.into(),
            reason: "invalid session".into(),
        };
        peer.socket.close(Some(frame)).await.unwrap();
        while peer.socket.next().await.is_some() {}
    })
    .await;
    let mut socket = connect(&url).await;
    assert!(socket.next().await.is_none());
    assert_eq!(
        socket.close_reason(),
        Some(&WebSocketClose {
            code: 3000,
            reason: "invalid session".into()
        })
    );
    // It stays closed.
    assert!(socket.next().await.is_none());
    assert!(socket.send(&json!({})).await.is_err());
}

#[tokio::test]
async fn a_broken_connection_is_an_error_and_then_the_end() {
    let (url, _server) = ws::serve(|peer| async move { drop(peer) }).await;
    let mut socket = connect(&url).await;
    let error = socket.next().await.unwrap().unwrap_err();
    assert!(matches!(error, OpenAIError::Streaming(_)), "{error}");
    assert!(socket.next().await.is_none());
    assert_eq!(socket.close_reason(), None);
}

#[tokio::test]
async fn a_message_that_is_not_json_does_not_end_the_connection() {
    let (url, _server) = ws::serve(|mut peer| async move {
        peer.socket.send(Message::text("nope")).await.unwrap();
        peer.send(json!(1)).await;
        while peer.socket.next().await.is_some() {}
    })
    .await;
    let mut socket = connect(&url).await;
    assert!(matches!(
        socket.next().await,
        Some(Err(OpenAIError::Json(_)))
    ));
    assert_eq!(socket.next().await.unwrap().unwrap(), json!(1));
}

#[tokio::test]
async fn two_tasks_can_use_the_halves_at_the_same_time() {
    let (url, _server) = ws::serve(|mut peer| async move {
        for _ in 0..100 {
            let value = peer.receive().await;
            peer.send(value).await;
        }
        while peer.socket.next().await.is_some() {}
    })
    .await;
    let (mut sender, mut receiver) = connect(&url).await.split();
    let reader = tokio::spawn(async move {
        let mut values = Vec::new();
        while let Some(value) = receiver.next().await {
            values.push(value.unwrap());
        }
        values
    });
    // The reader is waiting by now, which must not block the sender.
    tokio::time::sleep(Duration::from_millis(50)).await;
    for value in 0..100 {
        sender.send(&value).await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    sender.close().await.unwrap();
    let values = reader.await.unwrap();
    assert_eq!(
        values,
        (0..100).map(|value| json!(value)).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn a_refused_handshake_returns_the_apis_message() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/realtime"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": {"message": "Incorrect API key provided", "type": "invalid_request_error"}
        })))
        .mount(&server)
        .await;
    let error = WebSocketConnection::connect(
        &client(&server.uri()),
        "/v1/realtime",
        &[],
        HeaderMap::new(),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(&error, OpenAIError::Api { status_code: 401, message }
            if message == "Incorrect API key provided"),
        "{error}"
    );
}

#[tokio::test]
async fn a_handshake_with_its_own_token_never_asks_the_provider() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after-ms", "1"))
        .mount(&server)
        .await;
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let http = HttpClient::builder("test-key")
        .base_url(server.uri())
        .token_provider(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            Err(OpenAIError::authentication("no token"))
        })
        .retry(RetryPolicy::with_max_retries(1))
        .build()
        .unwrap();
    let own = HeaderMap::from_iter([(AUTHORIZATION, HeaderValue::from_static("Bearer own"))]);
    let refused = WebSocketConnection::connect(&http, "/v1/realtime", &[], own).await;
    assert!(refused.is_err());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let requests = server.received_requests().await.unwrap();
    let sent: Vec<_> = requests
        .iter()
        .map(|request| request.headers["authorization"].to_str().unwrap())
        .collect();
    assert_eq!(sent, ["Bearer own"; 2]);

    // Without one the provider's error comes back, and nothing is sent.
    let refused = WebSocketConnection::connect(&http, "/v1/realtime", &[], HeaderMap::new()).await;
    assert!(refused.is_err());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn a_plain_http_reply_is_an_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let error = WebSocketConnection::connect(
        &client(&server.uri()),
        "/v1/realtime",
        &[],
        HeaderMap::new(),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("200 OK"), "{error}");
}

#[tokio::test]
async fn a_reply_to_another_handshake_is_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = [0; 4096];
        let _ = stream.read(&mut request).await.unwrap();
        stream
            .write_all(
                b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\n\
                  Upgrade: websocket\r\nSec-WebSocket-Accept: AAAAAAAAAAAAAAAAAAAAAAAAAAA=\r\n\r\n",
            )
            .await
            .unwrap();
        let _ = stream.read(&mut request).await;
    });
    let error = WebSocketConnection::connect(&client(&url), "/v1/realtime", &[], HeaderMap::new())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("handshake"), "{error}");
}

#[tokio::test]
async fn the_clients_timeout_covers_the_handshake() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let http = HttpClient::builder("test-key")
        .base_url(format!("http://{}", listener.local_addr().unwrap()))
        .timeout(Duration::from_millis(100))
        .build()
        .unwrap();
    let error = WebSocketConnection::connect(&http, "/v1/realtime", &[], HeaderMap::new())
        .await
        .unwrap_err();
    assert!(matches!(error, OpenAIError::Timeout(_)), "{error}");
}

#[tokio::test]
async fn a_client_of_your_own_carries_the_connection() {
    let (url, server) = ws::serve(|peer| async move { peer.headers }).await;
    let transport = reqwest::Client::builder()
        .http1_only()
        .user_agent("my-transport")
        .build()
        .unwrap();
    let http = HttpClient::builder("test-key")
        .base_url(url)
        .http_client(transport)
        .build()
        .unwrap();
    WebSocketConnection::connect(&http, "/v1/realtime", &[], HeaderMap::new())
        .await
        .unwrap();
    assert_eq!(server.await.unwrap()["user-agent"], "my-transport");
}

#[tokio::test]
async fn a_client_that_speaks_http2_gets_a_helpful_error() {
    let server = MockServer::start().await;
    let transport = reqwest::Client::builder()
        .http2_prior_knowledge()
        .build()
        .unwrap();
    let http = HttpClient::builder("test-key")
        .base_url(server.uri())
        .http_client(transport)
        .build()
        .unwrap();
    let error = WebSocketConnection::connect(&http, "/v1/realtime", &[], HeaderMap::new())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("http1_only()"), "{error}");
}

#[tokio::test]
async fn a_server_that_keeps_the_closed_connection_open_does_not_block_the_reader() {
    let (url, _server) = ws::serve(|mut peer| async move {
        peer.socket.send(Message::Close(None)).await.unwrap();
        // Neither reads the confirmation nor ends the TCP connection.
        std::future::pending::<()>().await;
        drop(peer);
    })
    .await;
    let mut socket = connect(&url).await;
    let end = tokio::time::timeout(Duration::from_secs(10), socket.next());
    assert!(end.await.expect("next() hangs").is_none());
    assert_eq!(socket.close_reason().unwrap().code, 1005);
    // Closing a closed connection is not an error.
    assert_eq!(socket.close().await.unwrap().unwrap().code, 1005);
}

#[tokio::test]
async fn closing_twice_is_not_an_error() {
    let (url, _server) = ws::serve(|peer| async move {
        std::future::pending::<()>().await;
        drop(peer);
    })
    .await;
    let (mut sender, _receiver) = connect(&url).await.split();
    sender.close().await.unwrap();
    sender.close().await.unwrap();
}

#[tokio::test]
async fn closing_does_not_wait_for_a_server_that_stopped_reading() {
    let (url, _server) = ws::serve(|peer| async move {
        std::future::pending::<()>().await;
        drop(peer);
    })
    .await;
    let mut socket = connect(&url).await;
    // Fill the buffers of the connection until a message gets stuck.
    let message = json!("x".repeat(1024 * 1024));
    while let Ok(sent) =
        tokio::time::timeout(Duration::from_millis(200), socket.send(&message)).await
    {
        sent.unwrap();
    }
    let closed = tokio::time::timeout(Duration::from_secs(15), socket.close());
    // The system may still make room for the close message, which the server never confirms.
    match closed.await.expect("close() hangs") {
        Ok(reason) => assert!(reason.is_none()),
        Err(error) => assert!(matches!(error, OpenAIError::Timeout(_)), "{error}"),
    }
}
