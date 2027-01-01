//! Conversations, containers and skills: exact requests and documented replies

#![allow(clippy::pedantic, clippy::nursery)]

use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::containers::ContainersApi;
use openai_rust_sdk::models::containers::{
    ContainerConfig, ContainerDomainSecret, ContainerMemoryLimit, ContainerNetworkPolicy,
    ContainerSkill, ContainerStatus, ListContainersParams,
};
use openai_rust_sdk::models::conversations::{
    ConversationInclude, ConversationInputItem, CreateConversationItemRequest,
    CreateConversationWithItemsRequest, ListConversationItemsParams,
};
use openai_rust_sdk::models::skills::{SkillFile, SkillUpload, UpdateSkillRequest};
use openai_rust_sdk::{ConversationsApi, OpenAIError, SkillsApi};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn api<T: ApiClientConstructors>(server: &MockServer) -> T {
    T::new_with_base_url("test-key".to_string(), server.uri()).unwrap()
}

/// Answer one route, and expect one call
async fn answer(server: &MockServer, verb: &str, route: &str, reply: Value) {
    Mock::given(method(verb))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(server)
        .await;
}

/// Answer one route, and expect exactly this JSON body
async fn answer_body(server: &MockServer, route: &str, body: Value, reply: Value) {
    Mock::given(method("POST"))
        .and(path(route))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(server)
        .await;
}

/// Decoded query of the latest request
async fn last_query(server: &MockServer) -> Vec<(String, String)> {
    let requests = server.received_requests().await.unwrap();
    let url = &requests.last().unwrap().url;
    url.query_pairs().into_owned().collect()
}

/// Raw body of the latest request as text
async fn last_body(server: &MockServer) -> String {
    let requests = server.received_requests().await.unwrap();
    String::from_utf8_lossy(&requests.last().unwrap().body).into_owned()
}

