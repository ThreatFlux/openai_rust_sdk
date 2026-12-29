//! # Custom Voices
//!
//! Custom voices and the consent recordings they need. Voices made from
//! recordings are limited to eligible customers.

use super::types::Result;
use crate::api::audio::AudioApi;
use crate::api::common::{StandardListParams, build_list_query_params};
use crate::api::multipart::FilePart;
use crate::api::rest;
use crate::models::audio::{
    CreateVoiceFromPromptRequest, CustomVoice, VoiceConsent, VoiceConsentList, VoiceDeletion,
};
use reqwest::multipart::Form;
use serde_json::json;

/// Path of custom voices
const VOICES: &str = "/v1/audio/voices";
/// Path of consent recordings
const CONSENTS: &str = "/v1/audio/voice_consents";

/// Path of one consent recording
fn consent_path(consent_id: &str) -> Result<String> {
    rest::path(&["audio", "voice_consents", consent_id])
}

impl AudioApi {
    /// Create a voice from a text description
    pub async fn create_voice_from_prompt(
        &self,
        request: &CreateVoiceFromPromptRequest,
    ) -> Result<CustomVoice> {
        self.http_client().post(VOICES, request).await
    }

    /// Create a voice from a recording of at most 10 MiB and the speaker's consent.
    ///
    /// Upload the consent first, with [`create_voice_consent`](Self::create_voice_consent).
    pub async fn create_voice_from_sample(
        &self,
        name: impl Into<String>,
        consent_id: impl Into<String>,
        audio_sample: FilePart,
    ) -> Result<CustomVoice> {
        let form = Form::new()
            .text("type", "audio_sample")
            .text("name", name.into())
            .text("consent", consent_id.into());
        let form = audio_sample.add_to(form, "audio_sample")?;
        self.http_client().post_multipart(VOICES, form).await
    }

    /// Delete a custom voice. Its consent recording stays.
    pub async fn delete_voice(&self, voice_id: &str) -> Result<VoiceDeletion> {
        let path = rest::path(&["audio", "voices", voice_id])?;
        self.http_client().delete(&path).await
    }

    /// Upload a consent recording of at most 10 MiB.
    ///
    /// `language` is the BCP 47 tag of the consent phrase, for example `en-US`.
    pub async fn create_voice_consent(
        &self,
        name: impl Into<String>,
        language: impl Into<String>,
        recording: FilePart,
    ) -> Result<VoiceConsent> {
        let form = Form::new()
            .text("name", name.into())
            .text("language", language.into());
        let form = recording.add_to(form, "recording")?;
        self.http_client().post_multipart(CONSENTS, form).await
    }

    /// List consent recordings. The API reads `limit` and `after`.
    pub async fn list_voice_consents(
        &self,
        params: &StandardListParams,
    ) -> Result<VoiceConsentList> {
        self.http_client()
            .get_with_query(CONSENTS, &build_list_query_params(params))
            .await
    }

    /// Get a consent recording's details
    pub async fn retrieve_voice_consent(&self, consent_id: &str) -> Result<VoiceConsent> {
        self.http_client().get(&consent_path(consent_id)?).await
    }

    /// Rename a consent recording
    pub async fn update_voice_consent(&self, consent_id: &str, name: &str) -> Result<VoiceConsent> {
        self.http_client()
            .post(&consent_path(consent_id)?, &json!({"name": name}))
            .await
    }

    /// Delete a consent recording
    pub async fn delete_voice_consent(&self, consent_id: &str) -> Result<VoiceDeletion> {
        self.http_client().delete(&consent_path(consent_id)?).await
    }
}
