//! Building blocks shared by the typed models
//!
//! Besides the public types, this holds the macros that write string enums and
//! builder methods.

use crate::{De, Ser};
use serde_json::{Map, Value};
use std::fmt;

/// One page of a list that is read on with the ID of its last item
#[derive(Debug, Clone, Ser, De)]
#[serde(bound(deserialize = "T: serde::Deserialize<'de>"))]
pub struct Page<T> {
    /// Object type, always `list`
    #[serde(default)]
    pub object: String,
    /// Items on this page
    pub data: Vec<T>,
    /// ID of the first item, absent on an empty page
    #[serde(default)]
    pub first_id: Option<String>,
    /// ID of the last item. Pass it as `after` to read the next page.
    #[serde(default)]
    pub last_id: Option<String>,
    /// Whether another page follows
    #[serde(default)]
    pub has_more: bool,
    /// Fields this SDK doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// One page of a list that is read on with an opaque cursor
#[derive(Debug, Clone, Ser, De)]
#[serde(bound(deserialize = "T: serde::Deserialize<'de>"))]
pub struct CursorPage<T> {
    /// Object type, always `page`
    #[serde(default)]
    pub object: String,
    /// Items on this page. A page can be empty and still have a `next` cursor.
    pub data: Vec<T>,
    /// Cursor of the next page
    #[serde(default)]
    pub next: Option<String>,
    /// Whether another page follows
    #[serde(default)]
    pub has_more: bool,
    /// Fields this SDK doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Confirms that a resource was deleted
#[derive(Debug, Clone, Ser, De)]
pub struct Deleted {
    /// ID of the deleted resource
    pub id: String,
    /// Object type, such as `vault.deleted`. Some endpoints leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<String>,
    /// Whether the resource was deleted
    pub deleted: bool,
    /// Fields this SDK doesn't model
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// A credential. It is sent as plain text but left out of `Debug` output.
#[derive(Clone, PartialEq, Eq, Ser, De)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// Read the credential
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl<T: Into<String>> From<T> for Secret {
    fn from(value: T) -> Self {
        Self(value.into())
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// JSON as sent or received, such as fields and events that this SDK doesn't model.
///
/// It can hold a credential, so `Debug` prints only the names of its fields. It can be used like
/// the JSON value or map inside.
#[derive(Clone, Default, PartialEq, Eq, Ser, De)]
#[serde(transparent)]
pub struct Unmodeled<T>(pub T);

impl<T> From<T> for Unmodeled<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

impl<T: PartialEq> PartialEq<T> for Unmodeled<T> {
    fn eq(&self, other: &T) -> bool {
        self.0 == *other
    }
}

impl<T> std::ops::Deref for Unmodeled<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> std::ops::DerefMut for Unmodeled<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T: serde::Serialize> fmt::Debug for Unmodeled<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = format_args!("***");
        match serde_json::to_value(&self.0) {
            Ok(Value::Object(fields)) => f
                .debug_map()
                .entries(fields.keys().map(|name| (name, &hidden)))
                .finish(),
            _ => f.write_str("***"),
        }
    }
}

/// A request field that can be left out, reset with `null` or set
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Change<T> {
    /// Leave the field as it is, by not sending it
    #[default]
    Keep,
    /// Reset the field to its default, by sending `null`
    Clear,
    /// Replace the value
    Set(T),
}

impl<T> Change<T> {
    /// Whether the field is left as it is
    #[must_use]
    pub const fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }
}

impl<T: serde::Serialize> serde::Serialize for Change<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Set(value) => serializer.serialize_some(value),
            Self::Keep | Self::Clear => serializer.serialize_none(),
        }
    }
}

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Change<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Option::deserialize(deserializer)?.map_or(Self::Clear, Self::Set))
    }
}

