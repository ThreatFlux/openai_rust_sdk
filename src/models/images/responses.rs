//! # Image Response Types
//!
//! Response structures for image generation endpoints including image data
//! and response utilities.

use super::types::{ImageBackground, ImageOutputFormat, ImageQuality, ImageSize};
use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};
use serde_json::{Map, Value};

/// Response from image generation endpoints
#[derive(Debug, Clone, Default, Ser, De)]
pub struct ImageResponse {
    /// The Unix timestamp when the images were created
    pub created: u64,

    /// The generated images
    #[serde(default)]
    pub data: Vec<ImageData>,

    /// Background of the images
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ImageBackground>,

    /// File format of the images
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<ImageOutputFormat>,

    /// Quality of the images
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<ImageQuality>,

    /// Size of the images
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<ImageSize>,

    /// Tokens used by the image model
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ImageUsage>,

    /// Tokens used by the model that wrote `svg` output
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub svg_usage: Option<SvgUsage>,

    /// Model that made the images, which can be a dated snapshot
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,

    /// Safety identifier that was applied
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,

    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Tokens used by an image model
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct ImageUsage {
    /// Image and text tokens in the input
    pub input_tokens: u64,
    /// Tokens in the output
    pub output_tokens: u64,
    /// Input and output tokens together
    pub total_tokens: u64,
    /// Input tokens by kind
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens_details: Option<ImageTokensDetails>,
    /// Output tokens by kind
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens_details: Option<ImageTokensDetails>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Image model tokens by kind
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct ImageTokensDetails {
    /// Text tokens
    #[serde(default)]
    pub text_tokens: u64,
    /// Image tokens
    #[serde(default)]
    pub image_tokens: u64,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Tokens used by the model that wrote `svg` output
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct SvgUsage {
    /// Model that wrote the SVG
    pub model: String,
    /// Tokens in the input
    pub input_tokens: u64,
    /// Tokens in the output
    pub output_tokens: u64,
    /// Input and output tokens together
    pub total_tokens: u64,
    /// Output tokens spent on reasoning
    #[serde(default)]
    pub reasoning_tokens: u64,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Decode base64 image data. Empty data is an error.
pub(super) fn decode_base64(data: &str) -> Result<Vec<u8>, String> {
    use base64::{Engine as _, engine::general_purpose};
    general_purpose::STANDARD
        .decode(data)
        .map_err(|e| format!("Failed to decode base64: {e}"))
        .and_then(|bytes| {
            if bytes.is_empty() {
                Err("The image is empty".to_string())
            } else {
                Ok(bytes)
            }
        })
}

/// Individual image data in the response
#[derive(Debug, Clone, Default, Ser, De)]
pub struct ImageData {
    /// The URL of the generated image (if `response_format` is url)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,

    /// The base64-encoded image data (if `response_format` is `b64_json`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub b64_json: Option<String>,

    /// The revised prompt used for generation (DALL-E 3 only)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revised_prompt: Option<String>,

    /// Edit state to send back with this image when editing it again
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_edit_state: Option<String>,
}

impl ImageData {
    /// Check if this image data contains a URL
    #[must_use]
    pub fn has_url(&self) -> bool {
        self.url.is_some()
    }

    /// Check if this image data contains base64 data
    #[must_use]
    pub fn has_b64_json(&self) -> bool {
        self.b64_json.is_some()
    }

    /// Get the image URL if available
    #[must_use]
    pub fn get_url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Get the base64 image data if available
    #[must_use]
    pub fn get_b64_json(&self) -> Option<&str> {
        self.b64_json.as_deref()
    }

    /// Get the revised prompt if available (DALL-E 3 only)
    #[must_use]
    pub fn get_revised_prompt(&self) -> Option<&str> {
        self.revised_prompt.as_deref()
    }

    /// Decode base64 image data to bytes
    pub fn decode_b64_json(&self) -> Result<Vec<u8>, String> {
        self.b64_json.as_deref().map_or_else(
            || Err("No base64 data available".to_string()),
            decode_base64,
        )
    }

    /// Save base64 image data to file
    pub async fn save_b64_to_file(&self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        let data = self.decode_b64_json()?;
        tokio::fs::write(path, data)
            .await
            .map_err(|e| format!("Failed to save file: {e}"))
    }
}

impl ImageResponse {
    /// Get the number of generated images
    #[must_use]
    pub fn count(&self) -> usize {
        self.data.len()
    }

    /// Check if any images have URLs
    #[must_use]
    pub fn has_urls(&self) -> bool {
        self.data.iter().any(ImageData::has_url)
    }

    /// Check if any images have base64 data
    #[must_use]
    pub fn has_b64_json(&self) -> bool {
        self.data.iter().any(ImageData::has_b64_json)
    }

    /// Get all image URLs
    #[must_use]
    pub fn get_urls(&self) -> Vec<&str> {
        self.data.iter().filter_map(|img| img.get_url()).collect()
    }

    /// Get the first image data
    #[must_use]
    pub fn first_image(&self) -> Option<&ImageData> {
        self.data.first()
    }

    /// Get all revised prompts (DALL-E 3 only)
    #[must_use]
    pub fn get_revised_prompts(&self) -> Vec<&str> {
        self.data
            .iter()
            .filter_map(|img| img.get_revised_prompt())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_image_data_methods() {
        let image_data = ImageData {
            url: Some("https://example.com/image.png".to_string()),
            revised_prompt: Some("A revised prompt".to_string()),
            ..ImageData::default()
        };

        assert!(image_data.has_url());
        assert!(!image_data.has_b64_json());
        assert_eq!(image_data.get_url(), Some("https://example.com/image.png"));
        assert_eq!(image_data.get_revised_prompt(), Some("A revised prompt"));
    }

    #[test]
    fn test_image_response_methods() {
        let response = ImageResponse {
            created: 1_234_567_890,
            data: vec![
                ImageData {
                    url: Some("https://example.com/image1.png".to_string()),
                    ..ImageData::default()
                },
                ImageData {
                    url: Some("https://example.com/image2.png".to_string()),
                    ..ImageData::default()
                },
            ],
            ..ImageResponse::default()
        };

        assert_eq!(response.count(), 2);
        assert!(response.has_urls());
        assert!(!response.has_b64_json());
        assert_eq!(response.get_urls().len(), 2);
        assert!(response.first_image().is_some());
    }

    #[test]
    fn test_response_deserialization() {
        let json = r#"{
            "created": 1234567890,
            "data": [
                {
                    "url": "https://example.com/image.png",
                    "revised_prompt": "A revised prompt"
                }
            ]
        }"#;

        let response: ImageResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.created, 1_234_567_890);
        assert_eq!(response.data.len(), 1);
        assert_eq!(
            response.data[0].url,
            Some("https://example.com/image.png".to_string())
        );
        assert_eq!(
            response.data[0].revised_prompt,
            Some("A revised prompt".to_string())
        );
    }
}
