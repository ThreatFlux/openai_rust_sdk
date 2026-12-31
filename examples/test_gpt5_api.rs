#![allow(clippy::pedantic, clippy::nursery)]
//! Test GPT-5 API capabilities
//!
//! This example calls the `GPT5Api` helpers with GPT-6 models:
//! - Reasoning with different effort levels
//! - Text verbosity
//! - Multi-turn conversations

use openai_rust_sdk::{
    api::gpt5::GPT5Api,
    error::{OpenAIError, Result},
    models::{
        gpt5::{ReasoningEffort, Verbosity, models},
        responses::{Message, MessageContentInput, MessageRole, ResponseInput},
    },
};

mod common;

async fn demo_basic_request(gpt5_api: &GPT5Api) {
    println!("\n📝 Test 1: Basic GPT-5 Request (Minimal Reasoning)");
    println!("{}", "-".repeat(60));

    let basic_messages = vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text("What is 2+2? Answer in one word.".to_string()),
    }];

    match gpt5_api
        .create_minimal_response(models::GPT_6_2_SOL, ResponseInput::Messages(basic_messages))
        .await
    {
        Ok(response) => {
            common::print_outcome("Basic request", &response);
            println!("   Response: {}", common::answer(&response));
            println!("   Model: {}", response.model);
        }
        Err(e) => {
            common::print_failure("Basic request", &e);
            if e.to_string().contains("401") {
                println!("   Note: Invalid API key");
            } else if e.to_string().contains("model") {
                println!("   Note: Your project may not have access to this model");
            }
        }
    }
}

async fn demo_fast_response(gpt5_api: &GPT5Api) {
    println!("\n⚡ Test 2: Fast Response (Low Reasoning, Low Verbosity)");
    println!("{}", "-".repeat(60));

    let fast_messages = vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text(
            "Explain quantum computing in one sentence.".to_string(),
        ),
    }];

    match gpt5_api
        .create_fast_response(
            models::GPT_6_2_SOL,
            ResponseInput::Messages(fast_messages),
            Verbosity::Low,
        )
        .await
    {
        Ok(response) => {
            common::print_outcome("Fast response", &response);
            println!("   Response: {}", common::answer(&response));
        }
        Err(e) => {
            common::print_failure("Fast response", &e);
        }
    }
}

async fn demo_reasoning_levels(gpt5_api: &GPT5Api) {
    println!("\n🧠 Test 3: Different Reasoning Levels");
    println!("{}", "-".repeat(60));

    let reasoning_messages = vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text(
            "Solve this step by step: If a train travels 120 miles in 2 hours, what is its speed?"
                .to_string(),
        ),
    }];

    let reasoning_levels = vec![
        ("Low", ReasoningEffort::Low),
        ("Medium", ReasoningEffort::Medium),
        ("High", ReasoningEffort::High),
    ];

    for (level, effort) in reasoning_levels {
        println!("\n   Testing {level} reasoning effort:");

        match gpt5_api
            .create_reasoned_response(
                models::GPT_6_2_SOL,
                ResponseInput::Messages(reasoning_messages.clone()),
                effort,
                Verbosity::Medium,
            )
            .await
        {
            Ok(response) => {
                print!("   ");
                common::print_outcome(&format!("{level} reasoning"), &response);
                if let Some(usage) = &response.usage {
                    println!(
                        "      Tokens used: {}",
                        common::show_tokens(usage.total_tokens)
                    );
                }
                println!(
                    "      Response preview: {}",
                    common::answer_start(&response, 100)
                );
            }
            Err(e) => {
                print!("   ");
                common::print_failure(&format!("{level} reasoning"), &e);
            }
        }
    }
}

async fn demo_complex_reasoning(gpt5_api: &GPT5Api) {
    println!("\n🔬 Test 4: Complex Reasoning Task");
    println!("{}", "-".repeat(60));

    let complex_messages = vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text(
            "Design a distributed system for real-time collaborative document editing. \
             Consider consistency, latency, and conflict resolution."
                .to_string(),
        ),
    }];

    match gpt5_api
        .create_complex_response(
            ResponseInput::Messages(complex_messages),
            Some("Provide a detailed technical design with trade-offs analysis.".to_string()),
        )
        .await
    {
        Ok(response) => {
            common::print_outcome("Complex reasoning", &response);
            if let Some(usage) = &response.usage {
                println!(
                    "   Total tokens: {}",
                    common::show_tokens(usage.total_tokens)
                );
                println!("   Prompt tokens: {}", usage.prompt_tokens);
                println!("   Completion tokens: {}", usage.completion_tokens);
            }
            println!(
                "   Response preview:\n   {}",
                common::answer_start(&response, 200)
            );
        }
        Err(e) => {
            common::print_failure("Complex reasoning", &e);
        }
    }
}

