//! Spend limits, spend alerts, and API keys that carry a spend limit

use crate::models::shapes::Secret;
use crate::models::wire::{reply, request};
use crate::{De, Ser};

/// Email notification settings of a spend alert or limit
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct SpendNotificationChannel {
    /// The channel type. The API supports `email`.
    #[serde(rename = "type")]
    pub channel_type: String,
    /// Recipients. For a spend limit, leaving them out of an update keeps them
    /// and an empty list clears them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipients: Option<Vec<String>>,
    /// Prefix of the subject line
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_prefix: Option<String>,
}

impl SpendNotificationChannel {
    /// Notify these email addresses
    #[must_use]
    pub fn email(recipients: Vec<String>) -> Self {
        Self {
            channel_type: "email".to_string(),
            recipients: Some(recipients),
            subject_prefix: None,
        }
    }

    /// Set the prefix of the subject line
    #[must_use]
    pub fn with_subject_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.subject_prefix = Some(prefix.into());
        self
    }
}

/// A monthly amount in US cents, the only combination the API accepts today
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct MonthlySpend {
    /// Amount in cents
    pub threshold_amount: u64,
    /// Currency, `USD`
    pub currency: String,
    /// Interval, `month`
    pub interval: String,
}

impl MonthlySpend {
    /// A monthly amount in US cents
    #[must_use]
    pub fn usd_cents(threshold_amount: u64) -> Self {
        Self {
            threshold_amount,
            currency: "USD".to_string(),
            interval: "month".to_string(),
        }
    }
}

reply! {
    /// Whether a hard spend limit is blocking requests now
    SpendLimitEnforcement {
        /// `inactive` or `enforcing`
        status: String,
    }
}

reply! {
    /// A hard spend limit of an organization, project or API key
    SpendLimit {
        /// `organization.spend_limit` or `project.spend_limit`. Absent on API keys.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        object: Option<String>,
        /// Amount in cents
        threshold_amount: u64,
        /// Currency, `USD`
        currency: String,
        /// Interval, `month`
        interval: String,
        /// Whether the limit is blocking requests now
        #[serde(default, skip_serializing_if = "Option::is_none")]
        enforcement: Option<SpendLimitEnforcement>,
        /// Who is told when the limit is reached
        #[serde(default, skip_serializing_if = "Option::is_none")]
        notification_channel: Option<SpendNotificationChannel>,
    }
}

request! {
    /// Set the hard spend limit of an organization or project
    UpdateSpendLimitRequest {
        required {
            /// The limit
            #[serde(flatten)]
            limit: MonthlySpend,
        }
        nullable {
            /// Who is told when the limit is reached. Left out, the setting stays.
            notification_channel: SpendNotificationChannel
                => with_notification_channel, clear_notification_channel,
        }
    }
}

reply! {
    /// An alert that is sent when spend reaches an amount
    SpendAlert {
        /// Alert ID
        id: String,
        /// `organization.spend_alert` or `project.spend_alert`
        object: String,
        /// Amount in cents
        threshold_amount: u64,
        /// Currency, `USD`
        currency: String,
        /// Interval, `month`
        interval: String,
        /// Who is told
        notification_channel: SpendNotificationChannel,
    }
}

request! {
    /// Create a spend alert, or replace the settings of an existing one
    SpendAlertRequest {
        required {
            /// The amount to alert at
            #[serde(flatten)]
            threshold: MonthlySpend,
            /// Who to tell
            notification_channel: SpendNotificationChannel,
        }
    }
}

request! {
    /// Create an API key for a service account
    CreateServiceAccountApiKeyRequest {
        optional {
            /// Name of the key
            name: String => with_name,
            /// Scopes the key is restricted to
            scopes: Vec<String> => with_scopes,
            /// Seconds until the key expires. Left out, it doesn't expire.
            expires_in_seconds: u64 => with_expires_in_seconds,
            /// Hard monthly spend limit of the key
            spend_limit: MonthlySpend => with_spend_limit,
        }
    }
}

reply! {
    /// A new service account API key. The secret is shown only here.
    @secret ServiceAccountApiKey {
        /// Always `organization.project.service_account.api_key`
        object: String,
        /// Key ID
        id: String,
        /// Name of the key
        name: String,
        /// The secret
        value: Secret,
        /// Unix time in seconds when the key was created
        created_at: u64,
        /// Unix time in seconds when the key expires
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expires_at: Option<u64>,
        /// Hard monthly spend limit
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spend_limit: Option<SpendLimit>,
    }
}

request! {
    /// Change a project API key. Set at least one field.
    UpdateProjectApiKeyRequest {
        optional {
            /// Seconds from now until the key expires
            expires_in_seconds: u64 => with_expires_in_seconds,
            /// The complete new set of scopes. An empty list removes all restrictions.
            scopes: Vec<String> => with_scopes,
        }
        nullable {
            /// Hard monthly spend limit
            spend_limit: MonthlySpend => with_spend_limit, clear_spend_limit,
        }
    }
}

request! {
    /// Change a project service account
    UpdateProjectServiceAccountRequest {
        optional {
            /// New name
            name: String => with_name,
            /// `member` or `owner`
            role: String => with_role,
        }
    }
}
