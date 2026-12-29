//! # Image Request Implementations
//!
//! Constructor and method implementations for image request and response types.

use super::common::ImageRequestCommon;
use super::requests::{ImageEditRequest, ImageGenerationRequest, ImageVariationRequest};
use super::types::{ImageModels, ImageQuality, ImageResponseFormat, ImageSize, ImageStyle};
use super::validation::{validate_gpt_image_output, validate_request};
use serde_json::{Value, json};

impl ImageGenerationRequest {
    /// Create a new image generation request
    pub fn new(model: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            prompt: prompt.into(),
            n: None,
            quality: None,
            response_format: None,
            size: None,
            style: None,
            user: None,
        }
    }

    /// Set the number of images to generate
    #[must_use]
    pub fn with_n(mut self, n: u32) -> Self {
        self.set_n(n);
        self
    }

    /// Set the image quality
    #[must_use]
    pub fn with_quality(mut self, quality: ImageQuality) -> Self {
        self.quality = Some(quality);
        self
    }

    /// Set the response format
    #[must_use]
    pub fn with_response_format(mut self, format: ImageResponseFormat) -> Self {
        self.set_response_format(format);
        self
    }

    /// Set the image size
    #[must_use]
    pub fn with_size(mut self, size: ImageSize) -> Self {
        self.set_size(size);
        self
    }

    /// Set the image style
    #[must_use]
    pub fn with_style(mut self, style: ImageStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Set the user identifier
    pub fn with_user(mut self, user: impl Into<String>) -> Self {
        self.set_user(user.into());
        self
    }

    /// Validate the request parameters
    pub fn validate(&self) -> Result<(), String> {
        validate_request(self)
    }

    /// Serialize the request the way the selected model accepts it.
    ///
    /// GPT image models have no `response_format`, since they always return
    /// base64 data, and name their quality levels differently from DALL-E 3.
    pub fn to_payload(&self) -> serde_json::Result<Value> {
        let mut payload = serde_json::to_value(self)?;
        if ImageModels::is_gpt_image(&self.model)
            && let Some(fields) = payload.as_object_mut()
        {
            fields.remove("response_format");
            match self.quality {
                Some(ImageQuality::Standard) => fields.insert("quality".into(), json!("medium")),
                Some(ImageQuality::Hd) => fields.insert("quality".into(), json!("high")),
                None => None,
            };
        }
        Ok(payload)
    }
}

impl ImageEditRequest {
    /// Create a new image edit request
    pub fn new(
        model: impl Into<String>,
        image: impl Into<String>,
        prompt: impl Into<String>,
    ) -> Self {
        Self {
            model: model.into(),
            image: image.into(),
            mask: None,
            prompt: prompt.into(),
            n: None,
            response_format: None,
            size: None,
            user: None,
        }
    }

    /// Set the mask image
    pub fn with_mask(mut self, mask: impl Into<String>) -> Self {
        self.mask = Some(mask.into());
        self
    }

    /// Set the number of images to generate
    #[must_use]
    pub fn with_n(mut self, n: u32) -> Self {
        self.set_n(n);
        self
    }

    /// Set the response format
    #[must_use]
    pub fn with_response_format(mut self, format: ImageResponseFormat) -> Self {
        self.set_response_format(format);
        self
    }

    /// Set the image size
    #[must_use]
    pub fn with_size(mut self, size: ImageSize) -> Self {
        self.set_size(size);
        self
    }

    /// Set the user identifier
    pub fn with_user(mut self, user: impl Into<String>) -> Self {
        self.set_user(user.into());
        self
    }
}

impl ImageEditRequest {
    /// Validate the request parameters
    pub fn validate(&self) -> Result<(), String> {
        if ImageModels::is_gpt_image(&self.model) {
            validate_gpt_image_output(self.response_format.as_ref(), self.size.as_ref())?;
        }
        Ok(())
    }

    /// The `response_format` to send, which GPT image models do not accept.
    pub(crate) fn wire_response_format(&self) -> Option<&ImageResponseFormat> {
        self.response_format
            .as_ref()
            .filter(|_| !ImageModels::is_gpt_image(&self.model))
    }
}

impl ImageVariationRequest {
    /// Create a new image variation request
    pub fn new(model: impl Into<String>, image: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            image: image.into(),
            n: None,
            response_format: None,
            size: None,
            user: None,
        }
    }

    /// Set the number of images to generate
    #[must_use]
    pub fn with_n(mut self, n: u32) -> Self {
        self.set_n(n);
        self
    }

    /// Set the response format
    #[must_use]
    pub fn with_response_format(mut self, format: ImageResponseFormat) -> Self {
        self.set_response_format(format);
        self
    }

    /// Set the image size
    #[must_use]
    pub fn with_size(mut self, size: ImageSize) -> Self {
        self.set_size(size);
        self
    }

    /// Set the user identifier
    pub fn with_user(mut self, user: impl Into<String>) -> Self {
        self.set_user(user.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpt_image_payload_uses_the_documented_parameters() {
        let request = ImageGenerationRequest::new(ImageModels::GPT_IMAGE_2_6_SUNBURST, "A tree")
            .with_quality(ImageQuality::Hd)
            .with_response_format(ImageResponseFormat::B64Json)
            .with_size(ImageSize::Size1024x1024);

        assert!(request.validate().is_ok());
        assert_eq!(
            request.to_payload().unwrap(),
            json!({
                "model": "gpt-image-2.6-sunburst", "prompt": "A tree",
                "quality": "high", "size": "1024x1024"
            })
        );
    }

    #[test]
    fn gpt_image_rejects_retired_parameters() {
        let new = || ImageGenerationRequest::new(ImageModels::GPT_IMAGE_2_6_FLARE, "A tree");
        assert!(new().with_style(ImageStyle::Vivid).validate().is_err());
        assert!(new().with_size(ImageSize::Size256x256).validate().is_err());
        assert!(
            new()
                .with_response_format(ImageResponseFormat::Url)
                .validate()
                .is_err()
        );
        let edit = ImageEditRequest::new(ImageModels::GPT_IMAGE_2_6_FLARE, "a.png", "Add a cat");
        assert!(edit.validate().is_ok());
        let edit = edit.with_response_format(ImageResponseFormat::B64Json);
        assert!(edit.validate().is_ok());
        assert!(edit.wire_response_format().is_none());
    }

    #[test]
    fn other_models_keep_their_parameters() {
        let request = ImageGenerationRequest::new("compatible-model", "A tree")
            .with_quality(ImageQuality::Hd)
            .with_response_format(ImageResponseFormat::Url);
        let payload = request.to_payload().unwrap();
        assert_eq!(payload["quality"], "hd");
        assert_eq!(payload["response_format"], "url");
    }
}
