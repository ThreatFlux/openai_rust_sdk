//! Vaults: credentials an agent session can use without seeing them

use crate::models::shapes::{Change, Secret, Unmodeled, setters, string_enum};
use crate::{De, Ser};
use serde_json::{Map, Value};
use std::collections::HashMap;

string_enum! {
    /// Whether a vault or credential is active or archived.
    pub enum VaultStatus {
        /// `active`.
        Active = "active",
        /// `archived`.
        Archived = "archived",
    }
}

/// A collection of credentials for MCP servers and OpenAI-hosted environments.
#[derive(Debug, Clone, Ser, De)]
pub struct Vault {
    /// The ID of the vault.
    pub id: String,
    /// The object type. Always `vault`.
    pub object: String,
    /// The human-readable name of the vault, if set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Key-value pairs associated with the vault, such as an application or team identifier.
    #[serde(default)]
    pub metadata: HashMap<String, String>,
    /// The Unix timestamp, in seconds, when the vault was created.
    pub created_at: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Parameters for creating a vault to store credentials used by agent tools.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct CreateVaultRequest {
    /// The name is trimmed before storage. It must contain 1 to 256 UTF-8 bytes after trimming.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Key-value pairs to associate with the vault, such as an application or team identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CreateVaultRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    CreateVaultRequest {
        with_name(name: into String);
        with_metadata(metadata: HashMap<String, String>);
    }
}

/// Fields to replace on an active vault.
#[derive(Debug, Clone, Default, Ser)]
#[non_exhaustive]
pub struct UpdateVaultRequest {
    /// Replaces all metadata. Omit to leave unchanged, or pass {} to clear it. Up to 16 string
    /// key-value pairs, with keys up to 64 and values up to 512 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// A replacement name. Omit to leave unchanged, or pass null to clear it. The name is
    /// trimmed before storage. It must contain 1 to 256 UTF-8 bytes after trimming.
    #[serde(skip_serializing_if = "Change::is_keep")]
    pub name: Change<String>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl UpdateVaultRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    UpdateVaultRequest {
        with_metadata(metadata: HashMap<String, String>);
        nullable with_name clear_name(name: into String);
    }
}

