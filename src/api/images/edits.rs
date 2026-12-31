//! Image edits from uploaded or referenced files, and streamed images

use super::ImagesApi;
use crate::api::base::ApiResponse;
use crate::api::event_stream::{EventStream, decode_events};
use crate::api::multipart::{FilePart, add_json_fields, post_form};
use crate::error::{OpenAIError, Result};
use crate::models::images::{
    ImageEditRequest, ImageGenerationRequest, ImageReferenceEditRequest, ImageResponse,
    ImageStreamEvent, validation,
};
use reqwest::Method;
use reqwest::multipart::Form;
use serde_json::{Value, json};

/// Path of image edits
const EDITS: &str = "/v1/images/edits";

/// The files of an image edit
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ImageEditFiles {
    /// 1 to 16 PNG, WebP or JPEG images
    pub images: Vec<FilePart>,
    /// PNG whose transparent areas mark what to edit in the first image
    pub mask: Option<FilePart>,
    /// Transparent PNG drawn over the first image to guide the edit; excludes `mask`
    pub markup: Option<FilePart>,
}

impl ImageEditFiles {
    /// Edit these images
    pub fn new(images: impl IntoIterator<Item = FilePart>) -> Self {
        Self {
            images: images.into_iter().collect(),
            mask: None,
            markup: None,
        }
    }

    /// Set the mask
    #[must_use]
    pub fn with_mask(mut self, mask: FilePart) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Set the markup drawn over the first image
    #[must_use]
    pub fn with_markup(mut self, markup: FilePart) -> Self {
        self.markup = Some(markup);
        self
    }

    /// Add the files to a form
    fn add_to(self, mut form: Form) -> Result<Form> {
        validation::validate_input_image_count(self.images.len())
            .map_err(OpenAIError::invalid_request)?;
        if self.mask.is_some() && self.markup.is_some() {
            return Err(OpenAIError::invalid_request(
                validation::errors::MASK_AND_MARKUP,
            ));
        }
        let field = if self.images.len() == 1 {
            "image"
        } else {
            "image[]"
        };
        for image in self.images {
            form = image.add_to(form, field)?;
        }
        for (field, file) in [("mask", self.mask), ("markup", self.markup)] {
            if let Some(file) = file {
                form = file.add_to(form, field)?;
            }
        }
        Ok(form)
    }
}

/// Build the form of an edit
fn edit_form(request: &ImageEditRequest, files: ImageEditFiles, stream: bool) -> Result<Form> {
    request.validate().map_err(OpenAIError::invalid_request)?;
    let mut form = add_json_fields(
        Form::new(),
        &request.to_payload().map_err(OpenAIError::Json)?,
    );
    if stream {
        form = form.text("stream", "true");
    }
    files.add_to(form)
}

/// Turn on streaming in a JSON payload
fn streamed(mut payload: Value) -> Value {
    payload["stream"] = json!(true);
    payload
}

impl ImagesApi {
    /// Generate an image, receiving partial images on the way.
    ///
    /// Ask for partial images with
    /// [`ImageOptions::with_partial_images`](crate::models::images::ImageOptions::with_partial_images).
    pub async fn stream_image(
        &self,
        request: &ImageGenerationRequest,
    ) -> Result<EventStream<ImageStreamEvent>> {
        request.validate().map_err(OpenAIError::invalid_request)?;
        let response = self
            .http_client
            .post_stream(
                "/v1/images/generations",
                &streamed(request.to_payload().map_err(OpenAIError::Json)?),
            )
            .await?;
        decode_events(response)
    }

    /// Edit one or more uploaded images
    ///
    /// ```rust,no_run
    /// use openai_rust_sdk::api::images::{ImageEditFiles, ImagesApi};
    /// use openai_rust_sdk::api::multipart::FilePart;
    /// use openai_rust_sdk::models::images::{ImageEditRequest, ImageModels};
    ///
    /// # async fn run(api: ImagesApi) -> openai_rust_sdk::Result<()> {
    /// let request = ImageEditRequest::for_files(
    ///     ImageModels::GPT_IMAGE_2_6_FLARE,
    ///     "Put both items in a gift basket",
    /// );
    /// let files = ImageEditFiles::new([
    ///     FilePart::from_path("lotion.png").await?,
    ///     FilePart::from_path("soap.png").await?,
    /// ]);
    /// let response = api.edit_images(&request, files).await?;
    /// println!("{:?}", response.usage);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn edit_images(
        &self,
        request: &ImageEditRequest,
        files: ImageEditFiles,
    ) -> Result<ImageResponse> {
        let form = edit_form(request, files, false)?;
        self.http_client.post_multipart(EDITS, form).await
    }

    /// Edit one or more uploaded images, receiving partial images on the way
    pub async fn stream_image_edit(
        &self,
        request: &ImageEditRequest,
        files: ImageEditFiles,
    ) -> Result<EventStream<ImageStreamEvent>> {
        let form = edit_form(request, files, true)?;
        decode_events(post_form(&self.http_client, EDITS, form).await?)
    }

    /// Edit images given by URL or file ID.
    ///
    /// The reply's [`request_id`](ApiResponse::request_id) continues a stored
    /// edit; see [`ImageReferenceEditRequest::continue_from`].
    pub async fn edit_referenced_images(
        &self,
        request: &ImageReferenceEditRequest,
    ) -> Result<ApiResponse<ImageResponse>> {
        request.validate().map_err(OpenAIError::invalid_request)?;
        self.http_client
            .request(Method::POST, EDITS)
            .json(&request.to_payload().map_err(OpenAIError::Json)?)?
            .send()
            .await
    }

    /// Edit images given by URL or file ID, receiving partial images on the way
    pub async fn stream_referenced_image_edit(
        &self,
        request: &ImageReferenceEditRequest,
    ) -> Result<ApiResponse<EventStream<ImageStreamEvent>>> {
        request.validate().map_err(OpenAIError::invalid_request)?;
        let response = self
            .http_client
            .request(Method::POST, EDITS)
            .json(&streamed(request.to_payload().map_err(OpenAIError::Json)?))?
            .send_raw()
            .await?;
        Ok(ApiResponse {
            status: response.status(),
            headers: response.headers().clone(),
            data: decode_events(response)?,
        })
    }
}
