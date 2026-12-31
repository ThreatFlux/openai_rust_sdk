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
    /// kind of problem it has, such as "invalid type", but doesn't repeat any of it. It has the
    /// line and column unless the JSON was parsed before, and the name of a missing field where that
    /// certainly comes from the type and not from the reply.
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

/// The text of a JSON error in fixed words, with the line and column if it has them.
///
/// A type can write errors of its own, which may repeat a value of the reply, and nothing tells
/// them from those of serde. So no other part of the text is kept.
pub(crate) fn json_problem(error: &serde_json::Error) -> String {
    if error.is_data() {
        at_place(kind_of_problem(error), error)
    } else {
        error.to_string()
    }
}

/// What is wrong with JSON of the wrong shape, in fixed words
fn kind_of_problem(error: &serde_json::Error) -> &'static str {
    let text = error.to_string();
    let known = DATA_PROBLEMS.iter().find(|start| text.starts_with(*start));
    known.unwrap_or(&"the JSON doesn't fit the expected type")
}

/// Add the line and column of an error, unless the JSON was parsed before
fn at_place(problem: &str, error: &serde_json::Error) -> String {
    match (error.line(), error.column()) {
        (0, _) => problem.to_string(),
        (line, column) => format!("{problem} at line {line} column {column}"),
    }
}

/// Decode a reply. The error doesn't repeat any of it, but names a missing field.
pub(crate) fn read_json<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(text).map_err(|error| {
        if !error.is_data() {
            return error;
        }
        let problem = describe::<T>(&error, serde_json::from_str(text).unwrap_or_default());
        // Any error with a text that ends in a position takes that as its own.
        let in_text = error.line() <= text.lines().count() && error.column() <= text.len();
        serde::de::Error::custom(if in_text {
            at_place(&problem, &error)
        } else {
            problem
        })
    })
}

/// Decode a part of a reply that was parsed before, like [`read_json`]
pub(crate) fn read_value<T: DeserializeOwned>(value: &Value) -> serde_json::Result<T> {
    T::deserialize(value)
        .map_err(|error| serde::de::Error::custom(describe::<T>(&error, value.clone())))
}

/// The kind of a problem, with the name of a missing field if that comes from the type `T`: it
/// does if the type gives the same name for the reply without everything that holds the name.
fn describe<T: DeserializeOwned>(error: &serde_json::Error, mut reply: Value) -> String {
    let problem = kind_of_problem(error);
    let Some(name) = missing_field(error) else {
        return problem.to_string();
    };
    remove(&mut reply, &name.to_lowercase());
    match T::deserialize(&reply) {
        Err(again) if missing_field(&again).as_ref() == Some(&name) => {
            format!("{problem} `{name}`")
        }
        _ => problem.to_string(),
    }
}

/// The name in an error with the text of serde's error about a missing field
fn missing_field(error: &serde_json::Error) -> Option<String> {
    let text = error.to_string();
    let (name, place) = text.strip_prefix("missing field `")?.split_once('`')?;
    (!name.is_empty() && at_place("", error) == place).then(|| name.to_string())
}

/// Remove the keys of a reply that hold a name in lower case, and clear the values that do
fn remove(value: &mut Value, name: &str) {
    let holds = |text: &str| text.to_lowercase().contains(name);
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| remove(item, name)),
        Value::Object(fields) => {
            fields.retain(|key, _| !holds(key));
            fields.values_mut().for_each(|value| remove(value, name));
        }
        Value::String(text) if holds(text) => text.clear(),
        Value::Number(number) if holds(&number.to_string()) => *number = 0.into(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

impl From<serde_json::Error> for OpenAIError {
    fn from(error: serde_json::Error) -> Self {
        if error.is_data() {
            // Reads the position back from the end of the text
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
                "missing field `id` at line 1 column 31",
            ),
            (
                r#"{"id":1,"kind":"image","parts":[{"type":"word","id":"MARKER"}]}"#,
                "missing field `text` at line 1 column 62",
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
        check(error, "missing field `id`");

        // Without the reply, nothing tells whether the name is part of it.
        let error = serde_json::from_value::<Reply>(parsed).unwrap_err();
        assert_eq!(super::json_problem(&error), "missing field");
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
