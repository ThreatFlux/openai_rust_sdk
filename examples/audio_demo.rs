#![allow(clippy::pedantic, clippy::nursery)]
//! Transcribe an audio file with the current transcription model.
//!
//! ```bash
//! export OPENAI_API_KEY="your-api-key-here"
//! cargo run --example audio_demo -- recording.mp3 en
//! ```
//!
//! The second argument is an optional ISO-639-1 language hint.

use openai_rust_sdk::{
    api::{audio::AudioApi, common::ApiClientConstructors},
    error::{OpenAIError, Result},
    models::audio::TranscriptionBuilder,
};

mod common;

#[tokio::main]
async fn main() -> Result<()> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments
        .next()
        .ok_or_else(|| OpenAIError::invalid_request("pass the path of an audio file"))?;
    if !AudioApi::is_supported_format(&path) {
        return Err(OpenAIError::invalid_request(format!(
            "supported formats: {}",
            AudioApi::supported_input_formats().join(", ")
        )));
    }

    let mut request = TranscriptionBuilder::gpt_transcribe(path.as_str());
    if let Some(language) = arguments.next() {
        request = request.language(language);
    }

    let api = AudioApi::new(common::get_api_key())?;
    let transcript = api.transcribe_file(&path, &request.build()).await?;
    println!("{}", transcript.text);
    Ok(())
}
