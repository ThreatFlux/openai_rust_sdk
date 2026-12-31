//! # `OpenAI` Batch Job Generator
//!
//! This module provides functionality to generate `OpenAI` Batch API jobs
//! for automated YARA rule creation and testing.
//!
//! ## Features
//!
//! - **Batch Job Creation**: Generate properly formatted batch API requests
//! - **Test Suite Templates**: Pre-defined prompt sets for different use cases
//! - **JSONL Output**: Correctly formatted output for `OpenAI` Batch API
//! - **Configurable Models**: Support for different `OpenAI` models
//!
//! ## Example
//!
//! ```
//! use openai_rust_sdk::testing::BatchJobGenerator;
//! use std::path::Path;
//!
//! let generator = BatchJobGenerator::with_model("gpt-5.6-luna")?;
//! generator.generate_test_suite(
//!     Path::new("batch_jobs.jsonl"),
//!     "comprehensive"
//! )?;
//! # Ok::<(), anyhow::Error>(())
//! ```

use anyhow::Result;
use serde::{Deserialize as De, Serialize as Ser};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::testing::prompts::PromptsRegistry;

/// Model used when the legacy constructor receives none.
const DEFAULT_MODEL: &str = "gpt-6-luna";

/// Whether a model rejects `max_tokens` and sampling controls.
///
/// This module is also compiled into the command-line binary, so it cannot use
/// the library's model helpers.
fn is_reasoning_model(model: &str) -> bool {
    let model = model.trim_start();
    let model = model.strip_prefix("ft:").unwrap_or(model);
    ["gpt-5", "gpt-6", "o1", "o3", "o4"]
        .iter()
        .any(|prefix| model.starts_with(prefix))
}

/// A single batch job request for the `OpenAI` Batch API
#[derive(Debug, Clone, Ser, De)]
pub struct BatchJobRequest {
    /// Custom identifier for tracking this specific request
    pub custom_id: String,
    /// HTTP method (typically "POST")
    pub method: String,
    /// API endpoint URL
    pub url: String,
    /// Request body containing the chat completion parameters
    pub body: BatchJobBody,
}

/// Body of a batch job request containing chat completion parameters
#[derive(Debug, Clone, Ser, De)]
pub struct BatchJobBody {
    /// `OpenAI` model to use.
    pub model: String,
    /// Chat messages including system and user prompts
    pub messages: Vec<ChatMessage>,
    /// Maximum tokens to generate in the response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// Sampling temperature (0.0-2.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
}

/// A single chat message in the conversation
#[derive(Debug, Clone, Ser, De)]
pub struct ChatMessage {
    /// Role of the message sender ("system", "user", "assistant")
    pub role: String,
    /// Content of the message
    pub content: String,
}

/// Generator for `OpenAI` Batch API jobs focused on YARA rule creation
///
/// The generator creates properly formatted batch job files that can be
/// submitted to `OpenAI`'s Batch API for automated YARA rule generation.
#[allow(dead_code)]
pub struct BatchJobGenerator {
    /// System prompt used for all generated jobs
    system_prompt: String,
    /// `OpenAI` model to use for generation
    model: String,
}

impl BatchJobGenerator {
    /// Creates a batch job generator with an explicitly selected model.
    ///
    /// Blank model IDs are rejected so generated JSONL cannot silently contain
    /// an unusable model value.
    ///
    /// # Errors
    ///
    /// Returns an error when `model` is empty or contains only whitespace.
    ///
    /// # Example
    ///
    /// ```
    /// use openai_rust_sdk::testing::BatchJobGenerator;
    ///
    /// let generator = BatchJobGenerator::with_model("gpt-5.6-luna")?;
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    #[allow(dead_code)]
    pub fn with_model(model: impl Into<String>) -> Result<Self> {
        let model = model.into();
        let model = model.trim();

        if model.is_empty() {
            anyhow::bail!("model must be a non-empty model ID");
        }

        Ok(Self::build(model.to_owned()))
    }

