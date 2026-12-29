//! # Decisions API
//!
//! Client for `POST /v1/decisions`, which answers classification and scoring
//! questions about an input with probabilities.

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::api::rest::{Rest, endpoints};
use crate::models::decisions::{DecisionRequest, DecisionResponse};

/// Decisions API client
#[derive(Clone)]
pub struct DecisionsApi {
    /// Sends the requests
    rest: Rest,
}

impl ApiClientConstructors for DecisionsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self {
            rest: Rest::new(http_client, None),
        }
    }
}

endpoints! { DecisionsApi {
    /// Answer up to 400 questions about one input
    post create_decision(; DecisionRequest) -> DecisionResponse = ["decisions"];
} }
