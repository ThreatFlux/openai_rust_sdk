//! Administration calls that take and return plain JSON, kept for callers of
//! earlier versions. The typed handles of [`AdminApi`] replace them.

use super::{AdminApi, checked, path_segment};
use crate::error::Result;
use crate::models::admin::{AdminResourceList, ListAdminParams};
use serde_json::Value;

/// Generates one plain JSON method
macro_rules! json_method {
    (list $note:literal $name:ident($($id:ident)*) $path:literal) => {
        #[doc = concat!("List `", $path, "`")]
        #[deprecated(since = "4.0.0", note = $note)]
        pub async fn $name(
            &self,
            $($id: impl AsRef<str>,)*
            params: Option<&ListAdminParams>,
        ) -> Result<AdminResourceList> {
            $(let $id = path_segment($id.as_ref());)*
            self.list(&format!($path), params).await
        }
    };
    (post $note:literal $name:ident($($id:ident)*) $path:literal) => {
        #[doc = concat!("POST `", $path, "`")]
        #[deprecated(since = "4.0.0", note = $note)]
        pub async fn $name(&self, $($id: impl AsRef<str>,)* body: &Value) -> Result<Value> {
            $(let $id = path_segment($id.as_ref());)*
            self.client.post(&checked(format!($path))?, body).await
        }
    };
    ($verb:ident $note:literal $name:ident($($id:ident)*) $path:literal) => {
        #[doc = concat!("Call `", $path, "`")]
        #[deprecated(since = "4.0.0", note = $note)]
        pub async fn $name(&self, $($id: impl AsRef<str>,)*) -> Result<Value> {
            $(let $id = path_segment($id.as_ref());)*
            self.client.$verb(&checked(format!($path))?).await
        }
    };
}

/// Generates the plain JSON methods, grouped by what replaces them
macro_rules! json_methods {
    ($($note:literal { $($verb:ident $name:ident($($id:ident),*) => $path:literal,)+ })+) => {
        impl AdminApi {
            $($(json_method!($verb $note $name($($id)*) $path);)+)+
        }
    };
}

