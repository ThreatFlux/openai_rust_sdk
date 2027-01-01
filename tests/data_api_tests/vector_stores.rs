//! Vector stores, their files and search

use super::*;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::vector_stores::VectorStoresApi;
use openai_rust_sdk::models::vector_stores::*;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

type Api = VectorStoresApi;

const STORE: &str = "vector_store_id";

#[tokio::test]
async fn stores() {
    let request = VectorStoreRequest::builder()
        .name("FAQ")
        .description("Questions")
        .add_file_id("file_1")
        .chunking_strategy(ChunkingStrategy::static_chunking(800, 400))
        .build();
    let store = check!("POST /v1/vector_stores", json!({"name": "FAQ", "description": "Questions",
        "file_ids": ["file_1"], "chunking_strategy": {"type": "static",
        "static": {"max_chunk_size_tokens": 800, "chunk_overlap_tokens": 400}}}),
        api => api.create_vector_store(request));
    assert!(store.description.is_some());
    let page = ListVectorStoresParams::new()
        .with_limit(2)
        .with_after("vs_1");
    check!("GET /v1/vector_stores", "limit=2&after=vs_1", api => api.list_vector_stores(Some(page)));
    check!("GET /v1/vector_stores/{vector_store_id}", api => api.retrieve_vector_store(STORE));
    let request = VectorStoreRequest::new().with_expires_after(ExpirationPolicy::new_days(7));
    check!("POST /v1/vector_stores/{vector_store_id}",
        json!({"expires_after": {"anchor": "last_active_at", "days": 7}}),
        api => api.modify_vector_store(STORE, request));
    check!("DELETE /v1/vector_stores/{vector_store_id}", api => api.delete_vector_store(STORE));
}

#[tokio::test]
async fn files() {
    let request = VectorStoreFileRequest::new("file_1")
        .with_chunking_strategy(ChunkingStrategy::auto())
        .with_attribute("team", "support")
        .with_attribute("year", 2026);
    check!("POST /v1/vector_stores/{vector_store_id}/files",
        json!({"file_id": "file_1", "chunking_strategy": {"type": "auto"},
            "attributes": {"team": "support", "year": 2026}}),
        api => api.create_vector_store_file(STORE, request));
    let filter = ListVectorStoreFilesParams::new().with_filter(VectorStoreFileStatus::InProgress);
    check!("GET /v1/vector_stores/{vector_store_id}/files", "filter=in_progress",
        api => api.list_vector_store_files(STORE, Some(filter)));
    check!("GET /v1/vector_stores/{vector_store_id}/files/{file_id}",
        api => api.retrieve_vector_store_file(STORE, "file_id"));
    let file = check!("POST /v1/vector_stores/{vector_store_id}/files/{file_id}",
        json!({"attributes": {"key1": "value1"}}),
        api => api.update_vector_store_file(STORE, "file_id", json!({"key1": "value1"})));
    assert_eq!(
        file.chunking_strategy,
        Some(ChunkingStrategy::static_chunking(800, 400))
    );
    assert_eq!(file.attributes.unwrap()["key2"], 2);
    check!("DELETE /v1/vector_stores/{vector_store_id}/files/{file_id}",
        api => api.delete_vector_store_file(STORE, "file_id"));
    let content = check!("GET /v1/vector_stores/{vector_store_id}/files/{file_id}/content",
        api => api.vector_store_file_content(STORE, "file_id"));
    assert!(!content.data[0].text.is_empty());
}

#[tokio::test]
async fn file_batches() {
    check!("POST /v1/vector_stores/{vector_store_id}/file_batches",
        json!({"file_ids": ["file_1", "file_2"]}),
        api => api.create_vector_store_file_batch(STORE, strings(&["file_1", "file_2"])));
    let request = VectorStoreFileBatchRequest::with_files(vec![
        VectorStoreFileRequest::new("file_1").with_attribute("team", "sales"),
        VectorStoreFileRequest::new("file_2"),
    ]);
    assert_eq!(request.file_count(), 2);
    check!("POST /v1/vector_stores/{vector_store_id}/file_batches",
        json!({"files": [{"file_id": "file_1", "attributes": {"team": "sales"}}, {"file_id": "file_2"}]}),
        api => api.create_vector_store_file_batch_with_request(STORE, request));
    check!("GET /v1/vector_stores/{vector_store_id}/file_batches/{batch_id}",
        api => api.retrieve_vector_store_file_batch(STORE, "batch_id"));
    check!("POST /v1/vector_stores/{vector_store_id}/file_batches/{batch_id}/cancel", json!({}),
        api => api.cancel_vector_store_file_batch(STORE, "batch_id"));
    check!("GET /v1/vector_stores/{vector_store_id}/file_batches/{batch_id}/files",
        api => api.list_vector_store_files_in_batch(STORE, "batch_id", None));
}

#[tokio::test]
async fn search() {
    let request = VectorStoreSearchRequest::new("return policy")
        .with_max_num_results(5_u32)
        .with_rewrite_query(true)
        .with_filters(AttributeFilter::and(vec![
            AttributeFilter::one_of("team", strings(&["support", "sales"])),
            AttributeFilter::gte("year", 2026),
        ]))
        .with_ranking_options(
            RankingOptions::new()
                .with_ranker("auto")
                .with_score_threshold(0.5),
        );
    let results = check!("POST /v1/vector_stores/{vector_store_id}/search",
        json!({"query": "return policy", "rewrite_query": true, "max_num_results": 5,
            "filters": {"type": "and", "filters": [
                {"type": "in", "key": "team", "value": ["support", "sales"]},
                {"type": "gte", "key": "year", "value": 2026}]},
            "ranking_options": {"ranker": "auto", "score_threshold": 0.5}}),
        api => api.search(STORE, &request));
    assert_eq!(results.data[0].filename, "document.pdf");
    let several = VectorStoreSearchRequest::new(strings(&["a", "b"]));
    assert_eq!(
        serde_json::to_value(several).unwrap(),
        json!({"query": ["a", "b"]})
    );
}

