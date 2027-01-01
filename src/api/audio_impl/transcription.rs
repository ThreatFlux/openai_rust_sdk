//! # Audio Transcription (Speech-to-Text)
//!
//! This module provides speech-to-text transcription functionality for the Audio API.

use super::types::{
    ApiClientConstructors, AudioModels, AudioResponseHandler, AudioTranscriptionRequest,
    AudioTranscriptionResponse, MultipartRequestExecutor, OpenAIError, Path, RequestValidator,
    Result,
};
use crate::api::audio::AudioApi;
use crate::api::event_stream::{EventStream, decode_events};
use crate::api::multipart::{FilePart, add_json_fields, post_form};
use crate::models::audio::{DiarizedTranscription, TranscriptionFormat, TranscriptionStreamEvent};
use reqwest::multipart::Form;
use serde_json::{Value, json};

/// Path of transcriptions
const TRANSCRIPTIONS: &str = "/v1/audio/transcriptions";

/// Build the form of a transcription
fn transcription_form(
    request: &AudioTranscriptionRequest,
    file_data: Vec<u8>,
    format: Option<&TranscriptionFormat>,
    stream: bool,
) -> Result<Form> {
    RequestValidator::validate_required_string(&request.model, "model")?;
    RequestValidator::validate_temperature(request.temperature)?;
    request.validate().map_err(OpenAIError::invalid_request)?;

    let mut fields = serde_json::to_value(request).map_err(OpenAIError::Json)?;
    if let Some(format) = format {
        fields["response_format"] = serde_json::to_value(format).map_err(OpenAIError::Json)?;
    }
    if let Some(temperature) = request.temperature {
        // As text, since widening the f32 to JSON's f64 changes its digits.
        fields["temperature"] = temperature.to_string().into();
    }
    // `gpt-transcribe` takes a list of candidate languages and rejects `language`.
    if request.model.starts_with(AudioModels::GPT_TRANSCRIBE)
        && let Some(language) = &request.language
    {
        fields["language"] = Value::Null;
        fields["languages"] = json!([language]);
    }
    if stream {
        fields["stream"] = json!(true);
    }
    let form = add_json_fields(Form::new(), &fields);
    FilePart::new(request.file.clone(), file_data).add_to(form, "file")
}

impl AudioApi {
    /// Transcribe audio to text.
    ///
    /// For the `diarized_json` format, call
    /// [`create_diarized_transcription`](Self::create_diarized_transcription).
    pub async fn create_transcription(
        &self,
        request: &AudioTranscriptionRequest,
        file_data: Vec<u8>,
    ) -> Result<AudioTranscriptionResponse> {
        if request.response_format == Some(TranscriptionFormat::DiarizedJson) {
            return Err(OpenAIError::invalid_request(
                "diarized_json needs create_diarized_transcription",
            ));
        }
        let form = transcription_form(request, file_data, None, false)?;
        let response = MultipartRequestExecutor::send_multipart_request(
            self.http_client(),
            TRANSCRIPTIONS,
            form,
        )
        .await?;

        AudioResponseHandler::handle_flexible_response(response, |text| {
            AudioTranscriptionResponse {
                text,
                ..AudioTranscriptionResponse::default()
            }
        })
        .await
    }

    /// Transcribe audio with speaker labels.
    ///
    /// Needs a diarization model. Audio over 30 seconds also needs a chunking
    /// strategy. The request's own format is ignored.
    pub async fn create_diarized_transcription(
        &self,
        request: &AudioTranscriptionRequest,
        file_data: Vec<u8>,
    ) -> Result<DiarizedTranscription> {
        let format = Some(&TranscriptionFormat::DiarizedJson);
        let form = transcription_form(request, file_data, format, false)?;
        self.http_client()
            .post_multipart(TRANSCRIPTIONS, form)
            .await
    }

    /// Transcribe audio, receiving the text as it is recognized.
    ///
    /// `whisper-1` doesn't stream; its plain reply is reported as an error.
    pub async fn stream_transcription(
        &self,
        request: &AudioTranscriptionRequest,
        file_data: Vec<u8>,
    ) -> Result<EventStream<TranscriptionStreamEvent>> {
        let form = transcription_form(request, file_data, None, true)?;
        decode_events(post_form(self.http_client(), TRANSCRIPTIONS, form).await?)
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
    use crate::models::audio::TranscriptionBuilder;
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
            ..AudioTranscriptionResponse::default()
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
