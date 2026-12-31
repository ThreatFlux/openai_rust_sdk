//! Events of streamed image generations and edits

use super::responses::{ImageUsage, decode_base64};
use super::types::{ImageBackground, ImageOutputFormat, ImageQuality, ImageSize};
use crate::models::shapes::Unmodeled;
use crate::models::typed_events::typed_events;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};
use serde_json::{Map, Value};

typed_events! {
    /// One event of a streamed image generation or edit
    ImageStreamEvent {
        /// A partial image of a generation
        GenerationPartialImage(ImagePartialEvent) = "image_generation.partial_image",
        /// The final image of a generation
        GenerationCompleted(ImageCompletedEvent) = "image_generation.completed",
        /// A partial image of an edit
        EditPartialImage(ImagePartialEvent) = "image_edit.partial_image",
        /// The final image of an edit
        EditCompleted(ImageCompletedEvent) = "image_edit.completed",
    }
}

/// A partial image sent while the final one is being made
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ImagePartialEvent {
    /// Base64-encoded image
    pub b64_json: String,
    /// Position of this partial image, from 0
    pub partial_image_index: u32,
    /// Unix timestamp of the event
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    /// Requested size
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<ImageSize>,
    /// Requested quality
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<ImageQuality>,
    /// Requested background
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ImageBackground>,
    /// Requested file format
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<ImageOutputFormat>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// The final image of a stream
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct ImageCompletedEvent {
    /// Base64-encoded image
    pub b64_json: String,
    /// Unix timestamp of the event
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    /// Size of the image
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<ImageSize>,
    /// Quality of the image
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<ImageQuality>,
    /// Background of the image
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ImageBackground>,
    /// File format of the image
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<ImageOutputFormat>,
    /// Tokens used
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ImageUsage>,
    /// Model that made the image, which can be a dated snapshot
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Safety identifier that was applied
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// Fields this crate doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl ImagePartialEvent {
    /// Decode the image bytes
    pub fn image_bytes(&self) -> Result<Vec<u8>, String> {
        decode_base64(&self.b64_json)
    }
}

impl ImageCompletedEvent {
    /// Decode the image bytes
    pub fn image_bytes(&self) -> Result<Vec<u8>, String> {
        decode_base64(&self.b64_json)
    }
}
