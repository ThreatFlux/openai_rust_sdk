//! # WebSocket Transport
//!
//! JSON messages over a WebSocket, for the APIs that hold a connection open:
//! Realtime, Realtime translation and the WebSocket mode of Responses.
//!
//! [`WebSocketConnection`] carries plain JSON. [`EventConnection`] adds the event
//! types of one API. Both split into a sender and a receiver, so one task can send
//! while another reads.
//!
//! The handshake is an ordinary request of [`HttpClient`], so its proxy, TLS
//! settings, headers and token provider apply. WebSockets need HTTP/1.1. Build a
//! `reqwest::Client` of your own with `http1_only()` if you want to use it here;
//! without that it may agree on HTTP/2 with the server, which is an error.
//!
//! Keep reading from the receiver: that is also what answers the server's pings.

use crate::api::base::{Delivery, HttpClient};
use crate::error::{OpenAIError, Result};
use base64::Engine as _;
use futures::stream::{SplitSink, SplitStream};
use futures::{SinkExt, StreamExt};
use reqwest::header::{
    CONNECTION, HeaderMap, HeaderValue, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY,
    SEC_WEBSOCKET_VERSION, UPGRADE,
};
use reqwest::{StatusCode, Upgraded, Version};
use serde::Serialize;
use serde_json::Value;
use std::fmt;
use std::marker::PhantomData;
use std::time::Duration;
use tokio::time::Instant;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::error::ProtocolError;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

/// Largest message that is accepted from the server
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// How long a peer that stopped answering can delay the end of a connection
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

/// Why the server closed a connection
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSocketClose {
    /// Close code. `1000` is a normal closure, `1005` means that no code was sent.
    pub code: u16,
    /// Reason given by the server, often empty
    pub reason: String,
}

impl fmt::Display for WebSocketClose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "code {}", self.code)?;
        if !self.reason.is_empty() {
            write!(f, ": {}", self.reason)?;
        }
        Ok(())
    }
}

impl From<Option<CloseFrame>> for WebSocketClose {
    fn from(frame: Option<CloseFrame>) -> Self {
        frame.map_or_else(
            || Self {
                code: 1005,
                reason: String::new(),
            },
            |frame| Self {
                code: frame.code.into(),
                reason: frame.reason.to_string(),
            },
        )
    }
}

/// Sending half of a [`WebSocketConnection`]
#[derive(Debug)]
pub struct WebSocketSender {
    /// Write side of the socket
    sink: SplitSink<WebSocketStream<Upgraded>, Message>,
}

impl WebSocketSender {
    /// Send one value as a JSON text message
    ///
    /// # Errors
    ///
    /// Returns an error if the value can't be serialized or the connection is closed.
    pub async fn send<T: Serialize + Sync + ?Sized>(&mut self, value: &T) -> Result<()> {
        let text = serde_json::to_string(value)?;
        self.sink
            .send(Message::text(text))
            .await
            .map_err(|error| failure("Failed to send a WebSocket message", &error))
    }

    /// Start the closing handshake. The receiver ends once the server confirms it.
    ///
    /// # Errors
    ///
    /// Returns an error if the close message can't be written. Closing a closed
    /// connection is not an error.
    pub async fn close(&mut self) -> Result<()> {
        let close = self.sink.send(Message::Close(None));
        match tokio::time::timeout(CLOSE_TIMEOUT, close).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(WsError::Protocol(ProtocolError::SendAfterClosing))) => Ok(()),
            Ok(Err(error)) if is_closed(&error) => Ok(()),
            Ok(Err(error)) => Err(failure("Failed to close the WebSocket", &error)),
            Err(_) => Err(OpenAIError::Timeout(format!(
                "the server took no WebSocket close message within {CLOSE_TIMEOUT:?}"
            ))),
        }
    }
}

/// Receiving half of a [`WebSocketConnection`]
#[derive(Debug)]
pub struct WebSocketReceiver {
    /// Read side of the socket
    stream: SplitStream<WebSocketStream<Upgraded>>,
    /// Reason for the closure, once known
    closed: Option<WebSocketClose>,
    /// When to stop waiting for the server to end the TCP connection it has closed
    deadline: Option<Instant>,
    /// Whether nothing more can arrive
    ended: bool,
}

