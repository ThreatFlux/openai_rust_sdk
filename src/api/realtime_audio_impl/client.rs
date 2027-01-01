//! # Realtime over WebRTC
//!
//! Client that keeps the WebRTC sessions of this process.

use super::{config::RealtimeAudioConfig, session::RealtimeSession};
use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::realtime::RealtimeApi;
use crate::error::Result;
use crate::models::realtime::{
    RealtimeClientSecretRequest, RealtimeClientSecretResponse, RealtimeSessionConfig,
    RealtimeTranscriptionSessionRequest, RealtimeTranscriptionSessionResponse,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Client for Realtime sessions over WebRTC
///
/// ```rust,no_run
/// use openai_rust_sdk::api::realtime_audio::RealtimeAudioApi;
/// use openai_rust_sdk::models::realtime::{RealtimeClientEvent, RealtimeSessionConfig};
///
/// # async fn run() -> openai_rust_sdk::Result<()> {
/// let api = RealtimeAudioApi::new("your-api-key")?;
/// let config = RealtimeSessionConfig::new().with_model("gpt-realtime-2.1");
/// let session = api.create_session(&config).await?;
/// let mut audio = session.audio_stream().expect("G.711 is decoded");
/// api.connect_webrtc(&session).await?;
/// session.send_event(&RealtimeClientEvent::create_response()).await?;
/// while let Some(samples) = audio.recv().await {
///     println!("{} ms of audio", samples.duration_ms());
/// }
/// # Ok(())
/// # }
/// ```
pub struct RealtimeAudioApi {
    /// Client for the HTTP side
    pub(super) realtime: RealtimeApi,
    /// Active real-time sessions mapped by session ID
    sessions: RwLock<HashMap<String, Arc<RealtimeSession>>>,
    /// Configuration for real-time audio API
    pub config: RealtimeAudioConfig,
}

impl From<RealtimeApi> for RealtimeAudioApi {
    fn from(realtime: RealtimeApi) -> Self {
        Self {
            realtime,
            sessions: RwLock::default(),
            config: RealtimeAudioConfig::default(),
        }
    }
}

impl ApiClientConstructors for RealtimeAudioApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        RealtimeApi::from_http_client(http_client).into()
    }
}

impl RealtimeAudioApi {
    /// Create a new Real-time Audio API client
    pub fn new<S: Into<String>>(api_key: S) -> Result<Self> {
        <Self as ApiClientConstructors>::new(api_key)
    }

    /// Create a new client with custom configuration
    pub fn new_with_config<S: Into<String>>(
        api_key: S,
        config: RealtimeAudioConfig,
    ) -> Result<Self> {
        Ok(Self::new(api_key)?.with_config(config))
    }

    /// Create a new client with custom base URL
    pub fn new_with_base_url<S: Into<String>>(api_key: S, base_url: S) -> Result<Self> {
        <Self as ApiClientConstructors>::new_with_base_url(api_key, base_url)
    }

    /// Replace the configuration
    #[must_use]
    pub fn with_config(mut self, config: RealtimeAudioConfig) -> Self {
        self.config = config;
        self
    }

    /// The client for calls, client secrets and WebSocket sessions
    #[must_use]
    pub const fn realtime(&self) -> &RealtimeApi {
        &self.realtime
    }

    /// Prepare a session. Nothing is sent until [`connect_webrtc`](Self::connect_webrtc), so
    /// you can subscribe to its audio first.
    ///
    /// The configuration needs a model.
    pub async fn create_session(
        &self,
        config: &RealtimeSessionConfig,
    ) -> Result<Arc<RealtimeSession>> {
        self.add_session(Some(config.clone())).await
    }

    /// Prepare a session for a client whose key is a client secret, which already holds the
    /// configuration
    pub async fn create_session_from_client_secret(&self) -> Result<Arc<RealtimeSession>> {
        self.add_session(None).await
    }

    /// Prepare a session and connect it
    pub async fn connect(&self, config: &RealtimeSessionConfig) -> Result<Arc<RealtimeSession>> {
        let session = self.create_session(config).await?;
        self.connect_webrtc(&session).await?;
        Ok(session)
    }

    /// Build a session and remember it
    async fn add_session(
        &self,
        config: Option<RealtimeSessionConfig>,
    ) -> Result<Arc<RealtimeSession>> {
        // The task goes on if this call is cancelled, and dropping the session closes it.
        let session = tokio::spawn(self.config.clone().build_session(config))
            .await
            .map_err(crate::streaming_err!("Failed to prepare the session: {}"))??;
        let session = Arc::new(session);
        let mut sessions = self.sessions.write().await;
        // A session that has ended by itself would stay here for good otherwise.
        sessions.retain(|_, session| session.is_active());
        sessions.insert(session.id.clone(), session.clone());
        drop(sessions);
        Ok(session)
    }

    /// Remove a session from the list
    pub(super) async fn forget(&self, session_id: &str) -> Option<Arc<RealtimeSession>> {
        self.sessions.write().await.remove(session_id)
    }

    /// Get an existing session
    pub async fn get_session(&self, session_id: &str) -> Option<Arc<RealtimeSession>> {
        self.sessions.read().await.get(session_id).cloned()
    }

    /// List active sessions
    pub async fn list_sessions(&self) -> Vec<String> {
        let sessions = self.sessions.read().await;
        let active = sessions.values().filter(|session| session.is_active());
        active.map(|session| session.id.clone()).collect()
    }

    /// Close a session
    pub async fn close_session(&self, session_id: &str) -> Result<()> {
        match self.forget(session_id).await {
            Some(session) => session.close().await,
            None => Ok(()),
        }
    }

    /// Create an ephemeral client secret for a Realtime or transcription session.
    pub async fn create_client_secret(
        &self,
        request: &RealtimeClientSecretRequest,
    ) -> Result<RealtimeClientSecretResponse> {
        self.realtime.create_client_secret(request).await
    }

    /// Create a server-side Realtime transcription session.
    pub async fn create_transcription_session(
        &self,
        request: &RealtimeTranscriptionSessionRequest,
    ) -> Result<RealtimeTranscriptionSessionResponse> {
        self.realtime.create_transcription_session(request).await
    }
}
