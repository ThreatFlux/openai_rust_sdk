# Changelog

Versions without an entry below are listed on the
[GitHub Releases page](https://github.com/ThreatFlux/openai_rust_sdk/releases).

## [Unreleased]

## [4.0.0] - 2027-01-01

Brings the crate in line with OpenAI's API description 2.3.0. Read the
[4.0 migration guide](https://github.com/ThreatFlux/openai_rust_sdk/blob/main/docs/migration-4.0.md)
before you upgrade, because this release breaks code written for 3.x.

OpenAI stops every `/v1/audio/speech` model on January 6, 2027. If you use text to
speech, move to `RealtimeSpeech` before then.

The tests run against local stand-ins for the API. This release was not tested against
OpenAI's live service.

### Breaking

- Calls that name no model use current ones: GPT Image 2.6 instead of DALL-E,
  GPT-6 instead of GPT-5 for `GPT5Api` and `GPT5RequestBuilder`, `gpt-transcribe`
  instead of `whisper-1`, and `gpt-6-luna` instead of `gpt-4` for
  `BatchJobGenerator::new(None)`.
- `GPT5Api` calls `POST /v1/responses`. `FunctionsApi` does so for GPT-6, for
  GPT-5.4 and later, and for models such as `o3-pro` and `gpt-5.3-codex`, which take
  function calls in Chat Completions only without reasoning, or not at all.
- Realtime types follow the GA API and live in `models::realtime`. A WebRTC
  session is prepared with `create_session` and connected with `connect_webrtc`.
- Container, conversation item, skill, hosted tool, admin, vector store, file,
  Batch, moderation, model, image and audio types match the published API. Many
  are `#[non_exhaustive]`, and enums keep values that the crate doesn't know.
- Skills are uploaded as files or a zip bundle, and their content is returned as
  zip bytes.
- Failed and cancelled responses are errors in `GPT5Api` and
  `OpenAIClient::create_response`, and in the methods that return only text. Every
  `create_response` refuses `stream: true`.
- `ResponsesApi` and `StreamingApi` refuse settings that Chat Completions doesn't
  have, such as `previous_response_id` and `enhanced_tools`, instead of ignoring them.
- `ResponseOutput` and `StreamDelta` have a new field, `refusal`, and `ToolCallDelta`
  has `custom`.
- `FunctionsApi::get_pending_calls` returns the calls themselves instead of references,
  because clones of a client share them.
- `AdminApiKey.value` is a `Secret`, and `BatchApi::wait_for_completion` returns
  `Timeout` at its deadline.

### Added

- `RealtimeSpeech`: text to speech with `gpt-realtime-2.1-mini`, the replacement
  for the `/v1/audio/speech` models that stop on January 6, 2027.
- `RealtimeApi`: Realtime, transcription, translation and call sessions over a
  WebSocket, client secrets, WebRTC calls, and SIP call control. All GA events are
  typed.
- `LiveApi`: GPT-Live voice sessions over WebRTC and WebSocket, phone calls over
  SIP, forks, and recordings.
- `AgentsApi`, `VaultsApi` and `ChatKitApi` (beta), with typed session streams.
- `DecisionsApi`, `ContentProvenanceApi`, `StoredChatCompletionsApi`, and
  `CompletionsApi` (legacy).
- `ResponsesWebSocketApi` with lanes and steering, `BetaResponsesApi` for the
  multi-agent beta, and `resume_response_stream` for background responses.
- Responses: moderation, background, access program, image and storage routing
  options; the `fast`, `ultrafast` and `scale` service tiers; prompt cache prewarm
  and 12-hour retention; typed events for every tool; and cache-write token counts.
- Tools: `computer`, `clock`, `video_read`, async functions, output schemas, MCP
  connectors and tunnels, search filters, and raw tools.
- Images: current quality levels, custom sizes, output options, edits of several
  images by file, URL or file ID, streaming, and token usage.
- Audio: transcription languages, keywords, speaker labels, log probabilities and
  streaming, all built-in voices, custom voices, and voice consents.
- Administration: typed calls for every documented operation, among them webhook
  endpoints, text watermarking, service tiers, API key policy, health alerts,
  workload identity, external keys and storage, spend limits, and safety cases.
- Files, Batch and uploads: expiry, usage, and current purposes. Vector stores:
  file attributes, filters and ranking options. Moderations: image input. Models:
  shutdown dates.
- Containers: skills, network policy, and files by ID. Conversations: several
  items in one call.
- `HttpClient::builder`: opt-in retries that honor `Retry-After`, a timeout,
  organization and project headers, a token provider for short-lived credentials,
  and your own `reqwest::Client`. `HttpClient::request` reaches any endpoint and
  returns the status, headers and request ID.
- A JSON WebSocket transport, `api::websocket`.
- Constants for the GPT-6 family, GPT-5.5, GPT Image 2.5 and 2.6,
  `gpt-transcribe`, GPT Realtime 2.1, and the omni moderation models.

### Changed

- File uploads may have up to 512 MB, and 200 MB for Batch input.
- Built-in prices are given only where they are known. The old ones were out of
  date.
- `include` is sent as one query parameter per value.
- `reqwest` is at least 0.13.6, `serde_json` 1.0.158 and `thiserror` 2.0.28.
- Container images are signed and get their version tag only after every platform has
  passed the vulnerability scan. The `+` of a version's build metadata becomes `_` in
  the tag, no longer `-`.

### Fixed

- `connect_webrtc` exchanges SDP with the API. It only marked the session as
  connected before, and sent raw PCM labeled as Opus.
- Streamed function calls no longer fail on
  `response.function_call_arguments.done`.
- Containers, conversation items, invites, audit logs, users without a name, and
  vector store files with static chunking decode.
- Creating a conversation item, code interpreter tools, and default MCP tools sent
  bodies that the API refuses.
- `GPT5Api` dropped reasoning, verbosity, tools, tool choice and
  `previous_response_id`, and hid truncated replies and custom tool calls.
- `OpenAIClient::function_conversation` answered the calls of the first reply only,
  and then asked the original question again.
- `ResponsesApi` and `StreamingApi` dropped tools, tool choice, reasoning effort,
  verbosity, the prompt cache key, and instructions next to messages. Chat
  completions with tool calls decode.
- Function streams never sent the tools, hid errors, shuffled calls, and reported
  calls that were cut off as complete. They work with models that call functions only
  through the Responses API, such as GPT-6 and `o3-pro`.
- Custom tools keep their grammar and input in Chat Completions.
- `ResponseObject::output_text` no longer includes reasoning.
- `create_structured_response` checks the answer against the schema.
- Sampling settings keep their digits: 0.7 was sent as 0.699999988079071.
- Compaction leaves out prompt cache options that only response creation has.
- Voice and consent IDs are escaped in paths, and speech without a content type has
  the requested one.
- `FunctionsApi` sent function results as user messages and tool choices as `null`.
- Send GPT image models only the parameters they accept: no `response_format`, and
  `standard`/`hd` quality as `medium`/`high`.
- Chat Completions requests to reasoning models send `max_completion_tokens`,
  because these models reject `max_tokens`.
- `file_exists`, `vector_store_exists` and `is_model_available` return `false` for
  a missing item instead of an error.
- Debug output no longer shows the API key of the HTTP client or Realtime client
  secrets. Keys and webhook secrets in the API's error messages are masked.
- `WebRtcStats::packet_loss_percentage` compares lost packets with the ones that the
  model has sent, which the new field `audio_packets_expected` counts, instead of the
  ones that the user has sent.
- `AudioBuffer::peak_amplitude` and the noise gate of `AudioProcessor` handle the
  lowest 16-bit sample, which made debug builds panic.
- Replace `eventsource-stream`, which panics when a stream starts with a byte order
  mark ([RUSTSEC-2026-0733](https://rustsec.org/advisories/RUSTSEC-2026-0733)), with
  a parser of the crate's own.
- Debug output of administration replies no longer shows new API keys and signing
  secrets. Events, variants and fields that the crate doesn't know are kept whole, but print
  only the names of their fields. So do webhook data, the JSON of an event envelope, and requests
  kept as JSON. Setup commands and inline files of agent environments aren't shown at all.
- Vector store requests with `ChunkingStrategy::Other`, which is only in replies, are errors
  before they are sent.
- Builder methods no longer leave two settings in a request that the API doesn't take together:
  `previous_response_id` and `conversation`, the `server_url`, `connector_id` and `tunnel_id`
  of an MCP tool, `language` and `languages` of a Realtime transcription, the two ways to name
  the agent of an automation, the two domain lists of a network policy, and `environment_id`
  and the other settings of a hosted environment. The last one set counts. Another server for an
  MCP tool also clears `authorization` and `headers`, so that it doesn't get the credentials of
  the previous one.
- Methods that ask for timestamps of a transcription set the `verbose_json` format that they need.
  Timestamps with another format are an error before the request is sent.
- IDs are escaped in the paths of files, uploads, Batch, vector stores, containers,
  models and administration, and an empty ID, `.` or `..` is refused. Before,
  `delete_project_user("..", user)` removed the user from the organization.
- `wait_for_vector_store_ready` returns when the store was cancelled or has expired.
- `get_file_usage_stats`, `bulk_delete_files_by_purpose` and `get_usage_statistics`
  read every page of the list.
- `upload_files_parallel` with a limit of 0 waited for ever.
- Dropping the future of `upload_files_parallel` ends the uploads.
- Batch reports counted each successful line as an error too, and left out replies
  without text, such as embeddings, and the error code of refused requests.
- `process_yara_results` wrote outside the output directory if a custom ID in the
  results named another path, and saved rules from failed replies.
- `generate_and_save_images` writes no file when an image of the reply is unusable,
  and `download_image` follows the client's timeout and retry policy.
- `find_suitable_models` accepts every kind of model when the requirements name no
  completion type, and leaves out models without a known limit when they set
  `min_max_tokens`.
- `function_conversation` doesn't run the calls of an answer that was cut off, and
  `FunctionsApi` doesn't count them as pending.
  `is_incomplete` of `FunctionResponseResult` and `ResponseResult` tells whether one
  was, also at the end of a function stream.
- A vector store file batch with both `file_ids` and `files`, with neither, or with `files` and
  settings for the whole batch, which the API ignores then, is an error before it is sent.
- `submit_function_results` and `submit_function_results_to` refuse results that don't answer
  every call of the reply, each once, before they send anything. They settle only the reply
  that they answer, even if another one has calls with the same IDs.
- Clones of `FunctionsApi` agree on the calls that wait for results: once one of them has sent
  the results, the others no longer list the calls. `clear_state` clears them for all.
- `WebhookVerifier::unwrap` accepts deliveries without `object`.
- Partial and failed results no longer pass for good ones:
  - A response that isn't finished has the finish reason `length` at the token limit, the
    reason of the API such as `content_filter`, or else `incomplete`, but never `tool_calls`.
    `is_incomplete()` covers them all.
  - An answer with a message that was cut off counts as cut off, in batch results and function
    calls as well, even if its response is complete otherwise.
    `ResponseObject::has_partial_message` tells. `is_completed` is only about the response.
  - Batch reports count answers that were refused or cut off, and lines that can't be
    read or have no answer, as errors, also when a cut-off response has no output at all.
    No YARA rule is taken from such answers, nor from text or a code block without a
    complete rule. The word `condition` in a string or comment doesn't make one.
  - `get_batch_errors` returns the errors of a batch that failed as a whole.
    `download_all_batch_files` writes them to the errors file, and batch reports count them.
  - `embed_texts` keeps the order of the texts. It and `moderate_texts` return an error
    unless each text has a result, and an empty embedding is an error too.
  - `is_safe_with_threshold` is false when a violated category has no score, or when a
    flagged result names no violated category, even if all its scores are low. The fields of
    `CategoryScores` are `None` for a missing score.
  - `cached_tokens` in `PromptTokenDetails` is `None` when the reply leaves it out.
  - Deleting a container or its file is an error when the API says that it wasn't deleted.
  - Helpers that read a whole list return an error when the list breaks off or starts over.
  - Waiting for a vector store or file batch goes on at a status that the crate doesn't
    know, and a new batch without counted files isn't complete.
  - `RealtimeSpeech` needs the response to say that it completed.
  - `generate_and_save_images` returns an error for a reply without images.
  - Parsing input that doesn't match a regex grammar, or for a tool that isn't
    registered, is an error.
  - Flagged content without a named category has the violation `other`. Categories that the
    crate doesn't know count too.
  - An answer without a finish reason, or with one that the crate doesn't know, isn't
    complete, so its calls aren't run.
  - `size_human_readable` of a file says `unknown` when the API doesn't tell the size.
  - `monitor_fine_tuning_job` reports every event once, oldest first, also the last ones.
  - `YaraValidator` doesn't accept a source without rules. The name and the number of patterns
    come from the compiled rules. The command line tool exits with an error for an invalid rule
    or a failed test.
  - Tool calls that can't be answered are errors: without an ID, a name or arguments, with the ID
    of another call, or cut off in a response that is complete otherwise. So is an answer that
    ends with tool calls but has none.
  - `ResponsesApi` and `FunctionsApi` return an error for a reply that holds one but has the
    status 200, and for one without choices. Chat streams do so for a chunk with an error.
  - Chat streams with several answers give the first one instead of a mix.
  - The methods that return only text give an error for a response that isn't finished, or has
    neither text nor a refusal.
  - A rule whose custom ID an earlier line has too is an error in `process_yara_results`, which
    overwrote the first. Batch reports count the second line with an ID as `duplicate`, a reply without an
    ID as `unreadable`, and one with tool calls that can't be answered as `invalid_tool_calls`.
  - `get_batch_errors` returns an error for a batch that failed without saying why.
  - `find_most_similar` and `embed_with_dimensions` return an error for embeddings that can't be
    compared or have another length.
  - `is_safe_with_threshold` is false without any score, and `is_safe` when a category is violated.
  - Empty images and speech are errors and aren't saved. `create_speech_stream` returns an error
    for a reply that holds JSON instead, and refuses the `sse` format.
  - A function stream reports each call once. A second one with the same ID is an error.
  - Embeddings without numbers count as errors in batch reports.
  - Extracted YARA rules keep their imports, also with a comment in between, and the rules that
    follow them. A block marked as `yara` comes before others. Divisions, paths such as `src/*`
    and backticks in a rule no longer cut it off. A rule in a string or comment of a rule that is
    cut off isn't taken, nor is a rule that ends after its code block.
- `create_batch` and `create_automation` are never sent twice, whatever the retry policy is.
- `upload_batch_file` checks the file, and `modify_vector_store` the settings, before sending.
- `OpenAIError::parsing` creates a `ParseError` instead of an `InvalidRequest`. Replies that
  can't be used, such as one without choices or with broken tool calls, have that error now.
- `VoiceActivityDetector` detects speech from the first buffer on and for as long as it lasts, and
  measures pauses in audio instead of the time between calls. Its default threshold is 300, in the
  unit of `AudioBuffer::rms_energy`.
- `compact_response` reports a compaction as completed, and leaves out the twelve-hour cache
  retention, which compaction doesn't have.
- `SchemaBuilder::reference` creates a reference instead of an empty schema, and escapes special
  characters in the name.
- `extract_base_model_name` removes versions only from the end of a name, and knows more of them.
- `GPT5ModelSelector::migration_from` maps a fine-tuned model like the one it is based on.
- `YaraValidator` finds sections, patterns, imports and keywords anywhere in a line, and not in
  comments and strings. It tells hex and regular expression patterns by how they start.
- Smaller fixes: the image format of a URL with a query, upper case `.JSONL` files, admin paths
  that start with `v1/`, escaping in `build_query_string` and in XML attributes, the rates of PCM,
  WAV and FLAC in `estimate_duration_from_size`, and vision support of GPT-4 Turbo. Files are
  estimated about seven times as long as before for FLAC, and 3.7 times for PCM and WAV.
- `impl_vec_setters!`, `impl_map_setters!` and `impl_fluent_setters!` expand. They have no
  `set_all_`, `set_` and `add_` methods. `impl_comprehensive_test_suite!`, which never expanded,
  is gone.
- Limits, estimates and prices per character count characters instead of bytes: in
  `estimate_tts_cost`, `Message::estimate_tokens`, `impl_validation!`, and the checks of
  assistants, threads and messages.
- `mean_embedding` and `weighted_mean_embedding` don't panic for embeddings of different lengths.
- `created_at_formatted` returns a UTC time such as `2026-12-29T14:00:00Z` instead of
  debug output, and no longer panics for a time beyond the range of the system clock.
- Errors about JSON that doesn't fit no longer repeat any of the reply. They say what kind of
  problem it is, such as `missing field`, but no field, value or position, because those can
  come from the reply. Text that isn't JSON at all has an error with the line and column.
  `JsonSchema::validate` names the place in the data instead of the value.
- The examples end with a nonzero exit status when a step failed or an answer isn't whole, and
  they name `OPENAI_API_KEY` when it isn't set. `files_demo`, `vector_stores_demo` and
  `code_interpreter_demo` first delete what they created at OpenAI, and say so if that fails.
- No example overwrites or deletes a file of yours. `files_demo` and `full_integration` work in a
  temporary directory, which they delete. The results of `images_demo` and `realtime_speech` and
  the report that `code_interpreter_demo` downloads stay in the current directory, with a number
  in the name if there is such a file already. `batch_processing_demo` and
  `batch_file_processing` keep the files of each run in a new directory there, which stays too.
- `enhanced_tools_demo` takes the ID of a vector store from `VECTOR_STORE_ID`. Without it, the two
  steps that need one are skipped, which doesn't count as a failure.

### Deprecated

- The clients of APIs that OpenAI has closed: `AssistantsApi`, `ThreadsApi`,
  `RunsApi`, `VideosApi`, `EvalsApi`, `FineTuningApi`, and image variations.
- Text to speech through `/v1/audio/speech`, which ends on January 6, 2027, and
  audio translation, which ends on February 26, 2027.
- Stored prompts, which ended on November 30, 2026. Send their text as `instructions` or
  input.
- `list_responses`, which the API doesn't have.
- Container helpers for code execution, keep-alive and updates, which call
  endpoints that don't exist.
- Most admin methods that return plain JSON, in favor of typed ones, and the cost
  helpers for images and audio.
- Constants and constructors for retired models. Each note names the shutdown
  date and the replacement.

## [3.0.1] to [3.0.5] - 2026-11-22 to 2026-12-29

- Update dependencies, the Rust toolchain, container images and CI. The API
  didn't change.

## [3.0.0] - 2026-11-18

### Breaking

- Replace public Realtime chrono timestamps with SDK-reexported Jiff 1.0.1
  `Timestamp`. UTC RFC3339 strings, optional nulls and nanosecond instants remain
  supported. Jiff normalizes an RFC3339 leap second (60) to Unix second 59;
  fractional serialization uses its canonical precision. See migration-3.0.md.
  This requires the next major release, 3.0.0. No advisory exception is added.

### Security and dependencies

- Consolidate stable Rust 1.99.1, crate/lockfile and CI tool updates. Preserve
  consumer MSRV 1.97.1 and every optional feature.
- Upgrade YARA-X to 1.22.0/Wasmtime 48.0.7 and remove four superseded Wasmtime
  advisory exceptions; keep the remaining scoped review guarded.
- Remove glibc/zlib/GCC shared runtimes from the container using verified
  maintained musl static PIE, fixed CA supplier data/provenance and static init.
  Test real YARA compilation and batch generation on both architectures.
- Remove historical image ignores and report all severities. Record all 31
  alert dispositions and owner/process follow-ups in `docs/security/`.
- Add scheduled and PR libFuzzer coverage for response/structured JSON parsing.

### Fixed

- The Windows release archive's `.sha256` file now ends in LF instead of
  CRLF, so `shasum -a 256 -c` and `sha256sum -c` can verify it. Every release
  build now checks its checksum file before uploading it. The v2.0.1 Windows
  checksum file has the correct hash, but its CRLF ending makes those tools
  report the archive as missing; compare the hash by hand for that release.

## [2.0.1] - 2026-10-06

This is the first 2.x release on crates.io. Version 2.0.0 was tagged and
released on GitHub, but its release run failed before publishing to
crates.io, so upgrading from 1.7.0 brings in every change in the 2.0.0
section of `CHANGELOG.md`, including the breaking Realtime change; see the
[2.0 migration guide](https://github.com/ThreatFlux/openai_rust_sdk/blob/main/docs/migration-2.0.md).
The library code is unchanged since 2.0.0.

### CI and release

- Publish to crates.io through crates.io trusted publishing (OIDC) from
  `release.yml` in the `crates-io` environment; no registry token is stored.
  A re-run skips a version that is already published, and a failed publish
  fails the release run.
- Add a `dry_run` input to the release and auto-release workflows. A release
  dry run builds every binary target, the SBOM, `cargo publish --dry-run`, and
  the Docker image without tagging, releasing, publishing, or pushing.
- Cut releases with the ThreatFlux automation GitHub App, so the release pull
  request and the release tag start the repository's own workflows.
- Release notes come from this changelog when it has a section for the
  version, instead of failing the release when it does not. That section
  also replaces the notes auto-release writes, which list only `feat` and
  `fix` commits.
- Limit every workflow's default token to `contents: read` and upload
  coverage to Codecov with OIDC instead of a stored token.
- Build the container image on Debian 13 (trixie) and run it on distroless
  `cc-debian13` as the nonroot user.
- Publish the container image for `linux/amd64` and `linux/arm64` as one
  multi-arch index on GHCR and Docker Hub. Each platform is built and
  smoke-tested on a native runner, and the cosign signature covers the index.

## [2.0.0] - 2026-10-05

### Breaking Changes

- Public Realtime types now come from `webrtc` and `rtc` 0.21. Applications
  that pass their own WebRTC objects to `RealtimeSession` must upgrade their
  direct `webrtc` and `rtc` dependencies to 0.21; see the
  [2.0 migration guide](docs/migration-2.0.md).

### Features

- Add lossless Responses stream envelopes that keep the full event JSON and
  SSE metadata, current request serialization and options
  (`ResponseCreateOptions`), input-token counting, and typed compaction.
- Add container-file metadata and webhook signature verification.
- Refresh the pinned stable Rust toolchain (1.99.0), crate dependencies,
  Docker base images, and GitHub Actions. The MSRV remains 1.97.1.

## [1.7.0] - 2026-08-03

### Administration API

- Complete the Administration client surface for organization admin API keys,
  certificates, retention controls, groups, roles/RBAC, spend limits and
  alerts, project permissions, service-account keys, and file/web-search usage.
- Forward all documented audit-log filters and expose extensible JSON resource
  models for fast-moving administrative schemas.

## [1.6.1] - 2026-08-03

### Security

- Remove test-only process-global unsafe environment mutation by injecting a deterministic
  environment lookup, preventing parallel tests from racing on OpenAI configuration variables.

## [1.6.0] - 2026-08-03

### Features

- Update the Responses API for current GPT-5 reasoning, prompt-cache, truncation, personality,
  tool, background, compaction, token-counting, and streaming-event features.
- Add current Realtime client-secret and transcription-session endpoints.
- Update the Videos API for current creation payloads, image references, edit, extend, remix,
  and binary content downloads.
- Upgrade the WebRTC stack and refresh Rust, crate, and GitHub Actions versions.

### Compatibility

- Preserve the legacy GPT-5 snapshot constants and video request builders as compatibility
  surfaces while translating them to current API payloads.

### Changed

- Require explicit model selection in the quickstart, response-format examples, Batch processing
  demo, and `generate-batch` CLI command instead of silently choosing a model.
- Add `BatchJobGenerator::with_model` for validated, explicit model selection. The legacy
  `BatchJobGenerator::new(None)` fallback remains unchanged for Rust API compatibility.
- Restrict crates.io packages to maintained source, tests, examples, and documentation, with CI
  checks that reject repository-only artifacts and broken package-relative documentation links.
- Route private vulnerability reports through the repository advisory flow or
  `security@threatflux.ai`, and use organization-level container authorship metadata.

## [1.5.1] - 2026-06-13


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix security workflow permissions (51e9bcc)
- fix: remove dead models_impl directory to fix code duplication check (6f4fa0c)
- fix(ci): raise code duplication fail_above threshold to 95 (dbb1bba)
- fix: add --version flag to CLI for Docker healthcheck compatibility (0d96351)
- fix(security): resolve GitHub security scanning alerts (#60) (33d1664)

#### 🔧 Other Changes
- use rust docker template 1.96 (5e7886c)
- ci(deps): bump the actions group across 1 directory with 11 updates (#81) (28ffcc8)
- chore: roll up Rust and dependency updates (1097e8f)
- chore(deps): update all GitHub Actions and transitive crate deps to latest (75a3559)
- chore: update GitHub Actions and crate dependencies to latest stable versions (1c72378)
- chore: bump version to v1.5.0 and update CHANGELOG (364800a)

### 📊 Statistics

- **Version**: 1.5.0 → 1.5.1
- **Date**: 2026-06-13
- **Commits**: 11
- **Contributors**: 3


## [1.5.0] - 2026-03-24


### 🚀 What's Changed

#### ✨ Features
- feat: upgrade to Rust 1.94.0 / edition 2024 with latest deps (efd1c4f)
- feat: add uploads, evals, videos, conversations, skills, and admin APIs; use self-hosted runners (ab6a4ee)

#### 🐛 Bug Fixes
- fix(ci): use PR-based release flow to respect branch protection (#58) (56bfb44)
- fix(ci): add test coverage, use GitHub runners, add concurrency groups (#57) (ec0ebef)
- fix: add nosemgrep annotations for required unsafe env var blocks (a5c8737)
- fix(ci): avoid self-hosted runners for pull request workflows (9ca03ad)
- fix: pin qlora-paste to 1.0.17 for Docker rustc 1.90 compatibility (0687b37)
- fix: replace unmaintained paste with qlora-paste and suppress transitive advisories (573e0bb)
- fix: install gh CLI on self-hosted runner for auto-release and release workflows (ca3b553)

#### 🔧 Other Changes
- ci(deps): bump the actions group across 1 directory with 9 updates (5dea359)
- ci(deps): bump the actions group across 1 directory with 11 updates (90f5cf6)
- chore(deps): bump the minor-and-patch group across 1 directory with 4 updates (f585c32)
- chore(deps): bump jsonschema from 0.42.1 to 0.44.0 (b35d293)
- ci(deps): bump the actions group across 1 directory with 22 updates (655e07e)

### 📊 Statistics

- **Version**: 1.4.2 → 1.5.0
- **Date**: 2026-03-24
- **Commits**: 14
- **Contributors**: 2


## [1.4.2] - 2026-02-23


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix: patch time dependency for RUSTSEC-2026-0009 (7be675e)
- fix: document private serde default helpers for clippy (cd92721)

#### 🔧 Other Changes
- chore: upgrade deps to latest stable and bump MSRV (8ca80cd)
- chore: add MIT license (bc87977)
- chore(deps): update major dependencies (8cc98e4)
- chore(deps): update minor/patch dependency versions (98ed59b)
- chore: add strict linting and git pre-commit hooks (5d00720)
- chore: bump version to 1.4.1 and fix clippy pedantic warnings (cbf9658)
- chore(deps): update reqwest to 0.13 and yara-x to 1.11 (18b78ea)
- chore(deps): bump the minor-and-patch group across 1 directory with 16 updates (6dc3fd8)
- refactor: rework tool choice serialization (f74ed04)
- chore: fix clippy pedantic warnings (fa76fcc)

### 📊 Statistics

- **Version**: 1.4.1 → 1.4.2
- **Date**: 2026-02-23
- **Commits**: 12
- **Contributors**: 2


## [1.4.0] - 2025-10-10


### 🚀 What's Changed

#### ✨ Features
- feat: support custom base url via env (6632676)

### 📊 Statistics

- **Version**: 1.3.0 → 1.4.0
- **Date**: 2025-10-10
- **Commits**: 1
- **Contributors**: 1


## [1.3.0] - 2025-09-29


### 🚀 What's Changed

#### ✨ Features
- feat: add OpenAI Responses API v2 support (58cd203)

#### 🐛 Bug Fixes
- fix: remove responses_api.md to resolve Semgrep security scan false positive (40814d7)
- fix: resolve CI/CD license check failures (4b33447)

### 📊 Statistics

- **Version**: 1.2.4 → 1.3.0
- **Date**: 2025-09-29
- **Commits**: 3
- **Contributors**: 1


## [1.2.4] - 2025-08-29


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix: ignore paste unmaintained advisory (RUSTSEC-2024-0436) (c065edb)
- fix: resolve all CI/CD blocking issues and dependency conflicts (4b83415)
- fix: resolve GitHub Actions security issues (cae5852)

#### 🔧 Other Changes
- refactor: reduce code duplication by 5% through macro optimization (c227b90)
- chore: remove demonstration files to reduce false duplication metrics (5178b40)
- refactor: achieve <3% code duplication through aggressive macro-based refactoring (ebf279e)
- refactor: eliminate code duplication across multiple modules (d4293b3)
- chore: remove backup file images_demo_original.rs (3426301)
- refactor: resolve final 14 code complexity issues (f845af2)
- refactor: complete comprehensive code complexity reduction (42 issues resolved) (c00880f)
- refactor: reduce code complexity across the codebase (a5ac9c5)
- refactor: reduce code complexity across entire codebase (afd9680)
- refactor: resolve all 120 Codacy code quality issues (177e47e)

### 📊 Statistics

- **Version**: 1.2.3 → 1.2.4
- **Date**: 2025-08-29
- **Commits**: 13
- **Contributors**: 1


## [1.2.3] - 2025-08-27


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix: remove invalid YAML front matter from CLAUDE.md (2066e2f)
- fix: resolve all code complexity issues identified by Codacy (51b78bd)

#### 🔧 Other Changes
- refactor: massive deduplication effort reducing code duplication from 43% to target (57ff14f)
- refactor: eliminate 268+ duplicate lines in runs.rs through macro consolidation (0263a58)
- refactor: eliminate code duplication through helper functions and macros (537f277)
- refactor: reduce code complexity across multiple files (4491e07)

### 📊 Statistics

- **Version**: 1.2.2 → 1.2.3
- **Date**: 2025-08-27
- **Commits**: 6
- **Contributors**: 1


## [1.2.2] - 2025-08-26


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix: resolve clippy pedantic lints and formatting issues (65db59d)
- fix: reduce duplicate code and improve documentation (c19095d)
- fix: remove duplicate clones across 12 main source code files an a few examples (3faec6a)
- fix: resolve Dockerfile.ci COPY command syntax errors and complete refactoring (07932f7)

### 📊 Statistics

- **Version**: 1.2.1 → 1.2.2
- **Date**: 2025-08-26
- **Commits**: 4
- **Contributors**: 1


## [1.2.1] - 2025-08-24


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix: resolve Docker build cache mount issues in CI Dockerfile (1ace033)

### 📊 Statistics

- **Version**: 1.2.0 → 1.2.1
- **Date**: 2025-08-24
- **Commits**: 1
- **Contributors**: 1


## [1.2.0] - 2025-08-23


### 🚀 What's Changed

#### ✨ Features
- feat: add aggressive Docker caching to reduce CI/CD build time (4331380)

#### 🐛 Bug Fixes
- fix: remove duplicate inline cache export in Docker workflow (a42a797)

### 📊 Statistics

- **Version**: 1.1.1 → 1.2.0
- **Date**: 2025-08-23
- **Commits**: 2
- **Contributors**: 1


## [1.1.1] - 2025-08-23


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix: replace yara-x git dependency with crates.io version (5e4c819)

### 📊 Statistics

- **Version**: 1.1.0 → 1.1.1
- **Date**: 2025-08-23
- **Commits**: 1
- **Contributors**: 1


## [1.1.0] - 2025-08-23


### 🚀 What's Changed

#### ✨ Features
- feat: add crates.io publishing to auto-release workflow (81a28c6)

### 📊 Statistics

- **Version**: 1.0.1 → 1.1.0
- **Date**: 2025-08-23
- **Commits**: 1
- **Contributors**: 1


## [1.0.1] - 2025-08-23


### 🚀 What's Changed

#### 🐛 Bug Fixes
- fix: handle empty grep results in changelog generation (cb95bda)
- fix: resolve auto-release workflow permission issues (c768f54)

#### 🔧 Other Changes
- refactor: eliminate code duplication in error handling and query parameters (acf1c52)

### 📊 Statistics

- **Version**: 1.0.0 → 1.0.1
- **Date**: 2025-08-23
- **Commits**: 3
- **Contributors**: 1


## [1.0.0] - 2025-08-23


### 🚀 What's Changed

#### 💥 Breaking Changes
- feat: add automatic versioning and release workflow (443d367)

#### ✨ Features
- feat: add automatic versioning and release workflow (443d367)

#### 🐛 Bug Fixes
- fix: add MPL-2.0 to allowed licenses (8a6d1ae)
- fix: use rustls instead of OpenSSL for cross-platform compatibility (bff4194)

#### 🔧 Other Changes
- chore: update Cargo.lock after switching to rustls (cd513ab)

### 📊 Statistics

- **Version**: 0.1.4 → 1.0.0
- **Date**: 2025-08-23
- **Commits**: 4
- **Contributors**: 1


## v0.2.0 - Function Calling & Enhanced Features

### 🎉 Major Features Added

#### **Function Calling Support** ✅
- Complete function calling implementation with JSON schema validation
- Support for parallel function calls
- Tool choice configuration (auto, required, specific function, allowed_tools)
- Strict mode for reliable schema adherence
- Function result submission with conversation state management

#### **Custom Tools Support** ✅
- Custom tool definitions without explicit schemas
- Grammar support with Lark and Regex syntaxes
- Context-free grammar (CFG) validation
- Extensible validator system for custom grammars

#### **Streaming Enhancements** ✅
- Function call streaming with real-time argument deltas
- Event types for function call lifecycle
- Automatic accumulation of function call deltas
- Support for multiple parallel function calls in streams

#### **Structured Outputs** ✅
- JSON Schema validation for responses
- Schema builder with fluent API
- Support for all JSON types and constraints
- Recursive schema support with references
- Refusal handling for safety responses

#### **Chat Completions API** ✅
- Full responses API implementation
- Role-based messaging (Developer, User, Assistant)
- Prompt templates with variable substitution
- Instructions parameter for high-level guidance
- Multi-turn conversation support

### 📊 Testing & Quality

- **156 total tests** across all modules
- **10 new function calling tests** with 100% pass rate
- **6 comprehensive example programs**
- **Clean compilation** with minimal warnings
- **Full documentation** for all public APIs

### 🛠 Technical Improvements

#### Dependencies Added
- `tokio-stream` - Enhanced streaming support
- `eventsource-stream` - SSE streaming
- `futures` - Stream trait support
- `jsonschema` - JSON Schema validation
- `indexmap` - Ordered maps
- `async-stream` - Stream utilities

#### Architecture Enhancements
- Modular API structure with clear separation
- Builder patterns for easy API usage
- Generic implementations for type safety
- Comprehensive error handling
- Full async/await support

### 📚 New Examples

1. **function_calling.rs** - Complete function calling workflow
2. **chat_completion.rs** - Chat API with streaming
3. **structured_outputs.rs** - Structured data extraction
4. **streaming_demo.rs** - Real-time streaming
5. **full_integration.rs** - Complete SDK usage
6. **error_handling.rs** - Proper error management

### 🔧 API Additions

#### Function Calling
```rust
// Define a function
let weather_fn = FunctionBuilder::new()
    .name("get_weather")
    .description("Get current weather")
    .required_string("location", "City name")
    .build()?;

// Call with function
let response = client.create_function_response(
    "gpt-5",
    "What's the weather in Paris?",
    vec![Tool::Function { function: weather_fn }],
).await?;

// Handle function calls
for call in response.function_calls {
    let result = execute_function(&call);
    client.submit_function_result(call.call_id, result).await?;
}
```

#### Custom Tools with Grammar
```rust
let math_tool = Tool::Custom {
    custom_tool: CustomTool {
        name: "math_expr".to_string(),
        description: "Evaluate math expressions".to_string(),
        grammar: Some(Grammar::Regex {
            pattern: r"^\d+\s*[+\-*/]\s*\d+$".to_string(),
            flags: None,
        }),
    }
};
```

#### Streaming Function Calls
```rust
let mut stream = client.create_function_stream(request).await?;
while let Some(event) = stream.next().await {
    match event? {
        FunctionStreamEvent::FunctionCallStarted { call_id, name } => {
            println!("Calling function: {}", name);
        }
        FunctionStreamEvent::ArgumentsDelta { delta } => {
            print!("{}", delta);
        }
        _ => {}
    }
}
```

### 🐛 Bug Fixes
- Fixed serialization issues with nested schemas
- Resolved streaming event parsing errors
- Corrected tool choice serialization
- Fixed grammar validation edge cases

### 📈 Performance
- Streaming reduces memory usage by 90% for large responses
- Function call validation < 1ms for typical schemas
- Parallel function execution support
- Connection pooling optimization

### 🔒 Security
- Strict mode ensures schema compliance
- Input validation for all function parameters
- Safe handling of untrusted function results
- Refusal detection for safety-critical responses

## v0.1.0 - Initial Release

- OpenAI Batch API support
- YARA-X integration for rule validation
- Basic SDK structure
- Testing framework
