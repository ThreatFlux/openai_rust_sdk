//! Organization profile and the settings of organizations and projects

use crate::models::wire::{open_enum, reply, request};
use crate::{De, Ser};

reply! {
    /// The organization's profile
    OrganizationProfile {
        /// Always `organization`
        object: String,
        /// Organization ID
        id: String,
        /// Unix time in seconds when the organization was created
        created_at: u64,
        /// Display name
        title: Option<String>,
        /// Handle of the organization
        name: Option<String>,
        /// Description
        description: Option<String>,
        /// Whether this is a personal organization
        personal: bool,
    }
}

request! {
    /// Change the organization's profile. Set at least one field.
    UpdateOrganizationProfileRequest {
        optional {
            /// Display name, with at least one character that isn't a space
            title: String => with_title,
            /// Description. An empty string clears it.
            description: String => with_description,
        }
    }
}

/// Whether new API keys of one kind can be created
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De)]
pub struct ApiKeyAllowance {
    /// Whether they can be created
    pub allowed: bool,
}

/// Which kinds of API key can be created in the organization
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
pub struct ApiKeyCreationSettings {
    /// Project keys owned by users
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_owned_project_keys: Option<ApiKeyAllowance>,
    /// Keys of service accounts
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_account_keys: Option<ApiKeyAllowance>,
}

impl ApiKeyCreationSettings {
    /// Start with no setting
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Allow or forbid new project keys owned by users
    #[must_use]
    pub const fn with_user_owned_project_keys(mut self, allowed: bool) -> Self {
        self.user_owned_project_keys = Some(ApiKeyAllowance { allowed });
        self
    }

    /// Allow or forbid new service account keys
    #[must_use]
    pub const fn with_service_account_keys(mut self, allowed: bool) -> Self {
        self.service_account_keys = Some(ApiKeyAllowance { allowed });
        self
    }
}

reply! {
    /// The organization's API key settings
    ApiKeySettings {
        /// Always `organization.api_key_settings`
        object: String,
        /// Which kinds of key can be created
        creation: Option<ApiKeyCreationSettings>,
    }
}

request! {
    /// Change the organization's API key settings
    UpdateApiKeySettingsRequest {
        required {
            /// Kinds of key to allow or forbid. Set at least one.
            creation: ApiKeyCreationSettings,
        }
    }
}

reply! {
    /// How long an API key may live
    ApiKeyExpiryPolicy {
        /// `organization.api_key_expiry_policy` or `project.api_key_expiry_policy`
        object: String,
        /// The limit set at this level, in seconds
        max_expiry_seconds: Option<u64>,
        /// The limit in force, for a project
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effective_max_expiry_seconds: Option<EffectiveApiKeyExpiry>,
    }
}

reply! {
    /// The API key lifetime limit in force for a project
    EffectiveApiKeyExpiry {
        /// Seconds within which a key must expire
        value: u64,
        /// `organization` or `project`, whichever sets the limit
        source: String,
    }
}

open_enum! {
    /// A service tier that can be switched on in addition to the standard one
    OptionalServiceTier {
        /// Flex processing
        Flex => "flex",
        /// Fast processing
        Fast => "fast",
        /// Ultrafast processing
        Ultrafast => "ultrafast",
    }
}

open_enum! {
    /// The tier of requests that leave `service_tier` out or set it to `auto`
    DefaultServiceTier {
        /// Standard processing
        Standard => "standard",
        /// Fast processing
        Fast => "fast",
        /// Scale tier
        Scale => "scale",
    }
}

/// The additional service tiers that requests may use
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(untagged)]
pub enum EnabledServiceTiers {
    /// These tiers. An empty list allows only the standard tier.
    Tiers(Vec<OptionalServiceTier>),
    /// A keyword. The API knows `all`, which includes future tiers.
    Keyword(String),
}

impl EnabledServiceTiers {
    /// Every current and future tier
    #[must_use]
    pub fn all() -> Self {
        Self::Keyword("all".to_string())
    }
}

impl From<Vec<OptionalServiceTier>> for EnabledServiceTiers {
    fn from(tiers: Vec<OptionalServiceTier>) -> Self {
        Self::Tiers(tiers)
    }
}

reply! {
    /// Service tiers of an organization or project
    ServiceTierSettings {
        /// `organization.service_tier_settings` or `project.service_tier_settings`
        object: String,
        /// Tier of requests that don't choose one, for a project
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<DefaultServiceTier>,
        /// Additional tiers that requests may use
        enabled_tiers: EnabledServiceTiers,
    }
}

request! {
    /// Change the organization's service tiers
    UpdateOrganizationServiceTiersRequest {
        required {
            /// Additional tiers that requests may use
            enabled_tiers: EnabledServiceTiers,
        }
    }
}

