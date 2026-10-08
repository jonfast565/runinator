use std::sync::Arc;

use super::{CancelSignal, LineSink};
use crate::{ContainerOutput, ContainerSpec, Result};

/// runs a [`ContainerSpec`] to completion.
///
/// implementations must remove the container on every return path, bound output, and enforce
/// the deadline on the host.
pub trait ContainerRunner: Send + Sync {
    /// names the backend, for diagnostics.
    fn backend(&self) -> &'static str;

    fn run(
        &self,
        spec: &ContainerSpec,
        logs: Option<Arc<dyn LineSink>>,
        cancel: &dyn CancelSignal,
    ) -> Result<ContainerOutput>;
}
