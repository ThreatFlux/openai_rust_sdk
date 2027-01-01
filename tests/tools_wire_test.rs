//! Hosted tools and tool choices in the format that `POST /v1/responses` documents.
//!
//! `test_data/tools_wire.json` holds every tool of the API's `Tool` union with all of its
//! fields. It was checked against OpenAI's OpenAPI description 2.3.0.

#![allow(clippy::pedantic, clippy::nursery)]

use httpmock::prelude::*;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::responses_v2::ResponsesApiV2;
use openai_rust_sdk::models::containers::{ContainerMemoryLimit, ContainerNetworkPolicy};
use openai_rust_sdk::models::functions::ToolChoice;
use openai_rust_sdk::models::images::{ImageComplexity, ImageOutputFormat};
use openai_rust_sdk::models::responses::ResponseRequest;
use openai_rust_sdk::models::responses_v2::{CreateResponseRequest, from_legacy_request};
use openai_rust_sdk::models::tools::*;
use openai_rust_sdk::models::vector_stores::AttributeFilter;
use serde_json::{Value, json};
use std::collections::HashMap;

fn wire(tool: EnhancedTool) -> Value {
    serde_json::to_value(tool).unwrap()
}

#[test]
fn every_documented_tool_keeps_all_of_its_fields() {
    let samples: Vec<Value> =
        serde_json::from_str(include_str!("../test_data/tools_wire.json")).unwrap();
    for sample in samples {
        let tool: EnhancedTool = serde_json::from_value(sample.clone()).unwrap();
        assert!(!matches!(tool, EnhancedTool::Raw(_)), "untyped: {sample}");
        assert_eq!(wire(tool), sample);
    }
}

#[test]
fn unknown_tools_are_sent_and_decoded_as_they_are() {
    let tool = json!({"type": "teleport", "range": 5});
    assert_eq!(wire(EnhancedTool::Raw(tool.clone().into())), tool);
    assert!(matches!(
        serde_json::from_value(tool).unwrap(),
        EnhancedTool::Raw(_)
    ));
}

#[test]
fn code_interpreter_always_names_a_container() {
    assert_eq!(
        wire(ToolBuilder::code_interpreter().build()),
        json!({"type": "code_interpreter", "container": {"type": "auto"}})
    );
    assert_eq!(
        wire(
            ToolBuilder::code_interpreter()
                .container_id("cntr_1")
                .build()
        ),
        json!({"type": "code_interpreter", "container": "cntr_1"})
    );
    assert_eq!(
        wire(
            ToolBuilder::code_interpreter()
                .file_ids(vec!["file_1".into()])
                .memory_limit(ContainerMemoryLimit::FourGb)
                .network_policy(ContainerNetworkPolicy::allowlist(["pypi.org"]))
                .build()
        ),
        json!({"type": "code_interpreter", "container": {
            "type": "auto", "file_ids": ["file_1"], "memory_limit": "4g",
            "network_policy": {"type": "allowlist", "allowed_domains": ["pypi.org"]}}})
    );
}

#[test]
fn computer_tools_use_the_current_names() {
    assert_eq!(wire(ToolBuilder::computer()), json!({"type": "computer"}));
    assert_eq!(
        wire(ToolBuilder::computer_use_preview(
            ComputerEnvironment::Browser,
            1024,
            768
        )),
        json!({"type": "computer_use_preview", "environment": "browser",
            "display_width": 1024, "display_height": 768})
    );
}

#[test]
fn mcp_servers_connectors_and_tunnels() {
    assert_eq!(
        wire(ToolBuilder::mcp("docs", "https://mcp.example.com").build()),
        json!({"type": "mcp", "server_label": "docs", "server_url": "https://mcp.example.com"})
    );
    assert_eq!(
        wire(
            ToolBuilder::mcp("docs", "https://mcp.example.com")
                .require_approval(McpApproval::Never)
                .allowed_tools(vec!["read".to_string()])
                .header("X-Team", "a")
                .build()
        ),
        json!({"type": "mcp", "server_label": "docs", "server_url": "https://mcp.example.com",
            "require_approval": "never", "allowed_tools": ["read"], "headers": {"X-Team": "a"}})
    );
    let connector = ToolBuilder::mcp_connector("mail", McpConnector::Gmail)
        .authorization("oauth-token")
        .require_approval(McpApproval::Filter(
            McpApprovalFilter::new()
                .with_never(McpToolFilter::new().with_read_only(true))
                .with_always(McpToolFilter::new().with_tool_names(vec!["send".into()])),
        ))
        .build();
    assert!(!format!("{connector:?}").contains("oauth-token"));
    assert_eq!(
        wire(connector),
        json!({"type": "mcp", "server_label": "mail", "connector_id": "connector_gmail",
            "authorization": "oauth-token", "require_approval": {
                "never": {"read_only": true}, "always": {"tool_names": ["send"]}}})
    );
    assert_eq!(
        wire(ToolBuilder::mcp_tunnel("internal", "tunnel_1").build()),
        json!({"type": "mcp", "server_label": "internal", "tunnel_id": "tunnel_1"})
    );
}

