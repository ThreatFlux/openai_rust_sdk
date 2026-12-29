//! Image utilities and helper functions

use crate::error::{OpenAIError, Result};
use crate::models::images::{ImageModels, ImageQuality, ImageSize, ImageStyle};
use std::path::Path;

/// Image utilities
pub struct ImageUtils;

impl ImageUtils {
    /// Guess from the file name whether an image is square
    #[deprecated(
        since = "4.0.0",
        note = "only looks at the file name; image edits no longer need a square image"
    )]
    pub async fn is_square_image(image_path: impl AsRef<Path>) -> Result<bool> {
        // Preserve the public async contract; this legacy heuristic performs no I/O.
        std::future::ready(Self::check_square_filename(image_path.as_ref())).await
    }

    /// Apply the legacy filename heuristic; this does not inspect image dimensions.
    fn check_square_filename(image_path: &Path) -> Result<bool> {
        // This is a basic implementation that would need an image processing library
        // For now, we'll just assume PNG files with "square" in the name are square
        let filename = image_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        Ok(filename.contains("square") || filename.contains("1024x1024"))
    }

    /// Roughly estimate the size of an image file in bytes.
    ///
    /// Sizes without fixed dimensions, such as `auto`, count as 1024x1024.
    #[must_use]
    pub fn estimate_file_size(size: &ImageSize, format: &str) -> u64 {
        let (width, height) = size.dimensions().unwrap_or((1024, 1024));
        let pixel_count = u64::from(width) * u64::from(height);

        match format.to_lowercase().as_str() {
            "png" => pixel_count * 3, // Rough estimate: 3 bytes per pixel for PNG
            "jpg" | "jpeg" => pixel_count / 10, // JPEG compression ratio ~10:1
            "webp" => pixel_count / 15, // WebP compression ratio ~15:1
            _ => pixel_count * 3,     // Default to PNG estimate
        }
    }

    /// Generate prompt suggestions for better results
    #[must_use]
    pub fn enhance_prompt(basic_prompt: &str, style_hints: Option<&str>) -> String {
        let mut enhanced = basic_prompt.to_string();

        if let Some(hints) = style_hints {
            enhanced = format!("{enhanced}, {hints}");
        }

        // Add common quality enhancers
        if !enhanced.contains("high quality") && !enhanced.contains("detailed") {
            enhanced = format!("{enhanced}, high quality, detailed");
        }

        enhanced
    }

    /// Validate image requirements for different operations
    pub fn validate_image_requirements(
        operation: &str,
        image_path: impl AsRef<Path>,
    ) -> Result<()> {
        let path = image_path.as_ref();

        // Check file extension
        if !ImageSupportUtils::is_supported_format(path) {
            return Err(OpenAIError::invalid_request(
                "Image must be in PNG, JPG, JPEG, or WebP format",
            ));
        }

        // Check file name for operation-specific requirements
        if operation == "variation"
            && let Some(ext) = path.extension()
            && ext.to_str().unwrap_or("").to_lowercase() != "png"
        {
            return Err(OpenAIError::invalid_request(
                "Image variations require PNG format",
            ));
        }

        Ok(())
    }
}

/// Image format and support utilities
pub struct ImageSupportUtils;

impl ImageSupportUtils {
    /// Get supported image formats for input
    #[must_use]
    pub fn supported_input_formats() -> Vec<&'static str> {
        vec!["png", "jpg", "jpeg", "webp"]
    }

    /// Validate image file format
    pub fn is_supported_format(file_path: impl AsRef<Path>) -> bool {
        if let Some(extension) = file_path.as_ref().extension()
            && let Some(ext_str) = extension.to_str()
        {
            return Self::supported_input_formats().contains(&ext_str.to_lowercase().as_str());
        }
        false
    }
}

/// Image recommendation and pricing utilities
pub struct ImageRecommendationUtils;

