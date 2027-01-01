//! Builder for the file search tool

use super::{FileSearchConfig, FileSearchRankingOptions};
use crate::models::vector_stores::AttributeFilter;
use crate::models::wire::tool_builder;

tool_builder! {
    /// Builder for the file search tool
    FileSearchBuilder: FileSearchConfig => FileSearch {
        value {
            max_num_results: u32,
            filters: AttributeFilter,
            ranking_options: FileSearchRankingOptions,
        }
    }
}

impl FileSearchBuilder {
    /// Search these vector stores
    #[must_use]
    pub fn new(vector_store_ids: Vec<String>) -> Self {
        Self {
            config: FileSearchConfig::new(vector_store_ids),
        }
    }

    /// Old name of [`max_num_results`](Self::max_num_results)
    #[deprecated(since = "4.0.0", note = "use max_num_results")]
    #[must_use]
    pub fn max_chunks(self, max: u32) -> Self {
        self.max_num_results(max)
    }
}
