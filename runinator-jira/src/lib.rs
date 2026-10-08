//! Shared typed Jira API clients.

pub mod errors;

mod async_jira_client;
mod comment_body;
mod jira_client;
mod jira_credentials;
mod jira_operation;
mod request_spec;

use errors::JiraError;
use reqwest::Url;

pub use async_jira_client::AsyncJiraClient;
pub use comment_body::render_comment_body;
pub use jira_client::JiraClient;
pub use jira_credentials::JiraCredentials;
pub use jira_operation::JiraOperation;

pub fn validate_base_url(base_url: &str) -> Result<Url, JiraError> {
    let trimmed = base_url.trim();
    if trimmed.is_empty() {
        return Err(JiraError::config(
            "jira base_url is empty; set config.jira.base_url to your Jira site URL",
        ));
    }
    let mut url = Url::parse(trimmed).map_err(|error| {
        JiraError::config(format!(
            "jira base_url \"{base_url}\" is not a valid URL: {error}"
        ))
    })?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(JiraError::config(format!(
            "jira base_url \"{base_url}\" has unsupported scheme \"{}\"; expected http or https",
            url.scheme()
        )));
    }
    if !url.path().ends_with('/') {
        url.set_path(&format!("{}/", url.path()));
    }
    Ok(url)
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
