//! # Responses over a WebSocket
//!
//! One connection to `/v1/responses` can create many responses, one after another or in up
//! to 32 named lanes at once, and steer a response while it is running. The next turn only
//! sends new input, with `previous_response_id` naming the last response.
//!
//! ```rust,no_run
//! use openai_rust_sdk::CreateResponseRequest;
//! use openai_rust_sdk::api::common::ApiClientConstructors;
//! use openai_rust_sdk::api::responses_websocket::{
//!     ResponsesClientEvent, ResponsesCreate, ResponsesServerEvent, ResponsesWebSocketApi,
//! };
//!
//! # async fn run() -> openai_rust_sdk::Result<()> {
//! let mut connection = ResponsesWebSocketApi::new("your-api-key")?.connect().await?;
//! let request = CreateResponseRequest::new_text("gpt-6.3-astra", "Say hello.");
//! connection.send(&ResponsesCreate::new(&request)?.into()).await?;
//! while let Some(event) = connection.next().await {
//!     match event? {
//!         ResponsesServerEvent::Response(event) => {
//!             println!("{}", *event.envelope.payload);
//!             if event.is_final() {
//!                 break;
//!             }
//!         }
//!         ResponsesServerEvent::Error(event) => return Err(event.into()),
//!         _ => {}
//!     }
//! }
//! connection.close().await?;
//! # Ok(())
//! # }
//! ```

use crate::Ser;
use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::websocket::{EventConnection, WebSocketConnection};
use crate::error::{OpenAIError, Result};
use crate::models::responses_v2::{
    CreateResponseRequest, ResponseCreateOptions, ResponseStreamEnvelope, nest_error,
};
use crate::models::shapes::Unmodeled;
use crate::models::typed_events::decode_payload;
use crate::models::wire::{open_enum, reply};
use base64::Engine as _;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Map, Value};

/// WebSocket of the Responses API
pub type ResponsesConnection = EventConnection<ResponsesClientEvent, ResponsesServerEvent>;

/// Client for the WebSocket mode of the Responses API
#[derive(Debug, Clone)]
pub struct ResponsesWebSocketApi {
    /// Client that opens the connection
    http_client: HttpClient,
    /// Headers for the connection
    headers: HeaderMap,
}

impl ApiClientConstructors for ResponsesWebSocketApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            http_client,
            headers: HeaderMap::new(),
        }
    }
}

impl ResponsesWebSocketApi {
    /// Turn beta features on, such as `responses_multi_agent=v1`, which
    /// [`ResponsesClientEvent::Inject`] needs
    ///
    /// # Errors
    ///
    /// Returns an error if the value can't be sent as a header.
    pub fn with_beta(mut self, features: &str) -> Result<Self> {
        let value = HeaderValue::from_str(features)
            .map_err(crate::invalid_request_err!("Invalid beta header: {}"))?;
        self.headers
            .insert(HeaderName::from_static("openai-beta"), value);
        Ok(self)
    }

    /// Open a connection
    pub async fn connect(&self) -> Result<ResponsesConnection> {
        let headers = self.headers.clone();
        WebSocketConnection::connect(&self.http_client, "/v1/responses", &[], headers)
            .await
            .map(Into::into)
    }
}

/// A response to create over a WebSocket
#[derive(Debug, Clone, PartialEq, Ser)]
#[non_exhaustive]
pub struct ResponsesCreate {
    /// Lane to run in. Requests of one lane run one after another, and lanes run side by
    /// side. The server repeats the lane in every event of the response.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_id: Option<String>,
    /// `false` prepares the request without generating output. Its response ID then serves
    /// as `previous_response_id`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generate: Option<bool>,
    /// Fields of the request, as for `POST /v1/responses`
    #[serde(flatten)]
    pub request: Unmodeled<Map<String, Value>>,
}

impl ResponsesCreate {
    /// Create a response from a request.
    ///
    /// `stream` is left out, because a WebSocket always streams.
    ///
    /// # Errors
    ///
    /// Returns an error if the request asks for background mode, which the API doesn't
    /// support over a WebSocket.
    pub fn new(request: &CreateResponseRequest) -> Result<Self> {
        Self::from_json(request.to_payload().map_err(OpenAIError::Json)?)
    }

    /// Create a response from a request with further options
    ///
    /// # Errors
    ///
    /// Like [`new`](Self::new)
    pub fn with_options(
        request: &CreateResponseRequest,
        options: &ResponseCreateOptions,
    ) -> Result<Self> {
        Self::from_json(options.to_payload(request).map_err(OpenAIError::Json)?)
    }

