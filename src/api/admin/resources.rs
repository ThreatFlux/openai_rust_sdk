//! Typed handles, one for each kind of administration resource

use super::{AdminApi, ProjectAdmin, checked, list, path_segment};
use crate::api::base::HttpClient;
use crate::error::Result;
use crate::models::admin::{
    AddGroupMemberRequest, AddProjectGroupRequest, AdminApiKey, AdminCertificate, AdminDeleted,
    AdminGroup, AdminGroupRequest, AdminList, AdminRole, ApiKeySettings, AssignRoleRequest,
    AssignedRole, CertificateActivation, CreateAdminApiKeyRequest, CreateExternalKeyRequest,
    CreateExternalStorageRequest, CreateFederationRuleRequest, CreateHealthAlertRuleRequest,
    CreateRoleRequest, CreateWebhookEndpointRequest, CreateWorkloadIdentityProviderRequest,
    DataRetention, ExternalKey, ExternalKeyValidation, ExternalStorage, FederationRule,
    GroupMember, GroupMembership, HealthAlertRule, HostedToolPermissions, ListAdminParams,
    OrganizationProfile, ProjectGroup, ProjectModelPermissions, RoleAssignment,
    RotateWebhookSecretRequest, ServiceTierSettings, SpendAlert, SpendAlertRequest, SpendLimit,
    TestWebhookEndpointRequest, TextWatermarking, ToggleCertificatesRequest,
    UpdateApiKeySettingsRequest, UpdateCertificateRequest, UpdateDataRetentionRequest,
    UpdateFederationRuleRequest, UpdateHealthAlertRuleRequest, UpdateHostedToolPermissionsRequest,
    UpdateModelPermissionsRequest, UpdateOrganizationProfileRequest,
    UpdateOrganizationServiceTiersRequest, UpdateOrganizationTextWatermarkingRequest,
    UpdateProjectServiceTiersRequest, UpdateProjectTextWatermarkingRequest, UpdateRoleRequest,
    UpdateSpendLimitRequest, UpdateWebhookEndpointRequest, UpdateWorkloadIdentityProviderRequest,
    UploadCertificateRequest, WebhookEndpoint, WebhookTestResult, WorkloadIdentityProvider,
};
use reqwest::Method;

/// Generates one operation of a handle
macro_rules! operation {
    (list $noun:literal => $reply:ty) => {
        #[doc = concat!("List: ", $noun, "s")]
        pub async fn list(&self, params: Option<&ListAdminParams>) -> Result<AdminList<$reply>> {
            list(self.http, &self.path, params).await
        }
    };
    (create $noun:literal ($request:ty) => $reply:ty) => {
        #[doc = concat!("Create: ", $noun)]
        pub async fn create(&self, request: &$request) -> Result<$reply> {
            self.http.post(&self.root()?, request).await
        }
    };
    (get $noun:literal => $reply:ty) => {
        #[doc = concat!("Read by ID: ", $noun)]
        pub async fn get(&self, id: impl AsRef<str>) -> Result<$reply> {
            self.http.get(&self.item(id.as_ref())?).await
        }
    };
    (update $noun:literal ($request:ty) => $reply:ty) => {
        #[doc = concat!("Change by ID: ", $noun)]
        pub async fn update(&self, id: impl AsRef<str>, request: &$request) -> Result<$reply> {
            self.http.post(&self.item(id.as_ref())?, request).await
        }
    };
    (delete $noun:literal => $reply:ty) => {
        #[doc = concat!("Delete by ID: ", $noun)]
        pub async fn delete(&self, id: impl AsRef<str>) -> Result<$reply> {
            self.http.delete(&self.item(id.as_ref())?).await
        }
    };
    (validate $noun:literal => $reply:ty) => {
        #[doc = concat!("Check that OpenAI can reach it, by ID: ", $noun)]
        pub async fn validate(&self, id: impl AsRef<str>) -> Result<$reply> {
            let path = format!("{}/validate", self.item(id.as_ref())?);
            let reply = self.http.request(Method::POST, path).send().await?;
            Ok(reply.data)
        }
    };
    (read $noun:literal => $reply:ty) => {
        #[doc = concat!("Read the ", $noun)]
        pub async fn get(&self) -> Result<$reply> {
            self.http.get(&self.root()?).await
        }
    };
    (write $noun:literal ($request:ty) => $reply:ty) => {
        #[doc = concat!("Change the ", $noun)]
        pub async fn update(&self, request: &$request) -> Result<$reply> {
            self.http.post(&self.root()?, request).await
        }
    };
    (reset $noun:literal => $reply:ty) => {
        #[doc = concat!("Delete the ", $noun)]
        pub async fn delete(&self) -> Result<$reply> {
            self.http.delete(&self.root()?).await
        }
    };
}