#[test]
fn file_search_options() {
    let tool = ToolBuilder::file_search(vec!["vs_1".into()])
        .max_num_results(10)
        .filters(AttributeFilter::eq("team", "support"))
        .ranking_options(
            FileSearchRankingOptions::new()
                .with_score_threshold(0.5)
                .with_hybrid_search(HybridSearchWeights {
                    embedding_weight: 0.75,
                    text_weight: 0.25,
                }),
        )
        .build();
    assert_eq!(
        wire(tool),
        json!({"type": "file_search", "vector_store_ids": ["vs_1"], "max_num_results": 10,
            "filters": {"type": "eq", "key": "team", "value": "support"},
            "ranking_options": {"score_threshold": 0.5,
                "hybrid_search": {"embedding_weight": 0.75, "text_weight": 0.25}}})
    );
}

#[test]
#[allow(deprecated)]
fn renamed_builder_methods_send_the_documented_fields() {
    assert_eq!(
        wire(
            ToolBuilder::file_search(vec!["vs_1".into()])
                .max_chunks(3)
                .build()
        )["max_num_results"],
        3
    );
    assert_eq!(
        wire(
            ToolBuilder::web_search_advanced()
                .include_domains(vec!["example.com".into()])
                .build()
        ),
        json!({"type": "web_search", "filters": {"allowed_domains": ["example.com"]}})
    );
}

#[test]
fn web_search_options() {
    assert_eq!(
        wire(ToolBuilder::web_search()),
        json!({"type": "web_search_preview"})
    );
    let tool = ToolBuilder::web_search_advanced()
        .allowed_domains(vec!["example.com".into()])
        .user_location(UserLocation::new().with_city("Detroit").with_country("US"))
        .search_context_size(WebSearchContextSize::Low)
        .external_web_access(false)
        .build();
    assert_eq!(
        wire(tool),
        json!({"type": "web_search", "filters": {"allowed_domains": ["example.com"]},
            "user_location": {"type": "approximate", "city": "Detroit", "country": "US"},
            "search_context_size": "low", "external_web_access": false})
    );
}

#[test]
fn image_generation_options() {
    let tool = ToolBuilder::image_generation()
        .model("gpt-image-2.6-flare")
        .size("1536x1024")
        .quality("high")
        .complexity(ImageComplexity::Low)
        .output_format(ImageOutputFormat::Webp)
        .partial_images(2)
        .action(ImageGenerationAction::Generate)
        .build();
    assert_eq!(
        wire(tool),
        json!({"type": "image_generation", "model": "gpt-image-2.6-flare", "size": "1536x1024",
            "quality": "high", "complexity": "low", "output_format": "webp",
            "partial_images": 2, "action": "generate"})
    );
}

#[test]
fn deferred_functions_in_a_namespace_with_tool_search() {
    let namespace = NamespaceToolConfig::new("crm", "Customers")
        .with_function(
            FunctionTool::new("find", "Find", json!({"type": "object"}))
                .with_defer_loading(true)
                .with_async(true)
                .with_output_schema(json!({"type": "string"})),
        )
        .with_custom_tool(
            CustomToolConfig::new("query").with_format(CustomToolFormat::Grammar {
                syntax: GrammarSyntax::Regex,
                definition: "[a-z]+".into(),
            }),
        );
    assert_eq!(
        wire(EnhancedTool::Namespace(namespace)),
        json!({"type": "namespace", "name": "crm", "description": "Customers", "tools": [
            {"type": "function", "name": "find", "description": "Find",
                "parameters": {"type": "object"}, "defer_loading": true, "async": true,
                "output_schema": {"type": "string"}},
            {"type": "custom", "name": "query",
                "format": {"type": "grammar", "syntax": "regex", "definition": "[a-z]+"}}]})
    );
    assert_eq!(
        wire(EnhancedTool::ToolSearch(ToolSearchConfig::server())),
        json!({"type": "tool_search", "execution": "server"})
    );
    let minimal: EnhancedTool = serde_json::from_value(json!({"type": "tool_search"})).unwrap();
    assert!(matches!(minimal, EnhancedTool::ToolSearch(_)));
}

#[test]
fn function_builder_options() {
    let tool = ToolBuilder::function("find", "Find")
        .parameters(json!({"type": "object"}))
        .strict(true)
        .asynchronous(true)
        .build();
    assert_eq!(
        wire(tool),
        json!({"type": "function", "name": "find", "description": "Find",
            "parameters": {"type": "object"}, "strict": true, "async": true})
    );
}

