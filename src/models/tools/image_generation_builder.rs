//! Builder for the image generation tool

use super::{ImageGenerationAction, ImageGenerationConfig, InputImageMask, SvgAuthor};
use crate::models::images::{
    ImageBackground, ImageComplexity, ImageModeration, ImageOutputFormat, InputFidelity,
};
use crate::models::wire::tool_builder;

tool_builder! {
    /// Builder for the image generation tool
    #[derive(Default)]
    ImageGenerationToolBuilder: ImageGenerationConfig => ImageGeneration {
        text {
            model: String,
            size: String,
            quality: String,
        }
        value {
            complexity: ImageComplexity,
            output_format: ImageOutputFormat,
            frame_count: u32,
            frame_duration_ms: u32,
            svg: SvgAuthor,
            output_compression: u32,
            moderation: ImageModeration,
            background: ImageBackground,
            input_fidelity: InputFidelity,
            input_image_mask: InputImageMask,
            partial_images: u32,
            action: ImageGenerationAction,
        }
    }
}

impl ImageGenerationToolBuilder {
    /// Start with the API's defaults
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}
