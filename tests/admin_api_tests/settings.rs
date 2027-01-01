//! Certificates, settings, spend, external resources and workload identity

use super::*;
use serde_json::Map;

#[tokio::test]
async fn certificates() {
    check!("GET /v1/organization/certificates", api => api
        .certificates()
        .list(None));
    let upload = UploadCertificateRequest::new("PEM").with_name("edge");
    check!(
        "POST /v1/organization/certificates",
        json!({"certificate": "PEM", "name": "edge"}),
        api => api.certificates().create(&upload)
    );
    check!(
        "GET /v1/organization/certificates/{certificate_id}",
        api => api.certificates().get("certificate_id")
    );
    check!(
        "GET /v1/organization/certificates/{certificate_id}",
        "include=content",
        api => api.certificates().get_with_content("certificate_id")
    );
    let rename = UpdateCertificateRequest::new("new");
    check!(
        "POST /v1/organization/certificates/{certificate_id}",
        json!({"name": "new"}),
        api => api.certificates().update("certificate_id", &rename)
    );
    let deleted = check!(
        "DELETE /v1/organization/certificates/{certificate_id}",
        api => api.certificates().delete("certificate_id")
    );
    assert!(deleted.deleted);

    let ids = ToggleCertificatesRequest::new(strings(&["cert_abc"]));
    let body = json!({"certificate_ids": ["cert_abc"]});
    check!(
        "POST /v1/organization/certificates/activate",
        body.clone(),
        api => api.certificates().activate(&ids)
    );
    check!(
        "POST /v1/organization/certificates/deactivate",
        body.clone(),
        api => api.certificates().deactivate(&ids)
    );
    let id = "project_id";
    check!(
        "GET /v1/organization/projects/{project_id}/certificates",
        api => api.project(id).certificates().list(None)
    );
    check!(
        "POST /v1/organization/projects/{project_id}/certificates/activate",
        body.clone(),
        api => api.project(id).certificates().activate(&ids)
    );
    check!(
        "POST /v1/organization/projects/{project_id}/certificates/deactivate",
        body,
        api => api.project(id).certificates().deactivate(&ids)
    );
}

#[tokio::test]
async fn organization_settings() {
    check!("GET /v1/organization", api => api.profile().get());
    let profile = UpdateOrganizationProfileRequest::new()
        .with_title("Example")
        .with_description("");
    check!(
        "POST /v1/organization",
        json!({"title": "Example", "description": ""}),
        api => api.profile().update(&profile)
    );
    check!("GET /v1/organization/api_key_settings", api => api
        .api_key_settings()
        .get());
    let keys = UpdateApiKeySettingsRequest::new(
        ApiKeyCreationSettings::new().with_user_owned_project_keys(false),
    );
    check!(
        "POST /v1/organization/api_key_settings",
        json!({"creation": {"user_owned_project_keys": {"allowed": false}}}),
        api => api.api_key_settings().update(&keys)
    );
    check!("GET /v1/organization/api_key_expiry_policy", api => api
        .api_key_expiry_policy());
    check!("GET /v1/organization/service_tier_settings", api => api
        .service_tier_settings()
        .get());
    let tiers = UpdateOrganizationServiceTiersRequest::new(EnabledServiceTiers::all());
    check!(
        "POST /v1/organization/service_tier_settings",
        json!({"enabled_tiers": "all"}),
        api => api.service_tier_settings().update(&tiers)
    );
    check!("GET /v1/organization/text_watermarking", api => api
        .text_watermarking()
        .get());
    let models = UpdateOrganizationTextWatermarkingRequest::new()
        .with_enabled_model_ids(strings(&["gpt-6.2-sol"]));
    check!(
        "POST /v1/organization/text_watermarking",
        json!({"enabled_model_ids": ["gpt-6.2-sol"]}),
        api => api.text_watermarking().update(&models)
    );
    check!("GET /v1/organization/data_retention", api => api
        .data_retention()
        .get());
    let retention = UpdateDataRetentionRequest::new("zero_data_retention");
    check!(
        "POST /v1/organization/data_retention",
        json!({"retention_type": "zero_data_retention"}),
        api => api.data_retention().update(&retention)
    );
}

