//! Audit logs, keys, users, projects, groups and roles

use super::*;

#[tokio::test]
async fn audit_logs() {
    let params = ListAuditLogsParams {
        limit: Some(2),
        after: Some("log_1".to_string()),
        effective_at: Some(json!({"gte": 10, "lt": 20})),
        project_ids: Some(strings(&["proj_1", "proj_2"])),
        event_types: Some(strings(&["project.archived"])),
        resource_ids: Some(strings(&["res_1"])),
        tenant_only: Some(true),
        ..ListAuditLogsParams::default()
    };
    let logs = check!(
        "GET /v1/organization/audit_logs",
        "limit=2&after=log_1&effective_at%5Bgte%5D=10&effective_at%5Blt%5D=20\
         &project_ids%5B%5D=proj_1&project_ids%5B%5D=proj_2&event_types%5B%5D=project.archived\
         &resource_ids%5B%5D=res_1&tenant_only=true",
        api => api.list_audit_logs(Some(&params))
    );
    assert_eq!(logs.data[0].effective_at, 1_722_461_446);
    // A bound that isn't one must not widen the list without a word.
    let wrong = ListAuditLogsParams {
        effective_at: Some(json!(10)),
        ..ListAuditLogsParams::default()
    };
    let api = AdminApi::new("test-key").unwrap();
    let error = api.list_audit_logs(Some(&wrong)).await.unwrap_err();
    assert!(matches!(error, OpenAIError::InvalidRequest(_)), "{error:?}");
    assert_eq!(logs.data[0].event_details().unwrap()["id"], "proj_abc");
}

#[tokio::test]
async fn admin_api_keys() {
    check!("GET /v1/organization/admin_api_keys", api => api
        .admin_api_keys()
        .list(None));
    check!("GET /v1/organization/admin_api_keys", api => api
        .list_admin_api_keys(None));
    let request = CreateAdminApiKeyRequest {
        name: "Main".to_string(),
        expires_in_seconds: Some(60),
    };
    let key = check!(
        "POST /v1/organization/admin_api_keys",
        json!({"name": "Main", "expires_in_seconds": 60}),
        api => api.create_admin_api_key(&request)
    );
    assert!(key.value.is_some());
    check!("GET /v1/organization/admin_api_keys/{key_id}", api => api
        .retrieve_admin_api_key("key_id"));
    let deleted = check!("DELETE /v1/organization/admin_api_keys/{key_id}", api => api
        .admin_api_keys()
        .delete("key_id"));
    assert!(deleted.deleted);
}

#[tokio::test]
async fn invites_and_users() {
    let invites = check!("GET /v1/organization/invites", "limit=5", api => api
        .list_invites(Some(&ListAdminParams::new().with_limit(5))));
    assert!(invites.data[0].created_at > 0);
    let request =
        CreateInviteRequest::new("a@example.com", "reader").with_project("proj_1", "member");
    check!(
        "POST /v1/organization/invites",
        json!({"email": "a@example.com", "role": "reader",
            "projects": [{"id": "proj_1", "role": "member"}]}),
        api => api.create_invite(&request)
    );
    check!("GET /v1/organization/invites/{invite_id}", api => api
        .retrieve_invite("invite_id"));
    check!("DELETE /v1/organization/invites/{invite_id}", api => api
        .delete_invite("invite_id"));

    let filter = ListAdminParams::new()
        .with_filter("emails", "a@example.com")
        .with_filter("emails", "b@example.com");
    check!(
        "GET /v1/organization/users",
        "emails=a%40example.com&emails=b%40example.com",
        api => api.list_users(Some(&filter))
    );
    check!("GET /v1/organization/users/{user_id}", api => api
        .retrieve_user("user_id"));
    check!(
        "POST /v1/organization/users/{user_id}",
        json!({"role": "owner"}),
        api => api.update_user("user_id", &UpdateUserRequest::new("owner"))
    );
    check!("DELETE /v1/organization/users/{user_id}", api => api
        .delete_user("user_id"));
}

