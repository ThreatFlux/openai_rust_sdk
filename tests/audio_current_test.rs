//! Transcription options and streams, speech events, custom voices and consents

#![allow(clippy::pedantic, clippy::nursery)]
#![allow(deprecated)] // Speech generation still answers until 2027-01-06.

use futures::StreamExt;
use openai_rust_sdk::OpenAIError;
use openai_rust_sdk::api::audio::AudioApi;
use openai_rust_sdk::api::common::{ApiClientConstructors, StandardListParams};
use openai_rust_sdk::api::multipart::FilePart;
use openai_rust_sdk::models::audio::{
    AudioChunkingStrategy, AudioFormat, AudioSpeechRequest, AudioTranscriptionRequest,
    CreateVoiceFromPromptRequest, SpeechStreamEvent, SpeechStreamFormat, TranscriptionFormat,
    TranscriptionStreamEvent, TranscriptionUsage, TranscriptionVad, Voice, VoiceSource,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const TRANSCRIPTIONS: &str = "/v1/audio/transcriptions";

fn api(server: &MockServer) -> AudioApi {
    AudioApi::new_with_base_url("test-key", &server.uri()).unwrap()
}

fn sse(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.as_bytes().to_vec(), "text/event-stream")
}

async fn answer(server: &MockServer, verb: &str, url: &str, reply: ResponseTemplate) {
    Mock::given(method(verb))
        .and(path(url))
        .and(header("authorization", "Bearer test-key"))
        .respond_with(reply)
        .expect(1)
        .mount(server)
        .await;
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// Every form part as `name=value`, sorted; files as `name;filename;type=value`
fn form_parts(request: &Request) -> Vec<String> {
    let content_type = request.headers["content-type"].to_str().unwrap();
    let boundary = content_type.split_once("boundary=").unwrap().1;
    let body = String::from_utf8(request.body.clone()).unwrap();
    let mut parts: Vec<_> = body
        .split(&format!("--{boundary}"))
        .filter_map(|part| part.trim_start().split_once("\r\n\r\n"))
        .map(|(head, value)| {
            let head = head
                .replace("Content-Disposition: form-data; name=\"", "")
                .replace("\"; filename=\"", ";")
                .replace("\"\r\nContent-Type: ", ";");
            format!("{}={}", head.trim_end_matches('"'), value.trim_end())
        })
        .collect();
    parts.sort();
    parts
}

async fn sent_form(server: &MockServer) -> Vec<String> {
    form_parts(&server.received_requests().await.unwrap()[0])
}

#[tokio::test]
async fn transcription_sends_current_options_and_reads_usage() {
    let server = MockServer::start().await;
    let reply = ok(json!({
        "text": "Hey", "languages": [{"code": "en"}],
        "logprobs": [{"token": "Hey", "logprob": -1.04, "bytes": [72, 101, 121]}],
        "usage": {"type": "tokens", "input_tokens": 14, "output_tokens": 45, "total_tokens": 59,
            "input_token_details": {"text_tokens": 0, "audio_tokens": 14}}
    }));
    answer(&server, "POST", TRANSCRIPTIONS, reply).await;

    let request = AudioTranscriptionRequest::new("clip.wav", "gpt-transcribe")
        .with_languages(["en", "fr"])
        .with_keywords(["ThreatFlux", "\"quoted\""])
        .with_logprobs()
        .with_temperature(0.3)
        .with_chunking_strategy(AudioChunkingStrategy::ServerVad(
            TranscriptionVad::new()
                .with_threshold(0.6)
                .with_silence_duration_ms(200)
                .with_prefix_padding_ms(300),
        ));
    let response = api(&server)
        .create_transcription(&request, b"audio".to_vec())
        .await
        .unwrap();

    assert_eq!(
        sent_form(&server).await,
        [
            "chunking_strategy[prefix_padding_ms]=300",
            "chunking_strategy[silence_duration_ms]=200",
            "chunking_strategy[threshold]=0.6",
            "chunking_strategy[type]=server_vad",
            "file;clip.wav;audio/wav=audio",
            "include[]=logprobs",
            "keywords[]=\"quoted\"",
            "keywords[]=ThreatFlux",
            "languages[]=en",
            "languages[]=fr",
            "model=gpt-transcribe",
            "temperature=0.3",
        ]
    );
    assert_eq!(response.languages.unwrap()[0].code, "en");
    assert_eq!(response.logprobs.unwrap()[0].bytes, Some(b"Hey".to_vec()));
    let Some(TranscriptionUsage::Tokens(usage)) = response.usage else {
        panic!("expected token usage");
    };
    assert_eq!(usage.total_tokens, 59);
    assert_eq!(usage.input_token_details.unwrap().audio_tokens, 14);
}

#[tokio::test]
async fn verbose_transcripts_keep_timestamps_and_duration_usage() {
    let server = MockServer::start().await;
    let reply = ok(json!({
        "task": "transcribe", "language": "english", "duration": 0.5, "text": "Hello.",
        "words": [{"word": "Hello", "start": 0.0, "end": 0.5}],
        "usage": {"type": "duration", "seconds": 1}
    }));
    answer(&server, "POST", TRANSCRIPTIONS, reply).await;
    let request = AudioTranscriptionRequest::new("a.mp3", "whisper-1")
        .with_language("en")
        .with_format(TranscriptionFormat::VerboseJson)
        .with_all_timestamps();
    let response = api(&server)
        .create_transcription(&request, b"audio".to_vec())
        .await
        .unwrap();
    assert_eq!(
        sent_form(&server).await,
        [
            "file;a.mp3;audio/mpeg=audio",
            "language=en",
            "model=whisper-1",
            "response_format=verbose_json",
            "timestamp_granularities[]=segment",
            "timestamp_granularities[]=word",
        ]
    );
    assert_eq!(
        response.usage,
        Some(TranscriptionUsage::Duration { seconds: 1.0 })
    );
    assert_eq!(response.words.unwrap().len(), 1);
    assert_eq!(response.extra["task"], "transcribe");
}

#[tokio::test]
async fn plain_text_transcripts_are_returned_as_text() {
    let server = MockServer::start().await;
    let reply = ResponseTemplate::new(200).set_body_raw("Hello", "text/plain");
    answer(&server, "POST", TRANSCRIPTIONS, reply).await;
    let request =
        AudioTranscriptionRequest::new("a.mp3", "whisper-1").with_format(TranscriptionFormat::Text);
    let response = api(&server)
        .create_transcription(&request, b"audio".to_vec())
        .await
        .unwrap();
    assert_eq!(response.text, "Hello");
}

#[tokio::test]
async fn diarized_transcripts_name_the_speakers() {
    let server = MockServer::start().await;
    let reply = ok(json!({
        "task": "transcribe", "duration": 27.4, "text": "Agent: Thanks\nA: Hi",
        "segments": [
            {"type": "transcript.text.segment", "id": "seg_001", "start": 0.0, "end": 4.7,
                "text": "Thanks", "speaker": "agent"},
            {"type": "transcript.text.segment", "id": "seg_002", "start": 4.7, "end": 11.8,
                "text": "Hi", "speaker": "A"}
        ],
        "usage": {"type": "duration", "seconds": 27}
    }));
    answer(&server, "POST", TRANSCRIPTIONS, reply).await;

    let sample = FilePart::new("agent.wav", "hi").to_data_url();
    let request = AudioTranscriptionRequest::new("meeting.wav", "gpt-4o-transcribe-diarize")
        .with_chunking_strategy(AudioChunkingStrategy::Auto)
        .with_known_speaker("agent", sample);
    let transcript = api(&server)
        .create_diarized_transcription(&request, b"audio".to_vec())
        .await
        .unwrap();

    assert_eq!(
        sent_form(&server).await,
        [
            "chunking_strategy=auto",
            "file;meeting.wav;audio/wav=audio",
            "known_speaker_names[]=agent",
            "known_speaker_references[]=data:audio/wav;base64,aGk=",
            "model=gpt-4o-transcribe-diarize",
            "response_format=diarized_json",
        ]
    );
    let speakers: Vec<_> = transcript.segments.iter().map(|s| &s.speaker[..]).collect();
    assert_eq!(speakers, ["agent", "A"]);
}

#[tokio::test]
async fn transcripts_stream_as_typed_events() {
    let server = MockServer::start().await;
    let reply = sse(concat!(
        "data: {\"type\":\"transcript.text.delta\",\"delta\":\"I\",\"segment_id\":\"seg_1\",",
        "\"logprobs\":[{\"token\":\"I\",\"logprob\":-0.5,\"bytes\":[73]}]}\n\n",
        "data: {\"type\":\"transcript.text.segment\",\"id\":\"seg_1\",\"start\":0.0,\"end\":1.5,",
        "\"text\":\"I see\",\"speaker\":\"A\"}\n\n",
        "data: {\"type\":\"transcript.text.future\",\"x\":1}\n\n",
        "data: {\"type\":\"transcript.text.done\",\"text\":\"I see\",\"languages\":[{\"code\":\"en\"}],",
        "\"usage\":{\"type\":\"tokens\",\"input_tokens\":14,\"output_tokens\":45,\"total_tokens\":59}}\n\n",
    ));
    answer(&server, "POST", TRANSCRIPTIONS, reply).await;
    let request = AudioTranscriptionRequest::new("a.mp3", "gpt-transcribe").with_language("en");
    let events: Vec<_> = api(&server)
        .stream_transcription(&request, b"audio".to_vec())
        .await
        .unwrap()
        .map(Result::unwrap)
        .collect()
        .await;

    assert_eq!(
        sent_form(&server).await,
        [
            "file;a.mp3;audio/mpeg=audio",
            "languages[]=en",
            "model=gpt-transcribe",
            "stream=true",
        ]
    );
    let [
        TranscriptionStreamEvent::TextDelta(delta),
        TranscriptionStreamEvent::TextSegment(segment),
        TranscriptionStreamEvent::Unknown(unknown),
        TranscriptionStreamEvent::TextDone(done),
    ] = &events[..]
    else {
        panic!("unexpected events: {events:?}");
    };
    assert_eq!(delta.delta, "I");
    assert_eq!(delta.segment_id.as_deref(), Some("seg_1"));
    assert_eq!(delta.logprobs.as_ref().unwrap()[0].logprob, Some(-0.5));
    assert_eq!(segment.speaker, "A");
    assert_eq!(unknown, &json!({"type": "transcript.text.future", "x": 1}));
    assert_eq!(done.text, "I see");
    assert!(matches!(done.usage, Some(TranscriptionUsage::Tokens(_))));
}

#[tokio::test]
async fn a_model_that_ignores_streaming_is_an_error() {
    let server = MockServer::start().await;
    answer(
        &server,
        "POST",
        TRANSCRIPTIONS,
        ok(json!({"text": "Hello"})),
    )
    .await;
    let request = AudioTranscriptionRequest::new("a.mp3", "whisper-1");
    let result = api(&server)
        .stream_transcription(&request, b"audio".to_vec())
        .await;
    assert!(matches!(result.err(), Some(OpenAIError::Streaming(_))));
}

#[tokio::test]
async fn api_errors_and_invalid_requests_are_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": {"code": null, "message": "bad audio", "param": "file", "type": "invalid_request_error"}
        })))
        .mount(&server)
        .await;
    let api = api(&server);
    let audio = || b"audio".to_vec();
    let request = AudioTranscriptionRequest::new("a.mp3", "gpt-transcribe");
    let sample = || FilePart::new("a.wav", "audio");
    let errors = [
        api.create_transcription(&request, audio())
            .await
            .unwrap_err(),
        api.create_diarized_transcription(&request, audio())
            .await
            .unwrap_err(),
        api.stream_transcription(&request, audio())
            .await
            .err()
            .unwrap(),
        api.create_voice_from_sample("a", "cons_1", sample())
            .await
            .unwrap_err(),
        api.create_voice_consent("a", "en-US", sample())
            .await
            .unwrap_err(),
    ];
    let sent = errors.len();
    for error in errors {
        assert!(
            matches!(&error, OpenAIError::Api { status_code: 400, message } if message == "bad audio"),
            "{error:?}"
        );
    }

    // None of these reaches the server.
    let mut unmatched = request.clone();
    unmatched.known_speaker_names = Some(vec!["agent".into()]);
    for request in [
        request.clone().with_language("en").with_languages(["fr"]),
        request
            .clone()
            .with_format(TranscriptionFormat::DiarizedJson),
        unmatched,
    ] {
        let error = api
            .create_transcription(&request, audio())
            .await
            .unwrap_err();
        assert!(matches!(error, OpenAIError::InvalidRequest(_)), "{error:?}");
    }
    assert_eq!(server.received_requests().await.unwrap().len(), sent);
}

