//! Common utilities for example applications
//!
//! This module provides shared utilities used across multiple example applications
//! to reduce code duplication and improve maintainability.

use openai_rust_sdk::Timestamp;
use std::env;

/// The key in the environment, unless it's blank
fn api_key() -> Option<String> {
    env::var("OPENAI_API_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty())
}

/// Get the OpenAI API key from the environment variable
///
/// # Returns
///
/// Returns the API key from the `OPENAI_API_KEY` environment variable
///
/// # Panics
///
/// Panics if the `OPENAI_API_KEY` environment variable is not set or is empty
///
/// # Example
///
/// ```rust
/// use common::get_api_key;
///
/// let api_key = get_api_key();
/// println!("API key loaded successfully");
/// ```
#[allow(dead_code)]
pub fn get_api_key() -> String {
    api_key().expect(
        "OPENAI_API_KEY environment variable must be set. \
        Please set it with: export OPENAI_API_KEY=your_api_key_here",
    )
}

/// Get the OpenAI API key from the environment variable with a custom error message
///
/// # Arguments
///
/// * `error_message` - Custom error message to display if the API key is not found
///
/// # Returns
///
/// Returns the API key from the `OPENAI_API_KEY` environment variable
///
/// # Panics
///
/// Panics if the `OPENAI_API_KEY` environment variable is not set or is empty,
/// displaying the custom error message
#[allow(dead_code)]
pub fn get_api_key_with_message(error_message: &str) -> String {
    api_key().expect(error_message)
}

/// Try to get the OpenAI API key from the environment variable
///
/// # Returns
///
/// Returns `Ok(api_key)` if the environment variable is set, or `Err(error_message)`
/// if it's not set or is empty
///
/// # Example
///
/// ```rust
/// use common::try_get_api_key;
///
/// match try_get_api_key() {
///     Ok(api_key) => println!("API key loaded: {}", api_key.len()),
///     Err(e) => {
///         eprintln!("Error: {}", e);
///         std::process::exit(1);
///     }
/// }
/// ```
#[allow(dead_code)]
pub fn try_get_api_key() -> Result<String, String> {
    api_key().ok_or_else(|| {
        "OPENAI_API_KEY environment variable not set. \
        Please set it with: export OPENAI_API_KEY=your_api_key_here"
            .to_string()
    })
}

/// Get the OpenAI API key or return a default value for testing
///
/// This function is useful for examples that might run in testing environments
/// where a real API key is not available.
///
/// # Arguments
///
/// * `default_key` - Default API key to use if the environment variable is not set
///
/// # Returns
///
/// Returns the API key from the environment variable, or the default key if not set
#[allow(dead_code)]
pub fn get_api_key_or_default(default_key: &str) -> String {
    api_key().unwrap_or_else(|| default_key.to_string())
}

/// A size in bytes, which a reply may leave out
#[allow(dead_code)]
pub fn show_bytes(bytes: Option<u64>) -> String {
    bytes.map_or_else(
        || "not reported".to_string(),
        |bytes| format!("{bytes} bytes"),
    )
}

/// Any other value that a reply may leave out
#[allow(dead_code)]
pub fn show<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "not reported".to_string(), |value| value.to_string())
}

/// A Unix time, which a reply may leave out
#[allow(dead_code)]
pub fn show_time(timestamp: Option<u64>) -> String {
    let Some(timestamp) = timestamp else {
        return "not reported".to_string();
    };
    i64::try_from(timestamp)
        .ok()
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
        .map_or_else(
            || format!("Unix time {timestamp}"),
            |time| time.strftime("%Y-%m-%d %H:%M:%S UTC").to_string(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn missing_values_are_not_shown_as_zero() {
        assert_eq!(show_bytes(None), "not reported");
        assert_eq!(show_bytes(Some(0)), "0 bytes");
        assert_eq!(show(None::<u32>), "not reported");
        assert_eq!(show(Some(0)), "0");
        assert_eq!(show_time(None), "not reported");
        assert_eq!(show_time(Some(0)), "1970-01-01 00:00:00 UTC");
        assert_eq!(show_time(Some(1_798_700_000)), "2026-12-31 06:53:20 UTC");
        assert_eq!(show_time(Some(u64::MAX)), format!("Unix time {}", u64::MAX));
    }

    #[test]
    fn test_get_api_key_or_default() {
        let _lock = ENV_LOCK.lock().unwrap();
        // Remove the env var if it exists for this test
        let original = env::var("OPENAI_API_KEY").ok();
        // These tests run in isolation and restore the process environment below.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment setup
        unsafe { env::remove_var("OPENAI_API_KEY") };

        let result = get_api_key_or_default("test-key");
        assert_eq!(result, "test-key");

        // Restore original value if it existed
        if let Some(original_key) = original {
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
            unsafe { env::set_var("OPENAI_API_KEY", original_key) };
        }
    }

    #[test]
    fn test_try_get_api_key_with_key() {
        let _lock = ENV_LOCK.lock().unwrap();
        let original = env::var("OPENAI_API_KEY").ok();
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment setup
        unsafe { env::set_var("OPENAI_API_KEY", "test-key") };
        let result = try_get_api_key();
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "test-key");
        match original {
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
            Some(original_key) => unsafe { env::set_var("OPENAI_API_KEY", original_key) },
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage -- test-only serialized environment restoration
            None => unsafe { env::remove_var("OPENAI_API_KEY") },
        }
    }
}