    /// Create a response from the JSON body of a request, for input that the typed request
    /// doesn't cover, such as `content_part_buffer_reference` parts
    ///
    /// # Errors
    ///
    /// Like [`new`](Self::new), and if the body isn't an object, or its `stream_id` or
    /// `generate` has the wrong type
    pub fn from_json(body: Value) -> Result<Self> {
        let Value::Object(mut request) = body else {
            return Err(OpenAIError::invalid_request(
                "A Responses request must be a JSON object",
            ));
        };
        request.remove("stream");
        if request.remove("background") == Some(Value::Bool(true)) {
            return Err(OpenAIError::invalid_request(
                "Background mode isn't supported over a WebSocket",
            ));
        }
        // These have fields of their own, and each key may be sent only once.
        request.remove("type");
        let mut take = |name| request.remove(name).unwrap_or_default();
        let (stream_id, generate) = (take("stream_id"), take("generate"));
        Ok(Self {
            stream_id: serde_json::from_value(stream_id)?,
            generate: serde_json::from_value(generate)?,
            request: request.into(),
        })
    }

    /// Choose the lane
    #[must_use]
    pub fn with_stream_id(mut self, stream_id: impl Into<String>) -> Self {
        self.stream_id = Some(stream_id.into());
        self
    }

    /// Say whether to generate output
    #[must_use]
    pub const fn with_generate(mut self, generate: bool) -> Self {
        self.generate = Some(generate);
        self
    }
}

/// A temporary buffer that collects the audio of one recording
#[derive(Debug, Clone, PartialEq, Eq, Ser)]
#[non_exhaustive]
pub struct ContentBuffer {
    /// Your ID for the buffer, up to 32 characters
    pub buffer_id: String,
    /// Lane of the buffer, which has to be the one of the response that uses it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_id: Option<String>,
}

impl ContentBuffer {
    /// Name a buffer in the default lane
    pub fn new(buffer_id: impl Into<String>) -> Self {
        Self {
            buffer_id: buffer_id.into(),
            stream_id: None,
        }
    }

    /// Put the buffer in a named lane
    #[must_use]
    pub fn in_stream(mut self, stream_id: impl Into<String>) -> Self {
        self.stream_id = Some(stream_id.into());
        self
    }

    /// The content part of a user message that stands for the buffer's audio
    #[must_use]
    pub fn reference(&self) -> Value {
        serde_json::json!({
            "type": "content_part_buffer_reference",
            "buffer_id": self.buffer_id,
        })
    }
}

/// Content that a buffer will hold
#[derive(Debug, Clone, PartialEq, Eq, Ser)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum BufferContent {
    /// Audio
    InputAudio {
        /// Encoding of the audio
        format: BufferAudioFormat,
    },
}

/// Encoding of buffered audio
#[derive(Debug, Clone, PartialEq, Eq, Ser)]
#[non_exhaustive]
pub struct BufferAudioFormat {
    /// `audio/wav`, `audio/mpeg`, `audio/mp4`, `audio/webm`, `audio/ogg` or `audio/pcm`
    #[serde(rename = "type")]
    pub mime_type: String,
    /// Sample rate of raw PCM, from 8000 to 48000 hertz
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
}

impl BufferAudioFormat {
    /// An audio file of this type, such as `audio/wav`
    pub fn encoded(mime_type: impl Into<String>) -> Self {
        Self {
            mime_type: mime_type.into(),
            sample_rate: None,
        }
    }

    /// Raw mono PCM16, little-endian
    #[must_use]
    pub fn pcm(sample_rate: u32) -> Self {
        Self {
            mime_type: "audio/pcm".to_string(),
            sample_rate: Some(sample_rate),
        }
    }
}

