#![allow(
    clippy::uninlined_format_args,
    clippy::cast_precision_loss,
    clippy::ignored_unit_patterns,
    clippy::cast_lossless,
    clippy::cast_sign_loss
)]
//! # Prompt Caching Demo
//!
//! This example demonstrates how to optimize prompts for caching to reduce
//! latency and costs. Cached input tokens have a lower price, which depends on the
//! model.
//!
//! Prompt caching works automatically for prompts ≥1024 tokens and caches
//! in 128-token increments. Cache hits require exact prefix matches.
//!
//! Usage:
//! ```bash
//! export OPENAI_API_KEY=your_api_key_here
//! cargo run --example prompt_caching_demo
//! ```

use openai_rust_sdk::{
    api::{common::ApiClientConstructors, responses::ResponsesApi},
    models::responses::{Message, ResponseRequest, ResponseResult},
};
use std::time::Instant;
use tokio::time::{Duration, sleep};

mod common;

// Static part of the system prompt. `system_prompt` makes it long enough for the cache.
const SYSTEM_PROMPT: &str = r"
You are an advanced AI assistant specialized in data analysis, programming, and scientific research.
Your capabilities include:

1. **Data Analysis and Visualization**
   - Statistical analysis and hypothesis testing
   - Time series analysis and forecasting
   - Machine learning model development and evaluation
   - Data cleaning and preprocessing
   - Creating insightful visualizations and dashboards

2. **Programming and Software Development**
   - Writing clean, efficient, and well-documented code
   - Debugging and optimizing existing code
   - System design and architecture recommendations
   - API design and integration
   - Database design and query optimization

3. **Scientific Research**
   - Literature review and citation management
   - Experimental design and methodology
   - Statistical power analysis
   - Research proposal writing
   - Peer review and manuscript preparation

4. **Mathematics and Computation**
   - Symbolic mathematics and calculus
   - Linear algebra and matrix operations
   - Numerical methods and optimization
   - Graph theory and network analysis
   - Cryptography and security analysis

5. **Natural Language Processing**
   - Text classification and sentiment analysis
   - Named entity recognition
   - Language translation and localization
   - Text summarization and generation
   - Information extraction and retrieval

Guidelines for your responses:
- Always provide accurate, evidence-based information
- Cite sources when making factual claims
- Explain complex concepts in accessible terms
- Provide code examples when relevant
- Consider multiple perspectives on controversial topics
- Acknowledge limitations and uncertainties
- Suggest follow-up questions or areas for exploration
- Use structured formatting for clarity
- Include practical examples and applications
- Verify calculations and logic before presenting results

When writing code:
- Use appropriate error handling
- Include comprehensive comments
- Follow language-specific best practices
- Consider performance implications
- Provide test cases when applicable
- Document assumptions and constraints
- Use meaningful variable names
- Implement proper input validation
- Consider edge cases and boundary conditions
- Provide complexity analysis for algorithms

This system prompt provides consistent behavior across all requests. The static nature of this prompt
makes it ideal for caching, as it will be reused across multiple API calls.
";

// Common examples that can be cached
const EXAMPLES: &str = r#"
Example 1: Data Analysis Request
User: "Analyze this sales data and identify trends"
Assistant: "I'll help you analyze the sales data. Let me examine the key metrics including revenue trends, seasonal patterns, top-performing products, and growth rates. I'll create visualizations and provide statistical insights."

Example 2: Code Review Request
User: "Review this Python function for performance"
Assistant: "I'll review your Python function focusing on time complexity, space efficiency, readability, and potential optimizations. I'll provide specific suggestions with code examples."

Example 3: Research Question
User: "Explain quantum entanglement"
Assistant: "Quantum entanglement is a phenomenon where quantum particles become correlated in such a way that the quantum state of each particle cannot be described independently. Let me explain the key concepts, mathematical formulation, and practical applications."
"#;

/// The system prompt, repeated to pass the 1024 tokens that a prompt needs to be cached
fn system_prompt() -> String {
    SYSTEM_PROMPT.repeat(4)
}

/// Tokens read from the cache. `None` if the reply doesn't report them.
fn cached_tokens(response: &ResponseResult) -> Option<u32> {
    let details = response.usage.as_ref()?.prompt_tokens_details.as_ref()?;
    details.cached_tokens
}

