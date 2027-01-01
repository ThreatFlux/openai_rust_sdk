//! File parts and form fields for multipart uploads

use crate::api::base::HttpClient;
use crate::api::shared_utilities::RequestValidator;
use crate::error::Result;
use base64::Engine as _;
use reqwest::multipart::{Form, Part};
use serde_json::Value;
use std::path::Path;

/// A file to upload: its name, content type and bytes
///
/// The content type is guessed from the extension. Set it with
/// [`with_mime_type`](Self::with_mime_type) when the name has none.
#[derive(Clone)]
pub struct FilePart {
    /// File name sent to the API
    file_name: String,
    /// Content type of the part
    mime_type: String,
    /// File content
    data: Vec<u8>,
}

impl std::fmt::Debug for FilePart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilePart")
            .field("file_name", &self.file_name)
            .field("mime_type", &self.mime_type)
            .field("bytes", &self.data.len())
            .finish()
    }
}

impl FilePart {
    /// Upload bytes under a file name
    pub fn new(file_name: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        let file_name = file_name.into();
        Self {
            mime_type: guess_mime_type(&file_name).to_string(),
            file_name,
            data: data.into(),
        }
    }

    /// Read a file from disk
    ///
    /// # Errors
    ///
    /// Returns an error if the file can't be read.
    pub async fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let name = path.file_name().map_or_else(
            || "file".to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        Ok(Self::new(name, crate::helpers::read_bytes(path).await?))
    }

    /// Replace the guessed content type
    #[must_use]
    pub fn with_mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = mime_type.into();
        self
    }

    /// File name sent to the API
    #[must_use]
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// Content type of the part
    #[must_use]
    pub fn mime_type(&self) -> &str {
        &self.mime_type
    }

    /// The file as a base64 data URL, for JSON fields that take one
    #[must_use]
    pub fn to_data_url(&self) -> String {
        let data = base64::engine::general_purpose::STANDARD.encode(&self.data);
        format!("data:{};base64,{data}", self.mime_type)
    }

    /// Add the file to a form
    pub(crate) fn add_to(self, form: Form, field: &str) -> Result<Form> {
        RequestValidator::validate_file_not_empty(&self.data)?;
        let part = Part::bytes(self.data)
            .file_name(self.file_name)
            .mime_str(&self.mime_type)
            .map_err(crate::invalid_request_err!("Invalid file: {}"))?;
        Ok(form.part(field.to_string(), part))
    }
}

/// Content type for the image and audio formats that the API reads
fn guess_mime_type(file_name: &str) -> &'static str {
    let extension = Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp3" | "mpga" | "mpeg" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "webm" => "audio/webm",
        "mp4" | "m4a" => "audio/mp4",
        _ => "application/octet-stream",
    }
}

/// Add a JSON object to a form, one text field per value.
///
/// Arrays repeat `name[]` and nested objects become `name[key]`.
pub(crate) fn add_json_fields(form: Form, fields: &Value) -> Form {
    let mut pairs = Vec::new();
    if let Some(fields) = fields.as_object() {
        for (name, value) in fields {
            flatten(name.clone(), value, &mut pairs);
        }
    }
    pairs
        .into_iter()
        .fold(form, |form, (name, value)| form.text(name, value))
}

/// Collect the text fields of one JSON value
fn flatten(name: String, value: &Value, pairs: &mut Vec<(String, String)>) {
    match value {
        Value::Null => {}
        Value::String(text) => pairs.push((name, text.clone())),
        Value::Array(items) => {
            for item in items {
                flatten(format!("{name}[]"), item, pairs);
            }
        }
        Value::Object(fields) => {
            for (key, value) in fields {
                flatten(format!("{name}[{key}]"), value, pairs);
            }
        }
        Value::Bool(_) | Value::Number(_) => pairs.push((name, value.to_string())),
    }
}

/// Post a form and return the response of a successful request unread
pub(crate) async fn post_form(
    http_client: &HttpClient,
    path: &str,
    form: Form,
) -> Result<reqwest::Response> {
    let request = http_client
        .client()
        .post(http_client.build_simple_url(path))
        .headers(http_client.build_auth_headers()?)
        .multipart(form);
    let response = http_client.send_streaming(request).await?;
    let status = response.status();
    if status.is_success() {
        Ok(response)
    } else {
        http_client.handle_error_response(response, status).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_values_become_bracketed_fields() {
        let mut pairs = Vec::new();
        flatten(
            "a".into(),
            &json!({"b": "x \"y\"", "c": [1, 2], "d": null, "e": true}),
            &mut pairs,
        );
        let expected = [
            ("a[b]", "x \"y\""),
            ("a[c][]", "1"),
            ("a[c][]", "2"),
            ("a[e]", "true"),
        ];
        assert_eq!(
            pairs,
            expected.map(|(name, value)| (name.to_string(), value.to_string()))
        );
    }

    #[test]
    fn content_type_follows_the_extension() {
        assert_eq!(FilePart::new("a.JPG", "x").mime_type(), "image/jpeg");
        assert_eq!(FilePart::new("a.mp3", "x").mime_type(), "audio/mpeg");
        let part = FilePart::new("clip", "hi").with_mime_type("audio/x-wav");
        assert_eq!(part.to_data_url(), "data:audio/x-wav;base64,aGk=");
        assert_eq!(
            FilePart::new("clip", "hi").mime_type(),
            "application/octet-stream"
        );
    }

    #[test]
    fn empty_files_are_rejected() {
        assert!(
            FilePart::new("a.png", "")
                .add_to(Form::new(), "image")
                .is_err()
        );
    }
}
