# Migrating to OpenAI SDK 4.0

Version 4.0 brings the crate in line with OpenAI's API description 2.3.0. Many
older types could not decode a real reply or were refused by the API. Those
types changed. Where an old name could still work, it stays as a deprecated item
whose note names the replacement.

## Before you start

1. Upgrade and build. Compiler errors point at the changed types below, and
   deprecation warnings at everything that still works for now.
2. Build request types with their constructors and `with_*` methods. Many are
   `#[non_exhaustive]` now, so that new fields no longer break callers. End
   literals of the remaining types with `..Default::default()`.
3. Add a `_` arm where you match on an enum of the API. New values decode as
   `Other`, `Unknown` or a new variant instead of failing.

## Default models

Calls that name no model use current ones: GPT Image 2.6 for images, the GPT-6
family for `GPT5Api`, `gpt-transcribe` for transcription and `gpt-6-luna` for the
Batch generator. Pass a model to keep the one you use.

## Text to speech

Every `/v1/audio/speech` model stops on January 6, 2027. Use `RealtimeSpeech`,
which has a Realtime model read the text aloud:

```rust,no_run
use openai_rust_sdk::api::{common::ApiClientConstructors, realtime_speech::RealtimeSpeechRequest};
use openai_rust_sdk::RealtimeSpeech;

# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let speech = RealtimeSpeech::new("your-api-key")?;
let audio = speech.synthesize(&RealtimeSpeechRequest::new("Hello!")).await?;
std::fs::write("hello.wav", audio.to_wav())?;
# Ok(())
# }
```

A model reads the text, so the wording can deviate. The result carries the
transcript of what was said.

## Client behavior

| Before | Now |
| --- | --- |
| `GPT5Api` used Chat Completions | It calls `/v1/responses`. Failed or cancelled responses and `stream: true` are errors. Truncated replies have the finish reason `length`, completed text `stop`. |
| `OpenAIClient::create_response` returned a failed response as an empty answer | It returns an error, and refuses `stream: true` |
| `FunctionsApi` always used Chat Completions | GPT-5.4 and later, and GPT-6, go through `/v1/responses`. The result type is the same, but its raw `response` is a response object. Those follow-ups need stored responses. |
| `ResponsesApi` and `StreamingApi` ignored tools, reasoning, verbosity, and instructions next to messages | They send them, and `ResponseChoice` holds the calls |
| `ResponsesApi` and `StreamingApi` ignored `previous_response_id`, `enhanced_tools`, `enhanced_tool_choice`, `prompt` and `text.format` | These settings are errors, because Chat Completions has none of them. Use `OpenAIClient::create_response`. |
| Function streams never sent the tools, and ended without a word on an error | The tools are sent. The stream ends with `Completed` or an `Err` item. |
| `stream: true` in `create_response` failed to parse the reply | Every `create_response` refuses it before sending |
| `submit_function_results` accepted any call | It answers calls that this client received. Use `submit_function_results_to` for others. |
| Transcription and translation errors were `ApiError` with raw JSON | They are `Api { status_code, message }` |

## Realtime

The pre-GA types described messages that the server no longer sends. The GA types
are in `models::realtime`.

| Before | Now |
| --- | --- |
| `RealtimeEvent` | `RealtimeClientEvent` to send, `RealtimeServerEvent` to receive |
| `ConversationItem`, `ContentPart`, `ConversationRole` | `RealtimeItem`, `RealtimeContent`, `RealtimeRole` |
| `ResponseConfig`, `ResponseInfo`, `ResponseUsage` | `RealtimeResponseParams`, `RealtimeResponse`, `RealtimeUsage` |
| `TurnDetectionConfig` | `RealtimeServerVad` or `RealtimeSemanticVad` |
| `Pcm16`, `G711Ulaw`, `G711Alaw` | `pcm()`, `Pcmu`, `Pcma` |
| `create_session` contacted the server | It prepares a session. Call `connect_webrtc` next, or `connect` for both steps. |
| `event_stream().await`, `audio_stream().await`, `get_stats().await`, `connection_state().await` | The same calls without `.await`. Events arrive as `Result<RealtimeServerEvent>`. |
| `start_audio_input`, `stop_audio_input`, `temperature` | Removed. They had no effect, or the API has no such setting. |

