use super::*;
use kube::{Client, client::Body};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tower::service_fn;
fn client(body: serde_json::Value, status: u16, calls: Arc<AtomicUsize>) -> Client {
    Client::new(
        service_fn(move |_request: http::Request<Body>| {
            calls.fetch_add(1, Ordering::SeqCst);
            let body = body.clone();
            async move {
                Ok::<_, std::convert::Infallible>(
                    http::Response::builder()
                        .status(status)
                        .body(Body::from(serde_json::to_vec(&body).unwrap()))
                        .unwrap(),
                )
            }
        }),
        "test",
    )
}
#[tokio::test]
async fn image_pull_failure_is_actionable_before_deadline() {
    let calls = Arc::new(AtomicUsize::new(0));
    let client = client(
        serde_json::json!({"apiVersion":"v1","kind":"PodList","metadata":{},"items":[{"metadata":{"name":"payload","ownerReferences":[{"apiVersion":"batch/v1","kind":"Job","name":"job","uid":"uid","controller":true}]},"status":{"phase":"Pending","containerStatuses":[{"name":"payload","image":"missing","imageID":"","ready":false,"restartCount":0,"state":{"waiting":{"reason":"ImagePullBackOff","message":"image missing"}}}]}}]}),
        200,
        calls.clone(),
    );
    let error = wait_pod(
        &Api::namespaced(client, "test"),
        &job(),
        Instant::now() + Duration::from_secs(5),
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("image missing"));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn cancellation_and_expiry_do_not_contact_cluster() {
    let calls = Arc::new(AtomicUsize::new(0));
    let api = Api::namespaced(client(serde_json::json!({}), 200, calls.clone()), "test");
    let token = CancellationToken::new();
    token.cancel();
    let error = wait_pod(
        &api,
        &job(),
        Instant::now() + Duration::from_secs(5),
        &token,
    )
    .await
    .unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC006"
    );
    let error = wait_pod(&api, &job(), Instant::now(), &CancellationToken::new())
        .await
        .unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC005"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}
#[tokio::test]
async fn api_rejection_does_not_create_a_fallback() {
    let calls = Arc::new(AtomicUsize::new(0));
    let api = Api::namespaced(
        client(
            serde_json::json!({"apiVersion":"v1","kind":"Status","status":"Failure","message":"forbidden","reason":"Forbidden","code":403}),
            403,
            calls.clone(),
        ),
        "test",
    );
    let error = wait_pod(
        &api,
        &job(),
        Instant::now() + Duration::from_secs(5),
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("forbidden"));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

fn job() -> Job {
    serde_json::from_value(serde_json::json!({"metadata":{"name":"job","uid":"uid"}})).unwrap()
}

#[tokio::test]
async fn stalled_api_is_interrupted_by_deadline_and_cancellation() {
    let token = CancellationToken::new();
    let error = wait(
        std::future::pending::<()>(),
        Instant::now() + Duration::from_millis(20),
        &token,
    )
    .await
    .unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC005"
    );
    let canceled = token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(10)).await;
        canceled.cancel();
    });
    let error = wait(
        std::future::pending::<()>(),
        Instant::now() + Duration::from_secs(5),
        &token,
    )
    .await
    .unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC006"
    );
}

#[tokio::test]
async fn labels_alone_cannot_authorize_staging_into_an_unowned_pod() {
    let calls = Arc::new(AtomicUsize::new(0));
    let api = Api::namespaced(
        client(
            serde_json::json!({"kind":"PodList","apiVersion":"v1","metadata":{},"items":[{"metadata":{"name":"foreign","labels":{"job-name":"job"}},"status":{"phase":"Running"}}]}),
            200,
            calls.clone(),
        ),
        "test",
    );
    let error = wait_pod(
        &api,
        &job(),
        Instant::now() + Duration::from_millis(50),
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC005"
    );
}

#[tokio::test]
async fn multiple_owned_pods_fail_closed() {
    let pod = serde_json::json!({"metadata":{"name":"payload","ownerReferences":[{"apiVersion":"batch/v1","kind":"Job","name":"job","uid":"uid","controller":true}]},"status":{"phase":"Running"}});
    let api = Api::namespaced(
        client(
            serde_json::json!({"kind":"PodList","apiVersion":"v1","metadata":{},"items":[pod.clone(),pod]}),
            200,
            Arc::new(AtomicUsize::new(0)),
        ),
        "test",
    );
    assert!(
        wait_pod(
            &api,
            &job(),
            Instant::now() + Duration::from_secs(1),
            &CancellationToken::new()
        )
        .await
        .unwrap_err()
        .to_string()
        .contains("multiple active pods")
    );
}
