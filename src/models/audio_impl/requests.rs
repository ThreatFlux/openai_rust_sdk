//! # Audio API Requests
//!
//! Request structures for the OpenAI Audio API including text-to-speech,
//! speech-to-text transcription, and translation endpoints.

use super::transcripts::{AudioChunkingStrategy, TranscriptionInclude};
use super::types::{
    AudioFormat, SpeechStreamFormat, TimestampGranularity, TranscriptionFormat, Voice,
};
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};

/// Request for text-to-speech audio generation
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct AudioSpeechRequest {
    /// The model to use for generating audio (e.g., "tts-1", "tts-1-hd")
    pub model: String,

    /// The text to convert to speech
    pub input: String,

    /// The voice to use for speech generation
    pub voice: Voice,

    /// The format to return the audio in
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<AudioFormat>,

    /// The speed of the generated audio (0.25 to 4.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,

    /// How to speak; `tts-1` and `tts-1-hd` ignore it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,

    /// How streamed audio is framed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_format: Option<SpeechStreamFormat>,
}

/// Request for speech-to-text transcription
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct AudioTranscriptionRequest {
    /// The audio file to transcribe (file name for multipart upload)
    #[serde(skip_serializing)]
    pub file: String,

    /// The model to use for transcription (e.g., "gpt-transcribe")
    pub model: String,

    /// The language of the input audio (ISO-639-1 format).
    ///
    /// Sent as the only entry of `languages` to `gpt-transcribe`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,

    /// An optional text to guide the model's style or continue a previous audio segment
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,

    /// The format of the transcript output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<TranscriptionFormat>,

    /// The sampling temperature (0 to 1)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,

    /// Timestamp granularities to populate for the transcription
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp_granularities: Option<Vec<TimestampGranularity>>,

    /// Possible languages of the audio (ISO-639-1 format), for `gpt-transcribe`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,

    /// Words or phrases to listen for, for `gpt-transcribe`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<String>>,

    /// Extra data to return
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<TranscriptionInclude>>,

    /// How the audio is cut into chunks; one block when left out
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunking_strategy: Option<AudioChunkingStrategy>,

    /// Names of up to 4 known speakers, matching `known_speaker_references`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known_speaker_names: Option<Vec<String>>,

    /// A 2 to 10 second sample of each known speaker, as a data URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known_speaker_references: Option<Vec<String>>,
}

/// Request for speech-to-text translation
#[derive(Debug, Clone, Ser, De)]
pub struct AudioTranslationRequest {
    /// The audio file to translate (file name for multipart upload)
    #[serde(skip_serializing)]
    pub file: String,

    /// The model to use for translation (e.g., "whisper-1")
    pub model: String,

    /// An optional text to guide the model's style or continue a previous audio segment
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,

    /// The format of the transcript output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<TranscriptionFormat>,

    /// The sampling temperature (0 to 1)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

impl AudioSpeechRequest {
    /// Create a new speech request
    pub fn new(model: impl Into<String>, input: impl Into<String>, voice: Voice) -> Self {
        Self {
            model: model.into(),
            input: input.into(),
            voice,
            response_format: None,
            speed: None,
            instructions: None,
            stream_format: None,
        }
    }

    /// Describe how to speak
    #[must_use]
    pub fn with_instructions(mut self, instructions: impl Into<String>) -> Self {
        self.instructions = Some(instructions.into());
        self
    }

    /// Set how streamed audio is framed
    #[must_use]
    pub const fn with_stream_format(mut self, format: SpeechStreamFormat) -> Self {
        self.stream_format = Some(format);
        self
    }

    /// Set the audio format
    #[must_use]
    pub fn with_format(mut self, format: AudioFormat) -> Self {
        self.response_format = Some(format);
        self
    }

    /// Set the speech speed (0.25 to 4.0)
    #[must_use]
    pub fn with_speed(mut self, speed: f32) -> Self {
        self.speed = Some(speed.clamp(0.25, 4.0));
        self
    }
}

impl AudioTranscriptionRequest {
    /// Create a new transcription request
    pub fn new(file: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            model: model.into(),
            language: None,
            prompt: None,
            response_format: None,
            temperature: None,
            timestamp_granularities: None,
            languages: None,
            keywords: None,
            include: None,
            chunking_strategy: None,
            known_speaker_names: None,
            known_speaker_references: None,
        }
    }

