use super::*;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_platform::cancellation_token::CancellationToken;
use std::sync::atomic::{AtomicUsize, Ordering};

fn action(provider: &str) -> WorkflowAction {
    runinator_models::json!({"provider": provider, "function": "call"})
        .decode()
        .unwrap()
}

#[test]
fn production_resolves_only_the_package_facade() {
    let factory = default_provider_factory();
    assert_eq!(
        factory()
            .iter()
            .map(|provider| provider.name())
            .collect::<Vec<_>>(),
        ["packages"]
    );
    assert!(resolve_provider(&factory, &action("packages")).is_ok());
    for former_provider in ["console", "http", "local", "fixture"] {
        assert!(resolve_provider(&factory, &action(former_provider)).is_err());
    }
}

#[test]
fn an_embedding_factory_owns_fresh_provider_instances_and_executes_test_input() {
    let constructions = Arc::new(AtomicUsize::new(0));
    let count = constructions.clone();
    let factory: ProviderFactory = Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
        vec![Box::new(test_provider::TestProvider)]
    });
    let provider = resolve_provider(&factory, &action("fixture")).unwrap();
    let request: ProviderExecutionRequest = runinator_models::json!({
        "action_name": "fixture", "action_function": "call", "parameters": {"answer": 42},
        "timeout_secs": 5, "artifact_dir": "", "events_jsonl_path": ""
    })
    .decode()
    .unwrap();
    assert_eq!(
        provider
            .execute_service(request, None, CancellationToken::new())
            .unwrap()
            .output_json,
        Some(runinator_models::json!({"answer": 42}))
    );
    assert!(resolve_provider(&factory, &action("fixture")).is_ok());
    assert_eq!(constructions.load(Ordering::SeqCst), 2);
}