fn pairs(query: &[(&str, &str)]) -> Vec<(String, String)> {
    query
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn message(id: &str, text: &str) -> Value {
    json!({"type": "message", "id": id, "status": "completed", "role": "user",
        "content": [{"type": "input_text", "text": text}]})
}

fn item_list(items: Value) -> Value {
    json!({"object": "list", "data": items, "first_id": "msg_abc", "last_id": "msg_def", "has_more": false})
}

#[tokio::test]
async fn conversation_items_are_created_as_a_list() {
    let server = MockServer::start().await;
    let api: ConversationsApi = api(&server);
    answer_body(
        &server,
        "/v1/conversations/conv_123/items",
        json!({"items": [
            {"type": "message", "role": "user", "content": "Hello!"},
            {"type": "function_call_output", "call_id": "call_1", "output": "42"},
            {"type": "mcp_approval_response", "approve": true, "approval_request_id": "mcpr_1"}
        ]}),
        item_list(json!([
            message("msg_abc", "Hello!"),
            message("msg_def", "x")
        ])),
    )
    .await;
    let items = [
        ConversationInputItem::message("user", "Hello!"),
        ConversationInputItem::FunctionCallOutput {
            call_id: "call_1".into(),
            output: "42".into(),
        },
        json!({"type": "mcp_approval_response", "approve": true, "approval_request_id": "mcpr_1"})
            .into(),
    ];
    let include = [
        ConversationInclude::EncryptedReasoning,
        ConversationInclude::InputImageUrls,
    ];
    let added = api
        .create_conversation_items("conv_123", &items, &include)
        .await
        .unwrap();
    assert_eq!(added.data[0].id.as_deref(), Some("msg_abc"));
    assert_eq!(added.data[0].text(), "Hello!");
    assert_eq!(
        last_query(&server).await,
        pairs(&[
            ("include", "reasoning.encrypted_content"),
            ("include", "message.input_image.image_url")
        ])
    );

    server.reset().await;
    let part = json!({"type": "input_text", "text": "Hi"});
    answer_body(
        &server,
        "/v1/conversations/conv_123/items",
        json!({"items": [{"type": "message", "role": "user", "content": [part]}]}),
        item_list(json!([message("msg_abc", "Hi")])),
    )
    .await;
    let single = CreateConversationItemRequest {
        type_field: "message".into(),
        role: Some("user".into()),
        content: Some(vec![part]),
    };
    let item = api
        .create_conversation_item("conv_123", &single)
        .await
        .unwrap();
    assert_eq!(item.text(), "Hi");
}

#[tokio::test]
async fn conversation_items_of_any_type_are_listed_read_and_deleted() {
    let server = MockServer::start().await;
    let api: ConversationsApi = api(&server);
    let call = json!({"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "f",
        "arguments": "{}", "status": "completed"});
    let future = json!({"type": "hologram_call", "id": "h_1", "beam": [1, 2]});
    let custom =
        json!({"type": "custom_tool_call", "call_id": "call_2", "name": "sql", "input": "x"});
    answer(
        &server,
        "GET",
        "/v1/conversations/conv_1/items",
        item_list(json!([message("msg_1", "Hello"), call, future, custom])),
    )
    .await;
    let params = ListConversationItemsParams {
        limit: Some(10),
        order: Some("asc".into()),
        after: Some("msg_0".into()),
        include: vec![ConversationInclude::WebSearchSources],
    };
    let list = api
        .list_conversation_items("conv_1", Some(&params))
        .await
        .unwrap();
    assert_eq!(
        last_query(&server).await,
        pairs(&[
            ("limit", "10"),
            ("order", "asc"),
            ("after", "msg_0"),
            ("include", "web_search_call.action.sources")
        ])
    );
    assert_eq!(list.data[1].extra["call_id"], "call_1");
    assert_eq!(list.data[2].clone().into_value(), future);
    assert!(list.data[3].id.is_none());

    answer(&server, "GET", "/v1/conversations/conv_1/items/fc_1", call).await;
    let item = api
        .retrieve_conversation_item_with(
            "conv_1",
            "fc_1",
            &[ConversationInclude::FileSearchResults],
        )
        .await
        .unwrap();
    assert_eq!(item.type_field, "function_call");
    assert_eq!(
        last_query(&server).await,
        pairs(&[("include", "file_search_call.results")])
    );

    let conversation =
        json!({"id": "conv_1", "object": "conversation", "created_at": 1, "metadata": {"a": "b"}});
    answer(
        &server,
        "DELETE",
        "/v1/conversations/conv_1/items/fc_1",
        conversation.clone(),
    )
    .await;
    let after = api
        .delete_conversation_item("conv_1", "fc_1")
        .await
        .unwrap();
    assert_eq!(after.id, "conv_1");

    answer_body(
        &server,
        "/v1/conversations",
        json!({"items": [{"type": "message", "role": "user", "content": "Hi"}], "safety_identifier": "u1"}),
        conversation,
    )
    .await;
    let request =
        CreateConversationWithItemsRequest::new(vec![ConversationInputItem::message("user", "Hi")])
            .with_safety_identifier("u1");
    api.create_conversation_with_items(&request).await.unwrap();

    assert!(matches!(
        api.retrieve_conversation("../files").await,
        Err(OpenAIError::ApiError { status: 404, .. })
    ));
    assert_eq!(
        server
            .received_requests()
            .await
            .unwrap()
            .last()
            .unwrap()
            .url
            .path(),
        "/v1/conversations/..%2Ffiles"
    );
}

fn container() -> Value {
    json!({"id": "cntr_1", "object": "container", "created_at": 1747857508, "status": "running",
        "expires_after": {"anchor": "last_active_at", "minutes": 20}, "last_active_at": 1747857508,
        "network_policy": {"type": "allowlist", "allowed_domains": ["api.buildkite.com"]},
        "memory_limit": "4g", "name": "My Container"})
}

#[tokio::test]
async fn containers_match_the_documented_example() {
    let server = MockServer::start().await;
    let api: ContainersApi = api(&server);
    answer_body(
        &server,
        "/v1/containers",
        json!({"name": "My Container", "memory_limit": "4g", "file_ids": ["file_1"],
            "expires_after": {"anchor": "last_active_at", "minutes": 20},
            "skills": [{"type": "skill_reference", "skill_id": "skill_1"},
                {"type": "skill_reference", "skill_id": "openai-spreadsheets", "version": "latest"}],
            "network_policy": {"type": "allowlist", "allowed_domains": ["api.buildkite.com"],
                "domain_secrets": [{"domain": "api.buildkite.com", "name": "KEY", "value": "hunter2"}]}}),
        container(),
    )
    .await;
    let policy = ContainerNetworkPolicy::Allowlist {
        allowed_domains: vec!["api.buildkite.com".into()],
        domain_secrets: Some(vec![ContainerDomainSecret::new(
            "api.buildkite.com",
            "KEY",
            "hunter2",
        )]),
    };
    let config = ContainerConfig::new("My Container")
        .with_memory_limit(ContainerMemoryLimit::FourGb)
        .with_file_ids(vec!["file_1".into()])
        .with_expires_after_minutes(20)
        .with_skills(vec![
            ContainerSkill::reference("skill_1"),
            ContainerSkill::reference_version("openai-spreadsheets", "latest"),
        ])
        .with_network_policy(policy);
    let created = api.create_container(config).await.unwrap();
    assert_eq!(created.status, ContainerStatus::Running);
    assert_eq!(created.last_active_at, Some(1747857508));
    assert_eq!(created.expires_after.unwrap().minutes, Some(20));

    let mut unknown = container();
    unknown["status"] = json!("hibernating");
    answer(
        &server,
        "GET",
        "/v1/containers",
        json!({"object": "list", "data": [unknown], "first_id": "cntr_1", "last_id": "cntr_1", "has_more": false}),
    )
    .await;
    let list = api
        .list_containers(Some(ListContainersParams {
            limit: Some(3),
            name: Some("My Container".into()),
            ..Default::default()
        }))
        .await
        .unwrap();
    assert_eq!(list.data[0].status.as_str(), "hibernating");
    assert_eq!(
        last_query(&server).await,
        pairs(&[("limit", "3"), ("name", "My Container")])
    );

    answer(&server, "GET", "/v1/containers/cntr_1", container()).await;
    api.get_container("cntr_1").await.unwrap();
    answer(
        &server,
        "DELETE",
        "/v1/containers/cntr_1",
        json!({"id": "cntr_1", "object": "container.deleted", "deleted": true}),
    )
    .await;
    api.delete_container("cntr_1").await.unwrap();
    assert!(matches!(
        api.delete_container("a/b").await,
        Err(OpenAIError::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn container_files_are_uploaded_copied_and_downloaded() {
    let server = MockServer::start().await;
    let api: ContainersApi = api(&server);
    let file = json!({"id": "cfile_1", "object": "container.file", "created_at": 1747848842, "bytes": 880,
        "container_id": "cntr_1", "path": "/mnt/data/a.txt", "source": "user"});
    answer(&server, "POST", "/v1/containers/cntr_1/files", file.clone()).await;
    let uploaded = api
        .upload_file_content("cntr_1", "a.txt", b"hello".to_vec())
        .await
        .unwrap();
    assert_eq!(uploaded.path, "/mnt/data/a.txt");
    let body = last_body(&server).await;
    assert!(
        body.contains(r#"name="file"; filename="a.txt""#) && body.contains("hello"),
        "{body}"
    );
    assert!(!body.contains("purpose"), "{body}");

    server.reset().await;
    answer_body(
        &server,
        "/v1/containers/cntr_1/files",
        json!({"file_id": "file_9"}),
        file.clone(),
    )
    .await;
    api.add_file("cntr_1", "file_9").await.unwrap();

    answer(
        &server,
        "GET",
        "/v1/containers/cntr_1/files",
        json!({"object": "list", "data": [file], "first_id": "cfile_1", "last_id": "cfile_1", "has_more": false}),
    )
    .await;
    assert_eq!(api.list_files("cntr_1").await.unwrap().data[0].bytes, 880);

    Mock::given(method("GET"))
        .and(path("/v1/containers/cntr_1/files/cfile_1/content"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes([0, 159, 146, 150]))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(
        api.download_file("cntr_1", "cfile_1").await.unwrap(),
        [0, 159, 146, 150]
    );
    answer(
        &server,
        "DELETE",
        "/v1/containers/cntr_1/files/cfile_1",
        json!({"id": "cfile_1", "object": "container.file.deleted", "deleted": true}),
    )
    .await;
    api.delete_file("cntr_1", "cfile_1").await.unwrap();
}

fn skill() -> Value {
    json!({"id": "skill_1", "object": "skill", "name": "csv", "description": "d", "created_at": 1,
        "default_version": "1", "latest_version": "2"})
}

fn skill_version() -> Value {
    json!({"id": "skillver_2", "object": "skill.version", "skill_id": "skill_1", "version": "2",
        "created_at": 1, "name": "csv", "description": "d"})
}

#[tokio::test]
async fn skills_are_uploaded_as_files_or_zip() {
    let server = MockServer::start().await;
    let api: SkillsApi = api(&server);
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("csv-report");
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(root.join("SKILL.md"), "# CSV").unwrap();
    std::fs::write(root.join("scripts/run.py"), "print()").unwrap();

    let upload = SkillUpload::from_dir(&root).await.unwrap();
    assert_eq!(
        upload,
        SkillUpload::files([
            SkillFile::new("csv-report/SKILL.md", "# CSV"),
            SkillFile::new("csv-report/scripts/run.py", "print()"),
        ])
    );
    // A link gives the skill its own name.
    #[cfg(unix)]
    {
        let link = directory.path().join("link");
        std::os::unix::fs::symlink(&root, &link).unwrap();
        let linked = SkillUpload::from_dir(link).await.unwrap();
        let expected = SkillUpload::files([
            SkillFile::new("link/SKILL.md", "# CSV"),
            SkillFile::new("link/scripts/run.py", "print()"),
        ]);
        assert_eq!(linked, expected);
    }
    Mock::given(method("POST"))
        .and(path("/v1/skills"))
        .respond_with(ResponseTemplate::new(200).set_body_json(skill()))
        .expect(1)
        .mount(&server)
        .await;
    let created = api.create_skill(upload).await.unwrap();
    assert_eq!(created.default_version.as_deref(), Some("1"));
    let body = last_body(&server).await;
    for part in [
        r#"name="files[]"; filename="csv-report/SKILL.md""#,
        r#"name="files[]"; filename="csv-report/scripts/run.py""#,
        "# CSV",
    ] {
        assert!(body.contains(part), "{part} missing in {body}");
    }

    answer(
        &server,
        "POST",
        "/v1/skills/skill_1/versions",
        skill_version(),
    )
    .await;
    let version = api
        .create_skill_version("skill_1", SkillUpload::zip(*b"PK34"), true)
        .await
        .unwrap();
    assert_eq!(version.version.as_deref(), Some("2"));
    let body = last_body(&server).await;
    assert!(
        body.contains(r#"name="files"; filename="skill.zip""#),
        "{body}"
    );
    assert!(body.contains("application/zip") && body.contains("PK34"));
    assert!(body.contains("name=\"default\"\r\n\r\ntrue"), "{body}");

    assert!(matches!(
        api.create_skill(SkillUpload::files([])).await,
        Err(OpenAIError::InvalidRequest(_))
    ));
    assert!(matches!(
        SkillUpload::from_dir(directory.path().join("missing")).await,
        Err(OpenAIError::FileError(_))
    ));
}

#[tokio::test]
async fn skills_are_read_updated_and_deleted() {
    let server = MockServer::start().await;
    let api: SkillsApi = api(&server);
    answer_body(
        &server,
        "/v1/skills/skill_1",
        json!({"default_version": "2"}),
        skill(),
    )
    .await;
    api.update_skill("skill_1", &UpdateSkillRequest::new("2"))
        .await
        .unwrap();

    for route in [
        "/v1/skills/skill_1/content",
        "/v1/skills/skill_1/versions/2/content",
    ] {
        Mock::given(method("GET"))
            .and(path(route))
            .respond_with(
                ResponseTemplate::new(200).set_body_raw(*b"PK\x03\x04", "application/zip"),
            )
            .expect(1)
            .mount(&server)
            .await;
    }
    assert_eq!(
        api.retrieve_skill_content("skill_1").await.unwrap(),
        b"PK\x03\x04"
    );
    assert_eq!(
        api.retrieve_skill_version_content("skill_1", "2")
            .await
            .unwrap(),
        b"PK\x03\x04"
    );

    let list = |item| json!({"object": "list", "data": [item], "first_id": null, "last_id": null, "has_more": false});
    answer(&server, "GET", "/v1/skills", list(skill())).await;
    assert_eq!(api.list_skills(None).await.unwrap().data.len(), 1);
    answer(&server, "GET", "/v1/skills/skill_1", skill()).await;
    api.retrieve_skill("skill_1").await.unwrap();
    answer(
        &server,
        "GET",
        "/v1/skills/skill_1/versions",
        list(skill_version()),
    )
    .await;
    api.list_skill_versions("skill_1", None).await.unwrap();
    answer(
        &server,
        "GET",
        "/v1/skills/skill_1/versions/2",
        skill_version(),
    )
    .await;
    api.retrieve_skill_version("skill_1", "2").await.unwrap();
    answer(
        &server,
        "DELETE",
        "/v1/skills/skill_1/versions/2",
        json!({"id": "skillver_2", "object": "skill.version.deleted", "deleted": true, "version": "2"}),
    )
    .await;
    let deleted = api.delete_skill_version("skill_1", "2").await.unwrap();
    assert_eq!(deleted.version.as_deref(), Some("2"));
    answer(
        &server,
        "DELETE",
        "/v1/skills/skill_1",
        json!({"id": "skill_1", "object": "skill.deleted", "deleted": true}),
    )
    .await;
    assert!(api.delete_skill("skill_1").await.unwrap().deleted);
    assert!(api.retrieve_skill("missing").await.is_err());
}
