use openai_rust_sdk::{from_env, models::CreateResponseRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = from_env()?;
    let model = std::env::var("OPENAI_MODEL")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .ok_or("OPENAI_MODEL must be set to a non-empty model ID")?;

    let request = CreateResponseRequest::new_text(
        model,
        "Explain Rust's ownership model in one concise sentence.",
    );
    let response = client.create_response_v2(&request).await?;

    let text = response.output_text();
    println!("{text}");
    if let Some(refusal) = response.refusal() {
        return Err(format!("the model refused: {refusal}").into());
    }
    if response.is_completed() && response.has_partial_message() {
        return Err("the answer was cut off".into());
    }
    if !response.is_completed() {
        let reason = response.incomplete_reason();
        let reason = reason.map(|reason| reason.as_str().to_owned());
        let error = response.error.and_then(|error| error.message);
        let reason = reason.or(error);
        let reason = reason.as_deref().unwrap_or("no reason given");
        return Err(format!("the answer is {:?}: {reason}", response.status).into());
    }
    if text.trim().is_empty() {
        return Err("the answer has no text".into());
    }
    Ok(())
}