impl WebSocketReceiver {
    /// Wait for the next JSON message.
    ///
    /// Returns `None` once the server has closed the connection, and
    /// [`close_reason`](Self::close_reason) then tells why. A connection that breaks
    /// without a closing handshake yields an error first. A message that isn't JSON is
    /// an error, after which reading can go on.
    pub async fn next(&mut self) -> Option<Result<Value>> {
        while !self.ended {
            // Reading on after the close message confirms it. The server ends the TCP
            // connection then, but one that doesn't must not keep the caller waiting.
            let message = match self.deadline {
                Some(deadline) => tokio::time::timeout_at(deadline, self.stream.next())
                    .await
                    .unwrap_or(None),
                None => self.stream.next().await,
            };
            match message {
                Some(Ok(Message::Text(text))) => {
                    return Some(serde_json::from_str(&text).map_err(Into::into));
                }
                Some(Ok(Message::Binary(data))) => {
                    return Some(serde_json::from_slice(&data).map_err(Into::into));
                }
                Some(Ok(Message::Close(frame))) => {
                    self.closed = Some(frame.into());
                    self.deadline = Some(Instant::now() + CLOSE_TIMEOUT);
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Err(error)) if is_closed(&error) => self.ended = true,
                Some(Err(error)) => {
                    self.ended = true;
                    // After the server's close message, a rough end of the TCP
                    // connection carries no information.
                    if self.closed.is_none() {
                        return Some(Err(failure("WebSocket connection lost", &error)));
                    }
                }
                None => self.ended = true,
            }
        }
        None
    }

    /// Why the server closed the connection, once [`next`](Self::next) has returned `None`
    #[must_use]
    pub const fn close_reason(&self) -> Option<&WebSocketClose> {
        self.closed.as_ref()
    }
}

/// A WebSocket that carries JSON messages
///
/// ```rust,no_run
/// use openai_rust_sdk::api::base::HttpClient;
/// use openai_rust_sdk::api::websocket::WebSocketConnection;
/// use reqwest::header::HeaderMap;
/// use serde_json::json;
///
/// # async fn run() -> openai_rust_sdk::Result<()> {
/// let http = HttpClient::new("your-api-key")?;
/// let query = [("model".to_string(), "gpt-realtime-2.1".to_string())];
/// let mut socket =
///     WebSocketConnection::connect(&http, "/v1/realtime", &query, HeaderMap::new()).await?;
/// socket.send(&json!({"type": "response.create"})).await?;
/// while let Some(event) = socket.next().await {
///     println!("{}", event?);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct WebSocketConnection {
    /// Sending half
    sender: WebSocketSender,
    /// Receiving half
    receiver: WebSocketReceiver,
    /// Headers of the server's handshake reply
    headers: HeaderMap,
}