#[tokio::test]
async fn speech_takes_custom_voices_and_streams_events() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/audio/speech"))
        .and(body_json(json!({
            "model": "gpt-4o-mini-tts", "input": "Hi", "voice": {"id": "voice_1234"},
            "instructions": "Whisper", "stream_format": "sse"
        })))
        .respond_with(sse(concat!(
            "data: {\"type\":\"speech.audio.delta\",\"audio\":\"aGk=\"}\n\n",
            "data: {\"type\":\"speech.audio.done\",\"usage\":{\"input_tokens\":1,\"output_tokens\":2,\"total_tokens\":3}}\n\n",
        )))
        .expect(1)
        .mount(&server)
        .await;
    let request = AudioSpeechRequest::new("gpt-4o-mini-tts", "Hi", Voice::custom("voice_1234"))
        .with_instructions("Whisper");
    let events: Vec<_> = api(&server)
        .create_speech_events(&request)
        .await
        .unwrap()
        .map(Result::unwrap)
        .collect()
        .await;
    let [
        SpeechStreamEvent::AudioDelta(delta),
        SpeechStreamEvent::AudioDone(done),
    ] = &events[..]
    else {
        panic!("unexpected events: {events:?}");
    };
    assert_eq!(delta.audio, "aGk=");
    assert_eq!(done.usage.as_ref().unwrap().total_tokens, 3);
}

