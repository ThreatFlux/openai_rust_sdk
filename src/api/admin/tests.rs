use super::*;

#[test]
fn test_admin_api_creation() {
    let api = AdminApi::new("test-key").unwrap();
    assert_eq!(api.client.base_url(), "https://api.openai.com");
}

#[test]
fn test_admin_api_creation_with_base_url() {
    let api = AdminApi::new_with_base_url("test-key", "https://custom.api.com").unwrap();
    assert_eq!(api.client.base_url(), "https://custom.api.com");
}

#[test]
fn test_admin_api_empty_key_fails() {
    let result = AdminApi::new("");
    assert!(result.is_err());
}

#[test]
fn test_build_admin_list_params_all() {
    let params = ListAdminParams {
        limit: Some(50),
        after: Some("cursor-a".to_string()),
        before: Some("cursor-b".to_string()),
        ..ListAdminParams::default()
    };
    let query = list_query(&params);
    assert_eq!(query.len(), 3);
    assert_eq!(query[0], ("limit".to_string(), "50".to_string()));
    assert_eq!(query[1], ("after".to_string(), "cursor-a".to_string()));
    assert_eq!(query[2], ("before".to_string(), "cursor-b".to_string()));
}

#[test]
fn test_build_admin_list_params_empty() {
    let params = ListAdminParams::default();
    let query = list_query(&params);
    assert_eq!(query.len(), 0);
}

#[test]
fn test_build_admin_list_params_partial() {
    let params = ListAdminParams {
        limit: Some(10),
        ..ListAdminParams::default()
    };
    let query = list_query(&params);
    assert_eq!(query.len(), 1);
    assert_eq!(query[0].1, "10");
}

#[test]
fn test_create_invite_request_serialization() {
    let req = CreateInviteRequest::new("test@example.com", "reader");
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["email"], "test@example.com");
    assert_eq!(json["role"], "reader");
}

#[test]
fn test_invite_deserialization() {
    let json = r#"{
        "object": "organization.invite",
        "id": "invite-1",
        "email": "user@test.com",
        "role": "owner",
        "status": "pending",
        "created_at": 1700000000,
        "expires_at": 1700086400
    }"#;
    let invite: Invite = serde_json::from_str(json).unwrap();
    assert_eq!(invite.id, "invite-1");
    assert_eq!(invite.email, "user@test.com");
    assert_eq!(invite.status, "pending");
    assert!(invite.accepted_at.is_none());
}

#[test]
fn test_user_deserialization() {
    let json = r#"{
        "object": "organization.user",
        "id": "user-1",
        "name": "Alice",
        "email": "alice@test.com",
        "role": "owner",
        "added_at": 1700000000
    }"#;
    let user: User = serde_json::from_str(json).unwrap();
    assert_eq!(user.name.as_deref(), Some("Alice"));
    assert_eq!(user.role.as_deref(), Some("owner"));
}

#[test]
fn test_project_deserialization() {
    let json = r#"{
        "object": "organization.project",
        "id": "proj-1",
        "name": "My Project",
        "created_at": 1700000000,
        "status": "active"
    }"#;
    let project: Project = serde_json::from_str(json).unwrap();
    assert_eq!(project.name.as_deref(), Some("My Project"));
    assert_eq!(project.status.as_deref(), Some("active"));
    assert!(project.archived_at.is_none());
}

#[test]
fn test_update_user_request() {
    let req = UpdateUserRequest::new("reader");
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["role"], "reader");
}

#[test]
fn test_create_project_request() {
    let req = CreateProjectRequest::new("New Project");
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["name"], "New Project");
}

#[test]
fn test_update_project_request() {
    let req = UpdateProjectRequest::new("Renamed");
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["name"], "Renamed");
}

#[test]
fn test_project_user_deserialization() {
    let json = r#"{
        "object": "organization.project.user",
        "id": "user-1",
        "name": "Bob",
        "email": "bob@test.com",
        "role": "member",
        "added_at": 1700000000
    }"#;
    let pu: ProjectUser = serde_json::from_str(json).unwrap();
    assert_eq!(pu.name.as_deref(), Some("Bob"));
    assert_eq!(pu.role, "member");
}

#[test]
fn test_create_project_user_request() {
    let req = CreateProjectUserRequest::new("user-1", "member");
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["user_id"], "user-1");
    assert_eq!(json["role"], "member");
}

#[test]
fn test_create_project_service_account_request() {
    let req = CreateProjectServiceAccountRequest::new("my-sa");
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["name"], "my-sa");
}

