//! # Realtime API
//!
//! Speech-to-speech, transcription and translation sessions.
//!
//! [`RealtimeApi`] opens sessions over a WebSocket, creates client secrets for client
//! applications, and handles WebRTC and SIP calls. For WebRTC in this process see
//! [`RealtimeAudioApi`](crate::api::realtime_audio::RealtimeAudioApi), and to turn text
//! into speech see [`RealtimeSpeech`](crate::api::realtime_speech::RealtimeSpeech).
//!
//! ```rust,no_run
//! use openai_rust_sdk::api::common::ApiClientConstructors;
//! use openai_rust_sdk::api::realtime::RealtimeApi;
//! use openai_rust_sdk::models::realtime::{
//!     RealtimeClientEvent, RealtimeItem, RealtimeServerEvent, RealtimeSessionConfig,
//! };
//!
//! # async fn run() -> openai_rust_sdk::Result<()> {
//! let mut session = RealtimeApi::new("your-api-key")?.connect("gpt-realtime-2.1").await?;
//! let config = RealtimeSessionConfig::new().with_instructions("Answer in one sentence.");
//! session.send(&RealtimeClientEvent::update_session(config)).await?;
//! session.send(&RealtimeClientEvent::create_item(RealtimeItem::user_text("Hi!"))).await?;
//! session.send(&RealtimeClientEvent::create_response()).await?;
//! while let Some(event) = session.next().await {
//!     match event? {
//!         RealtimeServerEvent::ResponseOutputAudioDelta(delta) => {
//!             let _pcm = delta.audio()?;
//!         }
//!         RealtimeServerEvent::ResponseDone(event) => {
//!             if !event.response.is_completed() {
//!                 println!("The answer isn't complete: {:?}", event.response.failure());
//!             }
//!             break;
//!         }
//!         RealtimeServerEvent::Error(event) => return Err(event.error.into()),
//!         _ => {}
//!     }
//! }
//! session.close().await?;
//! # Ok(())
//! # }
//! ```

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::rest::path;
use crate::api::websocket::{EventConnection, WebSocketConnection};
use crate::error::{OpenAIError, Result};
use crate::models::realtime::{
    RealtimeCall, RealtimeClientEvent, RealtimeClientSecretRequest, RealtimeClientSecretResponse,
    RealtimeServerEvent, RealtimeSessionConfig, RealtimeSessionParams, RealtimeSessionRequest,
    RealtimeSessionResponse, RealtimeTranscriptionSessionRequest,
    RealtimeTranscriptionSessionResponse, RealtimeTranslationClientEvent,
    RealtimeTranslationSecret, RealtimeTranslationSecretRequest, RealtimeTranslationServerEvent,
};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, LOCATION};
use reqwest::multipart::{Form, Part};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// WebSocket of a Realtime or transcription session
pub type RealtimeConnection = EventConnection<RealtimeClientEvent, RealtimeServerEvent>;

/// WebSocket of a translation session
pub type RealtimeTranslationConnection =
    EventConnection<RealtimeTranslationClientEvent, RealtimeTranslationServerEvent>;

/// Header that identifies the end user to OpenAI's abuse detection
const SAFETY_IDENTIFIER: HeaderName = HeaderName::from_static("openai-safety-identifier");

/// Realtime API client
#[derive(Debug, Clone)]
pub struct RealtimeApi {
    /// Client that sends the requests
    http_client: HttpClient,
    /// Headers for every request and connection
    headers: HeaderMap,
}

impl ApiClientConstructors for RealtimeApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            http_client,
            headers: HeaderMap::new(),
        }
    }
}

impl RealtimeApi {
    /// Name the end user in every request and connection of this client.
    ///
    /// Use a stable value of at most 128 characters that doesn't reveal who it is, such as
    /// a hashed user ID. A client secret carries the identifier on, so that the client
    /// application doesn't have to send it.
    ///
    /// # Errors
    ///
    /// Returns an error if the value can't be sent as a header.
    pub fn with_safety_identifier(mut self, identifier: &str) -> Result<Self> {
        let value = HeaderValue::from_str(identifier)
            .map_err(crate::invalid_request_err!("Invalid safety identifier: {}"))?;
        self.headers.insert(SAFETY_IDENTIFIER, value);
        Ok(self)
    }