#[tokio::test]
async fn project_settings() {
    let id = "project_id";
    check!(
        "GET /v1/organization/projects/{project_id}/api_key_expiry_policy",
        api => api.project(id).api_key_expiry_policy()
    );
    check!(
        "GET /v1/organization/projects/{project_id}/service_tier_settings",
        api => api.project(id).service_tier_settings().get()
    );
    let tiers = UpdateProjectServiceTiersRequest::new()
        .with_default("fast")
        .with_enabled_tiers(vec![OptionalServiceTier::Fast, OptionalServiceTier::Flex]);
    check!(
        "POST /v1/organization/projects/{project_id}/service_tier_settings",
        json!({"default": "fast", "enabled_tiers": ["fast", "flex"]}),
        api => api.project(id).service_tier_settings().update(&tiers)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/text_watermarking",
        api => api.project(id).text_watermarking().get()
    );
    let inherit = UpdateProjectTextWatermarkingRequest::new()
        .with_source(TextWatermarkingSource::OrganizationDefault);
    check!(
        "POST /v1/organization/projects/{project_id}/text_watermarking",
        json!({"source": "organization_default"}),
        api => api.project(id).text_watermarking().update(&inherit)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/data_retention",
        api => api.project(id).data_retention().get()
    );
    let retention = UpdateDataRetentionRequest::new(DataRetentionType::OrganizationDefault);
    check!(
        "POST /v1/organization/projects/{project_id}/data_retention",
        json!({"retention_type": "organization_default"}),
        api => api.project(id).data_retention().update(&retention)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/model_permissions",
        api => api.project(id).model_permissions().get()
    );
    let models = UpdateModelPermissionsRequest::new("allow_list", strings(&["gpt-6-luna"]));
    check!(
        "POST /v1/organization/projects/{project_id}/model_permissions",
        json!({"mode": "allow_list", "model_ids": ["gpt-6-luna"]}),
        api => api.project(id).model_permissions().update(&models)
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/model_permissions",
        api => api.project(id).model_permissions().delete()
    );
    check!(
        "GET /v1/organization/projects/{project_id}/hosted_tool_permissions",
        api => api.project(id).hosted_tool_permissions().get()
    );
    let tools = UpdateHostedToolPermissionsRequest::new().with_mcp(false);
    check!(
        "POST /v1/organization/projects/{project_id}/hosted_tool_permissions",
        json!({"mcp": {"enabled": false}}),
        api => api.project(id).hosted_tool_permissions().update(&tools)
    );
}

#[tokio::test]
async fn spend() {
    let limit =
        UpdateSpendLimitRequest::new(MonthlySpend::usd_cents(10_000)).clear_notification_channel();
    let limit_body = json!({"threshold_amount": 10_000, "currency": "USD", "interval": "month",
        "notification_channel": null});
    let channel =
        SpendNotificationChannel::email(strings(&["a@example.com"])).with_subject_prefix("[AI]");
    let alert = SpendAlertRequest::new(MonthlySpend::usd_cents(500), channel);
    let alert_body = json!({"threshold_amount": 500, "currency": "USD", "interval": "month",
        "notification_channel": {"type": "email", "recipients": ["a@example.com"], "subject_prefix": "[AI]"}});

    check!("GET /v1/organization/spend_limit", api => api
        .spend_limit()
        .get());
    check!(
        "POST /v1/organization/spend_limit",
        limit_body.clone(),
        api => api.spend_limit().update(&limit)
    );
    let deleted = check!("DELETE /v1/organization/spend_limit", api => api
        .spend_limit()
        .delete());
    assert!(deleted.deleted);
    check!("GET /v1/organization/spend_alerts", api => api
        .spend_alerts()
        .list(None));
    check!(
        "POST /v1/organization/spend_alerts",
        alert_body.clone(),
        api => api.spend_alerts().create(&alert)
    );
    check!("GET /v1/organization/spend_alerts/{alert_id}", api => api
        .spend_alerts()
        .get("alert_id"));
    check!(
        "POST /v1/organization/spend_alerts/{alert_id}",
        alert_body.clone(),
        api => api.spend_alerts().update("alert_id", &alert)
    );
    check!("DELETE /v1/organization/spend_alerts/{alert_id}", api => api
        .spend_alerts()
        .delete("alert_id"));

    let id = "project_id";
    check!(
        "GET /v1/organization/projects/{project_id}/spend_limit",
        api => api.project(id).spend_limit().get()
    );
    check!(
        "POST /v1/organization/projects/{project_id}/spend_limit",
        limit_body,
        api => api.project(id).spend_limit().update(&limit)
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/spend_limit",
        api => api.project(id).spend_limit().delete()
    );
    check!(
        "GET /v1/organization/projects/{project_id}/spend_alerts",
        api => api.project(id).spend_alerts().list(None)
    );
    check!(
        "POST /v1/organization/projects/{project_id}/spend_alerts",
        alert_body.clone(),
        api => api.project(id).spend_alerts().create(&alert)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/spend_alerts/{alert_id}",
        api => api.project(id).spend_alerts().get("alert_id")
    );
    check!(
        "POST /v1/organization/projects/{project_id}/spend_alerts/{alert_id}",
        alert_body,
        api => api.project(id).spend_alerts().update("alert_id", &alert)
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/spend_alerts/{alert_id}",
        api => api.project(id).spend_alerts().delete("alert_id")
    );
}

