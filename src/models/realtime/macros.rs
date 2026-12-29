//! Macros for the Realtime models

/// Defines a settings object whose fields can all be left out.
///
/// The same type is sent and received. Fields are `Option`, or `Change` in the
/// `@nullable` block, where `null` has a meaning of its own. Each one gets a `with_*`
/// method, and a nullable one also a method that sends `null`.
macro_rules! settings {
    (
        $(#[$meta:meta])*
        $name:ident {
            $( $(#[$fmeta:meta])* $field:ident: $ty:ty => $with:ident, )*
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
            pub extra: Map<String, Value>,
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
        $name:ident {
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
            pub extra: Map<String, Value>,
        }
    };
}

pub(super) use {object, settings};
