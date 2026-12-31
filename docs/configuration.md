# Configuration and operational behavior

This document describes how the client behaves in this repository's source. It is
intentionally explicit about limitations that matter in production. For endpoint
availability, see [OpenAI API coverage](api-coverage.md).

## Environment-based setup

The crate-level `from_env()` function reads exactly two variables:

| Variable | Required | Behavior |
| --- | --- | --- |
| `OPENAI_API_KEY` | Yes | Bearer credential; missing or blank is an error. |
| `OPENAI_BASE_URL` | No | Defaults to `https://api.openai.com`. |

When `OPENAI_BASE_URL` is present, its value is trimmed and passed to the
client. A blank or non-Unicode value returns an invalid-request error.

```rust
use openai_rust_sdk::from_env;

fn main() -> openai_rust_sdk::Result<()> {
    let client = from_env()?;
    let _ = client;
    Ok(())
}
```

The SDK does **not** load `.env` files. Load one in your application before
calling `from_env()` if that is part of your configuration strategy.

`OPENAI_MODEL`, `OPENAI_ORGANIZATION`, and `OPENAI_PROJECT` are not read by the
SDK. Some examples, such as `quickstart`, read `OPENAI_MODEL` themselves; others
name a model in their source. That is application behavior rather than client
configuration; production applications should make their own explicit
model-selection policy.

`from_env_with_base_url(url)` reads `OPENAI_API_KEY` and uses the URL argument;
it does not consult `OPENAI_BASE_URL`. `OpenAIClient::from_env()` does not exist:
import and call the crate-level function as shown above.

## Explicit setup

```rust
use openai_rust_sdk::OpenAIClient;

fn main() -> openai_rust_sdk::Result<()> {
    let client = OpenAIClient::new("replace-with-a-secret-from-your-key-store")?;

    let proxy_client = OpenAIClient::with_base_url(
        "replace-with-a-secret-from-your-key-store",
        "https://openai-proxy.example.com",
    )?;
    let _ = (client, proxy_client);
    Ok(())
}
```

`OpenAIClient` configures its Responses, compatibility streaming, and function
calling clients. Other API types, such as `FilesApi` or `AdminApi`, are
standalone clients. Construct them with their own API key and base URL, or share one
configured `HttpClient` through `from_http_client`:

```rust
use openai_rust_sdk::api::base::{HttpClient, RetryPolicy};
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::{AdminApi, ConversationsApi};
use std::time::Duration;

fn main() -> openai_rust_sdk::Result<()> {
    let http = HttpClient::builder("replace-with-a-secret-from-your-key-store")
        .organization("org_123")
        .project("proj_456")
        .timeout(Duration::from_secs(60))
        .retry(RetryPolicy::with_max_retries(2))
        .build()?;
    let conversations = ConversationsApi::from_http_client(http.clone());
    let admin = AdminApi::from_http_client(http);
    let _ = (conversations, admin);
    Ok(())
}
```

`http_client(client)` on the builder takes a `reqwest::Client` of your own, for
example with a proxy or a client certificate. Build it with `http1_only()` if you
also open WebSockets with it. `token_provider(..)` supplies a fresh bearer token
for every attempt, for credentials that expire.

## Custom base URLs

The base URL is concatenated directly with endpoint paths such as
`/v1/responses`; it is not normalized or joined as a structured URL.

Use an origin or proxy root:

```text
https://openai-proxy.example.com
```

Do **not** include `/v1`:

```text
https://openai-proxy.example.com/v1   # produces .../v1/v1/responses
```

Avoid a trailing slash:

```text
https://openai-proxy.example.com/     # produces ...//v1/responses
```

The SDK does not enforce HTTPS or validate a custom URL during construction;
an invalid value can fail only when a request is built or sent.

### Credential-forwarding warning

Every high-level request sends the supplied credential to the configured host
as `Authorization: Bearer ...`. Setting `OPENAI_BASE_URL` or calling
`with_base_url` therefore gives that host access to the credential. Use only a
proxy or OpenAI-compatible endpoint you trust, and prefer a narrowly scoped
credential intended for that service. Never point a client holding a
production OpenAI key at an untrusted diagnostic endpoint.

## Authentication and headers

Normal JSON requests include bearer authorization and
`Content-Type: application/json`. Multipart requests let `reqwest` generate the
multipart content type. Legacy Assistants requests also add
`OpenAI-Beta: assistants=v2`.

