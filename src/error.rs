use serde::de::DeserializeOwned;
use serde_json::Value;
use thiserror::Error;

/// Errors that can occur when using the `OpenAI` client
#[derive(Error, Debug)]
pub enum OpenAIError {
    /// HTTP request failed
    #[error("HTTP request failed: {0}")]
    Request(#[from] reqwest::Error),

    /// JSON serialization/deserialization failed. If the crate reads the JSON, this says what
    /// kind of problem it has, such as "missing field", with the line and column if it reads the
    /// text of a reply. It doesn't repeat any of the JSON, and leaves out the names of fields,
    /// because they can come from the reply too.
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

/// What can be wrong with JSON of the wrong shape, by how the text of the error begins
const DATA_PROBLEMS: [&str; 7] = [
    "missing field",
    "duplicate field",
    "unknown field",
    "unknown variant",
    "invalid type",
    "invalid value",
    "invalid length",
];

/// The text of a JSON error in fixed words.
///
/// A type can write errors of its own, which may repeat a value of the reply, also as the name of
/// a field or as a position, and nothing tells them from those of serde. So nothing else is kept.
pub(crate) fn json_problem(error: &serde_json::Error) -> String {
    let text = error.to_string();
    if !error.is_data() {
        return text;
    }
    let known = DATA_PROBLEMS.iter().find(|start| text.starts_with(*start));
    known
        .unwrap_or(&"the JSON doesn't fit the expected type")
        .to_string()
}

/// Decode a reply. The error has the text of [`json_problem`], with the line and column.
pub(crate) fn read_json<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(text).map_err(|error| {
        let (line, column) = (error.line(), error.column());
        // A position that isn't in the reply comes from the text of the error.
        let in_text = line > 0 && line <= text.lines().count() && column <= text.len();
        if !error.is_data() {
            return error;
        }
        let problem = json_problem(&error);
        serde::de::Error::custom(if in_text {
            // Read back from the end of the text
            format!("{problem} at line {line} column {column}")
        } else {
            problem
        })
    })
}

/// Decode a part of a reply that was parsed before. The error has the text of [`json_problem`].
pub(crate) fn read_value<T: DeserializeOwned>(value: &Value) -> serde_json::Result<T> {
    T::deserialize(value).map_err(|error| serde::de::Error::custom(json_problem(&error)))
}

impl From<serde_json::Error> for OpenAIError {
    fn from(error: serde_json::Error) -> Self {
        if error.is_data() {
            Self::Json(serde::de::Error::custom(json_problem(&error)))
        } else {
            Self::Json(error)
        }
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

    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code)]
    struct Reply {
        id: u32,
        kind: Kind,
        #[serde(default)]
        parts: Vec<Part>,
    }

    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Kind {
        Text,
        Image,
    }

    #[derive(Debug, serde::Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case")]
    #[allow(dead_code)]
    enum Part {
        Word { text: String },
    }

    /// Check the text of an error, and that it repeats nothing marked in either form
    fn check(error: serde_json::Error, expected: &str) {
        assert_eq!(error.to_string(), expected);
        assert!(!format!("{error} {error:?}").contains("MARKER"));
        let error = super::OpenAIError::from(error);
        assert!(!format!("{error} {error:?}").contains("MARKER"));
    }

    #[test]
    fn json_errors_do_not_repeat_the_reply() {
        for (json, expected) in [
            (
                r#"{"kind":"text","note":"MARKER"}"#,
                "missing field at line 1 column 31",
            ),
            (
                r#"{"id":1,"kind":"image","parts":[{"type":"word","id":"MARKER"}]}"#,
                "missing field at line 1 column 62",
            ),
            (r#"{"id":"MARKER"}"#, "invalid type at line 1 column 14"),
            (r#"{"id":-7}"#, "invalid value at line 1 column 8"),
            (
                r#"{"id":1,"kind":"MARKER"}"#,
                "unknown variant at line 1 column 23",
            ),
            ("[1", "EOF while parsing a list at line 1 column 2"),
        ] {
            check(super::read_json::<Reply>(json).unwrap_err(), expected);
        }
        let parsed = serde_json::json!({"kind": "text", "note": "MARKER"});
        let error = super::read_value::<Reply>(&parsed).unwrap_err();
        check(error, "missing field");
    }

    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code)]
    struct Custom {
        #[serde(deserialize_with = "refuse")]
        text: String,
    }

    /// Refuse every text, and repeat it as the error
    fn refuse<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(deserializer)?;
        Err(serde::de::Error::custom(text))
    }

    #[test]
    fn errors_that_a_type_wrote_do_not_repeat_the_reply() {
        let other = "the JSON doesn't fit the expected type";
        for (text, expected) in [
            ("can't use MARKER", other),
            ("missing field `MARKER`", "missing field"),
            ("duplicate field `MARKER`", "duplicate field"),
            ("unknown field `a`, expected `MARKER`", "unknown field"),
            ("unknown variant `a`, expected `MARKER`", "unknown variant"),
            ("invalid type: string, expected MARKER", "invalid type"),
            ("invalid value: string, expected MARKER", "invalid value"),
            ("invalid length 3, expected MARKER", "invalid length"),
            (
                "data did not match any variant of untagged enum MARKER",
                other,
            ),
        ] {
            let json = serde_json::json!({ "text": text });
            check(super::read_value::<Custom>(&json).unwrap_err(), expected);

            let json = json.to_string();
            let error = serde_json::from_str::<Custom>(&json).unwrap_err();
            let place = format!(" at line {} column {}", error.line(), error.column());
            let error = super::read_json::<Custom>(&json).unwrap_err();
            check(error, &(expected.to_string() + &place));
        }
        // A place that isn't in the reply is a value of it.
        let json = r#"{"text":"invalid type at line 1 column 4242"}"#;
        check(
            super::read_json::<Custom>(json).unwrap_err(),
            "invalid type",
        );
        // Neither a place in the text nor a key of the reply makes a difference.
        for json in [
            serde_json::json!({"text": "invalid type at line 7 column 7"}),
            serde_json::json!({"text": "invalid type", "MARKER": 1}),
        ] {
            check(
                super::read_value::<Custom>(&json).unwrap_err(),
                "invalid type",
            );
        }
    }

    /// Counts how often it is read, and reports the path in the reply as a missing field
    #[derive(Debug)]
    struct Joined;

    static READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    impl<'de> serde::Deserialize<'de> for Joined {
        fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            READS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let reply = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
            let path: Vec<_> = reply["path"].as_array().into_iter().flatten().collect();
            let path = path.iter().filter_map(|part| part.as_str());
            let name = path.collect::<Vec<_>>().join(".");
            Err(serde::de::Error::custom(format!("missing field `{name}`")))
        }
    }

    #[test]
    fn a_name_that_is_made_from_the_reply_is_left_out() {
        let reads = || READS.swap(0, std::sync::atomic::Ordering::SeqCst);
        let reply = serde_json::json!({"path": ["account", "MARKER"]});
        check(
            super::read_value::<Joined>(&reply).unwrap_err(),
            "missing field",
        );
        assert_eq!(reads(), 1);
        let error = super::read_json::<Joined>(&reply.to_string()).unwrap_err();
        check(error, "missing field");
        assert_eq!(reads(), 1);
        let error = serde_json::from_value::<Joined>(reply).unwrap_err();
        let error = super::OpenAIError::from(error);
        assert!(!format!("{error} {error:?}").contains("account"));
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
