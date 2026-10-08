//! authorization metadata and control surface coverage.

use std::collections::BTreeSet;

use super::*;

#[test]
fn only_the_explicit_bootstrap_surface_is_public() {
    let actual = endpoint_docs()
        .filter(|doc| doc.policy.is_public())
        .map(|doc| (doc.method, doc.path))
        .chain(
            MINIMAL_ENDPOINTS
                .iter()
                .filter(|(_, _, policy)| policy.is_public())
                .map(|(method, path, _)| (*method, *path)),
        )
        .collect::<BTreeSet<_>>();
    let expected = BTreeSet::from([
        ("get", "/auth/config"),
        ("post", "/auth/login"),
        ("post", "/auth/refresh"),
        ("post", "/agents/enroll"),
        ("post", "/webhooks/orchestration/{adapter_id}"),
        ("get", "/health"),
        ("get", "/ready"),
        ("get", "/metrics"),
        ("get", "/system/profile"),
        ("get", "/openapi.json"),
        ("get", "/docs"),
        ("get", "/calendar/{token}/runinator.ics"),
        // opaque, expiring capability issued after workspace authorization.
        ("get", "/workspace-downloads/{ticket}"),
    ]);
    assert_eq!(actual, expected);
}

#[test]
fn every_openapi_operation_exports_its_authorization_policy() {
    let document = openapi_document();
    let mut missing = Vec::new();
    for (path, item) in document["paths"].as_object().expect("paths object") {
        for method in ["get", "post", "put", "patch", "delete"] {
            let Some(operation) = item.get(method) else {
                continue;
            };
            if operation.get("x-runinator-authorization").is_none() {
                missing.push(format!("{method} {path}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "missing authorization metadata: {missing:?}"
    );
}

#[test]
fn every_endpoint_is_classified_by_control_surface() {
    let document = openapi_document();
    let mut missing = Vec::new();
    for (path, item) in document["paths"].as_object().expect("paths object") {
        for method in ["get", "post", "put", "patch", "delete"] {
            let Some(operation) = item.get(method) else {
                continue;
            };
            let audience = operation
                .get("x-runinator-control-surface")
                .and_then(Value::as_str);
            if !matches!(
                audience,
                Some("operator" | "headless" | "data_plane" | "bootstrap")
            ) {
                missing.push(format!("{method} {path}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "unclassified control surfaces: {missing:?}"
    );
}

#[test]
fn every_operator_endpoint_belongs_to_a_command_center_capability() {
    let document = openapi_document();
    let manifest: Value = serde_json::from_str(include_str!(
        "../../../runinator-command-center/src/core/navigation/control-surface-coverage.json"
    ))
    .expect("Command Center control-surface manifest");
    let declared = manifest["capabilities"]
        .as_array()
        .expect("capabilities array")
        .iter()
        .filter_map(|entry| entry["id"].as_str())
        .collect::<BTreeSet<_>>();
    let mut observed = BTreeSet::new();
    let mut missing = Vec::new();

    for (path, item) in document["paths"].as_object().expect("paths object") {
        for method in ["get", "post", "put", "patch", "delete"] {
            let Some(operation) = item.get(method) else {
                continue;
            };
            if operation["x-runinator-control-surface"] != json!("operator") {
                continue;
            }
            let capability = operation
                .get("x-runinator-capability")
                .and_then(Value::as_str);
            if let Some(capability) = capability {
                observed.insert(capability);
            }
            if !capability.is_some_and(|capability| declared.contains(capability)) {
                missing.push(format!("{method} {path}: {capability:?}"));
            }
        }
    }

    assert!(
        missing.is_empty(),
        "operator endpoints without declared Command Center capability coverage: {missing:?}"
    );
    assert_eq!(
        declared, observed,
        "Command Center capability manifest and operator OpenAPI surface diverged"
    );
}

#[test]
fn malformed_generated_fragments_are_replaced_before_enrichment() {
    let mut operation = Value::String("not an operation".to_string());

    enrich_operation(&mut operation, &DOCS[0]);

    assert_eq!(operation["summary"], json!(DOCS[0].summary));
    assert!(operation["x-runinator-authorization"].is_object());
}

#[test]
fn enrichment_normalizes_path_items_and_preserves_generated_operation_fields() {
    let mut document = json!({
        "paths": {
            "/openapi.json": "malformed path item",
            "/health": {
                "get": { "operationId": "health_probe", "deprecated": true },
                "parameters": [{ "name": "generated" }]
            }
        }
    });
    enrich_openapi_document(&mut document);

    assert_eq!(
        document["paths"]["/openapi.json"]["get"]["summary"],
        json!(DOCS[0].summary)
    );
    assert_eq!(
        document["paths"]["/health"]["get"]["operationId"],
        json!("health_probe")
    );
    assert_eq!(
        document["paths"]["/health"]["get"]["deprecated"],
        json!(true)
    );
    assert_eq!(
        document["paths"]["/health"]["parameters"],
        json!([{ "name": "generated" }])
    );
}