OpenAI's Administration endpoints require an admin API key, except
`project_webhook_endpoints`, `retrieve_safety_case` and `retrieve_safety_alert`,
which take a project API key and so need a client of their own. `AdminApi` accepts an
arbitrary non-empty bearer credential but does not verify what kind of key it is
before sending a request.

The Administration client has a typed method for every documented operation:

```rust,no_run
use openai_rust_sdk::api::common::ApiClientConstructors;
use openai_rust_sdk::models::admin::CreateAdminApiKeyRequest;
use openai_rust_sdk::AdminApi;

# async fn example() -> openai_rust_sdk::Result<()> {
let admin = AdminApi::new(std::env::var("OPENAI_ADMIN_KEY").unwrap())?;
let key = admin.create_admin_api_key(&CreateAdminApiKeyRequest {
    name: "automation".into(),
    expires_in_seconds: Some(30 * 24 * 60 * 60),
}).await?;
println!("created {}", key.id);
# Ok(())
# }
```

`HttpClient::builder` sets `OpenAI-Organization`, `OpenAI-Project` and any other
header for every request of a client. `HttpClient::request` sends a single request
to any path with its own headers, query and body, and is the way to reach an
endpoint that has no typed method yet.

## Retries and rate limits

Requests are sent once by default. With a `RetryPolicy`, the client sends a request
again after a connection failure, a timeout, or the statuses 408, 409, 429 and 5xx,
unless the server answers `x-should-retry: false`. It waits as long as `Retry-After`
asks, up to a limit, and otherwise backs off with jitter.

A request that timed out may still have reached OpenAI, so a retry can repeat its
effect or its cost. `ApiRequest::without_retries` switches retries off for one
request. The SDK does so when it starts a Realtime call or a Live session over HTTP,
when it places or transfers a phone call, when it creates a batch or an automation, and
for the Agents API calls that start new work without an idempotency key. File uploads
are always sent once, because their body can't be replayed.

OpenAI's [rate-limit guidance](https://developers.openai.com/api/docs/guides/rate-limits)
should drive the policy. `HttpClient::request` returns an `ApiResponse` with the
`x-ratelimit-*` headers for adaptive throttling. The typed clients return only the
decoded body.

`BatchApi` and `VectorStoresApi` include polling helpers.
Polling is not request retry: a failed poll still returns an error, and callers
must choose suitable intervals and overall deadlines.

## Timeouts

The shared `HttpClient` has no timeout by default. `HttpClient::builder(..).timeout(..)`
limits each attempt. For a streamed reply the limit covers the wait until the reply
starts, not the stream itself. When it runs out, the call returns
`OpenAIError::Timeout`.

`FunctionsApi` is an exception: it sets a two-minute timeout unless you give it your
own `HttpClient`.

For a streaming response, apply an idle or overall deadline while consuming
the stream as well as while creating it. Dropping a local stream stops local
consumption; it is not a substitute for calling the Responses cancel endpoint
for a background response.

## Request IDs and diagnostics

OpenAI recommends logging `x-request-id` for production troubleshooting.
`ApiResponse::request_id()` returns it for calls through `HttpClient::request`. The
typed clients return only the decoded body, and the SDK does not generate
`X-Client-Request-Id`.

