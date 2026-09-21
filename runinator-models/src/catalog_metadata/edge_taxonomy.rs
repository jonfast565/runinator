use super::*;

/// the frontend edge classification. `direct` = a `transitions.<key>` slot; `branch` = a
/// predicate/condition branch in `transitions.branches`; `control` = a routing target stored in
/// the node's `parameters` (toggle on/off, try body/catch/finally, join wait_for, ...).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EdgeTaxonomy {
    Direct,
    Branch,
    Control,
}
