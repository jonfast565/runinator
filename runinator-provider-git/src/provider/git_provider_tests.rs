//! checkout safety checks preserve error precedence and existing workspace contents.
use super::*;

fn checkout_request(workspace_path: Option<String>) -> ProviderExecutionRequest {
    ProviderExecutionRequest {
        run_id: None,
        action_name: "git".into(),
        action_function: "prepare_checkout".into(),
        parameters: json!({ "repository": "unused", "revision": "HEAD" }),
        timeout_secs: 30,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path,
        execution_profile: None,
        credential_injections: Default::default(),
    }
}

#[test]
fn checkout_validates_affinity_before_empty_repository_and_revision() {
    let provider = super::super::GitProvider;
    let mut request = checkout_request(None);
    request.parameters = json!({ "repository": " ", "revision": " " });
    let error = provider
        .execute_service(
            request.clone(),
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .unwrap_err();
    assert!(error.to_string().contains(WORKSPACE_SAFETY.code));

    request.workspace_path = Some("unused".into());
    let error = provider
        .execute_service(
            request,
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .unwrap_err();
    assert!(error.to_string().contains(INVALID_PARAMS.code));
}

#[test]
fn checkout_rejects_nonempty_workspace_without_changing_contents() {
    let workspace = std::env::temp_dir().join(format!(
        "runinator-git-checkout-safety-{}",
        uuid::Uuid::now_v7()
    ));
    fs::create_dir(&workspace).expect("workspace directory");
    let file = workspace.join("keep.txt");
    fs::write(&file, "existing work").expect("existing file");
    let error = super::super::GitProvider
        .execute_service(
            checkout_request(Some(workspace.to_string_lossy().into_owned())),
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .unwrap_err();
    assert!(error.to_string().contains(WORKSPACE_SAFETY.code));
    assert_eq!(
        fs::read_to_string(file).expect("preserved file"),
        "existing work"
    );
    assert_eq!(
        fs::read_dir(&workspace)
            .expect("workspace contents")
            .count(),
        1
    );
    fs::remove_dir_all(workspace).expect("remove workspace");
}

#[test]
fn attempt_worktree_prepares_empty_directory_and_reconciles_existing_branch() {
    let root = std::env::temp_dir().join(format!("runinator-git-attempt-{}", uuid::Uuid::now_v7()));
    let repo = root.join("repo");
    let workspace = root.join("workspace");
    fs::create_dir_all(&repo).expect("repository directory");
    fs::create_dir(&workspace).expect("empty workspace");
    let repo_path = repo.to_str().expect("repository path");
    let token = runinator_platform::cancellation_token::CancellationToken::new();
    for args in [
        vec!["-C", repo_path, "init", "-b", "main"],
        vec![
            "-C",
            repo_path,
            "-c",
            "user.name=Runinator Test",
            "-c",
            "user.email=runinator@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    ] {
        run_command(&NativeProcessRunner, "git", &args, 30, &token, None)
            .expect("initialize repository");
    }
    let mut request = checkout_request(Some(workspace.to_string_lossy().into_owned()));
    request.action_function = "attempt_worktree".into();
    request.parameters = json!({ "repo": repo_path, "branch": "attempt" });
    let provider = super::super::GitProvider;
    provider
        .execute_service(request.clone(), None, token.clone())
        .expect("create worktree");
    let replay = provider
        .execute_service(request.clone(), None, token.clone())
        .expect("reconcile worktree");
    assert_eq!(
        replay.output_json.expect("worktree result")["stdout"].as_str(),
        Some("worktree already matched the requested branch")
    );
    request.parameters = json!({ "repo": repo_path, "branch": "other" });
    let error = provider.execute_service(request, None, token).unwrap_err();
    assert!(error.to_string().contains(WORKSPACE_SAFETY.code));
    assert!(workspace.join(".git").is_file());
    fs::remove_dir_all(root).expect("remove repository and worktree");
}
