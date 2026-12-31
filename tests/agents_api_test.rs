//! Agents, vaults and ChatKit clients: exact requests, streams and errors

#![allow(clippy::pedantic, clippy::nursery)]

use futures::StreamExt;
use openai_rust_sdk::api::agents::{
    AgentEventEnvelope, CursorListParams, ListAgentSessionsParams, ListEnvironmentFilesParams,
};
use openai_rust_sdk::api::base::{HttpClient, RetryPolicy};
use openai_rust_sdk::api::common::{ApiClientConstructors, StandardListParams};
use openai_rust_sdk::api::vaults::ListVaultsParams;
use openai_rust_sdk::models::agents::*;
use openai_rust_sdk::models::chatkit::{
    ChatKitThreadStatus, CreateChatKitSessionRequest, WorkflowReference,
};
use openai_rust_sdk::models::vaults::*;
use openai_rust_sdk::{AgentsApi, ChatKitApi, OpenAIError, VaultsApi};
use serde_json::{Value, json};
use std::collections::HashMap;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

const AGENTS_BETA: &str = "agents=v1";

/// First documented sample of a type
fn sample(name: &str) -> Value {
    let all: Value = serde_json::from_str(include_str!("../test_data/wire_shapes.json")).unwrap();
    all[name][0].clone()
}

fn page(item: Value) -> Value {
    json!({"object": "list", "data": [item], "first_id": "a", "last_id": "z", "has_more": true})
}

fn agents(server: &MockServer) -> AgentsApi {
    AgentsApi::new_with_base_url("test-key".to_string(), server.uri()).unwrap()
}

/// The whole query, in any order
struct Query(Vec<(&'static str, &'static str)>);

impl Match for Query {
    fn matches(&self, request: &Request) -> bool {
        let mut sent: Vec<_> = request.url.query_pairs().into_owned().collect();
        let mut wanted: Vec<_> = self
            .0
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        sent.sort();
        wanted.sort();
        sent == wanted
    }
}

struct EmptyBody;

impl Match for EmptyBody {
    fn matches(&self, request: &Request) -> bool {
        request.body.is_empty()
    }
}

