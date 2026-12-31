use anyhow::bail;
use futures::StreamExt;
use openai_rust_sdk::{
    client::OpenAIClient,
    models::{
        ResponsesApiServiceTier as ServiceTier,
        responses_v2::{CreateResponseRequest, ResponseStreamEvent},
    },
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let api_key = std::env::var("OPENAI_API_KEY").expect("Set OPENAI_API_KEY environment variable");
    let client = OpenAIClient::new(api_key)?;

    // Basic response
    let request = CreateResponseRequest::new_text("gpt-6-luna", "List three Rust advantages")
        .with_service_tier(ServiceTier::Auto);
    let response = client.create_response_v2(&request).await?;
    println!("Response: {}", response.output_text());
    if !response.is_completed() || response.first_text().is_none() {
        bail!("the answer was refused or isn't complete");
    }

    // Streaming response
    let mut stream = client.stream_response_v2(&request).await?;
    println!("\nStreaming response:");
    while let Some(event) = stream.next().await {
        match event? {
            ResponseStreamEvent::OutputTextDelta { delta, .. } => print!("{delta}"),
            ResponseStreamEvent::RefusalDone { refusal, .. } => {
                bail!("the model refused: {refusal}")
            }
            ResponseStreamEvent::ResponseCompleted { .. } => {
                println!("\n[done]");
                return Ok(());
            }
            ResponseStreamEvent::ResponseIncomplete { response, .. } => {
                println!();
                let details = response.extra.get("incomplete_details");
                bail!("the answer was cut off: {details:?}");
            }
            ResponseStreamEvent::ResponseFailed { response, .. } => {
                bail!("the response failed: {:?}", response.error);
            }
            ResponseStreamEvent::StreamError { error, .. } => {
                bail!("stream error: {:?}", error.message);
            }
            _ => {}
        }
    }
    bail!("the stream ended before the answer did")
}
