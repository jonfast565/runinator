//! Authoritative built-in provider descriptions without execution dependencies.

pub mod ai;
pub mod approval;
pub mod aws;
pub mod console;
pub mod db;
pub mod email;
pub mod git;
pub mod github;
pub mod github_cli;
pub mod http;
pub mod jira;
pub mod local_files;
pub mod packages;
pub mod slack;
pub mod std;
pub mod workspace;

fn builtin_metadata(manifest: &str) -> runinator_models::providers::ProviderMetadata {
    let value: serde_json::Value =
        serde_json::from_str(manifest).expect("bundled package manifest is valid JSON");
    serde_json::from_value(value["provider"].clone())
        .expect("bundled package has a validated provider contract")
}
