use runinator_models::providers::ProviderMetadata;

pub fn metadata() -> ProviderMetadata {
    crate::builtin_metadata(include_str!(
        "../../packages/builtin/email/runinator-package.json"
    ))
}