    /// Set the possible languages of the audio
    #[must_use]
    pub fn with_languages<S: Into<String>>(
        mut self,
        languages: impl IntoIterator<Item = S>,
    ) -> Self {
        self.languages = Some(languages.into_iter().map(Into::into).collect());
        self
    }

    /// Set words or phrases to listen for
    #[must_use]
    pub fn with_keywords<S: Into<String>>(mut self, keywords: impl IntoIterator<Item = S>) -> Self {
        self.keywords = Some(keywords.into_iter().map(Into::into).collect());
        self
    }

    /// Return token log probabilities
    #[must_use]
    pub fn with_logprobs(mut self) -> Self {
        self.include = Some(vec![TranscriptionInclude::Logprobs]);
        self
    }

    /// Set how the audio is cut into chunks
    #[must_use]
    pub const fn with_chunking_strategy(mut self, strategy: AudioChunkingStrategy) -> Self {
        self.chunking_strategy = Some(strategy);
        self
    }

    /// Add a known speaker with a 2 to 10 second sample as a data URL.
    ///
    /// [`FilePart::to_data_url`](crate::api::multipart::FilePart::to_data_url)
    /// makes one from a file.
    #[must_use]
    pub fn with_known_speaker(
        mut self,
        name: impl Into<String>,
        reference: impl Into<String>,
    ) -> Self {
        self.known_speaker_names
            .get_or_insert_default()
            .push(name.into());
        self.known_speaker_references
            .get_or_insert_default()
            .push(reference.into());
        self
    }

    /// Validate the request parameters
    pub fn validate(&self) -> Result<(), String> {
        if self.language.is_some() && self.languages.is_some() {
            return Err("set language or languages, not both".to_string());
        }
        let count = |speakers: &Option<Vec<String>>| speakers.as_ref().map_or(0, Vec::len);
        let speakers = count(&self.known_speaker_names);
        if speakers > 4 || speakers != count(&self.known_speaker_references) {
            return Err("up to 4 known speakers each need a name and a reference".to_string());
        }
        let verbose = self.response_format == Some(TranscriptionFormat::VerboseJson);
        if self.timestamp_granularities.is_some() && !verbose {
            return Err("timestamps need the verbose_json format".to_string());
        }
        Ok(())
    }

    /// Set the language of the audio
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Set a prompt to guide the transcription
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    /// Set the response format
    #[must_use]
    pub fn with_format(mut self, format: TranscriptionFormat) -> Self {
        self.response_format = Some(format);
        self
    }

    /// Set the temperature for transcription
    #[must_use]
    pub fn with_temperature(mut self, temperature: f32) -> Self {
        self.temperature = Some(temperature.clamp(0.0, 1.0));
        self
    }

    /// Ask for these timestamps, in the format they need unless another one is set
    fn with_timestamps(mut self, granularities: Vec<TimestampGranularity>) -> Self {
        self.timestamp_granularities = Some(granularities);
        self.response_format
            .get_or_insert(TranscriptionFormat::VerboseJson);
        self
    }

    /// Enable word-level timestamps, which need the `verbose_json` format. It is set too, unless
    /// you chose a format.
    #[must_use]
    pub fn with_word_timestamps(self) -> Self {
        self.with_timestamps(vec![TimestampGranularity::Word])
    }

    /// Enable segment-level timestamps, in the same format
    /// as [`with_word_timestamps`](Self::with_word_timestamps)
    #[must_use]
    pub fn with_segment_timestamps(self) -> Self {
        self.with_timestamps(vec![TimestampGranularity::Segment])
    }

    /// Enable both word and segment timestamps, in the same format
    /// as [`with_word_timestamps`](Self::with_word_timestamps)
    #[must_use]
    pub fn with_all_timestamps(self) -> Self {
        self.with_timestamps(vec![
            TimestampGranularity::Word,
            TimestampGranularity::Segment,
        ])
    }
}

impl AudioTranslationRequest {
    /// Create a new translation request
    pub fn new(file: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            model: model.into(),
            prompt: None,
            response_format: None,
            temperature: None,
        }
    }

    /// Set a prompt to guide the translation
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    /// Set the response format
    #[must_use]
    pub fn with_format(mut self, format: TranscriptionFormat) -> Self {
        self.response_format = Some(format);
        self
    }

    /// Set the temperature for translation
    #[must_use]
    pub fn with_temperature(mut self, temperature: f32) -> Self {
        self.temperature = Some(temperature.clamp(0.0, 1.0));
        self
    }
}