#[test]
fn shell_environments() {
    assert_eq!(
        wire(EnhancedTool::Shell(ShellToolConfig::new(
            ShellEnvironment::ContainerAuto(
                ShellContainer::new().with_network_policy(ContainerNetworkPolicy::Disabled)
            )
        ))),
        json!({"type": "shell", "environment": {
            "type": "container_auto", "network_policy": {"type": "disabled"}}})
    );
    for (environment, expected) in [
        (ShellEnvironment::local(), json!({"type": "local"})),
        (
            ShellEnvironment::container("cntr_1"),
            json!({"type": "container_reference", "container_id": "cntr_1"}),
        ),
    ] {
        assert_eq!(Value::from(environment), expected);
    }
}

#[test]
fn every_documented_tool_choice() {
    let cases = [
        (EnhancedToolChoice::Auto, json!("auto")),
        (EnhancedToolChoice::Required, json!("required")),
        (EnhancedToolChoice::None, json!("none")),
        (
            EnhancedToolChoice::function("find"),
            json!({"type": "function", "name": "find"}),
        ),
        (
            EnhancedToolChoice::custom("sql"),
            json!({"type": "custom", "name": "sql"}),
        ),
        (
            EnhancedToolChoice::mcp("docs"),
            json!({"type": "mcp", "server_label": "docs"}),
        ),
        (
            EnhancedToolChoice::mcp_tool("docs", "read"),
            json!({"type": "mcp", "server_label": "docs", "name": "read"}),
        ),
        (
            EnhancedToolChoice::hosted(HostedTool::Computer),
            json!({"type": "computer"}),
        ),
        (
            EnhancedToolChoice::hosted(HostedTool::ApplyPatch),
            json!({"type": "apply_patch"}),
        ),
        (
            EnhancedToolChoice::allowed_tools(
                AllowedToolsMode::Required,
                vec![
                    ToolReference::function("find"),
                    ToolReference::mcp("docs"),
                    ToolReference::hosted(HostedTool::ImageGeneration),
                ],
            ),
            json!({"type": "allowed_tools", "mode": "required", "tools": [
                {"type": "function", "name": "find"}, {"type": "mcp", "server_label": "docs"},
                {"type": "image_generation"}]}),
        ),
    ];
    for (choice, expected) in cases {
        assert_eq!(serde_json::to_value(&choice).unwrap(), expected);
        let decoded: EnhancedToolChoice = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(
            std::mem::discriminant(&decoded),
            std::mem::discriminant(&choice)
        );
        let payload = CreateResponseRequest::new_text("gpt-6-luna", "Hi")
            .with_enhanced_tool_choice(choice)
            .to_payload()
            .unwrap();
        assert_eq!(payload["tool_choice"], expected);
    }
}

#[test]
fn simple_tool_choices_serialize_as_strings() {
    for (choice, expected) in [
        (ToolChoice::Auto, "auto"),
        (ToolChoice::Required, "required"),
        (ToolChoice::None, "none"),
    ] {
        assert_eq!(serde_json::to_value(&choice).unwrap(), expected);
    }
}

#[tokio::test]
async fn convenience_methods_send_valid_tools() {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/v1/responses")
                .json_body(json!({"model": "gpt-6-luna", "input": "Hi", "tools": [
                    {"type": "web_search_preview"},
                    {"type": "file_search", "vector_store_ids": ["vs_1"]},
                    {"type": "mcp", "server_label": "docs", "server_url": "https://mcp.example.com"},
                    {"type": "code_interpreter", "container": {"type": "auto"}}
                ]}));
            then.status(200).json_body(json!({
                "id": "resp_1", "object": "response", "created_at": 1, "status": "completed",
                "output": []}));
        })
        .await;

    let request = ResponseRequest::new_text("gpt-6-luna", "Hi")
        .with_web_search()
        .with_file_search(vec!["vs_1".into()])
        .with_mcp_server("docs", "https://mcp.example.com")
        .with_enhanced_tool(ToolBuilder::code_interpreter().build());
    ResponsesApiV2::new_with_base_url("test-key", &server.base_url())
        .unwrap()
        .create_response(&from_legacy_request(&request))
        .await
        .unwrap();
    mock.assert_async().await;
}

