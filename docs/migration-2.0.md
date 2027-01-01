# Migration to SDK 2.0

Version **2.0.0** is a major release because the stable `webrtc` and `rtc`
upgrades change types exposed by the SDK's public Realtime API. The MSRV remains
**1.97.1**. Version 2.0.0 never reached crates.io; 2.0.1 is the first published
2.x release.

Version 4.0 replaces the Realtime types again and removes `RealtimeSession::new`
and its `set_*` and `handle_*` methods. If you upgrade straight to 4.x, follow
the [4.0 migration guide](migration-4.0.md) for Realtime. It also makes
`ContainerFile` the same type as `ContainerFileMetadata`. The file methods of
`ContainersApi` stay. Its update, code execution and keep-alive methods still
compile but are deprecated.

## Align direct WebRTC dependencies

If your application passes its own WebRTC objects to `RealtimeSession`, update
its direct dependencies together:

```toml
[dependencies]
webrtc = "0.21.0"
rtc = "0.21.0"
```

An object from `webrtc` 0.20 cannot satisfy a trait or parameter from 0.21, even
when its name is unchanged. This affects the peer connection passed to
`RealtimeSession::new` and returned by `peer_connection`, `set_data_channel`,
`set_audio_track`, `handle_data_channel_message`, `handle_incoming_track`, and
`RealtimeAudioConfig::ice_servers`. Remove conflicting 0.20 dependencies or
update the application layer that owns those objects. Inspect `cargo tree -d`
and compile the application after upgrading; do not cast between versions.

`rtc::media::Sample` now takes a clock instant instead of using `Default`:

```rust
use rtc::media::Sample;
use std::time::{Duration, Instant};

let sample = Sample {
    data: vec![0_u8; 960].into(),
    duration: Duration::from_millis(20),
    ..Sample::new(Instant::now())
};
```

`TrackLocalStaticSample::new` likewise takes `Instant::now()` before the track
argument. The Realtime transport of 2.x and 3.x is a prototype that doesn't
connect to OpenAI. Version 4.0 replaces it.

## Adopt the current Responses methods

Existing request struct literals and matches over `ResponseStreamEvent` remain
available. For full event JSON and SSE metadata, use
`client.responses_v2().stream_response_envelopes(&request)` instead of the
compatibility enum stream. Handle each yielded `Result` and retain `payload`
when an event is unfamiliar; the old `Unknown` variant still loses its payload.

`ResponseCreateOptions` is a separate argument to
`create_response_with_options` or `stream_response_envelopes_with_options`.
It adds automatic context compaction and prompt-cache retention without adding
required fields to `CreateResponseRequest`. Model support is validated by the
server. Input counting projects only supported prompt fields and rejects
unsupported prompt-template expansion or non-text instructions locally.

Use `compact_context` with `CompactResponseRequest` for typed compaction.
Replay all returned output items, including opaque compaction items. The
existing `compact_response` convenience signature remains available. The
[current Responses example](../examples/responses_current.rs) demonstrates the
new APIs; running it makes live API calls.

Responses requests now emit the current `text.format`, image, tool and
tool-choice wire shapes. Applications using a custom compatibility server
should verify it accepts these corrected shapes. Separate regex flags are
rejected because the current custom-tool schema cannot represent them.

## Read current container-file metadata

Use `ContainersApi::retrieve_file` and `list_files_with_params` with the new
metadata and page types. The legacy container-file DTO and helpers retain
their historical shapes; their presence is not evidence that all legacy
container helper endpoints are supported by OpenAI.

## Authenticate webhooks before parsing

Use `WebhookVerifier` with the webhook signing secret, exact raw body bytes,
and the three webhook headers. `unwrap` authenticates before parsing;
deserializing `WebhookEvent` directly does not authenticate a delivery.
The [verification example](../examples/webhook_verification.rs) reads the
signing secret and headers from environment variables and the body from stdin.
It does not call the OpenAI API. Deduplicate deliveries and process resource
events in the application; resource-specific payloads remain JSON objects.

For implemented surfaces and known gaps, see the
[coverage matrix](api-coverage.md).
The optional YARA-X feature and its resolved dependency checks are described in
[configuration](configuration.md#optional-yara-x-dependency-security-review).
