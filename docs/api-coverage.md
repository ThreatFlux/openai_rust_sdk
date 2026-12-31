# OpenAI API coverage

> Coverage snapshot: **2026-12-29**, checked against OpenAI's API description 2.3.0 and the
> [official OpenAI API reference](https://developers.openai.com/api/reference/overview).

This crate is an unofficial, community-maintained SDK. OpenAI adds endpoints,
request fields, response fields, and streaming event types without waiting for a
crate release, so avoid treating module presence as a promise of complete API
parity. Check this page, the linked source, and the official reference before
choosing the SDK for a production integration.

Statuses are based on source-level endpoint and type coverage. They do not mean
that every operation is continuously exercised against the live OpenAI service.

## Status definitions

- **Supported** — the SDK implements the core operations currently listed for
  that resource group. New or uncommon optional fields can still lag the API.
- **Partial** — useful operations exist, but named endpoints, transports,
  event types, or current request options are missing.
- **Closed** — OpenAI has shut the API down. The client remains as a deprecated
  item so that existing code compiles, but its calls fail.
- **Not supported** — there is no dedicated high-level client for the current
  API surface. A raw JSON escape hatch elsewhere does not change this status.

The matrix describes the source on this branch, not necessarily the
latest crates.io release. See [Configuration and operational behavior](configuration.md#release-source)
for the version distinction.

## Responses, tools, and realtime

| Surface | Status | Implemented | Gaps | SDK | OpenAI |
| --- | --- | --- | --- | --- | --- |
| Responses REST | **Supported** | Create, retrieve, delete, cancel, compact, count input tokens, and list input items, with every documented request option. Fields that the crate doesn't know go through `ResponseCreateOptions::extra` and stay readable on replies. | The deprecated `list_responses` has no counterpart in the API. Input counting and compaction accept only plain-text instructions. Response headers need `HttpClient::request`. | [source](../src/api/responses_v2.rs) · [models](../src/models/responses_v2.rs) · [example](../examples/responses_api.rs) | [Responses overview](https://developers.openai.com/api/reference/responses/overview) |
| Responses SSE streaming | **Supported** | Every event of API description 2.3.0 is typed. The envelope stream keeps the full JSON, sequence number and SSE metadata, also of unknown events. `resume_response_stream` continues a background response. | The plain stream maps future events to a payload-free `Unknown`. The SDK does not reconnect by itself. | [stream client](../src/api/responses_v2.rs) · [events](../src/models/responses_v2/stream_events.rs) · [example](../examples/responses_api.rs) | [streaming events](https://developers.openai.com/api/reference/resources/responses/streaming-events) |
| Responses WebSocket mode | **Supported** | `ResponsesWebSocketApi`: create, lanes, steering, audio buffers, and tool-result injection (beta). | Tested against a local server only. | [source](../src/api/responses_websocket.rs) · [tests](../tests/responses_websocket_test.rs) | [Responses overview](https://developers.openai.com/api/reference/responses/overview) |
| Responses multi-agent beta | **Supported** | `BetaResponsesApi` covers all seven beta operations over HTTP and SSE. | Beta: OpenAI can change it at any time. | [source](../src/api/responses_v2) · [tests](../tests/responses_gaps_test.rs) | [API reference index](https://developers.openai.com/api/reference/overview) |
| Agents API | **Supported** | All 64 operations: agents, sessions, events, turns, items, subagents, artifacts, outcomes, traces, environments, templates, files, automations, and history and memory stores. Typed session streams. Vaults have a client of their own with all 10 operations. | Public beta. Tool arguments, MCP output and traces are JSON values. | [source](../src/api/agents/mod.rs) · [vaults](../src/api/vaults.rs) · [tests](../tests/agents_api_test.rs) | [Agents overview](https://developers.openai.com/api/docs/guides/agents-api) |
| Conversations and items | **Supported** | Create, retrieve, update, and delete conversations; create, retrieve, list, and delete items, with `include`. | Fields that depend on the item type are JSON values in `extra`. | [source](../src/api/conversations.rs) · [models](../src/models/conversations.rs) | [Responses resources](https://developers.openai.com/api/reference/responses/overview) |
| Responses tools | **Supported** | Every tool and tool choice of API description 2.3.0, and `EnhancedTool::Raw` for tools that the crate doesn't know. `FunctionsApi` runs function-calling loops. | Running functions, computer actions and shell commands is up to the application. | [tool models](../src/models/tools/mod.rs) · [tool example](../examples/responses_mcp_tool.rs) | [tools guides](https://developers.openai.com/api/docs/guides/tools) |
| Webhooks | **Supported** | Verify signatures over exact raw bodies, authenticate before parsing, and keep current or unknown payloads in a typed envelope. `AdminApi` manages webhook endpoints. | Resource-specific event data are JSON objects. Deduplication is up to the application. | [source](../src/webhooks/mod.rs) · [endpoints](../src/api/admin/resources.rs) | [webhook events](https://developers.openai.com/api/reference/resources/webhooks) |
| Realtime API | **Supported** | `RealtimeApi`: Realtime, transcription, translation and call sessions over a WebSocket, with all GA events typed; client secrets; WebRTC calls; SIP accept, reject, refer and hang up. `RealtimeSpeech` turns text into speech. `RealtimeAudioApi` holds a WebRTC session with audio and events. | The WebRTC stack has no Opus codec: audio is G.711 unless you supply Opus frames. No ICE over TCP. No translation calls over WebRTC, which the API description doesn't have. Tested against local servers and peers only. | [client](../src/api/realtime.rs) · [speech](../src/api/realtime_speech.rs) · [WebRTC](../src/api/realtime_audio_impl/webrtc.rs) · [example](../examples/realtime_speech.rs) | [Realtime guide](https://developers.openai.com/api/docs/guides/realtime) · [client secrets](https://developers.openai.com/api/reference/resources/realtime/subresources/client_secrets/methods/create) |
| Live API | **Supported** | WebRTC and WebSocket sessions, phone calls over SIP (place, accept, reject, refer, hang up), forks, attaching to a running session, and recordings. All documented events are typed. | OpenAI documents only the `type` of some Live tools; `LiveTool::Other` sends further settings. Tested against local servers only. | [source](../src/api/live/mod.rs) · [models](../src/models/live/mod.rs) · [example](../examples/live_demo.rs) | [API reference](https://developers.openai.com/api/reference/overview) |

## Platform APIs

| Surface | Status | Implemented | Gaps | SDK | OpenAI |
| --- | --- | --- | --- | --- | --- |
| Audio | **Supported** | Transcription with languages, keywords, speaker labels, log probabilities and streaming; custom voices; voice consents. Speech and translation remain as deprecated calls until OpenAI ends them on 2027-01-06 and 2027-02-26. | — | [source](../src/api/audio_impl/mod.rs) · [example](../examples/audio_demo.rs) | [Audio API](https://developers.openai.com/api/reference/resources/audio/subresources/speech/methods/create) |
| Videos | **Closed** | Deprecated client only. OpenAI closed the API on 2026-09-24 without a replacement. | Every call fails. | [source](../src/api/videos.rs) | [deprecations](https://developers.openai.com/api/docs/deprecations) |
| Images | **Supported** | Generate and edit with every documented option, several input images by file, URL or file ID, streaming, and token usage. | Image variations are closed (HTTP 410). | [source](../src/api/images/mod.rs) · [example](../examples/images_demo.rs) | [Images API](https://developers.openai.com/api/reference/resources/images/methods/generate) |
| Embeddings | **Supported** | Create embeddings, with convenience helpers for single/multiple inputs and vector operations. | — | [source](../src/api/embeddings.rs) · [example](../examples/embeddings_demo.rs) | [Embeddings API](https://developers.openai.com/api/reference/resources/embeddings/methods/create) |
| Evals | **Closed** | Deprecated client only. OpenAI closed the API on 2026-11-30 and points to Promptfoo. | Every call fails. | [source](../src/api/evals.rs) | [deprecations](https://developers.openai.com/api/docs/deprecations) |
| Fine-tuning | **Closed** | Deprecated client only. Self-serve jobs closed on 2026-12-15. Fine-tuned models that already exist still answer. | Job calls return HTTP 410. | [source](../src/api/fine_tuning.rs) | [deprecations](https://developers.openai.com/api/docs/deprecations) |
| Batch | **Supported** | Create, retrieve, list, cancel, poll, upload input files, and download output/error files. | The optional [YARA-X case study](examples/batch-yara-x.md) adds local helpers; they are not OpenAI endpoints. | [source](../src/api/batch/mod.rs) · [example](../examples/batch_list_jobs.rs) | [Batch API](https://developers.openai.com/api/reference/resources/batches/methods/create) |
| Files | **Supported** | Upload, list, retrieve metadata/content, download, and delete files. | — | [source](../src/api/files.rs) · [example](../examples/files_demo.rs) | [Files API](https://developers.openai.com/api/reference/resources/files/methods/list) |
| Uploads | **Supported** | Create multipart upload, add binary parts, complete, and cancel. | — | [source](../src/api/uploads.rs) · [models](../src/models/uploads.rs) | [Uploads API](https://developers.openai.com/api/reference/resources/uploads/methods/create) |
| Models | **Supported** | List, retrieve, and delete models, with local filtering helpers. | Local capability classification is SDK-maintained metadata and can lag new models. | [source](../src/api/models/client.rs) · [example](../examples/models_demo.rs) | [Models API](https://developers.openai.com/api/reference/resources/models/methods/retrieve) |
| Moderations | **Supported** | Create a moderation for text and images, plus local convenience methods for thresholds and category inspection. | — | [source](../src/api/moderations/mod.rs) · [example](../examples/moderations_demo.rs) | [Moderations API](https://developers.openai.com/api/reference/resources/moderations/methods/create) |
| Content provenance checks | **Supported** | Check a file. | — | [source](../src/api/content_provenance.rs) · [tests](../tests/content_provenance_test.rs) | [Content provenance API](https://developers.openai.com/api/reference/resources/content_provenance_checks/methods/create) |
| Vector stores | **Supported** | Store CRUD/list/search; file create/retrieve/update/list/delete/content; file-batch create/retrieve/list/cancel; polling helpers. | — | [source](../src/api/vector_stores.rs) · [example](../examples/vector_stores_demo.rs) | [Vector Stores API](https://developers.openai.com/api/reference/resources/vector_stores/methods/create) |
| Containers | **Supported** | Container create, retrieve, list and delete; file upload, copy by ID, list, retrieve, delete, and content. | The deprecated code execution, keep-alive and update helpers call paths that the API doesn't have. | [source](../src/api/containers.rs) · [example](../examples/code_interpreter_demo.rs) | [Containers API](https://developers.openai.com/api/reference/resources/containers/methods/create) |
| Skills | **Supported** | Skills and versions: upload as files or a zip, retrieve, list, set the default version, delete, and download. | — | [source](../src/api/skills.rs) · [models](../src/models/skills.rs) | [Skills API](https://developers.openai.com/api/reference/resources/skills/methods/create) |
| ChatKit | **Supported** | Sessions (create, cancel) and threads (retrieve, list, delete, list items). | Beta. | [source](../src/api/chatkit.rs) · [models](../src/models/chatkit) | [ChatKit API](https://developers.openai.com/api/reference/resources/beta/subresources/chatkit/subresources/sessions/methods/create) |
| Decisions | **Supported** | Create a decision with predicate, choice and score questions. | — | [source](../src/api/decisions.rs) · [models](../src/models/decisions.rs) | [API reference](https://developers.openai.com/api/reference/overview) |

## Administration and older APIs

| Surface | Status | Implemented | Gaps | SDK | OpenAI |
| --- | --- | --- | --- | --- | --- |
| Administration | **Supported** | Typed methods for all 185 documented operations: organization and project settings, users, groups, roles, keys, certificates, retention, webhook endpoints, watermarking, service tiers, health alerts, workload identity, external keys and storage, spend limits, safety cases, costs and usage. | Usage results other than costs and decisions are JSON values. Admin endpoints require an admin credential; the SDK does not distinguish credential types. | [source](../src/api/admin.rs) · [resources](../src/api/admin/resources.rs) · [models](../src/models/admin.rs) | [Administration overview](https://developers.openai.com/api/reference/administration/overview) |
| Chat Completions | **Supported** | Create a chat completion, consume its SSE stream, and list, retrieve, update and delete stored completions. | New integrations should normally start with Responses. | [source](../src/api/responses.rs) · [streaming](../src/api/streaming/client.rs) · [stored](../src/api/chat_completions.rs) · [example](../examples/chat_completion.rs) | [Chat Completions overview](https://developers.openai.com/api/reference/chat-completions/overview) |
| Assistants, Threads, Messages, and Runs | **Closed** | Deprecated clients only. OpenAI closed the API on 2026-08-26. | Every call fails. Migrate to Responses and Conversations. | [assistants](../src/api/assistants.rs) · [threads](../src/api/threads/mod.rs) · [runs](../src/api/runs.rs) | [migration guidance](https://developers.openai.com/api/docs/guides/migrate-to-responses) |
| Legacy Completions | **Supported** | Create, with streaming. | Legacy. OpenAI has retired its base models. | [source](../src/api/completions.rs) | [Legacy Completions API](https://developers.openai.com/api/reference/resources/completions/methods/create) |

## Reporting a mismatch

When the live API and this matrix disagree, the official OpenAI reference is
authoritative. Please open an issue with:

1. The official reference URL and the date you checked it.
2. The endpoint, request field, response field, or event type that differs.
3. A minimal redacted request/response or a compile-only reproduction.
4. The exact crate version or Git commit.

Never include API keys, bearer tokens, uploaded customer data, or unredacted
production responses.