#[tokio::test]
async fn projects() {
    let archived = ListAdminParams::new().with_filter("include_archived", true);
    check!(
        "GET /v1/organization/projects",
        "include_archived=true",
        api => api.list_projects(Some(&archived))
    );
    let request = CreateProjectRequest::new("Search").with_residency("EU_STORAGE_PROCESSING");
    check!(
        "POST /v1/organization/projects",
        json!({"name": "Search", "residency": "EU_STORAGE_PROCESSING"}),
        api => api.create_project(&request)
    );
    check!("GET /v1/organization/projects/{project_id}", api => api
        .retrieve_project("project_id"));
    check!(
        "POST /v1/organization/projects/{project_id}",
        json!({"name": "New"}),
        api => api.update_project("project_id", &UpdateProjectRequest::new("New"))
    );
    check!(
        "POST /v1/organization/projects/{project_id}/archive",
        api => api.archive_project("project_id")
    );

    check!("GET /v1/organization/projects/{project_id}/users", api => api.list_project_users("project_id", None));
    let request = CreateProjectUserRequest::by_email("a@example.com", "member");
    check!(
        "POST /v1/organization/projects/{project_id}/users",
        json!({"email": "a@example.com", "role": "member"}),
        api => api.create_project_user("project_id", &request)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/users/{user_id}",
        api => api.retrieve_project_user("project_id", "user_id")
    );
    let request = UpdateProjectUserRequest {
        role: "owner".to_string(),
    };
    check!(
        "POST /v1/organization/projects/{project_id}/users/{user_id}",
        json!({"role": "owner"}),
        api => api.update_project_user("project_id", "user_id", &request)
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/users/{user_id}",
        api => api.delete_project_user("project_id", "user_id")
    );

    check!(
        "GET /v1/organization/projects/{project_id}/rate_limits",
        api => api.list_project_rate_limits("project_id", None)
    );
    let request = UpdateProjectRateLimitRequest {
        batch_1_day_max_input_tokens: Some(9),
        ..UpdateProjectRateLimitRequest::default()
    };
    check!(
        "POST /v1/organization/projects/{project_id}/rate_limits/{rate_limit_id}",
        json!({"batch_1_day_max_input_tokens": 9}),
        api => api.update_project_rate_limit("project_id", "rate_limit_id", &request)
    );
}

#[tokio::test]
async fn project_keys_and_service_accounts() {
    check!(
        "GET /v1/organization/projects/{project_id}/api_keys",
        api => api.list_project_api_keys("project_id", None)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/api_keys/{api_key_id}",
        api => api.retrieve_project_api_key("project_id", "api_key_id")
    );
    let request = UpdateProjectApiKeyRequest::new()
        .with_expires_in_seconds(60_u64)
        .clear_spend_limit();
    check!(
        "POST /v1/organization/projects/{project_id}/api_keys/{api_key_id}",
        json!({"expires_in_seconds": 60, "spend_limit": null}),
        api => api
            .project("project_id")
            .update_api_key("api_key_id", &request)
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/api_keys/{api_key_id}",
        api => api.delete_project_api_key("project_id", "api_key_id")
    );

    check!(
        "GET /v1/organization/projects/{project_id}/service_accounts",
        api => api.list_project_service_accounts("project_id", None)
    );
    let request = CreateProjectServiceAccountRequest::new("ci");
    check!(
        "POST /v1/organization/projects/{project_id}/service_accounts",
        json!({"name": "ci"}),
        api => api.create_project_service_account("project_id", &request)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/service_accounts/{service_account_id}",
        api => api.retrieve_project_service_account("project_id", "service_account_id")
    );
    let request = UpdateProjectServiceAccountRequest::new().with_role("member");
    check!(
        "POST /v1/organization/projects/{project_id}/service_accounts/{service_account_id}",
        json!({"role": "member"}),
        api => api
            .project("project_id")
            .update_service_account("service_account_id", &request)
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/service_accounts/{service_account_id}",
        api => api.delete_project_service_account("project_id", "service_account_id")
    );
    let request = CreateServiceAccountApiKeyRequest::new()
        .with_name("deploy")
        .with_scopes(strings(&["api.model.request"]))
        .with_spend_limit(MonthlySpend::usd_cents(500));
    let key = check!(
        "POST /v1/organization/projects/{project_id}/service_accounts/{service_account_id}/api_keys",
        json!({"name": "deploy", "scopes": ["api.model.request"],
            "spend_limit": {"threshold_amount": 500, "currency": "USD", "interval": "month"}}),
        api => api
            .project("project_id")
            .create_service_account_api_key("service_account_id", &request)
    );
    assert!(!key.value.expose().is_empty());
}