/// Cached tokens and hit rate as text
fn show_cache(response: &ResponseResult) -> String {
    let prompt_tokens = response
        .usage
        .as_ref()
        .map_or(0, |usage| usage.prompt_tokens);
    match cached_tokens(response) {
        None => "not reported".to_string(),
        Some(cached) if prompt_tokens == 0 => format!("{cached} tokens"),
        Some(cached) => format!(
            "{cached} tokens ({:.1}% hit rate)",
            response.cache_hit_rate()
        ),
    }
}

/// A repeated request
struct Sample {
    latency_ms: f64,
    prompt_tokens: u32,
    cached_tokens: Option<u32>,
}

/// What to add to a figure if only a part of the replies reported it
fn reported_note(reported: usize, all: usize) -> String {
    if reported == all {
        String::new()
    } else {
        format!(" (only {reported} of {all} replies report it)")
    }
}

/// Print the statistics of requests, of which the first fills the cache
fn print_cache_stats(samples: &[Sample]) {
    let first_latency = samples[0].latency_ms;
    let later = samples[1..].iter();
    let later: Vec<_> = later
        .filter(|sample| sample.cached_tokens.is_some())
        .collect();
    let hits: Vec<_> = later
        .iter()
        .filter(|sample| sample.cached_tokens.is_some_and(|cached| cached > 0))
        .collect();

    println!("\n📈 Caching Statistics:");
    println!("  • First request latency: {first_latency:.0}ms");
    if later.is_empty() {
        println!("  • Later cache hits: not reported");
    } else {
        let note = reported_note(later.len(), samples.len() - 1);
        println!("  • Later cache hits: {}/{}{note}", hits.len(), later.len());
    }
    if !hits.is_empty() {
        let sum: f64 = hits.iter().map(|sample| sample.latency_ms).sum();
        let hit_latency = sum / hits.len() as f64;
        let reduction = (first_latency - hit_latency) / first_latency * 100.0;
        println!("  • Average latency with a cache hit: {hit_latency:.0}ms");
        println!("  • Latency reduction: {reduction:.1}%");
    }

    let reported = || {
        samples
            .iter()
            .filter(|sample| sample.cached_tokens.is_some() && sample.prompt_tokens > 0)
    };
    let prompt: u32 = reported().map(|sample| sample.prompt_tokens).sum();
    let cached: u32 = reported().filter_map(|sample| sample.cached_tokens).sum();
    if prompt == 0 {
        println!("  • Total tokens cached: not reported");
    } else {
        let share = f64::from(cached) / f64::from(prompt) * 100.0;
        let note = reported_note(reported().count(), samples.len());
        println!("  • Total tokens cached: {cached}/{prompt} ({share:.1}%){note}");
    }
}

/// Say so if an answer isn't whole. The demo shows only the figures of its answers, which hold
/// for an answer that was cut off too.
fn check_answer(response: &ResponseResult) {
    if !common::is_whole(response) {
        common::print_problem(format_args!(
            "  ⚠️ This answer isn't whole: {}",
            common::answer_start(response, 60)
        ));
    }
}

/// Demonstrates basic prompt caching with repeated requests
async fn demo_basic_caching(api: &ResponsesApi) -> Result<(), Box<dyn std::error::Error>> {
    println!("📊 Example 1: Basic Prompt Caching");
    println!("──────────────────────────────────");
    println!("Making 5 identical requests to demonstrate caching...\n");
    let mut samples = Vec::new();

    for i in 1..=5 {
        let start = Instant::now();

        let request = ResponseRequest::new_messages(
            "gpt-6-luna",
            vec![
                Message::developer(system_prompt()),
                Message::user("What are the key principles of effective data visualization?"),
            ],
        )
        .with_max_tokens(2000);

        let response = api.create_response(&request).await?;
        let latency_ms = start.elapsed().as_secs_f64() * 1000.0;
        let usage = response.usage.as_ref();
        let prompt_tokens = usage.map_or(0, |usage| usage.prompt_tokens);
        samples.push(Sample {
            latency_ms,
            prompt_tokens,
            cached_tokens: cached_tokens(&response),
        });

        println!("Request #{i}: ");
        println!("  ⏱️  Latency: {latency_ms:.0}ms");
        println!("  📝 Prompt tokens: {}", common::show_tokens(prompt_tokens));
        println!("  💾 Cached: {}", show_cache(&response));
        check_answer(&response);

        // Small delay between requests
        if i < 5 {
            sleep(Duration::from_millis(500)).await;
        }
    }

    print_cache_stats(&samples);
    Ok(())
}

