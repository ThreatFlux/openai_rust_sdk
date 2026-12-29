//! # Image Types
//!
//! Type definitions for image quality, formats, sizes, styles, and model constants.

use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};

/// Image quality levels
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ImageQuality {
    /// Let the model choose
    Auto,
    /// Low quality, the fastest
    Low,
    /// Medium quality
    Medium,
    /// High quality
    High,
    /// Extra-high quality (GPT Image 2.5 and 2.6)
    Xhigh,
    /// Highest quality (GPT Image 2.5 and 2.6)
    Max,
    /// Standard quality of the retired DALL-E 3 model; sent as `medium` to GPT image models
    Standard,
    /// High definition quality of the retired DALL-E 3 model; sent as `high` to GPT image models
    Hd,
    /// A level this crate has no variant for
    #[serde(untagged)]
    Other(String),
}

/// Image response formats
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImageResponseFormat {
    /// Return image URLs that expire after 1 hour
    Url,
    /// Return base64-encoded image data
    B64Json,
}

/// Image sizes for image generation and editing
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageSize {
    /// Let the model choose
    #[serde(rename = "auto")]
    Auto,
    /// 1536x1024 pixels (landscape)
    #[serde(rename = "1536x1024")]
    Size1536x1024,
    /// 1024x1536 pixels (portrait)
    #[serde(rename = "1024x1536")]
    Size1024x1536,
    /// 256x256 pixels (retired dall-e-2 only)
    #[serde(rename = "256x256")]
    Size256x256,
    /// 512x512 pixels (retired dall-e-2 only)
    #[serde(rename = "512x512")]
    Size512x512,
    /// 1024x1024 pixels
    #[serde(rename = "1024x1024")]
    Size1024x1024,
    /// 1792x1024 pixels
    #[serde(rename = "1792x1024")]
    Size1792x1024,
    /// 1024x1792 pixels
    #[serde(rename = "1024x1792")]
    Size1024x1792,
    /// Any other `WIDTHxHEIGHT` size; see [`ImageSize::custom`]
    #[serde(untagged)]
    Custom(String),
}

impl ImageSize {
    /// A custom size in pixels, which the Sunburst and Flare models support.
    ///
    /// Both edges must be multiples of 16 and at most 3840, with an aspect
    /// ratio between 1:3 and 3:1 and 655,360 to 8,294,400 pixels in total.
    /// Requests are checked against these limits before they are sent.
    #[must_use]
    pub fn custom(width: u32, height: u32) -> Self {
        Self::Custom(format!("{width}x{height}"))
    }

    /// Width and height in pixels, or `None` for `auto` and unreadable sizes
    #[must_use]
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        match self {
            Self::Auto => None,
            Self::Size256x256 => Some((256, 256)),
            Self::Size512x512 => Some((512, 512)),
            Self::Size1024x1024 => Some((1024, 1024)),
            Self::Size1536x1024 => Some((1536, 1024)),
            Self::Size1024x1536 => Some((1024, 1536)),
            Self::Size1792x1024 => Some((1792, 1024)),
            Self::Size1024x1792 => Some((1024, 1792)),
            Self::Custom(size) => {
                let (width, height) = size.split_once('x')?;
                Some((width.parse().ok()?, height.parse().ok()?))
            }
        }
    }
}

/// Background of generated images
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ImageBackground {
    /// Let the model choose
    Auto,
    /// Transparent; needs `png` or `webp` output
    Transparent,
    /// Opaque
    Opaque,
    /// A value this crate has no variant for
    #[serde(untagged)]
    Other(String),
}

/// File formats of generated images
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ImageOutputFormat {
    /// PNG
    Png,
    /// WebP
    Webp,
    /// JPEG
    Jpeg,
    /// Animated GIF; needs preview access
    Gif,
    /// SVG; needs a supported model and project access
    Svg,
    /// A format this crate has no variant for
    #[serde(untagged)]
    Other(String),
}

/// How strictly generated images are filtered
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ImageModeration {
    /// Standard filtering
    Auto,
    /// Less restrictive filtering
    Low,
}

/// Computation spent on planning an image, apart from its rendering quality
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ImageComplexity {
    /// Little planning
    Low,
    /// Moderate planning
    Medium,
    /// Thorough planning
    High,
}

