//! Workload identity federation: identity providers and the rules that map
//! their tokens to service accounts

use crate::models::shapes::Unmodeled;
use crate::models::wire::{reply, request};
use crate::{De, Ser};
use serde_json::{Map, Value};

/// How `OpenAI` gets the keys that verify a provider's tokens
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum WorkloadIdentityVerification {
    /// Through `OpenID` Connect discovery
    Discovery {
        /// Discovery URL. `None` derives it from the issuer.
        discovery_url: Option<String>,
    },
    /// From an uploaded key set
    UploadedJwks {
        /// The JSON Web Key Set
        jwks: Map<String, Value>,
    },
    /// A method this version of the crate doesn't know
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Derives an attribute from the claims of a token
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct AttributeTransformation {
    /// Name of the attribute
    pub attribute: String,
    /// Expression that yields its value
    pub expression: String,
}

reply! {
    /// A workload identity provider
    WorkloadIdentityProvider {
        /// Always `organization.workload_identity_provider`
        object: String,
        /// Provider ID
        id: String,
        /// Kind of provider, `oidc`
        #[serde(rename = "type")]
        provider_type: String,
        /// Name
        name: String,
        /// Issuer of the tokens
        issuer: String,
        /// Expected audience of the tokens
        audience: String,
        /// How tokens are verified
        verification: WorkloadIdentityVerification,
        /// Description
        description: Option<String>,
        /// Derived attributes
        #[serde(default)]
        attribute_transformations: Vec<AttributeTransformation>,
        /// Whether the provider can be used
        enabled: bool,
        /// Unix time in seconds when the provider was created
        created_at: u64,
        /// Unix time in seconds of the last change
        updated_at: u64,
    }
}

request! {
    /// Create an `OpenID` Connect workload identity provider
    CreateWorkloadIdentityProviderRequest {
        required {
            /// Name
            name: String,
            /// Kind of provider. The API supports `oidc`.
            #[serde(rename = "type")]
            provider_type: String,
            /// Issuer of the tokens
            issuer: String,
            /// Expected audience of the tokens
            audience: String,
        }
        optional {
            /// How tokens are verified
            verification: WorkloadIdentityVerification => with_verification,
            /// Description
            description: String => with_description,
            /// Derived attributes
            attribute_transformations: Vec<AttributeTransformation>
                => with_attribute_transformations,
            /// Whether the provider can be used
            enabled: bool => with_enabled,
        }
    }
}

impl CreateWorkloadIdentityProviderRequest {
    /// Create the request for an `OpenID` Connect provider
    #[must_use]
    pub fn oidc(
        name: impl Into<String>,
        issuer: impl Into<String>,
        audience: impl Into<String>,
    ) -> Self {
        Self::new(name, "oidc", issuer, audience)
    }
}

request! {
    /// Change a workload identity provider
    UpdateWorkloadIdentityProviderRequest {
        optional {
            /// New name
            name: String => with_name,
            /// Issuer of the tokens
            issuer: String => with_issuer,
            /// Expected audience of the tokens
            audience: String => with_audience,
            /// How tokens are verified
            verification: WorkloadIdentityVerification => with_verification,
            /// Derived attributes
            attribute_transformations: Vec<AttributeTransformation>
                => with_attribute_transformations,
            /// Whether the provider can be used
            enabled: bool => with_enabled,
        }
        nullable {
            /// Description
            description: String => with_description, clear_description,
        }
    }
}

/// What a federated token may do
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum FederationPermissions {
    /// Everything the service account may do
    ServiceAccountDefault,
    /// Only these scopes
    Restricted {
        /// The scopes
        scopes: Vec<String>,
    },
    /// Permissions this version of the crate doesn't know
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

reply! {
    /// A rule that maps matching tokens to a service account
    FederationRule {
        /// Always `organization.workload_identity_federation_rule`
        object: String,
        /// Rule ID
        id: String,
        /// ID of the provider
        workload_identity_provider_id: String,
        /// Project of the service account
        project_id: String,
        /// The service account that tokens act as
        service_account_id: String,
        /// Name
        name: Option<String>,
        /// Description
        description: Option<String>,
        /// Attribute values a token must have: strings, numbers or booleans
        attribute_matchers: Map<String, Value>,
        /// What the token may do
        permissions: FederationPermissions,
        /// Whether the rule is used
        enabled: bool,
        /// Unix time in seconds when the rule was created
        created_at: u64,
        /// Unix time in seconds of the last change
        updated_at: u64,
    }
}

request! {
    /// Create a federation rule
    CreateFederationRuleRequest {
        required {
            /// Project of the service account
            project_id: String,
            /// The service account that tokens act as
            service_account_id: String,
            /// Attribute values a token must have: strings, numbers or booleans
            attribute_matchers: Map<String, Value>,
        }
        optional {
            /// Name
            name: String => with_name,
            /// Description
            description: String => with_description,
            /// What the token may do
            permissions: FederationPermissions => with_permissions,
            /// Whether the rule is used
            enabled: bool => with_enabled,
        }
    }
}

request! {
    /// Change a federation rule
    UpdateFederationRuleRequest {
        optional {
            /// Attribute values a token must have: strings, numbers or booleans
            attribute_matchers: Map<String, Value> => with_attribute_matchers,
            /// What the token may do
            permissions: FederationPermissions => with_permissions,
            /// Whether the rule is used
            enabled: bool => with_enabled,
        }
        nullable {
            /// Name
            name: String => with_name, clear_name,
            /// Description
            description: String => with_description, clear_description,
        }
    }
}