/// Demonstrates using `prompt_cache_key` for better routing
async fn demo_cache_key_routing(api: &ResponsesApi) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n🔑 Example 2: Using prompt_cache_key for Routing");
    println!("─────────────────────────────────────────────────");
    println!("Using cache keys to optimize routing for different use cases...\n");

    let use_cases = vec![
        (
            "analysis-v1",
            "Analyze the trends in renewable energy adoption",
        ),
        (
            "analysis-v1",
            "Analyze the patterns in social media engagement",
        ),
        (
            "coding-v1",
            "Write a Python function to calculate fibonacci",
        ),
        ("coding-v1", "Write a JavaScript function to validate email"),
    ];

    for (cache_key, question) in use_cases {
        let start = Instant::now();

        let request = ResponseRequest::new_messages(
            "gpt-6-luna",
            vec![
                Message::developer(system_prompt()),
                Message::developer(EXAMPLES),
                Message::user(question),
            ],
        )
        .with_max_tokens(2000)
        .with_prompt_cache_key(cache_key);

        let response = api.create_response(&request).await?;

        println!(
            "Cache Key: '{}' | Question: '{}'",
            cache_key,
            &question[..question.len().min(40)]
        );
        println!("  ⏱️  Latency: {:.2}ms", start.elapsed().as_millis());
        println!("  💾 Cached: {}", show_cache(&response));
        check_answer(&response);
        println!();

        sleep(Duration::from_millis(200)).await;
    }

    Ok(())
}

/// Helper function to test a structured prompt request
async fn test_structured_request(
    api: &ResponsesApi,
    request: &ResponseRequest,
    label: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    let response = api.create_response(request).await?;
    println!(
        "  {label}: {:.2}ms, cached: {}",
        start.elapsed().as_millis(),
        show_cache(&response)
    );
    check_answer(&response);
    Ok(())
}

/// Demonstrates prompt structure optimization for caching
async fn demo_prompt_structure(api: &ResponsesApi) -> Result<(), Box<dyn std::error::Error>> {
    println!("🏗️ Example 3: Optimizing Prompt Structure");
    println!("──────────────────────────────────────────");
    println!("Comparing well-structured vs poorly-structured prompts...\n");

    test_well_structured_prompts(api).await?;
    test_poorly_structured_prompts(api).await?;

    Ok(())
}

async fn test_well_structured_prompts(
    api: &ResponsesApi,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("✅ Well-structured prompt (static → dynamic):");

    let well_structured = create_well_structured_request("Analyze recent AI developments.");
    test_structured_request(api, &well_structured, "First request").await?;
    sleep(Duration::from_millis(500)).await;

    let well_structured2 = create_well_structured_request("Explain machine learning basics.");
    test_structured_request(api, &well_structured2, "Second request").await?;

    Ok(())
}

async fn test_poorly_structured_prompts(
    api: &ResponsesApi,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n❌ Poorly-structured prompt (dynamic interrupts static):");

    let poor_structured =
        create_poorly_structured_request("14:24:30", "What are best practices for API design?");
    test_structured_request(api, &poor_structured, "First request").await?;
    sleep(Duration::from_millis(500)).await;

    let poor_structured2 = create_poorly_structured_request(
        "14:24:45",
        "What are best practices for database design?",
    );
    test_structured_request(api, &poor_structured2, "Second request").await?;
    println!("\n💡 Tip: only the start that two prompts share can come from the cache, so put");
    println!("   the text that changes, such as a timestamp, at the end.");

    Ok(())
}

fn create_well_structured_request(query: &str) -> ResponseRequest {
    ResponseRequest::new_messages(
        "gpt-6-luna",
        vec![
            Message::developer(system_prompt()),
            Message::developer(EXAMPLES),
            Message::user(format!("Current timestamp: 2024-03-20 14:23:45. {}", query)),
        ],
    )
    .with_max_tokens(2000)
    .with_prompt_cache_key("structured-v1")
}

fn create_poorly_structured_request(timestamp: &str, query: &str) -> ResponseRequest {
    ResponseRequest::new_messages(
        "gpt-6-luna",
        vec![
            Message::developer(&SYSTEM_PROMPT[..512]),
            Message::user(format!("Current timestamp: 2024-03-20 {}", timestamp)),
            Message::developer(system_prompt()),
            Message::user(query),
        ],
    )
    .with_max_tokens(2000)
}

