use super::*;
use runinator_models::json;
use uuid::Uuid;

fn binding(version: i64) -> PackageBinding {
    PackageBinding {
        implementation: Default::default(),
        package_id: Uuid::from_u128(1),
        package_name: "std".into(),
        namespace: Some("runinator.builtin".into()),
        version_id: Uuid::from_u128(10 + version as u128),
        version,
        export_id: Uuid::from_u128(20 + version as u128),
        export_name: "http_get".into(),
        artifact_digest: format!("sha256:{}", "a".repeat(64)),
        authoring_provider: Some("std".into()),
    }
}

fn call(version: i64) -> InvocationInstruction {
    InvocationInstruction::Call {
        target: CallableTarget::Packaged {
            binding: binding(version),
        },
        argc: 1,
        names: vec!["url".into()],
        policy: None,
    }
}

#[test]
fn explicit_and_default_std_calls_follow_their_own_frozen_instructions() {
    let mut source = json!([
        {"$let":"old","value":{"$call":"packages.runinator.builtin.std@1.http_get","args":["old"]}},
        {"$return":{"$call":"http_get","args":["new"]}}
    ]);
    canonicalize_package_call_source(&mut source, &InvocationProgram::new(vec![call(1), call(2)]))
        .unwrap();
    assert_eq!(
        source[0]["value"]["$call"],
        Value::from("packages.runinator.builtin.std@1.http_get")
    );
    assert_eq!(
        source[1]["$return"]["$call"],
        Value::from("packages.runinator.builtin.std@2.http_get")
    );
    assert_eq!(source[1]["$return"]["names"], json!(["url"]));
}

#[test]
fn nested_operands_closures_and_branches_keep_assembly_order_and_literals() {
    let literal = json!({"$call":"http_get","args":["data"]});
    let mut source = json!([
        {"$let":"literal","value":{"$literal":literal}},
        {"$if":{"value":true},"then":[{"$return":{"$call":"http_get","args":[{"$call":"http_get","args":["nested"]}]}}],"else":[{"$return":{"$lambda":{"params":[],"body":{"$call":"http_get","args":["closure"]}}}}]}
    ]);
    let program = InvocationProgram::new(vec![
        call(1),
        call(2),
        InvocationInstruction::Closure {
            params: vec![],
            body: InvocationProgram::new(vec![call(3)]),
        },
    ]);
    canonicalize_package_call_source(&mut source, &program).unwrap();
    assert_eq!(source[0]["value"]["$literal"], literal);
    assert_eq!(
        source[1]["then"][0]["$return"]["args"][0]["$call"],
        Value::from("packages.runinator.builtin.std@1.http_get")
    );
    assert_eq!(
        source[1]["then"][0]["$return"]["$call"],
        Value::from("packages.runinator.builtin.std@2.http_get")
    );
    assert_eq!(
        source[1]["else"][0]["$return"]["$lambda"]["body"]["$call"],
        Value::from("packages.runinator.builtin.std@3.http_get")
    );
}

#[test]
fn mismatched_arguments_are_rejected() {
    let mut source = json!({"$call":"http_get","args":[]});
    let error =
        canonicalize_package_call_source(&mut source, &InvocationProgram::new(vec![call(1)]))
            .unwrap_err();
    assert!(
        error.to_string().contains("frozen argument labels"),
        "{error}"
    );
}
