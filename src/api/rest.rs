//! Shared plumbing of the newer API clients: escaped paths, beta headers,
//! server-sent events, and the macro that declares simple endpoints

use crate::api::base::{ApiRequest, HttpClient};
use crate::error::{OpenAIError, Result};
use eventsource_stream::{Event, Eventsource};
use futures::{Stream, StreamExt};
use reqwest::Method;
use reqwest::header::{ACCEPT, HeaderValue};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

/// Query parameters
pub type Query = Vec<(String, String)>;

/// Join path segments below `/v1`, escaping each one.
///
/// Empty and dot segments are refused, since they would address another endpoint.
pub fn path(segments: &[&str]) -> Result<String> {
    let mut path = String::from("/v1");
    for segment in segments {
        if matches!(*segment, "" | "." | "..") {
            return Err(OpenAIError::invalid_request(format!(
                "Invalid identifier in request path: {segment:?}"
            )));
        }
        path.push('/');
        for byte in segment.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b':') {
                path.push(char::from(byte));
            } else {
                let _ = write!(path, "%{byte:02X}");
            }
        }
    }
    Ok(path)
}

/// Write a metadata filter as `metadata[key]=value` pairs
pub fn metadata_query(query: &mut Query, metadata: &HashMap<String, String>) {
    query.extend(
        metadata
            .iter()
            .map(|(key, value)| (format!("metadata[{key}]"), value.clone())),
    );
}

/// Name of a file on disk, for upload forms
pub fn file_name(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| OpenAIError::FileError(format!("Invalid file name: {}", path.display())))
}

/// Server-sent events of a response, without pings and the closing `[DONE]`
pub fn events(response: reqwest::Response) -> impl Stream<Item = Result<Event>> + Send {
    response
        .bytes_stream()
        .eventsource()
        .take_while(|event| {
            std::future::ready(!matches!(event, Ok(event) if event.data.trim() == "[DONE]"))
        })
        .filter(|event| std::future::ready(!matches!(event, Ok(event) if event.event == "ping")))
        .map(|event| event.map_err(|error| OpenAIError::streaming(error.to_string())))
}

/// An HTTP client together with the beta header of one API group
#[derive(Clone)]
pub struct Rest {
    /// Client that sends the requests
    http: HttpClient,
    /// `OpenAI-Beta` value for every request
    beta: Option<&'static str>,
}

impl Rest {
    /// Use `http` for an API group
    pub const fn new(http: HttpClient, beta: Option<&'static str>) -> Self {
        Self { http, beta }
    }

    /// The client behind this API group
    pub const fn http_client(&self) -> &HttpClient {
        &self.http
    }

    /// Start a request to a path below `/v1`
    pub fn request(&self, method: Method, segments: &[&str]) -> Result<ApiRequest<'_>> {
        let request = self.http.request(method, path(segments)?);
        Ok(match self.beta {
            Some(beta) => request.beta(beta),
            None => request,
        })
    }

    /// `GET` with query parameters
    pub async fn get<T: DeserializeOwned>(&self, segments: &[&str], query: Query) -> Result<T> {
        let request = self.request(Method::GET, segments)?.query(query);
        Ok(request.send().await?.data)
    }

    /// `POST` with a JSON body
    pub async fn post<T: DeserializeOwned, B: Serialize + Sync + ?Sized>(
        &self,
        segments: &[&str],
        body: &B,
    ) -> Result<T> {
        let request = self.request(Method::POST, segments)?.json(body)?;
        Ok(request.send().await?.data)
    }

    /// `POST` without a body
    pub async fn trigger<T: DeserializeOwned>(&self, segments: &[&str]) -> Result<T> {
        Ok(self.request(Method::POST, segments)?.send().await?.data)
    }

    /// `DELETE`
    pub async fn delete<T: DeserializeOwned>(&self, segments: &[&str]) -> Result<T> {
        Ok(self.request(Method::DELETE, segments)?.send().await?.data)
    }

    /// Send a request whose reply is a stream of server-sent events
    pub async fn stream(
        request: ApiRequest<'_>,
    ) -> Result<impl Stream<Item = Result<Event>> + Send + use<>> {
        let request = request.header(ACCEPT, HeaderValue::from_static("text/event-stream"));
        Ok(events(request.send_raw().await?))
    }
}

/// Declares client methods that map one to one to an endpoint.
///
/// `get`, `trigger` (`POST` without a body) and `delete` take the path IDs only.
/// `list` also takes pagination settings, and `post` a request body.
macro_rules! endpoints {
    ($api:ident { $(
        $(#[$meta:meta])*
        $kind:ident $name:ident($($id:ident),* $(; $body:ty)?) -> $out:ty = [$($segment:expr),+];
    )+ }) => {
        impl $api { $(
            $crate::api::rest::endpoints!(
                @$kind [$(#[$meta])*] $name($($id),* $(; $body)?) -> $out = [$($segment),+]
            );
        )+ }
    };
    (@list [$($meta:tt)*] $name:ident($($id:ident),*) -> $out:ty = [$($segment:expr),+]) => {
        $($meta)*
        pub async fn $name(
            &self,
            $($id: &str,)*
            params: &$crate::api::common::StandardListParams,
        ) -> $crate::error::Result<$out> {
            let query = $crate::api::common::build_list_query_params(params);
            self.rest.get(&[$($segment),+], query).await
        }
    };
    (@post [$($meta:tt)*] $name:ident($($id:ident),*; $body:ty) -> $out:ty = [$($segment:expr),+]) => {
        $($meta)*
        pub async fn $name(&self, $($id: &str,)* request: &$body) -> $crate::error::Result<$out> {
            self.rest.post(&[$($segment),+], request).await
        }
    };
    (@get [$($meta:tt)*] $name:ident($($id:ident),*) -> $out:ty = [$($segment:expr),+]) => {
        $($meta)*
        pub async fn $name(&self, $($id: &str),*) -> $crate::error::Result<$out> {
            self.rest.get(&[$($segment),+], Vec::new()).await
        }
    };
    (@$kind:ident [$($meta:tt)*] $name:ident($($id:ident),*) -> $out:ty = [$($segment:expr),+]) => {
        $($meta)*
        pub async fn $name(&self, $($id: &str),*) -> $crate::error::Result<$out> {
            self.rest.$kind(&[$($segment),+]).await
        }
    };
}

pub(crate) use endpoints;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_segments_are_escaped() {
        assert_eq!(
            path(&["agents", "a/b?c#d é"]).unwrap(),
            "/v1/agents/a%2Fb%3Fc%23d%20%C3%A9"
        );
        // Names of fine-tuned models hold colons, which a path segment may contain
        assert_eq!(path(&["models", "ft:a::b"]).unwrap(), "/v1/models/ft:a::b");
        for bad in ["", ".", ".."] {
            assert!(path(&["agents", bad]).is_err());
        }
    }
}