impl WebSocketConnection {
    /// Open a connection to a path below the client's base URL.
    ///
    /// `headers` are added to the client's own and win over them. The client's timeout
    /// and retry policy cover the handshake, not the connection.
    ///
    /// # Errors
    ///
    /// Returns the API's error when it refuses the connection, and an error when the
    /// server doesn't switch to the WebSocket protocol.
    pub async fn connect(
        http: &HttpClient,
        path: &str,
        query: &[(String, String)],
        headers: HeaderMap,
    ) -> Result<Self> {
        let key = base64::engine::general_purpose::STANDARD.encode(rand::random::<[u8; 16]>());
        let request = upgrade_client(http)?
            .get(http.build_url(path, query))
            .version(Version::HTTP_11)
            .headers(handshake_headers(http, &headers, &key)?);
        let delivery = Delivery {
            streaming: true,
            ..Delivery::with_headers(&headers)
        };
        let response = http.send_with(request, delivery).await?;
        let status = response.status();
        if response.version() == Version::HTTP_2 {
            return Err(OpenAIError::invalid_request(
                "WebSockets need HTTP/1.1, but this reqwest::Client agreed on HTTP/2; \
                 build it with http1_only()",
            ));
        }
        if status != StatusCode::SWITCHING_PROTOCOLS {
            if status.is_success() {
                return Err(OpenAIError::streaming(format!(
                    "The server answered {status} instead of opening a WebSocket"
                )));
            }
            return http.handle_error_response(response, status).await;
        }
        check_handshake(response.headers(), &key)?;

        let headers = response.headers().clone();
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE_BYTES))
            .max_frame_size(Some(MAX_MESSAGE_BYTES));
        let socket =
            WebSocketStream::from_raw_socket(response.upgrade().await?, Role::Client, Some(config))
                .await;
        let (sink, stream) = socket.split();
        Ok(Self {
            sender: WebSocketSender { sink },
            receiver: WebSocketReceiver {
                stream,
                closed: None,
                deadline: None,
                ended: false,
            },
            headers,
        })
    }

    /// Headers of the server's handshake reply, such as `x-request-id`
    #[must_use]
    pub const fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Send one value as a JSON text message
    ///
    /// # Errors
    ///
    /// Returns an error if the value can't be serialized or the connection is closed.
    pub async fn send<T: Serialize + Sync + ?Sized>(&mut self, value: &T) -> Result<()> {
        self.sender.send(value).await
    }

    /// Wait for the next JSON message. See [`WebSocketReceiver::next`].
    pub async fn next(&mut self) -> Option<Result<Value>> {
        self.receiver.next().await
    }

    /// Why the server closed the connection, once [`next`](Self::next) has returned `None`
    #[must_use]
    pub const fn close_reason(&self) -> Option<&WebSocketClose> {
        self.receiver.close_reason()
    }

    /// Split into halves that two tasks can use at the same time
    #[must_use]
    pub fn split(self) -> (WebSocketSender, WebSocketReceiver) {
        (self.sender, self.receiver)
    }

    /// Close the connection, discarding messages that are still on their way.
    ///
    /// Waits up to five seconds for the server to confirm and returns its close reason
    /// if there is one.
    ///
    /// # Errors
    ///
    /// Returns an error if the close message can't be written.
    pub async fn close(mut self) -> Result<Option<WebSocketClose>> {
        self.sender.close().await?;
        let drain = async { while self.receiver.next().await.is_some() {} };
        // A server that never confirms is no problem for the caller.
        let _ = tokio::time::timeout(CLOSE_TIMEOUT, drain).await;
        Ok(self.receiver.closed)
    }
}

/// Sending half of an [`EventConnection`]
#[derive(Debug)]
pub struct EventSender<C> {
    /// Untyped half
    inner: WebSocketSender,
    /// Type of the events sent
    events: PhantomData<fn(C)>,
}

impl<C: Serialize + Sync> EventSender<C> {
    /// Send an event
    ///
    /// # Errors
    ///
    /// Returns an error if the event can't be serialized or the connection is closed.
    pub async fn send(&mut self, event: &C) -> Result<()> {
        self.inner.send(event).await
    }

    /// Send an event with an `event_id`, which the server repeats in an error about it
    ///
    /// # Errors
    ///
    /// Returns an error if the event can't be serialized or the connection is closed.
    pub async fn send_with_id(&mut self, event_id: &str, event: &C) -> Result<()> {
        let mut event = serde_json::to_value(event)?;
        if let Some(fields) = event.as_object_mut() {
            fields.insert("event_id".to_string(), event_id.into());
        }
        self.inner.send(&event).await
    }

    /// Start the closing handshake. The receiver ends once the server confirms it.
    ///
    /// # Errors
    ///
    /// Returns an error if the close message can't be written.
    pub async fn close(&mut self) -> Result<()> {
        self.inner.close().await
    }
}

/// Receiving half of an [`EventConnection`]
#[derive(Debug)]
pub struct EventReceiver<S> {
    /// Untyped half
    inner: WebSocketReceiver,
    /// Type of the events received
    events: PhantomData<fn() -> S>,
}

impl<S: TryFrom<Value, Error = OpenAIError>> EventReceiver<S> {
    /// Wait for the next event.
    ///
    /// Returns `None` once the server has closed the connection. An event that can't be
    /// decoded is an error, after which reading can go on.
    pub async fn next(&mut self) -> Option<Result<S>> {
        Some(self.inner.next().await?.and_then(S::try_from))
    }

    /// Why the server closed the connection, once [`next`](Self::next) has returned `None`
    #[must_use]
    pub const fn close_reason(&self) -> Option<&WebSocketClose> {
        self.inner.close_reason()
    }
}

/// A WebSocket that sends events of type `C` and receives events of type `S`
#[derive(Debug)]
pub struct EventConnection<C, S> {
    /// Sending half
    sender: EventSender<C>,
    /// Receiving half
    receiver: EventReceiver<S>,
    /// Headers of the server's handshake reply
    headers: HeaderMap,
}

