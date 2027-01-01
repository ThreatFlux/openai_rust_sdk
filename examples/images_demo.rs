#![allow(clippy::pedantic, clippy::nursery)]
//! Generate an image, then edit it, with the GPT image models.
//!
//! ```bash
//! export OPENAI_API_KEY="your-api-key-here"
//! cargo run --example images_demo
//! ```
//!
//! The example makes two billable requests and writes `demo_image.png` and
//! `demo_image_edited.png` to the current directory. If there are such files already, the new ones
//! have a number in their names.

use std::path::PathBuf;

use openai_rust_sdk::{
    api::{common::ApiClientConstructors, images::ImagesApi},
    error::{OpenAIError, Result},
    models::images::{
        ImageEditBuilder, ImageGenerationBuilder, ImageQuality, ImageResponse, ImageSize,
    },
};

mod common;
use common::ReservedFile;

const GENERATED: &str = "demo_image.png";
const EDITED: &str = "demo_image_edited.png";

#[tokio::main]
async fn main() -> Result<()> {
    let api = ImagesApi::new(common::try_get_api_key().map_err(OpenAIError::Authentication)?)?;

    // Flare suits quick iterations; Sunburst suits fine detail.
    let mut request =
        ImageGenerationBuilder::gpt_image_flare("A lighthouse at dusk, watercolor").build();
    request.size = Some(ImageSize::Size1024x1024);
    request.quality = Some(ImageQuality::Standard);
    // Each file is created before the request that it is for, so that no image is lost.
    let file = ReservedFile::new(GENERATED).map_err(file_error)?;
    let generated = save(&api.create_image(&request).await?, file)?;

    let name = generated.to_string_lossy().into_owned();
    let edit = ImageEditBuilder::gpt_image_sunburst(
        name.as_str(),
        "Add a small sailing boat on the horizon",
    )
    .size(ImageSize::Size1024x1024)
    .build();
    let file = ReservedFile::new(EDITED).map_err(file_error)?;
    let edited = api
        .edit_image_from_files(&generated, None::<&str>, &edit)
        .await?;
    save(&edited, file)?;
    Ok(())
}

/// GPT image models return base64 data rather than a URL.
fn save(response: &ImageResponse, file: ReservedFile) -> Result<PathBuf> {
    let image = response
        .first_image()
        .ok_or_else(|| OpenAIError::ParseError("the reply holds no image".to_owned()))?;
    let data = image.decode_b64_json().map_err(OpenAIError::ParseError)?;
    let path = file.save(&data).map_err(file_error)?;
    println!("Saved {}", path.display());
    Ok(path)
}

fn file_error(error: std::io::Error) -> OpenAIError {
    OpenAIError::FileError(error.to_string())
}