/// Expect one request with the Agents beta header and answer it
async fn expect(server: &MockServer, verb: &str, route: &str, query: Query, reply: Value) {
    Mock::given(method(verb))
        .and(path(route))
        .and(query)
        .and(header("openai-beta", AGENTS_BETA))
        .and(header("authorization", "Bearer test-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(server)
        .await;
}

/// Call an endpoint and check its method, path and query
macro_rules! calls {
    ($server:ident, $api:ident: $(
        $verb:literal $route:literal ? $query:tt => $reply:expr, $call:expr;
    )+) => { $(
        $server.reset().await;
        expect(&$server, $verb, $route, Query(vec!$query), $reply).await;
        $call.await.unwrap_or_else(|error| panic!("{} {}: {error}", $verb, $route));
        $server.verify().await;
    )+ };
}

fn all_pages() -> StandardListParams {
    StandardListParams {
        limit: Some(5),
        order: Some("asc".into()),
        after: Some("prev".into()),
        before: None,
    }
}

#[tokio::test]
async fn every_plain_endpoint_uses_the_documented_method_path_and_query() {
    let server = MockServer::start().await;
    let api = agents(&server);
    let list = &all_pages();
    let none = &StandardListParams::default();
    let cursor = &CursorListParams {
        limit: Some(5),
        page: Some("next/1".into()),
    };
    let deleted = json!({"id": "x_1", "object": "x.deleted", "deleted": true});
    let agent_store = sample("AgentStore");
    let store_page =
        json!({"object": "page", "data": [agent_store], "next": "c2", "has_more": true});
    let update_store = &AgentStoreRequest::new().with_name("n");
    let files_page = json!({"object": "page", "data": [sample("EnvironmentFile")], "next": null, "has_more": false});
    let sessions_page = json!({"object": "page", "data": [sample("AgentSession")], "next": null, "has_more": false});
    let (s, t, g) = ("sess_1", "turn_1", "sub_1");

    calls! { server, api:
        "GET" "/v1/agents" ? [("limit", "5"), ("order", "asc"), ("after", "prev")]
            => page(sample("Agent")), api.list_agents(list);
        "GET" "/v1/agents/agent_1" ? [] => sample("Agent"), api.retrieve_agent("agent_1");
        "DELETE" "/v1/agents/agent_1" ? [] => deleted.clone(), api.delete_agent("agent_1");

        "GET" "/v1/agents/automations" ? [("session_id", "sess_1"), ("limit", "5"), ("order", "asc"), ("after", "prev")]
            => page(sample("Automation")), api.list_automations(Some(s), list);
        "GET" "/v1/agents/automations/auto_1" ? [] => sample("Automation"), api.retrieve_automation("auto_1");
        "POST" "/v1/agents/automations/auto_1" ? [] => sample("Automation"),
            api.update_automation("auto_1", &UpdateAutomationRequest::new().with_name("n"));
        "DELETE" "/v1/agents/automations/auto_1" ? [] => deleted.clone(), api.delete_automation("auto_1");
        "POST" "/v1/agents/automations/auto_1/pause" ? [] => sample("Automation"), api.pause_automation("auto_1");
        "POST" "/v1/agents/automations/auto_1/resume" ? [] => sample("Automation"), api.resume_automation("auto_1");
        "GET" "/v1/agents/automations/auto_1/invocations" ? [] => page(sample("AutomationInvocation")),
            api.list_automation_invocations("auto_1", none);
        "POST" "/v1/agents/automations/auto_1/invocations" ? [] => sample("AutomationInvocation"),
            api.create_automation_invocation("auto_1");
        "GET" "/v1/agents/automations/auto_1/invocations/inv_1" ? [] => sample("AutomationInvocation"),
            api.retrieve_automation_invocation("auto_1", "inv_1");

        "GET" "/v1/agents/environments" ? [("type", "openai_hosted")] => page(sample("AgentEnvironment")),
            api.list_environments(Some(&EnvironmentType::OpenAiHosted), none);
        "GET" "/v1/agents/environments/env_1" ? [] => sample("AgentEnvironment"), api.retrieve_environment("env_1");
        "GET" "/v1/agents/environments/env_1/files" ? [("path", "/workspace"), ("limit", "5"), ("order", "desc"), ("page", "p2")]
            => files_page, api.list_environment_files("env_1", &ListEnvironmentFilesParams::default()
                .with_path("/workspace").with_limit(5).with_order("desc").with_page("p2"));
        "GET" "/v1/agents/environments/templates" ? [] => page(sample("EnvironmentTemplate")),
            api.list_environment_templates(none);
        "GET" "/v1/agents/environments/templates/tpl_1" ? [] => sample("EnvironmentTemplate"),
            api.retrieve_environment_template("tpl_1");
        "DELETE" "/v1/agents/environments/templates/tpl_1" ? [] => deleted.clone(),
            api.delete_environment_template("tpl_1");

        "GET" "/v1/agents/history_stores" ? [("limit", "5"), ("page", "next/1")] => store_page.clone(),
            api.list_history_stores(cursor);
        "POST" "/v1/agents/history_stores" ? [] => agent_store.clone(), api.create_history_store(update_store);
        "GET" "/v1/agents/history_stores/st_1" ? [] => agent_store.clone(), api.retrieve_history_store("st_1");
        "POST" "/v1/agents/history_stores/st_1" ? [] => agent_store.clone(), api.update_history_store("st_1", update_store);
        "DELETE" "/v1/agents/history_stores/st_1" ? [] => json!({"id": "st_1", "deleted": true}),
            api.delete_history_store("st_1");
        "GET" "/v1/agents/history_stores/st_1/sessions" ? [("limit", "5"), ("page", "next/1")] => sessions_page,
            api.list_history_store_sessions("st_1", cursor);
        "GET" "/v1/agents/memory_stores" ? [("limit", "5"), ("page", "next/1")] => store_page,
            api.list_memory_stores(cursor);
        "POST" "/v1/agents/memory_stores" ? [] => agent_store.clone(), api.create_memory_store(update_store);
        "GET" "/v1/agents/memory_stores/st_1" ? [] => agent_store.clone(), api.retrieve_memory_store("st_1");
        "POST" "/v1/agents/memory_stores/st_1" ? [] => agent_store.clone(), api.update_memory_store("st_1", update_store);
        "GET" "/v1/agents/memory_stores/st_1/notes" ? [("limit", "5"), ("order", "asc"), ("after", "prev")]
            => page(sample("MemoryNoteMetadata")), api.list_memory_notes("st_1", list);
        "GET" "/v1/agents/memory_stores/st_1/notes/n_1" ? [] => sample("MemoryNote"), api.retrieve_memory_note("st_1", "n_1");
        "DELETE" "/v1/agents/memory_stores/st_1/notes/n_1" ? [("expected_revision", "7")]
            => json!({"id": "n_1", "deleted": true}), api.delete_memory_note("st_1", "n_1", 7);

        "GET" "/v1/agents/sessions" ? [("limit", "5"), ("order", "asc"), ("after", "prev"), ("agent_id", "agent_1"), ("metadata[team]", "a b")]
            => page(sample("AgentSession")), api.list_sessions(&ListAgentSessionsParams::new(all_pages())
                .with_agent_id("agent_1").with_metadata("team", "a b"));
        "GET" "/v1/agents/sessions/sess_1" ? [] => sample("AgentSession"), api.retrieve_session(s);
        "DELETE" "/v1/agents/sessions/sess_1" ? [] => deleted.clone(), api.delete_session(s);
        "GET" "/v1/agents/sessions/sess_1/items" ? [("limit", "5"), ("order", "asc"), ("after", "prev")]
            => page(sample("SessionItem")), api.list_session_items(s, list);
        "GET" "/v1/agents/sessions/sess_1/turns" ? [] => page(sample("Turn")), api.list_session_turns(s, none);
        "GET" "/v1/agents/sessions/sess_1/turns/turn_1" ? [] => sample("Turn"), api.retrieve_session_turn(s, t);
        "GET" "/v1/agents/sessions/sess_1/turns/turn_1/items" ? [] => page(sample("SessionItem")),
            api.list_session_turn_items(s, t, none);
        "GET" "/v1/agents/sessions/sess_1/traces" ? [] => page(sample("SessionTrace")), api.list_session_traces(s, none);
        "GET" "/v1/agents/sessions/sess_1/artifacts" ? [("environment_id", "env_1")] => page(sample("SessionArtifact")),
            api.list_session_artifacts(s, Some("env_1"), none);
        "GET" "/v1/agents/sessions/sess_1/artifacts/art_1" ? [] => sample("SessionArtifact"),
            api.retrieve_session_artifact(s, "art_1");
        "DELETE" "/v1/agents/sessions/sess_1/artifacts/art_1" ? [] => deleted.clone(),
            api.delete_session_artifact(s, "art_1");
        "GET" "/v1/agents/sessions/sess_1/outcomes/out_1/evaluations" ? [] => page(sample("OutcomeEvaluation")),
            api.list_outcome_evaluations(s, "out_1", none);
        "GET" "/v1/agents/sessions/sess_1/outcomes/out_1/evaluations/ev_1" ? [] => sample("OutcomeEvaluation"),
            api.retrieve_outcome_evaluation(s, "out_1", "ev_1");
        "GET" "/v1/agents/sessions/sess_1/subagents" ? [] => page(sample("Subagent")), api.list_subagents(s, none);
        "GET" "/v1/agents/sessions/sess_1/subagents/sub_1" ? [] => sample("Subagent"), api.retrieve_subagent(s, g);
        "GET" "/v1/agents/sessions/sess_1/subagents/sub_1/items" ? [] => page(sample("SessionItem")),
            api.list_subagent_items(s, g, none);
        "GET" "/v1/agents/sessions/sess_1/subagents/sub_1/turns" ? [] => page(sample("Turn")),
            api.list_subagent_turns(s, g, none);
        "GET" "/v1/agents/sessions/sess_1/subagents/sub_1/turns/turn_1" ? [] => sample("Turn"),
            api.retrieve_subagent_turn(s, g, t);
        "GET" "/v1/agents/sessions/sess_1/subagents/sub_1/turns/turn_1/items" ? [] => page(sample("SessionItem")),
            api.list_subagent_turn_items(s, g, t, none);
    }

    let api = VaultsApi::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    let every = &ListVaultsParams::default();
    calls! { server, api:
        "GET" "/v1/vaults" ? [] => page(sample("Vault")), api.list_vaults(every);
        "GET" "/v1/vaults" ? [("status", "active"), ("metadata[team]", "x")] => page(sample("Vault")),
            api.list_vaults(&ListVaultsParams::default().with_status(VaultStatus::Active).with_metadata("team", "x"));
        "GET" "/v1/vaults/v_1/credentials" ? [("limit", "5"), ("order", "asc"), ("after", "prev"), ("status[]", "active"), ("status[]", "archived")]
            => page(sample("VaultCredential")), api.list_credentials("v_1", &ListVaultsParams::new(all_pages())
                .with_status(VaultStatus::Active).with_status(VaultStatus::Archived));
        "GET" "/v1/vaults/v_1" ? [] => sample("Vault"), api.retrieve_vault("v_1");
        "DELETE" "/v1/vaults/v_1" ? [] => deleted.clone(), api.delete_vault("v_1");
        "GET" "/v1/vaults/v_1/credentials/c_1" ? [] => sample("VaultCredential"), api.retrieve_credential("v_1", "c_1");
        "DELETE" "/v1/vaults/v_1/credentials/c_1" ? [] => deleted.clone(), api.delete_credential("v_1", "c_1");
    }
}

/// Expect exactly this JSON body
async fn expect_body(server: &MockServer, route: &str, body: Value, status: u16, reply: Value) {
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(route))
        .and(header("openai-beta", AGENTS_BETA))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(status).set_body_json(reply))
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn agent_requests_send_only_what_was_set() {
    let server = MockServer::start().await;
    let api = agents(&server);

    let body = json!({
        "model": "gpt-6.2-sol",
        "name": "helper",
        "reasoning": {"effort": "low"},
        "tools": [
            {"type": "function", "name": "f", "description": "d", "parameters": {"type": "object"}, "async": true},
            {"type": "mcp", "server_label": "docs", "credential_id": "cred_1",
                "transport": {"type": "http", "server_url": "https://mcp.example"}},
            {"type": "tool_search"}
        ],
        "default_environment": {"type": "openai_hosted", "network": {"access": "restricted", "allowed_domains": ["pypi.org"]}}
    });
    expect_body(&server, "/v1/agents", body, 201, sample("Agent")).await;
    let parameters = json!({"type": "object"}).as_object().unwrap().clone();
    let request = CreateAgentRequest::new("gpt-6.2-sol")
        .with_name("helper")
        .with_reasoning(Reasoning::new().with_effort(ReasoningEffort::Low))
        .with_tools(vec![
            AgentTool::Function(FunctionTool::new("f", "d", parameters).with_async(true)),
            AgentTool::Mcp(
                McpTool::new(
                    "docs",
                    McpTransport::Http(McpHttpTransport::new("https://mcp.example")),
                )
                .with_credential_id("cred_1"),
            ),
            AgentTool::ToolSearch,
        ])
        .with_default_environment(EnvironmentConfig::OpenAiHosted(Box::new(
            HostedEnvironmentConfig::new().with_network(
                NetworkPolicy::new(NetworkAccess::Restricted)
                    .with_allowed_domains(vec!["pypi.org".into()]),
            ),
        )));
    api.create_agent(&request).await.unwrap();
    server.verify().await;

    // Omitted fields stay, null resets, a value replaces.
    expect_body(
        &server,
        "/v1/agents/agent_1",
        json!({"name": "Renamed", "reasoning": null}),
        200,
        sample("Agent"),
    )
    .await;
    let update = UpdateAgentRequest::new()
        .with_name("Renamed")
        .clear_reasoning();
    api.update_agent("agent_1", &update).await.unwrap();
    server.verify().await;
}

#[tokio::test]
async fn other_agent_writes_match_the_documented_bodies() {
    let server = MockServer::start().await;
    let api = agents(&server);

    let body = json!({
        "type": "periodic", "name": "daily", "expression": "0 9 * * *", "timezone": "Europe/Paris",
        "target": {"type": "new_session", "agent_id": "agent_1", "environment": {"type": "none"},
            "input": [{"role": "user", "content": [{"type": "input_text", "text": "Report"}]}]}
    });
    expect_body(
        &server,
        "/v1/agents/automations",
        body,
        201,
        sample("Automation"),
    )
    .await;
    let target =
        NewSessionTargetConfig::new(EnvironmentConfig::None, vec![InputMessage::text("Report")])
            .with_agent_id("agent_1");
    let schedule = AutomationSchedule::Periodic {
        expression: "0 9 * * *".into(),
        timezone: "Europe/Paris".into(),
    };
    let request = CreateAutomationRequest::new(
        "daily",
        AutomationTargetConfig::NewSession(Box::new(target)),
        schedule,
    );
    api.create_automation(&request).await.unwrap();
    server.verify().await;

    let body = json!({"agent": {"model": "gpt-6.1-terra"}, "metadata": null, "vault_ids": ["v_1"]});
    expect_body(
        &server,
        "/v1/agents/sessions/sess_1",
        body,
        200,
        sample("AgentSession"),
    )
    .await;
    let update = UpdateAgentSessionRequest::new()
        .with_agent(UpdateSessionAgent::new().with_model("gpt-6.1-terra"))
        .clear_metadata()
        .with_vault_ids(vec!["v_1".into()]);
    api.update_session("sess_1", &update).await.unwrap();
    server.verify().await;

    expect_body(
        &server,
        "/v1/agents/environments/env_1/files",
        json!({"type": "file_id", "file_id": "file_1", "path": "/workspace/a"}),
        201,
        sample("EnvironmentFile"),
    )
    .await;
    let file = FileInput::FileId {
        file_id: "file_1".into(),
        path: "/workspace/a".into(),
    };
    api.create_environment_file("env_1", &file).await.unwrap();
    server.verify().await;

    expect_body(&server, "/v1/agents/environments/templates",
        json!({"name": "py", "packages": {"python": ["numpy"]}, "setup_commands": [{"command": "make"}]}), 201,
        sample("EnvironmentTemplate")).await;
    let template = CreateEnvironmentTemplateRequest::new()
        .with_name("py")
        .with_packages(EnvironmentPackages::new().with_python(vec!["numpy".into()]))
        .with_setup_commands(vec![SetupCommand::new("make")]);
    api.create_environment_template(&template).await.unwrap();
    server.verify().await;

    expect_body(
        &server,
        "/v1/agents/environments/templates/tpl_1",
        json!({"env": null}),
        200,
        sample("EnvironmentTemplate"),
    )
    .await;
    let update = UpdateEnvironmentTemplateRequest::new().clear_env();
    api.update_environment_template("tpl_1", &update)
        .await
        .unwrap();
    server.verify().await;

    expect_body(
        &server,
        "/v1/agents/memory_stores/st_1/notes",
        json!({"path": "a.md", "content": "x"}),
        200,
        sample("MemoryNote"),
    )
    .await;
    api.create_memory_note("st_1", &CreateMemoryNoteRequest::new("a.md", "x"))
        .await
        .unwrap();
    server.verify().await;

    expect_body(
        &server,
        "/v1/agents/memory_stores/st_1/notes/n_1",
        json!({"content": "y", "expected_revision": 3}),
        200,
        sample("MemoryNote"),
    )
    .await;
    api.update_memory_note("st_1", "n_1", &UpdateMemoryNoteRequest::new("y", 3))
        .await
        .unwrap();
    server.verify().await;
}

#[test]
fn settings_that_exclude_each_other_replace_each_other() {
    let target = || {
        NewSessionTargetConfig::new(EnvironmentConfig::None, Vec::new())
            .with_agent_id("agent_1")
            .with_agent(SessionAgentConfig::default())
    };
    assert!(target().agent.is_some() && target().agent_id.is_none());
    let saved = target().with_agent_id("agent_1");
    assert!(saved.agent.is_none() && saved.agent_id.is_some());

    let policy = NetworkPolicy::new(NetworkAccess::Restricted)
        .with_allowed_domains(vec!["a.com".into()])
        .with_blocked_domains(vec!["b.com".into()]);
    let sent = json!({"access": "restricted", "blocked_domains": ["b.com"]});
    assert_eq!(serde_json::to_value(policy).unwrap(), sent);

    let template = HostedEnvironmentConfig::new()
        .with_environment_id("env_1")
        .with_environment_template_id("tpl_1")
        .with_files(Vec::new());
    let sent = json!({"environment_template_id": "tpl_1", "files": []});
    assert_eq!(serde_json::to_value(&template).unwrap(), sent);
    let existing = template.with_environment_id("env_1");
    let sent = json!({"environment_id": "env_1"});
    assert_eq!(serde_json::to_value(existing).unwrap(), sent);
}

#[tokio::test]
async fn work_is_started_twice_only_with_an_idempotency_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500).insert_header("retry-after-ms", "1"))
        .mount(&server)
        .await;
    let http = HttpClient::builder("test-key")
        .base_url(server.uri())
        .retry(RetryPolicy::with_max_retries(1))
        .build()
        .unwrap();
    let api = AgentsApi::from_http_client(http);
    let session = CreateAgentSessionRequest::new();
    let hosted = EnvironmentConfig::OpenAiHosted(Box::new(HostedEnvironmentConfig::new()));
    let environment = CreateAgentEnvironmentRequest::new(hosted);
    let events = [SessionInputEvent::message("Hi")];
    let target = NewSessionTargetConfig::new(EnvironmentConfig::None, Vec::new());
    let automation = CreateAutomationRequest::new(
        "daily",
        AutomationTargetConfig::NewSession(Box::new(target)),
        AutomationSchedule::Periodic {
            expression: "0 9 * * *".into(),
            timezone: "Europe/Paris".into(),
        },
    );

    assert!(api.create_session(&session).await.is_err());
    assert!(api.create_session_stream(&session).await.is_err());
    assert!(api.create_automation_invocation("auto_1").await.is_err());
    assert!(api.create_automation(&automation).await.is_err());
    assert!(api.create_environment(&environment, None).await.is_err());
    assert!(api.send_session_events("s", &events, None).await.is_err());
    assert_eq!(server.received_requests().await.unwrap().len(), 6);

    let sent = api.send_session_events("s", &events, Some("key-1")).await;
    assert!(sent.is_err());
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 8);
    for request in &requests[6..] {
        assert_eq!(request.headers["idempotency-key"], "key-1");
    }
}