    /// Open a session with a model.
    ///
    /// The server's first event is `session.created`. Configure the session with
    /// [`RealtimeClientEvent::update_session`].
    pub async fn connect(&self, model: &str) -> Result<RealtimeConnection> {
        self.open("/v1/realtime", "model", model).await
    }

    /// Open a session that only transcribes audio.
    ///
    /// Choose the transcription model by sending a
    /// [`RealtimeTranscriptionSessionConfig`](crate::models::realtime::RealtimeTranscriptionSessionConfig)
    /// with [`RealtimeClientEvent::update_session`].
    pub async fn connect_transcription(&self) -> Result<RealtimeConnection> {
        self.open("/v1/realtime", "intent", "transcription").await
    }

    /// Follow and control a WebRTC or SIP call from your server
    pub async fn connect_call(&self, call_id: &str) -> Result<RealtimeConnection> {
        self.open("/v1/realtime", "call_id", call_id).await
    }

    /// Open a session that translates speech, with a model such as `gpt-realtime-translate`.
    ///
    /// At the end of the audio, send [`RealtimeTranslationClientEvent::SessionClose`] and
    /// read until `session.closed`, or the last words are lost.
    pub async fn connect_translation(&self, model: &str) -> Result<RealtimeTranslationConnection> {
        self.open("/v1/realtime/translations", "model", model).await
    }

    /// Create a client secret, with which a client application can open one session
    /// without your API key
    pub async fn create_client_secret(
        &self,
        request: &RealtimeClientSecretRequest,
    ) -> Result<RealtimeClientSecretResponse> {
        self.post("/v1/realtime/client_secrets", request).await
    }

    /// Create a client secret for a translation session
    pub async fn create_translation_client_secret(
        &self,
        request: &RealtimeTranslationSecretRequest,
    ) -> Result<RealtimeTranslationSecret> {
        self.post("/v1/realtime/translations/client_secrets", request)
            .await
    }

    /// Create a session in the older format.
    ///
    /// OpenAI lists this endpoint as legacy. Use
    /// [`create_client_secret`](Self::create_client_secret) for new integrations.
    pub async fn create_session(
        &self,
        request: &RealtimeSessionRequest,
    ) -> Result<RealtimeSessionResponse> {
        self.post("/v1/realtime/sessions", request).await
    }

    /// Create a transcription session in the older format.
    ///
    /// OpenAI lists this endpoint as legacy. Use
    /// [`create_client_secret`](Self::create_client_secret) for new integrations.
    pub async fn create_transcription_session(
        &self,
        request: &RealtimeTranscriptionSessionRequest,
    ) -> Result<RealtimeTranscriptionSessionResponse> {
        self.post("/v1/realtime/transcription_sessions", request)
            .await
    }

    /// Start a WebRTC call: trade an SDP offer for the server's answer.
    ///
    /// Pass the session's configuration when the client uses an API key. When it uses a
    /// client secret, pass `None`, since the secret already holds the configuration.
    ///
    /// The request is sent once, whatever the client's retry policy is, because a retry
    /// after a timeout could start a second call.
    pub async fn create_call(
        &self,
        sdp_offer: &str,
        session: Option<&RealtimeSessionConfig>,
    ) -> Result<RealtimeCall> {
        let request = self
            .http_client
            .client()
            .post(self.http_client.build_simple_url("/v1/realtime/calls"))
            .headers(self.request_headers()?);
        let request = if let Some(session) = session {
            let session = serde_json::to_string(&RealtimeSessionParams::from(session.clone()))
                .map_err(OpenAIError::Json)?;
            let form = Form::new()
                .part("sdp", text_part(sdp_offer, "application/sdp")?)
                .part("session", text_part(&session, "application/json")?);
            request.multipart(form)
        } else {
            request
                .header(CONTENT_TYPE, "application/sdp")
                .body(sdp_offer.to_string())
        };
        let response = self.http_client.send_once(request).await?;
        let status = response.status();
        if !status.is_success() {
            return self
                .http_client
                .handle_error_response(response, status)
                .await;
        }
        let call_id = response
            .headers()
            .get(LOCATION)
            .and_then(|location| location.to_str().ok())
            .and_then(call_id_from_location);
        Ok(RealtimeCall {
            call_id,
            sdp: response.text().await?,
        })
    }