/// Destination permissions for an environment-variable credential. These do not grant network
/// access to the environment.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum CredentialNetworking {
    /// Allows substitution for destinations permitted by the environment network policy.
    /// Requires `environment.network.access` to be `restricted`, with explicit
    /// `allowed_domains`.
    #[serde(rename = "unrestricted")]
    Unrestricted,
    /// Allows substitution only for the listed hosts. The environment network policy must also
    /// allow these hosts.
    #[serde(rename = "limited")]
    Limited {
        /// The 1 to 16 distinct allowed hostnames or IPv4 addresses, normalized to lowercase.
        /// Entries contain no scheme, path, port, or wildcard. IPv6 addresses are not
        /// supported.
        #[serde(default)]
        allowed_hosts: Vec<String>,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Client authentication credentials for OAuth token refresh.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum TokenEndpointAuthInput {
    /// Sends the client ID without a client secret.
    #[serde(rename = "none")]
    None,
    /// Sends the client ID and secret using HTTP Basic authentication.
    #[serde(rename = "client_secret_basic")]
    ClientSecretBasic {
        /// The OAuth client secret to store. Never returned in credential resources.
        client_secret: Secret,
    },
    /// Sends the client ID and secret in the token request body.
    #[serde(rename = "client_secret_post")]
    ClientSecretPost {
        /// The OAuth client secret to store. Never returned in credential resources.
        client_secret: Secret,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Client-secret updates that preserve the credential's OAuth authentication method.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum TokenEndpointAuthUpdate {
    /// Updates credentials sent using HTTP Basic authentication.
    #[serde(rename = "client_secret_basic")]
    ClientSecretBasic {
        /// The replacement OAuth client secret. Omit or pass `null` to keep the stored secret.
        /// This secret is never returned in resources.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_secret: Option<Secret>,
    },
    /// Updates credentials sent in the token request body.
    #[serde(rename = "client_secret_post")]
    ClientSecretPost {
        /// The replacement OAuth client secret. Omit or pass `null` to keep the stored secret.
        /// This secret is never returned in resources.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_secret: Option<Secret>,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The client authentication method used for OAuth token refresh.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum TokenEndpointAuth {
    /// Sends the client ID without a client secret.
    #[serde(rename = "none")]
    None,
    /// Sends the client ID and secret using HTTP Basic authentication.
    #[serde(rename = "client_secret_basic")]
    ClientSecretBasic,
    /// Sends the client ID and secret in the token request body.
    #[serde(rename = "client_secret_post")]
    ClientSecretPost,
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Configuration for refreshing the access token of an MCP OAuth credential.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct OauthRefreshInput {
    /// The HTTPS OAuth token endpoint used to exchange the refresh token for a new access
    /// token.
    pub token_endpoint: String,
    /// The OAuth client ID used when requesting a new access token.
    pub client_id: String,
    /// The resource URI to send to the OAuth token endpoint during refresh, if required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    /// Space-separated OAuth scopes to request during refresh, if required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// The refresh token to store. This secret is never returned in credential resources.
    pub refresh_token: Secret,
    /// How the OAuth client authenticates to the token endpoint.
    pub token_endpoint_auth: TokenEndpointAuthInput,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl OauthRefreshInput {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(
        token_endpoint: impl Into<String>,
        client_id: impl Into<String>,
        refresh_token: impl Into<Secret>,
        token_endpoint_auth: TokenEndpointAuthInput,
    ) -> Self {
        Self {
            token_endpoint: token_endpoint.into(),
            client_id: client_id.into(),
            resource: None,
            scope: None,
            refresh_token: refresh_token.into(),
            token_endpoint_auth,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    OauthRefreshInput {
        with_resource(resource: into String);
        with_scope(scope: into String);
    }
}

/// Updates to an MCP credential's existing OAuth refresh configuration.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct OauthRefreshUpdate {
    /// The replacement refresh token. Omit or pass `null` to keep the stored token. This secret
    /// is never returned in resources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<Secret>,
    /// Replacement space-separated OAuth scopes for refresh requests. Omit to keep the scopes,
    /// or pass `null` to stop sending a scope parameter.
    #[serde(default, skip_serializing_if = "Change::is_keep")]
    pub scope: Change<String>,
    /// Client-secret updates for the existing token endpoint authentication method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_endpoint_auth: Option<TokenEndpointAuthUpdate>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl OauthRefreshUpdate {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    OauthRefreshUpdate {
        with_refresh_token(refresh_token: into Secret);
        nullable with_scope clear_scope(scope: into String);
        with_token_endpoint_auth(token_endpoint_auth: TokenEndpointAuthUpdate);
    }
}

/// Configuration used to refresh an MCP OAuth access token, excluding secret values.
#[derive(Debug, Clone, Ser, De)]
pub struct OauthRefresh {
    /// The HTTPS OAuth token endpoint used for refresh.
    pub token_endpoint: String,
    /// The OAuth client ID used when requesting a new access token.
    pub client_id: String,
    /// The resource URI sent to the OAuth token endpoint during refresh, if configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    /// Space-separated OAuth scopes requested during refresh, if configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// How the OAuth client authenticates to the token endpoint, excluding its client secret.
    pub token_endpoint_auth: TokenEndpointAuth,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// An OAuth credential for an HTTPS MCP destination.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct McpOauthCredential {
    /// The HTTPS MCP server URL authorized by this credential.
    pub mcp_server_url: String,
    /// A write-only OAuth access token; never returned by credential resources.
    pub access_token: Secret,
    /// When the OAuth access token expires, as an RFC 3339 timestamp, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    /// Optional refresh configuration for an HTTPS OAuth token endpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<OauthRefreshInput>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl McpOauthCredential {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(mcp_server_url: impl Into<String>, access_token: impl Into<Secret>) -> Self {
        Self {
            mcp_server_url: mcp_server_url.into(),
            access_token: access_token.into(),
            expires_at: None,
            refresh: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    McpOauthCredential {
        with_expires_at(expires_at: into String);
        with_refresh(refresh: OauthRefreshInput);
    }
}

/// Rotate an OAuth credential for an HTTPS MCP destination.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct McpOauthCredentialUpdate {
    /// A write-only replacement OAuth access token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_token: Option<Secret>,
    /// The replacement expiry as an RFC 3339 timestamp, or `null` to clear it. Omitting this
    /// field preserves the expiry unless a new access token is supplied, in which case the
    /// expiry is cleared.
    #[serde(default, skip_serializing_if = "Change::is_keep")]
    pub expires_at: Change<String>,
    /// Optional write-only refresh-token and client-secret updates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<OauthRefreshUpdate>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl McpOauthCredentialUpdate {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    McpOauthCredentialUpdate {
        with_access_token(access_token: into Secret);
        nullable with_expires_at clear_expires_at(expires_at: into String);
        with_refresh(refresh: OauthRefreshUpdate);
    }
}

/// Authentication credentials for an MCP server or an OpenAI-hosted environment.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum CredentialAuthInput {
    /// An OAuth credential for an HTTPS MCP destination.
    #[serde(rename = "mcp_oauth")]
    McpOauth(Box<McpOauthCredential>),
    /// A bearer token for an MCP server, without automatic OAuth refresh.
    #[serde(rename = "static_bearer")]
    StaticBearer {
        /// The HTTPS MCP server URL authorized by this credential.
        mcp_server_url: String,
        /// The bearer token to store. This secret is never returned in credential resources.
        token: Secret,
    },
    /// An HTTP credential for OpenAI-hosted environments only. The sandbox receives an
    /// environment variable containing a placeholder, not the secret. Use the placeholder
    /// unchanged in outgoing requests.
    #[serde(rename = "environment_variable")]
    EnvironmentVariable {
        /// The environment variable name that receives the placeholder, such as
        /// `SERVICE_API_KEY`. Use ASCII letters, digits, and underscores, starting with a
        /// letter or underscore.
        secret_name: String,
        /// The write-only secret to store. Never returned in credential resources or supplied
        /// directly to sandbox code. Must be nonempty and must not contain carriage returns,
        /// newlines, or NUL bytes.
        secret_value: Secret,
        /// The destinations where the proxy can substitute this secret. The environment network
        /// policy must also allow them.
        networking: CredentialNetworking,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Updates to a vault credential without changing its authentication method or destination
/// configuration.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum CredentialAuthUpdate {
    /// Rotate an OAuth credential for an HTTPS MCP destination.
    #[serde(rename = "mcp_oauth")]
    McpOauth(Box<McpOauthCredentialUpdate>),
    /// Replace the bearer token for the credential's MCP server.
    #[serde(rename = "static_bearer")]
    StaticBearer {
        /// The replacement bearer token. This secret is never returned in credential resources.
        token: Secret,
    },
    /// Replace the secret for an OpenAI-hosted environment credential. The environment variable
    /// name and networking configuration remain unchanged.
    #[serde(rename = "environment_variable")]
    EnvironmentVariable {
        /// The write-only replacement secret. Never returned in credential resources or
        /// supplied directly to sandbox code. Must be nonempty and must not contain carriage
        /// returns, newlines, or NUL bytes.
        secret_value: Secret,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// The authentication configuration of a vault credential, excluding secrets.
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum CredentialAuth {
    /// Public metadata for an OAuth credential; tokens and client secrets are never returned.
    #[serde(rename = "mcp_oauth")]
    McpOauth {
        /// The HTTPS MCP server URL authorized by this credential.
        mcp_server_url: String,
        /// When the OAuth access token expires, as an RFC 3339 timestamp, if known.
        #[serde(default)]
        expires_at: Option<String>,
        /// Public refresh metadata without refresh tokens or OAuth client secrets.
        #[serde(default)]
        refresh: Option<OauthRefresh>,
    },
    /// Metadata for a bearer-token credential, without automatic OAuth refresh.
    #[serde(rename = "static_bearer")]
    StaticBearer {
        /// The HTTPS MCP server URL authorized by this credential.
        mcp_server_url: String,
    },
    /// Metadata for an HTTP credential used only in OpenAI-hosted environments. Sandbox code
    /// receives a placeholder. The proxy substitutes the secret for allowed HTTPS destinations
    /// on ports 443 and 8443.
    #[serde(rename = "environment_variable")]
    EnvironmentVariable {
        /// The environment variable name that receives the placeholder in the sandbox.
        secret_name: String,
        /// The destinations where the proxy can substitute the secret, subject to the
        /// environment network policy.
        networking: CredentialNetworking,
    },
    /// A variant this SDK doesn't model, as received.
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Metadata for a stored credential. Secret values are never returned.
#[derive(Debug, Clone, Ser, De)]
pub struct VaultCredential {
    /// The ID of the credential.
    pub id: String,
    /// The object type. Always `vault.credential`.
    pub object: String,
    /// The ID of the vault containing this credential.
    pub vault_id: String,
    /// The human-readable name of the credential.
    pub name: String,
    /// The authentication method and non-secret configuration of the credential.
    pub auth: CredentialAuth,
    /// Application-defined key-value pairs associated with this credential.
    #[serde(default)]
    pub metadata: HashMap<String, String>,
    /// The Unix timestamp, in seconds, when the credential was created.
    pub created_at: u64,
    /// The Unix timestamp, in seconds, when the credential was last updated.
    pub updated_at: u64,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

/// Parameters for storing a credential for an MCP server or an OpenAI-hosted environment.
#[derive(Debug, Clone, Ser, De)]
#[non_exhaustive]
pub struct CreateVaultCredentialRequest {
    /// The name is trimmed before storage. It must contain 1 to 256 UTF-8 bytes after trimming.
    pub name: String,
    /// The authentication method and write-only secret values to store.
    pub auth: CredentialAuthInput,
    /// Up to 16 string key-value pairs, with keys up to 64 and values up to 512 characters.
    /// Defaults to an empty map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl CreateVaultCredentialRequest {
    /// Create it from the required fields.
    #[must_use]
    pub fn new(name: impl Into<String>, auth: CredentialAuthInput) -> Self {
        Self {
            name: name.into(),
            auth,
            metadata: None,
            extra: Unmodeled::default(),
        }
    }
}

setters! {
    CreateVaultCredentialRequest {
        with_metadata(metadata: HashMap<String, String>);
    }
}

/// Metadata, secret, expiry, and OAuth refresh scope updates for an existing vault credential.
/// Supply at least one of `auth` or `metadata`.
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct RotateVaultCredentialRequest {
    /// Replacement values for the credential's existing authentication method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<CredentialAuthUpdate>,
    /// Replaces all metadata. Omit to preserve it, or pass {} to clear it. Up to 16 string
    /// key-value pairs, with keys up to 64 and values up to 512 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Fields this SDK doesn't model.
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}

impl RotateVaultCredentialRequest {
    /// Start empty; every field is optional.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

setters! {
    RotateVaultCredentialRequest {
        with_auth(auth: CredentialAuthUpdate);
        with_metadata(metadata: HashMap<String, String>);
    }
}
