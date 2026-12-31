//! # Speech Generation (Text-to-Speech)
//!
//! This module provides text-to-speech functionality for the Audio API.
//!
//! Every `/v1/audio/speech` model shuts down on 2027-01-06. OpenAI's
//! replacement, `gpt-realtime-2.1-mini`, runs only on the Realtime API. Use
//! [`RealtimeSpeech`](crate::api::realtime_speech::RealtimeSpeech).

#![allow(deprecated)]

use super::types::{
    ApiClientConstructors, AudioFormat, AudioModels, AudioSpeechRequest, AudioSpeechResponse,
    Bytes, OpenAIError, Path, Result, StreamExt, Voice,
};
use crate::api::audio::AudioApi;
use crate::api::base::response_handlers::is_media_type;
use crate::api::event_stream::{EventStream, decode_events};
use crate::models::audio::{SpeechStreamEvent, SpeechStreamFormat};
use reqwest::header::CONTENT_TYPE;

/// Content type of a speech format
const fn requested_type(format: Option<&AudioFormat>) -> &'static str {
    match format {
        None | Some(AudioFormat::Mp3) => "audio/mpeg",
        Some(AudioFormat::Opus) => "audio/opus",
        Some(AudioFormat::Aac) => "audio/aac",
        Some(AudioFormat::Flac) => "audio/flac",
        Some(AudioFormat::Wav) => "audio/wav",
        Some(AudioFormat::Pcm) => "audio/pcm",
    }
}

/// Refuse a request whose reply would be events instead of audio
fn refuse_events(request: &AudioSpeechRequest) -> Result<()> {
    if request.stream_format == Some(SpeechStreamFormat::Sse) {
        return Err(OpenAIError::invalid_request(
            "the sse stream format needs create_speech_events",
        ));
    }
    Ok(())
}

/// Whether a reply holds JSON, such as an error, in place of audio
fn is_json(content_type: &str) -> bool {
    is_media_type(content_type, "application/json")
}

/// The error for a reply without audio
fn no_audio() -> OpenAIError {
    OpenAIError::ParseError("The reply has no audio".to_string())
}

impl AudioApi {
    /// Create speech from text using text-to-speech.
    ///
    /// If the reply doesn't name the type of the audio, the requested format does. For `stream_format` `sse`, call
    /// [`create_speech_events`](Self::create_speech_events).
    #[deprecated(
        since = "4.0.0",
        note = "every /v1/audio/speech model shuts down on 2027-01-06; use RealtimeSpeech"
    )]
    pub async fn create_speech(&self, request: &AudioSpeechRequest) -> Result<AudioSpeechResponse> {
        refuse_events(request)?;
        let (audio_data, content_type) = self
            .http_client()
            .post_bytes_with_content_type("/v1/audio/speech", request)
            .await?;
        if audio_data.is_empty() || is_json(&content_type) {
            return Err(no_audio());
        }

        let content_type = if is_media_type(&content_type, "application/octet-stream") {
            requested_type(request.response_format.as_ref()).to_string()
        } else {
            content_type
        };

        Ok(AudioSpeechResponse::new(audio_data, content_type))
    }

    /// Create speech with streaming response. For `stream_format` `sse`, call
    /// [`create_speech_events`](Self::create_speech_events).
    #[deprecated(
        since = "4.0.0",
        note = "every /v1/audio/speech model shuts down on 2027-01-06; use RealtimeSpeech"
    )]
    pub async fn create_speech_stream(
        &self,
        request: &AudioSpeechRequest,
    ) -> Result<impl tokio_stream::Stream<Item = Result<Bytes>>> {
        refuse_events(request)?;
        let response = self
            .http_client()
            .post_stream("/v1/audio/speech", request)
            .await?;
        let content_type = response.headers().get(CONTENT_TYPE);
        if content_type.is_some_and(|value| value.to_str().is_ok_and(is_json)) {
            return Err(no_audio());
        }

        let stream = response
            .bytes_stream()
            .map(|chunk| chunk.map_err(crate::request_err!(to_string)));

        Ok(stream)
    }

    /// Create speech as typed events, with `stream_format` set to `sse`.
    ///
    /// `tts-1` and `tts-1-hd` don't support this format.
    #[deprecated(
        since = "4.0.0",
        note = "every /v1/audio/speech model shuts down on 2027-01-06; use RealtimeSpeech"
    )]
    pub async fn create_speech_events(
        &self,
        request: &AudioSpeechRequest,
    ) -> Result<EventStream<SpeechStreamEvent>> {
        let request = request.clone().with_stream_format(SpeechStreamFormat::Sse);
        let response = self
            .http_client()
            .post_stream("/v1/audio/speech", &request)
            .await?;
        decode_events(response)
    }

    /// Generate speech with simple parameters
    #[deprecated(
        since = "4.0.0",
        note = "every /v1/audio/speech model shuts down on 2027-01-06; use RealtimeSpeech"
    )]
    pub async fn generate_speech(
        &self,
        text: impl Into<String>,
        voice: Voice,
        model: Option<&str>,
    ) -> Result<AudioSpeechResponse> {
        let model = model.unwrap_or(AudioModels::TTS_1);
        let request = AudioSpeechRequest::new(model, text, voice);
        self.create_speech(&request).await
    }

    /// Generate speech and save to file
    #[deprecated(
        since = "4.0.0",
        note = "every /v1/audio/speech model shuts down on 2027-01-06; use RealtimeSpeech"
    )]
    pub async fn generate_speech_to_file(
        &self,
        text: impl Into<String>,
        voice: Voice,
        output_path: impl AsRef<Path>,
        model: Option<&str>,
        format: Option<AudioFormat>,
    ) -> Result<()> {
        let model = model.unwrap_or(AudioModels::TTS_1);
        let mut request = AudioSpeechRequest::new(model, text, voice);

        if let Some(fmt) = format {
            request.response_format = Some(fmt);
        }

        let response = self.create_speech(&request).await?;
        response
            .save_to_file(output_path)
            .await
            .map_err(crate::file_err!("Failed to save audio: {}"))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(test)]
    use crate::models::audio::SpeechBuilder;
    use crate::models::common_builder::{Builder, WithSpeed};

    #[tokio::test]
    async fn test_speech_request_serialization() {
        let request = AudioSpeechRequest::new("tts-1", "Hello world", Voice::Alloy)
            .with_format(AudioFormat::Mp3)
            .with_speed(1.0);

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("\"model\":\"tts-1\""));
        assert!(json.contains("\"input\":\"Hello world\""));
        assert!(json.contains("\"voice\":\"alloy\""));
        assert!(json.contains("\"response_format\":\"mp3\""));
        assert!(json.contains("\"speed\":1.0"));
    }

    #[test]
    fn test_speech_builder() {
        let speech_req = SpeechBuilder::tts_1_hd("Test", Voice::Nova)
            .mp3()
            .speed(1.25)
            .build();
        assert_eq!(speech_req.model, AudioModels::TTS_1_HD);
        assert_eq!(speech_req.response_format, Some(AudioFormat::Mp3));
    }
}
