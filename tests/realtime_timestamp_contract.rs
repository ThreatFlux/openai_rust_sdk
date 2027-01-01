//! Fixtures for the maintained timestamp migration.
//!
//! No Realtime reply carries RFC 3339 dates any more, so a fixture of its own stands for the
//! types of callers that use the re-exported `Timestamp`.

use openai_rust_sdk::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
struct Fixture {
    created_at: Timestamp,
    expires_at: Timestamp,
}

fn response(at: Timestamp) -> Fixture {
    Fixture {
        expires_at: at,
        created_at: at,
    }
}

#[test]
fn realtime_json_keeps_offset_instants_and_nanoseconds() {
    let at: Timestamp = "2026-11-18T09:00:00.123456789+05:30".parse().unwrap();
    let json = serde_json::to_value(response(at)).unwrap();
    assert_eq!(json["created_at"], "2026-11-18T03:30:00.123456789Z");
    assert_eq!(json["expires_at"], json["created_at"]);
    let decoded: Fixture = serde_json::from_value(json).unwrap();
    assert_eq!(decoded.created_at, at);
    assert_eq!(decoded.expires_at, at);
}

#[test]
fn realtime_json_preserves_negative_unix_fractions() {
    let at: Timestamp = "1969-12-31T23:59:59.999999999Z".parse().unwrap();
    let json = serde_json::to_value(response(at)).unwrap();
    assert_eq!(json["created_at"], "1969-12-31T23:59:59.999999999Z");
    assert_eq!(
        serde_json::from_value::<Fixture>(json).unwrap().created_at,
        at
    );
}

#[test]
fn realtime_json_explicitly_normalizes_leap_seconds() {
    let ordinary: Timestamp = "2016-12-31T23:59:59.123456789Z".parse().unwrap();
    let mut json = serde_json::to_value(response(ordinary)).unwrap();
    json["created_at"] = serde_json::json!("2016-12-31T23:59:60.123456789Z");
    let decoded: Fixture = serde_json::from_value(json).unwrap();
    assert_eq!(decoded.created_at, ordinary);
    assert_eq!(
        serde_json::to_value(decoded).unwrap()["created_at"],
        "2016-12-31T23:59:59.123456789Z"
    );
}

#[test]
fn realtime_json_rejects_invalid_or_ambiguous_instants_and_keeps_optional_null() {
    let ordinary = Timestamp::from_second(0).unwrap();
    for invalid in ["2026-02-30T00:00:00Z", "2026-11-18T09:00:00"] {
        let mut json = serde_json::to_value(response(ordinary)).unwrap();
        json["created_at"] = serde_json::json!(invalid);
        assert!(serde_json::from_value::<Fixture>(json).is_err());
    }
    assert_eq!(
        serde_json::to_value(Option::<Timestamp>::None).unwrap(),
        serde_json::Value::Null
    );
    assert!(
        serde_json::from_value::<Option<Timestamp>>(serde_json::Value::Null)
            .unwrap()
            .is_none()
    );
}