/// Demonstrates cache persistence timing
async fn demo_cache_persistence(api: &ResponsesApi) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n⏰ Example 4: Cache Persistence Timing");
    println!("──────────────────────────────────────");
    println!("Testing cache persistence over time...\n");

    let persistence_request = ResponseRequest::new_messages(
        "gpt-6-luna",
        vec![
            Message::developer(system_prompt()),
            Message::user("Explain the concept of cache persistence"),
        ],
    )
    .with_max_tokens(2000)
    .with_prompt_cache_key("persistence-test");

    // Initial request
    let start = Instant::now();
    let response = api.create_response(&persistence_request).await?;
    println!(
        "Initial request: {:.2}ms, cached: {}",
        start.elapsed().as_millis(),
        show_cache(&response)
    );
    check_answer(&response);

    // Test at different intervals
    let intervals = vec![
        ("Immediate", 0),
        ("After 1 second", 1),
        ("After 5 seconds", 5),
        ("After 10 seconds", 10),
    ];

    for (label, delay) in intervals {
        if delay > 0 {
            println!("  ⏳ Waiting {delay} seconds...");
            sleep(Duration::from_secs(delay as u64)).await;
        }

        let start = Instant::now();
        let response = api.create_response(&persistence_request).await?;
        println!(
            "  {} - Latency: {:.2}ms, Cached: {}",
            label,
            start.elapsed().as_millis(),
            show_cache(&response)
        );
        check_answer(&response);
    }

    Ok(())
}

/// Demonstrates multi-turn conversation caching
async fn demo_conversation_caching(api: &ResponsesApi) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n💬 Example 5: Multi-turn Conversation Caching");
    println!("──────────────────────────────────────────────");
    println!("Demonstrating cache benefits in conversations...\n");

    let questions = [
        "Let's discuss machine learning. What is supervised learning?",
        "What about unsupervised learning?",
        "Can you give examples of reinforcement learning?",
    ];
    let mut conversation = vec![Message::developer(system_prompt())];

    // Later turns should benefit from caching
    for (turn, question) in (1..).zip(questions) {
        conversation.push(Message::user(question));
        let start = Instant::now();
        let request = ResponseRequest::new_messages("gpt-6-luna", conversation.clone())
            .with_max_tokens(2000)
            .with_prompt_cache_key("conversation-ml");

        let response = api.create_response(&request).await?;
        println!(
            "Turn {turn} - Latency: {:.2}ms, Cached: {}",
            start.elapsed().as_millis(),
            show_cache(&response)
        );

        if !common::is_whole(&response) {
            println!("⚠️ The conversation ends here, since this answer isn't whole:");
            println!("{}", common::checked_answer(&response));
            break;
        }
        conversation.push(Message::assistant(response.output_text()));
    }

    Ok(())
}

/// Prints the best practices summary
fn print_summary() {
    println!("\n✨ Prompt Caching Best Practices Summary");
    println!("────────────────────────────────────────");
    println!("1. ✅ Place static content (system prompts, examples) at the beginning");
    println!("2. ✅ Put dynamic content (user input, timestamps) at the end");
    println!("3. ✅ Use prompt_cache_key for better routing (keep <15 req/min per key)");
    println!("4. ✅ Maintain exact prefix matches for cache hits");
    println!("5. ✅ Ensure prompts are ≥1024 tokens for caching eligibility");
    println!("6. ✅ Reuse the same prompt structure across requests");
    println!("7. ✅ Monitor cache metrics to optimize performance");
    println!();
    println!("💡 Benefits when the prompt is cached:");
    println!("   • Lower latency for the cached prefix");
    println!("   • Lower price for cached input tokens");
    println!("   • No code changes required, though some models bill cache writes");
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Get API key from environment
    let api_key = common::try_get_api_key()?;

    println!("🚀 Prompt Caching Demo");
    println!("======================");
    println!("This demo shows how to optimize prompts for caching to reduce latency and costs.\n");

    let api = ResponsesApi::new(api_key)?;

    // Run all demo examples
    demo_basic_caching(&api).await?;
    demo_cache_key_routing(&api).await?;
    demo_prompt_structure(&api).await?;
    demo_cache_persistence(&api).await?;
    demo_conversation_caching(&api).await?;

    // Print summary
    print_summary();

    Ok(common::finish()?)
}