    /// Accept an incoming SIP call. The call ID is in the `realtime.call.incoming` webhook.
    pub async fn accept_call(&self, call_id: &str, session: &RealtimeSessionConfig) -> Result<()> {
        let session = RealtimeSessionParams::from(session.clone());
        self.control_call(
            call_id,
            "accept",
            Some(&serde_json::to_value(session).map_err(OpenAIError::Json)?),
        )
        .await
    }

    /// Reject an incoming SIP call, with a SIP status code or else `603` (Decline)
    pub async fn reject_call(&self, call_id: &str, status_code: Option<u16>) -> Result<()> {
        let body = status_code.map_or_else(|| json!({}), |code| json!({ "status_code": code }));
        self.control_call(call_id, "reject", Some(&body)).await
    }

    /// Transfer a SIP call, for example to `tel:+14155550123` or `sip:agent@example.com`.
    ///
    /// The request is sent once, because a retry after a timeout could call the target twice.
    pub async fn refer_call(&self, call_id: &str, target_uri: &str) -> Result<()> {
        self.control_call(call_id, "refer", Some(&json!({ "target_uri": target_uri })))
            .await
    }

    /// End a SIP or WebRTC call
    pub async fn hang_up_call(&self, call_id: &str) -> Result<()> {
        self.control_call(call_id, "hangup", None).await
    }

    /// Send one of the actions on a call, whose replies are empty. A transfer is never retried.
    async fn control_call(&self, call_id: &str, action: &str, body: Option<&Value>) -> Result<()> {
        let request = self
            .http_client
            .client()
            .post(
                self.http_client
                    .build_simple_url(&path(&["realtime", "calls", call_id, action])?),
            )
            .headers(self.request_headers()?);
        let request = match body {
            Some(body) => request.json(body),
            None => request,
        };
        let response = if action == "refer" {
            self.http_client.send_once(request).await?
        } else {
            self.http_client.send_managed(request).await?
        };
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            self.http_client
                .handle_error_response(response, status)
                .await
        }
    }

    /// `POST` JSON
    async fn post<T: DeserializeOwned, B: Serialize + Sync>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let request = self
            .http_client
            .client()
            .post(self.http_client.build_simple_url(path))
            .headers(self.request_headers()?)
            .json(body);
        let response = self.http_client.send_managed(request).await?;
        self.http_client.handle_response(response).await
    }

    /// Headers of the client, plus those of this API
    fn request_headers(&self) -> Result<HeaderMap> {
        self.http_client.headers_with(&self.headers)
    }

    /// Open a WebSocket with one query parameter
    async fn open<C, S>(
        &self,
        path: &str,
        key: &str,
        value: &str,
    ) -> Result<EventConnection<C, S>> {
        let query = [(key.to_string(), value.to_string())];
        let headers = self.headers.clone();
        WebSocketConnection::connect(&self.http_client, path, &query, headers)
            .await
            .map(Into::into)
    }
}

/// A form field with a content type and, unlike a file, no name
fn text_part(text: &str, mime_type: &str) -> Result<Part> {
    Ok(Part::text(text.to_string()).mime_str(mime_type)?)
}

/// Call ID at the end of a `Location` such as `/v1/realtime/calls/rtc_1234`
fn call_id_from_location(location: &str) -> Option<String> {
    let path = location.split(['?', '#']).next()?;
    let id = path.trim_end_matches('/').rsplit('/').next()?;
    (!id.is_empty()).then(|| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_ids_come_from_the_location() {
        for location in [
            "/v1/realtime/calls/rtc_1",
            "https://api.openai.com/v1/realtime/calls/rtc_1/?x=y/z",
        ] {
            assert_eq!(call_id_from_location(location).as_deref(), Some("rtc_1"));
        }
        assert_eq!(call_id_from_location(""), None);
    }
}
