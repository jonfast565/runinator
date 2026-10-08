use super::*;

#[tokio::test]
async fn cancelled_sdk_work_does_not_load_credentials_or_start_network_io() {
    let request = serde_json::from_value(serde_json::json!({ "table_name": "fixture", "dump_folder": "/unused", "region": "us-east-1" })).unwrap();
    let cancellation = CancellationToken::new();
    cancellation.cancel();
    let result = execute_dump(request, Duration::from_secs(1), None, &cancellation).await;
    assert!(
        result
            .err()
            .expect("canceled SDK work should fail")
            .to_string()
            .contains("AWS006")
    );
}
