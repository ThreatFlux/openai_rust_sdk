//! Web search tool settings

pub use crate::models::agents::WebSearchContextSize;
use crate::models::shapes::string_enum;
use crate::models::wire::tool_config;

string_enum! {
    /// Kinds of content that a web search returns
    pub enum SearchContentType {
        /// Text
        Text = "text",
        /// Images
        Image = "image",
    }
}

tool_config! {
    /// The `web_search` tool
    #[derive(Default)]
    WebSearchConfig {
        value {
            /// Whether the search may go to the live internet. The API defaults to `true`.
            external_web_access: bool => with_external_web_access,
            /// Limits on the results
            filters: SearchFilters => with_filters,
            /// Where the user is
            user_location: UserLocation => with_user_location,
            /// How much of the context window the search may use
            search_context_size: WebSearchContextSize => with_search_context_size,
            /// Kinds of content to return
            search_content_types: Vec<SearchContentType> => with_search_content_types,
            /// Settings for image results
            image_settings: WebSearchImageSettings => with_image_settings,
        }
    }
}

tool_config! {
    /// Limits on web search results
    #[derive(Default)]
    SearchFilters {
        value {
            /// Domains to search, subdomains included. All domains if absent.
            allowed_domains: Vec<String> => with_allowed_domains,
        }
    }
}

tool_config! {
    /// Settings for image results
    #[derive(Default)]
    WebSearchImageSettings {
        value {
            /// Most images to return
            max_results: u32 => with_max_results,
            /// Whether images come with captions
            caption: bool => with_caption,
        }
    }
}

tool_config! {
    /// The approximate location of the user
    #[derive(Default)]
    #[serde(tag = "type", rename = "approximate")]
    UserLocation {
        text {
            /// Two-letter ISO country code, such as `US`
            country: String => with_country,
            /// Region or state
            region: String => with_region,
            /// City
            city: String => with_city,
            /// IANA time zone, such as `America/Detroit`
            timezone: String => with_timezone,
        }
    }
}

tool_config! {
    /// The older `web_search_preview` tool
    #[derive(Default)]
    WebSearchPreviewConfig {
        value {
            /// Where the user is
            user_location: UserLocation => with_user_location,
            /// How much of the context window the search may use
            search_context_size: WebSearchContextSize => with_search_context_size,
        }
    }
}