    /// Creates a batch job generator using the legacy optional-model API.
    ///
    /// # Arguments
    ///
    /// * `model` - Optional `OpenAI` model name. Passing `None` selects
    ///   `gpt-6-luna`, because the historical `gpt-4` fallback shut down on
    ///   2026-10-23. New code should call [`Self::with_model`] and select a
    ///   model explicitly.
    ///
    /// # Example
    ///
    /// ```
    /// use openai_rust_sdk::testing::BatchJobGenerator;
    ///
    /// // Legacy behavior retained for existing callers.
    /// let generator = BatchJobGenerator::new(None);
    ///
    /// // Prefer an explicit model in new code.
    /// let generator = BatchJobGenerator::with_model("gpt-5.6-luna")?;
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    #[must_use]
    #[allow(dead_code)]
    pub fn new(model: Option<String>) -> Self {
        Self::build(model.unwrap_or_else(|| DEFAULT_MODEL.to_owned()))
    }

    /// Builds the generator after model selection has been resolved.
    fn build(model: String) -> Self {
        let system_prompt = "You are an expert YARA rule developer. Create syntactically correct YARA rules. Return only the YARA rule code.";

        Self {
            system_prompt: system_prompt.to_owned(),
            model,
        }
    }

    /// Generates a batch job file for a specific test suite
    ///
    /// Creates a JSONL file containing batch job requests for the specified
    /// test suite. Each line in the output file represents a single batch job
    /// request that can be submitted to `OpenAI`'s Batch API.
    ///
    /// # Arguments
    ///
    /// * `output_path` - Path where the batch job file will be written
    /// * `suite_name` - Name of the test suite ("basic", "malware", "comprehensive")
    ///
    /// # Available Test Suites
    ///
    /// - `"basic"`: Simple rules for testing basic functionality
    /// - `"malware"`: Advanced rules for malware detection
    /// - `"comprehensive"`: Complete set including all rule types
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` on success or an error if file writing fails
    ///
    /// # Example
    ///
    /// ```
    /// use openai_rust_sdk::testing::BatchJobGenerator;
    /// use std::path::Path;
    ///
    /// let generator = BatchJobGenerator::with_model("gpt-5.6-luna")?;
    /// generator.generate_test_suite(
    ///     Path::new("comprehensive_batch.jsonl"),
    ///     "comprehensive"
    /// )?;
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    #[allow(dead_code)]
    pub fn generate_test_suite(&self, output_path: &Path, suite_name: &str) -> Result<()> {
        let prompts = Self::get_test_suite_prompts(suite_name)?;
        let requests = self.create_batch_requests(suite_name, &prompts);
        Self::write_requests_to_file(output_path, requests)
    }

