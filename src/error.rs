use thiserror::Error;

/// Errors that can occur when using the `OpenAI` client
#[derive(Error, Debug)]
pub enum OpenAIError {
    /// HTTP request failed
    #[error("HTTP request failed: {0}")]
    Request(#[from] reqwest::Error),

    /// JSON serialization/deserialization failed. If the crate reads the JSON, this names the
    /// field and the position, but doesn't repeat the value.
    #[error("JSON serialization/deserialization failed: {0}")]
    Json(#[source] serde_json::Error),

    /// API returned an error response
    #[error("API returned an error: {status_code} - {message}")]
    Api {
        /// HTTP status code from the API
        status_code: u16,
        /// Error message from the API
        message: String,
    },

    /// Authentication failed (invalid API key, etc.)
    #[error("Authentication failed: {0}")]
    Authentication(String),

    /// Error occurred during streaming
    #[error("Streaming error: {0}")]
    Streaming(String),

    /// Invalid request parameters or format
    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    /// Request timed out
    #[error("Timeout occurred: {0}")]
    Timeout(String),

    /// File operation failed
    #[error("File error: {0}")]
    FileError(String),

    /// HTTP request failed (detailed)
    #[error("Request error: {0}")]
    RequestError(String),

    /// Response parsing failed
    #[error("Parse error: {0}")]
    ParseError(String),

    /// API returned an error with status and message
    #[error("API error: {status} - {message}")]
    ApiError {
        /// HTTP status code
        status: u16,
        /// Error message
        message: String,
    },

    /// Unknown or unexpected error
    #[error("Unknown error: {0}")]
    Unknown(String),
}

/// API error response format
#[derive(serde::Deserialize, Debug)]
pub struct ApiErrorResponse {
    /// The error details
    pub error: ApiError,
}

/// Error details from the API
#[derive(serde::Deserialize, Debug)]
pub struct ApiError {
    /// Human-readable error message
    pub message: String,
    /// Error type classification
    #[serde(rename = "type")]
    pub error_type: Option<String>,
    /// Error code for programmatic handling. Some compatible servers send a number.
    #[serde(default, deserialize_with = "text_or_number")]
    pub code: Option<String>,
}

/// Read a code that is text or a number
fn text_or_number<'de, D>(deserializer: D) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let code = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
    Ok(match code {
        serde_json::Value::String(code) => Some(code),
        serde_json::Value::Number(code) => Some(code.to_string()),
        _ => None,
    })
}

/// Mask API keys, ephemeral keys and webhook secrets in text that goes into an error
pub(crate) fn redact(text: String) -> String {
    if !["sk-", "ek_", "whsec_"]
        .iter()
        .any(|key| text.contains(key))
    {
        return text;
    }
    let is_token = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let mut redacted = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find(is_token) {
        let (before, tail) = rest.split_at(start);
        let (token, mut after) = tail.split_at(tail.find(|c| !is_token(c)).unwrap_or(tail.len()));
        redacted.push_str(before);
        // A webhook secret is Base64, whose slashes JSON may escape.
        let webhook = token.starts_with("whsec_");
        if webhook {
            after =
                after.trim_start_matches(|c| is_token(c) || matches!(c, '+' | '/' | '=' | '\\'));
        }
        let secret = webhook || token.starts_with("sk-") || token.starts_with("ek_");
        redacted.push_str(if secret { "***" } else { token });
        rest = after;
    }
    redacted.push_str(rest);
    redacted
}

/// The text of a JSON error without the value that it found, because that is part of a reply.
/// The expected type, the names of missing fields and the position stay.
pub(crate) fn json_problem(error: &serde_json::Error) -> String {
    let text = error.to_string();
    // The value may hold any words, also those after it, so they are searched from the end.
    let cut = |start: &str, ends: &[&str]| {
        let rest = text.strip_prefix(start)?;
        let end = ends.iter().filter_map(|end| rest.rfind(end)).max()?;
        Some(rest.split_at(end))
    };
    for start in ["invalid type: ", "invalid value: "] {
        if let Some((value, expected)) = cut(start, &[", expected "]) {
            // For example "string \"text\"", "integer `5`" or "null"
            let kind = value.split(['"', '`']).next().unwrap_or_default();
            return format!("{start}{}{expected}", kind.trim_end());
        }
    }
    for start in ["unknown variant", "unknown field"] {
        let found = cut(&format!("{start} `"), &["`, expected ", "`, there are no "]);
        if let Some((_, expected)) = found {
            return format!("{start}{}", &expected[1..]);
        }
    }
    text
}

/// A JSON error whose text is that of [`json_problem`]
pub(crate) fn without_value(error: serde_json::Error) -> serde_json::Error {
    if error.is_data() {
        // Reads the position back from the end of the text
        serde::de::Error::custom(json_problem(&error))
    } else {
        error
    }
}

impl From<serde_json::Error> for OpenAIError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(without_value(error))
    }
}

