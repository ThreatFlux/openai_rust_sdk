//! # Content Provenance API
//!
//! Checks whether an image or audio file carries OpenAI provenance signals.

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::multipart::FilePart;
use crate::error::Result;
use crate::models::content_provenance::ContentProvenanceCheck;
use reqwest::multipart::Form;

/// Content provenance API client
///
/// ```rust,no_run
/// use openai_rust_sdk::api::common::ApiClientConstructors;
/// use openai_rust_sdk::api::{content_provenance::ContentProvenanceApi, multipart::FilePart};
///
/// # async fn run() -> openai_rust_sdk::Result<()> {
/// let api = ContentProvenanceApi::new("your-api-key")?;
/// let check = api.check(FilePart::from_path("photo.png").await?).await?;
/// println!("OpenAI signal found: {}", check.is_detected());
/// # Ok(())
/// # }
/// ```
pub struct ContentProvenanceApi {
    /// HTTP client for making API requests
    http_client: HttpClient,
}

impl ApiClientConstructors for ContentProvenanceApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self { http_client }
    }
}

impl ContentProvenanceApi {
    /// Check a PNG, JPEG, WebP or GIF image, or an audio file
    pub async fn check(&self, file: FilePart) -> Result<ContentProvenanceCheck> {
        let form = file.add_to(Form::new(), "file")?;
        self.http_client
            .post_multipart("/v1/content_provenance_checks", form)
            .await
    }
}
