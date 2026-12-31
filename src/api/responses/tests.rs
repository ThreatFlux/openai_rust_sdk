use super::*;

#[test]
fn test_responses_api_creation() {
    let api = ResponsesApi::new("test-key").unwrap();
    assert_eq!(api.http_client().api_key(), "test-key");
    assert_eq!(api.http_client().base_url(), "https://api.openai.com");
}

#[test]
fn test_responses_api_empty_key() {
    let result = ResponsesApi::new("");
    assert!(result.is_err());
}

#[test]
fn test_request_builders() {
    let request = ResponseRequest::new_text("gpt-4", "Hello world")
        .with_instructions("Be helpful")
        .with_temperature(0.7)
        .with_max_tokens(100);

    assert_eq!(request.model, "gpt-4");
    assert_eq!(request.instructions, Some("Be helpful".to_string()));
    assert_eq!(request.temperature, Some(0.7));
    assert_eq!(request.max_tokens, Some(100));
}

#[test]
fn test_message_builders() {
    let user_msg = Message::user("Hello");
    assert_eq!(user_msg.role, MessageRole::User);
    assert_eq!(user_msg.text_content(), "Hello");

    let assistant_msg = Message::assistant("Hi there");
    assert_eq!(assistant_msg.role, MessageRole::Assistant);
    assert_eq!(assistant_msg.text_content(), "Hi there");

    let developer_msg = Message::developer("System prompt");
    assert_eq!(developer_msg.role, MessageRole::Developer);
    assert_eq!(developer_msg.text_content(), "System prompt");
}

#[test]
#[allow(deprecated)] // Stored prompts are refused until the field is removed.
fn the_error_for_a_stored_prompt_names_no_other_client() {
    let api = ResponsesApi::new("test-key").unwrap();
    let error = |request| api.to_openai_format(&request).unwrap_err().to_string();
    let request = ResponseRequest::new_text("gpt-6-luna", "Hi");
    let prompt = error(request.clone().with_prompt_id("pmpt_123"));
    assert!(prompt.contains("instructions or input"), "{prompt}");
    assert!(!prompt.contains("OpenAIClient"), "{prompt}");
    let mut linked = request;
    linked.previous_response_id = Some("resp_1".to_string());
    let linked = error(linked);
    assert!(linked.contains("previous_response_id"), "{linked}");
    assert!(linked.contains("OpenAIClient::create_response"), "{linked}");
}
