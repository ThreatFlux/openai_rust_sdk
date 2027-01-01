//! Files and uploads

use super::*;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::files::FilesApi;
use openai_rust_sdk::api::uploads::UploadsApi;
use openai_rust_sdk::models::files::{
    File, FileExpiration, FilePurpose, FileUploadRequest, ListFilesParams, MAX_BATCH_FILE_BYTES,
    MAX_FILE_BYTES, SortOrder,
};
use openai_rust_sdk::models::uploads::*;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

type Api = FilesApi;

/// Value of a text field in a recorded multipart body
fn field(body: &str, name: &str) -> Option<String> {
    let (_, rest) = body.split_once(&format!("name=\"{name}\"\r\n\r\n"))?;
    Some(rest.split("\r\n").next()?.to_string())
}

/// The body of the only request a server got
async fn recorded(server: &MockServer) -> String {
    let request = server.received_requests().await.unwrap().remove(0);
    String::from_utf8(request.body).unwrap()
}

#[tokio::test]
async fn upload_sends_purpose_and_expiry() {
    let (server, api) = serve::<FilesApi>("POST /v1/files").await;
    let request = FileUploadRequest::new(b"{}".to_vec(), "a.jsonl".to_string(), FilePurpose::Evals)
        .with_expiry(3600);
    let file = api.upload_file(request).await.unwrap();
    assert_eq!(file.bytes, Some(120_000));
    let body = recorded(&server).await;
    assert_eq!(field(&body, "purpose").unwrap(), "evals");
    assert_eq!(field(&body, "expires_after[anchor]").unwrap(), "created_at");
    assert_eq!(field(&body, "expires_after[seconds]").unwrap(), "3600");
    assert!(body.contains("filename=\"a.jsonl\""));
}

#[tokio::test]
async fn files() {
    let params = ListFilesParams::new()
        .with_purpose(FilePurpose::BatchOutput)
        .with_limit(2)
        .with_order(SortOrder::Asc);
    check!("GET /v1/files", "purpose=batch_output&limit=2&order=asc", api => api.list_files(Some(params)));
    check!("GET /v1/files/{file_id}", api => api.retrieve_file("file_id"));
    check!("DELETE /v1/files/{file_id}", api => api.delete_file("file_id"));
}

#[test]
fn a_file_without_a_known_size_decodes() {
    let file: File =
        serde_json::from_value(json!({"id": "file_1", "object": "file", "bytes": null,
        "created_at": 1, "expires_at": 2, "filename": "a", "purpose": "user_data",
        "status": "uploaded", "status_details": null}))
        .unwrap();
    assert_eq!((file.bytes, file.expires_at), (None, Some(2)));
    assert_eq!(file.purpose_enum(), Some(FilePurpose::UserData));
}

#[test]
fn purposes_have_their_wire_names() {
    for purpose in FilePurpose::all() {
        assert_eq!(serde_json::to_value(&purpose).unwrap(), purpose.to_string());
        assert_eq!(purpose.to_string().parse(), Ok(purpose));
    }
}

#[test]
fn size_limits_depend_on_the_purpose() {
    let sized = |bytes, purpose| {
        FileUploadRequest::new(vec![0; bytes], "a.jsonl".to_string(), purpose).validate()
    };
    assert!(sized(MAX_BATCH_FILE_BYTES + 1, FilePurpose::UserData).is_ok());
    assert!(sized(MAX_BATCH_FILE_BYTES + 1, FilePurpose::Batch).is_err());
    assert!(sized(MAX_FILE_BYTES + 1, FilePurpose::UserData).is_err());
    #[allow(deprecated)]
    let rejected = sized(1, FilePurpose::Responses);
    assert!(rejected.unwrap_err().contains("user_data"));
}

#[tokio::test]
async fn errors_of_the_files_api_are_reported() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/files"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error": {
            "message": "Invalid purpose", "type": "invalid_request_error", "param": "purpose", "code": null}})))
        .mount(&server)
        .await;
    let api = FilesApi::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    let error = api.list_files(None).await.unwrap_err();
    assert!(!matches!(error, OpenAIError::ParseError(_)));
    assert!(error.to_string().contains("Invalid purpose"), "{error}");
}

#[tokio::test]
async fn a_missing_file_does_not_exist() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/files/file_1"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"error": {
            "message": "No such file", "type": "invalid_request_error", "param": null, "code": null}})))
        .mount(&server)
        .await;
    let api = FilesApi::new_with_base_url("test-key".to_string(), server.uri()).unwrap();
    assert!(!api.file_exists("file_1").await.unwrap());
}

mod uploads {
    use super::*;

    type Api = UploadsApi;

    #[tokio::test]
    async fn uploads() {
        let request =
            CreateUploadRequest::new("a.jsonl", "batch", 9, "text/jsonl").with_expiry(3600);
        assert_eq!(request.expires_after, Some(FileExpiration::after(3600)));
        check!("POST /v1/uploads", json!({"filename": "a.jsonl", "purpose": "batch", "bytes": 9,
            "mime_type": "text/jsonl", "expires_after": {"anchor": "created_at", "seconds": 3600}}),
            api => api.create_upload(&request));
        let request = CompleteUploadRequest::new(strings(&["part_1"]));
        let upload = check!("POST /v1/uploads/{upload_id}/complete", json!({"part_ids": ["part_1"]}),
            api => api.complete_upload("upload_id", &request));
        assert!(upload.file.is_some());
        check!("POST /v1/uploads/{upload_id}/cancel", api => api.cancel_upload("upload_id"));
        let (server, api) = serve::<Api>("POST /v1/uploads/{upload_id}/parts").await;
        api.add_upload_part("upload_id", b"chunk".to_vec())
            .await
            .unwrap();
        assert!(recorded(&server).await.contains("chunk"));
    }

    #[test]
    fn an_expired_upload_decodes() {
        let status: UploadStatus = serde_json::from_value(json!("expired")).unwrap();
        assert_eq!(status, UploadStatus::Expired);
    }
}
