//! Output options shared by image generation and edits

use super::types::{ImageBackground, ImageComplexity, ImageModeration, ImageOutputFormat};
use crate::models::gpt5::ReasoningEffort;
use crate::{De, Ser};
use serde::{self, Deserialize, Serialize};

/// Output options that image generation and edits share.
///
/// Which options apply depends on the model and the output format. The API
/// rejects combinations that a model does not support.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct ImageOptions {
    /// Background of the image; `transparent` needs `png` or `webp` output
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ImageBackground>,

    /// File format of the images
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<ImageOutputFormat>,

    /// Compression level (0 to 100) for `webp` and `jpeg` output
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_compression: Option<u32>,

    /// How strictly the content is filtered
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderation: Option<ImageModeration>,

    /// Number of partial images (0 to 3) to send while streaming
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial_images: Option<u32>,

    /// Computation spent on planning the image
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complexity: Option<ImageComplexity>,

    /// Number of frames (2 to 16) of `gif` output
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_count: Option<u32>,

    /// Delay between the frames of `gif` output, in milliseconds
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_duration_ms: Option<u32>,

    /// Author model settings for `svg` output
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub svg: Option<SvgOptions>,

    /// Stable, hashed identifier of the end user, which replaces `user`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
}

impl ImageOptions {
    /// Start with the API's defaults
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the background
    #[must_use]
    pub fn with_background(mut self, background: ImageBackground) -> Self {
        self.background = Some(background);
        self
    }

    /// Set the file format of the images
    #[must_use]
    pub fn with_output_format(mut self, format: ImageOutputFormat) -> Self {
        self.output_format = Some(format);
        self
    }

    /// Set the compression level (0 to 100) for `webp` and `jpeg` output
    #[must_use]
    pub const fn with_output_compression(mut self, level: u32) -> Self {
        self.output_compression = Some(level);
        self
    }

    /// Set how strictly the content is filtered
    #[must_use]
    pub const fn with_moderation(mut self, moderation: ImageModeration) -> Self {
        self.moderation = Some(moderation);
        self
    }

    /// Set the number of partial images (0 to 3) to send while streaming
    #[must_use]
    pub const fn with_partial_images(mut self, count: u32) -> Self {
        self.partial_images = Some(count);
        self
    }

    /// Set the computation spent on planning the image
    #[must_use]
    pub const fn with_complexity(mut self, complexity: ImageComplexity) -> Self {
        self.complexity = Some(complexity);
        self
    }

    /// Set the frame count (2 to 16) and delay in milliseconds of `gif` output
    #[must_use]
    pub const fn with_frames(mut self, count: u32, duration_ms: u32) -> Self {
        self.frame_count = Some(count);
        self.frame_duration_ms = Some(duration_ms);
        self
    }

    /// Set the author model for `svg` output
    #[must_use]
    pub fn with_svg(mut self, svg: SvgOptions) -> Self {
        self.svg = Some(svg);
        self
    }

    /// Set the stable, hashed identifier of the end user
    #[must_use]
    pub fn with_safety_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.safety_identifier = Some(identifier.into());
        self
    }

    /// Check the documented ranges
    pub(super) fn validate(&self) -> Result<(), String> {
        let ranges = [
            ("output_compression", self.output_compression, 0, 100),
            ("partial_images", self.partial_images, 0, 3),
            ("frame_count", self.frame_count, 2, 16),
        ];
        for (name, value, min, max) in ranges {
            if value.is_some_and(|value| !(min..=max).contains(&value)) {
                return Err(format!("{name} must be between {min} and {max}"));
            }
        }
        Ok(())
    }
}

/// Settings of the model that writes `svg` output
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct SvgOptions {
    /// Model that writes the SVG
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Reasoning settings of that model
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<SvgReasoning>,
}

/// Reasoning settings of the model that writes `svg` output
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[non_exhaustive]
pub struct SvgReasoning {
    /// Reasoning effort
    pub effort: ReasoningEffort,
}

impl SvgOptions {
    /// Let a model write the SVG
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            model: Some(model.into()),
            reasoning: None,
        }
    }

    /// Set how much effort the model spends on reasoning
    #[must_use]
    pub const fn with_effort(mut self, effort: ReasoningEffort) -> Self {
        self.reasoning = Some(SvgReasoning { effort });
        self
    }
}