#[test]
fn test_update_project_rate_limit_request_partial() {
    let req = UpdateProjectRateLimitRequest {
        max_requests_per_1_minute: Some(1000),
        max_tokens_per_1_minute: None,
        max_images_per_1_minute: None,
        max_audio_megabytes_per_1_minute: None,
        max_requests_per_1_day: Some(50000),
        ..UpdateProjectRateLimitRequest::default()
    };
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["max_requests_per_1_minute"], 1000);
    assert_eq!(json["max_requests_per_1_day"], 50000);
    assert!(json.get("max_tokens_per_1_minute").is_none());
}

#[test]
fn test_project_rate_limit_deserialization() {
    let json = r#"{
        "object": "project.rate_limit",
        "id": "rl-1",
        "model": "gpt-4",
        "max_requests_per_1_minute": 500,
        "max_tokens_per_1_minute": 100000
    }"#;
    let rl: ProjectRateLimit = serde_json::from_str(json).unwrap();
    assert_eq!(rl.model, "gpt-4");
    assert_eq!(rl.max_requests_per_1_minute, 500);
    assert!(rl.max_images_per_1_minute.is_none());
}

#[test]
fn test_usage_response_deserialization() {
    let json = r#"{
        "object": "page",
        "data": [{
            "object": "bucket",
            "start_time": 1700000000,
            "end_time": 1700003600,
            "results": []
        }],
        "has_more": false
    }"#;
    let resp: UsageResponse = serde_json::from_str(json).unwrap();
    assert_eq!(resp.data.len(), 1);
    assert!(!resp.has_more);
    assert!(resp.next_page.is_none());
}

#[test]
fn test_delete_response_types() {
    let inv_del: InviteDeleteResponse = serde_json::from_str(
        r#"{"object": "organization.invite.deleted", "id": "inv-1", "deleted": true}"#,
    )
    .unwrap();
    assert!(inv_del.deleted);

    let user_del: UserDeleteResponse = serde_json::from_str(
        r#"{"object": "organization.user.deleted", "id": "u-1", "deleted": true}"#,
    )
    .unwrap();
    assert!(user_del.deleted);

    let pu_del: ProjectUserDeleteResponse = serde_json::from_str(
        r#"{"object": "organization.project.user.deleted", "id": "u-2", "deleted": true}"#,
    )
    .unwrap();
    assert!(pu_del.deleted);

    let sa_del: ProjectServiceAccountDeleteResponse = serde_json::from_str(
        r#"{"object": "organization.project.service_account.deleted", "id": "sa-1", "deleted": true}"#,
    )
    .unwrap();
    assert!(sa_del.deleted);

    let key_del: ProjectApiKeyDeleteResponse = serde_json::from_str(
        r#"{"object": "organization.project.api_key.deleted", "id": "key-1", "deleted": true}"#,
    )
    .unwrap();
    assert!(key_del.deleted);
}

#[test]
fn test_list_audit_logs_params_default() {
    let params = ListAuditLogsParams::default();
    let json = serde_json::to_value(&params).unwrap();
    assert_eq!(json, serde_json::json!({}));
}

#[test]
fn test_project_api_key_deserialization() {
    let json = r#"{
        "object": "organization.project.api_key",
        "redacted_value": "sk-...abc",
        "name": "Test Key",
        "created_at": 1700000000,
        "id": "key-1",
        "owner": {"type": "user"}
    }"#;
    let key: ProjectApiKey = serde_json::from_str(json).unwrap();
    assert_eq!(key.redacted_value, "sk-...abc");
    assert_eq!(key.name, Some("Test Key".to_string()));
}

#[test]
fn test_paginated_list_types() {
    let inv_list: InviteList =
        serde_json::from_str(r#"{"object": "list", "data": [], "has_more": false}"#).unwrap();
    assert!(!inv_list.has_more);

    let user_list: UserList =
        serde_json::from_str(r#"{"object": "list", "data": [], "has_more": true}"#).unwrap();
    assert!(user_list.has_more);

    let proj_list: ProjectList =
        serde_json::from_str(r#"{"object": "list", "data": [], "has_more": false}"#).unwrap();
    assert_eq!(proj_list.data.len(), 0);
}

#[test]
fn a_path_gets_one_version_prefix() {
    for path in [
        "organization/users",
        "/organization/users",
        "v1/organization/users",
        "/v1/organization/users",
    ] {
        assert_eq!(admin_path(path), "/v1/organization/users", "{path}");
    }
}