request! {
    /// Change a project's service tiers. Set at least one field.
    UpdateProjectServiceTiersRequest {
        optional {
            /// Tier of requests that don't choose one
            default: DefaultServiceTier => with_default,
            /// Additional tiers that requests may use
            enabled_tiers: EnabledServiceTiers => with_enabled_tiers,
        }
    }
}

open_enum! {
    /// Where a project's text watermarking settings come from
    TextWatermarkingSource {
        /// The organization's settings
        OrganizationDefault => "organization_default",
        /// The project's own settings
        ProjectOverride => "project_override",
    }
}

reply! {
    /// Models whose text output is watermarked
    TextWatermarking {
        /// `organization.text_watermarking` or `project.text_watermarking`
        object: String,
        /// Where the settings come from, for a project
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<TextWatermarkingSource>,
        /// Models with watermarking on
        enabled_model_ids: Vec<String>,
    }
}

request! {
    /// Change the organization's text watermarking
    UpdateOrganizationTextWatermarkingRequest {
        optional {
            /// The complete list of models, at most 100. An empty list turns watermarking off.
            enabled_model_ids: Vec<String> => with_enabled_model_ids,
        }
    }
}

request! {
    /// Change a project's text watermarking
    UpdateProjectTextWatermarkingRequest {
        optional {
            /// The complete list of models, at most 100. An empty list turns watermarking off.
            enabled_model_ids: Vec<String> => with_enabled_model_ids,
            /// `OrganizationDefault`, without model IDs, goes back to the organization's settings
            source: TextWatermarkingSource => with_source,
        }
    }
}

open_enum! {
    /// How long data is retained and whether abuse monitoring sees it
    DataRetentionType {
        /// A project follows its organization
        OrganizationDefault => "organization_default",
        /// No special retention, for a project
        None => "none",
        /// Zero data retention
        ZeroDataRetention => "zero_data_retention",
        /// Modified abuse monitoring
        ModifiedAbuseMonitoring => "modified_abuse_monitoring",
        /// Enhanced zero data retention
        EnhancedZeroDataRetention => "enhanced_zero_data_retention",
        /// Enhanced modified abuse monitoring
        EnhancedModifiedAbuseMonitoring => "enhanced_modified_abuse_monitoring",
    }
}

reply! {
    /// Data retention of an organization or project
    DataRetention {
        /// `organization.data_retention` or `project.data_retention`
        object: String,
        /// The configured retention
        #[serde(rename = "type")]
        retention_type: DataRetentionType,
    }
}

request! {
    /// Change data retention
    UpdateDataRetentionRequest {
        required {
            /// The retention to apply
            retention_type: DataRetentionType,
        }
    }
}

open_enum! {
    /// Whether a model list allows or denies
    ModelPermissionMode {
        /// Only the listed models can be used
        AllowList => "allow_list",
        /// All but the listed models can be used
        DenyList => "deny_list",
    }
}

reply! {
    /// Models a project may use
    ProjectModelPermissions {
        /// Always `project.model_permissions`
        object: String,
        /// Whether the list allows or denies
        mode: ModelPermissionMode,
        /// The listed models
        model_ids: Vec<String>,
    }
}

request! {
    /// Change the models a project may use
    UpdateModelPermissionsRequest {
        required {
            /// Whether the list allows or denies
            mode: ModelPermissionMode,
            /// The listed models
            model_ids: Vec<String>,
        }
    }
}

/// Whether a hosted tool is enabled
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De)]
pub struct HostedToolPermission {
    /// Whether the project may use the tool
    pub enabled: bool,
}

impl From<bool> for HostedToolPermission {
    fn from(enabled: bool) -> Self {
        Self { enabled }
    }
}

reply! {
    /// Hosted tools a project may use
    HostedToolPermissions {
        /// File search
        file_search: HostedToolPermission,
        /// Web search
        web_search: HostedToolPermission,
        /// Image generation
        image_generation: HostedToolPermission,
        /// Remote MCP servers
        mcp: HostedToolPermission,
        /// Code interpreter
        code_interpreter: HostedToolPermission,
    }
}

request! {
    /// Change the hosted tools a project may use. Tools left out keep their setting.
    UpdateHostedToolPermissionsRequest {
        optional {
            /// File search
            file_search: HostedToolPermission => with_file_search,
            /// Web search
            web_search: HostedToolPermission => with_web_search,
            /// Image generation
            image_generation: HostedToolPermission => with_image_generation,
            /// Remote MCP servers
            mcp: HostedToolPermission => with_mcp,
            /// Code interpreter
            code_interpreter: HostedToolPermission => with_code_interpreter,
        }
    }
}
