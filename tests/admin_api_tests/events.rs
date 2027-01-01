//! Webhook endpoints, health, safety, usage and costs

use super::*;

#[tokio::test]
async fn webhook_endpoints() {
    let create = CreateWebhookEndpointRequest::new(
        "Alerts",
        "https://example.com/hook",
        strings(&["response.completed"]),
    );
    let created = json!({"name": "Alerts", "url": "https://example.com/hook",
        "event_types": ["response.completed"]});
    let update = UpdateWebhookEndpointRequest::new().with_name("New");
    let rotate = RotateWebhookSecretRequest::new().with_old_secret_active_for_24_hours(true);
    let rotated = json!({"keep_old_secret_active_for_24_hours": true});
    let sample = TestWebhookEndpointRequest::new("response.completed");
    let sampled = json!({"event_type": "response.completed"});
    let id = "webhook_endpoint_id";

    check!("GET /v1/organization/webhook_endpoints", api => api
        .webhook_endpoints()
        .list(None));
    let endpoint = check!(
        "POST /v1/organization/webhook_endpoints",
        created.clone(),
        api => api.webhook_endpoints().create(&create)
    );
    assert!(endpoint.signing_secret.is_some());
    check!(
        "GET /v1/organization/webhook_endpoints/{webhook_endpoint_id}",
        api => api.webhook_endpoints().get(id)
    );
    check!(
        "POST /v1/organization/webhook_endpoints/{webhook_endpoint_id}",
        json!({"name": "New"}),
        api => api.webhook_endpoints().update(id, &update)
    );
    check!(
        "DELETE /v1/organization/webhook_endpoints/{webhook_endpoint_id}",
        api => api.webhook_endpoints().delete(id)
    );
    check!(
        "POST /v1/organization/webhook_endpoints/{webhook_endpoint_id}/rotate_secret",
        rotated.clone(),
        api => api.webhook_endpoints().rotate_secret(id, &rotate)
    );
    check!(
        "POST /v1/organization/webhook_endpoints/{webhook_endpoint_id}/test",
        sampled.clone(),
        api => api.webhook_endpoints().test(id, &sample)
    );
    check!("GET /v1/organization/webhook_event_types", api => api
        .webhook_endpoints()
        .event_types());

    check!("GET /v1/webhook_endpoints", api => api
        .project_webhook_endpoints()
        .list(None));
    check!("POST /v1/webhook_endpoints", created, api => api
        .project_webhook_endpoints()
        .create(&create));
    check!("GET /v1/webhook_endpoints/{webhook_endpoint_id}", api => api
        .project_webhook_endpoints()
        .get(id));
    check!(
        "POST /v1/webhook_endpoints/{webhook_endpoint_id}",
        json!({"name": "New"}),
        api => api.project_webhook_endpoints().update(id, &update)
    );
    check!(
        "DELETE /v1/webhook_endpoints/{webhook_endpoint_id}",
        api => api.project_webhook_endpoints().delete(id)
    );
    check!(
        "POST /v1/webhook_endpoints/{webhook_endpoint_id}/rotate_secret",
        rotated,
        api => api.project_webhook_endpoints().rotate_secret(id, &rotate)
    );
    check!(
        "POST /v1/webhook_endpoints/{webhook_endpoint_id}/test",
        sampled,
        api => api.project_webhook_endpoints().test(id, &sample)
    );
    check!("GET /v1/webhook_event_types", api => api
        .project_webhook_endpoints()
        .event_types());
}

