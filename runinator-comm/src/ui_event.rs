#[allow(unused_imports)]
use super::*;

/// A scoped live UI hint sent to every web-service replica so authorized clients can refetch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiEvent {
    pub scope: runinator_models::rbac::ScopeRef,
    #[serde(flatten)]
    pub kind: UiEventKind,
}

impl UiEvent {
    pub fn new(org_id: Option<Uuid>, kind: UiEventKind) -> Self {
        let scope = org_id
            .and_then(|id| {
                runinator_models::rbac::ScopeRef::new(
                    runinator_models::rbac::ScopeKind::Organization,
                    Some(id),
                )
            })
            .unwrap_or(runinator_models::rbac::ScopeRef::PLATFORM);
        Self { scope, kind }
    }

    pub fn global(kind: UiEventKind) -> Self {
        Self {
            scope: runinator_models::rbac::ScopeRef::PLATFORM,
            kind,
        }
    }

    pub fn for_org(org_id: Uuid, kind: UiEventKind) -> Self {
        Self::new(Some(org_id), kind)
    }

    pub fn for_scope(scope: runinator_models::rbac::ScopeRef, kind: UiEventKind) -> Self {
        Self { scope, kind }
    }
}
