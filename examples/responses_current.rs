//! Current Responses options, input counting, lossless streaming, and compaction.
//!
//! Running this example makes API calls. Set `OPENAI_API_KEY` and an explicit
//! `OPENAI_MODEL` supporting the selected compaction/cache options first.

use futures::StreamExt;
use openai_rust_sdk::models::responses_v2::{
    CompactResponseRequest, ContextManagement, CreateResponseRequest, PromptCacheRetention,
    ResponseCreateOptions, ResponseInput, ResponseStreamEvent,
};
use openai_rust_sdk::{OpenAIError, Result, from_env};

#[tokio::main]
async fn main() -> Result<()> {
    let model = std::env::var("OPENAI_MODEL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| OpenAIError::invalid_request("Set OPENAI_MODEL explicitly"))?;
    let client = from_env()?;
    let api = client.responses_v2();
    let request = CreateResponseRequest::new_text(&model, "Explain Rust ownership briefly.");
    let _count = api.count_input_tokens(&request).await?;
    let options = ResponseCreateOptions {
        context_management: Some(vec![ContextManagement::Compaction {
            compact_threshold: Some(12000),
        }]),
        prompt_cache_retention: Some(PromptCacheRetention::InMemory),
        ..Default::default()
    };
    let mut stream = api
        .stream_response_envelopes_with_options(&request, &options)
        .await?;
    let mut completed = false;
    while let Some(event) = stream.next().await {
        // Application handlers can also persist event.payload.
        completed |= is_completed(event?.event)?;
    }
    if !completed {
        return Err(OpenAIError::streaming(
            "the stream ended before the answer did",
        ));
    }
    let compacted = api
        .compact_context(&CompactResponseRequest::new(
            &model,
            ResponseInput::Text("Context to preserve for a later turn.".into()),
        ))
        .await?;
    // Replay the entire output, including the opaque compaction item.
    let _next_request = CreateResponseRequest {
        model,
        input: ResponseInput::Raw(serde_json::to_value(compacted.output)?),
        ..Default::default()
    };
    println!("Responses operations completed.");
    Ok(())
}

/// Whether this event ends a complete answer. An answer that failed or was cut off is an error.
fn is_completed(event: ResponseStreamEvent) -> Result<bool> {
    let problem = match event {
        ResponseStreamEvent::ResponseCompleted { .. } => return Ok(true),
        ResponseStreamEvent::ResponseIncomplete { response, .. } => {
            let reason = response.incomplete_reason();
            let reason = reason
                .as_ref()
                .map_or("unknown reason", |reason| reason.as_str());
            format!("the answer was cut off: {reason}")
        }
        ResponseStreamEvent::ResponseFailed { response, .. } => {
            let message = response.error.and_then(|error| error.message);
            format!("the response failed: {}", message.unwrap_or_default())
        }
        ResponseStreamEvent::StreamError { error, .. } => {
            format!("stream error: {}", error.message.unwrap_or_default())
        }
        _ => return Ok(false),
    };
    Err(OpenAIError::streaming(problem))
}