#[tokio::test]
async fn voices_are_created_and_deleted() {
    let server = MockServer::start().await;
    let voice = |source: &str| {
        ok(json!({
            "object": "audio.voice", "id": "voice_1234", "type": source, "name": "Warm narrator",
            "created_at": 7
        }))
    };
    Mock::given(method("POST"))
        .and(path("/v1/audio/voices"))
        .and(body_json(json!({
            "type": "prompt", "name": "Warm narrator", "prompt": "A warm, calm narrator",
            "script_hint": "Once upon a time", "model": "auto"
        })))
        .respond_with(voice("prompt"))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    answer(&server, "POST", "/v1/audio/voices", voice("audio_sample")).await;
    let deleted = ok(json!({"id": "voice_1234", "object": "audio.voice.deleted", "deleted": true}));
    answer(&server, "DELETE", "/v1/audio/voices/voice_1234", deleted).await;

    let api = api(&server);
    let request = CreateVoiceFromPromptRequest::new("Warm narrator", "A warm, calm narrator")
        .with_script_hint("Once upon a time")
        .with_model("auto");
    let prompted = api.create_voice_from_prompt(&request).await.unwrap();
    assert_eq!(prompted.source, VoiceSource::Prompt);

    let sample = FilePart::new("sample.wav", "audio");
    let sampled = api
        .create_voice_from_sample("Warm narrator", "cons_1234", sample)
        .await
        .unwrap();
    assert_eq!(sampled.source, VoiceSource::AudioSample);
    assert_eq!(
        form_parts(&server.received_requests().await.unwrap()[1]),
        [
            "audio_sample;sample.wav;audio/wav=audio",
            "consent=cons_1234",
            "name=Warm narrator",
            "type=audio_sample",
        ]
    );
    assert!(api.delete_voice(&sampled.id).await.unwrap().deleted);
}

