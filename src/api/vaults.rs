//! # Vaults API (public beta)
//!
//! Client for vaults, which keep credentials for agent sessions. The API takes
//! secrets but never returns them. Requests carry `OpenAI-Beta: agents=v1`, as
//! vaults are part of the Agents beta.

use crate::api::agents::AGENTS_BETA;
use crate::api::base::HttpClient;
use crate::api::common::{ApiClientConstructors, StandardListParams, build_list_query_params};
use crate::api::rest::{Query, Rest, endpoints, metadata_query};
use crate::error::Result;
use crate::models::shapes::{Deleted, Page};
use crate::models::vaults::{
    CreateVaultCredentialRequest, CreateVaultRequest, RotateVaultCredentialRequest,
    UpdateVaultRequest, Vault, VaultCredential, VaultStatus,
};
use std::collections::HashMap;

/// Vaults API client
#[derive(Clone)]
pub struct VaultsApi {
    /// Sends requests with the beta header
    rest: Rest,
}

impl ApiClientConstructors for VaultsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            rest: Rest::new(http_client, Some(AGENTS_BETA)),
        }
    }
}

/// Settings for listing vaults or credentials
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct ListVaultsParams {
    /// Pagination and order
    pub page: StandardListParams,
    /// Only these states. The API returns all of them by default.
    pub status: Vec<VaultStatus>,
    /// Only entries with all of these metadata pairs
    pub metadata: HashMap<String, String>,
}

impl ListVaultsParams {
    /// List everything with these pagination settings
    #[must_use]
    pub fn new(page: StandardListParams) -> Self {
        Self {
            page,
            ..Self::default()
        }
    }

    /// Also list entries in this state
    #[must_use]
    pub fn with_status(mut self, status: VaultStatus) -> Self {
        self.status.push(status);
        self
    }

    /// Only list entries with this metadata pair. Pairs add up.
    #[must_use]
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Write the settings as query parameters
    fn to_query(&self) -> Query {
        let mut query = build_list_query_params(&self.page);
        let name = if self.status.len() == 1 {
            "status"
        } else {
            "status[]"
        };
        query.extend(
            self.status
                .iter()
                .map(|status| (name.to_string(), status.as_str().to_string())),
        );
        metadata_query(&mut query, &self.metadata);
        query
    }
}

impl VaultsApi {
    /// List vaults
    pub async fn list_vaults(&self, params: &ListVaultsParams) -> Result<Page<Vault>> {
        self.rest.get(&["vaults"], params.to_query()).await
    }

    /// List the credentials of a vault, without their secrets
    pub async fn list_credentials(
        &self,
        vault_id: &str,
        params: &ListVaultsParams,
    ) -> Result<Page<VaultCredential>> {
        self.rest
            .get(&["vaults", vault_id, "credentials"], params.to_query())
            .await
    }
}

endpoints! { VaultsApi {
    /// Create a vault
    post create_vault(; CreateVaultRequest) -> Vault = ["vaults"];
    /// Retrieve a vault
    get retrieve_vault(vault_id) -> Vault = ["vaults", vault_id];
    /// Update the name or metadata of a vault
    post update_vault(vault_id; UpdateVaultRequest) -> Vault = ["vaults", vault_id];
    /// Delete a vault
    delete delete_vault(vault_id) -> Deleted = ["vaults", vault_id];
    /// Add a credential to a vault
    post create_credential(vault_id; CreateVaultCredentialRequest) -> VaultCredential =
        ["vaults", vault_id, "credentials"];
    /// Retrieve a credential, without its secret
    get retrieve_credential(vault_id, credential_id) -> VaultCredential =
        ["vaults", vault_id, "credentials", credential_id];
    /// Replace the secret or metadata of a credential
    post rotate_credential(vault_id, credential_id; RotateVaultCredentialRequest) ->
        VaultCredential = ["vaults", vault_id, "credentials", credential_id];
    /// Delete a credential
    delete delete_credential(vault_id, credential_id) -> Deleted =
        ["vaults", vault_id, "credentials", credential_id];
} }
