use super::*;
use runinator_platform::validation::Validate;

#[test]
fn authoring_catalog_contains_every_baseline_provider() {
    let names = metadata()
        .iter()
        .map(|provider| provider.name.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "console",
            "aws",
            "db",
            "jira",
            "github",
            "github_cli",
            "http",
            "slack",
            "git",
            "ai-command",
            "approval",
            "email",
            "std",
            "packages",
            "workspace",
            "local"
        ]
    );
    for provider in metadata() {
        provider.validate().unwrap();
    }
}

#[cfg(feature = "runtime")]
#[test]
fn builtins_register_only_the_shared_package_executor() {
    let providers = built_in_providers();
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0].name(), "packages");
    let declared = metadata()
        .into_iter()
        .find(|provider| provider.name == "packages")
        .unwrap();
    assert_eq!(providers[0].metadata(), declared);
}