#[tokio::test]
async fn idempotency_keys_are_sent_and_actions_have_no_body() {
    let server = MockServer::start().await;
    let api = agents(&server);
    Mock::given(method("POST"))
        .and(path("/v1/agents/environments"))
        .and(header("idempotency-key", "key-1"))
        .and(body_json(
            json!({"environment": {"type": "openai_hosted", "environment_template_id": "tpl_1"}}),
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(sample("AgentEnvironment")))
        .expect(1)
        .mount(&server)
        .await;
    let environment = HostedEnvironmentConfig::new().with_environment_template_id("tpl_1");
    let request =
        CreateAgentEnvironmentRequest::new(EnvironmentConfig::OpenAiHosted(Box::new(environment)));
    api.create_environment(&request, Some("key-1"))
        .await
        .unwrap();
    assert!(matches!(
        api.create_environment(&request, Some("bad\nkey")).await,
        Err(OpenAIError::InvalidRequest(_))
    ));

    Mock::given(method("POST"))
        .and(path("/v1/agents/sessions/sess_1/events"))
        .and(header("idempotency-key", "key-2"))
        .and(body_json(json!({"events": [
            {"type": "agent.session.input.message",
                "input": [{"role": "user", "content": [{"type": "input_text", "text": "Hi"}]}]},
            {"type": "agent.session.input.tool_result", "turn_id": "t", "call_id": "c", "success": true, "output": "42"},
            {"type": "agent.session.input.computer_use_approval_request_result", "request_id": "r",
                "response": {"type": "browser_authentication", "action": "submit",
                    "fields": [{"field_id": "pw", "value": "hunter2"}]}},
            {"type": "agent.session.input.cancel"}
        ]})))
        .respond_with(ResponseTemplate::new(202))
        .expect(1)
        .mount(&server)
        .await;
    let events = [
        SessionInputEvent::message("Hi"),
        SessionInputEvent::ToolResult(ToolResult::new("t", "c", true).with_output("42")),
        SessionInputEvent::ComputerUseApprovalRequestResult {
            request_id: "r".into(),
            response: ComputerUseResponse::submit(vec![BrowserFieldValue::new("pw", "hunter2")]),
        },
        SessionInputEvent::Cancel,
    ];
    assert!(!format!("{events:?}").contains("hunter2"));
    api.send_session_events("sess_1", &events, Some("key-2"))
        .await
        .unwrap();

    Mock::given(method("POST"))
        .and(path("/v1/agents/automations/auto_1/pause"))
        .and(EmptyBody)
        .respond_with(ResponseTemplate::new(200).set_body_json(sample("Automation")))
        .expect(1)
        .mount(&server)
        .await;
    api.pause_automation("auto_1").await.unwrap();
}

fn sse(events: &[Value]) -> ResponseTemplate {
    let text: String = events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap_or("error")
            )
        })
        .collect();
    ResponseTemplate::new(200).set_body_raw(text, "text/event-stream")
}