impl<C, S> From<WebSocketConnection> for EventConnection<C, S> {
    fn from(connection: WebSocketConnection) -> Self {
        Self {
            sender: EventSender {
                inner: connection.sender,
                events: PhantomData,
            },
            receiver: EventReceiver {
                inner: connection.receiver,
                events: PhantomData,
            },
            headers: connection.headers,
        }
    }
}

impl<C, S> EventConnection<C, S>
where
    C: Serialize + Sync,
    S: TryFrom<Value, Error = OpenAIError>,
{
    /// Headers of the server's handshake reply, such as `x-request-id`
    #[must_use]
    pub const fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Send an event
    ///
    /// # Errors
    ///
    /// Returns an error if the event can't be serialized or the connection is closed.
    pub async fn send(&mut self, event: &C) -> Result<()> {
        self.sender.send(event).await
    }

    /// Send an event with an `event_id`, which the server repeats in an error about it
    ///
    /// # Errors
    ///
    /// Returns an error if the event can't be serialized or the connection is closed.
    pub async fn send_with_id(&mut self, event_id: &str, event: &C) -> Result<()> {
        self.sender.send_with_id(event_id, event).await
    }

    /// Wait for the next event. See [`EventReceiver::next`].
    pub async fn next(&mut self) -> Option<Result<S>> {
        self.receiver.next().await
    }

    /// Why the server closed the connection, once [`next`](Self::next) has returned `None`
    #[must_use]
    pub const fn close_reason(&self) -> Option<&WebSocketClose> {
        self.receiver.close_reason()
    }

    /// Split into halves that two tasks can use at the same time
    #[must_use]
    pub fn split(self) -> (EventSender<C>, EventReceiver<S>) {
        (self.sender, self.receiver)
    }

    /// Close the connection. See [`WebSocketConnection::close`].
    ///
    /// # Errors
    ///
    /// Returns an error if the close message can't be written.
    pub async fn close(self) -> Result<Option<WebSocketClose>> {
        let connection = WebSocketConnection {
            sender: self.sender.inner,
            receiver: self.receiver.inner,
            headers: self.headers,
        };
        connection.close().await
    }
}

/// The transport for the handshake: the caller's own, or else one that never offers HTTP/2
fn upgrade_client(http: &HttpClient) -> Result<reqwest::Client> {
    if http.has_custom_transport() {
        return Ok(http.client().clone());
    }
    Ok(reqwest::Client::builder().http1_only().build()?)
}

/// Headers that ask for an upgrade to the WebSocket protocol
fn handshake_headers(http: &HttpClient, extra: &HeaderMap, key: &str) -> Result<HeaderMap> {
    let mut headers = http.build_auth_headers()?;
    for (name, value) in extra {
        headers.insert(name, value.clone());
    }
    headers.insert(CONNECTION, HeaderValue::from_static("Upgrade"));
    headers.insert(UPGRADE, HeaderValue::from_static("websocket"));
    headers.insert(SEC_WEBSOCKET_VERSION, HeaderValue::from_static("13"));
    let key = HeaderValue::from_str(key)
        .map_err(crate::invalid_request_err!("Invalid WebSocket key: {}"))?;
    headers.insert(SEC_WEBSOCKET_KEY, key);
    Ok(headers)
}

/// Check that the reply completes this handshake and not another one
fn check_handshake(headers: &HeaderMap, key: &str) -> Result<()> {
    let upgraded = headers
        .get(UPGRADE)
        .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"websocket"));
    let accepted = headers
        .get(SEC_WEBSOCKET_ACCEPT)
        .is_some_and(|value| value.as_bytes() == derive_accept_key(key.as_bytes()).as_bytes());
    if upgraded && accepted {
        Ok(())
    } else {
        Err(OpenAIError::streaming(
            "The server's reply doesn't complete the WebSocket handshake",
        ))
    }
}

/// Whether an error only says that the connection is already closed
const fn is_closed(error: &WsError) -> bool {
    matches!(error, WsError::ConnectionClosed | WsError::AlreadyClosed)
}

/// Turn a WebSocket error into this crate's error
fn failure(context: &str, error: &WsError) -> OpenAIError {
    OpenAIError::streaming(format!("{context}: {error}"))
}
