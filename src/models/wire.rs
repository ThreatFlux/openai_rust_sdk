//! Macros for wire types: open string enums, replies that keep unknown fields, and
//! requests and settings with a constructor and `with_*` setters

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

/// Type of the fields that this crate doesn't know. An object marked `@secret` holds a
/// credential, so its `Debug` output leaves their values out.
macro_rules! extra_fields {
    () => { serde_json::Map<String, serde_json::Value> };
    (secret) => { $crate::models::shapes::Unmodeled<serde_json::Map<String, serde_json::Value>> };
}

/// A reply object. Fields this crate doesn't know stay in `extra`.
macro_rules! reply {
    ($(#[$meta:meta])* $(@$secret:ident)? $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty,)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        #[allow(clippy::struct_excessive_bools)]
        pub struct $name {
            $($(#[$fmeta])* pub $field: $ty,)+
            /// Fields this version of the crate doesn't know
            #[serde(flatten)]
            pub extra: $crate::models::wire::extra_fields!($($secret)?),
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

/// Defines a settings object whose fields can all be left out.
///
/// The same type is sent and received. Fields are `Option`, or `Change` in the
/// `@nullable` block, where `null` has a meaning of its own. Each one gets a `with_*`
/// method, and a nullable one also a method that sends `null`.
macro_rules! settings {
    (
        $(#[$meta:meta])*
        $(@$secret:ident)? $name:ident {
            $(
                $(#[$fmeta:meta])*
                $field:ident: $ty:ty => $with:ident $([clears $($other:ident)+])?,
            )*
            $( @nullable { $( $(#[$nmeta:meta])* $nfield:ident: $nty:ty => $nwith:ident, $clear:ident, )+ } )?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, PartialEq, $crate::Ser, $crate::De)]
        #[non_exhaustive]
        pub struct $name {
            $(
                $(#[$fmeta])*
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $field: Option<$ty>,
            )*
            $($(
                $(#[$nmeta])*
                #[serde(default, skip_serializing_if = "Change::is_keep")]
                pub $nfield: Change<$nty>,
            )+)?
            /// Fields this SDK doesn't model
            #[serde(flatten)]
            pub extra: $crate::models::wire::extra_fields!($($secret)?),
        }

        impl $name {
            /// Start with every setting left at the API's default
            #[must_use]
            pub fn new() -> Self {
                Self::default()
            }

            $(
                $(#[$fmeta])*
                #[must_use]
                pub fn $with(mut self, value: impl Into<$ty>) -> Self {
                    $($(self.$other = None;)+)?
                    self.$field = Some(value.into());
                    self
                }
            )*
            $($(
                $(#[$nmeta])*
                #[must_use]
                pub fn $nwith(mut self, value: impl Into<$nty>) -> Self {
                    self.$nfield = Change::Set(value.into());
                    self
                }

                #[doc = concat!("Send `null` for `", stringify!($nfield), "`, which turns it off")]
                #[must_use]
                pub fn $clear(mut self) -> Self {
                    self.$nfield = Change::Clear;
                    self
                }
            )+)?
        }
    };
}

/// Defines an object of the server. Fields in the `@optional` block may be missing or `null`.
macro_rules! object {
    (
        $(#[$meta:meta])*
        $(@$secret:ident)? $name:ident {
            $( $(#[$rmeta:meta])* $rfield:ident: $rty:ty, )*
            $( @optional { $( $(#[$ometa:meta])* $ofield:ident: $oty:ty, )+ } )?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, $crate::Ser, $crate::De)]
        #[non_exhaustive]
        pub struct $name {
            $( $(#[$rmeta])* pub $rfield: $rty, )*
            $($(
                $(#[$ometa])*
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $ofield: Option<$oty>,
            )+)?
            /// Fields this SDK doesn't model
            #[serde(flatten)]
            pub extra: $crate::models::wire::extra_fields!($($secret)?),
        }
    };
}

/// Tool settings: `new` takes the `required` fields, and a `with_*` method sets each other
/// one. `text` fields take anything that converts to their type. A method with `[clears ..]`
/// resets the fields that the API doesn't take together with its own.
macro_rules! tool_config {
    (
        $(#[$meta:meta])* $name:ident {
            $(required { $($(#[$rmeta:meta])* $rfield:ident: $rty:ty,)+ })?
            $(text { $(
                $(#[$tmeta:meta])*
                $tfield:ident: $tty:ty => $twith:ident $([clears $($tother:ident)+])?,
            )+ })?
            $(value { $(
                $(#[$ometa:meta])*
                $ofield:ident: $oty:ty => $owith:ident $([clears $($oother:ident)+])?,
            )+ })?
        }
    ) => {
        #[derive(Debug, Clone, $crate::Ser, $crate::De)]
        $(#[$meta])*
        #[non_exhaustive]
        pub struct $name {
            $($($(#[$rmeta])* pub $rfield: $rty,)+)?
            $($(
                $(#[$tmeta])*
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $tfield: Option<$tty>,
            )+)?
            $($(
                $(#[$ometa])*
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $ofield: Option<$oty>,
            )+)?
        }

        #[allow(clippy::new_without_default)]
        impl $name {
            /// Create it from its required fields
            #[must_use]
            pub fn new($($($rfield: impl Into<$rty>,)+)?) -> Self {
                Self {
                    $($($rfield: $rfield.into(),)+)?
                    $($($tfield: None,)+)?
                    $($($ofield: None,)+)?
                }
            }

            $($(
                #[doc = concat!("Set `", stringify!($tfield), "`")]
                #[must_use]
                pub fn $twith(mut self, value: impl Into<$tty>) -> Self {
                    $($(self.$tother = None;)+)?
                    self.$tfield = Some(value.into());
                    self
                }
            )+)?

            $($(
                #[doc = concat!("Set `", stringify!($ofield), "`")]
                #[must_use]
                pub fn $owith(mut self, value: $oty) -> Self {
                    $($(self.$oother = None;)+)?
                    self.$ofield = Some(value);
                    self
                }
            )+)?
        }
    };
}

/// A builder whose methods set one field each and whose `build` makes an `EnhancedTool`
macro_rules! tool_builder {
    (
        $(#[$meta:meta])* $name:ident: $config:ident => $variant:ident {
            $(text { $($tfield:ident: $tty:ty,)+ })?
            $(value { $($ofield:ident: $oty:ty,)+ })?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name {
            /// The settings being built
            config: $config,
        }

        impl $name {
            $($(
                #[doc = concat!("Set `", stringify!($tfield), "`")]
                #[must_use]
                pub fn $tfield(mut self, value: impl Into<$tty>) -> Self {
                    self.config.$tfield = Some(value.into());
                    self
                }
            )+)?

            $($(
                #[doc = concat!("Set `", stringify!($ofield), "`")]
                #[must_use]
                pub fn $ofield(mut self, value: $oty) -> Self {
                    self.config.$ofield = Some(value);
                    self
                }
            )+)?

            /// Finish the tool
            #[must_use]
            pub fn build(self) -> $crate::models::tools::EnhancedTool {
                $crate::models::tools::EnhancedTool::$variant(self.config)
            }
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

pub(crate) use {
    extra_fields, object, open_enum, reply, request, settings, tool_builder, tool_config,
};