#[tokio::test]
async fn voice_consents_are_managed() {
    let server = MockServer::start().await;
    let consent = |name: &str| {
        json!({
            "object": "audio.voice_consent", "id": "cons_1234", "name": name, "language": "en-US",
            "created_at": 7
        })
    };
    let (all, one) = (
        "/v1/audio/voice_consents",
        "/v1/audio/voice_consents/cons_1234",
    );
    answer(&server, "POST", all, ok(consent("John Doe"))).await;
    answer(&server, "GET", one, ok(consent("John Doe"))).await;
    answer(
        &server,
        "DELETE",
        one,
        ok(json!({"id": "cons_1234", "object": "audio.voice_consent", "deleted": true})),
    )
    .await;
    Mock::given(method("GET"))
        .and(path(all))
        .and(query_param("limit", "20"))
        .and(query_param("after", "cons_1"))
        .respond_with(ok(json!({
            "object": "list", "data": [consent("John Doe")], "first_id": "cons_1234",
            "last_id": null, "has_more": false
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(one))
        .and(body_json(json!({"name": "Jane Doe"})))
        .respond_with(ok(consent("Jane Doe")))
        .expect(1)
        .mount(&server)
        .await;

    let api = api(&server);
    let recording = FilePart::new("consent.wav", "audio").with_mime_type("audio/x-wav");
    let created = api
        .create_voice_consent("John Doe", "en-US", recording)
        .await
        .unwrap();
    assert_eq!(
        sent_form(&server).await,
        [
            "language=en-US",
            "name=John Doe",
            "recording;consent.wav;audio/x-wav=audio",
        ]
    );
    let page = StandardListParams {
        limit: Some(20),
        after: Some("cons_1".into()),
        ..StandardListParams::default()
    };
    let list = api.list_voice_consents(&page).await.unwrap();
    assert_eq!(list.data[0].id, created.id);
    let found = api.retrieve_voice_consent(&created.id).await.unwrap();
    assert_eq!(found.language, "en-US");
    let renamed = api
        .update_voice_consent(&created.id, "Jane Doe")
        .await
        .unwrap();
    assert_eq!(renamed.name, "Jane Doe");
    assert!(api.delete_voice_consent(&created.id).await.unwrap().deleted);
}

#[tokio::test]
async fn untyped_speech_has_the_requested_type() {
    let server = MockServer::start().await;
    let audio = |mime: &str| ResponseTemplate::new(200).set_body_raw(b"RIFF".to_vec(), mime);
    let request = || AudioSpeechRequest::new("tts-1", "Hi", Voice::Alloy);
    for (format, sent, expected) in [
        (AudioFormat::Wav, "application/octet-stream", "audio/wav"),
        (AudioFormat::Mp3, "application/octet-stream", "audio/mpeg"),
        (AudioFormat::Flac, "Application/Octet-Stream", "audio/flac"),
        (AudioFormat::Pcm, "audio/pcm", "audio/pcm"),
    ] {
        server.reset().await;
        answer(&server, "POST", "/v1/audio/speech", audio(sent)).await;
        let request = request().with_format(format);
        let speech = api(&server).create_speech(&request).await.unwrap();
        assert_eq!(speech.content_type(), expected);
    }

    let empty = ResponseTemplate::new(200).set_body_raw(Vec::new(), "audio/mpeg");
    server.reset().await;
    answer(&server, "POST", "/v1/audio/speech", empty).await;
    let (api, request) = (api(&server), request());
    let error = api.create_speech(&request).await.unwrap_err();
    assert!(error.to_string().contains("no audio"), "{error}");
    for mime in [
        "application/json",
        "Application/JSON; charset=utf-8",
        " application/json ;charset=utf-8",
    ] {
        let body = br#"{"error": "overloaded"}"#.to_vec();
        let reply = ResponseTemplate::new(200).set_body_raw(body, mime);
        server.reset().await;
        answer(&server, "POST", "/v1/audio/speech", reply).await;
        let error = api.create_speech(&request).await.unwrap_err();
        assert!(error.to_string().contains("no audio"), "{mime}: {error}");
        let error = api.create_speech_stream(&request).await.err().unwrap();
        assert!(error.to_string().contains("no audio"), "{mime}: {error}");
    }

    server.reset().await;
    let events = request.with_stream_format(SpeechStreamFormat::Sse);
    let error = api.create_speech(&events).await.unwrap_err();
    assert!(error.to_string().contains("create_speech_events"));
    let error = api.create_speech_stream(&events).await.err().unwrap();
    assert!(error.to_string().contains("create_speech_events"));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn voice_ids_stay_one_path_segment() {
    let server = MockServer::start().await;
    let deleted = ok(json!({"id": "a/b", "object": "audio.voice.deleted", "deleted": true}));
    answer(&server, "DELETE", "/v1/audio/voices/a%2Fb", deleted.clone()).await;
    answer(&server, "DELETE", "/v1/audio/voice_consents/a%3Fb", deleted).await;
    let api = api(&server);
    api.delete_voice("a/b").await.unwrap();
    api.delete_voice_consent("a?b").await.unwrap();
    for id in ["", ".."] {
        assert!(api.delete_voice(id).await.is_err());
        assert!(api.retrieve_voice_consent(id).await.is_err());
        assert!(api.update_voice_consent(id, "name").await.is_err());
    }
}

#[tokio::test]
async fn timestamps_come_with_the_format_that_they_need() {
    let request = || AudioTranscriptionRequest::new("a.mp3", "whisper-1");
    for request in [
        request().with_word_timestamps(),
        request().with_segment_timestamps(),
        request().with_all_timestamps(),
    ] {
        assert_eq!(
            request.response_format,
            Some(TranscriptionFormat::VerboseJson)
        );
        request.validate().unwrap();
    }

    let server = MockServer::start().await;
    let request = request()
        .with_format(TranscriptionFormat::Text)
        .with_word_timestamps();
    assert_eq!(request.response_format, Some(TranscriptionFormat::Text));
    let error = api(&server)
        .create_transcription(&request, b"audio".to_vec())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("verbose_json"), "{error}");
    assert!(server.received_requests().await.unwrap().is_empty());
}
