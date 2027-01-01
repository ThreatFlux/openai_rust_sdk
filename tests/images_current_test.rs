//! Current image options, multi-image and JSON edits, and streamed images

#![allow(clippy::pedantic, clippy::nursery)]

use futures::StreamExt;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::api::images::{ImageEditFiles, ImagesApi};
use openai_rust_sdk::api::multipart::FilePart;
use openai_rust_sdk::models::gpt5::ReasoningEffort;
use openai_rust_sdk::models::images::{
    ImageBackground, ImageComplexity, ImageEditRequest, ImageGenerationRequest, ImageModeration,
    ImageOptions, ImageOutputFormat, ImageQuality, ImageReference, ImageReferenceEditRequest,
    ImageSize, ImageStreamEvent, InputFidelity, SvgOptions,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const FLARE: &str = "gpt-image-2.6-flare";

fn api(server: &MockServer) -> ImagesApi {
    ImagesApi::new_with_base_url("test-key", &server.uri()).unwrap()
}

fn sse(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.as_bytes().to_vec(), "text/event-stream")
}

/// The text of every form part, as `name[;filename;type]=value`
fn form_parts(request: &Request) -> Vec<String> {
    let content_type = request.headers["content-type"].to_str().unwrap();
    let boundary = content_type.split_once("boundary=").unwrap().1;
    let body = String::from_utf8(request.body.clone()).unwrap();
    body.split(&format!("--{boundary}"))
        .filter_map(|part| part.trim_start().split_once("\r\n\r\n"))
        .map(|(head, value)| {
            let field = |key: &str| {
                head.split_once(&format!("{key}=\""))
                    .map(|(_, rest)| rest.split('"').next().unwrap())
            };
            let mut label = field(" name").unwrap().to_string();
            if let Some(file) = field("filename") {
                let mime = head.split("Content-Type: ").nth(1).unwrap();
                label += &format!(";{file};{}", mime.lines().next().unwrap());
            }
            format!("{label}={}", value.trim_end())
        })
        .collect()
}

async fn sent_form(server: &MockServer) -> Vec<String> {
    form_parts(&server.received_requests().await.unwrap()[0])
}

#[tokio::test]
async fn generation_sends_current_options_and_reads_the_whole_reply() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/images/generations"))
        .and(header("authorization", "Bearer test-key"))
        .and(body_json(json!({
            "model": FLARE, "prompt": "A logo", "quality": "xhigh", "size": "1536x864",
            "background": "transparent", "output_format": "webp", "output_compression": 80,
            "moderation": "low", "complexity": "high", "safety_identifier": "hash",
            "svg": {"model": "gpt-6", "reasoning": {"effort": "low"}},
            "frame_count": 4, "frame_duration_ms": 120
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "created": 1_713_833_628, "model": "gpt-image-2.6-flare-2026-12-01",
            "data": [{"b64_json": "aGk=", "encrypted_edit_state": "state", "revised_prompt": "R"}],
            "background": "transparent", "output_format": "webp", "size": "1536x864",
            "quality": "xhigh", "safety_identifier": "hash", "future": 1,
            "usage": {
                "total_tokens": 100, "input_tokens": 50, "output_tokens": 50,
                "input_tokens_details": {"text_tokens": 10, "image_tokens": 40},
                "output_tokens_details": {"text_tokens": 2, "image_tokens": 48}
            },
            "svg_usage": {"model": "gpt-6", "input_tokens": 1, "output_tokens": 2,
                "total_tokens": 3, "reasoning_tokens": 1}
        })))
        .expect(1)
        .mount(&server)
        .await;

    let options = ImageOptions::new()
        .with_background(ImageBackground::Transparent)
        .with_output_format(ImageOutputFormat::Webp)
        .with_output_compression(80)
        .with_moderation(ImageModeration::Low)
        .with_complexity(ImageComplexity::High)
        .with_safety_identifier("hash")
        .with_svg(SvgOptions::new("gpt-6").with_effort(ReasoningEffort::Low))
        .with_frames(4, 120);
    let request = ImageGenerationRequest::new(FLARE, "A logo")
        .with_quality(ImageQuality::Xhigh)
        .with_size(ImageSize::custom(1536, 864))
        .with_options(options);
    let response = api(&server).create_image(&request).await.unwrap();

    assert_eq!(response.background, Some(ImageBackground::Transparent));
    assert_eq!(response.output_format, Some(ImageOutputFormat::Webp));
    assert_eq!(response.quality, Some(ImageQuality::Xhigh));
    assert_eq!(response.size.unwrap().dimensions(), Some((1536, 864)));
    assert_eq!(response.extra["future"], 1);
    assert_eq!(response.svg_usage.unwrap().reasoning_tokens, 1);
    let usage = response.usage.unwrap();
    assert_eq!(usage.total_tokens, 100);
    assert_eq!(usage.input_tokens_details.unwrap().image_tokens, 40);
    assert_eq!(usage.output_tokens_details.unwrap().text_tokens, 2);
    assert_eq!(
        response.data[0].encrypted_edit_state.as_deref(),
        Some("state")
    );
    assert_eq!(response.data[0].get_revised_prompt(), Some("R"));
}

