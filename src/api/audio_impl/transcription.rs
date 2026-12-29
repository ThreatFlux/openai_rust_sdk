//! # Audio Transcription (Speech-to-Text)
//!
//! This module provides speech-to-text transcription functionality for the Audio API.

use super::types::{
    ApiClientConstructors, AudioModels, AudioResponseHandler, AudioTranscriptionRequest,
    AudioTranscriptionResponse, FormBuilder, MultipartRequestExecutor, Path, RequestValidator,
    Result,
};
use crate::api::audio::AudioApi;

impl AudioApi {
    /// Transcribe audio to text
    pub async fn create_transcription(
        &self,
        request: &AudioTranscriptionRequest,
        file_data: Vec<u8>,
    ) -> Result<AudioTranscriptionResponse> {
        // Validate inputs
        RequestValidator::validate_file_not_empty(&file_data)?;
        RequestValidator::validate_required_string(&request.model, "model")?;
        RequestValidator::validate_temperature(request.temperature)?;

        // `gpt-transcribe` takes a list of candidate languages and rejects `language`.
        let (language, languages) = if request.model.starts_with(AudioModels::GPT_TRANSCRIBE) {
            (None, request.language.as_ref())
        } else {
            (request.language.as_ref(), None)
        };

        // Build form using shared utilities
        let mut form = FormBuilder::build_transcription_form(
            file_data,
            request.file.clone(),
            request.model.clone(),
            language,
            request.prompt.as_ref(),
            request.response_format.as_ref(),
            request.temperature,
            request.timestamp_granularities.as_ref(),
        )?;
        if let Some(language) = languages {
            form = form.text("languages[]", language.clone());
        }

        // Send request using shared utilities
        let response = MultipartRequestExecutor::send_multipart_request(
            self.http_client(),
            "/v1/audio/transcriptions",
            form,
        )
        .await?;

        // Handle response using shared utilities
        AudioResponseHandler::handle_flexible_response(response, |text| {
            AudioTranscriptionResponse {
                text,
                language: None,
                duration: None,
                words: None,
                segments: None,
            }
        })
        .await
    }

    /// Transcribe audio from file path
    pub async fn transcribe_file(
        &self,
        file_path: impl AsRef<Path>,
        request: &AudioTranscriptionRequest,
    ) -> Result<AudioTranscriptionResponse> {
        let file_data = crate::helpers::read_bytes(file_path).await?;

        self.create_transcription(request, file_data).await
    }

    /// Quick transcription with minimal parameters, using `gpt-transcribe`
    pub async fn transcribe(
        &self,
        file_path: impl AsRef<Path>,
        language: Option<&str>,
    ) -> Result<String> {
        let file_name = file_path
            .as_ref()
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("audio.mp3")
            .to_string();

        let mut request = AudioTranscriptionRequest::new(file_name, AudioModels::GPT_TRANSCRIBE);

        if let Some(lang) = language {
            request.language = Some(lang.to_string());
        }

        let response = self.transcribe_file(file_path, &request).await?;
        Ok(response.text)
    }
}

#[cfg(test)]
mod tests {
    #![allow(deprecated)] // Also covers whisper-1, which still answers.

    use super::*;
    #[cfg(test)]
    use crate::models::audio::{TranscriptionBuilder, TranscriptionFormat};
    use crate::models::common_builder::Builder;

    #[tokio::test]
    async fn test_transcription_request_creation() {
        let request = AudioTranscriptionRequest::new("test.mp3", "whisper-1")
            .with_language("en")
            .with_format(TranscriptionFormat::VerboseJson)
            .with_word_timestamps();

        assert_eq!(request.file, "test.mp3");
        assert_eq!(request.model, "whisper-1");
        assert_eq!(request.language, Some("en".to_string()));
        assert_eq!(
            request.response_format,
            Some(TranscriptionFormat::VerboseJson)
        );
        assert!(request.timestamp_granularities.is_some());
    }

    #[test]
    fn test_transcription_builder() {
        let transcription_req = TranscriptionBuilder::whisper("file.wav")
            .language("en")
            .verbose_json()
            .word_timestamps()
            .build();
        assert_eq!(transcription_req.model, AudioModels::WHISPER_1);
        assert_eq!(
            transcription_req.response_format,
            Some(TranscriptionFormat::VerboseJson)
        );
    }

    #[test]
    fn test_transcription_response_parsing() {
        let json = r#"{"text":"Hello world","language":"en","duration":2.5}"#;
        let response: AudioTranscriptionResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.text, "Hello world");
        assert_eq!(response.language, Some("en".to_string()));
        assert_eq!(response.duration, Some(2.5));
        assert!(response.has_metadata());
    }

    #[test]
    fn test_transcription_response_methods() {
        let response = AudioTranscriptionResponse {
            text: "Hello world".to_string(),
            language: Some("en".to_string()),
            duration: Some(2.5),
            words: None,
            segments: None,
        };

        assert!(response.has_metadata());
        assert_eq!(response.word_count(), 2);
        assert_eq!(response.duration(), Some(2.5));
    }

    #[tokio::test]
    async fn quick_transcription_uses_the_current_model_and_language_field() {
        use httpmock::prelude::*;

        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST)
                    .path("/v1/audio/transcriptions")
                    .body_includes("gpt-transcribe")
                    .body_includes("name=\"languages[]\"")
                    .body_excludes("name=\"language\"");
                then.status(200)
                    .header("Content-Type", "application/json")
                    .body(r#"{"text":"Hello","languages":[{"code":"en"}]}"#);
            })
            .await;

        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("clip.mp3");
        std::fs::write(&path, b"audio").expect("file");
        let api = AudioApi::new_with_base_url("test-key", &server.base_url()).expect("API");
        let text = api.transcribe(&path, Some("en")).await.expect("text");

        mock.assert_async().await;
        assert_eq!(text, "Hello");
    }
}