impl ImageRecommendationUtils {
    /// Get recommended settings for different use cases.
    ///
    /// The style is always `None`, because GPT image models take the style from
    /// the prompt.
    #[must_use]
    pub fn recommend_settings(
        use_case: &str,
    ) -> (String, ImageSize, Option<ImageQuality>, Option<ImageStyle>) {
        match use_case.to_lowercase().as_str() {
            "avatar" | "profile" => (
                ImageModels::GPT_IMAGE_2_6_SUNBURST.to_string(),
                ImageSize::Size1024x1024,
                Some(ImageQuality::High),
                None,
            ),
            "wallpaper" | "background" => (
                ImageModels::GPT_IMAGE_2_6_SUNBURST.to_string(),
                ImageSize::Size1536x1024,
                Some(ImageQuality::High),
                None,
            ),
            "poster" | "vertical" => (
                ImageModels::GPT_IMAGE_2_6_SUNBURST.to_string(),
                ImageSize::Size1024x1536,
                Some(ImageQuality::High),
                None,
            ),
            _ => (
                ImageModels::GPT_IMAGE_2_6_FLARE.to_string(),
                ImageSize::Size1024x1024,
                Some(ImageQuality::Medium),
                None,
            ),
        }
    }

    /// Per-image list prices of the retired DALL-E models, as this crate recorded them in 2024.
    ///
    /// Returns NaN for every other model. GPT image models are billed by token:
    /// read the counts from [`ImageResponse::usage`](crate::models::images::ImageResponse::usage)
    /// and the rates from OpenAI's pricing page.
    #[deprecated(
        since = "4.0.0",
        note = "covers only the retired DALL-E models; use ImageResponse::usage with current token prices"
    )]
    #[must_use]
    pub fn estimate_cost(
        model: &str,
        size: &ImageSize,
        quality: Option<&ImageQuality>,
        count: u32,
    ) -> f64 {
        let base_cost = match model {
            "dall-e-3" => {
                match size {
                    ImageSize::Size1024x1024 => {
                        match quality {
                            Some(ImageQuality::Hd) => 0.080, // $0.080 per image
                            _ => 0.040,                      // $0.040 per image (standard)
                        }
                    }
                    ImageSize::Size1792x1024 | ImageSize::Size1024x1792 => {
                        match quality {
                            Some(ImageQuality::Hd) => 0.120, // $0.120 per image
                            _ => 0.080,                      // $0.080 per image (standard)
                        }
                    }
                    _ => 0.040, // Default to standard 1024x1024
                }
            }
            "dall-e-2" => {
                match size {
                    ImageSize::Size1024x1024 => 0.020, // $0.020 per image
                    ImageSize::Size512x512 => 0.018,   // $0.018 per image
                    ImageSize::Size256x256 => 0.016,   // $0.016 per image
                    _ => 0.020,                        // Default to 1024x1024
                }
            }
            _ => f64::NAN,
        };

        base_cost * f64::from(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_supported_format_returns_true_for_png() {
        assert!(ImageSupportUtils::is_supported_format("photo.png"));
    }

    #[test]
    fn is_supported_format_returns_true_for_jpg() {
        assert!(ImageSupportUtils::is_supported_format("photo.JPG"));
    }

    #[test]
    fn is_supported_format_returns_false_for_unknown() {
        assert!(!ImageSupportUtils::is_supported_format("photo.bmp"));
    }

    #[test]
    fn is_supported_format_returns_false_for_no_extension() {
        assert!(!ImageSupportUtils::is_supported_format("photo"));
    }

    #[test]
    fn edits_accept_every_input_format() {
        for (operation, path, accepted) in [
            ("edit", "test.jpg", true),
            ("edit", "test.webp", true),
            ("edit", "test.bmp", false),
            ("variation", "test.jpg", false),
            ("variation", "test.png", true),
        ] {
            let result = ImageUtils::validate_image_requirements(operation, path);
            assert_eq!(result.is_ok(), accepted, "{operation} {path}");
        }
    }

    #[test]
    #[allow(deprecated)]
    fn token_billed_models_have_no_per_image_price() {
        let size = ImageSize::Size1024x1024;
        let cost = |model| ImageRecommendationUtils::estimate_cost(model, &size, None, 1);
        assert!(cost(ImageModels::GPT_IMAGE_2_6_FLARE).is_nan());
        assert!(cost("dall-e-3") > 0.0);
    }

    #[test]
    fn file_size_estimate_covers_custom_sizes() {
        let estimate = |size| ImageUtils::estimate_file_size(&size, "png");
        assert_eq!(estimate(ImageSize::custom(1536, 864)), 1536 * 864 * 3);
        assert_eq!(estimate(ImageSize::Auto), 1024 * 1024 * 3);
    }
}
