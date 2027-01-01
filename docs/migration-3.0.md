# Migrating to OpenAI SDK 3.0

Version 3.0 replaces the unmaintained chrono crate with Jiff. Public
Realtime session, statistics, audio-buffer and voice-detection timestamps, plus
`RealtimeSession::started_at`, use the SDK's re-exported `Timestamp` type.
Use `openai_rust_sdk::Timestamp::now()` or `Timestamp::from_second(seconds)`
instead of chrono's UTC constructors. The latter returns a Result with a range
check.

JSON timestamps remain UTC RFC3339 strings. Numeric Unix timestamps in OpenAI
request/response models remain numeric. Jiff preserves ordinary offset instants
and nanoseconds, serializes optional timestamps as null, and rejects missing
timezones and invalid dates. Its string formatter uses canonical fractional
precision, which can differ in trailing zeros from chrono's serializer.

Unix timestamps cannot distinguish a leap-second instant. Jiff accepts an
RFC3339 second 60 and normalizes it to second 59, retaining fractional digits.
Do not depend on preserving the lexical second 60 across a round trip.

Connection durations still return signed whole seconds. Jiff's signed duration
method replaces chrono's `num_seconds` conversion; the public return type remains
`Option<i64>`.

The optional `yara` feature is unchanged and keeps every default YARA-X runtime
module.
