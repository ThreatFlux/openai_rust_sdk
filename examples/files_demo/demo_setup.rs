//! Demo setup and initialization functions

use crate::files_demo::utilities::{DemoFiles, SAMPLE_BATCH_DATA, SAMPLE_DOCUMENT};
use openai_rust_sdk::api::{common::ApiClientConstructors, files::FilesApi};
use tokio::fs;

/// Initialize the Files API client and demo files tracker
pub fn initialize_demo() -> Result<(FilesApi, DemoFiles), Box<dyn std::error::Error>> {
    println!("🚀 OpenAI Files API Demo");
    println!("========================\n");

    // Get API key from environment
    let api_key = crate::common::try_get_api_key()?;

    // Initialize the Files API client
    let files_api = FilesApi::new(api_key)?;
    let demo_files = DemoFiles::new(tempfile::Builder::new().prefix("files_demo_").tempdir()?);

    println!("✅ Files API client initialized\n");
    Ok((files_api, demo_files))
}

/// Create sample files for demonstration
pub async fn create_sample_files(demo_files: &DemoFiles) -> Result<(), Box<dyn std::error::Error>> {
    // Create batch processing file
    let batch_name = "demo_batch_data.jsonl";
    fs::write(demo_files.path(batch_name), SAMPLE_BATCH_DATA).await?;
    println!("   ✅ Created batch processing file: {}", batch_name);

    // Create file search document
    let doc_name = "demo_document.md";
    fs::write(demo_files.path(doc_name), SAMPLE_DOCUMENT).await?;
    println!("   ✅ Created file search document: {}", doc_name);

    // Create a simple text file
    let text_name = "demo_text.txt";
    fs::write(demo_files.path(text_name), "This is a sample text file for demonstration purposes.\nIt contains multiple lines of text.\nUseful for testing file upload and retrieval.").await?;
    println!("   ✅ Created text file: {}", text_name);

    Ok(())
}

/// Print the summary of what was learned in the demo
pub fn print_demo_summary() {
    println!("\n🏁 Files API demo finished. Any step that failed is marked with ❌ above.");
    println!("\n📚 What you learned:");
    println!("   • How to upload files with different purposes");
    println!("   • How to list and filter files by purpose");
    println!("   • How to retrieve file metadata and content");
    println!("   • How to download and delete files");
    println!("   • How to perform bulk operations");
    println!("   • How to handle errors and validate files");
    crate::common::print_end("🚀 You're ready to integrate the Files API into your applications!");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_failed_setup_deletes_only_the_files_of_this_run() {
        let parent = tempfile::tempdir().unwrap();
        let yours = parent.path().join("demo_batch_data.jsonl");
        fs::write(&yours, "yours").await.unwrap();
        let demo_files = DemoFiles::new(tempfile::tempdir_in(parent.path()).unwrap());
        // The second file can't be written, because its name is taken by a directory.
        let taken = demo_files.path("demo_document.md");
        fs::create_dir(&taken).await.unwrap();

        assert!(create_sample_files(&demo_files).await.is_err());
        let first = demo_files.path("demo_batch_data.jsonl");
        assert_eq!(fs::read_to_string(&first).await.unwrap(), SAMPLE_BATCH_DATA);

        demo_files.delete_local();
        assert!(!first.exists());
        assert_eq!(fs::read_to_string(&yours).await.unwrap(), "yours");
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 1);
    }
}
