//! Audio API test module

use openai_rust_sdk::{
    api::{audio::AudioApi, common::ApiClientConstructors},
    error::Result,
    models::audio::{AudioModels, AudioTranscriptionRequest},
};

/// Send one second of silence, which is enough to exercise the endpoint.
pub async fn run_audio_api_test(api_key: &str) -> Result<()> {
    println!("\n🔊 Audio API");
    println!("{}", "-".repeat(70));
    let api = AudioApi::new(api_key)?;
    let request = AudioTranscriptionRequest::new("silence.wav", AudioModels::GPT_TRANSCRIBE);

    match api.create_transcription(&request, silent_wav()).await {
        Ok(transcript) => println!("   ✅ Transcription successful: {:?}", transcript.text),
        Err(e) => crate::common::print_problem(format_args!("   ❌ Transcription failed: {e}")),
    }
    Ok(())
}

/// Build a one-second, 16 kHz, 16-bit mono WAV file.
fn silent_wav() -> Vec<u8> {
    const RATE: u32 = 16_000;
    const DATA_LEN: u32 = RATE * 2;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + DATA_LEN).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&DATA_LEN.to_le_bytes());
    wav.resize(wav.len() + DATA_LEN as usize, 0);
    wav
}
