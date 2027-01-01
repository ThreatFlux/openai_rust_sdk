//! Builder for the code interpreter tool

use super::{
    AllowedToolCaller, AutoContainer, CodeInterpreterConfig, CodeInterpreterContainer, EnhancedTool,
};
use crate::models::containers::{ContainerMemoryLimit, ContainerNetworkPolicy};

/// Builder for the code interpreter tool. Without further settings the API manages the container.
#[derive(Debug, Clone, Default)]
pub struct CodeInterpreterBuilder {
    /// The settings being built
    config: CodeInterpreterConfig,
}

impl CodeInterpreterBuilder {
    /// Start with a container that the API manages
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Run in an existing container. This replaces the settings of a managed container.
    #[must_use]
    pub fn container_id(mut self, id: impl Into<String>) -> Self {
        self.config.container = CodeInterpreterContainer::Id(id.into());
        self
    }

    /// Change the managed container, going back to one if a container ID was set
    fn auto(mut self, change: impl FnOnce(AutoContainer) -> AutoContainer) -> Self {
        let container = match self.config.container {
            CodeInterpreterContainer::Auto(container) => container,
            CodeInterpreterContainer::Id(_) => AutoContainer::new(),
        };
        self.config.container = change(container).into();
        self
    }

    /// Give a managed container these uploaded files. This replaces a container ID.
    #[must_use]
    pub fn file_ids(self, ids: Vec<String>) -> Self {
        self.auto(|container| container.with_file_ids(ids))
    }

    /// Set the memory limit of a managed container. This replaces a container ID.
    #[must_use]
    pub fn memory_limit(self, limit: ContainerMemoryLimit) -> Self {
        self.auto(|container| container.with_memory_limit(limit))
    }

    /// Set the network access of a managed container. This replaces a container ID.
    #[must_use]
    pub fn network_policy(self, policy: ContainerNetworkPolicy) -> Self {
        self.auto(|container| container.with_network_policy(policy))
    }

    /// Choose who may call the tool
    #[must_use]
    pub fn allowed_callers(mut self, callers: Vec<AllowedToolCaller>) -> Self {
        self.config.allowed_callers = Some(callers);
        self
    }

    /// Finish the tool
    #[must_use]
    pub fn build(self) -> EnhancedTool {
        EnhancedTool::CodeInterpreter(self.config)
    }
}
