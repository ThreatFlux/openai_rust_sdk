//! Health alerts and the rules that trigger them

use crate::models::shapes::Unmodeled;
use crate::models::wire::{open_enum, reply, request};
use crate::{De, Ser};
use serde_json::Value;

open_enum! {
    /// HTTP errors that count towards an error rate
    ErrorStatusClass {
        /// 4xx and 5xx
        All => "all",
        /// Client errors
        ClientErrors => "4xx",
        /// Server errors
        ServerErrors => "5xx",
    }
}

open_enum! {
    /// The rate limit that a utilization rule watches
    RateLimitMetric {
        /// Requests per minute
        RequestsPerMinute => "rpm",
        /// Tokens per minute
        TokensPerMinute => "tpm",
    }
}

/// What makes a health alert rule trigger. Thresholds are fractions from 0 to 1.
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum HealthAlertCondition {
    /// The share of failed requests
    ErrorRate {
        /// Threshold
        threshold: f64,
        /// Evaluation window: 300, 900 or 1800 seconds
        window_seconds: u32,
        /// Class of errors to count
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status_class: Option<ErrorStatusClass>,
        /// Specific status codes to evaluate, each on its own
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status_codes: Option<Vec<u16>>,
    },
    /// The share of input tokens served from the prompt cache
    PromptCacheHitRate {
        /// Threshold
        threshold: f64,
    },
    /// The used share of a rate limit
    RateLimitUtilization {
        /// The watched limit
        metric: RateLimitMetric,
        /// Threshold
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<f64>,
        /// Minutes in a row over the threshold, 1 to 60
        #[serde(default, skip_serializing_if = "Option::is_none")]
        consecutive_minutes: Option<u32>,
    },
    /// The share of requests moved to the standard tier for lack of capacity
    ServiceTierFallbackRate {
        /// Threshold
        threshold: f64,
        /// The requested tier. The API supports `fast`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_tier: Option<String>,
    },
    /// A condition this version of the crate doesn't know
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}

/// Requests a health alert rule looks at. An empty or absent list means all.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
pub struct HealthAlertFilters {
    /// Projects
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_ids: Option<Vec<String>>,
    /// Models
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
    /// Service tiers: `default`, `priority`, `flex` or `scale`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tiers: Option<Vec<String>>,
    /// Observability tags
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observability_tags: Option<Vec<String>>,
}

/// Who is told about a health alert. In an update, absent channels and fields
/// keep their setting; no field at all switches both channels off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
pub struct HealthAlertNotifications {
    /// Webhook deliveries
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webhook: Option<HealthAlertWebhook>,
    /// Emails
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<HealthAlertEmail>,
}

