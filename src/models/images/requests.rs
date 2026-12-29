//! # Image Request Types
//!
//! Request structures for the OpenAI Images API including image generation,
//! editing, and variation endpoints.

use super::options::ImageOptions;
use super::types::{ImageQuality, ImageResponseFormat, ImageSize, ImageStyle, InputFidelity};
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};

/// Request for generating images from text prompts
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ImageGenerationRequest {
    /// The model to use for image generation (e.g., "gpt-image-2.6-sunburst")
    pub model: String,

    /// A text description of the desired image(s)
    pub prompt: String,

    /// The number of images to generate (1-10)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,

    /// The quality of the image
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<ImageQuality>,

    /// How the retired DALL-E models return images; GPT image models always return base64 data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<ImageResponseFormat>,

    /// The size of the generated images
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<ImageSize>,

    /// The style of the generated images (retired dall-e-3 only)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<ImageStyle>,

    /// A unique identifier representing your end-user; prefer [`ImageOptions::safety_identifier`]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,

    /// Output options
    #[serde(flatten)]
    pub options: ImageOptions,
}

/// Request for editing uploaded images
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ImageEditRequest {
    /// The model to use for image editing (e.g., "gpt-image-2.6-sunburst")
    pub model: String,

    /// File name of the image whose data is passed on its own
    #[serde(skip_serializing, default)]
    pub image: String,

    /// File name of the mask whose data is passed on its own
    #[serde(skip_serializing, default)]
    pub mask: Option<String>,

    /// A text description of the desired image(s)
    pub prompt: String,

    /// The number of images to generate (1-10)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,

    /// The quality of the image
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<ImageQuality>,

    /// How the retired DALL-E models return images; GPT image models always return base64 data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<ImageResponseFormat>,

    /// The size of the generated images
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<ImageSize>,

    /// How closely to match the input images; leave out for GPT Image 2 and later
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_fidelity: Option<InputFidelity>,

    /// Edit state returned with the first input image, sent back unchanged to preserve details
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encrypted_edit_state: Option<String>,

    /// A unique identifier representing your end-user; prefer [`ImageOptions::safety_identifier`]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,

    /// Output options
    #[serde(flatten)]
    pub options: ImageOptions,
}

/// An input image by reference, for JSON edits
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub enum ImageReference {
    /// Full URL or base64 data URL
    #[serde(rename = "image_url")]
    Url(String),
    /// ID of an uploaded file
    #[serde(rename = "file_id")]
    FileId(String),
}

/// Request for editing images given by URL or file ID.
///
/// Sent as JSON, which GPT image models support. Start with [`new`](Self::new),
/// or with [`continue_from`](Self::continue_from) to go on from a stored edit.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct ImageReferenceEditRequest {
    /// The model to use; a new edit defaults to `gpt-image-2.6-sunburst`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,

    /// A text description of the desired edit
    pub prompt: String,

    /// Up to 16 images to edit
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<ImageReference>>,

    /// Request ID of the stored edit to continue
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_request_id: Option<String>,

    /// Whether to store this edit so that a later one can continue it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,

    /// Edit state returned with the first input image, sent back unchanged to preserve details
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encrypted_edit_state: Option<String>,

    /// PNG whose transparent areas mark what to edit in the first image
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mask: Option<ImageReference>,

    /// Transparent PNG drawn over the first image to guide the edit; excludes `mask`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markup: Option<ImageReference>,

    /// The number of images to generate (1-10)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,

    /// The quality of the image
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<ImageQuality>,

    /// The size of the generated images
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<ImageSize>,

    /// How closely to match the input images; leave out for GPT Image 2 and later
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_fidelity: Option<InputFidelity>,

    /// Output options
    #[serde(flatten)]
    pub options: ImageOptions,
}

/// Request for creating variations of images
#[derive(Debug, Clone, Ser, De)]
pub struct ImageVariationRequest {
    /// The model to use for creating variations (e.g., "dall-e-2")
    pub model: String,

    /// The image to create variations of (PNG only, up to 4MB, must be square)
    #[serde(skip_serializing)]
    pub image: String,

    /// The number of images to generate (1-10)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,

    /// How the retired DALL-E models return images; GPT image models always return base64 data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<ImageResponseFormat>,

    /// The size of the generated images
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<ImageSize>,

    /// A unique identifier representing your end-user; prefer [`ImageOptions::safety_identifier`]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::images::types::{ImageQuality, ImageResponseFormat, ImageSize, ImageStyle};

    #[test]
    fn test_image_generation_request_creation() {
        let req = ImageGenerationRequest::new("dall-e-3", "A beautiful sunset");
        assert_eq!(req.model, "dall-e-3");
        assert_eq!(req.prompt, "A beautiful sunset");
        assert_eq!(req.n, None);
    }

    #[test]
    fn test_image_edit_request_creation() {
        let req = ImageEditRequest::new("dall-e-2", "image.png", "Add a cat");
        assert_eq!(req.model, "dall-e-2");
        assert_eq!(req.image, "image.png");
        assert_eq!(req.prompt, "Add a cat");
        assert_eq!(req.mask, None);
    }

    #[test]
    fn test_image_variation_request_creation() {
        let req = ImageVariationRequest {
            model: "dall-e-2".to_string(),
            image: "image.png".to_string(),
            n: None,
            response_format: None,
            size: None,
            user: None,
        };
        assert_eq!(req.model, "dall-e-2");
        assert_eq!(req.image, "image.png");
        assert_eq!(req.n, None);
    }

    #[test]
    fn test_request_serialization() {
        let req = ImageGenerationRequest::new("dall-e-3", "A beautiful image")
            .with_quality(ImageQuality::Hd)
            .with_response_format(ImageResponseFormat::Url)
            .with_size(ImageSize::Size1024x1024)
            .with_style(ImageStyle::Natural);

        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"model\":\"dall-e-3\""));
        assert!(json.contains("\"prompt\":\"A beautiful image\""));
        assert!(json.contains("\"quality\":\"hd\""));
        assert!(json.contains("\"size\":\"1024x1024\""));
        assert!(json.contains("\"style\":\"natural\""));
        assert!(json.contains("\"response_format\":\"url\""));
    }
}
