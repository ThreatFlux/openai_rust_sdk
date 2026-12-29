//! Macros for wire types: open string enums, replies that keep unknown fields,
//! and requests with a constructor and `with_*` setters

/// A string enum that keeps values it doesn't know in `Other`
macro_rules! open_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $wire:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        #[non_exhaustive]
        pub enum $name {
            $($(#[$vmeta])* #[serde(rename = $wire)] $variant,)+
            /// A value this version of the crate doesn't know
            #[serde(untagged)]
            Other(String),
        }

        impl $name {
            /// The value as sent on the wire
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $wire,)+
                    Self::Other(value) => value,
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                match value {
                    $($wire => Self::$variant,)+
                    other => Self::Other(other.to_string()),
                }
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self::from(value.as_str())
            }
        }
    };
}

/// A reply object. Fields this crate doesn't know stay in `extra`.
macro_rules! reply {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty,)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        #[allow(clippy::struct_excessive_bools)]
        pub struct $name {
            $($(#[$fmeta])* pub $field: $ty,)+
            /// Fields this version of the crate doesn't know
            #[serde(flatten)]
            pub extra: serde_json::Map<String, serde_json::Value>,
        }
    };
}

/// A request object: `new` takes the required fields, `with_*` sets an optional
/// one, and a `clear_*` method sends `null` to reset a value.
macro_rules! request {
    (
        $(#[$meta:meta])* $name:ident {
            $(required { $($(#[$rmeta:meta])* $rfield:ident: $rty:ty,)+ })?
            $(optional { $($(#[$ometa:meta])* $ofield:ident: $oty:ty => $owith:ident,)+ })?
            $(nullable { $($(#[$nmeta:meta])* $nfield:ident: $nty:ty => $nwith:ident, $nclear:ident,)+ })?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, serde::Serialize)]
        #[non_exhaustive]
        #[allow(clippy::option_option)]
        pub struct $name {
            $($($(#[$rmeta])* pub $rfield: $rty,)+)?
            $($(
                $(#[$ometa])*
                #[serde(skip_serializing_if = "Option::is_none")]
                pub $ofield: Option<$oty>,
            )+)?
            $($(
                $(#[$nmeta])*
                #[serde(skip_serializing_if = "Option::is_none")]
                pub $nfield: Option<Option<$nty>>,
            )+)?
        }

        #[allow(clippy::new_without_default)]
        impl $name {
            /// Create the request from its required fields
            #[must_use]
            pub fn new($($($rfield: impl Into<$rty>,)+)?) -> Self {
                Self {
                    $($($rfield: $rfield.into(),)+)?
                    $($($ofield: None,)+)?
                    $($($nfield: None,)+)?
                }
            }

            $($(
                $(#[$ometa])*
                #[must_use]
                pub fn $owith(mut self, value: impl Into<$oty>) -> Self {
                    self.$ofield = Some(value.into());
                    self
                }
            )+)?

            $($(
                $(#[$nmeta])*
                #[must_use]
                pub fn $nwith(mut self, value: impl Into<$nty>) -> Self {
                    self.$nfield = Some(Some(value.into()));
                    self
                }

                #[doc = concat!("Send `null` for `", stringify!($nfield), "` to reset it")]
                #[must_use]
                pub fn $nclear(mut self) -> Self {
                    self.$nfield = Some(None);
                    self
                }
            )+)?
        }
    };
}

/// Read `null` as the default value, for collections the API may send as `null`
pub fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + serde::Deserialize<'de>,
{
    Ok(<Option<T> as serde::Deserialize>::deserialize(deserializer)?.unwrap_or_default())
}

pub(crate) use {open_enum, reply, request};