#[tokio::test]
async fn groups() {
    check!(
        "GET /v1/organization/groups",
        "limit=2&order=asc&after=group_0",
        api => api.groups().list(Some(
            &ListAdminParams::new()
                .with_limit(2)
                .with_order("asc")
                .with_after("group_0")
        ))
    );
    let name = AdminGroupRequest::new("Support");
    check!(
        "POST /v1/organization/groups",
        json!({"name": "Support"}),
        api => api.groups().create(&name)
    );
    check!("GET /v1/organization/groups/{group_id}", api => api
        .groups()
        .get("group_id"));
    check!(
        "POST /v1/organization/groups/{group_id}",
        json!({"name": "Support"}),
        api => api.groups().update("group_id", &name)
    );
    check!("DELETE /v1/organization/groups/{group_id}", api => api
        .groups()
        .delete("group_id"));

    check!("GET /v1/organization/groups/{group_id}/users", api => api
        .group_users("group_id")
        .list(None));
    let member = AddGroupMemberRequest::new("user_1");
    check!(
        "POST /v1/organization/groups/{group_id}/users",
        json!({"user_id": "user_1"}),
        api => api.group_users("group_id").create(&member)
    );
    check!(
        "GET /v1/organization/groups/{group_id}/users/{user_id}",
        api => api.group_users("group_id").get("user_id")
    );
    check!(
        "DELETE /v1/organization/groups/{group_id}/users/{user_id}",
        api => api.group_users("group_id").delete("user_id")
    );

    let project = "project_id";
    check!("GET /v1/organization/projects/{project_id}/groups", api => api.project(project).groups().list(None));
    let access = AddProjectGroupRequest::new("group_1", "role_1");
    check!(
        "POST /v1/organization/projects/{project_id}/groups",
        json!({"group_id": "group_1", "role": "role_1"}),
        api => api.project(project).groups().create(&access)
    );
    check!(
        "GET /v1/organization/projects/{project_id}/groups/{group_id}",
        api => api.project(project).groups().get("group_id")
    );
    check!(
        "DELETE /v1/organization/projects/{project_id}/groups/{group_id}",
        api => api.project(project).groups().delete("group_id")
    );
}

#[tokio::test]
async fn roles() {
    let create =
        CreateRoleRequest::new("Viewer", strings(&["api.model.read"])).with_description("Reads");
    let created =
        json!({"role_name": "Viewer", "permissions": ["api.model.read"], "description": "Reads"});
    let update = UpdateRoleRequest::new().with_role_name("Reader");
    check!("GET /v1/organization/roles", api => api.roles().list(None));
    check!("POST /v1/organization/roles", created.clone(), api => api
        .roles()
        .create(&create));
    check!("GET /v1/organization/roles/{role_id}", api => api
        .roles()
        .get("role_id"));
    check!(
        "POST /v1/organization/roles/{role_id}",
        json!({"role_name": "Reader"}),
        api => api.roles().update("role_id", &update)
    );
    check!("DELETE /v1/organization/roles/{role_id}", api => api
        .roles()
        .delete("role_id"));

    let id = "project_id";
    check!("GET /v1/projects/{project_id}/roles", api => api
        .project(id)
        .roles()
        .list(None));
    check!("POST /v1/projects/{project_id}/roles", created, api => api
        .project(id)
        .roles()
        .create(&create));
    check!("GET /v1/projects/{project_id}/roles/{role_id}", api => api
        .project(id)
        .roles()
        .get("role_id"));
    check!(
        "POST /v1/projects/{project_id}/roles/{role_id}",
        json!({"role_name": "Reader"}),
        api => api.project(id).roles().update("role_id", &update)
    );
    check!("DELETE /v1/projects/{project_id}/roles/{role_id}", api => api.project(id).roles().delete("role_id"));
}

#[tokio::test]
async fn role_assignments() {
    let role = AssignRoleRequest::new("role_1");
    let body = json!({"role_id": "role_1"});
    /// The four operations of one place where roles are assigned
    macro_rules! assignments {
        ($list:literal, $assign:literal, $get:literal, $delete:literal, $api:ident => $handle:expr) => {
            check!($list, $api => $handle.list(None));
            check!($assign, body.clone(), $api => $handle.create(&role));
            check!($get, $api => $handle.get("role_id"));
            check!($delete, $api => $handle.delete("role_id"));
        };
    }
    assignments!(
        "GET /v1/organization/groups/{group_id}/roles",
        "POST /v1/organization/groups/{group_id}/roles",
        "GET /v1/organization/groups/{group_id}/roles/{role_id}",
        "DELETE /v1/organization/groups/{group_id}/roles/{role_id}",
        api => api.group_roles("group_id")
    );
    assignments!(
        "GET /v1/organization/users/{user_id}/roles",
        "POST /v1/organization/users/{user_id}/roles",
        "GET /v1/organization/users/{user_id}/roles/{role_id}",
        "DELETE /v1/organization/users/{user_id}/roles/{role_id}",
        api => api.user_roles("user_id")
    );
    assignments!(
        "GET /v1/projects/{project_id}/groups/{group_id}/roles",
        "POST /v1/projects/{project_id}/groups/{group_id}/roles",
        "GET /v1/projects/{project_id}/groups/{group_id}/roles/{role_id}",
        "DELETE /v1/projects/{project_id}/groups/{group_id}/roles/{role_id}",
        api => api.project("project_id").group_roles("group_id")
    );
    assignments!(
        "GET /v1/projects/{project_id}/users/{user_id}/roles",
        "POST /v1/projects/{project_id}/users/{user_id}/roles",
        "GET /v1/projects/{project_id}/users/{user_id}/roles/{role_id}",
        "DELETE /v1/projects/{project_id}/users/{user_id}/roles/{role_id}",
        api => api.project("project_id").user_roles("user_id")
    );
}
