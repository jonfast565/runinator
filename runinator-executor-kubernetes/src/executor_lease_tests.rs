use super::*;
use kube::{Client, client::Body};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn client(state: Arc<Mutex<Option<Value>>>, deletes: Arc<Mutex<Vec<Value>>>) -> Client {
    Client::new(
        tower::service_fn(move |request: http::Request<Body>| {
            let state = state.clone();
            let deletes = deletes.clone();
            async move {
                let method = request.method().clone();
                let body = request.into_body().collect_bytes().await.unwrap();
                let mut lease = state.lock().unwrap();
                let (status, value) = match method.as_str() {
                    "GET" => match &*lease {
                        Some(value) => (200, value.clone()),
                        None => (
                            404,
                            json!({"kind":"Status","apiVersion":"v1","status":"Failure","reason":"NotFound","code":404}),
                        ),
                    },
                    "POST" | "PUT" => {
                        let mut value: Value = serde_json::from_slice(&body).unwrap();
                        value["metadata"]["uid"] = json!("lease-uid");
                        value["metadata"]["resourceVersion"] = json!("1");
                        *lease = Some(value.clone());
                        (200, value)
                    }
                    "DELETE" => {
                        deletes
                            .lock()
                            .unwrap()
                            .push(serde_json::from_slice(&body).unwrap());
                        *lease = None;
                        (
                            200,
                            json!({"kind":"Status","apiVersion":"v1","status":"Success"}),
                        )
                    }
                    _ => panic!("unexpected method"),
                };
                Ok::<_, std::convert::Infallible>(
                    http::Response::builder()
                        .status(status)
                        .body(Body::from(serde_json::to_vec(&value).unwrap()))
                        .unwrap(),
                )
            }
        }),
        "test",
    )
}

#[tokio::test]
async fn contenders_cannot_stage_concurrently_and_release_is_fenced() {
    let state = Arc::new(Mutex::new(None));
    let deletes = Arc::new(Mutex::new(Vec::new()));
    let api = Api::namespaced(client(state.clone(), deletes.clone()), "test");
    let first = ExecutorLease::acquire(
        api.clone(),
        "effect",
        Instant::now() + Duration::from_secs(5),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    let second = ExecutorLease::acquire(
        api.clone(),
        "effect",
        Instant::now() + Duration::from_millis(20),
        &CancellationToken::new(),
    )
    .await;
    assert!(second.is_err());
    first.release().await;
    let deleted = deletes.lock().unwrap()[0].clone();
    assert_eq!(deleted["preconditions"]["uid"], "lease-uid");
    assert_eq!(deleted["preconditions"]["resourceVersion"], "1");
    let next = ExecutorLease::acquire(
        api,
        "effect",
        Instant::now() + Duration::from_secs(5),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    // A stale holder cannot delete the replacement lease.
    state.lock().unwrap().as_mut().unwrap()["spec"]["holderIdentity"] = json!("replacement");
    next.release().await;
    assert_eq!(deletes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn unowned_lease_is_never_taken_over() {
    let state = Arc::new(Mutex::new(Some(
        json!({"kind":"Lease","apiVersion":"coordination.k8s.io/v1","metadata":{"name":"effect","uid":"foreign","resourceVersion":"1"}}),
    )));
    let deletes = Arc::new(Mutex::new(Vec::new()));
    let api = Api::namespaced(client(state, deletes.clone()), "test");
    let result = ExecutorLease::acquire(
        api,
        "effect",
        Instant::now() + Duration::from_secs(1),
        &CancellationToken::new(),
    )
    .await;
    assert!(matches!(result,Err(error) if error.to_string().contains("conflicting ownership")));
    assert!(deletes.lock().unwrap().is_empty());
}
