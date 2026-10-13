use runinator_compute::PureIntrinsics;
use runinator_models::providers::*;

pub const CONTEXT_KEY: &str = "context";
pub const EXPECTED_OUTPUT_TYPE_KEY: &str = "expected_output_type";
pub const LANGUAGE_KEY: &str = "language";
pub const RUNTIME_KEY: &str = "runtime";
pub const SOURCE_KEY: &str = "source";
pub fn metadata() -> ProviderMetadata {
    let mut metadata = crate::builtin_metadata(include_str!(
        "../../packages/builtin/std/runinator-package.json"
    ));
    metadata.actions.extend(PureIntrinsics::signatures());
    metadata
}
