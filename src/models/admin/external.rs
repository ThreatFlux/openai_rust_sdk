//! Encryption keys and storage that you manage in your own cloud account

use crate::models::shapes::{Secret, Unmodeled};
use crate::models::wire::{open_enum, reply, request};
use crate::{De, Ser};
use serde_json::Value;

open_enum! {
    /// What an external key is used for
    ExternalKeyPurpose {
        /// Enterprise key management
        Ekm => "ekm",
        /// Decryption for a payment service provider
        PspDecryption => "psp_decryption",
    }
}

/// Where an external key lives and how `OpenAI` reaches it
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExternalKeyProvider {
    /// AWS Key Management Service
    Aws {
        /// ARN of the role that `OpenAI` assumes
        role_arn: String,
        /// ARN of the master key
        kms_arn: String,
        /// External ID of the assume-role call: your organization ID, or the ID
        /// of a project in it
        external_id: String,
    },
    /// Google Cloud Key Management Service
    Gcp {
        /// Number of the project with `OpenAI`'s workload identity
        workload_identity_project_number: String,
        /// Workload identity pool
        workload_identity_pool_id: String,
        /// Workload identity provider
        workload_identity_provider_id: String,
        /// Name of the project with the key
        kms_project_id: String,
        /// Key ring
        kms_key_ring_name: String,
        /// Key name
        kms_key_name: String,
        /// Region of the key
        kms_key_location: String,
        /// Audience of the identity token: your organization ID, or the ID of a
        /// project in it
        audience: String,
        /// Exact key version. Required for PSP decryption, not accepted for EKM.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kms_key_version: Option<String>,
    },
    /// Azure Key Vault
    Azure {
        /// Tenant UUID
        tenant_id: String,
        /// URI of the vault
        vault_uri: String,
        /// Key name
        key_name: String,
        /// Exact key version. Required for PSP decryption, not accepted for EKM.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key_version: Option<String>,
    },
    /// OCI Vault
    Oci {
        /// Region of the vault
        region: String,
        /// OCID of the vault
        vault_ocid: String,
        /// OCID of the key
        key_ocid: String,
        /// OCID of the exact key version, for PSP decryption
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key_version_ocid: Option<String>,
    },
}

request! {
    /// Register an external key
    CreateExternalKeyRequest {
        required {
            /// Name to tell the key by
            name: String,
            /// Where the key lives
            #[serde(flatten)]
            provider: ExternalKeyProvider,
        }
        optional {
            /// What the key is used for
            purpose: ExternalKeyPurpose => with_purpose,
        }
    }
}

reply! {
    /// A registered external key. The fields of its cloud provider are in
    /// `extra`; [`Self::provider`] reads them.
    ExternalKey {
        /// The object type
        object: String,
        /// ID of the registration
        id: String,
        /// Cloud provider: `aws`, `gcp`, `azure` or `oci`
        #[serde(rename = "type")]
        provider_type: String,
        /// What the key is used for
        #[serde(default, skip_serializing_if = "Option::is_none")]
        purpose: Option<ExternalKeyPurpose>,
        /// Name
        name: String,
        /// Projects that use the key
        api_project_ids: Vec<String>,
        /// Workspace that uses the key
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace_id: Option<String>,
        /// Unix time in seconds when the key was registered
        created_at: u64,
    }
}

impl ExternalKey {
    /// Where the key lives, if the reply holds all fields of a known provider
    #[must_use]
    pub fn provider(&self) -> Option<ExternalKeyProvider> {
        let mut fields = self.extra.0.clone();
        fields.insert("type".to_string(), self.provider_type.clone().into());
        serde_json::from_value(Value::Object(fields)).ok()
    }
}

reply! {
    /// Result of checking an external key
    ExternalKeyValidation {
        /// The status
        status: String,
    }
}

/// Storage to connect to a project
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExternalStorageProviderRequest {
    /// Amazon S3
    Aws {
        /// Bucket
        bucket: String,
        /// ARN of the role that `OpenAI` assumes
        role_arn: String,
    },
    /// Azure Blob Storage
    Azure {
        /// Tenant UUID
        tenant_id: String,
        /// Subscription ID
        subscription_id: String,
        /// Resource group
        resource_group: String,
        /// Storage account
        account_name: String,
        /// Container
        container: String,
    },
    /// Google Cloud Storage
    Gcp {
        /// Bucket
        bucket: String,
        /// Number of the project with `OpenAI`'s workload identity
        workload_identity_project_number: String,
        /// Workload identity pool
        workload_identity_pool_id: String,
        /// Workload identity provider
        workload_identity_provider_id: String,
    },
    /// OCI Object Storage
    Oci {
        /// OCID of the tenancy
        tenancy_ocid: String,
        /// Region
        region: String,
        /// Bucket
        bucket: String,
    },
    /// Your own storage endpoint
    CustomEndpoint {
        /// Base URL, `https` without credentials, query or fragment
        endpoint_url: String,
        /// Geography. Required for a global project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geography: Option<String>,
    },
}

/// Storage connected to a project
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExternalStorageProvider {
    /// Amazon S3
    Aws {
        /// Account ID
        account_id: String,
        /// Region
        region: String,
        /// Bucket
        bucket: String,
        /// ARN of the role that `OpenAI` assumes
        role_arn: String,
        /// External ID of the assume-role call
        external_id: String,
    },
    /// Azure Blob Storage
    Azure {
        /// Tenant UUID
        tenant_id: String,
        /// Subscription ID
        subscription_id: String,
        /// Resource group
        resource_group: String,
        /// Storage account
        account_name: String,
        /// Container
        container: String,
        /// Region
        region: String,
    },
    /// Google Cloud Storage
    Gcp {
        /// Bucket
        bucket: String,
        /// Number of the project with `OpenAI`'s workload identity
        workload_identity_project_number: String,
        /// Workload identity pool
        workload_identity_pool_id: String,
        /// Workload identity provider
        workload_identity_provider_id: String,
        /// Region
        region: String,
        /// Audience of the identity token
        audience: String,
    },
    /// OCI Object Storage
    Oci {
        /// OCID of the tenancy
        tenancy_ocid: String,
        /// Region
        region: String,
        /// Bucket
        bucket: String,
    },
    /// Your own storage endpoint
    CustomEndpoint {
        /// Base URL
        endpoint_url: String,
        /// Hint of the signing secret, to tell secrets apart
        signing_secret_hint: String,
        /// The signing secret. Only in the reply to the create call.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signing_secret: Option<Secret>,
    },
    /// Storage this version of the crate doesn't know
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

open_enum! {
    /// State of external storage
    ExternalStorageStatus {
        /// Not checked yet
        Pending => "pending",
        /// Checked and usable
        Validated => "validated",
        /// Partly failing
        Degraded => "degraded",
        /// Failing
        Unhealthy => "unhealthy",
    }
}

request! {
    /// Connect external storage to a project
    CreateExternalStorageRequest {
        required {
            /// Project ID
            project_id: String,
            /// The storage
            provider: ExternalStorageProviderRequest,
        }
    }
}

reply! {
    /// External storage connected to a project
    ExternalStorage {
        /// Always `organization.external_storage`
        object: String,
        /// Configuration ID
        id: String,
        /// Project ID
        project_id: String,
        /// The storage
        provider: ExternalStorageProvider,
        /// Geography
        geography: String,
        /// State
        status: ExternalStorageStatus,
        /// Unix time in seconds when the storage was connected
        created_at: u64,
    }
}
