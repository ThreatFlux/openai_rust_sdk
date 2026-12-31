//! Automations and their runs

use super::AgentsApi;
use crate::api::common::{StandardListParams, build_list_query_params};
use crate::api::rest::endpoints;
use crate::error::Result;
use crate::models::agents::{
    Automation, AutomationInvocation, CreateAutomationRequest, UpdateAutomationRequest,
};
use crate::models::shapes::{Deleted, Page};

impl AgentsApi {
    /// List automations, optionally only those that target one session
    pub async fn list_automations(
        &self,
        session_id: Option<&str>,
        params: &StandardListParams,
    ) -> Result<Page<Automation>> {
        let mut query = build_list_query_params(params);
        if let Some(session_id) = session_id {
            query.push(("session_id".to_string(), session_id.to_string()));
        }
        self.rest.get(&["agents", "automations"], query).await
    }
}

endpoints! { AgentsApi {
    /// Create an automation that runs an agent on a schedule or at a set time.
    ///
    /// The request is sent once, whatever the client's retry policy is, because a retry
    /// after a timeout could create a second automation.
    post_once create_automation(; CreateAutomationRequest) -> Automation = ["agents", "automations"];
    /// Retrieve an automation
    get retrieve_automation(automation_id) -> Automation = ["agents", "automations", automation_id];
    /// Update an automation
    post update_automation(automation_id; UpdateAutomationRequest) -> Automation =
        ["agents", "automations", automation_id];
    /// Delete an automation
    delete delete_automation(automation_id) -> Deleted = ["agents", "automations", automation_id];
    /// Pause an automation
    trigger pause_automation(automation_id) -> Automation =
        ["agents", "automations", automation_id, "pause"];
    /// Resume a paused automation
    trigger resume_automation(automation_id) -> Automation =
        ["agents", "automations", automation_id, "resume"];
    /// List the runs of an automation
    list list_automation_invocations(automation_id) -> Page<AutomationInvocation> =
        ["agents", "automations", automation_id, "invocations"];
    /// Run an automation now.
    ///
    /// The request is sent once, whatever the client's retry policy is, because a retry
    /// after a timeout could start a second run.
    trigger_once create_automation_invocation(automation_id) -> AutomationInvocation =
        ["agents", "automations", automation_id, "invocations"];
    /// Retrieve one run of an automation
    get retrieve_automation_invocation(automation_id, invocation_id) -> AutomationInvocation =
        ["agents", "automations", automation_id, "invocations", invocation_id];
} }
