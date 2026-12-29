//! Typed results of cost and Decisions usage queries

use crate::models::wire::reply;
use crate::{De, Ser};

/// A page of time buckets
#[derive(Debug, Clone, PartialEq, Ser, De)]
pub struct BucketPage<T> {
    /// Always `page`
    pub object: String,
    /// The time buckets
    pub data: Vec<Bucket<T>>,
    /// Whether another page follows
    pub has_more: bool,
    /// Value for the `page` parameter of the next request
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_page: Option<String>,
}

/// Results of one time bucket
#[derive(Debug, Clone, PartialEq, Ser, De)]
pub struct Bucket<T> {
    /// Always `bucket`
    pub object: String,
    /// Start as Unix time in seconds, inclusive
    pub start_time: u64,
    /// End as Unix time in seconds, exclusive
    pub end_time: u64,
    /// The results, one for each group
    pub results: Vec<T>,
}

reply! {
    /// An amount of money
    CostAmount {
        /// Amount in the currency's main unit
        value: f64,
        /// Currency code
        currency: String,
    }
}

reply! {
    /// Costs of one group. Grouping fields are set only when the query groups by them.
    CostResult {
        /// Always `organization.costs.result`
        object: String,
        /// The cost
        amount: CostAmount,
        /// The cost at list prices
        #[serde(default, skip_serializing_if = "Option::is_none")]
        list_amount: Option<CostAmount>,
        /// Line item of the invoice
        line_item: Option<String>,
        /// Project
        project_id: Option<String>,
        /// User
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user_id: Option<String>,
        /// API key
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_key_id: Option<String>,
        /// Model of the line item
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// Reporting family of the model
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model_family: Option<String>,
        /// Kind of token
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token_type: Option<String>,
        /// Completion window: `2h`, `8h` or `unlabeled`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        completion_window: Option<String>,
        /// Product the cost comes from: `agents_api` or `unlabeled`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_source: Option<String>,
        /// Quantity of the line item
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quantity: Option<f64>,
        /// Unit of the quantity, such as `1000_tokens`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quantity_unit: Option<String>,
    }
}

reply! {
    /// Decisions API usage of one group. Grouping fields are set only when the
    /// query groups by them; further token counts are in `extra`.
    DecisionsUsageResult {
        /// Always `organization.usage.decisions.result`
        object: String,
        /// Input tokens, cached ones included
        input_tokens: u64,
        /// Cached input tokens
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input_cached_tokens: Option<u64>,
        /// Input tokens written to the cache
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input_cache_write_tokens: Option<u64>,
        /// Input tokens that were neither read from nor written to the cache
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input_uncached_tokens: Option<u64>,
        /// Output tokens
        output_tokens: u64,
        /// Requests made to the model
        num_model_requests: u64,
        /// Project
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
        /// User
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user_id: Option<String>,
        /// API key
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_key_id: Option<String>,
        /// Model
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// Whether the requests were batch jobs
        #[serde(default, skip_serializing_if = "Option::is_none")]
        batch: Option<bool>,
        /// Service tier
        #[serde(default, skip_serializing_if = "Option::is_none")]
        service_tier: Option<String>,
        /// Product the usage comes from: `agents_api` or `unlabeled`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_source: Option<String>,
    }
}