`RealtimeSessionConfig`, `RealtimeTool`, `RealtimeVoice`, `RealtimeAudioFormat`,
`RealtimeModality` and `RealtimeError` moved from `models::realtime_audio` to
`models::realtime`. `RealtimeSessionInfo` has the GA shape. For most server
applications, `RealtimeApi` over a WebSocket is simpler than WebRTC.

## Tools

| Before | Now |
| --- | --- |
| `EnhancedTool::ComputerUse`, `ToolBuilder::computer_use()` | `ToolBuilder::computer()`, or `computer_use_preview(..)` |
| `McpApproval::Sensitive` | `Always`, `Never` or `Filter(..)` |
| `McpTool` literals | `McpTool::server`, `connector` or `tunnel` |
| `CodeInterpreterConfig` mode, ID and limits | `container` |
| `FileSearchConfig.max_chunks`, `file_types` | `max_num_results`, `filters` |
| `SearchFilters.include_domains` | `allowed_domains`. The other filters are gone, because the API has none. |
| `ImageGenerationConfig` `style` and `n` | Removed |

`EnhancedTool::Raw` sends a tool that the crate doesn't know.

## Responses

- `FunctionCallArgumentsDone.name` is an `Option`. The name is on the output item.
- `ResponseUsage`, the token details, `ResponseCreateOptions`,
  `CompactResponseRequest`, `PromptCacheOptions` and `ReasoningConfig` have new
  fields.
- `ResponseOutput` and `StreamDelta` have a `refusal`.
- `ResponseObject::output_text` holds only the assistant's messages, not reasoning.
- Stored prompt templates ended on November 30, 2026. Keep prompts in your code.

## Conversations, containers and skills

- `ConversationItem`: `id` is an `Option`, and fields of the item type are in
  `extra`. `delete_conversation_item` returns the `Conversation`.
- `Container`: `last_activity_at` is `last_active_at`, and `expires_at` is
  `expires_after`. `ContainerBuilder` is replaced by
  `ContainerConfig::new(name).with_*`.
- Container files: `filename` is `path`, and `size` is `bytes`.
- `create_skill` and `create_skill_version` take a `SkillUpload`, made with
  `files`, `zip` or `from_dir`. `UpdateSkillRequest` sets only the default
  version. Skill content is a zip as `Vec<u8>`.
- `Skill`: `latest_version_id` is `latest_version`, and `active_version_id` is
  `default_version`.

## Images and audio

- `ImageResponse`, `ImageData` and `AudioTranscriptionResponse` have new fields.
- `recommend_settings` returns current quality levels and sizes.
- Cost helpers are deprecated, because the crate can't keep prices current.
  They return NaN for models without a known price.

## Files, Batch, vector stores, moderations and models

- `File.bytes`, `FileUploadResponse.bytes` and `Batch.expires_at` are `Option`.
- `FilePurpose::Responses` is refused. Use `UserData`.
- `ChunkingStrategy`, `BatchStatus`, `UploadStatus` and the vector store statuses
  have an `Other` variant.
- `ModerationInput::Items` carries text and images.
- `is_available()` means that a model has not shut down. Use `!is_deprecated()`
  for the old meaning. Built-in prices are mostly `None`.

## Administration

- `Invite.invited_at` is `created_at`. `AuditLog.effective_at` is a `u64`, and
  `event_details()` replaces `details`.
- Names, emails and other values that the API may leave out are `Option`.
- `ProjectRateLimit.batch` is `batch_1_day_max_input_tokens`.
- The methods that returned plain JSON are deprecated in favor of typed handles,
  such as `admin.webhook_endpoints().list(..)` or
  `admin.project(id).spend_limit().get()`.

## Closed APIs

`AssistantsApi`, `ThreadsApi`, `RunsApi`, `VideosApi`, `EvalsApi`,
`FineTuningApi` and image variations are deprecated. OpenAI has shut these APIs
down, so their calls fail.
