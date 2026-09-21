//! Hierarchical role-based access-control vocabulary.
//!
//! Roles are fixed, ordered bundles. Assignments are additive and resource grants use the
//! independent `Permission` ladder from `auth`; the authorization service selects the strongest
//! applicable value.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::{Permission, PrincipalKind, ResourceType};

mod scope_kind;
pub use self::scope_kind::ScopeKind;

macro_rules! ordered_role {
    ($name:ident { $($variant:ident => $wire:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire),+ }
            }

            pub fn from_str_lossy(value: &str) -> Option<Self> {
                match value { $($wire => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

ordered_role!(PlatformRole {
    Member => "member",
    Auditor => "auditor",
    Operator => "operator",
    Admin => "admin",
});

ordered_role!(TeamRole {
    Member => "member",
    Operator => "operator",
    Admin => "admin",
    Owner => "owner",
});

ordered_role!(SystemRole {
    Waker => "waker",
    Worker => "worker",
    Agent => "agent",
    Replica => "replica",
    Engine => "engine",
});

mod role;
pub use self::role::Role;

mod action;
pub use self::action::Action;

/// Return the strongest platform role in an additive assignment set.
pub fn strongest_platform_role(assignments: &[RoleAssignment]) -> Option<PlatformRole> {
    assignments
        .iter()
        .filter_map(|assignment| match assignment.role {
            Role::Platform(role) => Some(role),
            _ => None,
        })
        .max()
}

mod scope_ref;
pub use scope_ref::ScopeRef;

mod role_assignment;
pub use role_assignment::RoleAssignment;

mod resource_ownership;
pub use resource_ownership::ResourceOwnership;

mod effective_access;
pub use effective_access::EffectiveAccess;

mod service_account;
pub use service_account::ServiceAccount;
