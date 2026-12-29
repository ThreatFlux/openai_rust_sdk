//! Macros that define tool settings and their builders

/// Tool settings: `new` takes the `required` fields, and a `with_*` method sets each other
/// one. `text` fields take anything that converts to their type.
macro_rules! tool_config {
    (
        $(#[$meta:meta])* $name:ident {
            $(required { $($(#[$rmeta:meta])* $rfield:ident: $rty:ty,)+ })?
            $(text { $($(#[$tmeta:meta])* $tfield:ident: $tty:ty => $twith:ident,)+ })?
            $(value { $($(#[$ometa:meta])* $ofield:ident: $oty:ty => $owith:ident,)+ })?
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
                    self.$tfield = Some(value.into());
                    self
                }
            )+)?

            $($(
                #[doc = concat!("Set `", stringify!($ofield), "`")]
                #[must_use]
                pub fn $owith(mut self, value: $oty) -> Self {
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

pub(super) use {tool_builder, tool_config};
