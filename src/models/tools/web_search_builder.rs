//! Builder for the web search tool

use super::{
    SearchContentType, SearchFilters, UserLocation, WebSearchConfig, WebSearchContextSize,
    WebSearchImageSettings,
};
use crate::models::wire::tool_builder;

tool_builder! {
    /// Builder for the web search tool
    #[derive(Default)]
    WebSearchBuilder: WebSearchConfig => WebSearch {
        value {
            external_web_access: bool,
            user_location: UserLocation,
            search_context_size: WebSearchContextSize,
            search_content_types: Vec<SearchContentType>,
            image_settings: WebSearchImageSettings,
        }
    }
}

impl WebSearchBuilder {
    /// Start with the API's defaults
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Search only these domains and their subdomains
    #[must_use]
    pub fn allowed_domains(mut self, domains: Vec<String>) -> Self {
        self.config.filters = Some(SearchFilters::new().with_allowed_domains(domains));
        self
    }

    /// Old name of [`allowed_domains`](Self::allowed_domains)
    #[deprecated(since = "4.0.0", note = "use allowed_domains")]
    #[must_use]
    pub fn include_domains(self, domains: Vec<String>) -> Self {
        self.allowed_domains(domains)
    }
}