#[test]
fn replies_with_null_metadata_and_unknown_values_decode() {
    let store: VectorStore = serde_json::from_value(json!({"id": "vs_1", "object": "vector_store",
        "created_at": 1, "name": "n", "usage_bytes": 0, "status": "archived", "expires_at": null,
        "file_counts": {"in_progress": 0, "completed": 0, "failed": 0, "cancelled": 0, "total": 0},
        "last_active_at": null, "metadata": null}))
    .unwrap();
    assert!(store.metadata.is_empty());
    assert_eq!(
        store.status,
        VectorStoreStatus::Other("archived".to_string())
    );
    let strategy: ChunkingStrategy = serde_json::from_value(json!({"type": "other"})).unwrap();
    assert_eq!(strategy, ChunkingStrategy::Other);
    let strategy: ChunkingStrategy =
        serde_json::from_value(json!({"type": "semantic", "semantic": {}})).unwrap();
    assert_eq!(strategy, ChunkingStrategy::Other);
}

#[tokio::test]
async fn api_errors_are_reported() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/vector_stores/vs_1/search"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error": {
            "message": "Bad filter", "type": "invalid_request_error", "param": "filters", "code": null}})))
        .mount(&server)
        .await;
    let api = Api::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    let error = api
        .search("vs_1", &VectorStoreSearchRequest::new("q"))
        .await
        .unwrap_err();
    assert!(!matches!(error, OpenAIError::ParseError(_)));
    assert!(error.to_string().contains("Bad filter"), "{error}");
}

#[tokio::test]
async fn a_missing_store_does_not_exist() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/vector_stores/vs_1"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"error": {
            "message": "No such store", "type": "invalid_request_error", "param": null, "code": null}})))
        .mount(&server)
        .await;
    let api = Api::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    assert!(!api.vector_store_exists("vs_1").await.unwrap());
}

#[tokio::test]
async fn a_file_batch_has_either_ids_or_files() {
    let file = |id: &str| VectorStoreFileRequest::new(id);
    let mixed = VectorStoreFileBatchRequest::with_files(vec![
        file("file_1").with_attribute("team", "support"),
    ])
    .add_file_id("file_2");
    assert_eq!(mixed.file_count(), 2);
    check!("POST /v1/vector_stores/{vector_store_id}/file_batches",
        json!({"files": [{"file_id": "file_1", "attributes": {"team": "support"}},
            {"file_id": "file_2"}]}),
        api => api.create_vector_store_file_batch_with_request(STORE, mixed));

    let server = MockServer::start().await;
    let api = Api::new_with_base_url("test-key", &server.uri()).unwrap();
    let ids = |ids: &[&str]| VectorStoreFileBatchRequest::new(strings(ids));
    let mut both = ids(&["file_1"]);
    both.files.push(file("file_2"));
    for (request, message) in [
        (both, "not both"),
        (ids(&[]), "no files"),
        // The API would ignore settings for all files here.
        (
            VectorStoreFileBatchRequest::with_files(vec![file("file_1")])
                .with_chunking_strategy(ChunkingStrategy::auto()),
            "each of the files",
        ),
        (
            VectorStoreFileBatchRequest::with_files(vec![file("file_1")])
                .with_attribute("team", "support"),
            "each of the files",
        ),
        (
            ids(&["file_1"]).with_chunking_strategy(ChunkingStrategy::Other),
            "only in replies",
        ),
        (
            VectorStoreFileBatchRequest::with_files(vec![
                file("file_1"),
                file("file_2").with_chunking_strategy(ChunkingStrategy::Other),
            ]),
            "only in replies",
        ),
    ] {
        let sent = api.create_vector_store_file_batch_with_request(STORE, request);
        let error = sent.await.unwrap_err();
        assert!(matches!(error, OpenAIError::InvalidRequest(_)), "{error:?}");
        assert!(error.to_string().contains(message), "{error}");
    }
    let sent = api.create_vector_store_file_batch(STORE, Vec::new()).await;
    assert!(sent.is_err());
    // Nor does a store or a single file take the strategy of a reply.
    let store = || VectorStoreRequest::new().with_chunking_strategy(ChunkingStrategy::Other);
    let one = file("file_1").with_chunking_strategy(ChunkingStrategy::Other);
    for error in [
        api.create_vector_store(store()).await.unwrap_err(),
        api.create_vector_store_file(STORE, one).await.unwrap_err(),
    ] {
        assert!(error.to_string().contains("only in replies"), "{error}");
    }
    // The API changes only the name, the expiration and the metadata.
    for request in [
        VectorStoreRequest::new().with_chunking_strategy(ChunkingStrategy::Auto),
        VectorStoreRequest::builder().add_file_id("file_1").build(),
        VectorStoreRequest::builder().description("New").build(),
    ] {
        let sent = api.modify_vector_store(STORE, request).await;
        let error = sent.unwrap_err();
        assert!(matches!(error, OpenAIError::InvalidRequest(_)), "{error:?}");
        assert!(error.to_string().contains("can change"), "{error}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}