/// How closely an edit matches the style and features of its input images.
///
/// Leave it out for GPT Image 2 and later.
#[derive(Debug, Clone, Copy, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum InputFidelity {
    /// Close match
    High,
    /// Loose match
    Low,
}

/// Image generation styles
#[derive(Debug, Clone, Ser, De, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImageStyle {
    /// More vivid and dramatic images
    Vivid,
    /// More natural and less hyper-real images
    Natural,
}

/// Common image models
pub struct ImageModels;

impl ImageModels {
    /// GPT Image 2.6 Sunburst - best for fine detail
    pub const GPT_IMAGE_2_6_SUNBURST: &'static str = "gpt-image-2.6-sunburst";

    /// GPT Image 2.6 Flare - best for quick iterations
    pub const GPT_IMAGE_2_6_FLARE: &'static str = "gpt-image-2.6-flare";

    /// GPT Image 2.5 Sunburst
    pub const GPT_IMAGE_2_5_SUNBURST: &'static str = "gpt-image-2.5-sunburst";

    /// GPT Image 2.5 Flare
    pub const GPT_IMAGE_2_5_FLARE: &'static str = "gpt-image-2.5-flare";

    /// DALL-E 3 model
    #[deprecated(
        since = "4.0.0",
        note = "shut down on 2026-05-12; use GPT_IMAGE_2_6_SUNBURST or GPT_IMAGE_2_6_FLARE"
    )]
    pub const DALL_E_3: &'static str = "dall-e-3";

    /// DALL-E 2 model
    #[deprecated(
        since = "4.0.0",
        note = "shut down on 2026-05-12; use GPT_IMAGE_2_6_SUNBURST or GPT_IMAGE_2_6_FLARE"
    )]
    pub const DALL_E_2: &'static str = "dall-e-2";

    /// Whether a model is one of the GPT image models.
    ///
    /// These always return base64 image data and reject the `response_format`
    /// and `style` parameters of the retired DALL-E models.
    #[must_use]
    pub fn is_gpt_image(model: &str) -> bool {
        model.starts_with("gpt-image") || model.starts_with("chatgpt-image")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_image_size_serialization() {
        assert_eq!(
            serde_json::to_string(&ImageSize::Size256x256).unwrap(),
            "\"256x256\""
        );
        assert_eq!(
            serde_json::to_string(&ImageSize::Size512x512).unwrap(),
            "\"512x512\""
        );
        assert_eq!(
            serde_json::to_string(&ImageSize::Size1024x1024).unwrap(),
            "\"1024x1024\""
        );
        assert_eq!(
            serde_json::to_string(&ImageSize::Size1792x1024).unwrap(),
            "\"1792x1024\""
        );
        assert_eq!(
            serde_json::to_string(&ImageSize::Size1024x1792).unwrap(),
            "\"1024x1792\""
        );
    }

    #[test]
    fn test_image_quality_serialization() {
        assert_eq!(
            serde_json::to_string(&ImageQuality::Standard).unwrap(),
            "\"standard\""
        );
        assert_eq!(serde_json::to_string(&ImageQuality::Hd).unwrap(), "\"hd\"");
        assert_eq!(
            serde_json::to_string(&ImageQuality::Xhigh).unwrap(),
            "\"xhigh\""
        );
    }

    #[test]
    fn unknown_values_are_kept() {
        let size: ImageSize = serde_json::from_str("\"1536x864\"").unwrap();
        assert_eq!(size, ImageSize::custom(1536, 864));
        assert_eq!(size.dimensions(), Some((1536, 864)));
        assert_eq!(serde_json::to_string(&size).unwrap(), "\"1536x864\"");
        let quality: ImageQuality = serde_json::from_str("\"ultra\"").unwrap();
        assert_eq!(quality, ImageQuality::Other("ultra".to_string()));
    }

    #[test]
    fn test_image_style_serialization() {
        assert_eq!(
            serde_json::to_string(&ImageStyle::Vivid).unwrap(),
            "\"vivid\""
        );
        assert_eq!(
            serde_json::to_string(&ImageStyle::Natural).unwrap(),
            "\"natural\""
        );
    }

    #[test]
    fn test_response_format_serialization() {
        assert_eq!(
            serde_json::to_string(&ImageResponseFormat::Url).unwrap(),
            "\"url\""
        );
        assert_eq!(
            serde_json::to_string(&ImageResponseFormat::B64Json).unwrap(),
            "\"b64_json\""
        );
    }
}
