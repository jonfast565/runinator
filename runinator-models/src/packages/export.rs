//! one callable entry point in a version, and the runtime it runs in.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::providers::{ParameterMetadata, ResultMetadata};

fn default_timeout_seconds() -> i64 {
    30
}

fn default_memory_mb() -> i64 {
    512
}

fn default_cpu_millis() -> i64 {
    1000
}

fn default_pids() -> i64 {
    128
}

fn default_tmp_mb() -> i64 {
    64
}

mod package_export;
pub use package_export::PackageExport;
mod package_export_implementation;
pub use package_export_implementation::PackageExportImplementation;

mod package_runtime_spec;
pub use package_runtime_spec::PackageRuntimeSpec;
mod package_sdk_spec;
pub use package_sdk_spec::PackageSdkSpec;
mod package_execution_mode;
pub use package_execution_mode::PackageExecutionMode;

mod package_resource_limits;
pub use package_resource_limits::PackageResourceLimits;