#[tokio::test]
async fn several_images_are_edited_with_a_mask() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/images/edits"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"created": 1, "data": [{"b64_json": "aGk="}]})),
        )
        .mount(&server)
        .await;

    let request = ImageEditRequest::for_files(FLARE, "A \"gift\" basket")
        .with_quality(ImageQuality::Hd)
        .with_input_fidelity(InputFidelity::High)
        .with_encrypted_edit_state("state")
        .with_options(
            ImageOptions::new()
                .with_output_format(ImageOutputFormat::Svg)
                .with_svg(SvgOptions::new("gpt-6").with_effort(ReasoningEffort::Low)),
        );
    let files = ImageEditFiles::new([
        FilePart::new("lotion.png", "one"),
        FilePart::new("soap.jpg", "two"),
    ])
    .with_mask(FilePart::new("mask.png", "three"));
    let response = api(&server).edit_images(&request, files).await.unwrap();
    assert_eq!(response.count(), 1);

    let mut parts = sent_form(&server).await;
    parts.sort();
    assert_eq!(
        parts,
        [
            "encrypted_edit_state=state",
            "image[];lotion.png;image/png=one",
            "image[];soap.jpg;image/jpeg=two",
            "input_fidelity=high",
            "mask;mask.png;image/png=three",
            "model=gpt-image-2.6-flare",
            "output_format=svg",
            "prompt=A \"gift\" basket",
            "quality=high",
            "svg[model]=gpt-6",
            "svg[reasoning][effort]=low",
        ]
    );
}

#[tokio::test]
async fn a_single_edit_keeps_a_mask_without_a_name() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/images/edits"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"created": 1, "data": []})))
        .mount(&server)
        .await;
    let request = ImageEditRequest::new(FLARE, "photo.webp", "Add a cat");
    api(&server)
        .create_image_edit(&request, b"image".to_vec(), Some(b"mask".to_vec()))
        .await
        .unwrap();
    let parts = sent_form(&server).await;
    assert!(parts.contains(&"image;photo.webp;image/webp=image".to_string()));
    assert!(parts.contains(&"mask;mask.png;image/png=mask".to_string()));
}

