//! Create a GPT-Live voice session for a browser.
//!
//! Your server runs this. The browser sends its SDP offer, which this example reads
//! from a file, and needs the printed SDP answer to connect.
//!
//! Usage: `OPENAI_API_KEY=... SDP_OFFER_FILE=offer.sdp cargo run --example live_demo`

use openai_rust_sdk::LiveApi;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::models::live::{
    LiveAudio, LiveAudioOutput, LiveDelegation, LiveResponsesDelegation, LiveResponsesSettings,
    LiveSessionConfig, LiveTool, LiveTransport, LiveTransportAnswer,
};

mod common;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_key = common::try_get_api_key()?;
    let offer_file = std::env::var("SDP_OFFER_FILE").map_err(|_| "set SDP_OFFER_FILE")?;

    // The Live model talks. Work that needs tools goes to a Responses model.
    let backend = LiveResponsesSettings::new("gpt-6.3-astra").with_tools(vec![LiveTool::WebSearch]);
    let session = LiveSessionConfig::new("gpt-live-1.2")
        .with_instructions("You are a friendly guide to the city. Keep answers short.")
        .with_audio(LiveAudio::new().with_output(LiveAudioOutput::new().with_voice("marin")))
        .with_delegation(LiveDelegation::Responses(Box::new(
            LiveResponsesDelegation::new(backend),
        )));
    let transport = LiveTransport::webrtc(std::fs::read_to_string(offer_file)?);

    let live = LiveApi::new(api_key)?;
    let created = live.create_session(&session, &transport).await?;
    eprintln!("Created session {}", created.session.id);
    let LiveTransportAnswer::Webrtc { sdp } = created.transport else {
        return Err("the API sent no SDP answer".into());
    };
    println!("{sdp}");
    Ok(())
}
