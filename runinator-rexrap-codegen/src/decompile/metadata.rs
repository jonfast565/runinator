use std::collections::{HashMap, HashSet};

use runinator_models::{types::RuninatorType, value::Value};

/// a recovered function body: a single lowered expression or a compute program.
pub(super) enum FnBodyForm {
    Expr(Value),
    Program(Vec<Value>),
}

mod parallel_surface;
pub(super) use parallel_surface::ParallelSurface;

mod resource_import;
pub(super) use resource_import::ResourceImport;

mod metadata_reader;
pub(super) use metadata_reader::MetadataReader;

mod control_vars;
pub(super) use control_vars::ControlVars;

mod fn_entry;
pub(super) use fn_entry::FnEntry;
