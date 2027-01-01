//! Shared shape of server-sent event enums that keep unknown events

use crate::error::{OpenAIError, Result, read_value};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Decode the payload of a known event, without its `type` discriminator
pub fn decode_payload<T: DeserializeOwned>(mut event: Value) -> Result<T> {
    if let Some(fields) = event.as_object_mut() {
        fields.remove("type");
    }
    read_value(&event).map_err(OpenAIError::Json)
}

/// Define an event enum keyed on the JSON `type` field.
///
/// Event types without a variant decode as `Unknown` with their complete JSON.
/// A known event that doesn't match its payload type is an error.
macro_rules! typed_events {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$variant_meta:meta])* $variant:ident($payload:ty) = $tag:literal),* $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        #[non_exhaustive]
        pub enum $name {
            $($(#[$variant_meta])* $variant($payload),)*
            /// An event type this crate has no variant for, with its complete JSON
            Unknown($crate::models::shapes::Unmodeled<serde_json::Value>),
        }

        impl TryFrom<serde_json::Value> for $name {
            type Error = $crate::error::OpenAIError;

            fn try_from(event: serde_json::Value) -> $crate::error::Result<Self> {
                match event.get("type").and_then(serde_json::Value::as_str) {
                    $(Some($tag) => {
                        $crate::models::typed_events::decode_payload(event).map(Self::$variant)
                    })*
                    _ => Ok(Self::Unknown(event.into())),
                }
            }
        }
    };
}

pub(crate) use typed_events;