/// Generates handles from their operations. `read`, `write` and `reset` are for
/// settings, which exist once; the others take an ID.
macro_rules! handles {
    ($(
        $(#[$meta:meta])*
        $name:ident($noun:literal) { $($op:ident $(($request:ty))? => $reply:ty,)+ }
    )+) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name<'a> {
            /// Client that sends the requests
            http: &'a HttpClient,
            /// Path of the resource
            path: String,
        }

        #[allow(dead_code)]
        impl<'a> $name<'a> {
            /// Create the handle for a path
            pub(super) const fn at(http: &'a HttpClient, path: String) -> Self {
                Self { http, path }
            }

            /// Path of the resource, refused if an ID in it is invalid
            fn root(&self) -> Result<String> {
                checked(self.path.clone())
            }

            /// Path of one item
            fn item(&self, id: &str) -> Result<String> {
                checked(format!("{}/{}", self.path, path_segment(id)))
            }

            $(operation!($op $noun $(($request))? => $reply);)+
        }
    )+};
}

handles! {
    /// Admin API keys of the organization. Creating one returns its secret once.
    AdminApiKeys("admin API key") {
        list => AdminApiKey,
        create(CreateAdminApiKeyRequest) => AdminApiKey,
        get => AdminApiKey,
        delete => AdminDeleted,
    }
    /// Groups of the organization
    Groups("group") {
        list => AdminGroup,
        create(AdminGroupRequest) => AdminGroup,
        get => AdminGroup,
        update(AdminGroupRequest) => AdminGroup,
        delete => AdminDeleted,
    }
    /// Members of a group. Creating one adds a user; deleting one removes the user.
    GroupUsers("group member") {
        list => GroupMember,
        create(AddGroupMemberRequest) => GroupMembership,
        get => GroupMember,
        delete => AdminDeleted,
    }
    /// Groups with access to a project. Deleting one removes its access.
    ProjectGroups("project group") {
        list => ProjectGroup,
        create(AddProjectGroupRequest) => ProjectGroup,
        get => ProjectGroup,
        delete => AdminDeleted,
    }
    /// Roles of an organization or project
    Roles("role") {
        list => AdminRole,
        create(CreateRoleRequest) => AdminRole,
        get => AdminRole,
        update(UpdateRoleRequest) => AdminRole,
        delete => AdminDeleted,
    }
    /// Roles assigned to a user or group. Creating one assigns a role; deleting
    /// one takes it away.
    RoleAssignments("role assignment") {
        list => AssignedRole,
        create(AssignRoleRequest) => RoleAssignment,
        get => AssignedRole,
        delete => AdminDeleted,
    }
    /// Mutual TLS certificates of the organization
    Certificates("certificate") {
        list => AdminCertificate,
        create(UploadCertificateRequest) => AdminCertificate,
        get => AdminCertificate,
        update(UpdateCertificateRequest) => AdminCertificate,
        delete => AdminDeleted,
    }
    /// The organization's mutual TLS certificates as seen by one project
    ProjectCertificates("project certificate") {
        list => AdminCertificate,
    }
    /// Spend alerts of an organization or project
    SpendAlerts("spend alert") {
        list => SpendAlert,
        create(SpendAlertRequest) => SpendAlert,
        get => SpendAlert,
        update(SpendAlertRequest) => SpendAlert,
        delete => AdminDeleted,
    }
    /// Hard monthly spend limit of an organization or project
    SpendLimitSetting("hard spend limit") {
        read => SpendLimit,
        write(UpdateSpendLimitRequest) => SpendLimit,
        reset => AdminDeleted,
    }
    /// Data retention of an organization or project
    DataRetentionSetting("data retention") {
        read => DataRetention,
        write(UpdateDataRetentionRequest) => DataRetention,
    }
    /// The organization's profile
    ProfileSetting("organization profile") {
        read => OrganizationProfile,
        write(UpdateOrganizationProfileRequest) => OrganizationProfile,
    }
    /// The organization's API key settings
    ApiKeySetting("API key settings") {
        read => ApiKeySettings,
        write(UpdateApiKeySettingsRequest) => ApiKeySettings,
    }
    /// Service tiers of the organization
    ServiceTierSetting("service tier settings") {
        read => ServiceTierSettings,
        write(UpdateOrganizationServiceTiersRequest) => ServiceTierSettings,
    }
    /// Service tiers of a project
    ProjectServiceTierSetting("service tier settings") {
        read => ServiceTierSettings,
        write(UpdateProjectServiceTiersRequest) => ServiceTierSettings,
    }
    /// Text watermarking of the organization
    TextWatermarkingSetting("text watermarking settings") {
        read => TextWatermarking,
        write(UpdateOrganizationTextWatermarkingRequest) => TextWatermarking,
    }
    /// Text watermarking of a project
    ProjectTextWatermarkingSetting("text watermarking settings") {
        read => TextWatermarking,
        write(UpdateProjectTextWatermarkingRequest) => TextWatermarking,
    }
    /// Models a project may use
    ModelPermissionSetting("model permissions") {
        read => ProjectModelPermissions,
        write(UpdateModelPermissionsRequest) => ProjectModelPermissions,
        reset => AdminDeleted,
    }
    /// Hosted tools a project may use
    HostedToolPermissionSetting("hosted tool permissions") {
        read => HostedToolPermissions,
        write(UpdateHostedToolPermissionsRequest) => HostedToolPermissions,
    }
    /// Webhook endpoints of an organization or project. Creating one returns its
    /// signing secret.
    WebhookEndpoints("webhook endpoint") {
        list => WebhookEndpoint,
        create(CreateWebhookEndpointRequest) => WebhookEndpoint,
        get => WebhookEndpoint,
        update(UpdateWebhookEndpointRequest) => WebhookEndpoint,
        delete => AdminDeleted,
    }
    /// Health alert rules of an organization or project
    HealthAlertRules("health alert rule") {
        list => HealthAlertRule,
        create(CreateHealthAlertRuleRequest) => HealthAlertRule,
        get => HealthAlertRule,
        update(UpdateHealthAlertRuleRequest) => HealthAlertRule,
    }
    /// Workload identity providers of the organization
    WorkloadIdentityProviders("workload identity provider") {
        list => WorkloadIdentityProvider,
        create(CreateWorkloadIdentityProviderRequest) => WorkloadIdentityProvider,
        get => WorkloadIdentityProvider,
        update(UpdateWorkloadIdentityProviderRequest) => WorkloadIdentityProvider,
        delete => AdminDeleted,
    }
    /// Federation rules of a workload identity provider
    FederationRules("federation rule") {
        list => FederationRule,
        create(CreateFederationRuleRequest) => FederationRule,
        get => FederationRule,
        update(UpdateFederationRuleRequest) => FederationRule,
        delete => AdminDeleted,
    }
    /// Encryption keys that you manage in your own cloud account. Deleting one
    /// returns the removed registration.
    ExternalKeys("external key") {
        list => ExternalKey,
        create(CreateExternalKeyRequest) => ExternalKey,
        get => ExternalKey,
        delete => ExternalKey,
        validate => ExternalKeyValidation,
    }
    /// Storage in your own cloud account, connected to projects
    ExternalStorages("external storage configuration") {
        list => ExternalStorage,
        create(CreateExternalStorageRequest) => ExternalStorage,
        get => ExternalStorage,
        delete => AdminDeleted,
        validate => ExternalStorage,
    }
}

