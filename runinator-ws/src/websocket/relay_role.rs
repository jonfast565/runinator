use super::*;

/// Access policy selected from the credential's system role. A relay is intentionally not a raw
/// broker socket: lower-trust roles receive exactly the operations their runtime needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RelayRole {
    Worker,
    Waker,
    Engine,
    Archiver,
}

impl RelayRole {
    pub(super) fn for_context(ctx: &AuthContext) -> Self {
        match ctx.system_role {
            Some(SystemRole::Agent | SystemRole::Worker) => Self::Worker,
            Some(SystemRole::Waker) => Self::Waker,
            Some(SystemRole::Engine) => Self::Engine,
            Some(SystemRole::Replica) => Self::Archiver,
            // `require_system_role` above allows a platform admin without requiring a system-role
            // claim. Platform admins already hold the strongest control-plane permission, so their
            // explicit relay path is the engine profile.
            None => Self::Engine,
        }
    }
}
