// runinator-rexrap-codegen: the mapping between the rexrap ast and the runtime json workflow model,
// in both directions. `lower` turns an analyzed ast into a `WorkflowDefinition`; `decompile`
// turns a `WorkflowDefinition` back into rexrap source text.
//
// the two share no code — decompile emits text directly rather than building an ast — but they
// share a contract: every node kind's parameters must survive a round trip. they live together
// so that contract has one owner. the round-trip assertions themselves are in `runinator-rexrap`,
// which is the first crate that can see parse, lower, decompile, and format at once.

mod metadata_keys;
mod package_imports;
pub use package_imports::normalize_package_imports;

pub mod decompile;
pub mod lower;

pub use decompile::{
    DecompileOptions, decompile_definition, render_compute_program, render_expression, render_type,
};
pub use lower::lower_document;