/// An event for the server
#[derive(Debug, Clone, PartialEq, Ser)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum ResponsesClientEvent {
    /// Create a response
    #[serde(rename = "response.create")]
    Create(Box<ResponsesCreate>),
    /// Give a running response more input from the user, without stopping it
    #[serde(rename = "response.steer")]
    Steer {
        /// The response to steer
        previous_response_id: String,
        /// Text, or a list of user messages
        input: Value,
    },
    /// Give a waiting agent the results of its tools. Needs the beta feature
    /// `responses_multi_agent=v1`.
    #[serde(rename = "response.inject")]
    Inject {
        /// The response that waits
        response_id: String,
        /// Tool outputs
        input: Vec<Value>,
    },
    /// Create an audio buffer. Wait for its confirmation before appending.
    #[serde(rename = "content_part_buffer.create")]
    BufferCreate {
        /// The buffer
        #[serde(flatten)]
        buffer: ContentBuffer,
        /// What it will hold
        content: BufferContent,
    },
    /// Append audio to a buffer. Wait for the confirmation before going on.
    #[serde(rename = "content_part_buffer.append")]
    BufferAppend {
        /// The buffer
        #[serde(flatten)]
        buffer: ContentBuffer,
        /// Base64 audio, at most 256 KiB before encoding
        data: String,
    },
    /// Discard an unused buffer
    #[serde(rename = "content_part_buffer.delete")]
    BufferDelete {
        /// The buffer
        #[serde(flatten)]
        buffer: ContentBuffer,
    },
    /// An event this SDK doesn't model, as JSON with its `type`
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

impl From<ResponsesCreate> for ResponsesClientEvent {
    fn from(create: ResponsesCreate) -> Self {
        Self::Create(Box::new(create))
    }
}

impl ResponsesClientEvent {
    /// Give a running response more input: text, or a JSON list of user messages
    pub fn steer(response_id: impl Into<String>, input: impl Into<Value>) -> Self {
        Self::Steer {
            previous_response_id: response_id.into(),
            input: input.into(),
        }
    }

    /// Create an audio buffer
    #[must_use]
    pub const fn create_buffer(buffer: ContentBuffer, format: BufferAudioFormat) -> Self {
        Self::BufferCreate {
            buffer,
            content: BufferContent::InputAudio { format },
        }
    }

    /// Append raw bytes to an audio buffer, at most 256 KiB at a time
    pub fn append_buffer(buffer: ContentBuffer, audio: impl AsRef<[u8]>) -> Self {
        Self::BufferAppend {
            buffer,
            data: base64::engine::general_purpose::STANDARD.encode(audio),
        }
    }
}

/// An event of a response, the same as over HTTP
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ResponsesLaneEvent {
    /// Lane of the response, if its request named one
    pub stream_id: Option<String>,
    /// The typed event with its complete JSON
    pub envelope: ResponseStreamEnvelope,
}

impl ResponsesLaneEvent {
    /// Whether this is the last event of its response
    #[must_use]
    pub fn is_final(&self) -> bool {
        matches!(
            self.envelope.event_type.as_str(),
            "response.completed" | "response.failed" | "response.incomplete"
        )
    }
}

reply! {
    /// A steering input that the server has taken
    ResponsesSteer {
        /// ID of the steering input
        id: Option<String>,
        /// The response that is steered
        previous_response_id: String,
        /// The input, returned when it was not used
        input: Option<Value>,
    }
}

reply! {
    /// The server owns the steering input. A new `response.created` shows that it was used.
    ResponsesSteerAccepted {
        /// The steering input
        steer: ResponsesSteer,
        /// Lane of the response
        stream_id: Option<String>,
        /// Position in the event sequence
        sequence_number: Option<u64>,
    }
}

open_enum! {
    /// Why a steering input is still waiting
    ResponsesSteerPendingReason {
        /// The response needs tool results or approvals first
        WaitingForRequiredInput => "waiting_for_required_input",
    }
}

reply! {
    /// The response is complete, but the steering input is still waiting. Don't send it again.
    ResponsesSteerPending {
        /// The steering input
        steer: ResponsesSteer,
        /// What it is waiting for
        reason: ResponsesSteerPendingReason,
        /// Stubs of the missing input items. Fill in the results and send them with the next
        /// `response.create`.
        required_input: Vec<Value>,
        /// Lane of the response
        stream_id: Option<String>,
        /// Position in the event sequence
        sequence_number: Option<u64>,
    }
}

open_enum! {
    /// Why a steering input was not used
    ResponsesSteerErrorCode {
        /// The response isn't available on this connection
        ResponseNotFound => "response_not_found",
        /// The input is invalid
        InvalidInput => "invalid_input",
        /// The model or mode can't be steered
        SteeringNotSupported => "steering_not_supported",
        /// Too many inputs are waiting
        TooManyPendingSteers => "too_many_pending_steers",
        /// The response is already complete
        ResponseAlreadyCompleted => "response_already_completed",
        /// The response isn't running
        ResponseNotActive => "response_not_active",
        /// The response that would use the input could not be created
        SuccessorCreationFailed => "successor_creation_failed",
    }
}

reply! {
    /// Description of a steering error
    ResponsesSteerError {
        /// Error code
        code: ResponsesSteerErrorCode,
        /// Description
        message: String,
    }
}