async fn demo_coding_task(gpt5_api: &GPT5Api) {
    println!("\n💻 Test 5: Coding Task");
    println!("{}", "-".repeat(60));

    let coding_messages = vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text(
            "Write a Rust function to find the nth Fibonacci number using dynamic programming."
                .to_string(),
        ),
    }];

    match gpt5_api
        .create_coding_response(ResponseInput::Messages(coding_messages), Verbosity::High)
        .await
    {
        Ok(response) => {
            common::print_outcome("Coding response", &response);
            println!("   Generated code:\n{}", common::answer(&response));
        }
        Err(e) => {
            common::print_failure("Coding response", &e);
        }
    }
}

async fn demo_frontend_development(gpt5_api: &GPT5Api) {
    println!("\n🎨 Test 6: Frontend Development Task");
    println!("{}", "-".repeat(60));

    let frontend_messages = vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text(
            "Create a React component for a responsive navigation bar with dark mode toggle."
                .to_string(),
        ),
    }];

    match gpt5_api
        .create_frontend_response(ResponseInput::Messages(frontend_messages))
        .await
    {
        Ok(response) => {
            common::print_outcome("Frontend response", &response);
            println!(
                "   Generated component preview:\n{}",
                common::answer_start(&response, 300)
            );
        }
        Err(e) => {
            common::print_failure("Frontend response", &e);
        }
    }
}

async fn demo_conversation_continuation(gpt5_api: &GPT5Api) {
    print_conversation_header();

    let first_messages = create_logic_puzzle_messages();
    match execute_first_conversation_turn(gpt5_api, first_messages).await {
        Ok((response_id, first_response)) => {
            print_first_response_success(&first_response);
            execute_followup_conversation(gpt5_api, response_id).await;
        }
        Err(e) => {
            common::print_failure("First conversation turn", &e);
        }
    }
}

fn print_conversation_header() {
    println!("\n🔗 Test 7: Conversation Continuation");
    println!("{}", "-".repeat(60));
}

fn create_logic_puzzle_messages() -> Vec<Message> {
    vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text(
            "Let's solve a logic puzzle. There are 3 boxes: A, B, and C. \
             One contains gold, one contains silver, and one is empty. \
             Box A says 'The gold is not here'. Box B says 'The gold is not in C'. \
             Box C says 'The gold is in B'. Only one statement is true. Where is the gold?"
                .to_string(),
        ),
    }]
}

async fn execute_first_conversation_turn(
    gpt5_api: &GPT5Api,
    messages: Vec<Message>,
) -> std::result::Result<(String, openai_rust_sdk::models::responses::ResponseResult), OpenAIError>
{
    let response = gpt5_api
        .create_reasoned_response(
            models::GPT_6_2_SOL,
            ResponseInput::Messages(messages),
            ReasoningEffort::High,
            Verbosity::Medium,
        )
        .await?;

    let response_id = response.id.clone();
    let response_id = response_id.ok_or_else(|| OpenAIError::parsing("no response ID"))?;
    Ok((response_id, response))
}

fn print_first_response_success(response: &openai_rust_sdk::models::responses::ResponseResult) {
    common::print_outcome("First conversation turn", response);
    println!("   First response: {}", common::answer(response));
}

async fn execute_followup_conversation(gpt5_api: &GPT5Api, response_id: String) {
    let followup_messages = create_followup_messages();

    match gpt5_api
        .continue_conversation(
            models::GPT_6_2_SOL,
            ResponseInput::Messages(followup_messages),
            response_id,
            ReasoningEffort::Medium,
        )
        .await
    {
        Ok(followup_response) => {
            print_followup_response_success(&followup_response);
        }
        Err(e) => {
            common::print_failure("Conversation continuation", &e);
        }
    }
}

fn create_followup_messages() -> Vec<Message> {
    vec![Message {
        role: MessageRole::User,
        content: MessageContentInput::Text(
            "Great! Now, can you verify your answer by checking each possibility?".to_string(),
        ),
    }]
}

fn print_followup_response_success(response: &openai_rust_sdk::models::responses::ResponseResult) {
    common::print_outcome("Conversation continuation", response);
    println!(
        "   Followup response: {}",
        common::answer_start(response, 200)
    );
}

#[tokio::main]
async fn main() -> Result<()> {
    let api_key = common::get_api_key_or_default("test-key");

    println!("\n🚀 Testing GPT-5 API Capabilities\n");
    println!("{}", "=".repeat(60));

    let gpt5_api = GPT5Api::new(api_key)?;
    println!("✅ GPT-5 API initialized successfully");

    demo_basic_request(&gpt5_api).await;
    demo_fast_response(&gpt5_api).await;
    demo_reasoning_levels(&gpt5_api).await;
    demo_complex_reasoning(&gpt5_api).await;
    demo_coding_task(&gpt5_api).await;
    demo_frontend_development(&gpt5_api).await;
    demo_conversation_continuation(&gpt5_api).await;

    println!("\n{}", "=".repeat(60));
    match common::problems() {
        0 => println!("✅ GPT-5 API testing complete!"),
        problems => println!("⚠️ {problems} calls failed or gave no whole answer."),
    }
    println!("\nNote: A test fails if your project has no access to its model.");

    Ok(())
}
