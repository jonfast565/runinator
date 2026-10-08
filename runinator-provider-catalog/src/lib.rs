use runinator_models::providers::ProviderMetadata;
use runinator_plugin::provider::Provider;
use runinator_provider_ai::AiCommandProvider;
use runinator_provider_approval::ApprovalProvider;
#[cfg(feature = "aws")]
use runinator_provider_aws::AwsProvider;
use runinator_provider_console::ConsoleProvider;
use runinator_provider_db::DbProvider;
use runinator_provider_email::EmailProvider;
use runinator_provider_functions::FunctionsProvider;
use runinator_provider_git::GitProvider;
use runinator_provider_github::GitHubProvider;
use runinator_provider_github_cli::GitHubCliProvider;
use runinator_provider_http::HttpProvider;
use runinator_provider_jira::JiraProvider;
use runinator_provider_slack::SlackProvider;
use runinator_provider_std::StdProvider;
use runinator_provider_workspace::WorkspaceProvider;

pub type StaticProvider = Box<dyn Provider + Send + Sync>;

/// build the built-in providers used by local runtimes.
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
    built_in_providers()
        .iter()
        .map(|provider| provider.metadata())
        .collect()
}

#[cfg(test)]
mod lib_tests;