If request correlation is a requirement for typed clients, use a trusted reverse
proxy that injects and logs a client request ID. Do not put
secrets or personal data in request IDs. See OpenAI's
[request debugging guidance](https://developers.openai.com/api/reference/overview#debugging-requests).

## Errors

Public operations return `openai_rust_sdk::Result<T>`, whose error type is
`OpenAIError`. Important variants include:

- `Request` for a retained `reqwest::Error`.
- `Json` and `ParseError` for serialization or response-decoding failures. `ParseError` is
  also for a reply that the SDK can't use, such as one without choices or text, or with
  tool calls that can't be answered. If JSON doesn't fit, the error says what kind of
  problem it is, such as `invalid type`, with the line and column unless the JSON was parsed
  before. It has the name of a missing field where that certainly comes from the type, and
  repeats nothing of the reply. `HttpClient::get_text` returns the text of one.
- `Api { status_code, message }` when a standard OpenAI error envelope is
  decoded.
- `ApiError { status, message }` when a code path preserves an HTTP status and
  raw error text.
- `Authentication` and `InvalidRequest` for local validation/configuration
  failures.
- `Streaming` for SSE transport/parser failures.
- `Timeout` for the client's timeout and for SDK deadlines such as polling helpers.

Error mapping is not yet uniform across modules. Match both `Api` and
`ApiError` when status-specific behavior matters, retain the full error for
logs, and redact credentials and sensitive response content. The SDK does not
currently expose structured API error `type`, `param`, and `code` fields after
conversion. Consult OpenAI's [error-code guide](https://developers.openai.com/api/docs/guides/error-codes)
for the service-side meaning of a failure.

## Streaming behavior

Two similarly named paths target different APIs:

- `OpenAIClient::stream_response_v2` uses `/v1/responses` and returns typed
  Responses SSE events. Prefer this for new integrations.
- `OpenAIClient::create_response_stream` and `StreamingApi` use
  `/v1/chat/completions` compatibility types. Function streams of GPT-5.4 and
  later, GPT-6, and models that have only the Responses API, such as `o3-pro` and
  `gpt-5.3-codex`, go through `/v1/responses`.

Responses streaming has a type for every documented event and maps an unrecognized
type to `ResponseStreamEvent::Unknown`; the unknown event payload is not
retained by that compatibility stream. Use
`ResponsesApiV2::stream_response_envelopes` to retain full JSON, sequence numbers,
and SSE metadata for current and future events. The SDK doesn't reconnect by itself.
`resume_response_stream` continues the stream of a background response after a
sequence number.
Every yielded item is a `Result`, so handle errors inside the consumption loop
rather than only when opening the stream.

## Runtime and TLS

- The SDK is asynchronous and built around Tokio. A Tokio runtime must be
  active while calling async APIs; `#[tokio::main]` is sufficient for a binary.
- REST and SSE use `reqwest` with default features disabled and the `rustls`
  feature enabled. They do not depend on a system OpenSSL installation.
- WebSockets reuse the HTTP client's connection settings and need HTTP/1.1.
- Realtime/WebRTC dependencies are unconditional crate dependencies. The WebRTC
  stack has no Opus codec, so audio uses G.711 unless you supply Opus frames.
- WebAssembly support is not documented or tested; assume a native target
  unless your own build and runtime tests prove otherwise.

## Release source

The crate declares `rust-version = 1.97.1`. Major versions have migration guides:
[2.0](migration-2.0.md), [3.0](migration-3.0.md), and [4.0](migration-4.0.md).
Development and CI use the pinned **1.101.0** toolchain; the separate MSRV check
uses **1.97.1** with all features.
After publication, the release tag, packaged crate, and matching docs.rs page
should describe the same source.

The default branch can advance after a release. Let `cargo add openai_rust_sdk` select
the published version, inspect the resolved version in `Cargo.lock`, and use the
matching docs.rs page. If you intentionally depend on Git, pin a reviewed
commit SHA instead of a moving branch.

The repository's `rust-toolchain.toml` and `Cargo.toml` are authoritative for a
source build. The selected crate release's manifest is authoritative for a
registry dependency.

## Optional YARA-X dependency security review

The locked all-feature graph uses YARA-X **1.25.0**, Wasmtime **48.0.12**,
RSA **0.10.0**, and Postcard **1.2.0**. No advisory is ignored in
`.cargo/audit.toml` or `deny.toml`. See the
[published YARA-X manifest](https://docs.rs/crate/yara-x/1.25.0/source/Cargo.toml).

The resolved Wasmtime feature union is limited to core compilation/runtime and
support features; it contains neither component-model feature.

`make audit`, `make deny`, and both hosted security jobs first run
`python3 scripts/check_yara_security.py`. The guard rejects changed reviewed
versions, non-registry replacements, changed YARA-X or Wasmtime features,
YARA-X exposure in ordinary SDK or fuzz builds, WASI/cap-std packages,
additional callers of the reviewed dependencies, a return of Bincode,
changes to the empty advisory exception policies, and direct SDK exposure of the
excluded Wasmtime or compiled-rule APIs. New advisory IDs still fail the normal
security checks. Hosted CI runs the optional validator's synthetic valid,
invalid, and scan cases. The Security Audit job retains policy-filtered and
unfiltered reports for both root and fuzz lockfiles.

The ThreatFlux SDK security maintainers own review of future changes to the
YARA-X feature graph and APIs. A downstream application that combines features
must assess its own resolved graph.

Cargo unifies features across dependencies. A downstream application that adds
Wasmtime component APIs, WASI, or new YARA-X entry points must perform its own
applicability review. The YARA-X feature remains optional and is
unnecessary for ordinary OpenAI SDK use.

The optional `yara` feature enables RSA's `pkcs1v15` feature, because RSA 0.10
makes the public-signature scheme that YARA-X uses opt-in. The SDK exposes no
RSA operations.
