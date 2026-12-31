#![allow(clippy::pedantic, clippy::nursery)]
//! Test remaining untested APIs

use openai_rust_sdk::api::{
    audio::AudioApi, common::ApiClientConstructors, files::FilesApi, vector_stores::VectorStoresApi,
};

mod common;

async fn test_files_api(api_key: &str) {
    println!("\n📁 Testing Files API...");
    match FilesApi::new(api_key) {
        Ok(api) => match api.list_files(None).await {
            Ok(files) => println!(
                "✅ Files API works! Found {} files{}",
                files.data.len(),
                common::page_note(files.has_more)
            ),
            Err(e) => common::print_problem(format_args!("❌ Files API error: {e}")),
        },
        Err(e) => common::print_problem(format_args!("❌ Failed to create Files API: {e}")),
    }
}

async fn test_storage_apis(api_key: &str) {
    println!("\n🗄️ Testing Vector Stores API...");
    match VectorStoresApi::new(api_key) {
        Ok(api) => match api.list_vector_stores(None).await {
            Ok(stores) => println!(
                "✅ Vector Stores API works! Found {} stores{}",
                stores.data.len(),
                common::page_note(stores.has_more)
            ),
            Err(e) => common::print_problem(format_args!("❌ Vector Stores API error: {e}")),
        },
        Err(e) => common::print_problem(format_args!("❌ Failed to create Vector Stores API: {e}")),
    }
}

fn test_audio_api(api_key: &str) {
    println!("\n🎤 Testing Audio Transcription API...");
    match AudioApi::new(api_key) {
        Ok(_api) => println!("⚠️  Audio transcription requires an actual audio file to test"),
        Err(e) => common::print_problem(format_args!("❌ Failed to create Audio API: {e}")),
    }
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let api_key = common::get_api_key_or_default("test");

    println!("\n🧪 Testing Remaining OpenAI APIs\n");
    println!("{}", "=".repeat(50));

    test_files_api(&api_key).await;
    test_storage_apis(&api_key).await;
    test_audio_api(&api_key);

    println!("\n");
    println!("{}", "=".repeat(50));
    common::print_end("Test complete!");
    common::finish()
}
