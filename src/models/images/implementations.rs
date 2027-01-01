//! # Image Request Implementations
//!
//! Constructor and method implementations for image request and response types.

use super::common::ImageRequestCommon;
use super::options::ImageOptions;
use super::requests::{
    ImageEditRequest, ImageGenerationRequest, ImageReference, ImageReferenceEditRequest,
    ImageVariationRequest,
};
use super::types::{
    ImageModels, ImageQuality, ImageResponseFormat, ImageSize, ImageStyle, InputFidelity,
};
use super::validation::{
    errors, validate_gpt_image_output, validate_input_image_count, validate_request,
};
use serde_json::{Value, json};

/// Change a payload to the parameters that GPT image models accept.
///
/// They have no `response_format`, since they always return base64 data, and
/// name their quality levels differently from DALL-E 3.
fn use_gpt_image_parameters(payload: &mut Value, quality: Option<&ImageQuality>) {
    let Some(fields) = payload.as_object_mut() else {
        return;
    };
    fields.remove("response_format");
    match quality {
        Some(ImageQuality::Standard) => fields.insert("quality".into(), json!("medium")),
        Some(ImageQuality::Hd) => fields.insert("quality".into(), json!("high")),
        _ => None,
    };
}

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
            options: ImageOptions::default(),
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

    /// Set the output options
    #[must_use]
    pub fn with_options(mut self, options: ImageOptions) -> Self {
        self.options = options;
        self
    }

    /// Validate the request parameters
    pub fn validate(&self) -> Result<(), String> {
        validate_request(self)
    }

    /// Serialize the request the way the selected model accepts it.
    pub fn to_payload(&self) -> serde_json::Result<Value> {
        let mut payload = serde_json::to_value(self)?;
        if ImageModels::is_gpt_image(&self.model) {
            use_gpt_image_parameters(&mut payload, self.quality.as_ref());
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
            quality: None,
            response_format: None,
            size: None,
            input_fidelity: None,
            encrypted_edit_state: None,
            user: None,
            options: ImageOptions::default(),
        }
    }

    /// Create a request for files that carry their own names, as
    /// [`ImagesApi::edit_images`](crate::api::images::ImagesApi::edit_images) takes them
    pub fn for_files(model: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self::new(model, String::new(), prompt)
    }

    /// Set the image quality
    #[must_use]
    pub fn with_quality(mut self, quality: ImageQuality) -> Self {
        self.quality = Some(quality);
        self
    }

    /// Set how closely to match the input images
    #[must_use]
    pub const fn with_input_fidelity(mut self, fidelity: InputFidelity) -> Self {
        self.input_fidelity = Some(fidelity);
        self
    }

    /// Send back the edit state that came with the first input image
    #[must_use]
    pub fn with_encrypted_edit_state(mut self, state: impl Into<String>) -> Self {
        self.encrypted_edit_state = Some(state.into());
        self
    }

    /// Set the output options
    #[must_use]
    pub fn with_options(mut self, options: ImageOptions) -> Self {
        self.options = options;
        self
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
        self.options.validate()
    }

    /// Serialize the fields other than the files the way the selected model accepts them.
    pub fn to_payload(&self) -> serde_json::Result<Value> {
        let mut payload = serde_json::to_value(self)?;
        if ImageModels::is_gpt_image(&self.model) {
            use_gpt_image_parameters(&mut payload, self.quality.as_ref());
        }
        Ok(payload)
    }
}

impl ImageReferenceEditRequest {
    /// Edit images given by URL or file ID
    pub fn new(
        model: impl Into<String>,
        prompt: impl Into<String>,
        images: impl IntoIterator<Item = ImageReference>,
    ) -> Self {
        Self {
            model: Some(model.into()),
            prompt: prompt.into(),
            images: Some(images.into_iter().collect()),
            ..Self::default()
        }
    }

    /// Continue a stored edit by the `x-request-id` of its response
    pub fn continue_from(
        previous_request_id: impl Into<String>,
        prompt: impl Into<String>,
    ) -> Self {
        Self {
            previous_request_id: Some(previous_request_id.into()),
            prompt: prompt.into(),
            ..Self::default()
        }
    }

    /// Set whether to store this edit so that a later one can continue it
    #[must_use]
    pub const fn with_store(mut self, store: bool) -> Self {
        self.store = Some(store);
        self
    }

    /// Send back the edit state that came with the first input image
    #[must_use]
    pub fn with_encrypted_edit_state(mut self, state: impl Into<String>) -> Self {
        self.encrypted_edit_state = Some(state.into());
        self
    }

    /// Set the mask
    #[must_use]
    pub fn with_mask(mut self, mask: ImageReference) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Set the markup drawn over the first image
    #[must_use]
    pub fn with_markup(mut self, markup: ImageReference) -> Self {
        self.markup = Some(markup);
        self
    }

    /// Set the number of images to generate
    #[must_use]
    pub const fn with_n(mut self, n: u32) -> Self {
        self.n = Some(n);
        self
    }

    /// Set the image quality
    #[must_use]
    pub fn with_quality(mut self, quality: ImageQuality) -> Self {
        self.quality = Some(quality);
        self
    }

    /// Set the image size
    #[must_use]
    pub fn with_size(mut self, size: ImageSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Set how closely to match the input images
    #[must_use]
    pub const fn with_input_fidelity(mut self, fidelity: InputFidelity) -> Self {
        self.input_fidelity = Some(fidelity);
        self
    }

    /// Set the output options
    #[must_use]
    pub fn with_options(mut self, options: ImageOptions) -> Self {
        self.options = options;
        self
    }

    /// Validate the request parameters
    pub fn validate(&self) -> Result<(), String> {
        if self.previous_request_id.is_none() || self.images.is_some() {
            validate_input_image_count(self.images.as_ref().map_or(0, Vec::len))?;
        }
        if self.mask.is_some() && self.markup.is_some() {
            return Err(errors::MASK_AND_MARKUP.to_string());
        }
        self.options.validate()?;
        validate_gpt_image_output(None, self.size.as_ref())
    }

    /// Serialize the request
    pub fn to_payload(&self) -> serde_json::Result<Value> {
        let mut payload = serde_json::to_value(self)?;
        use_gpt_image_parameters(&mut payload, self.quality.as_ref());
        Ok(payload)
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
        assert!(edit.to_payload().unwrap().get("response_format").is_none());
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