#[test]
fn an_mcp_tool_reaches_its_server_in_one_way() {
    use openai_rust_sdk::models::live::LiveMcpTool;
    use openai_rust_sdk::models::realtime::RealtimeMcpTool;

    let tool = McpTool::server("crm", "https://example.com").with_tunnel_id("tunnel_1");
    assert_eq!(tool.server_url, None);
    let tool = tool.with_connector_id(McpConnector::OutlookEmail);
    assert_eq!(
        wire(EnhancedTool::Mcp(tool.clone())),
        json!({"type": "mcp", "server_label": "crm", "connector_id": "connector_outlookemail"})
    );
    let tool = tool.with_server_url("https://example.com");
    assert!(tool.connector_id.is_none());

    let expected = json!({"server_label": "crm", "tunnel_id": "tunnel_1"});
    let tool = RealtimeMcpTool::server("crm", "https://example.com")
        .with_connector_id("connector_gmail")
        .with_tunnel_id("tunnel_1");
    assert_eq!(serde_json::to_value(tool).unwrap(), expected);
    let tool = LiveMcpTool::new()
        .with_server_label("crm")
        .with_server_url("https://example.com")
        .with_connector_id("connector_gmail")
        .with_tunnel_id("tunnel_1");
    assert_eq!(serde_json::to_value(tool).unwrap(), expected);
}

/// A token goes only to the server it was set for
#[test]
fn another_mcp_server_doesnt_get_the_credentials() {
    use openai_rust_sdk::models::live::LiveMcpTool;
    use openai_rust_sdk::models::realtime::RealtimeMcpTool;

    macro_rules! check {
        ($tool:expr, $connector:expr) => {
            let headers = || HashMap::from([("X-Key".to_string(), "dummy".into())]);
            // Set before the first server, they are for that server.
            let tool = $tool
                .with_authorization("dummy")
                .with_headers(headers())
                .with_connector_id($connector);
            let sent = serde_json::to_value(tool.clone()).unwrap();
            assert_eq!(sent["authorization"], "dummy");
            assert_eq!(sent["headers"], json!({"X-Key": "dummy"}));
            for moved in [
                tool.clone().with_server_url("https://example.com"),
                tool.clone().with_tunnel_id("tunnel_1"),
                tool.with_server_url("https://example.com")
                    .with_authorization("dummy")
                    .with_headers(headers())
                    .with_server_url("https://example.org"),
            ] {
                let sent = serde_json::to_string(&moved).unwrap();
                assert!(!sent.contains("dummy"), "{sent}");
                let sent = serde_json::to_value(moved.with_authorization("new")).unwrap();
                assert_eq!(sent["authorization"], "new");
            }
        };
    }
    check!(McpTool::new("crm"), McpConnector::Gmail);
    check!(
        RealtimeMcpTool::new().with_server_label("crm"),
        "connector_gmail"
    );
    check!(
        LiveMcpTool::new().with_server_label("crm"),
        "connector_gmail"
    );
}

#[test]
fn credentials_in_requests_kept_as_json_stay_out_of_debug_output() {
    use openai_rust_sdk::api::responses_websocket::{ResponsesClientEvent, ResponsesCreate};
    use openai_rust_sdk::models::agents::{FileInput, SetupCommand};
    use openai_rust_sdk::models::containers::ContainerDomainSecret;
    use openai_rust_sdk::models::realtime::RealtimeSessionParams;
    use openai_rust_sdk::models::responses_v2::CompactResponseRequest;

    let shell = ShellEnvironment::ContainerAuto(ShellContainer::new().with_network_policy(
        ContainerNetworkPolicy::Allowlist {
            allowed_domains: vec!["example.com".into()],
            domain_secrets: Some(vec![ContainerDomainSecret::new(
                "example.com",
                "KEY",
                "hidden",
            )]),
        },
    ));
    let mcp = ToolBuilder::mcp("crm", "https://example.com").authorization("hidden");
    let request =
        CreateResponseRequest::new_text("gpt-6.3-astra", "Hello").with_enhanced_tools(vec![
            mcp.build(),
            EnhancedTool::Shell(ShellToolConfig::new(shell)),
        ]);
    let json = request.to_payload().unwrap();
    let create = ResponsesCreate::new(&request).unwrap();
    let compact = CompactResponseRequest::try_from(&request).unwrap();
    let file = FileInput::Inline {
        data: "hidden".into(),
        path: "/workspace/a".into(),
    };
    // Each is sent with the credential, but printed without it.
    let printed = [
        (json.to_string(), format!("{request:?}")),
        (
            serde_json::to_string(&create).unwrap(),
            format!("{create:?}"),
        ),
        (
            compact.to_payload().unwrap().to_string(),
            format!("{compact:?}"),
        ),
        (serde_json::to_string(&file).unwrap(), format!("{file:?}")),
    ];
    for (sent, debug) in printed {
        assert!(sent.contains("hidden"), "{sent}");
        assert!(!debug.contains("hidden"), "{debug}");
    }
    let raw = json!({"type": "future", "authorization": "hidden"});
    for debug in [
        format!("{:?}", SetupCommand::new("curl -H hidden")),
        format!("{:?}", RealtimeSessionParams::from(raw.clone())),
        format!("{:?}", ResponsesClientEvent::Other(raw.into())),
    ] {
        assert!(!debug.contains("hidden"), "{debug}");
    }
}
