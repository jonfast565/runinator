#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "git".into(),
        actions: vec![
            ActionMetadata::new("worktree", "Manage git worktrees")
                .with_parameters(vec![
                    ParameterMetadata::optional("repo", RuninatorType::String)
                        .with_default(json!(".")),
                    ParameterMetadata::required("branch", RuninatorType::String),
                    ParameterMetadata::required("path", RuninatorType::String),
                ])
                .with_results(worktree_results()),
            ActionMetadata::new(
                "attempt_worktree",
                "Create or reconcile the current attempt's fenced worktree",
            )
            .with_parameters(vec![
                ParameterMetadata::optional("repo", RuninatorType::String).with_default(json!(".")),
                ParameterMetadata::required("branch", RuninatorType::String),
                ParameterMetadata::optional("path", RuninatorType::String),
                ParameterMetadata::optional("base_ref", RuninatorType::String),
            ])
            .with_results(worktree_results())
            .with_delivery_semantics(DeliverySemantics::Reconcilable),
            ActionMetadata::new(
                "prepare_checkout",
                "Clone and pin a repository inside the assigned orchestration workspace",
            )
            .with_parameters(vec![
                ParameterMetadata::required("repository", RuninatorType::String),
                ParameterMetadata::required("revision", RuninatorType::String),
            ])
            .with_results(vec![
                ResultMetadata::new("repository", RuninatorType::String),
                ResultMetadata::new("revision", RuninatorType::String),
                ResultMetadata::new("sha", RuninatorType::String),
                ResultMetadata::new("workspace", RuninatorType::String),
            ])
            .with_delivery_semantics(DeliverySemantics::Reconcilable),
            ActionMetadata::new("branch", "Get current branch name")
                .with_parameters(vec![
                    ParameterMetadata::optional("workspace", RuninatorType::String)
                        .with_default(json!(".")),
                ])
                .with_results(git_results())
                .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new("commit", "Add and commit all changes")
                .with_parameters(vec![
                    ParameterMetadata::optional("workspace", RuninatorType::String)
                        .with_default(json!(".")),
                    ParameterMetadata::required("message", RuninatorType::String),
                ])
                .with_results(git_results()),
            ActionMetadata::new("push", "Push a branch to a remote")
                .with_parameters(vec![
                    ParameterMetadata::optional("workspace", RuninatorType::String)
                        .with_default(json!(".")),
                    ParameterMetadata::optional("remote", RuninatorType::String)
                        .with_default(json!("origin")),
                    ParameterMetadata::required("branch", RuninatorType::String),
                    ParameterMetadata::optional("set_upstream", RuninatorType::Boolean)
                        .with_default(json!(true)),
                ])
                .with_results(git_results()),
            ActionMetadata::new("diff", "Get git diff summary")
                .with_parameters(vec![
                    ParameterMetadata::optional("workspace", RuninatorType::String)
                        .with_default(json!(".")),
                ])
                .with_results(git_results())
                .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new(
                "capture_revision",
                "Capture the exact revision and dirty state of the fenced workspace",
            )
            .with_parameters(vec![
                ParameterMetadata::optional("workspace", RuninatorType::String)
                    .with_default(json!(".")),
            ])
            .with_results(revision_results())
            .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new(
                "archive_patch",
                "Capture the workspace patch and current revision as evidence",
            )
            .with_parameters(vec![
                ParameterMetadata::optional("workspace", RuninatorType::String)
                    .with_default(json!(".")),
                ParameterMetadata::optional("name", RuninatorType::String),
            ])
            .with_results(archive_results())
            .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new(
                "promote_revision",
                "Guard and promote the fenced workspace revision to a branch ref",
            )
            .with_parameters(vec![
                ParameterMetadata::optional("workspace", RuninatorType::String),
                ParameterMetadata::optional("repo", RuninatorType::String),
                ParameterMetadata::required("candidate_sha", RuninatorType::String),
                ParameterMetadata::required("target_ref", RuninatorType::String),
                ParameterMetadata::optional("expected_target_sha", RuninatorType::String),
                ParameterMetadata::optional("remote", RuninatorType::String)
                    .with_default(json!("origin")),
                ParameterMetadata::optional("push", RuninatorType::Boolean)
                    .with_default(json!(false)),
            ])
            .with_results(promotion_results())
            .with_delivery_semantics(DeliverySemantics::Reconcilable),
            ActionMetadata::new("cleanup", "Remove git worktree")
                .with_parameters(vec![
                    ParameterMetadata::optional("repo", RuninatorType::String)
                        .with_default(json!(".")),
                    ParameterMetadata::required("path", RuninatorType::String),
                ])
                .with_results(git_results())
                .with_delivery_semantics(DeliverySemantics::Reconcilable),
        ],
        metadata: ProviderRuntimeMetadata::default(),
    }
}

pub fn worktree_results() -> Vec<ResultMetadata> {
    let mut results = git_results();
    results.push(ResultMetadata::new("workspace", RuninatorType::String));
    results
}

pub fn git_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("stdout", RuninatorType::String),
        ResultMetadata::new("action", RuninatorType::String),
    ]
}

pub fn revision_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("sha", RuninatorType::String),
        ResultMetadata::new("branch", RuninatorType::String),
        ResultMetadata::new("dirty", RuninatorType::Boolean),
        ResultMetadata::new("action", RuninatorType::String),
    ]
}

pub fn archive_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("sha", RuninatorType::String),
        ResultMetadata::new("dirty", RuninatorType::Boolean),
        ResultMetadata::new("patch_path", RuninatorType::String),
        ResultMetadata::new("size_bytes", RuninatorType::Integer),
    ]
}

pub fn promotion_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("candidate_sha", RuninatorType::String),
        ResultMetadata::new("target_ref", RuninatorType::String),
        ResultMetadata::new("previous_target_sha", RuninatorType::String),
        ResultMetadata::new("pushed", RuninatorType::Boolean),
    ]
}
