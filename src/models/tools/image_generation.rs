//! Image generation tool settings

use crate::models::gpt5::ReasoningEffort;
use crate::models::images::{
    ImageBackground, ImageComplexity, ImageModeration, ImageOutputFormat, InputFidelity,
};
use crate::models::shapes::string_enum;
use crate::models::wire::tool_config;
use crate::{De, Ser};

string_enum! {
    /// Whether the image tool makes a new image or edits one
    pub enum ImageGenerationAction {
        /// Make a new image
        Generate = "generate",
        /// Edit an image
        Edit = "edit",
        /// Let the model choose
        Auto = "auto",
    }
}

tool_config! {
    /// The image generation tool
    #[derive(Default)]
    ImageGenerationConfig {
        text {
            /// Image model, such as `gpt-image-2.6-sunburst`
            model: String => with_model,
            /// `auto`, or a size such as `1536x1024`
            size: String => with_size,
            /// `auto`, `low`, `medium` or `high`; GPT Image 2.5 and 2.6 also take `xhigh` and `max`
            quality: String => with_quality,
        }
        value {
            /// Computation spent on planning the image
            complexity: ImageComplexity => with_complexity,
            /// File format
            output_format: ImageOutputFormat => with_output_format,
            /// Number of GIF frames
            frame_count: u32 => with_frame_count,
            /// Duration of each GIF frame in milliseconds
            frame_duration_ms: u32 => with_frame_duration_ms,
            /// The model that writes SVG output
            svg: SvgAuthor => with_svg,
            /// Compression level, up to 100
            output_compression: u32 => with_output_compression,
            /// How strictly images are filtered
            moderation: ImageModeration => with_moderation,
            /// Background
            background: ImageBackground => with_background,
            /// How closely an edit matches its input images
            input_fidelity: InputFidelity => with_input_fidelity,
            /// The part of an image to edit
            input_image_mask: InputImageMask => with_input_image_mask,
            /// Partial images to stream, 0 to 3
            partial_images: u32 => with_partial_images,
            /// Whether to make a new image or edit one
            action: ImageGenerationAction => with_action,
        }
    }
}

tool_config! {
    /// The model that writes SVG output
    #[derive(Default)]
    SvgAuthor {
        text {
            /// Model name
            model: String => with_model,
        }
        value {
            /// How much the model reasons
            reasoning: SvgReasoning => with_reasoning,
        }
    }
}

/// How much the SVG author reasons
#[derive(Debug, Clone, Copy, Ser, De)]
pub struct SvgReasoning {
    /// Reasoning effort
    pub effort: ReasoningEffort,
}

tool_config! {
    /// The part of an image to edit, as a data URL or an uploaded file
    #[derive(Default)]
    InputImageMask {
        text {
            /// Base64-encoded mask
            image_url: String => with_image_url,
            /// ID of an uploaded mask
            file_id: String => with_file_id,
        }
    }
}
