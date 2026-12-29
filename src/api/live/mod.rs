//! # Live API
//!
//! Client for GPT-Live voice sessions: create and fork WebRTC sessions, place and
//! control phone calls over SIP, and download recordings. The events of a running
//! session are in [`models::live`](crate::models::live).

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::rest::Rest;
use crate::error::Result;
use crate::models::live::{LiveForkConfig, LiveSessionConfig, LiveSessionCreated, LiveTransport};
use reqwest::Method;
use serde_json::{Value, json};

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
    /// Place phone calls with a client that doesn't retry, which is the default. After
    /// a timeout the first call may already be ringing, and a retry places a second one.
    pub async fn create_session(
        &self,
        session: &LiveSessionConfig,
        transport: &LiveTransport,
    ) -> Result<LiveSessionCreated> {
        let body = json!({"session": session, "transport": transport});
        self.rest.post(&["live", "sessions"], &body).await
    }

    /// Continue a stored session as a new WebRTC session.
    ///
    /// The stored session was created with `store` and has ended. What `overrides`
    /// leaves out is taken from it.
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
        self.rest
            .post(&["live", "sessions", session_id, "fork"], &body)
            .await
    }

    /// Accept an incoming phone call that a webhook announced
    pub async fn accept_session(
        &self,
        session_id: &str,
        session: &LiveSessionConfig,
    ) -> Result<()> {
        let mut session = serde_json::to_value(session)?;
        session["type"] = json!("live");
        self.control(session_id, "accept", Some(json!({"session": session})))
            .await
    }

    /// Reject an incoming phone call with a SIP status code, such as 486 for busy
    pub async fn reject_session(&self, session_id: &str, status_code: u16) -> Result<()> {
        let body = json!({"status_code": status_code});
        self.control(session_id, "reject", Some(body)).await
    }

    /// Transfer a phone call to another address, such as `tel:+14155550123`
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
        let response = self.rest.request(Method::GET, &path)?.send_raw().await?;
        Ok(response.bytes().await?.to_vec())
    }

    /// Send a control request, whose reply has no content
    async fn control(&self, session_id: &str, action: &str, body: Option<Value>) -> Result<()> {
        let path = ["live", "sessions", session_id, action];
        let mut request = self.rest.request(Method::POST, &path)?;
        if let Some(body) = body {
            request = request.json(&body)?;
        }
        request.send_raw().await.map(drop)
    }
}