#[tokio::test]
async fn referenced_images_are_edited_and_continued() {
    let server = MockServer::start().await;
    let reply = |id: &str| {
        ResponseTemplate::new(200)
            .insert_header("x-request-id", id)
            .set_body_json(json!({"created": 1, "data": [{"b64_json": "aGk="}]}))
    };
    Mock::given(method("POST"))
        .and(path("/v1/images/edits"))
        .and(body_json(json!({
            "model": FLARE, "prompt": "Snow", "store": true, "n": 1, "output_format": "png",
            "images": [{"image_url": "https://example.com/a.png"}, {"file_id": "file-abc123"}],
            "mask": {"file_id": "file-mask123"}
        })))
        .respond_with(reply("req_first"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/images/edits"))
        .and(body_json(json!({
            "previous_request_id": "req_first", "prompt": "Add a soft shadow."
        })))
        .respond_with(reply("req_second"))
        .expect(1)
        .mount(&server)
        .await;

    let request = ImageReferenceEditRequest::new(
        FLARE,
        "Snow",
        [
            ImageReference::Url("https://example.com/a.png".into()),
            ImageReference::FileId("file-abc123".into()),
        ],
    )
    .with_mask(ImageReference::FileId("file-mask123".into()))
    .with_store(true)
    .with_n(1)
    .with_options(ImageOptions::new().with_output_format(ImageOutputFormat::Png));
    let api = api(&server);
    let first = api.edit_referenced_images(&request).await.unwrap();
    let next =
        ImageReferenceEditRequest::continue_from(first.request_id().unwrap(), "Add a soft shadow.");
    let second = api.edit_referenced_images(&next).await.unwrap();
    assert_eq!(second.request_id(), Some("req_second"));
    assert_eq!(second.data.count(), 1);
}

#[tokio::test]
async fn generation_streams_typed_events() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/images/generations"))
        .and(header("accept", "text/event-stream"))
        .and(body_json(json!({
            "model": FLARE, "prompt": "An otter", "stream": true, "partial_images": 1
        })))
        .respond_with(sse(concat!(
            "event: image_generation.partial_image\n",
            "data: {\"type\":\"image_generation.partial_image\",\"b64_json\":\"aGk=\",\"partial_image_index\":0}\n\n",
            "event: image_generation.heartbeat\n",
            "data: {\"type\":\"image_generation.heartbeat\",\"progress\":0.5}\n\n",
            "event: image_generation.completed\n",
            "data: {\"type\":\"image_generation.completed\",\"b64_json\":\"aG8=\",\"created_at\":7,",
            "\"size\":\"1024x1024\",\"quality\":\"high\",\"background\":\"opaque\",\"output_format\":\"png\",",
            "\"model\":\"gpt-image-2.6-flare\",\"usage\":{\"total_tokens\":100,\"input_tokens\":50,\"output_tokens\":50,",
            "\"input_tokens_details\":{\"text_tokens\":10,\"image_tokens\":40}}}\n\n",
            "data: [DONE]\n\n",
        )))
        .expect(1)
        .mount(&server)
        .await;

    let request = ImageGenerationRequest::new(FLARE, "An otter")
        .with_options(ImageOptions::new().with_partial_images(1));
    let events: Vec<_> = api(&server)
        .stream_image(&request)
        .await
        .unwrap()
        .map(Result::unwrap)
        .collect()
        .await;
    let [
        ImageStreamEvent::GenerationPartialImage(partial),
        ImageStreamEvent::Unknown(unknown),
        ImageStreamEvent::GenerationCompleted(completed),
    ] = &events[..]
    else {
        panic!("unexpected events: {events:?}");
    };
    assert_eq!(partial.partial_image_index, 0);
    assert_eq!(partial.image_bytes().unwrap(), b"hi");
    assert!(partial.extra.is_empty());
    assert_eq!(
        unknown,
        &json!({"type": "image_generation.heartbeat", "progress": 0.5})
    );
    assert_eq!(completed.image_bytes().unwrap(), b"ho");
    assert_eq!(completed.size, Some(ImageSize::Size1024x1024));
    assert_eq!(completed.usage.as_ref().unwrap().total_tokens, 100);
}

#[tokio::test]
async fn edits_stream_from_files_and_references() {
    let server = MockServer::start().await;
    Mock::given(path("/v1/images/edits"))
        .respond_with(
            sse(concat!(
                "data: {\"type\":\"image_edit.partial_image\",\"b64_json\":\"aGk=\",\"partial_image_index\":0}\n\n",
                "data: {\"type\":\"image_edit.completed\",\"b64_json\":\"aGk=\"}\n\n",
            ))
            .insert_header("x-request-id", "req_1"),
        )
        .mount(&server)
        .await;
    let api = api(&server);
    let files = ImageEditFiles::new([FilePart::new("a.png", "a")])
        .with_markup(FilePart::new("markup.png", "m"));
    let uploaded = api
        .stream_image_edit(&ImageEditRequest::for_files(FLARE, "Edit"), files)
        .await
        .unwrap();
    let request =
        ImageReferenceEditRequest::new(FLARE, "Edit", [ImageReference::FileId("file-1".into())]);
    let referenced = api.stream_referenced_image_edit(&request).await.unwrap();
    assert_eq!(referenced.request_id(), Some("req_1"));

    for stream in [uploaded, referenced.data] {
        let events: Vec<_> = stream.map(Result::unwrap).collect().await;
        assert!(matches!(
            events[..],
            [
                ImageStreamEvent::EditPartialImage(_),
                ImageStreamEvent::EditCompleted(_)
            ]
        ));
    }
    let requests = server.received_requests().await.unwrap();
    let parts = form_parts(&requests[0]);
    assert!(parts.contains(&"stream=true".to_string()));
    assert!(parts.contains(&"markup;markup.png;image/png=m".to_string()));
    let body: Value = requests[1].body_json().unwrap();
    assert_eq!(body["stream"], true);
}

#[tokio::test]
async fn stream_errors_are_reported() {
    for (template, expected) in [
        (
            sse("event: error\ndata: {\"type\":\"error\",\"error\":{\"message\":\"blocked\"}}\n\n"),
            "blocked",
        ),
        (
            sse("data: {\"type\":\"image_generation.completed\"}\n\n"),
            "missing field",
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(path("/v1/images/generations"))
            .respond_with(template)
            .mount(&server)
            .await;
        let request = ImageGenerationRequest::new(FLARE, "x");
        let mut stream = api(&server).stream_image(&request).await.unwrap();
        let error = stream.next().await.unwrap().unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[tokio::test]
async fn api_errors_and_invalid_requests_are_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": {"code": null, "message": "bad size", "param": "size", "type": "invalid_request_error"}
        })))
        .mount(&server)
        .await;
    let api = api(&server);
    let edit = ImageEditRequest::for_files(FLARE, "x");
    let one = || ImageEditFiles::new([FilePart::new("a.png", "a")]);
    let errors = [
        api.create_image(&ImageGenerationRequest::new(FLARE, "x"))
            .await
            .unwrap_err(),
        api.edit_images(&edit, one()).await.unwrap_err(),
        api.stream_image_edit(&edit, one()).await.err().unwrap(),
    ];
    for error in errors {
        assert!(
            matches!(&error, OpenAIError::Api { status_code: 400, message } if message == "bad size"),
            "{error:?}"
        );
    }

    // None of these reaches the server.
    let sent = server.received_requests().await.unwrap().len();
    let both = one()
        .with_mask(FilePart::new("m.png", "m"))
        .with_markup(FilePart::new("k.png", "k"));
    let bad_options = edit
        .clone()
        .with_options(ImageOptions::new().with_partial_images(4));
    for (request, files) in [
        (&edit, both),
        (&edit, ImageEditFiles::new([])),
        (&bad_options, one()),
    ] {
        let error = api.edit_images(request, files).await.unwrap_err();
        assert!(matches!(error, OpenAIError::InvalidRequest(_)), "{error:?}");
    }
    assert_eq!(server.received_requests().await.unwrap().len(), sent);
}