reply! {
    /// The steering input was not used and is returned
    ResponsesSteerFailed {
        /// The steering input
        steer: ResponsesSteer,
        /// Why
        error: ResponsesSteerError,
        /// Lane of the response
        stream_id: Option<String>,
        /// Position in the event sequence
        sequence_number: Option<u64>,
    }
}

reply! {
    /// The outcome of [`ResponsesClientEvent::Inject`]
    ResponsesInjectResult {
        /// The response
        response_id: String,
        /// Input that was not used
        input: Option<Vec<Value>>,
        /// Why it was not used
        error: Option<ResponsesErrorDetails>,
        /// Lane of the response
        stream_id: Option<String>,
        /// Position in the event sequence
        sequence_number: Option<u64>,
    }
}

reply! {
    /// Confirms a change to an audio buffer
    ResponsesBufferEvent {
        /// ID of the buffer
        buffer_id: String,
        /// Lane of the buffer
        stream_id: Option<String>,
        /// Unix time at which the buffer expires if it isn't used
        expires_at: Option<i64>,
    }
}

reply! {
    /// Description of an error
    ResponsesErrorDetails {
        /// Description
        message: String,
        /// Error code, such as `previous_response_not_found`
        code: Option<String>,
        /// Parameter the error is about
        param: Option<String>,
    }
}

reply! {
    /// An error. The connection may stay open.
    ///
    /// If it isn't clear whether the server accepted a request, don't send it again blindly.
    ResponsesErrorEvent {
        /// The error
        error: ResponsesErrorDetails,
        /// HTTP status of the error
        status: Option<u16>,
        /// Lane of the request
        stream_id: Option<String>,
        /// Position in the event sequence
        sequence_number: Option<u64>,
    }
}

impl From<ResponsesErrorEvent> for OpenAIError {
    fn from(event: ResponsesErrorEvent) -> Self {
        match event.status {
            Some(status) => Self::api_error(status, event.error.message),
            None => Self::streaming(event.error.message),
        }
    }
}

/// An event of the server
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ResponsesServerEvent {
    /// An event of a response, the same as over HTTP. Types this SDK doesn't know arrive
    /// here too, with their complete JSON.
    Response(Box<ResponsesLaneEvent>),
    /// A steering input was accepted
    SteerAccepted(ResponsesSteerAccepted),
    /// A steering input is waiting for tool results or approvals
    SteerPending(ResponsesSteerPending),
    /// A steering input was not used
    SteerFailed(ResponsesSteerFailed),
    /// Tool results reached the waiting agent
    InjectCreated(ResponsesInjectResult),
    /// Tool results didn't reach the waiting agent
    InjectFailed(ResponsesInjectResult),
    /// An audio buffer was created
    BufferCreated(ResponsesBufferEvent),
    /// Audio was appended to a buffer
    BufferAppended(ResponsesBufferEvent),
    /// An audio buffer was deleted
    BufferDeleted(ResponsesBufferEvent),
    /// A request failed
    Error(ResponsesErrorEvent),
}

impl TryFrom<Value> for ResponsesServerEvent {
    type Error = OpenAIError;

    fn try_from(event: Value) -> Result<Self> {
        match event.get("type").and_then(Value::as_str) {
            Some("response.steer.accepted") => decode_payload(event).map(Self::SteerAccepted),
            Some("response.steer.pending") => decode_payload(event).map(Self::SteerPending),
            Some("response.steer.failed") => decode_payload(event).map(Self::SteerFailed),
            Some("response.inject.created") => decode_payload(event).map(Self::InjectCreated),
            Some("response.inject.failed") => decode_payload(event).map(Self::InjectFailed),
            Some("content_part_buffer.created") => decode_payload(event).map(Self::BufferCreated),
            Some("content_part_buffer.appended") => decode_payload(event).map(Self::BufferAppended),
            Some("content_part_buffer.deleted") => decode_payload(event).map(Self::BufferDeleted),
            // The API also writes errors flat, without an `error` object.
            Some("error") if event.get("error").is_none_or(Value::is_null) => {
                decode_payload(nest_error(&event)).map(Self::Error)
            }
            Some("error") => decode_payload(event).map(Self::Error),
            _ => {
                let stream_id = event
                    .get("stream_id")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                let envelope = ResponseStreamEnvelope::from_payload(event)?;
                Ok(Self::Response(Box::new(ResponsesLaneEvent {
                    stream_id,
                    envelope,
                })))
            }
        }
    }
}
