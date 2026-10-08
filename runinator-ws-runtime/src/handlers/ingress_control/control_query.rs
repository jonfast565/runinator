#[allow(unused_imports)]
use super::*;

#[derive(Debug, Deserialize)]
pub struct ControlQuery {
    pub(super) scope_kind: Option<ScopeKind>,
    pub(super) scope_id: Option<Uuid>,
    pub(super) target_kind: Option<IngressTargetKind>,
    pub(super) target_id: Option<Uuid>,
    pub(super) state: Option<IngressControlState>,
    pub(super) limit: Option<i64>,
}

impl ControlQuery {
    pub(super) fn scope(&self) -> Result<Option<ScopeRef>, String> {
        let Some(kind) = self.scope_kind else {
            if self.scope_id.is_some() {
                return Err("scope_kind is required with scope_id".into());
            }
            return Ok(None);
        };
        super::scope(kind, self.scope_id).map(Some)
    }
}

#[cfg(test)]
#[path = "control_query_tests.rs"]
mod tests;
