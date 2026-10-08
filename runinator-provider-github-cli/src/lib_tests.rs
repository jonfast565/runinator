use super::*;
use runinator_models::providers::{ActionAuthenticationAlternative, ExecutionProfileSupport};

#[test]
fn metadata_accepts_a_github_secret_or_execution_profile() {
    let metadata = GitHubCliProvider.metadata();
    assert_eq!(metadata.name, "github_cli");
    assert_eq!(metadata.metadata.credential_scopes, ["github"]);
    assert_eq!(
        metadata.metadata.execution_profile,
        ExecutionProfileSupport::Subprocess
    );
    assert!(metadata.actions.iter().all(|action| {
        action
            .authentication
            .as_ref()
            .is_some_and(|authentication| {
                authentication.required
                    && authentication.alternatives.iter().any(|alternative| {
                        matches!(
                            alternative,
                            ActionAuthenticationAlternative::Secrets { parameters }
                                if parameters == &["token"]
                        )
                    })
                    && authentication.alternatives.iter().any(|alternative| {
                        matches!(
                            alternative,
                            ActionAuthenticationAlternative::ExecutionProfile
                        )
                    })
            })
    }));
    assert!(
        metadata
            .actions
            .iter()
            .any(|action| action.function_name == "api")
    );
    assert!(
        metadata
            .actions
            .iter()
            .any(|action| action.function_name == "graphql")
    );
    assert!(
        metadata
            .actions
            .iter()
            .any(|action| action.function_name == "run")
    );
}

#[test]
fn auth_and_extension_commands_are_not_allowlisted() {
    assert!(!ALLOWED_COMMANDS.contains(&"auth"));
    assert!(!ALLOWED_COMMANDS.contains(&"config"));
    assert!(!ALLOWED_COMMANDS.contains(&"alias"));
    assert!(!ALLOWED_COMMANDS.contains(&"extension"));
}

#[test]
fn workspace_affinity_sets_the_github_cli_working_directory() {
    let workspace = tempfile::tempdir().expect("workspace");
    let mut command = std::process::Command::new("gh");

    apply_workspace_dir(
        &mut command,
        Some(workspace.path().to_str().expect("workspace path")),
    )
    .expect("workspace directory is accepted");

    let workspace = std::fs::canonicalize(workspace.path()).expect("canonical workspace");
    assert_eq!(command.get_current_dir(), Some(workspace.as_path()));
}

#[test]
fn profile_environment_overrides_home_and_removed_tokens() {
    let profile: MaterializedExecutionProfile = serde_json::from_value(serde_json::json!({
        "profile_id": "00000000-0000-0000-0000-000000000001",
        "revision": 1,
        "root": "/profile",
        "home": "/profile/home",
        "environment": {"HOME": "/environment/home", "GH_TOKEN": "profile-token"}
    }))
    .unwrap();
    let mut command = Command::new("gh");
    command.env_remove("GH_TOKEN");
    apply_execution_profile(&mut command, None);
    assert_eq!(
        command.get_envs().collect::<BTreeMap<_, _>>()[std::ffi::OsStr::new("GH_TOKEN")],
        None
    );

    apply_execution_profile(&mut command, Some(&profile));
    let env: BTreeMap<_, _> = command.get_envs().collect();
    assert_eq!(
        env[std::ffi::OsStr::new("HOME")],
        Some(std::ffi::OsStr::new("/environment/home"))
    );
    assert_eq!(
        env[std::ffi::OsStr::new("GH_TOKEN")],
        Some(std::ffi::OsStr::new("profile-token"))
    );
}

#[test]
fn stderr_sanitization_preserves_byte_threshold_and_character_truncation() {
    assert_eq!(sanitize_stderr("  failure \n"), "failure");
    assert_eq!(sanitize_stderr(&"x".repeat(4_096)), "x".repeat(4_096));
    assert_eq!(
        sanitize_stderr(&"x".repeat(4_097)),
        format!("{}…", "x".repeat(4_095))
    );
    assert_eq!(
        sanitize_stderr(&"é".repeat(2_049)),
        format!("{}…", "é".repeat(2_049))
    );
}
