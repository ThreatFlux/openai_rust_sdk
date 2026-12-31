//! Webhook endpoints that receive the events of an organization or project.
//!
//! To check the signature of a delivery, see [`crate::webhooks`].

use crate::models::shapes::Secret;
use crate::models::wire::{reply, request};

reply! {
    /// A webhook endpoint
    @secret WebhookEndpoint {
        /// Endpoint ID
        id: String,
        /// Always `webhook_endpoint`
        object: String,
        /// Unix time in seconds when the endpoint was created
        created_at: u64,
        /// Name
        name: String,
        /// HTTPS URL that receives the deliveries
        url: String,
        /// Events that are delivered, such as `response.completed`
        event_types: Vec<String>,
        /// Hint of the signing secret, to tell secrets apart
        signing_secret_hint: Option<String>,
        /// Unix time in seconds of the last change to the endpoint or its secret
        #[serde(default, skip_serializing_if = "Option::is_none")]
        updated_at: Option<u64>,
        /// The signing secret. Only in the reply to a create or rotate call.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signing_secret: Option<Secret>,
    }
}

request! {
    /// Create a webhook endpoint
    CreateWebhookEndpointRequest {
        required {
            /// Name
            name: String,
            /// HTTPS URL that receives the deliveries
            url: String,
            /// Events to deliver. The event types call lists the choices.
            event_types: Vec<String>,
        }
    }
}

request! {
    /// Change a webhook endpoint
    UpdateWebhookEndpointRequest {
        optional {
            /// New name
            name: String => with_name,
            /// New HTTPS URL
            url: String => with_url,
            /// The complete new set of events
            event_types: Vec<String> => with_event_types,
        }
    }
}

request! {
    /// Replace the signing secret of a webhook endpoint
    RotateWebhookSecretRequest {
        optional {
            /// Whether the old secret stays valid for 24 hours. The API defaults to
            /// false, except for an organization's workspace safety alerts.
            keep_old_secret_active_for_24_hours: bool => with_old_secret_active_for_24_hours,
        }
    }
}

request! {
    /// Send a sample event to a webhook endpoint
    TestWebhookEndpointRequest {
        required {
            /// The event type to send
            event_type: String,
        }
    }
}

reply! {
    /// Result of a sample delivery
    WebhookTestResult {
        /// Always `webhook_endpoint.test`
        object: String,
        /// ID of the endpoint
        webhook_endpoint_id: String,
        /// The event type that was sent
        event_type: String,
        /// HTTP status the endpoint answered with
        status_code: u16,
        /// Whether the request completed. Check `status_code` for the endpoint's answer.
        success: bool,
    }
}
