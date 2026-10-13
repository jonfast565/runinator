use runinator_models::providers::ProviderMetadata;
#[cfg(feature = "runtime")]
use runinator_plugin::provider::Provider;
#[cfg(feature = "runtime")]
pub type StaticProvider = Box<dyn Provider + Send + Sync>;

/// build the built-in providers used by local runtimes.
#[cfg(feature = "runtime")]
pub fn built_in_providers() -> Vec<StaticProvider> {
    vec![Box::new(
        runinator_provider_packages::PackagesProvider::new(),
    )]
}

/// build the metadata list for the built-in providers.
pub fn metadata() -> Vec<ProviderMetadata> {
    vec![
        runinator_provider_metadata::console::metadata(),
        runinator_provider_metadata::aws::metadata(),
        runinator_provider_metadata::db::metadata(),
        runinator_provider_metadata::jira::metadata(),
        runinator_provider_metadata::github::metadata(),
        runinator_provider_metadata::github_cli::metadata(),
        runinator_provider_metadata::http::metadata(),
        runinator_provider_metadata::slack::metadata(),
        runinator_provider_metadata::git::metadata(),
        runinator_provider_metadata::ai::metadata(),
        runinator_provider_metadata::approval::metadata(),
        runinator_provider_metadata::email::metadata(),
        runinator_provider_metadata::std::metadata(),
        runinator_provider_metadata::packages::metadata(),
        runinator_provider_metadata::workspace::metadata(),
        runinator_provider_metadata::local_files::metadata(),
    ]
}

#[cfg(test)]
mod lib_tests;