#[tokio::test]
async fn images_that_are_not_inline_are_not_reported_as_saved() {
    for second in [
        json!({"url": "https://x.test/y.png"}),
        json!({"b64_json": "?"}),
        json!({"b64_json": ""}),
    ] {
        let server = MockServer::start().await;
        let reply = json!({"created": 1, "data": [{"b64_json": "aGk="}, second]});
        Mock::given(path("/v1/images/generations"))
            .respond_with(ResponseTemplate::new(200).set_body_json(reply))
            .mount(&server)
            .await;
        let folder = tempfile::tempdir().unwrap();
        let output = folder.path().join("images");
        let saved = api(&server)
            .generate_and_save_images("a cat", &output, None, None, None, None)
            .await;
        assert!(
            matches!(saved, Err(OpenAIError::ParseError(_))),
            "{saved:?}"
        );
        assert!(!output.exists());
    }

    let server = MockServer::start().await;
    Mock::given(path("/image.png"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let file = tempfile::tempdir().unwrap().path().join("image.png");
    let url = format!("{}/image.png", server.uri());
    let saved = api(&server).download_image(&url, &file).await;
    assert!(
        matches!(saved, Err(OpenAIError::ParseError(_))),
        "{saved:?}"
    );
    assert!(!file.exists());
}