json_methods! {
    "use `AdminApi::certificates`" {
        list list_certificates() => "/v1/organization/certificates",
        post upload_certificate() => "/v1/organization/certificates",
        get retrieve_certificate(certificate_id) => "/v1/organization/certificates/{certificate_id}",
        delete delete_certificate(certificate_id) => "/v1/organization/certificates/{certificate_id}",
        post activate_certificates() => "/v1/organization/certificates/activate",
        post deactivate_certificates() => "/v1/organization/certificates/deactivate",
    }
    "use `AdminApi::data_retention`" {
        get get_data_retention() => "/v1/organization/data_retention",
        post update_data_retention() => "/v1/organization/data_retention",
    }
    "use `AdminApi::groups`" {
        list list_groups() => "/v1/organization/groups",
        post create_group() => "/v1/organization/groups",
        get retrieve_group(group_id) => "/v1/organization/groups/{group_id}",
        post update_group(group_id) => "/v1/organization/groups/{group_id}",
        delete delete_group(group_id) => "/v1/organization/groups/{group_id}",
    }
    "use `AdminApi::group_users`" {
        list list_group_users(group_id) => "/v1/organization/groups/{group_id}/users",
        post add_group_user(group_id) => "/v1/organization/groups/{group_id}/users",
        delete remove_group_user(group_id, user_id) => "/v1/organization/groups/{group_id}/users/{user_id}",
    }
    "use `AdminApi::group_roles`" {
        list list_group_roles(group_id) => "/v1/organization/groups/{group_id}/roles",
        post add_group_role(group_id) => "/v1/organization/groups/{group_id}/roles",
        delete remove_group_role(group_id, role_id) => "/v1/organization/groups/{group_id}/roles/{role_id}",
    }
    "use `AdminApi::roles`" {
        list list_roles() => "/v1/organization/roles",
        post create_role() => "/v1/organization/roles",
        get retrieve_role(role_id) => "/v1/organization/roles/{role_id}",
        post update_role(role_id) => "/v1/organization/roles/{role_id}",
        delete delete_role(role_id) => "/v1/organization/roles/{role_id}",
    }
    "use `AdminApi::user_roles`" {
        list list_user_roles(user_id) => "/v1/organization/users/{user_id}/roles",
        post add_user_role(user_id) => "/v1/organization/users/{user_id}/roles",
        delete remove_user_role(user_id, role_id) => "/v1/organization/users/{user_id}/roles/{role_id}",
    }
    "use `AdminApi::spend_limit`" {
        get get_spend_limit() => "/v1/organization/spend_limit",
        post update_spend_limit() => "/v1/organization/spend_limit",
        delete delete_spend_limit() => "/v1/organization/spend_limit",
    }
    "use `AdminApi::spend_alerts`" {
        list list_spend_alerts() => "/v1/organization/spend_alerts",
        post create_spend_alert() => "/v1/organization/spend_alerts",
        get retrieve_spend_alert(alert_id) => "/v1/organization/spend_alerts/{alert_id}",
        post update_spend_alert(alert_id) => "/v1/organization/spend_alerts/{alert_id}",
        delete delete_spend_alert(alert_id) => "/v1/organization/spend_alerts/{alert_id}",
    }
    "use `AdminApi::project` and `ProjectAdmin::data_retention`" {
        get get_project_data_retention(project_id) => "/v1/organization/projects/{project_id}/data_retention",
        post update_project_data_retention(project_id) => "/v1/organization/projects/{project_id}/data_retention",
    }
    "use `AdminApi::project` and `ProjectAdmin::groups`" {
        list list_project_groups(project_id) => "/v1/organization/projects/{project_id}/groups",
        post create_project_group(project_id) => "/v1/organization/projects/{project_id}/groups",
        get retrieve_project_group(project_id, group_id) => "/v1/organization/projects/{project_id}/groups/{group_id}",
        delete delete_project_group(project_id, group_id) => "/v1/organization/projects/{project_id}/groups/{group_id}",
    }
    "the API has no such operation" {
        post update_project_group(project_id, group_id) => "/v1/organization/projects/{project_id}/groups/{group_id}",
        post upload_project_certificate(project_id) => "/v1/organization/projects/{project_id}/certificates",
        get retrieve_project_certificate(project_id, certificate_id) => "/v1/organization/projects/{project_id}/certificates/{certificate_id}",
        delete delete_project_certificate(project_id, certificate_id) => "/v1/organization/projects/{project_id}/certificates/{certificate_id}",
        list list_service_account_api_keys(project_id, service_account_id) => "/v1/organization/projects/{project_id}/service_accounts/{service_account_id}/api_keys",
    }
    "use `AdminApi::project` and `ProjectAdmin::model_permissions`" {
        get get_project_model_permissions(project_id) => "/v1/organization/projects/{project_id}/model_permissions",
        post update_project_model_permissions(project_id) => "/v1/organization/projects/{project_id}/model_permissions",
    }
    "use `AdminApi::project` and `ProjectAdmin::hosted_tool_permissions`" {
        get get_project_hosted_tool_permissions(project_id) => "/v1/organization/projects/{project_id}/hosted_tool_permissions",
        post update_project_hosted_tool_permissions(project_id) => "/v1/organization/projects/{project_id}/hosted_tool_permissions",
    }
    "use `AdminApi::project` and `ProjectAdmin::spend_limit`" {
        get get_project_spend_limit(project_id) => "/v1/organization/projects/{project_id}/spend_limit",
        post update_project_spend_limit(project_id) => "/v1/organization/projects/{project_id}/spend_limit",
        delete delete_project_spend_limit(project_id) => "/v1/organization/projects/{project_id}/spend_limit",
    }
    "use `AdminApi::project` and `ProjectAdmin::spend_alerts`" {
        list list_project_spend_alerts(project_id) => "/v1/organization/projects/{project_id}/spend_alerts",
        post create_project_spend_alert(project_id) => "/v1/organization/projects/{project_id}/spend_alerts",
        get retrieve_project_spend_alert(project_id, alert_id) => "/v1/organization/projects/{project_id}/spend_alerts/{alert_id}",
        post update_project_spend_alert(project_id, alert_id) => "/v1/organization/projects/{project_id}/spend_alerts/{alert_id}",
        delete delete_project_spend_alert(project_id, alert_id) => "/v1/organization/projects/{project_id}/spend_alerts/{alert_id}",
    }
    "use `AdminApi::project` and `ProjectAdmin::certificates`" {
        list list_project_certificates(project_id) => "/v1/organization/projects/{project_id}/certificates",
        post activate_project_certificates(project_id) => "/v1/organization/projects/{project_id}/certificates/activate",
        post deactivate_project_certificates(project_id) => "/v1/organization/projects/{project_id}/certificates/deactivate",
    }
    "use `AdminApi::project` and `ProjectAdmin::create_service_account_api_key`" {
        post create_service_account_api_key(project_id, service_account_id) => "/v1/organization/projects/{project_id}/service_accounts/{service_account_id}/api_keys",
    }
    "use `AdminApi::project` and `ProjectAdmin::roles`" {
        list list_project_roles(project_id) => "/v1/projects/{project_id}/roles",
        post create_project_role(project_id) => "/v1/projects/{project_id}/roles",
        get retrieve_project_role(project_id, role_id) => "/v1/projects/{project_id}/roles/{role_id}",
        post update_project_role(project_id, role_id) => "/v1/projects/{project_id}/roles/{role_id}",
        delete delete_project_role(project_id, role_id) => "/v1/projects/{project_id}/roles/{role_id}",
    }
    "use `AdminApi::project` and `ProjectAdmin::group_roles`" {
        list list_project_group_roles(project_id, group_id) => "/v1/projects/{project_id}/groups/{group_id}/roles",
        post add_project_group_role(project_id, group_id) => "/v1/projects/{project_id}/groups/{group_id}/roles",
        delete remove_project_group_role(project_id, group_id, role_id) => "/v1/projects/{project_id}/groups/{group_id}/roles/{role_id}",
    }
    "use `AdminApi::project` and `ProjectAdmin::user_roles`" {
        list list_project_user_roles(project_id, user_id) => "/v1/projects/{project_id}/users/{user_id}/roles",
        post add_project_user_role(project_id, user_id) => "/v1/projects/{project_id}/users/{user_id}/roles",
        delete remove_project_user_role(project_id, user_id, role_id) => "/v1/projects/{project_id}/users/{user_id}/roles/{role_id}",
    }
}