#[tokio::test]
async fn session_streams_keep_new_events_as_json() {
    let server = MockServer::start().await;
    let api = agents(&server);
    let delta = json!({"type": "agent.session.turn.output_text.delta", "event_id": "ev_1", "session_id": "s",
        "turn_id": "t", "item_id": "i", "output_index": 0, "content_index": 0, "delta": "Hel", "obfuscation": "xx"});
    let future =
        json!({"type": "agent.session.hologram", "event_id": "ev_2", "beam": {"on": true}});
    Mock::given(method("POST"))
        .and(path("/v1/agents/sessions"))
        .and(header("openai-beta", AGENTS_BETA))
        .and(header("accept", "text/event-stream"))
        .and(body_json(
            json!({"agent_id": "agent_1", "input": "Hi", "stream": true}),
        ))
        .respond_with(sse(&[delta.clone(), future.clone()]))
        .expect(1)
        .mount(&server)
        .await;
    let request = CreateAgentSessionRequest::new()
        .with_agent_id("agent_1")
        .with_input("Hi");
    let events: Vec<AgentEventEnvelope> = api
        .create_session_stream(&request)
        .await
        .unwrap()
        .map(Result::unwrap)
        .collect()
        .await;
    assert_eq!(events.len(), 2);
    let AgentSessionEvent::TurnOutputTextDelta(text) = &events[0].event else {
        panic!("{:?}", events[0]);
    };
    assert_eq!(text.delta, "Hel");
    assert_eq!(events[0].payload, delta);
    assert_eq!(events[1].event_type, "agent.session.hologram");
    assert_eq!(events[1].event_id.as_deref(), Some("ev_2"));
    assert!(matches!(&events[1].event, AgentSessionEvent::Other(json) if *json == future));

    Mock::given(method("GET"))
        .and(path("/v1/agents/sessions/sess_1/events"))
        .and(query_param("include_obfuscation", "false"))
        .respond_with(sse(&[delta]))
        .expect(1)
        .mount(&server)
        .await;
    let events = api
        .stream_session_events("sess_1", Some(false))
        .await
        .unwrap();
    assert_eq!(events.count().await, 1);

    // The plain call can't read a stream, so it refuses to ask for one.
    let streaming = request.with_stream(true);
    assert!(api.create_session(&streaming).await.is_err());
}

