//! Safety cases and alerts of a project

use crate::models::wire::{open_enum, reply};

reply! {
    /// A safety case about one of your end users
    SafetyCase {
        /// Case ID
        id: String,
        /// Always `safety.case`
        object: String,
        /// Unix time in seconds when the case was opened
        created_at: u64,
        /// The safety identifier you sent for the user
        entity_identifier: String,
        /// Why the case was opened
        reason: Option<String>,
        /// The notice that came with it
        notice: SafetyCaseNotice,
    }
}

reply! {
    /// The notice of a safety case
    SafetyCaseNotice {
        /// Kind of notice, `warning` or `deactivation`
        #[serde(rename = "type")]
        notice_type: String,
    }
}

open_enum! {
    /// What a safety alert is about
    SafetyAlertErrorType {
        /// Data may have been sent somewhere it shouldn't
        UnintendedDataTransfer => "potentially_unintended_data_transfer",
        /// Data may have been read that shouldn't
        UnintendedDataAccess => "potentially_unintended_data_access",
        /// Something may have been destroyed that shouldn't
        UnintendedDestructiveActivity => "potentially_unintended_destructive_activity",
        /// Reported by the API as `other`
        Unspecified => "other",
    }
}

reply! {
    /// A safety alert about one request
    SafetyAlert {
        /// Alert ID
        id: String,
        /// Always `safety.alert`
        object: String,
        /// Unix time in seconds when the alert was raised
        created_at: u64,
        /// ID of the request
        request_id: String,
        /// ID of the response
        response_id: String,
        /// The model that answered
        model: String,
        /// Whether a block was registered for the request. It doesn't confirm that
        /// the response stopped.
        request_paused: bool,
        /// What the alert is about
        error_type: SafetyAlertErrorType,
        /// Short reason
        reason: Option<String>,
        /// Longer explanation
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detailed_explanation: Option<String>,
    }
}
