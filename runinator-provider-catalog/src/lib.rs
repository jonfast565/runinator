use runinator_models::providers::ProviderMetadata;
#[cfg(feature = "runtime")]
use runinator_plugin::provider::Provider;
#[cfg(feature = "runtime")]
use runinator_provider_ai::AiCommandProvider;
#[cfg(feature = "runtime")]
use runinator_provider_approval::ApprovalProvider;
#[cfg(feature = "aws")]
#[cfg(feature = "runtime")]
use runinator_provider_aws::AwsProvider;
#[cfg(feature = "runtime")]
use runinator_provider_console::ConsoleProvider;
#[cfg(feature = "runtime")]
use runinator_provider_db::DbProvider;
#[cfg(feature = "runtime")]
use runinator_provider_email::EmailProvider;
#[cfg(feature = "runtime")]
use runinator_provider_functions::FunctionsProvider;
#[cfg(feature = "runtime")]
use runinator_provider_git::GitProvider;
#[cfg(feature = "runtime")]
use runinator_provider_github::GitHubProvider;
#[cfg(feature = "runtime")]
use runinator_provider_github_cli::GitHubCliProvider;
#[cfg(feature = "runtime")]
use runinator_provider_http::HttpProvider;
#[cfg(feature = "runtime")]
use runinator_provider_jira::JiraProvider;
#[cfg(feature = "runtime")]
use runinator_provider_slack::SlackProvider;
#[cfg(feature = "runtime")]
use runinator_provider_std::StdProvider;
#[cfg(feature = "runtime")]
use runinator_provider_workspace::WorkspaceProvider;

#[cfg(feature = "runtime")]
pub type StaticProvider = Box<dyn Provider + Send + Sync>;

/// build the built-in providers used by local runtimes.
#[cfg(feature = "runtime")]
pub fn built_in_providers() -> Vec<StaticProvider> {
    vec![
        Box::new(ConsoleProvider {}),
        #[cfg(feature = "aws")]
        Box::new(AwsProvider {}),
        Box::new(DbProvider {}),
        Box::new(JiraProvider {}),
        Box::new(GitHubProvider {}),
        Box::new(GitHubCliProvider),
        Box::new(HttpProvider),
        Box::new(SlackProvider {}),
        Box::new(GitProvider),
        Box::new(AiCommandProvider),
        Box::new(ApprovalProvider {}),
        Box::new(EmailProvider {}),
        Box::new(StdProvider {}),
        // packaged functions. present on every worker so the action is always routable; a worker
        // with no container runtime fails the invocation with a clear reason rather than the
        // dispatch failing to resolve a provider at all.
        Box::new(FunctionsProvider::new()),
        Box::new(WorkspaceProvider),
    ]
}

/// build the metadata list for the built-in providers.
pub fn metadata() -> Vec<ProviderMetadata> {
    vec![
        runinator_provider_metadata::console::metadata(),
        #[cfg(feature = "aws")]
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
        runinator_provider_metadata::functions::metadata(),
        runinator_provider_metadata::workspace::metadata(),
    ]
}

#[cfg(test)]
mod lib_tests;
