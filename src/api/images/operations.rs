//! Core image operations and API methods

#![allow(deprecated)] // Image variations stay callable until they are removed.

use super::{ImageEditFiles, ImageFormBuilder, ImageRequestBuilder, ImagesApi};
use crate::api::base::response_handlers::described_body_error;
use crate::api::multipart::FilePart;
use crate::error::{OpenAIError, Result};
use crate::models::images::{
    ImageEditRequest, ImageGenerationRequest, ImageModels, ImageQuality, ImageResponse,
    ImageResponseFormat, ImageSize, ImageVariationRequest,
};
use base64::{Engine as _, engine::general_purpose};
use std::path::Path;
use tokio::fs;

/// Name image data, treating a name without a known extension as PNG
fn named_image(name: &str, default: &str, data: Vec<u8>) -> FilePart {
    let file = FilePart::new(if name.is_empty() { default } else { name }, data);
    if file.mime_type().starts_with("image/") {
        file
    } else {
        file.with_mime_type("image/png")
    }
}

impl ImagesApi {
    /// Generate images from text prompts
    pub async fn create_image(&self, request: &ImageGenerationRequest) -> Result<ImageResponse> {
        // Validate request before sending
        request.validate().map_err(OpenAIError::invalid_request)?;

        self.http_client
            .post("/v1/images/generations", &request.to_payload()?)
            .await
    }

    /// Edit one image, optionally with a mask.
    ///
    /// The file names come from the request. Use [`edit_images`](Self::edit_images)
    /// for several images or for markup.
    pub async fn create_image_edit(
        &self,
        request: &ImageEditRequest,
        image_data: Vec<u8>,
        mask_data: Option<Vec<u8>>,
    ) -> Result<ImageResponse> {
        let mut files = ImageEditFiles::new([named_image(&request.image, "image.png", image_data)]);
        if let Some(mask_data) = mask_data {
            let name = request.mask.as_deref().unwrap_or_default();
            files = files.with_mask(named_image(name, "mask.png", mask_data));
        }
        self.edit_images(request, files).await
    }

