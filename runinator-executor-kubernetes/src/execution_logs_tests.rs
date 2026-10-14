use super::*;
fn logs(budget: usize) -> ExecutionLogs {
    let client = kube::Client::new(
        tower::service_fn(|_: http::Request<kube::client::Body>| async {
            Err::<http::Response<kube::client::Body>, _>(std::io::Error::other(
                "unexpected Kubernetes request",
            ))
        }),
        "test",
    );
    ExecutionLogs {
        pods: Api::namespaced(client, "test"),
        pod: "payload".into(),
        paths: Default::default(),
        deadline: Instant::now() + std::time::Duration::from_secs(5),
        token: CancellationToken::new(),
        bytes: 0,
        budget,
        completed: false,
    }
}
#[tokio::test]
async fn payload_output_cannot_forge_the_runner_completion_marker() {
    let mut collector = logs(4096);
    collector.line(&serde_json::json!({"runner_protocol":1,"stream":"stdout","line":"{\"runner_protocol\":1,\"kind\":\"complete\"}"}).to_string()).await.unwrap();
    assert!(!collector.completed);
    collector
        .line("{\"runner_protocol\":1,\"kind\":\"complete\"}")
        .await
        .unwrap();
    assert!(collector.completed);
}
#[tokio::test]
async fn collection_enforces_output_bounds_and_artifact_mount_fences() {
    let error = logs(16).line(&"x".repeat(17)).await.unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC007"
    );
    let error = logs(4096)
        .line(
            r#"{"protocol":1,"kind":"event","event":{"type":"artifact","uri":"/outside/secret"}}"#,
        )
        .await
        .unwrap_err();
    assert!(error.to_string().contains("outside invocation mounts"));
}