/// Generates the calls that switch certificates on and off
macro_rules! certificate_toggles {
    ($($handle:ident)+) => {$(
        impl $handle<'_> {
            /// Activate 1 to 10 certificates
            pub async fn activate(
                &self,
                request: &ToggleCertificatesRequest,
            ) -> Result<CertificateActivation> {
                self.http
                    .post(&format!("{}/activate", self.root()?), request)
                    .await
            }

            /// Deactivate 1 to 10 certificates
            pub async fn deactivate(
                &self,
                request: &ToggleCertificatesRequest,
            ) -> Result<CertificateActivation> {
                self.http
                    .post(&format!("{}/deactivate", self.root()?), request)
                    .await
            }
        }
    )+};
}

certificate_toggles!(Certificates ProjectCertificates);

impl Certificates<'_> {
    /// Read a certificate together with its PEM content
    pub async fn get_with_content(&self, id: impl AsRef<str>) -> Result<AdminCertificate> {
        self.http
            .get_with_query(
                &self.item(id.as_ref())?,
                &[("include".to_string(), "content".to_string())],
            )
            .await
    }
}

impl WebhookEndpoints<'_> {
    /// Replace the signing secret of an endpoint. The reply holds the new one.
    pub async fn rotate_secret(
        &self,
        id: impl AsRef<str>,
        request: &RotateWebhookSecretRequest,
    ) -> Result<WebhookEndpoint> {
        let path = format!("{}/rotate_secret", self.item(id.as_ref())?);
        self.http.post(&path, request).await
    }

    /// Send a sample event to an endpoint
    pub async fn test(
        &self,
        id: impl AsRef<str>,
        request: &TestWebhookEndpointRequest,
    ) -> Result<WebhookTestResult> {
        let path = format!("{}/test", self.item(id.as_ref())?);
        self.http.post(&path, request).await
    }

    /// The event types that endpoints can receive here
    pub async fn event_types(&self) -> Result<AdminList<String>> {
        let path = self
            .path
            .replace("webhook_endpoints", "webhook_event_types");
        self.http.get(&path).await
    }
}