#[tokio::test]
async fn health_and_safety() {
    let condition = HealthAlertCondition::ErrorRate {
        threshold: 0.05,
        window_seconds: 300,
        status_class: Some(ErrorStatusClass::ServerErrors),
        status_codes: None,
    };
    let filters = HealthAlertFilters {
        project_ids: Some(strings(&["proj_1"])),
        ..HealthAlertFilters::default()
    };
    let notifications = HealthAlertNotifications {
        email: Some(HealthAlertEmail {
            enabled: Some(true),
            ..HealthAlertEmail::default()
        }),
        ..HealthAlertNotifications::default()
    };
    let create = CreateHealthAlertRuleRequest::new("Errors", condition)
        .with_filters(filters)
        .with_notifications(notifications);
    let created = json!({"name": "Errors",
        "condition": {"type": "error_rate", "threshold": 0.05, "window_seconds": 300, "status_class": "5xx"},
        "filters": {"project_ids": ["proj_1"]},
        "notifications": {"email": {"enabled": true}}});
    let update = UpdateHealthAlertRuleRequest::new(3_u64).with_enabled(false);
    let updated = json!({"expected_version": 3, "enabled": false});
    let page = ListAdminParams::new().with_filter("page", "p2");
    let (rule, id) = ("alert_rule_id", "project_id");

    check!("GET /v1/organization/health/alerts/{alert_id}", api => api
        .retrieve_health_alert("alert_id"));
    check!(
        "GET /v1/organization/health/alert_rules",
        "page=p2",
        api => api.health_alert_rules().list(Some(&page))
    );
    check!(
        "POST /v1/organization/health/alert_rules",
        created.clone(),
        api => api.health_alert_rules().create(&create)
    );
    check!(
        "GET /v1/organization/health/alert_rules/{alert_rule_id}",
        api => api.health_alert_rules().get(rule)
    );
    check!(
        "POST /v1/organization/health/alert_rules/{alert_rule_id}",
        updated.clone(),
        api => api.health_alert_rules().update(rule, &update)
    );
    check!(
        "DELETE /v1/organization/health/alert_rules/{alert_rule_id}",
        "expected_version=3",
        api => api.health_alert_rules().delete(rule, 3)
    );

    check!(
        "GET /v1/organization/projects/{project_id}/health/alerts/{alert_id}",
        api => api.project(id).retrieve_health_alert("alert_id")
    );
    check!(
        "GET /v1/organization/projects/{project_id}/health/alert_rules",
        api => api.project(id).health_alert_rules().list(None)
    );
    check!(
        "POST /v1/organization/projects/{project_id}/health/alert_rules",
        created,
        api => api.project(id).health_alert_rules().create(&create)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/health/alert_rules/{alert_rule_id}",
        api => api.project(id).health_alert_rules().get(rule)
    );
    check!(
        "POST /v1/organization/projects/{project_id}/health/alert_rules/{alert_rule_id}",
        updated,
        api => api.project(id).health_alert_rules().update(rule, &update)
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/health/alert_rules/{alert_rule_id}",
        "expected_version=3",
        api => api.project(id).health_alert_rules().delete(rule, 3)
    );

    check!("GET /v1/safety/cases/{id}", api => api
        .retrieve_safety_case("id"));
    let alert = check!("GET /v1/safety/alerts/{id}", api => api
        .retrieve_safety_alert("id"));
    assert_eq!(alert.error_type, SafetyAlertErrorType::UnintendedDataAccess);
}

#[tokio::test]
async fn usage_and_costs() {
    /// The usage calls, which differ only in name
    macro_rules! usage {
        ($($op:literal => $call:ident,)+) => {
            $(check!($op, "start_time=10&group_by=model&group_by=batch", api => api
                .$call(10, Some(&[("group_by", "model"), ("group_by", "batch")])));)+
        };
    }
    usage! {
        "GET /v1/organization/usage/completions" => get_completions_usage,
        "GET /v1/organization/usage/embeddings" => get_embeddings_usage,
        "GET /v1/organization/usage/moderations" => get_moderations_usage,
        "GET /v1/organization/usage/images" => get_images_usage,
        "GET /v1/organization/usage/audio_speeches" => get_audio_speeches_usage,
        "GET /v1/organization/usage/audio_transcriptions" => get_audio_transcriptions_usage,
        "GET /v1/organization/usage/vector_stores" => get_vector_stores_usage,
        "GET /v1/organization/usage/code_interpreter_sessions" => get_code_interpreter_usage,
        "GET /v1/organization/usage/file_search_calls" => get_file_search_calls_usage,
        "GET /v1/organization/usage/web_search_calls" => get_web_search_calls_usage,
        "GET /v1/organization/usage/decisions" => get_decisions_usage,
        "GET /v1/organization/costs" => list_costs,
    }
}
