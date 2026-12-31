use anyhow::bail;
use futures::StreamExt;
use openai_rust_sdk::{
    client::OpenAIClient,
    models::{
        ResponsesApiServiceTier as ServiceTier,
        responses_v2::{CreateResponseRequest, ResponseStreamEvent},
    },
};
use std::io::Write;

mod common;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let api_key = std::env::var("OPENAI_API_KEY").expect("Set OPENAI_API_KEY environment variable");
    let client = OpenAIClient::new(api_key)?;

    // Basic response
    let request = CreateResponseRequest::new_text("gpt-6-luna", "List three Rust advantages")
        .with_service_tier(ServiceTier::Auto);
    let response = client.create_response_v2(&request).await?;
    let text = response.output_text();
    println!("Response: {text}");
    if !response.is_completed() || response.refusal().is_some() || text.trim().is_empty() {
        bail!("the answer was refused or isn't complete");
    }

    // Streaming response
    let mut stream = client.stream_response_v2(&request).await?;
    println!("\nStreaming response:");
    while let Some(event) = stream.next().await {
        // The error goes on a line of its own.
        let event = event.inspect_err(|_| println!())?;
        if let ResponseStreamEvent::OutputTextDelta { delta, .. } = &event {
            print!("{delta}");
            std::io::stdout().flush()?;
        }
        if let Some(answer) = common::stream_end(event) {
            println!();
            answer.map_err(anyhow::Error::msg)?;
            println!("[done]");
            return Ok(());
        }
    }
    println!();
    bail!("the stream ended before the answer did")
}