#[tokio::test]
async fn session_streams_report_errors_of_any_shape() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/agents/sessions/error/events"))
        .respond_with(sse(&[json!({"error": {"message": "budget used up"}})]))
        .mount(&server)
        .await;
    Mock::given(path("/v1/agents/sessions/plain/events"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    let api = agents(&server);
    let mut stream = api.stream_session_events("error", None).await.unwrap();
    let error = stream.next().await.unwrap().unwrap_err();
    assert!(error.to_string().contains("budget used up"), "{error}");
    assert!(api.stream_session_events("plain", None).await.is_err());
}

#[tokio::test]
async fn sessions_are_created_and_artifacts_downloaded() {
    let server = MockServer::start().await;
    let api = agents(&server);
    let body = json!({
        "agent": {"model": "gpt-6-luna", "instructions": "Be brief.", "tools": null},
        "environment": {"type": "self_hosted", "workspace_directory": "/work"},
        "input": [
            {"type": "message", "role": "user", "content": "Hi"},
            {"type": "function_call_output", "call_id": "c", "output": "42"}
        ],
        "expires_after": {"anchor": "last_active_at", "minutes": 30},
        "spend_control": {"limit": null},
        "metadata": {"team": "a"}
    });
    expect_body(
        &server,
        "/v1/agents/sessions",
        body,
        201,
        sample("AgentSession"),
    )
    .await;
    let input = vec![
        SessionItemInput::Message {
            role: "user".into(),
            content: "Hi".into(),
            phase: None,
        },
        SessionItemInput::FunctionCallOutput {
            call_id: "c".into(),
            output: "42".into(),
        },
    ];
    let request = CreateAgentSessionRequest::new()
        .with_agent(
            SessionAgentConfig::new()
                .with_model("gpt-6-luna")
                .with_instructions("Be brief.")
                .clear_tools(),
        )
        .with_environment(EnvironmentConfig::SelfHosted(
            SelfHostedEnvironmentConfig::new("/work"),
        ))
        .with_input(input)
        .with_expires_after(SessionExpiration::new(30))
        .with_spend_control(SessionBudget::new(None))
        .with_metadata(HashMap::from([("team".to_string(), "a".to_string())]));
    let session = api.create_session(&request).await.unwrap();
    assert_eq!(session.status, SessionStatus::Idle);

    Mock::given(method("GET"))
        .and(path("/v1/agents/sessions/s/artifacts/a%2Fb/content"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes([0, 159, 146, 150]))
        .expect(1)
        .mount(&server)
        .await;
    let content = api
        .retrieve_session_artifact_content("s", "a/b")
        .await
        .unwrap();
    assert_eq!(&content[..], [0, 159, 146, 150]);
}

#[tokio::test]
async fn vault_secrets_are_sent_but_not_printed() {
    let server = MockServer::start().await;
    let api = VaultsApi::new_with_base_url("test-key".to_string(), server.uri()).unwrap();

    expect_body(
        &server,
        "/v1/vaults",
        json!({"name": "ci"}),
        201,
        sample("Vault"),
    )
    .await;
    api.create_vault(&CreateVaultRequest::new().with_name("ci"))
        .await
        .unwrap();
    server.verify().await;

    expect_body(
        &server,
        "/v1/vaults/v_1",
        json!({"name": null}),
        200,
        sample("Vault"),
    )
    .await;
    api.update_vault("v_1", &UpdateVaultRequest::new().clear_name())
        .await
        .unwrap();
    server.verify().await;

    let body = json!({"name": "github", "auth": {"type": "environment_variable", "secret_name": "GH_TOKEN",
        "secret_value": "hunter2", "networking": {"type": "limited", "allowed_hosts": ["api.github.com"]}}});
    expect_body(
        &server,
        "/v1/vaults/v_1/credentials",
        body,
        201,
        sample("VaultCredential"),
    )
    .await;
    let request = CreateVaultCredentialRequest::new(
        "github",
        CredentialAuthInput::EnvironmentVariable {
            secret_name: "GH_TOKEN".into(),
            secret_value: "hunter2".into(),
            networking: CredentialNetworking::Limited {
                allowed_hosts: vec!["api.github.com".into()],
            },
        },
    );
    assert!(!format!("{request:?}").contains("hunter2"));
    api.create_credential("v_1", &request).await.unwrap();
    server.verify().await;

    expect_body(
        &server,
        "/v1/vaults/v_1/credentials/c_1",
        json!({"auth": {"type": "static_bearer", "token": "new"}}),
        200,
        sample("VaultCredential"),
    )
    .await;
    let request =
        RotateVaultCredentialRequest::new().with_auth(CredentialAuthUpdate::StaticBearer {
            token: "new".into(),
        });
    api.rotate_credential("v_1", "c_1", &request).await.unwrap();
    server.verify().await;
}

#[test]
fn a_rotated_credential_can_clear_its_expiry_and_scope() {
    let refresh = OauthRefreshUpdate::new().clear_scope();
    let update = McpOauthCredentialUpdate::new()
        .clear_expires_at()
        .with_refresh(refresh);
    let auth = CredentialAuthUpdate::McpOauth(Box::new(update));
    assert_eq!(
        serde_json::to_value(RotateVaultCredentialRequest::new().with_auth(auth)).unwrap(),
        json!({"auth": {"type": "mcp_oauth", "expires_at": null, "refresh": {"scope": null}}})
    );
    let kept = McpOauthCredentialUpdate::new().with_access_token("new");
    assert_eq!(
        serde_json::to_value(kept).unwrap(),
        json!({"access_token": "new"})
    );
}

/// A value with a credential where the crate doesn't expect one prints only the field names
#[test]
fn credentials_in_unmodeled_fields_stay_out_of_debug_output() {
    use openai_rust_sdk::models::admin::{AdminApiKey, ExternalStorageProvider, WebhookEndpoint};
    use openai_rust_sdk::models::containers::ContainerNetworkPolicy;
    use openai_rust_sdk::models::live::{LiveMcpTool, LiveTool};
    use openai_rust_sdk::models::realtime::{RealtimeMcpTool, RealtimeTool};
    use openai_rust_sdk::models::tools::EnhancedTool;

    fn check<T: serde::de::DeserializeOwned + serde::Serialize + std::fmt::Debug>(json: Value) {
        let value: T = serde_json::from_value(json.clone()).unwrap();
        for debug in [format!("{value:?}"), format!("{value:#?}")] {
            assert!(debug.contains("new_secret"), "{debug}");
            assert!(!debug.contains("hunter2"), "{debug}");
        }
        // It is still sent and kept as it is.
        let sent = serde_json::to_value(&value).unwrap();
        assert_eq!(sent["new_secret"], json["new_secret"]);
    }

    let new = json!({"type": "new", "new_secret": {"value": "hunter2"}});
    check::<CredentialAuthInput>(new.clone());
    check::<CredentialAuthUpdate>(new.clone());
    check::<CredentialAuth>(new.clone());
    check::<TokenEndpointAuthInput>(new.clone());
    check::<TokenEndpointAuthUpdate>(new.clone());
    check::<TokenEndpointAuth>(new.clone());
    check::<McpTransport>(new.clone());
    check::<AgentTool>(new.clone());
    check::<EnvironmentConfig>(new.clone());
    check::<ComputerUseResponse>(new.clone());
    check::<ContainerNetworkPolicy>(new.clone());
    check::<ExternalStorageProvider>(new.clone());
    check::<LiveTool>(new.clone());
    check::<RealtimeTool>(new.clone());
    check::<EnhancedTool>(new);
    // A known kind without a field that it needs
    let partial = json!({"type": "static_bearer", "token": "hunter2", "new_secret": 1});
    check::<CredentialAuthInput>(partial);

    let auth = json!({"type": "new", "token": "hunter2"});
    let with = |mut fields: Value| {
        fields["new_secret"] = json!("hunter2");
        fields
    };
    check::<CreateVaultCredentialRequest>(with(json!({"name": "n", "auth": auth})));
    check::<RotateVaultCredentialRequest>(with(json!({"auth": auth})));
    check::<McpOauthCredential>(with(
        json!({"mcp_server_url": "u", "access_token": "hunter2"}),
    ));
    check::<McpOauthCredentialUpdate>(with(json!({})));
    check::<OauthRefresh>(with(json!({"token_endpoint": "u", "client_id": "c",
        "token_endpoint_auth": {"type": "none"}})));
    check::<VaultCredential>(with(
        json!({"id": "cred_1", "object": "vault.credential", "vault_id": "vault_1",
            "name": "n", "auth": auth, "created_at": 1, "updated_at": 1}),
    ));
    check::<HostedEnvironment>(with(json!({"id": "e"})));
    check::<McpHttpTransport>(with(json!({"server_url": "u"})));
    check::<HostedEnvironmentConfig>(with(json!({})));
    check::<LiveMcpTool>(with(json!({"server_label": "l"})));
    check::<RealtimeMcpTool>(with(json!({})));
    check::<AdminApiKey>(with(
        json!({"object": "o", "id": "i", "name": "n", "owner": null}),
    ));
    check::<WebhookEndpoint>(with(json!({"id": "i", "object": "o", "created_at": 1,
        "name": "n", "url": "u", "event_types": [], "signing_secret_hint": null})));
}

#[test]
fn environment_values_and_headers_stay_out_of_debug_output() {
    let secrets = || HashMap::from([("KEY".to_string(), "hunter2".into())]);
    let http = McpHttpTransport::new("https://example.com").with_headers(secrets());
    assert_eq!(
        serde_json::to_value(&http).unwrap()["headers"],
        json!({"KEY": "hunter2"})
    );
    for debug in [
        format!("{http:?}"),
        format!(
            "{:?}",
            McpStdioTransport::new("run", "/workspace").with_env(secrets())
        ),
        format!("{:?}", HostedEnvironmentConfig::new().with_env(secrets())),
        format!(
            "{:?}",
            CreateEnvironmentTemplateRequest::new().with_env(secrets())
        ),
        format!(
            "{:?}",
            UpdateEnvironmentTemplateRequest::new().with_env(secrets())
        ),
    ] {
        assert!(!debug.contains("hunter2"), "{debug}");
    }
}

#[tokio::test]
async fn chatkit_uses_its_own_beta_header() {
    let server = MockServer::start().await;
    let api = ChatKitApi::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    let mount = |verb: &str, route: &str, reply: Value| {
        Mock::given(method(verb))
            .and(path(route))
            .and(header("openai-beta", "chatkit_beta=v1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(reply))
            .expect(1)
    };
    let session = json!({
        "id": "cksess_123", "object": "chatkit.session", "client_secret": "ek_example", "expires_at": 1735689600,
        "workflow": {"id": "workflow_alpha", "version": null, "state_variables": null, "tracing": {"enabled": true}},
        "user": "user_123", "rate_limits": {"max_requests_per_1_minute": 10}, "max_requests_per_1_minute": 10,
        "status": "active", "chatkit_configuration": {"automatic_thread_titling": {"enabled": true},
            "file_upload": {"enabled": false, "max_file_size": 512, "max_files": 10},
            "history": {"enabled": true, "recent_threads": null}}
    });
    mount("POST", "/v1/chatkit/sessions", session.clone())
        .mount(&server)
        .await;
    let request =
        CreateChatKitSessionRequest::new(WorkflowReference::new("workflow_alpha"), "user_123");
    let created = api.create_session(&request).await.unwrap();
    assert_eq!(created.client_secret.expose(), "ek_example");
    assert!(!format!("{created:?}").contains("ek_example"));
    let sent = &server.received_requests().await.unwrap()[0];
    assert_eq!(
        sent.body_json::<Value>().unwrap(),
        json!({"workflow": {"id": "workflow_alpha"}, "user": "user_123"})
    );

    mount("POST", "/v1/chatkit/sessions/cksess_123/cancel", session)
        .mount(&server)
        .await;
    api.cancel_session("cksess_123").await.unwrap();

    let thread = json!({"id": "cthr_1", "object": "chatkit.thread", "created_at": 1, "title": null,
        "status": {"type": "locked", "reason": "review"}, "user": "user_123"});
    mount("GET", "/v1/chatkit/threads", page(thread.clone()))
        .mount(&server)
        .await;
    let threads = api
        .list_threads(Some("user_123"), &StandardListParams::default())
        .await
        .unwrap();
    assert!(
        matches!(&threads.data[0].status, ChatKitThreadStatus::Locked { reason: Some(r) } if r == "review")
    );
    mount("GET", "/v1/chatkit/threads/cthr_1", thread)
        .mount(&server)
        .await;
    api.retrieve_thread("cthr_1").await.unwrap();
    mount(
        "GET",
        "/v1/chatkit/threads/cthr_1/items",
        page(sample("ChatKitThreadItem")),
    )
    .mount(&server)
    .await;
    let before = StandardListParams {
        before: Some("item_9".into()),
        ..Default::default()
    };
    api.list_thread_items("cthr_1", &before).await.unwrap();
    mount(
        "DELETE",
        "/v1/chatkit/threads/cthr_1",
        json!({"id": "cthr_1", "object": "chatkit.thread.deleted", "deleted": true}),
    )
    .mount(&server)
    .await;
    assert!(api.delete_thread("cthr_1").await.unwrap().deleted);

    let queries: Vec<_> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter_map(|request| request.url.query().map(str::to_owned))
        .collect();
    assert_eq!(queries, ["user=user_123", "before=item_9"]);
}

#[tokio::test]
async fn api_errors_and_bad_ids_are_reported() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/agents/missing"))
        .respond_with(ResponseTemplate::new(404).set_body_json(
            json!({"error": {"message": "no such agent", "type": "invalid_request_error", "code": null, "param": null}}),
        ))
        .mount(&server)
        .await;
    let api = agents(&server);
    match api.retrieve_agent("missing").await {
        Err(OpenAIError::Api {
            status_code,
            message,
        }) => {
            assert_eq!(status_code, 404);
            assert!(message.contains("no such agent"));
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        api.stream_session_events("..", None).await.err(),
        Some(OpenAIError::InvalidRequest(_))
    ));
    let chatkit = ChatKitApi::new_with_base_url("k".to_string(), server.uri()).unwrap();
    assert!(chatkit.retrieve_thread("missing").await.is_err());
    let vaults = VaultsApi::new_with_base_url("k".to_string(), server.uri()).unwrap();
    assert!(vaults.retrieve_vault("missing").await.is_err());
}

#[test]
fn a_tool_with_settings_this_sdk_does_not_know_keeps_them() {
    let wire = json!({"type": "tool_search", "execution": "server"});
    let tool: AgentTool = serde_json::from_value(wire.clone()).unwrap();
    assert!(matches!(&tool, AgentTool::Other(_)));
    assert_eq!(serde_json::to_value(&tool).unwrap(), wire);
    let bare: AgentTool = serde_json::from_value(json!({"type": "tool_search"})).unwrap();
    assert!(matches!(bare, AgentTool::ToolSearch));
}
