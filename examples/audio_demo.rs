#![allow(clippy::pedantic, clippy::nursery)]
//! Transcribe an audio file with the current transcription model.
//!
//! ```bash
//! export OPENAI_API_KEY="your-api-key-here"
//! AUDIO_FILE=recording.mp3 AUDIO_LANGUAGE=en cargo run --example audio_demo
//! ```
//!
//! `AUDIO_LANGUAGE` is an optional ISO-639-1 language hint.

use openai_rust_sdk::{
    api::{audio::AudioApi, common::ApiClientConstructors},
    error::{OpenAIError, Result},
    models::audio::TranscriptionBuilder,
};

mod common;

#[tokio::main]
async fn main() -> Result<()> {
    let path = std::env::var("AUDIO_FILE")
        .map_err(|_| OpenAIError::invalid_request("set AUDIO_FILE to an audio file"))?;
    if !AudioApi::is_supported_format(&path) {
        return Err(OpenAIError::invalid_request(format!(
            "supported formats: {}",
            AudioApi::supported_input_formats().join(", ")
        )));
    }
    // The error of the request wouldn't say where the name comes from.
    std::fs::File::open(&path).map_err(|e| {
        let problem = format!("can't read the file that AUDIO_FILE names, {path}: {e}");
        OpenAIError::FileError(problem)
    })?;

    let mut request = TranscriptionBuilder::gpt_transcribe(path.as_str());
    if let Ok(language) = std::env::var("AUDIO_LANGUAGE") {
        request = request.language(language);
    }

    let api = AudioApi::new(common::try_get_api_key().map_err(OpenAIError::Authentication)?)?;
    let transcript = api.transcribe_file(&path, &request.build()).await?;
    println!("{}", transcript.text);
    Ok(())
}
