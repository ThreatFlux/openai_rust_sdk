//! Groups, roles and role assignments

use crate::models::admin::User;
use crate::models::wire::{reply, request};
use serde_json::{Map, Value};

reply! {
    /// A group of users in the organization
    AdminGroup {
        /// Group ID
        id: String,
        /// Display name
        name: String,
        /// Unix time in seconds when the group was created
        created_at: u64,
        /// Whether your identity provider manages the group through SCIM
        #[serde(default)]
        is_scim_managed: bool,
        /// `group` or `tenant_group`. Left out of update replies.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group_type: Option<String>,
    }
}

request! {
    /// Name of a new group, or the new name of an existing one
    AdminGroupRequest {
        required {
            /// Display name
            name: String,
        }
    }
}

reply! {
    /// A member of a group
    GroupMember {
        /// User ID
        id: String,
        /// Display name
        name: String,
        /// Email address
        email: Option<String>,
        /// URL of the profile picture. Only in the reply for a single member.
        #[serde(skip_serializing_if = "Option::is_none")]
        picture: Option<String>,
        /// Whether this is a service account. Only in the reply for a single member.
        #[serde(skip_serializing_if = "Option::is_none")]
        is_service_account: Option<bool>,
        /// `user` or `tenant_user`. Only in the reply for a single member.
        #[serde(skip_serializing_if = "Option::is_none")]
        user_type: Option<String>,
    }
}

request! {
    /// Add a user to a group
    AddGroupMemberRequest {
        required {
            /// ID of the user to add
            user_id: String,
        }
    }
}

reply! {
    /// Confirms that a user was added to a group
    GroupMembership {
        /// Always `group.user`
        object: String,
        /// ID of the added user
        user_id: String,
        /// ID of the group
        group_id: String,
    }
}

reply! {
    /// A group's access to a project
    ProjectGroup {
        /// Always `project.group`
        object: String,
        /// Project ID
        project_id: String,
        /// ID of the group with access
        group_id: String,
        /// Display name of the group
        group_name: String,
        /// `group` or `tenant_group`
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group_type: Option<String>,
        /// Unix time in seconds when access was granted
        created_at: u64,
    }
}

request! {
    /// Give a group access to a project
    AddProjectGroupRequest {
        required {
            /// ID of the group
            group_id: String,
            /// ID of the project role to grant
            role: String,
        }
    }
}

reply! {
    /// A role that can be assigned to users and groups
    AdminRole {
        /// Always `role`
        object: String,
        /// Role ID
        id: String,
        /// Unique name
        name: String,
        /// Description
        description: Option<String>,
        /// Permissions the role grants
        permissions: Vec<String>,
        /// What the role applies to, such as `api.organization` or `api.project`
        resource_type: String,
        /// Whether `OpenAI` defines and manages the role
        predefined_role: bool,
    }
}

request! {
    /// Create a custom role
    CreateRoleRequest {
        required {
            /// Unique name
            role_name: String,
            /// Permissions to grant
            permissions: Vec<String>,
        }
        optional {
            /// Description
            description: String => with_description,
        }
    }
}

request! {
    /// Change a custom role
    UpdateRoleRequest {
        optional {
            /// New name
            role_name: String => with_role_name,
            /// The complete new set of permissions
            permissions: Vec<String> => with_permissions,
            /// New description
            description: String => with_description,
        }
    }
}

request! {
    /// Assign a role to a user or group
    AssignRoleRequest {
        required {
            /// ID of the role
            role_id: String,
        }
    }
}

reply! {
    /// A role as assigned to a user or group
    AssignedRole {
        /// Role ID
        id: String,
        /// Role name
        name: String,
        /// Permissions the role grants
        permissions: Vec<String>,
        /// What the role applies to
        resource_type: String,
        /// Whether `OpenAI` defines and manages the role
        predefined_role: bool,
        /// Description
        description: Option<String>,
        /// Unix time in seconds when the role was created
        created_at: Option<u64>,
        /// Unix time in seconds when the role last changed
        updated_at: Option<u64>,
        /// ID of the actor who created the role
        created_by: Option<String>,
        /// Details of the actor who created the role
        created_by_user_obj: Option<Map<String, Value>>,
        /// Metadata stored on the role
        metadata: Option<Map<String, Value>>,
        /// Principals the assignment is inherited from
        assignment_sources: Option<Vec<RoleAssignmentSource>>,
    }
}

reply! {
    /// A principal that a role assignment is inherited from
    RoleAssignmentSource {
        /// ID of the principal
        principal_id: String,
        /// Kind of principal
        principal_type: String,
    }
}

reply! {
    /// The group that a role was assigned to
    RoleGroup {
        /// Always `group`
        object: String,
        /// Group ID
        id: String,
        /// Display name
        name: String,
        /// Unix time in seconds when the group was created
        created_at: u64,
        /// Whether your identity provider manages the group through SCIM
        #[serde(default)]
        scim_managed: bool,
    }
}

reply! {
    /// Confirms that a role was assigned to a user or group
    RoleAssignment {
        /// `user.role` or `group.role`
        object: String,
        /// The user, for a user assignment
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user: Option<User>,
        /// The group, for a group assignment
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<RoleGroup>,
        /// The assigned role
        role: AdminRole,
    }
}