/// Result type for `OpenAI` operations
pub type Result<T> = std::result::Result<T, OpenAIError>;

impl From<String> for OpenAIError {
    fn from(message: String) -> Self {
        Self::InvalidRequest(message)
    }
}

impl OpenAIError {
    /// Create an API error from a response. Keys and secrets in its message are masked.
    #[must_use]
    pub fn from_api_response(status_code: u16, error_response: ApiErrorResponse) -> Self {
        Self::Api {
            status_code,
            message: redact(error_response.error.message),
        }
    }

    /// Create an authentication error
    pub fn authentication(message: impl Into<String>) -> Self {
        Self::Authentication(message.into())
    }

    /// Create a streaming error. Keys and secrets in the message are masked.
    pub fn streaming(message: impl Into<String>) -> Self {
        Self::Streaming(redact(message.into()))
    }

    /// Create an invalid request error
    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::InvalidRequest(message.into())
    }

    /// Create a validation error
    pub fn validation(message: impl Into<String>) -> Self {
        Self::InvalidRequest(message.into())
    }

    /// Create a network error, as [`Unknown`](Self::Unknown)
    pub fn network(message: impl Into<String>) -> Self {
        Self::Unknown(message.into())
    }

    /// Create an error for a reply that can't be used, as [`ParseError`](Self::ParseError)
    pub fn parsing(message: impl Into<String>) -> Self {
        Self::ParseError(message.into())
    }

    /// Create an API error with status code and message. Keys and secrets in the message are
    /// masked.
    pub fn api_error(status_code: u16, message: impl Into<String>) -> Self {
        Self::Api {
            status_code,
            message: redact(message.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    fn redact(text: &str) -> String {
        super::redact(text.to_string())
    }

    #[test]
    fn json_errors_leave_out_the_value() {
        #[derive(Debug, serde::Deserialize)]
        #[allow(dead_code)]
        struct Reply {
            id: u32,
            kind: Kind,
        }
        #[derive(Debug, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Kind {
            Text,
            Image,
        }
        let problem = |json: &str| {
            let error = serde_json::from_str::<Reply>(json).unwrap_err();
            let place = (error.line(), error.column());
            let text = super::json_problem(&error);
            let error = super::OpenAIError::from(error);
            assert!(!format!("{error:?}").contains("MARKER"), "{error:?}");
            let super::OpenAIError::Json(error) = error else {
                panic!("{error}")
            };
            assert_eq!(error.to_string(), text);
            assert_eq!((error.line(), error.column()), place);
            text
        };
        assert_eq!(
            problem(r#"{"kind":"text","note":"MARKER"}"#),
            "missing field `id` at line 1 column 31"
        );
        assert_eq!(
            problem(r#"{"id":"MARKER, expected \"x\""}"#),
            "invalid type: string, expected u32 at line 1 column 30"
        );
        assert_eq!(
            problem(r#"{"id":-7}"#),
            "invalid value: integer, expected u32 at line 1 column 8"
        );
        assert_eq!(
            problem(r#"{"id":1,"kind":"MARKER`, expected `y"}"#),
            "unknown variant, expected `text` or `image` at line 1 column 37"
        );
        assert_eq!(
            problem(r#"{"id":1"#),
            "EOF while parsing an object at line 1 column 7"
        );
    }

    #[test]
    fn keys_are_masked_and_the_rest_is_kept() {
        assert_eq!(
            redact(r#"{"value":"ek_68af-1_x","key":"sk-proj-1","task":"desk-1 é"}"#),
            r#"{"value":"***","key":"***","task":"desk-1 é"}"#
        );
        assert_eq!(
            redact(r#"{"a":"whsec_c2Vj+mV0/c2V\/y==","b":1} whsec_x"#),
            r#"{"a":"***","b":1} ***"#
        );
        assert_eq!(redact(""), "");
    }
}