#[tokio::test]
async fn workload_identity() {
    let (provider, rule) = (
        "workload_identity_provider_id",
        "workload_identity_federation_rule_id",
    );
    check!("GET /v1/organization/workload_identity_providers", api => api.workload_identity_providers().list(None));
    let create =
        CreateWorkloadIdentityProviderRequest::oidc("CI", "https://issuer.example", "openai")
            .with_verification(WorkloadIdentityVerification::Discovery {
                discovery_url: None,
            });
    check!(
        "POST /v1/organization/workload_identity_providers",
        json!({"name": "CI", "type": "oidc", "issuer": "https://issuer.example", "audience": "openai",
            "verification": {"type": "discovery", "discovery_url": null}}),
        api => api.workload_identity_providers().create(&create)
    );
    check!(
        "GET /v1/organization/workload_identity_providers/{workload_identity_provider_id}",
        api => api.workload_identity_providers().get(provider)
    );
    let update = UpdateWorkloadIdentityProviderRequest::new()
        .with_enabled(false)
        .clear_description();
    check!(
        "POST /v1/organization/workload_identity_providers/{workload_identity_provider_id}",
        json!({"enabled": false, "description": null}),
        api => api.workload_identity_providers().update(provider, &update)
    );
    check!(
        "DELETE /v1/organization/workload_identity_providers/{workload_identity_provider_id}",
        api => api.workload_identity_providers().delete(provider)
    );

    let filter = ListAdminParams::new().with_filter("service_account_id", "sa_1");
    check!(
        "GET /v1/organization/workload_identity_providers/{workload_identity_provider_id}/federation_rules",
        "service_account_id=sa_1",
        api => api.federation_rules(provider).list(Some(&filter))
    );
    let matchers = Map::from_iter([("repository".to_string(), json!("example/app"))]);
    let create = CreateFederationRuleRequest::new("proj_1", "sa_1", matchers).with_permissions(
        FederationPermissions::Restricted {
            scopes: strings(&["api.model.request"]),
        },
    );
    check!(
        "POST /v1/organization/workload_identity_providers/{workload_identity_provider_id}/federation_rules",
        json!({"project_id": "proj_1", "service_account_id": "sa_1",
            "attribute_matchers": {"repository": "example/app"},
            "permissions": {"type": "restricted", "scopes": ["api.model.request"]}}),
        api => api.federation_rules(provider).create(&create)
    );
    check!(
        "GET /v1/organization/workload_identity_providers/{workload_identity_provider_id}/federation_rules/{workload_identity_federation_rule_id}",
        api => api.federation_rules(provider).get(rule)
    );
    let update = UpdateFederationRuleRequest::new()
        .with_permissions(FederationPermissions::ServiceAccountDefault);
    check!(
        "POST /v1/organization/workload_identity_providers/{workload_identity_provider_id}/federation_rules/{workload_identity_federation_rule_id}",
        json!({"permissions": {"type": format!("{ACCOUNT_KIND}_default")}}),
        api => api.federation_rules(provider).update(rule, &update)
    );
    check!(
        "DELETE /v1/organization/workload_identity_providers/{workload_identity_provider_id}/federation_rules/{workload_identity_federation_rule_id}",
        api => api.federation_rules(provider).delete(rule)
    );
}

#[tokio::test]
async fn external_keys_and_storage() {
    let (key, storage) = ("external_key_id", "external_storage_id");
    let filter = ListAdminParams::new().with_filter("purpose", "ekm");
    check!("GET /v1/organization/external_keys", "purpose=ekm", api => api.external_keys().list(Some(&filter)));
    let aws = ExternalKeyProvider::Aws {
        role_arn: "role".to_string(),
        kms_arn: "kms".to_string(),
        external_id: "org_1".to_string(),
    };
    let create = CreateExternalKeyRequest::new("Main", aws).with_purpose(ExternalKeyPurpose::Ekm);
    check!(
        "POST /v1/organization/external_keys",
        json!({"name": "Main", "type": "aws", "role_arn": "role", "kms_arn": "kms",
            "external_id": "org_1", "purpose": "ekm"}),
        api => api.external_keys().create(&create)
    );
    check!(
        "GET /v1/organization/external_keys/{external_key_id}",
        api => api.external_keys().get(key)
    );
    check!(
        "DELETE /v1/organization/external_keys/{external_key_id}",
        api => api.external_keys().delete(key)
    );
    check!(
        "POST /v1/organization/external_keys/{external_key_id}/validate",
        api => api.external_keys().validate(key)
    );

    check!("GET /v1/organization/external_storage", api => api
        .external_storage()
        .list(None));
    let provider = ExternalStorageProviderRequest::Aws {
        bucket: "data".to_string(),
        role_arn: "role".to_string(),
    };
    let create = CreateExternalStorageRequest::new("proj_1", provider);
    check!(
        "POST /v1/organization/external_storage",
        json!({"project_id": "proj_1", "provider": {"type": "aws", "bucket": "data", "role_arn": "role"}}),
        api => api.external_storage().create(&create)
    );
    let azure = check!(
        "GET /v1/organization/external_storage/{external_storage_id}",
        api => api.external_storage().get(storage)
    );
    assert!(matches!(
        azure.provider,
        ExternalStorageProvider::Azure { .. }
    ));
    check!(
        "DELETE /v1/organization/external_storage/{external_storage_id}",
        api => api.external_storage().delete(storage)
    );
    check!(
        "POST /v1/organization/external_storage/{external_storage_id}/validate",
        api => api.external_storage().validate(storage)
    );
}