/// Webhook notifications of a health alert rule
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
pub struct HealthAlertWebhook {
    /// Whether they are sent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

/// Email notifications of a health alert rule
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
pub struct HealthAlertEmail {
    /// Whether they are sent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Send to the organization's owners
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_owners: Option<bool>,
    /// Send to the project's owners
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_owners: Option<bool>,
    /// Send to these addresses
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addresses: Option<Vec<String>>,
}

reply! {
    /// A health alert rule
    HealthAlertRule {
        /// Rule ID
        id: String,
        /// Always `health.alert_rule`
        object: String,
        /// Organization ID
        organization_id: String,
        /// Name
        name: String,
        /// Whether the rule is evaluated
        enabled: bool,
        /// What makes it trigger
        condition: HealthAlertCondition,
        /// Requests it looks at
        filters: HealthAlertFilters,
        /// Who is told
        notifications: HealthAlertNotifications,
        /// Version, to be sent with an update or delete
        version: u64,
        /// Unix time in seconds when the rule was created
        created_at: u64,
        /// Unix time in seconds of the last change
        updated_at: u64,
    }
}

request! {
    /// Create a health alert rule
    CreateHealthAlertRuleRequest {
        required {
            /// Name, at most 256 characters
            name: String,
            /// What makes the rule trigger
            condition: HealthAlertCondition,
        }
        optional {
            /// Whether the rule is evaluated
            enabled: bool => with_enabled,
            /// Requests the rule looks at
            filters: HealthAlertFilters => with_filters,
            /// Who is told
            notifications: HealthAlertNotifications => with_notifications,
        }
    }
}

request! {
    /// Change a health alert rule. It fails if the rule has another version by now.
    UpdateHealthAlertRuleRequest {
        required {
            /// The version you read
            expected_version: u64,
        }
        optional {
            /// New name
            name: String => with_name,
            /// Whether the rule is evaluated
            enabled: bool => with_enabled,
            /// New settings of the condition. Its type can't change.
            condition: HealthAlertCondition => with_condition,
            /// Requests the rule looks at
            filters: HealthAlertFilters => with_filters,
            /// Who is told
            notifications: HealthAlertNotifications => with_notifications,
        }
    }
}

reply! {
    /// A health alert, sent when a rule triggers or resolves
    HealthAlert {
        /// Alert ID
        id: String,
        /// `health.alert` or `service_health.alert`
        object: String,
        /// Unix time in seconds when the alert was recorded
        created_at: u64,
        /// `triggered` or `resolved`
        #[serde(rename = "type")]
        transition: String,
        /// ID of the rule
        alert_rule_id: String,
        /// Unix time in seconds of the evaluated change
        occurred_at: u64,
        /// Dimensions the alert was grouped by, on older alerts only
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group_by: Option<Vec<String>>,
        /// The requests it is about
        dimensions: HealthAlertDimensions,
        /// The evaluated time window
        window: HealthAlertWindow,
        /// The measured values
        measurement: HealthAlertMeasurement,
    }
}

reply! {
    /// The requests a health alert is about
    HealthAlertDimensions {
        /// Project
        project_id: Option<String>,
        /// Model
        model: Option<String>,
        /// Service tier
        service_tier: Option<String>,
        /// Observability tag
        #[serde(default, skip_serializing_if = "Option::is_none")]
        observability_tag: Option<String>,
        /// The evaluated status code, for rules with status codes
        #[serde(default, skip_serializing_if = "Option::is_none")]
        http_status: Option<u16>,
    }
}

/// The time window a health alert was evaluated over
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ser, De)]
pub struct HealthAlertWindow {
    /// Start, inclusive, as Unix time in seconds
    pub started_at: u64,
    /// End, exclusive, as Unix time in seconds
    pub ended_at: u64,
}

/// The values behind a health alert
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum HealthAlertMeasurement {
    /// The share of failed requests
    ErrorRate {
        /// Measured value
        value: f64,
        /// Threshold of the rule
        threshold: f64,
        /// All matching requests
        request_count: u64,
        /// Requests that count as errors
        error_count: u64,
    },
    /// The share of input tokens served from the prompt cache
    PromptCacheHitRate {
        /// Measured value
        value: f64,
        /// Threshold of the rule
        threshold: f64,
        /// All input tokens
        input_token_count: u64,
        /// Cached input tokens
        cached_input_token_count: u64,
    },
    /// The used share of a rate limit
    RateLimitUtilization {
        /// Peak utilization in the evaluated minute
        value: f64,
        /// Threshold of the rule
        threshold: f64,
        /// The watched limit
        metric: RateLimitMetric,
        /// The quota it applies to, which several models can share
        rate_limit_scope: String,
        /// Minutes in a row that the rule requires
        consecutive_minutes: u32,
    },
    /// The share of requests moved to the standard tier for lack of capacity
    ServiceTierFallbackRate {
        /// Measured value
        value: f64,
        /// Threshold of the rule
        threshold: f64,
        /// The requested tier
        source_tier: String,
        /// Eligible attempts in the window
        eligible_attempt_count: u64,
        /// Attempts moved to the standard tier
        fallback_count: u64,
    },
    /// A measurement this version of the crate doesn't know
    #[serde(untagged)]
    Other(Unmodeled<Value>),
}
