//! # Live API
//!
//! Client for GPT-Live voice sessions: create and fork WebRTC sessions, place and
//! control phone calls over SIP, download recordings, and hold a session over a
//! WebSocket. The events of a running session are in
//! [`models::live`](crate::models::live).

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::rest::{self, Rest};
use crate::api::websocket::{EventConnection, WebSocketConnection};
use crate::error::{OpenAIError, Result};
use crate::models::live::{
    LiveClientEvent, LiveForkConfig, LiveServerEvent, LiveSessionConfig, LiveSessionCreated,
    LiveTransport,
};
use reqwest::Method;
use reqwest::header::HeaderMap;
use serde_json::{Value, json};

/// A Live session held over a WebSocket
pub type LiveConnection = EventConnection<LiveClientEvent, LiveServerEvent>;

/// Live API client
#[derive(Clone)]
pub struct LiveApi {
    /// Sends the requests
    rest: Rest,
}

impl ApiClientConstructors for LiveApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            rest: Rest::new(http_client, None),
        }
    }
}

impl LiveApi {
    /// Create a WebRTC session or place an outbound phone call.
    ///
    /// For WebRTC the reply holds the SDP answer for the browser. For a phone call it
    /// arrives before the other side picks up.
    ///
    /// The request is sent once, whatever the client's retry policy is. After a timeout
    /// the call may already be ringing, and a retry would place a second one.
    pub async fn create_session(
        &self,
        session: &LiveSessionConfig,
        transport: &LiveTransport,
    ) -> Result<LiveSessionCreated> {
        let body = json!({"session": session, "transport": transport});
        let request = self.rest.request(Method::POST, &["live", "sessions"])?;
        Ok(request.json(&body)?.without_retries().send().await?.data)
    }

    /// Start a new session over a WebSocket.
    ///
    /// Sends `session.start`. Wait for [`LiveServerEvent::SessionStarted`] before
    /// sending anything else; an error event in its place means that the start was
    /// refused. To finish, send [`LiveClientEvent::close`] and read until the session
    /// closes, which reports the final usage.
    pub async fn connect(&self, session: LiveSessionConfig) -> Result<LiveConnection> {
        let mut connection = self.open(&["live", "sessions"]).await?;
        connection.send(&LiveClientEvent::start(session)).await?;
        Ok(connection)
    }

    /// Continue a stored session over a WebSocket. See [`connect`](Self::connect).
    pub async fn connect_fork(
        &self,
        session_id: &str,
        overrides: LiveForkConfig,
    ) -> Result<LiveConnection> {
        let mut connection = self.open(&["live", "sessions", session_id, "fork"]).await?;
        connection
            .send(&LiveClientEvent::start_fork(overrides))
            .await?;
        Ok(connection)
    }

    /// Follow and control a running session, such as a phone call, from your server.
    ///
    /// The server repeats the last seconds of events, so skip an `event_id` that you
    /// have already handled.
    pub async fn attach(&self, session_id: &str) -> Result<LiveConnection> {
        self.open(&["live", "sessions", session_id, "attach"]).await
    }

    /// Open a WebSocket
    async fn open(&self, segments: &[&str]) -> Result<LiveConnection> {
        WebSocketConnection::connect(
            self.rest.http_client(),
            &rest::path(segments)?,
            &[],
            HeaderMap::new(),
        )
        .await
        .map(Into::into)
    }

    /// Continue a stored session as a new WebRTC session.
    ///
    /// The stored session was created with `store` and has ended. What `overrides`
    /// leaves out is taken from it. The request is sent once, like
    /// [`create_session`](Self::create_session).
    pub async fn fork_session(
        &self,
        session_id: &str,
        overrides: &LiveForkConfig,
        sdp_offer: &str,
    ) -> Result<LiveSessionCreated> {
        let body = json!({
            "session": overrides,
            "transport": {"type": "webrtc", "sdp": sdp_offer},
        });
        let path = ["live", "sessions", session_id, "fork"];
        let request = self.rest.request(Method::POST, &path)?;
        Ok(request.json(&body)?.without_retries().send().await?.data)
    }

    /// Accept an incoming phone call that a webhook announced
    pub async fn accept_session(
        &self,
        session_id: &str,
        session: &LiveSessionConfig,
    ) -> Result<()> {
        let mut session = serde_json::to_value(session).map_err(OpenAIError::Json)?;
        session["type"] = json!("live");
        self.control(session_id, "accept", Some(json!({"session": session})))
            .await
    }

    /// Reject an incoming phone call with a SIP status code, such as 486 for busy
    pub async fn reject_session(&self, session_id: &str, status_code: u16) -> Result<()> {
        let body = json!({"status_code": status_code});
        self.control(session_id, "reject", Some(body)).await
    }

    /// Transfer a phone call to another address, such as `tel:+14155550123`.
    ///
    /// The request is sent once, because a retry after a timeout could call the target twice.
    pub async fn refer_session(&self, session_id: &str, target_uri: &str) -> Result<()> {
        let body = json!({"target_uri": target_uri});
        self.control(session_id, "refer", Some(body)).await
    }

    /// End a session
    pub async fn hangup_session(&self, session_id: &str) -> Result<()> {
        self.control(session_id, "hangup", None).await
    }

    /// Download the recording of a stored session as a stereo WAV file, with the
    /// caller on the left channel and the model on the right
    pub async fn download_recording(&self, session_id: &str) -> Result<Vec<u8>> {
        let path = ["live", "sessions", session_id, "content"];
        let audio = self.rest.request(Method::GET, &path)?.send_bytes().await?;
        Ok(audio.to_vec())
    }

    /// Send a control request, whose reply has no content. A transfer is never retried.
    async fn control(&self, session_id: &str, action: &str, body: Option<Value>) -> Result<()> {
        let path = ["live", "sessions", session_id, action];
        let mut request = self.rest.request(Method::POST, &path)?;
        if let Some(body) = body {
            request = request.json(&body)?;
        }
        if action == "refer" {
            request = request.without_retries();
        }
        request.send_raw().await.map(drop)
    }
}