    /// Create variations of images
    #[deprecated(
        since = "4.0.0",
        note = "the variations endpoint closed on 2026-05-12 and returns HTTP 410; use create_image_edit"
    )]
    pub async fn create_image_variation(
        &self,
        request: &ImageVariationRequest,
        image_data: Vec<u8>,
    ) -> Result<ImageResponse> {
        // Create multipart form
        let mut form = ImageFormBuilder::create_image_multipart_form(
            "image",
            image_data,
            &request.image,
            &request.model,
        )?;

        form = ImageFormBuilder::add_optional_form_fields(
            form,
            request.n,
            request.response_format.as_ref(),
            request.size.as_ref(),
            request.user.as_ref(),
        )?;

        self.http_client
            .post_multipart("/v1/images/variations", form)
            .await
    }

    // Convenience methods with file support

    /// Edit image from file paths
    pub async fn edit_image_from_files(
        &self,
        image_path: impl AsRef<Path>,
        mask_path: Option<impl AsRef<Path>>,
        request: &ImageEditRequest,
    ) -> Result<ImageResponse> {
        let image_data = crate::helpers::read_bytes(image_path).await?;

        let mask_data = if let Some(mask_path) = mask_path {
            Some(crate::helpers::read_bytes(mask_path).await?)
        } else {
            None
        };

        self.create_image_edit(request, image_data, mask_data).await
    }

    /// Create variation from file path
    #[deprecated(
        since = "4.0.0",
        note = "the variations endpoint closed on 2026-05-12 and returns HTTP 410; use edit_image_from_files"
    )]
    pub async fn create_variation_from_file(
        &self,
        image_path: impl AsRef<Path>,
        request: &ImageVariationRequest,
    ) -> Result<ImageResponse> {
        let image_data = crate::helpers::read_bytes(image_path).await?;

        self.create_image_variation(request, image_data).await
    }

    // High-level convenience methods

    /// Generate a single image with simple parameters.
    ///
    /// Uses GPT Image 2.6 Sunburst when `model` is `None`. GPT image models
    /// return base64 data, not URLs.
    pub async fn generate_image(
        &self,
        prompt: impl Into<String>,
        model: Option<&str>,
        size: Option<ImageSize>,
        quality: Option<ImageQuality>,
    ) -> Result<ImageResponse> {
        let model = model.unwrap_or(ImageModels::GPT_IMAGE_2_6_SUNBURST);
        let request = ImageRequestBuilder::build_generation_request(model, prompt, size, quality);
        self.create_image(&request).await
    }

    /// Generate images and save to files.
    ///
    /// Uses GPT Image 2.6 Flare when `model` is `None`. Returns the path of each image in the
    /// reply, which can hold fewer than `count`.
    ///
    /// # Errors
    ///
    /// Besides failed requests and file errors, a reply without images, or with one that isn't
    /// inline, as base64, is an error. No file is written then.
    pub async fn generate_and_save_images(
        &self,
        prompt: impl Into<String>,
        output_dir: impl AsRef<Path>,
        model: Option<&str>,
        size: Option<ImageSize>,
        quality: Option<ImageQuality>,
        count: Option<u32>,
    ) -> Result<Vec<String>> {
        let model = model.unwrap_or(ImageModels::GPT_IMAGE_2_6_FLARE);
        let mut request =
            ImageRequestBuilder::build_generation_request(model, prompt, size, quality)
                .with_response_format(ImageResponseFormat::B64Json);

        if let Some(count) = count {
            request = request.with_n(count);
        }

        let response = self.create_image(&request).await?;
        let inline: Option<Vec<_>> = response
            .data
            .iter()
            .map(|image| image.b64_json.as_deref())
            .collect();
        let inline = inline.ok_or_else(|| {
            OpenAIError::ParseError("The reply has an image without base64 data".to_string())
        })?;
        let images = inline
            .into_iter()
            .map(|image| general_purpose::STANDARD.decode(image))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| OpenAIError::ParseError(format!("Failed to decode base64: {e}")))?;
        if images.is_empty() {
            return Err(OpenAIError::ParseError(
                "The reply has no images".to_string(),
            ));
        }
        let output_dir = output_dir.as_ref();

        // Create output directory if it doesn't exist
        fs::create_dir_all(output_dir).await.map_err(|e| {
            OpenAIError::FileError(format!("Failed to create output directory: {e}"))
        })?;

        let mut saved_files = Vec::new();

        for (i, image) in images.iter().enumerate() {
            let file_path = output_dir.join(format!("generated_image_{}.png", i + 1));
            crate::helpers::write_bytes(&file_path, image).await?;
            saved_files.push(file_path.to_string_lossy().to_string());
        }

        Ok(saved_files)
    }

    /// Download image from URL and save to file.
    ///
    /// The client's timeout and retry policy apply. Its credentials aren't sent.
    pub async fn download_image(&self, url: &str, output_path: impl AsRef<Path>) -> Result<()> {
        let request = self.http_client.client().get(url);
        let response = self.http_client.send(request).await?;

        if !response.status().is_success() {
            return Err(OpenAIError::RequestError(format!(
                "Failed to download image: HTTP {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|error| described_body_error("Failed to read image data", error))?;

        crate::helpers::write_bytes(output_path, &bytes).await?;

        Ok(())
    }

    /// Quick edit with simple parameters.
    ///
    /// Uses GPT Image 2.6 Sunburst when `model` is `None`.
    pub async fn edit_image(
        &self,
        image_path: impl AsRef<Path>,
        prompt: impl Into<String>,
        mask_path: Option<impl AsRef<Path>>,
        model: Option<&str>,
    ) -> Result<ImageResponse> {
        let model = model.unwrap_or(ImageModels::GPT_IMAGE_2_6_SUNBURST);
        let image_filename = ImageRequestBuilder::extract_filename(&image_path, "image.png");

        let mut request = ImageEditRequest::new(model, image_filename, prompt);

        if let Some(mask_path) = &mask_path {
            let mask_filename = ImageRequestBuilder::extract_filename(mask_path, "mask.png");
            request = request.with_mask(mask_filename);
        }

        self.edit_image_from_files(image_path, mask_path, &request)
            .await
    }

    /// Quick variation with simple parameters
    #[deprecated(
        since = "4.0.0",
        note = "the variations endpoint closed on 2026-05-12 and returns HTTP 410; use edit_image"
    )]
    pub async fn create_variation(
        &self,
        image_path: impl AsRef<Path>,
        count: Option<u32>,
        size: Option<ImageSize>,
        model: Option<&str>,
    ) -> Result<ImageResponse> {
        let model = model.unwrap_or(ImageModels::DALL_E_2);
        let image_filename = ImageRequestBuilder::extract_filename(&image_path, "image.png");

        let mut request = ImageVariationRequest::new(model, image_filename);

        if let Some(count) = count {
            request = request.with_n(count);
        }

        if let Some(size) = size {
            request = request.with_size(size);
        }

        self.create_variation_from_file(image_path, &request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::common::ApiClientConstructors;
    use httpmock::prelude::*;
    use serde_json::json;

    #[tokio::test]
    async fn the_default_model_is_available_and_gets_supported_parameters() {
        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST)
                    .path("/v1/images/generations")
                    .json_body(json!({
                        "model": "gpt-image-2.6-flare", "prompt": "A tree", "n": 2
                    }));
                then.status(200).json_body(json!({
                    "created": 1_800_000_000,
                    "data": [{"b64_json": "aGk="}, {"b64_json": "aG8="}],
                    "size": "1024x1024", "quality": "medium", "output_format": "png"
                }));
            })
            .await;

        let api = ImagesApi::new_with_base_url("test-key", &server.base_url()).expect("API");
        let directory = tempfile::tempdir().expect("directory");
        let saved = api
            .generate_and_save_images("A tree", directory.path(), None, None, None, Some(2))
            .await
            .expect("images");

        mock.assert_async().await;
        assert_eq!(saved.len(), 2);
        assert_eq!(std::fs::read(&saved[0]).expect("image"), b"hi");
    }

    #[tokio::test]
    async fn edits_omit_the_response_format_for_gpt_image_models() {
        let server = MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method(POST)
                    .path("/v1/images/edits")
                    .body_includes("gpt-image-2.6-sunburst")
                    .body_includes("Add a cat")
                    .body_excludes("response_format");
                then.status(200)
                    .json_body(json!({"created": 1, "data": [{"b64_json": "aGk="}]}));
            })
            .await;

        let api = ImagesApi::new_with_base_url("test-key", &server.base_url()).expect("API");
        let request =
            ImageEditRequest::new(ImageModels::GPT_IMAGE_2_6_SUNBURST, "a.png", "Add a cat")
                .with_response_format(ImageResponseFormat::B64Json);
        api.create_image_edit(&request, vec![1], None)
            .await
            .expect("edit");
        mock.assert_async().await;
    }
}