    /// Gets the prompts for a specific test suite using the prompts registry
    fn get_test_suite_prompts(suite_name: &str) -> Result<Vec<&'static str>> {
        PromptsRegistry::get_prompts(suite_name)
            .map(<[&str]>::to_vec)
            .ok_or_else(|| anyhow::anyhow!("Unknown test suite: {suite_name}"))
    }

    /// Creates batch job requests from prompts
    fn create_batch_requests(&self, suite_name: &str, prompts: &[&str]) -> Vec<BatchJobRequest> {
        prompts
            .iter()
            .enumerate()
            .map(|(i, prompt)| self.create_single_request(suite_name, i + 1, prompt))
            .collect()
    }

    /// Creates a single batch job request
    fn create_single_request(
        &self,
        suite_name: &str,
        index: usize,
        prompt: &str,
    ) -> BatchJobRequest {
        // Reasoning models reject `max_tokens` and sampling controls.
        let (max_tokens, temperature) = if is_reasoning_model(&self.model) {
            (None, None)
        } else {
            (Some(1000), Some(0.3))
        };
        BatchJobRequest {
            custom_id: format!("{suite_name}_{index:03}"),
            method: "POST".to_string(),
            url: "/v1/chat/completions".to_string(),
            body: BatchJobBody {
                model: self.model.clone(),
                messages: vec![
                    ChatMessage {
                        role: "system".to_string(),
                        content: self.system_prompt.clone(),
                    },
                    ChatMessage {
                        role: "user".to_string(),
                        content: prompt.to_string(),
                    },
                ],
                max_tokens,
                temperature,
            },
        }
    }

    /// Writes batch job requests to a JSONL file
    fn write_requests_to_file(output_path: &Path, requests: Vec<BatchJobRequest>) -> Result<()> {
        let file = File::create(output_path)?;
        let mut writer = BufWriter::new(file);

        for request in requests {
            let json_line = serde_json::to_string(&request)?;
            writeln!(writer, "{json_line}")?;
        }

        writer.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use tempfile::NamedTempFile;

    /// Helper function to create a test generator and temp file
    fn setup_test() -> (BatchJobGenerator, NamedTempFile) {
        let generator = BatchJobGenerator::new(None);
        let temp_file = NamedTempFile::new().unwrap();
        (generator, temp_file)
    }

    /// Helper function to generate and read test suite
    fn generate_and_read(suite_type: &str) -> String {
        let (generator, temp_file) = setup_test();
        let path = temp_file.path();
        generator.generate_test_suite(path, suite_type).unwrap();
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn test_generator_creation_default_model() {
        let generator = BatchJobGenerator::new(None);
        assert_eq!(generator.model, "gpt-6-luna");
        assert_ne!(generator.system_prompt.len(), 0);
    }

    #[test]
    fn fine_tuned_reasoning_models_are_known() {
        assert!(is_reasoning_model("ft:gpt-5-mini:acme::1"));
        assert!(!is_reasoning_model("ft:gpt-4.1:acme::1"));
    }

    #[test]
    fn test_generator_creation_custom_model() {
        let custom_model = "gpt-3.5-turbo".to_string();
        let generator = BatchJobGenerator::new(Some(custom_model.clone()));
        assert_eq!(generator.model, custom_model);
    }

    #[test]
    fn test_generator_creation_with_explicit_model() {
        let generator = BatchJobGenerator::with_model(" gpt-5.6-luna ").unwrap();
        assert_eq!(generator.model, "gpt-5.6-luna");
    }

    #[test]
    fn test_generator_rejects_blank_explicit_model() {
        let result = BatchJobGenerator::with_model("  ");
        assert!(result.is_err());
    }

    #[test]
    fn test_generate_basic_test_suite() {
        let generator = BatchJobGenerator::new(None);
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path();

        let result = generator.generate_test_suite(path, "basic");
        assert!(result.is_ok());

        // Read the generated file
        let content = std::fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = content.lines().collect();

        // Should have 3 basic test requests
        assert_eq!(lines.len(), 3);

        // Each line should be valid JSON
        for line in lines {
            let request: BatchJobRequest = serde_json::from_str(line).unwrap();
            assert_eq!(request.method, "POST");
            assert_eq!(request.url, "/v1/chat/completions");
            assert_eq!(request.body.model, "gpt-6-luna");
            assert!(!line.contains("max_tokens"));
            assert!(!line.contains("temperature"));
            assert!(request.custom_id.starts_with("basic_"));
        }
    }

    #[test]
    fn test_generate_malware_test_suite() {
        let generator = BatchJobGenerator::new(Some("gpt-3.5-turbo".to_string()));
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path();

        let result = generator.generate_test_suite(path, "malware");
        assert!(result.is_ok());

        let content = std::fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = content.lines().collect();

        // Should have 3 malware test requests
        assert_eq!(lines.len(), 3);

        for line in lines {
            let request: BatchJobRequest = serde_json::from_str(line).unwrap();
            assert_eq!(request.body.model, "gpt-3.5-turbo");
            assert_eq!(request.body.max_tokens, Some(1000));
            assert!(request.custom_id.starts_with("malware_"));
        }
    }

    #[test]
    fn test_generate_comprehensive_test_suite() {
        let generator = BatchJobGenerator::new(None);
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path();

        let result = generator.generate_test_suite(path, "comprehensive");
        assert!(result.is_ok());

        let content = std::fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = content.lines().collect();

        // Should have 10 comprehensive test requests
        assert_eq!(lines.len(), 10);

        for (i, line) in lines.iter().enumerate() {
            let request: BatchJobRequest = serde_json::from_str(line).unwrap();
            assert_eq!(request.custom_id, format!("comprehensive_{:03}", i + 1));
        }
    }

    #[test]
    fn test_invalid_test_suite() {
        let generator = BatchJobGenerator::new(None);
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path();

        let result = generator.generate_test_suite(path, "invalid_suite");
        assert!(result.is_err());
    }

    #[test]
    fn test_batch_job_request_structure() {
        let content = generate_and_read("basic");
        let first_line = content.lines().next().unwrap();
        let request: BatchJobRequest = serde_json::from_str(first_line).unwrap();

        // Verify structure
        assert_eq!(request.method, "POST");
        assert_eq!(request.url, "/v1/chat/completions");
        assert_eq!(request.body.messages.len(), 2);

        // Check system message
        assert_eq!(request.body.messages[0].role, "system");
        assert_ne!(request.body.messages[0].content.len(), 0);

        // Check user message
        assert_eq!(request.body.messages[1].role, "user");
        assert_ne!(request.body.messages[1].content.len(), 0);

        // The default is a reasoning model, which rejects both parameters
        assert!(request.body.max_tokens.is_none());
        assert!(request.body.temperature.is_none());
    }

    #[test]
    fn test_custom_id_formatting() {
        let content = generate_and_read("basic");
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let request: BatchJobRequest = serde_json::from_str(line).unwrap();
            let expected_id = format!("basic_{:03}", i + 1);
            assert_eq!(request.custom_id, expected_id);
        }
    }

    #[test]
    fn test_serialization_format() {
        let content = generate_and_read("basic");

        // Each line should be valid JSON
        for line in content.lines() {
            assert_ne!(line.len(), 0);
            let _: serde_json::Value = serde_json::from_str(line).unwrap();
        }

        // File should end with newline
        assert!(content.ends_with('\n'));
    }

    #[test]
    fn test_system_prompt_content() {
        let generator = BatchJobGenerator::new(None);
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path();

        generator.generate_test_suite(path, "basic").unwrap();

        let content = std::fs::read_to_string(path).unwrap();
        let first_line = content.lines().next().unwrap();
        let request: BatchJobRequest = serde_json::from_str(first_line).unwrap();

        let system_message = &request.body.messages[0];
        assert_eq!(system_message.role, "system");
        assert!(system_message.content.contains("YARA"));
        assert!(system_message.content.contains("expert"));
    }

    #[test]
    fn test_batch_job_structures_serialization() {
        // Test individual structure serialization
        let message = ChatMessage {
            role: "user".to_string(),
            content: "test content".to_string(),
        };
        let json = serde_json::to_string(&message).unwrap();
        assert!(json.contains("user"));
        assert!(json.contains("test content"));

        let body = BatchJobBody {
            model: "gpt-4".to_string(),
            messages: vec![message],
            max_tokens: Some(500),
            temperature: Some(0.5),
        };
        let json = serde_json::to_string(&body).unwrap();
        assert!(json.contains("gpt-4"));
        assert!(json.contains("500"));

        let request = BatchJobRequest {
            custom_id: "test_001".to_string(),
            method: "POST".to_string(),
            url: "/v1/chat/completions".to_string(),
            body,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("test_001"));
        assert!(json.contains("POST"));
    }

    #[test]
    fn test_different_suite_prompts() {
        let generator = BatchJobGenerator::new(None);

        // Test that different suites have different prompts
        let basic_file = NamedTempFile::new().unwrap();
        let malware_file = NamedTempFile::new().unwrap();

        generator
            .generate_test_suite(basic_file.path(), "basic")
            .unwrap();
        generator
            .generate_test_suite(malware_file.path(), "malware")
            .unwrap();

        let basic_content = std::fs::read_to_string(basic_file.path()).unwrap();
        let malware_content = std::fs::read_to_string(malware_file.path()).unwrap();

        // Should have different content
        assert_ne!(basic_content, malware_content);

        // Parse first request from each
        let basic_request: BatchJobRequest =
            serde_json::from_str(basic_content.lines().next().unwrap()).unwrap();
        let malware_request: BatchJobRequest =
            serde_json::from_str(malware_content.lines().next().unwrap()).unwrap();

        // User messages should be different
        assert_ne!(
            basic_request.body.messages[1].content,
            malware_request.body.messages[1].content
        );
    }

    #[test]
    fn test_file_creation_error_handling() {
        let generator = BatchJobGenerator::new(None);

        // Try to write to an invalid path (should fail)
        let invalid_path = std::path::Path::new("/invalid/path/that/does/not/exist.jsonl");
        let result = generator.generate_test_suite(invalid_path, "basic");
        assert!(result.is_err());
    }
}
