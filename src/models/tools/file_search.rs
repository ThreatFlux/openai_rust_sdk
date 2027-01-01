//! File search tool settings

use crate::models::vector_stores::{AttributeFilter, SearchRanker};
use crate::models::wire::tool_config;
use crate::{De, Ser};

tool_config! {
    /// The file search tool, which searches vector stores
    FileSearchConfig {
        required {
            /// IDs of the vector stores to search
            vector_store_ids: Vec<String>,
        }
        value {
            /// Most results to return, 1 to 50
            max_num_results: u32 => with_max_num_results,
            /// Condition on file attributes
            filters: AttributeFilter => with_filters,
            /// How results are ranked
            ranking_options: FileSearchRankingOptions => with_ranking_options,
        }
    }
}

tool_config! {
    /// How file search results are ranked
    #[derive(Default)]
    FileSearchRankingOptions {
        value {
            /// The ranker
            ranker: SearchRanker => with_ranker,
            /// Lowest score to return, from 0 to 1
            score_threshold: f64 => with_score_threshold,
            /// Balance between meaning and keywords
            hybrid_search: HybridSearchWeights => with_hybrid_search,
        }
    }
}

/// How much semantic and keyword matches count in a search
#[derive(Debug, Clone, Copy, PartialEq, Ser, De)]
pub struct HybridSearchWeights {
    /// Weight of semantic matches
    pub embedding_weight: f64,
    /// Weight of keyword matches
    pub text_weight: f64,
}
