# OpenAI Rust SDK

[![Crates.io](https://img.shields.io/crates/v/openai_rust_sdk.svg)](https://crates.io/crates/openai_rust_sdk)
[![Documentation](https://docs.rs/openai_rust_sdk/badge.svg)](https://docs.rs/openai_rust_sdk)
[![CI](https://github.com/ThreatFlux/openai_rust_sdk/actions/workflows/ci.yml/badge.svg)](https://github.com/ThreatFlux/openai_rust_sdk/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.97.1-blue.svg)](https://github.com/ThreatFlux/openai_rust_sdk/blob/main/Cargo.toml)
[![License](https://img.shields.io/crates/l/openai_rust_sdk.svg)](LICENSE)

An unofficial, async, type-safe Rust client for the OpenAI API, with first-class support for
Responses, typed streaming, modern tools, and a broad platform surface.

> [!NOTE]
> This is a community-maintained project. It is not affiliated with, endorsed by, or maintained
> by OpenAI.

[API documentation](https://docs.rs/openai_rust_sdk) · [Examples](examples/) ·
[API coverage](docs/api-coverage.md) · [Configuration](docs/configuration.md) ·
[Changelog](CHANGELOG.md) · [Security](SECURITY.md)

## Table of contents

- [Why this SDK?](#why-this-sdk)
- [Quick start](#quick-start)
- [API coverage](#api-coverage)
- [Common examples](#common-examples)
- [Cargo features](#cargo-features)
- [Configuration and reliability](#configuration-and-reliability)
- [Development](#development)
- [Support and security](#support-and-security)
- [License](#license)

## Why this SDK?

- **Responses first:** create, stream, resume, cancel, compact, and count tokens over HTTP, or
  create and steer responses over a WebSocket, with strongly typed requests and events.
- **Modern tools:** function calling, web and file search, MCP, image generation, computer use,
  shell, apply-patch, and custom tools.
- **Voice:** Realtime and Live sessions, phone calls, transcription, and text to speech.
- **Broad API surface:** agents, conversations, decisions, Batch, files, uploads, vector stores,
  images, moderation, and administration APIs.

The OpenAI API changes quickly. See the dated [coverage matrix](docs/api-coverage.md) for exact
support and known gaps instead of relying on an “all APIs” claim.

> [!WARNING]
> OpenAI shut down the Assistants API on **August 26, 2026**, and every `/v1/audio/speech` model
> stops on **January 6, 2027**. Use the
> [Responses API](https://developers.openai.com/api/docs/guides/migrate-to-responses) and
> [`RealtimeSpeech`](examples/realtime_speech.rs) instead. Upgrading from 3.x? See the
> [migration guide](docs/migration-4.0.md).

## Quick start

### Requirements

- Rust **1.97.1** or newer (the minimum supported Rust version, or MSRV)
- An [OpenAI API key](https://platform.openai.com/api-keys) for live requests
- Tokio with its macros and multithreaded runtime enabled

Install the latest published release:

```bash
cargo add openai_rust_sdk
cargo add tokio --features macros,rt-multi-thread
```

The example below needs version **4.0.0** or newer. If `cargo add` selects 3.0.5, follow the
[quick start of 3.0.5](https://github.com/ThreatFlux/openai_rust_sdk/blob/v3.0.5/README.md#quick-start)
instead, or use the unreleased `main`, which this README describes and which can be ahead of the
crates.io release:

```bash
cargo add openai_rust_sdk --git https://github.com/ThreatFlux/openai_rust_sdk.git
cargo add tokio --features macros,rt-multi-thread
```

Set your credentials and choose a model explicitly. `OPENAI_MODEL` is required by this example;
[`gpt-6-luna`](https://developers.openai.com/api/docs/models/gpt-6-luna) is one
option for cost-sensitive, high-volume workloads:

```bash
export OPENAI_API_KEY="your_api_key_here"
export OPENAI_MODEL="gpt-6-luna"
```

PowerShell users can set `$Env:OPENAI_API_KEY = "your_api_key_here"` and
`$Env:OPENAI_MODEL = "gpt-6-luna"`.

Create `src/main.rs`:

<!-- BEGIN QUICKSTART -->
```rust
use openai_rust_sdk::{from_env, models::CreateResponseRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = from_env()?;
    let model = std::env::var("OPENAI_MODEL")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .ok_or("OPENAI_MODEL must be set to a non-empty model ID")?;

    let request = CreateResponseRequest::new_text(
        model,
        "Explain Rust's ownership model in one concise sentence.",
    );
    let response = client.create_response_v2(&request).await?;

    let text = response.output_text();
    println!("{text}");
    if let Some(refusal) = response.refusal() {
        return Err(format!("the model refused: {refusal}").into());
    }
    if response.is_completed() && response.has_partial_message() {
        return Err("the answer was cut off".into());
    }
    if !response.is_completed() {
        let reason = response.incomplete_reason();
        let reason = reason.map(|reason| reason.as_str().to_owned());
        let error = response.error.and_then(|error| error.message);
        let reason = reason.or(error);
        let reason = reason.as_deref().unwrap_or("no reason given");
        return Err(format!("the answer is {:?}: {reason}", response.status).into());
    }
    if text.trim().is_empty() {
        return Err("the answer has no text".into());
    }
    Ok(())
}
```
<!-- END QUICKSTART -->

Run it:

```bash
cargo run
```

The complete source is kept in [`examples/quickstart.rs`](examples/quickstart.rs) and compiled by
documentation CI.

## API coverage

This table is a summary, not a completeness claim. “Partial” means the crate supports useful
operations but does not yet mirror every endpoint or event in the current OpenAI API.

| Area | Status | Start here |
| --- | --- | --- |
| Responses and Conversations | Supported | [Quick start](examples/quickstart.rs), [Responses example](examples/responses_api.rs) |
| Typed streaming and tools | Supported | [Streaming](examples/responses_api.rs), [MCP](examples/responses_mcp_tool.rs), [response formats](examples/response_format_demo.rs) |
| Realtime and text to speech | Supported, with [limits over WebRTC](docs/api-coverage.md) | [Speech](examples/realtime_speech.rs), [WebRTC](examples/realtime_audio_demo.rs) |
| Live | Supported | [Live example](examples/live_demo.rs) |
| Agents, vaults, and ChatKit (beta) | Supported | [API coverage](docs/api-coverage.md) |
| Decisions and content provenance | Supported | [API coverage](docs/api-coverage.md) |
| Batch, Files, Uploads, and Vector Stores | Supported | [Batch](examples/batch_list_jobs.rs), [Files](examples/files_demo.rs), [Vector Stores](examples/vector_stores_demo.rs) |
| Audio and Images | Supported | [Audio](examples/audio_demo.rs), [Images](examples/images_demo.rs) |
| Containers, Skills, and Webhooks | Supported | [Code interpreter](examples/code_interpreter_demo.rs), [webhook verification](examples/webhook_verification.rs) |
| Administration | Supported | [API coverage](docs/api-coverage.md) |
| Assistants, Threads, and Runs | Closed by OpenAI | [Migrate to Responses](https://developers.openai.com/api/docs/guides/migrate-to-responses) |
| Videos, Evals, and self-serve fine-tuning | Closed by OpenAI | [Dates and alternatives](docs/api-coverage.md) |

See [API coverage](docs/api-coverage.md) for endpoint-level notes, lifecycle information, and
known gaps. [GPT-5 and GPT-6 helpers](docs/gpt5-helpers.md) describes the `GPT5Api` convenience
client and the model constants.

## Common examples

| Goal | Example | Command |
| --- | --- | --- |
| Make a Responses request | [`quickstart.rs`](examples/quickstart.rs) | `cargo run --example quickstart` |
| Stream typed Responses events | [`responses_api.rs`](examples/responses_api.rs) | `cargo run --example responses_api` |
| Turn text into speech | [`realtime_speech.rs`](examples/realtime_speech.rs) | `cargo run --example realtime_speech` |
| Use a remote MCP tool | [`responses_mcp_tool.rs`](examples/responses_mcp_tool.rs) | `cargo run --example responses_mcp_tool` |
| Build and validate structured-output schemas | [`response_format_demo.rs`](examples/response_format_demo.rs) | `cargo run --example response_format_demo` |
| List and inspect Batch jobs | [`batch_list_jobs.rs`](examples/batch_list_jobs.rs) | `cargo run --example batch_list_jobs` |
| Manage API files | [`files_demo.rs`](examples/files_demo.rs) | `cargo run --example files_demo` |

Examples that make network requests require `OPENAI_API_KEY`. The `quickstart` and
`response_format_demo` examples need both that key and `OPENAI_MODEL`, and `responses_mcp_tool` needs an MCP
server at `MCP_SERVER_URL` (default `http://localhost:8989`). Some examples exercise partial or
legacy APIs; read their source and the [coverage matrix](docs/api-coverage.md) before using them in
production.

## Cargo features

Optional features are disabled by default.

| Feature | What it enables |
| --- | --- |
| `default` | OpenAI API client and the core SDK surface |
| `testing` | Reserved compatibility feature; currently adds no dependencies |
| `yara` | Local YARA-X validation and CLI tooling for the optional Batch API example |
| `full` | All optional capabilities; currently enables `testing` and `yara` |

The `yara` feature supports a security-oriented
[Batch API example](docs/examples/batch-yara-x.md); it is not required for normal SDK use.

## Configuration and reliability

- `openai_rust_sdk::from_env()` requires `OPENAI_API_KEY`.
- `OPENAI_BASE_URL` is optional and must be an API origin such as
  `https://proxy.example.com`—do not append `/v1` or a trailing slash.
- The bearer API key is sent to the configured base URL. Only use endpoints you trust.
- The shared HTTP client has no retries or timeouts by default. `HttpClient::builder` turns them on,
  and also sets organization and project headers or your own `reqwest::Client`. `FunctionsApi` has a
  two-minute timeout unless you give it your own client.
- OpenAI-compatible endpoints vary; a custom base URL does not guarantee support for every model,
  request field, stream event, or platform API.

See [Configuration and reliability](docs/configuration.md) for authentication, custom endpoints,
streaming behavior, errors, runtime/TLS details, and production considerations.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo doc --all-features --no-deps
python3 scripts/check_docs.py
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the development workflow and release process.

## Support and security

- Use [GitHub Issues](https://github.com/ThreatFlux/openai_rust_sdk/issues) for reproducible bugs
  and feature requests.
- Follow [SECURITY.md](SECURITY.md) to report vulnerabilities privately; do not open a public
  security issue.
- OpenAI account, billing, model-access, or service-status questions belong with
  [OpenAI Support](https://help.openai.com/).

## License

Licensed under the [MIT License](LICENSE).

## Acknowledgments

Created and maintained by Wyatt Roersma with development assistance from Claude Code. See the
repository history for the complete contributor record.
