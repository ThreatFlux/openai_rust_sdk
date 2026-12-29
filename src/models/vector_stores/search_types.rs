//! Search requests and results, attribute filters, and file content

use crate::models::vector_stores::common_types::FileAttributes;
use crate::models::wire::{open_enum, reply, request};
use crate::{De, Ser};
use serde_json::Value;

/// A search query, or several that are answered together
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(untagged)]
pub enum SearchQuery {
    /// One query
    One(String),
    /// Several queries
    Many(Vec<String>),
}

impl From<&str> for SearchQuery {
    fn from(query: &str) -> Self {
        Self::One(query.to_string())
    }
}

impl From<String> for SearchQuery {
    fn from(query: String) -> Self {
        Self::One(query)
    }
}

impl From<Vec<String>> for SearchQuery {
    fn from(queries: Vec<String>) -> Self {
        Self::Many(queries)
    }
}

/// A condition on file attributes
///
/// ```rust
/// use openai_rust_sdk::models::vector_stores::AttributeFilter;
///
/// let filter = AttributeFilter::and(vec![
///     AttributeFilter::eq("team", "support"),
///     AttributeFilter::gte("year", 2026),
/// ]);
/// ```
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum AttributeFilter {
    /// Compares one attribute with a value
    Comparison {
        /// Operator: `eq`, `ne`, `gt`, `gte`, `lt`, `lte`, `in` or `nin`
        #[serde(rename = "type")]
        operator: String,
        /// Name of the attribute
        key: String,
        /// The value, or a list of values for `in` and `nin`
        value: Value,
    },
    /// Combines filters
    Compound {
        /// Operator: `and` or `or`
        #[serde(rename = "type")]
        operator: String,
        /// The combined filters
        filters: Vec<Self>,
    },
}

/// Generates the constructors of comparison filters
macro_rules! comparisons {
    ($($(#[$meta:meta])* $name:ident = $operator:literal,)+) => {$(
        $(#[$meta])*
        #[must_use]
        pub fn $name(key: impl Into<String>, value: impl Into<Value>) -> Self {
            Self::Comparison {
                operator: $operator.to_string(),
                key: key.into(),
                value: value.into(),
            }
        }
    )+};
}

impl AttributeFilter {
    comparisons! {
        /// The attribute equals the value
        eq = "eq",
        /// The attribute differs from the value
        ne = "ne",
        /// The attribute is greater than the value
        gt = "gt",
        /// The attribute is the value or greater
        gte = "gte",
        /// The attribute is less than the value
        lt = "lt",
        /// The attribute is the value or less
        lte = "lte",
        /// The attribute is one of a list of values
        one_of = "in",
        /// The attribute is none of a list of values
        none_of = "nin",
    }

    /// All of the filters match
    #[must_use]
    pub fn and(filters: Vec<Self>) -> Self {
        Self::Compound {
            operator: "and".to_string(),
            filters,
        }
    }

    /// At least one of the filters matches
    #[must_use]
    pub fn or(filters: Vec<Self>) -> Self {
        Self::Compound {
            operator: "or".to_string(),
            filters,
        }
    }
}

open_enum! {
    /// How search results are ranked again after the search
    SearchRanker {
        /// Not at all, which is faster
        None => "none",
        /// The API chooses
        Auto => "auto",
        /// The ranker of 15 November 2024
        Default20241115 => "default-2024-11-15",
    }
}

request! {
    /// How search results are ranked
    RankingOptions {
        optional {
            /// The ranker
            ranker: SearchRanker => with_ranker,
            /// Lowest score to return, from 0 to 1
            score_threshold: f64 => with_score_threshold,
        }
    }
}

request! {
    /// Search a vector store
    VectorStoreSearchRequest {
        required {
            /// What to search for
            query: SearchQuery,
        }
        optional {
            /// Whether the API may rewrite the query for vector search
            rewrite_query: bool => with_rewrite_query,
            /// Most results to return, 1 to 50
            max_num_results: u32 => with_max_num_results,
            /// Condition on file attributes
            filters: AttributeFilter => with_filters,
            /// How results are ranked
            ranking_options: RankingOptions => with_ranking_options,
        }
    }
}

reply! {
    /// A page of search results
    VectorStoreSearchResults {
        /// Always `vector_store.search_results.page`
        object: String,
        /// The queries that were run
        search_query: Vec<String>,
        /// The results
        data: Vec<VectorStoreSearchResult>,
        /// Whether more results exist
        has_more: bool,
        /// Token of the next page
        next_page: Option<String>,
    }
}

reply! {
    /// A file that matches a search
    VectorStoreSearchResult {
        /// File ID
        file_id: String,
        /// File name
        filename: String,
        /// Similarity score
        score: f64,
        /// Attributes of the file
        attributes: Option<FileAttributes>,
        /// The matching chunks
        content: Vec<VectorStoreContent>,
    }
}

reply! {
    /// Text of a file in a vector store
    VectorStoreContent {
        /// Kind of content, `text`
        #[serde(rename = "type", default)]
        content_type: String,
        /// The text
        #[serde(default)]
        text: String,
    }
}

reply! {
    /// The parsed content of a file in a vector store
    VectorStoreFileContent {
        /// Always `vector_store.file_content.page`
        object: String,
        /// The content
        data: Vec<VectorStoreContent>,
        /// Whether more content exists
        #[serde(default)]
        has_more: bool,
        /// Token of the next page
        next_page: Option<String>,
    }
}
