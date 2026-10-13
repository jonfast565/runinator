use serde::Serialize;
use std::path::PathBuf;

/// Local preparation receipt; paths describe this worker's cache and are never durable bindings.
#[derive(Debug, Serialize)]
pub struct PackagePreparation {
    pub runtime: String,
    pub directory: PathBuf,
    pub python: Option<PathBuf>,
    pub source_digest: String,
    pub duration_millis: u64,
    #[serde(skip)]
    pub(crate) _lease: crate::runtime::PreparedPackage,
}
