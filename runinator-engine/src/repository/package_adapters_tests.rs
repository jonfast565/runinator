//! covers the generated adapter workflow: that it compiles at all, that it is marked generated, and
//! that its shape is the one the invocation path depends on.
//!
//! generating it by compiling REXRAP rather than assembling graph json is the reason these are cheap —
//! if the source is wrong the compiler says so here, rather than a malformed graph reaching the
//! VM at invocation time.

use super::*;

use runinator_models::packages::PackageResourceLimits;
use runinator_models::providers::{ParameterMetadata, ResultMetadata};
use runinator_models::types::RuninatorType;

fn entry() -> PackageCatalogEntry {
    PackageCatalogEntry {
        implementation: Default::default(),
        package_id: Uuid::from_u128(1),
        package_name: "image_tools".into(),
        namespace: None,
        version_id: Uuid::from_u128(2),
        version: 3,
        export_id: Uuid::from_u128(3),
        export_name: "resize".into(),
        artifact_digest: format!("sha256:{}", "a".repeat(64)),
        description: Some("resize an image".into()),
        input: vec![
            ParameterMetadata::required("source", RuninatorType::String),
            ParameterMetadata::optional("width", RuninatorType::Integer),
        ],
        output: vec![ResultMetadata::new("uri", RuninatorType::String)],
        provider: None,
        aliases: vec!["latest".into()],
    }
}

fn export() -> PackageExport {
    PackageExport {
        implementation: Default::default(),
        id: Uuid::from_u128(3),
        version_id: Uuid::from_u128(2),
        name: "resize".into(),
        handler: "src.images.resize".into(),
        description: Some("resize an image".into()),
        input: entry().input,
        output: entry().output,
        limits: PackageResourceLimits::default(),
    }
}

#[test]
fn generates_a_workflow_that_calls_the_pinned_version() {
    let definition = build_adapter_workflow(&entry(), &export()).expect("adapter compiles");

    assert_eq!(
        definition.name,
        "packages.adapter.00000000000000000000000000000003"
    );
    let action = definition
        .definition
        .nodes
        .iter()
        .find_map(|node| node.action.clone())
        .expect("an action node");

    // it goes through exactly the same lowering as an authored call, so it carries the same binding
    // — which is what makes the http path and the workflow path run identical code.
    assert_eq!(action.provider, "packages");
    assert_eq!(action.function, "invoke");
    let binding = action.package_binding.expect("a binding");
    assert_eq!(binding.version, 3);
    assert_eq!(binding.export_id, Uuid::from_u128(3));
    assert_eq!(
        action.required_labels.get("runner").map(String::as_str),
        Some("packages")
    );
}

#[test]
fn the_exports_declared_inputs_become_workflow_params() {
    let definition = build_adapter_workflow(&entry(), &export()).expect("adapter compiles");

    // so an http request body is validated against the same schema a workflow call is typed
    // against, rather than a second hand-maintained copy of it.
    let RuninatorType::Struct { fields, .. } = &definition.input_type else {
        panic!("expected a struct input, got {:?}", definition.input_type);
    };
    assert!(fields.contains_key("source"));
    assert!(fields.contains_key("width"));
}

#[test]
fn the_generated_workflow_is_marked_managed() {
    let definition = build_adapter_workflow(&entry(), &export()).expect("adapter compiles");

    assert!(is_adapter_workflow(&definition));
    assert_eq!(
        definition
            .definition
            .metadata
            .get("namespace")
            .and_then(Value::as_str),
        Some("packages")
    );
    // the export id is recorded so the invocation path can get back to what it stands for.
    assert_eq!(
        definition
            .definition
            .metadata
            .pointer("/package/export_id")
            .and_then(Value::as_str)
            .and_then(|raw| raw.parse::<Uuid>().ok()),
        Some(Uuid::from_u128(3))
    );
}

#[test]
fn an_authored_workflow_is_not_mistaken_for_an_adapter() {
    let mut definition = build_adapter_workflow(&entry(), &export()).expect("adapter compiles");
    definition.definition.metadata = Value::Object(Default::default());
    assert!(!is_adapter_workflow(&definition));
}

#[test]
fn an_export_with_no_inputs_still_compiles() {
    let mut entry = entry();
    entry.input = Vec::new();
    let mut export = export();
    export.input = Vec::new();

    // an empty `params { }` block is not valid rexrap, so the generator has to omit it entirely —
    // easy to get wrong, and it would take down publishing for any zero-argument export.
    let definition = build_adapter_workflow(&entry, &export).expect("adapter compiles");
    assert!(
        definition
            .definition
            .nodes
            .iter()
            .any(|node| node.action.is_some())
    );
}

#[test]
fn structural_input_types_are_preserved_without_degrading_to_any() {
    let mut entry = entry();
    entry.input = vec![ParameterMetadata::required(
        "options",
        RuninatorType::Array(Box::new(RuninatorType::String)),
    )];
    let mut export = export();
    export.input = entry.input.clone();

    let definition = build_adapter_workflow(&entry, &export).expect("adapter compiles");
    assert_eq!(
        definition.input_type,
        entry.action_metadata().unwrap().parameters_type()
    );
}

#[test]
fn adapter_identity_is_independent_of_movable_package_names() {
    let mut entry = entry();
    entry.namespace = Some("media".into());
    assert_eq!(
        adapter_workflow_name(&entry),
        "packages.adapter.00000000000000000000000000000003"
    );
    // and it still compiles, which is what proves the three-segment provider survives generation.
    let definition = build_adapter_workflow(&entry, &export()).expect("adapter compiles");
    assert_eq!(
        definition.name,
        "packages.adapter.00000000000000000000000000000003"
    );
}

#[test]
fn different_release_exports_never_share_an_adapter_name() {
    let first = entry();
    let mut second = entry();
    second.version = first.version + 1;
    second.export_id = Uuid::from_u128(4);

    assert_ne!(
        adapter_workflow_name(&first),
        adapter_workflow_name(&second)
    );
}

#[test]
fn optional_defaults_and_whole_input_survive_decompile_and_recompile() {
    let mut entry = entry();
    entry.input.push(
        ParameterMetadata::optional("env", RuninatorType::Map(Box::new(RuninatorType::String)))
            .with_default(runinator_models::json!({})),
    );
    let mut export = export();
    export.input = entry.input.clone();
    let definition = build_adapter_workflow(&entry, &export).unwrap();
    assert_eq!(
        definition.input_type,
        entry.action_metadata().unwrap().parameters_type()
    );
    let action = definition
        .definition
        .nodes
        .iter()
        .find_map(|node| node.action.as_ref())
        .unwrap();
    assert_eq!(
        action.configuration["input"],
        runinator_models::json!({"$ref":{"params":[]}})
    );
    let context = runinator_models::json!({"input":{"source":"a.png"}});
    let input =
        runinator_workflows::resolve_value_refs(&action.configuration["input"], &context).unwrap();
    assert_eq!(input, runinator_models::json!({"source":"a.png"}));
    assert!(input.get("width").is_none());
    let source = runinator_rexrap::decompile(&definition).unwrap();
    assert!(source.contains("...params"), "{source}");
    let mut roundtrip = runinator_rexrap::compile_str(
        &source,
        &runinator_rexrap::CompileOptions {
            packages: vec![entry.clone()],
            ..Default::default()
        },
    )
    .unwrap();
    stamp_managed(&mut roundtrip, &entry);
    assert_eq!(roundtrip.input_type, definition.input_type);
    assert_eq!(roundtrip.definition, definition.definition);
}