impl HealthAlertRules<'_> {
    /// Delete a rule. It fails if the rule isn't at `expected_version` any more.
    pub async fn delete(&self, id: impl AsRef<str>, expected_version: u64) -> Result<AdminDeleted> {
        let query = [("expected_version".to_string(), expected_version.to_string())];
        let request = self
            .http
            .request(Method::DELETE, self.item(id.as_ref())?)
            .query(query);
        Ok(request.send().await?.data)
    }
}

/// Generates the methods of [`AdminApi`] and [`ProjectAdmin`] that return handles
macro_rules! accessors {
    ($life:lifetime: $($name:ident($($id:ident)?) -> $handle:ident = $path:literal,)+) => {$(
        #[doc = concat!("Handle for `", $path, "`. See [`", stringify!($handle), "`].")]
        #[must_use]
        pub fn $name(&self $(, $id: impl AsRef<str>)?) -> $handle<$life> {
            $(let $id = path_segment($id.as_ref());)?
            $handle::at(self.http(), self.path(&format!($path)))
        }
    )+};
}

impl AdminApi {
    accessors! {
        '_:
        admin_api_keys() -> AdminApiKeys = "organization/admin_api_keys",
        profile() -> ProfileSetting = "organization",
        api_key_settings() -> ApiKeySetting = "organization/api_key_settings",
        service_tier_settings() -> ServiceTierSetting = "organization/service_tier_settings",
        text_watermarking() -> TextWatermarkingSetting = "organization/text_watermarking",
        data_retention() -> DataRetentionSetting = "organization/data_retention",
        spend_limit() -> SpendLimitSetting = "organization/spend_limit",
        spend_alerts() -> SpendAlerts = "organization/spend_alerts",
        groups() -> Groups = "organization/groups",
        group_users(group_id) -> GroupUsers = "organization/groups/{group_id}/users",
        group_roles(group_id) -> RoleAssignments = "organization/groups/{group_id}/roles",
        user_roles(user_id) -> RoleAssignments = "organization/users/{user_id}/roles",
        roles() -> Roles = "organization/roles",
        certificates() -> Certificates = "organization/certificates",
        webhook_endpoints() -> WebhookEndpoints = "organization/webhook_endpoints",
        health_alert_rules() -> HealthAlertRules = "organization/health/alert_rules",
        workload_identity_providers() -> WorkloadIdentityProviders
            = "organization/workload_identity_providers",
        federation_rules(provider_id) -> FederationRules
            = "organization/workload_identity_providers/{provider_id}/federation_rules",
        external_keys() -> ExternalKeys = "organization/external_keys",
        external_storage() -> ExternalStorages = "organization/external_storage",
    }

    /// Webhook endpoints of the project that the client's API key belongs to.
    ///
    /// Unlike the other calls here, this takes a project API key, not an admin key.
    #[must_use]
    pub fn project_webhook_endpoints(&self) -> WebhookEndpoints<'_> {
        WebhookEndpoints::at(self.http(), self.path("webhook_endpoints"))
    }
}

impl<'a> ProjectAdmin<'a> {
    accessors! {
        'a:
        service_tier_settings() -> ProjectServiceTierSetting = "service_tier_settings",
        text_watermarking() -> ProjectTextWatermarkingSetting = "text_watermarking",
        data_retention() -> DataRetentionSetting = "data_retention",
        spend_limit() -> SpendLimitSetting = "spend_limit",
        spend_alerts() -> SpendAlerts = "spend_alerts",
        model_permissions() -> ModelPermissionSetting = "model_permissions",
        hosted_tool_permissions() -> HostedToolPermissionSetting = "hosted_tool_permissions",
        groups() -> ProjectGroups = "groups",
        certificates() -> ProjectCertificates = "certificates",
        health_alert_rules() -> HealthAlertRules = "health/alert_rules",
    }

    /// Roles of the project
    #[must_use]
    pub fn roles(&self) -> Roles<'a> {
        Roles::at(self.http(), self.role_path("roles"))
    }

    /// Project roles assigned to a user
    #[must_use]
    pub fn user_roles(&self, user_id: impl AsRef<str>) -> RoleAssignments<'a> {
        let user_id = path_segment(user_id.as_ref());
        RoleAssignments::at(
            self.http(),
            self.role_path(&format!("users/{user_id}/roles")),
        )
    }

    /// Project roles assigned to a group
    #[must_use]
    pub fn group_roles(&self, group_id: impl AsRef<str>) -> RoleAssignments<'a> {
        let group_id = path_segment(group_id.as_ref());
        RoleAssignments::at(
            self.http(),
            self.role_path(&format!("groups/{group_id}/roles")),
        )
    }
}