/// Defines several enums with [`open_enum`](crate::models::wire::open_enum)
macro_rules! string_enum {
    ($(
        $(#[$meta:meta])*
        pub enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident = $value:literal, )+
        }
    )+) => { $(
        $crate::models::wire::open_enum! {
            $(#[$meta])*
            $name { $( $(#[$variant_meta])* $variant => $value, )+ }
        }
    )+ };
}

/// Defines an untagged enum of plain text or a list, with `From` for both
macro_rules! text_or_list {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $(#[$list_meta:meta])* $list:ident($item:ty),
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, $crate::Ser, $crate::De)]
        #[serde(untagged)]
        #[non_exhaustive]
        pub enum $name {
            /// Plain text
            Text(String),
            $(#[$list_meta])*
            $list(Vec<$item>),
        }

        impl From<&str> for $name {
            fn from(text: &str) -> Self {
                Self::Text(text.to_string())
            }
        }

        impl From<String> for $name {
            fn from(text: String) -> Self {
                Self::Text(text)
            }
        }

        impl From<Vec<$item>> for $name {
            fn from(list: Vec<$item>) -> Self {
                Self::$list(list)
            }
        }
    };
}

/// Defines `with_*` methods for optional fields. `into` accepts anything that
/// converts to the type. `nullable` fields are [`Change`], whose `clear_*` method
/// sends `null`.
macro_rules! setters {
    ($name:ident { $($rest:tt)* }) => {
        impl $name { $crate::models::shapes::setters!(@method $($rest)*); }
    };
    (@method) => {};
    (@method nullable $with:ident $clear:ident($field:ident: into $ty:ty); $($rest:tt)*) => {
        #[doc = concat!("Set `", stringify!($field), "`")]
        #[must_use]
        pub fn $with(mut self, value: impl Into<$ty>) -> Self {
            self.$field = $crate::models::shapes::Change::Set(value.into());
            self
        }
        $crate::models::shapes::setters!(@clear $clear $field);
        $crate::models::shapes::setters!(@method $($rest)*);
    };
    (@method nullable $with:ident $clear:ident($field:ident: $ty:ty); $($rest:tt)*) => {
        #[doc = concat!("Set `", stringify!($field), "`")]
        #[must_use]
        pub fn $with(mut self, value: $ty) -> Self {
            self.$field = $crate::models::shapes::Change::Set(value);
            self
        }
        $crate::models::shapes::setters!(@clear $clear $field);
        $crate::models::shapes::setters!(@method $($rest)*);
    };
    (@method $with:ident($field:ident: into $ty:ty) [after $reset:ident]; $($rest:tt)*) => {
        #[doc = concat!("Set `", stringify!($field), "`")]
        #[must_use]
        pub fn $with(mut self, value: impl Into<$ty>) -> Self {
            self.$reset();
            self.$field = Some(value.into());
            self
        }
        $crate::models::shapes::setters!(@method $($rest)*);
    };
    (@method $with:ident($field:ident: $ty:ty) [after $reset:ident]; $($rest:tt)*) => {
        #[doc = concat!("Set `", stringify!($field), "`")]
        #[must_use]
        pub fn $with(mut self, value: $ty) -> Self {
            self.$reset();
            self.$field = Some(value);
            self
        }
        $crate::models::shapes::setters!(@method $($rest)*);
    };
    (@method $with:ident($field:ident: into $ty:ty); $($rest:tt)*) => {
        #[doc = concat!("Set `", stringify!($field), "`")]
        #[must_use]
        pub fn $with(mut self, value: impl Into<$ty>) -> Self {
            self.$field = Some(value.into());
            self
        }
        $crate::models::shapes::setters!(@method $($rest)*);
    };
    (@method $with:ident($field:ident: $ty:ty); $($rest:tt)*) => {
        #[doc = concat!("Set `", stringify!($field), "`")]
        #[must_use]
        pub fn $with(mut self, value: $ty) -> Self {
            self.$field = Some(value);
            self
        }
        $crate::models::shapes::setters!(@method $($rest)*);
    };
    (@clear $clear:ident $field:ident) => {
        #[doc = concat!("Reset `", stringify!($field), "` to its default by sending `null`")]
        #[must_use]
        pub fn $clear(mut self) -> Self {
            self.$field = $crate::models::shapes::Change::Clear;
            self
        }
    };
}

/// Serde for a tool enum that keeps an object as `Other` when it has settings that its
/// variant without fields would drop
macro_rules! keep_settings {
    ($tool:ident: $($bare:ident)|+) => {
        impl serde::Serialize for $tool {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                Self::serialize(self, serializer)
            }
        }

        impl<'de> serde::Deserialize<'de> for $tool {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = <Value as serde::Deserialize>::deserialize(deserializer)?;
                let tool = Self::deserialize(&raw).map_err(serde::de::Error::custom)?;
                let has_settings = raw.as_object().is_some_and(|fields| fields.len() > 1);
                Ok(match tool {
                    $(Self::$bare)|+ if has_settings => Self::Other(raw.into()),
                    tool => tool,
                })
            }
        }
    };
}

pub(crate) use {keep_settings, setters, string_enum, text_or_list};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    string_enum! {
        /// Example
        pub enum Mode {
            /// One
            One = "one",
        }
    }

    #[test]
    fn string_enums_keep_unknown_values() {
        let modes: Vec<Mode> = serde_json::from_value(json!(["one", "two"])).unwrap();
        assert_eq!(modes, [Mode::One, Mode::Other("two".into())]);
        assert_eq!(modes[1].as_str(), "two");
        assert_eq!(serde_json::to_value(modes).unwrap(), json!(["one", "two"]));
    }

    #[test]
    fn secrets_stay_out_of_debug_output() {
        let secret = Secret::from("hunter2");
        assert_eq!(format!("{secret:?}"), "Secret(***)");
        assert_eq!(secret.expose(), "hunter2");
        assert_eq!(serde_json::to_value(secret).unwrap(), "hunter2");
    }

    #[test]
    fn unmodeled_json_shows_only_the_names_of_its_fields() {
        let raw = json!({"auth": {"token": "hunter2"}});
        let value = Unmodeled::from(raw.clone());
        assert_eq!(format!("{value:?}"), r#"{"auth": ***}"#);
        assert_eq!(value["auth"]["token"], "hunter2");
        assert_eq!(serde_json::to_value(&value).unwrap(), raw);
        assert_eq!(
            serde_json::from_value::<Unmodeled<Value>>(raw).unwrap(),
            value
        );
        for value in [json!("hunter2"), json!(["hunter2"])] {
            assert_eq!(format!("{:?}", Unmodeled(value)), "***");
        }
    }
}
