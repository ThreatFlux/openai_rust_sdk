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
   literals of the remaining types with `..Default::default()`. Many reply
   types have new fields as well, which matters if your tests build them.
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
| `FunctionsApi` always used Chat Completions | GPT-5.4 and later, GPT-6, and models that have only the Responses API, such as `o3-pro` and `gpt-5.3-codex`, go through `/v1/responses`. The result type is the same, but its raw `response` is a response object. Those follow-ups need stored responses. |
| `ResponsesApi` and `StreamingApi` ignored tools, reasoning, verbosity, and instructions next to messages | They send them, and `ResponseChoice` holds the calls |
| `ResponsesApi` and `StreamingApi` ignored `previous_response_id`, `enhanced_tools`, `enhanced_tool_choice` and `text.format` | These settings are errors, because Chat Completions has none of them. Use `OpenAIClient::create_response`. |
| `ResponsesApi` and `StreamingApi` ignored `prompt` | It is an error. No other client helps, because the API rejects stored prompts. [Send the text of the prompt](#stored-prompts) instead. |
| Function streams never sent the tools, and ended without a word on an error | The tools are sent. The stream ends with `Completed` or an `Err` item. |
| `stream: true` in `create_response` failed to parse the reply | Every `create_response` refuses it before sending |
| `collect_stream_response` and `collect_content` returned what they had when a stream was cut off | They return an error |
| `submit_function_results` accepted any call | It answers calls that this client received. Use `submit_function_results_to` for others. |
| Transcription and translation errors were `ApiError` with raw JSON | They are `Api { status_code, message }` |
| IDs went into the path of a request as given | They are escaped, and an empty ID, `.` or `..` is an `InvalidRequest` error. Files, uploads, Batch, vector stores, containers, conversations, skills, models and administration do this. Containers refuse every ID with other characters than letters, digits, `-` and `_`. |
| A reply that the crate couldn't use, such as one without choices, was an `InvalidRequest` | It is a `ParseError`. `InvalidRequest` is for what the crate refuses to send. |
| The error for a reply that didn't fit held the whole reply | It says what kind of problem it is, such as `missing field`, but no field, value or position. Text that isn't JSON at all still has an error with the line and column. `HttpClient::get_text` returns the text of a reply. `JsonSchema::validate` leaves out the value too, and names its place in the data. |
| `BatchApi::wait_for_completion` returned `RequestError` at its deadline | It returns `Timeout`, as the other polling helpers do |
| `wait_for_vector_store_ready` waited on for a store that was cancelled or had expired | It returns the store. Check `is_ready()`. |
| `get_file_usage_stats`, `bulk_delete_files_by_purpose` and `get_usage_statistics` read one page | They read every page, and return an error if the list breaks off or starts over |
| Batch reports counted refused, cut-off and empty answers as successes | They count as errors, also when only one message or image of a completed response was cut off, with `refusal`, the finish reason, `empty` or `unreadable` as the type. `process_yara_results` takes no rule from them, and only complete rules with a `condition` section from others. |
| `get_batch_errors` had nothing for a batch that failed as a whole, and `download_all_batch_files` was an error | `get_batch_errors` returns the errors in the batch as JSON lines. `download_all_batch_files` writes them to the errors file, next to an empty results file, and returns the two counts, such as `(0, 1)`. |
| A response that isn't finished, or has a message that was cut off, had no finish reason, `stop` or `tool_calls` | It has the reason: `length` at the token limit, others as the API names them, such as `content_filter`, and `incomplete` if there is none. Check `is_incomplete()`, which covers them all, instead of comparing the finish reason. |
| `FunctionsApi` counted the calls of an answer that was cut off as pending | It doesn't, so `submit_function_results` refuses results for them. An answer without a known finish reason counts as cut off, and so does a completed response with a message that was cut off or isn't finished. `ResponseObject::has_partial_message` tells that for replies of `ResponsesApiV2`. |
| `FunctionsApi::get_pending_calls` returned references to the calls of that client | It returns the calls, oldest first. Clones of a client share them, and so does `clear_state`. The call history stays each client's own. |
| `submit_function_results` took the results of some of a reply's calls | It needs one result for each call of the reply, together, and otherwise returns an error without sending anything. So does `submit_function_results_to`. |
| Tool calls without an ID, a name or arguments, with a repeated ID, or cut off in a complete response were dropped, merged or passed on | They are errors, also at the end of a function stream. So is an answer that ends with tool calls but has none. |
| `ResponsesApi` returned an empty result for a reply that held only an error | The error is returned. A reply without choices is an error too. |
| Methods that return only text returned `""` for a response without any | It is an error, unless the model refused |
| `CustomToolsApi::parse_input` accepted any input and tool name | Input that doesn't match a regex grammar, and an unknown name, are errors |
| `embed_texts` and `moderate_texts` returned what the reply had | A reply without a result for each text is an error, and so are embeddings that are empty or differ in length |
| `delete_container` and `delete_file` of a container ignored `deleted: false` | It is an error |
| `chunk_to_events` ended with an empty text in `Completed` | `content` is `None`. The text comes in the `Delta` events, and a refusal in the new `Refusal` events. |
| `YaraValidator` accepted a source without rules | It isn't valid. The command line tool exits with an error for an invalid rule or a failed test. |

`api::streaming::process_stream_event` takes the crate's own `SseEvent` instead of a
type of the `eventsource-stream` crate.

## JSON that the crate doesn't model

Fields and events that the crate doesn't know can hold a credential, so `Debug` prints only the
names of their fields. Their type is `Unmodeled<T>`, in every `extra` field, in the `Other`,
`Unknown` and `EnhancedTool::Raw` variants, in the `payload` of event envelopes, and in the `data`
of a `WebhookEvent`.

- You can read it like the map or JSON value inside: `event.payload["type"]`, `item.extra.get("x")`.
- `extra: json.into()` makes one, and `extra.0` takes the value out.
- To log the values, print `*event.payload` yourself.

## Realtime

The pre-GA types described messages that the server no longer sends. The GA types
are in `models::realtime`.

| Before | Now |
| --- | --- |
| `RealtimeEvent` | `RealtimeClientEvent` to send, `RealtimeServerEvent` to receive. `send_event` takes a reference. |
| `ConversationItem`, `ContentPart`, `ConversationRole` | `RealtimeItem`, `RealtimeContent`, `RealtimeRole` |
| `ResponseConfig`, `ResponseInfo`, `ResponseUsage` | `RealtimeResponseParams`, `RealtimeResponse`, `RealtimeUsage` |
| `TurnDetectionConfig` | `RealtimeServerVad` or `RealtimeSemanticVad` |
| `Pcm16`, `G711Ulaw`, `G711Alaw` | `pcm()`, `Pcmu`, `Pcma` |
| `RealtimeVoice::Fable`, `Onyx`, `Nova` | Another voice, such as `Marin` or `Cedar` |
| `InputAudioTranscriptionConfig` | `RealtimeTranscription`, set with `RealtimeSessionConfig::with_input_transcription` |
| `RealtimeClientSecretSession`, `RealtimeClientSecretRequest.session` as JSON | `RealtimeSessionParams` |
| `RealtimeSessionBuilder::build` returned a `RealtimeSessionRequest` | It returns the `RealtimeSessionConfig` that `create_session` takes |
| `RealtimeError::new`, `is_rate_limit_error` and the other checks | Compare `error_type` |
| `create_session` contacted the server | It prepares a session. Call `connect_webrtc` next, or `connect` for both steps. |
| `event_stream().await`, `audio_stream().await`, `get_stats().await`, `connection_state().await` | The same calls without `.await`. Events arrive as `Result<RealtimeServerEvent>`. The streams are bounded `mpsc::Receiver`s: at most 1024 events and 3000 audio packets wait to be read. |
| `start_audio_input`, `stop_audio_input`, `temperature` | Removed. They had no effect, or the API has no such setting. |
| `RealtimeSession::new`, its `set_*` and `handle_*` methods, `AudioChannels`, `EventChannels` | Removed. They were internals. |

`RealtimeSessionConfig`, `RealtimeTool`, `RealtimeVoice`, `RealtimeAudioFormat`,
`RealtimeModality` and `RealtimeError` moved from `models::realtime_audio` to
`models::realtime`. `RealtimeSessionInfo` has the GA shape. For most server
applications, `RealtimeApi` over a WebSocket is simpler than WebRTC.

## Tools

| Before | Now |
| --- | --- |
| `EnhancedTool::ComputerUse`, `ToolBuilder::computer_use()`, `ComputerUseConfig`, `ComputerUseBuilder` | `ToolBuilder::computer()`, or `computer_use_preview(..)` |
| `McpApproval::Sensitive` | `Always`, `Never` or `Filter(..)` |
| `McpTool` literals | `McpTool::server`, `connector` or `tunnel`. `server_url` and `require_approval` are `Option`, and `timeout_ms` is gone. A method that sets another server clears `authorization` and `headers`, so set them after it. |
| `CodeInterpreterConfig` mode, ID and limits, and their builder methods | `container` |
| `FileSearchConfig.max_chunks`, `file_types` | `max_num_results`, `filters` |
| `SearchFilters.include_domains` | `allowed_domains`. The other filters are gone, because the API has none. |
| `WebSearchConfig` `max_results` and `time_range` | Removed, with their builder methods. `search_context_size` sets how much is read. |
| `ImageGenerationConfig` `style` and `n` | Removed, with the builder methods `style` and `count` |

`EnhancedTool::Raw` sends a tool that the crate doesn't know: `EnhancedTool::Raw(json.into())`.

## Responses

- `StreamOptions` has only `include_obfuscation` and `extra`, because the API has no other option. To
  go on with a stream, use `RetrieveResponseOptions::with_starting_after`.
- `ConversationObject` has a required `id` and no `metadata`. Create a conversation with metadata
  through `ConversationsApi`, then refer to it with `ConversationObject::new(id)`.
- `FunctionCallArgumentsDone.name` is an `Option`. The name is on the output item.
- `ResponseUsage`, the token details, `ResponseCreateOptions`,
  `CompactResponseRequest`, `PromptCacheOptions` and `ReasoningConfig` have new
  fields.
- `ResponseOutput` and `StreamDelta` have a `refusal`, and `ToolCallDelta` has a `custom`.
- `ResponseObject::output_text` holds only the assistant's messages, not reasoning.
- `FunctionResponseResult` has a `refusal`.
- Chat Completions requests with `reasoning.mode`, `summary`, `context` or
  `experimental` are errors, because only `/v1/responses` has these settings.
- `FunctionsApi::validate_function_call` checks function arguments against the function's
  JSON schema, and custom tool input as a whole against the regex grammar of the tool you
  pass. For a Lark grammar it returns an error, because the crate can't check one.
- `CustomToolsApi::validate_input` returns an error for a tool that isn't registered, and
  `RegexValidator::new` for a malformed pattern.

### Stored prompts

Stored prompts ended on November 30, 2026, and the API rejects their IDs. So `prompt`, its
setters such as `with_prompt_id`, and `PromptTemplateBuilder` are deprecated, whichever client
sends the request. Keep the text of the prompt in your code, fill in its variables there, and send
it as `instructions` or as the input:

```rust,no_run
use openai_rust_sdk::{OpenAIClient, models::responses::ResponseRequest};

# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let client = OpenAIClient::new("your-api-key")?;
let product = "Acme Router";
// Before: .with_prompt_variables("pmpt_123", variables)
let request = ResponseRequest::new_text("gpt-6-luna", "It restarts every hour.")
    .with_instructions(format!("You answer support questions about the {product}."));
println!("{}", client.create_response(&request).await?.output_text());
# Ok(())
# }
```

In a Realtime session, set `instructions` instead of `prompt` too.

## Conversations, containers and skills

- `ConversationItem`: `id` is an `Option`, and fields of the item type are in
  `extra`. `object`, `conversation_id` and `created_at` are gone, because the API
  doesn't send them. `delete_conversation_item` returns the `Conversation`.
- `Container`: `last_activity_at` is `last_active_at`, and `expires_at` is
  `expires_after`. The fields that the API never sent are gone: `python_version`,
  `libraries`, `metadata`, `files`, `memory_usage_mb` and `cpu_usage_percent`.
- `ContainerConfig` needs a name and has no `Default`. `ContainerBuilder` is
  replaced by `ContainerConfig::new(name).with_*`, `memory_limit_mb` by
  `memory_limit`, and `expiration_minutes` by `expires_after`. The API has no
  `python_version`, `libraries`, `cpu_limit` or `metadata`.
- `ContainerStatus`: `Creating`, `Idle`, `Deleting` and `Error` are gone. Other
  values decode as `Other`.
- `ListContainersParams` and `ListConversationItemsParams` have no `before`, and
  the container list has no `status` filter.
- Container files are `ContainerFileMetadata`: `filename` is `path`, and `size` is
  `bytes`.
- `create_skill` and `create_skill_version` take a `SkillUpload`, made with
  `files`, `zip` or `from_dir`, in place of `CreateSkillRequest` and
  `CreateSkillVersionRequest`. The latter also takes whether the version becomes
  the default. `UpdateSkillRequest` sets only the default version. Skill content is
  a zip as `Vec<u8>`, so `SkillContent` and `SkillVersionContent` are gone.
- `Skill`: `latest_version_id` is `latest_version`, and `active_version_id` is
  `default_version`. Skills and versions have no `metadata`.

## Images and audio

- `ImageResponse`, `ImageData` and `AudioTranscriptionResponse` have new fields.
- `recommend_settings` returns current quality levels and sizes.
- `generate_and_save_images` returns an error when an image isn't inline, or when there is
  none.
- `create_speech_stream` returns an error for `stream_format` `sse`, like `create_speech`, and
  for a reply that holds JSON instead of audio.
- `VoiceActivityDetectionConfig::threshold` is in the unit of `AudioBuffer::rms_energy`, 0 to
  32,767, and 300 by default. The old default of 0.5 took any noise for speech.
- Cost helpers are deprecated, because the crate can't keep prices current.
  They return NaN for models without a known price.

## Files, Batch, vector stores, moderations and models

- `File.bytes`, `FileUploadResponse.bytes` and `Batch.expires_at` are `Option`.
- `FilePurpose::Responses` is refused. Use `UserData`.
- `ChunkingStrategy`, `BatchStatus`, `UploadStatus` and the vector store statuses
  have an `Other` variant.
- `ListFilesParams` has no `before`, because the API doesn't take it.
- `VectorStoreFileBatchRequest` has the new field `files`, an alternative to `file_ids` for files
  with their own settings. A batch with both, or without any file, is refused before it is sent.
  So is `ChunkingStrategy::Other` in any vector store request, because it is only in replies.
- `ModerationInput::Items` carries text and images.
- The fields of `CategoryScores` are `Option<f64>`, and `None` if the reply has no score for
  the category. `extra` holds categories that the crate doesn't know, also in
  `ModerationCategories`.
- `is_safe_with_threshold` returns `false` when a violated category has no score, and also when
  a result is flagged without naming a violated category, however low its scores are. Without
  any score it is `false` too. `is_safe` returns `false` when a category is violated.
- `find_most_similar` and `embed_with_dimensions` return an error for embeddings that can't be
  compared or have another length than you asked for.
- `cached_tokens` in `PromptTokenDetails` is an `Option`, and `None` if the reply leaves it out.
- `BatchRequestCounts` holds zeros when the API leaves the counts out. A completed batch can
  hold failed requests then too, so look at the errors file or the batch report.
- `ModelUtils::sort_by_preference` and `get_recommended_model` prefer the newer model
  within a tier. The context window only breaks a tie, because it isn't known for
  every model.
- `create_batch` is sent once, whatever the retry policy is, because a repeated request could run
  the batch twice. `upload_batch_file` refuses a file that is empty, over 200 MB or not `.jsonl`.
- `modify_vector_store` refuses files, a description and a chunking strategy, because the API
  changes only the name, the expiration and the metadata of a store.
- `mean_embedding` and `weighted_mean_embedding` return an empty list for embeddings of different
  lengths instead of a panic.
- `BatchApi::generate_batch_report` returns an error when it can't read one of its files,
  instead of a report without them. It counts the second line with a custom ID as `duplicate`, and
  a reply without an ID, or with a message that can't be read, as `unreadable`. A reply with tool
  calls that can't be answered, for example two with the same ID, counts as `invalid_tool_calls`.
- `BatchApi::process_yara_results` returns an error, and writes nothing, when any earlier line has the
  custom ID of a rule. That line can hold another rule, a failed request or an answer without a
  rule. A line after the rule that has its ID but no rule makes no difference, so the file is
  written.
- `get_batch_errors` returns an error for a batch that failed without saying why.
- `is_available()` means that a model has not shut down. Use `!is_deprecated()`
  for the old meaning. Built-in prices are mostly `None`.

## Administration

- `Invite.invited_at` is `created_at`. `AuditLog.effective_at` is a `u64`, and
  `event_details()` replaces `details` and `api_key`.
- Names, emails and other values that the API may leave out are `Option`.
  `UpdateUserRequest.role`, `UpdateProjectRequest.name` and
  `CreateProjectUserRequest.user_id` are too, because they became optional in the
  request. The `new` functions still take them.
- `UserList`, `ProjectList` and the other lists are aliases of `AdminList<T>`.
- `AdminApiKey.value` is a `Secret`, which stays out of `Debug` output. Read it
  with `expose()`.
- `ProjectRateLimit.batch` is `batch_1_day_max_input_tokens`.
- Most methods that returned plain JSON are deprecated in favor of typed handles,
  such as `admin.webhook_endpoints().list(..)` or
  `admin.project(id).spend_limit().get()`.

## Closed APIs

`AssistantsApi`, `ThreadsApi`, `RunsApi`, `VideosApi`, `EvalsApi`,
`FineTuningApi` and image variations are deprecated. OpenAI has shut these APIs
down, so their calls fail.
