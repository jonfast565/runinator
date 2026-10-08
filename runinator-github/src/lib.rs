//! Shared typed GitHub API clients.

pub mod errors;

mod async_git_hub_client;
mod git_hub_client;
mod git_hub_operation;
mod git_hub_transport;
mod request_spec;

pub use async_git_hub_client::AsyncGitHubClient;
pub use git_hub_client::GitHubClient;
pub use git_hub_operation::GitHubOperation;

const API_ROOT: &str = "https://api.github.com";

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
