//! Code interpreter tool settings

use super::AllowedToolCaller;
use crate::models::containers::{ContainerMemoryLimit, ContainerNetworkPolicy};
use crate::models::wire::tool_config;
use crate::{De, Ser};

/// The code interpreter tool, which runs Python in a container
#[derive(Debug, Clone, Default, Ser, De)]
#[non_exhaustive]
pub struct CodeInterpreterConfig {
    /// Where the code runs
    pub container: CodeInterpreterContainer,
    /// Who may call the tool
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_callers: Option<Vec<AllowedToolCaller>>,
}

impl CodeInterpreterConfig {
    /// Run code in this container
    #[must_use]
    pub fn new(container: impl Into<CodeInterpreterContainer>) -> Self {
        Self {
            container: container.into(),
            allowed_callers: None,
        }
    }
}

/// The container that runs the code
#[derive(Debug, Clone, Ser, De)]
#[serde(untagged)]
#[non_exhaustive]
pub enum CodeInterpreterContainer {
    /// ID of a container created with the Containers API
    Id(String),
    /// A container that the API creates or reuses
    Auto(AutoContainer),
}

impl Default for CodeInterpreterContainer {
    fn default() -> Self {
        Self::Auto(AutoContainer::new())
    }
}

impl From<&str> for CodeInterpreterContainer {
    fn from(id: &str) -> Self {
        Self::Id(id.to_string())
    }
}

impl From<String> for CodeInterpreterContainer {
    fn from(id: String) -> Self {
        Self::Id(id)
    }
}

impl From<AutoContainer> for CodeInterpreterContainer {
    fn from(container: AutoContainer) -> Self {
        Self::Auto(container)
    }
}

tool_config! {
    /// Settings of a container that the API creates or reuses
    #[derive(Default)]
    #[serde(tag = "type", rename = "auto")]
    AutoContainer {
        value {
            /// IDs of uploaded files that the code can read
            file_ids: Vec<String> => with_file_ids,
            /// Memory limit. The API defaults to 1 GB.
            memory_limit: ContainerMemoryLimit => with_memory_limit,
            /// Outbound network access
            network_policy: ContainerNetworkPolicy => with_network_policy,
        }
    }
}
