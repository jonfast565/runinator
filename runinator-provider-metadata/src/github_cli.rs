use runinator_models::providers::ProviderMetadata;

pub fn metadata() -> ProviderMetadata {
    crate::builtin_metadata(include_str!(
        "../../packages/builtin/github_cli/runinator-package.json"
    ))
}
