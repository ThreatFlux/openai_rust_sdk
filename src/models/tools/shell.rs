//! Environments of the shell tool

use super::core_types::to_json;
use crate::models::containers::{ContainerMemoryLimit, ContainerNetworkPolicy, ContainerSkill};
use crate::models::wire::tool_config;
use crate::{De, Ser};
use serde_json::Value;

/// Where the shell tool runs commands
#[derive(Debug, Clone, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ShellEnvironment {
    /// A container that the API creates for the request
    ContainerAuto(ShellContainer),
    /// A container created with the Containers API
    ContainerReference {
        /// ID of the container
        container_id: String,
    },
    /// Your own computer: your code runs the commands
    Local {
        /// Skills on that computer
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skills: Option<Vec<LocalSkill>>,
    },
}

impl ShellEnvironment {
    /// Use an existing container
    #[must_use]
    pub fn container(id: impl Into<String>) -> Self {
        Self::ContainerReference {
            container_id: id.into(),
        }
    }

    /// Run commands in your own code
    #[must_use]
    pub const fn local() -> Self {
        Self::Local { skills: None }
    }
}

impl From<ShellEnvironment> for Value {
    fn from(environment: ShellEnvironment) -> Self {
        to_json(&environment)
    }
}

tool_config! {
    /// Settings of a container that the API creates for the shell
    #[derive(Default)]
    ShellContainer {
        value {
            /// IDs of uploaded files to copy into the container
            file_ids: Vec<String> => with_file_ids,
            /// Memory limit. The API defaults to 1 GB.
            memory_limit: ContainerMemoryLimit => with_memory_limit,
            /// Outbound network access
            network_policy: ContainerNetworkPolicy => with_network_policy,
            /// Skills to make available
            skills: Vec<ContainerSkill> => with_skills,
        }
    }
}

tool_config! {
    /// A skill in a directory on your computer
    LocalSkill {
        required {
            /// Name of the skill
            name: String,
            /// What the skill does
            description: String,
            /// Path of its directory
            path: String,
        }
    }
}
