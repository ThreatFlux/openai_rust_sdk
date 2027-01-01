//! Shutdown dates that OpenAI announced, for replies that don't carry one

/// Dates and the models that shut down on them, from OpenAI's deprecations page
/// (<https://developers.openai.com/api/docs/deprecations>) as read on 2026-12-29.
/// A model ID also covers its dated snapshots that aren't listed themselves.
const SHUTDOWNS: &[(&str, &[&str])] = &[
    (
        "2025-10-10",
        &[
            "gpt-4o-realtime-preview-2024-10-01",
            "gpt-4o-audio-preview-2024-10-01",
        ],
    ),
    (
        "2025-10-27",
        &[
            "text-moderation-007",
            "text-moderation-stable",
            "text-moderation-latest",
            "o1-mini",
        ],
    ),
    ("2026-02-12", &["codex-mini-latest"]),
    ("2026-02-17", &["chatgpt-4o-latest"]),
    (
        "2026-03-26",
        &["gpt-4-0314", "gpt-4-0125-preview", "gpt-4-turbo-preview"],
    ),
    (
        "2026-05-07",
        &[
            "gpt-4o-realtime-preview",
            "gpt-4o-mini-realtime-preview",
            "gpt-4o-audio-preview",
            "gpt-4o-mini-audio-preview",
        ],
    ),
    ("2026-05-12", &["dall-e-2", "dall-e-3"]),
    (
        "2026-07-23",
        &[
            "computer-use-preview",
            "gpt-4o-search-preview",
            "gpt-4o-mini-search-preview",
            "gpt-5-chat-latest",
            "gpt-5-codex",
            "gpt-5.1-chat-latest",
            "gpt-5.1-codex",
            "gpt-5.1-codex-max",
            "gpt-5.1-codex-mini",
            "gpt-5.2-codex",
            "gpt-audio-mini-2025-10-06",
            "gpt-realtime-mini-2025-10-06",
            "o3-deep-research",
            "o4-mini-deep-research",
        ],
    ),
    (
        "2026-08-10",
        &["gpt-5.2-chat-latest", "gpt-5.3-chat-latest"],
    ),
    ("2026-09-24", &["sora-2", "sora-2-pro"]),
    (
        "2026-09-28",
        &[
            "gpt-3.5-turbo-instruct",
            "gpt-3.5-turbo-1106",
            "babbage-002",
            "davinci-002",
        ],
    ),
    ("2026-10-01", &["gpt-5.4-cyber"]),
    (
        "2026-10-23",
        &[
            "gpt-3.5-turbo",
            "gpt-3.5-turbo-0125",
            "gpt-4",
            "gpt-4-0613",
            "gpt-4-1106-preview",
            "gpt-4-turbo",
            "gpt-4.1-nano",
            "gpt-4o-2024-05-13",
            "gpt-image-1",
            "o1",
            "o1-pro",
            "o3-mini",
            "o4-mini",
        ],
    ),
    (
        "2026-12-01",
        &["gpt-image-1-mini", "gpt-image-1.5", "chatgpt-image-latest"],
    ),
    (
        "2026-12-11",
        &[
            "gpt-5",
            "gpt-5-mini",
            "gpt-5-nano",
            "gpt-5-pro",
            "o3",
            "o3-pro",
        ],
    ),
    ("2027-01-06", &["tts-1", "tts-1-hd", "gpt-4o-mini-tts"]),
    (
        "2027-01-14",
        &["gpt-4o", "gpt-4o-mini", "gpt-4.1", "gpt-4.1-mini"],
    ),
    (
        "2027-01-20",
        &[
            "gpt-realtime",
            "gpt-realtime-mini",
            "gpt-audio",
            "gpt-audio-mini",
            "gpt-4o-mini-transcribe-2025-03-20",
        ],
    ),
    ("2027-02-01", &["gpt-5.5-cyber-preview"]),
    ("2027-02-10", &["gpt-image-2"]),
    (
        "2027-02-26",
        &[
            "whisper-1",
            "gpt-4o-transcribe",
            "gpt-4o-mini-transcribe",
            "gpt-4o-transcribe-diarize",
        ],
    ),
    ("2027-04-01", &["gpt-5.1", "gpt-5.3-codex", "gpt-5.4-nano"]),
    ("2027-06-01", &["gpt-realtime-2", "gpt-live-1"]),
];

/// Models that shut down before OpenAI's API reported dates
const LONG_GONE: &[&str] = &[
    "text-davinci-003",
    "text-davinci-002",
    "text-curie-001",
    "text-babbage-001",
    "text-ada-001",
    "davinci",
    "curie",
    "babbage",
    "ada",
    "gpt-3.5-turbo-0301",
    "gpt-4-0314",
];

/// The announced shutdown date of a model, as `YYYY-MM-DD`
pub(super) fn known_shutdown_date(model_id: &str) -> Option<&'static str> {
    let date_of = |wanted: &str| {
        SHUTDOWNS
            .iter()
            .find(|(_, ids)| ids.contains(&wanted))
            .map(|(date, _)| *date)
    };
    date_of(model_id).or_else(|| date_of(without_snapshot_date(model_id)))
}

/// Whether a model shut down long ago
pub(super) fn is_long_gone(model_id: &str) -> bool {
    LONG_GONE.contains(&model_id)
}

/// Remove a trailing `-YYYY-MM-DD`
#[must_use]
pub fn without_snapshot_date(model_id: &str) -> &str {
    const LENGTH: usize = "-2026-12-29".len();
    let Some((base, suffix)) = model_id
        .len()
        .checked_sub(LENGTH)
        .and_then(|at| model_id.split_at_checked(at))
    else {
        return model_id;
    };
    let is_date = suffix.bytes().enumerate().all(|(at, byte)| {
        if matches!(at, 0 | 5 | 8) {
            byte == b'-'
        } else {
            byte.is_ascii_digit()
        }
    });
    if is_date { base } else { model_id }
}
