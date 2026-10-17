//! covers `packages.<pkg>.<export>(...)`: how it lowers, what it pins, and that it round-trips.
//!
//! these live here rather than in the codegen crate because they are cross-stage by nature — the
//! call is typed by sema against a synthetic provider, rewritten by lowering, and rendered back by
//! decompile, and only this crate can see all three at once.

use super::*;

use runinator_models::packages::PackageCatalogEntry;
use runinator_models::providers::{ParameterMetadata, ResultMetadata};
use runinator_models::workflows::WorkflowDefinition;
use uuid::Uuid;

fn catalog_entry(version: i64) -> PackageCatalogEntry {
    PackageCatalogEntry {
        implementation: Default::default(),
        package_id: Uuid::from_u128(1),
        package_name: "image_tools".into(),
        namespace: None,
        version_id: Uuid::from_u128(100 + version as u128),
        version,
        export_id: Uuid::from_u128(200 + version as u128),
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

fn package_options(entries: Vec<PackageCatalogEntry>) -> CompileOptions {
    CompileOptions {
        packages: entries,
        workflow_signatures: test_workflow_signatures(),
        ..CompileOptions::default()
    }
}

const SOURCE: &str = r#"
workflow "Resize" {

    do {
        packages.image_tools.resize(source: "a.png", width: 320)
    }
}
"#;

fn compile_packages(src: &str, entries: Vec<PackageCatalogEntry>) -> WorkflowDefinition {
    compile_str(src, &package_options(entries)).expect("compile package export call")
}

fn action_of(definition: &WorkflowDefinition) -> runinator_models::workflows::WorkflowAction {
    definition
        .definition
        .nodes
        .iter()
        .find_map(|node| node.action.clone())
        .expect("an action node")
}

#[test]
fn lowers_to_the_one_provider_and_action_the_runtime_dispatches() {
    let action = action_of(&compile_packages(SOURCE, vec![catalog_entry(3)]));

    // the authored surface names a package and an export; the runtime has one provider with one
    // action, and the export is named by the binding.
    assert_eq!(action.provider, "packages");
    assert_eq!(action.function, "invoke");

    let binding = action.package_binding.expect("a binding");
    assert_eq!(binding.call_path(), "packages.image_tools.resize");
    assert_eq!(binding.version, 3);
    assert_eq!(
        binding.artifact_digest,
        format!("sha256:{}", "a".repeat(64))
    );
}

#[test]
fn typed_package_import_alias_resolves_to_the_catalogued_package() {
    let mut entry = catalog_entry(3);
    entry.package_name = "pdf".into();
    entry.namespace = Some("acme.shared".into());
    entry.export_name = "render".into();
    let source = r#"
workflow "Render" {
    import packages acme.shared.pdf as pdf

    do {
        pdf.render(source: "invoice.html")
    }
}
"#;

    let action = action_of(&compile_packages(source, vec![entry]));
    let binding = action.package_binding.expect("a binding");
    assert_eq!(action.provider, "packages");
    assert_eq!(action.function, "invoke");
    assert_eq!(binding.call_path(), "packages.acme.shared.pdf.render");
    assert_eq!(binding.version, 3);
}

#[test]
fn the_authored_arguments_become_the_handlers_input() {
    let action = action_of(&compile_packages(SOURCE, vec![catalog_entry(1)]));
    let input = action
        .configuration
        .as_value()
        .get("input")
        .cloned()
        .expect("configuration.input");

    // nested rather than flat so worker staging (`handler`, `package_path`, …) can share the
    // configuration without an author's argument of the same name colliding with it.
    assert_eq!(input.get("source").and_then(Value::as_str), Some("a.png"));
    assert_eq!(input.get("width").and_then(Value::as_i64), Some(320));
    assert!(action.configuration.as_value().get("source").is_none());
}

#[test]
fn an_unversioned_call_pins_the_newest_published_version() {
    let action = action_of(&compile_packages(
        SOURCE,
        vec![catalog_entry(1), catalog_entry(3), catalog_entry(2)],
    ));
    let binding = action.package_binding.expect("a binding");

    // resolved once, at compile time, and recorded. nothing re-resolves it afterwards, which is
    // exactly why moving an alias later cannot change what this workflow calls.
    assert_eq!(binding.version, 3);
}

#[test]
fn packaged_calls_are_routed_to_a_worker_that_can_run_them() {
    let action = action_of(&compile_packages(SOURCE, vec![catalog_entry(1)]));
    // running packaged code needs a container runtime, which not every worker has.
    assert_eq!(
        action.required_labels.get("runner").map(String::as_str),
        Some("packages")
    );
}

#[test]
fn an_explicit_runner_wins_over_the_default() {
    let src = r#"
workflow "Resize" {

    do {
        @runner("gpu")
        packages.image_tools.resize(source: "a.png")
    }
}
"#;
    let action = action_of(&compile_packages(src, vec![catalog_entry(1)]));
    // an operator who pinned a pool meant it.
    assert_eq!(
        action.required_labels.get("runner").map(String::as_str),
        Some("gpu")
    );
}

#[test]
fn calling_an_unpublished_package_is_a_compile_error() {
    let error = compile_str(SOURCE, &package_options(Vec::new()))
        .expect_err("an unknown package must not compile");
    let message = error.to_string();
    assert!(message.contains("image_tools"), "{message}");
}

#[test]
fn calling_an_unpublished_export_of_a_published_package_is_a_compile_error() {
    let src = r#"
workflow "Resize" {

    do {
        packages.image_tools.crop(source: "a.png")
    }
}
"#;
    let error = compile_str(src, &package_options(vec![catalog_entry(1)]))
        .expect_err("an unknown export must not compile");
    assert!(error.to_string().contains("crop"), "{error}");
}

#[test]
fn round_trips_through_decompile_without_a_catalog() {
    let first = compile_packages(SOURCE, vec![catalog_entry(3)]);
    let rexrap = decompile(&first).expect("decompile");

    // the binding carries the authored names, so rendering needs no catalog at all — which is what
    // keeps a definition decompiling the same way after its package is deleted.
    assert!(
        rexrap.contains("image_tools.resize("),
        "expected the authored call back, got:\n{rexrap}"
    );
    assert!(rexrap.contains("source: \"a.png\""), "{rexrap}");
    // the implicit runner label is lowering's, not the author's, so it must not reappear as one.
    assert!(!rexrap.contains("@runner(\"packages\")"), "{rexrap}");

    let second = compile_str(&rexrap, &package_options(vec![catalog_entry(3)]))
        .unwrap_or_else(|err| panic!("recompile failed: {err}\n--- decompiled ---\n{rexrap}"));
    assert_eq!(
        first.definition, second.definition,
        "round trip diverged\n--- decompiled ---\n{rexrap}"
    );
}

#[test]
fn decompiled_output_is_format_idempotent() {
    let compiled = compile_packages(SOURCE, vec![catalog_entry(3)]);
    let rexrap = decompile(&compiled).expect("decompile");
    // the editor pane regenerates through decompile, so a non-idempotent render makes the format
    // button silently rewrite the buffer on every save.
    let formatted = format_str(&rexrap).expect("format");
    assert_eq!(rexrap.trim(), formatted.trim());
}

#[test]
fn an_ordinary_action_is_untouched_by_any_of_this() {
    let src = r#"
workflow "Plain" {

    do {
        github.comments(token: "t", owner: "o", repo: "a", issue_number: "1")
    }
}
"#;
    let options = CompileOptions {
        providers: runinator_provider_catalog::metadata(),
        ..package_options(vec![catalog_entry(1)])
    };
    let action = action_of(&compile_str(src, &options).expect("compile"));
    assert_eq!(action.provider, "github");
    assert_eq!(action.function, "comments");
    assert!(action.package_binding.is_none());
    assert!(action.required_labels.is_empty());
    // arguments stay flat in the configuration, exactly as before package exports existed.
    assert_eq!(
        action
            .configuration
            .as_value()
            .get("repo")
            .and_then(Value::as_str),
        Some("a")
    );
}

#[test]
fn a_compensating_packaged_call_is_bound_too() {
    let src = r#"
workflow "Resize" {

    do {
        packages.image_tools.resize(source: "a.png")
            compensate packages.image_tools.resize(source: "b.png")
    }
}
"#;
    let definition = compile_packages(src, vec![catalog_entry(2)]);
    let compensation = definition
        .definition
        .nodes
        .iter()
        .find_map(|node| node.compensation.clone())
        .expect("a compensation action");

    // easy to miss: compensation lowers through its own path, and a compensating packaged call is
    // as much a packaged call as the forward one.
    assert_eq!(compensation.provider, "packages");
    assert_eq!(compensation.function, "invoke");
    assert_eq!(
        compensation.package_binding.map(|binding| binding.version),
        Some(2)
    );

    let rexrap = decompile(&definition).expect("decompile compensation");
    assert!(
        rexrap.contains("compensate image_tools.resize("),
        "{rexrap}"
    );
    compile_str(&rexrap, &package_options(vec![catalog_entry(2)]))
        .expect("strict decompiled compensation recompiles");
}

#[test]
fn the_synthetic_provider_types_the_call_against_the_published_signature() {
    let options = package_options(vec![catalog_entry(1)]);
    let providers = options.package_providers().unwrap();

    // the promoted name, the exact `@1` selector, and the `@latest` selector.
    assert_eq!(providers.len(), 3);
    assert_eq!(providers[0].name, "packages.image_tools");
    assert!(
        providers
            .iter()
            .any(|provider| provider.name == "packages.image_tools@latest")
    );
    assert_eq!(providers[0].actions.len(), 1);
    assert_eq!(providers[0].actions[0].function_name, "resize");
    // packaged code runs a container, so it can never be evaluated in the reducer.
    assert!(!providers[0].actions[0].pure);
}

fn unpromoted(version: i64) -> PackageCatalogEntry {
    let mut entry = catalog_entry(version);
    entry.aliases.clear();
    entry
}

const LATEST_SOURCE: &str = r#"
workflow "Resize" {
    import packages image_tools @revision(latest) as images

    do {
        images.resize(source: "a.png", width: 320)
    }
}
"#;

#[test]
fn latest_package_import_binds_the_promoted_release_and_keeps_its_intent() {
    let definition = compile_packages(LATEST_SOURCE, vec![catalog_entry(2), unpromoted(5)]);
    let binding = action_of(&definition).package_binding.expect("a binding");
    assert_eq!(binding.version, 2, "latest follows the promoted alias");

    let import = &graph_value(&definition)["metadata"]["rexrap"]["imports"][0];
    assert_eq!(import["selector"], "latest");
    assert_eq!(import["revision"], 2);

    let decompiled = decompile(&definition).expect("decompile");
    assert!(
        decompiled.contains("import packages image_tools @revision(latest) as images"),
        "{decompiled}"
    );
    // re-applying after the alias moves re-pins rather than freezing the earlier release.
    let mut promoted = catalog_entry(5);
    promoted.aliases = vec![runinator_models::packages::DEFAULT_ALIAS.into()];
    let repinned = compile_packages(&decompiled, vec![unpromoted(2), promoted]);
    assert_eq!(
        action_of(&repinned)
            .package_binding
            .map(|binding| binding.version),
        Some(5)
    );
}

#[test]
fn an_exact_package_pin_stays_frozen_across_decompile() {
    let source = LATEST_SOURCE.replace("@revision(latest)", "@revision(2)");
    let definition = compile_packages(&source, vec![catalog_entry(2), unpromoted(5)]);
    let decompiled = decompile(&definition).expect("decompile");
    assert!(
        decompiled.contains("@revision(2) as images"),
        "{decompiled}"
    );
    let import = &graph_value(&definition)["metadata"]["rexrap"]["imports"][0];
    assert!(import.get("selector").is_none(), "{import}");
}

#[test]
fn incomplete_explicit_provider_contracts_fail_compilation() {
    let mut entry = overridden_entry(4);
    entry.provider.as_mut().unwrap().actions.clear();
    let options = package_options(vec![entry]);
    assert!(options.package_providers().is_err());
    assert!(options.all_providers().is_err());
    assert!(options.package_version_providers().is_err());
    let error = compile_str(SOURCE, &options).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("does not declare export 'resize'")
    );
}

#[test]
fn several_versions_of_one_export_present_as_a_single_action() {
    let options = package_options(vec![catalog_entry(1), catalog_entry(3), catalog_entry(2)]);
    let providers = options.package_providers().unwrap();

    // the type checker must see exactly what lowering will bind: one action, the newest version.
    assert_eq!(providers[0].actions.len(), 1);
    assert_eq!(
        options
            .resolve_package("packages.image_tools", "resize")
            .map(|entry| entry.version),
        Some(3)
    );
}

#[test]
fn package_contracts_replace_registered_effects_and_preserve_pure_intrinsics() {
    let mut entry = catalog_entry(2);
    entry.namespace = Some("tests".into());
    let name = entry.canonical_provider_name();
    let mut intrinsic =
        runinator_models::providers::ActionMetadata::new("intrinsic", "pure helper");
    intrinsic.pure = true;
    let options = CompileOptions {
        providers: vec![ProviderMetadata {
            name: name.clone(),
            actions: vec![
                runinator_models::providers::ActionMetadata::new("obsolete", "retired effect"),
                intrinsic,
            ],
            metadata: Default::default(),
        }],
        packages: vec![entry],
        ..Default::default()
    };
    let providers = options.all_providers().unwrap();
    let promoted: Vec<_> = providers
        .iter()
        .filter(|provider| provider.name == name)
        .collect();
    assert_eq!(promoted.len(), 1);
    assert_eq!(
        promoted[0]
            .actions
            .iter()
            .map(|action| action.function_name.as_str())
            .collect::<Vec<_>>(),
        ["resize", "intrinsic"]
    );
}

#[test]
fn a_namespaced_package_keeps_its_namespace_in_the_call_path() {
    let mut entry = catalog_entry(1);
    entry.namespace = Some("media".into());
    let src = r#"
workflow "Resize" {

    do {
        packages.media.image_tools.resize(source: "a.png")
    }
}
"#;
    let action = action_of(&compile_packages(src, vec![entry]));
    assert_eq!(
        action.package_binding.map(|binding| binding.call_path()),
        Some("packages.media.image_tools.resize".to_string())
    );
}

#[test]
fn a_package_catalog_alone_does_not_make_a_compile_strict() {
    // sema is permissive about unknown actions when no provider catalog was supplied, which is what
    // lets a pack compile offline. the synthetic `packages.<pkg>` providers are derived from the
    // caller's function list, so counting them as a catalog would silently reject every ordinary
    // action in any pack that gained one package export.
    let src = r#"
workflow "Plain" {

    do {
        some_unknown_provider.some_action(a: 1)
    }
}
"#;
    compile_str(src, &package_options(vec![catalog_entry(1)]))
        .expect("an unknown provider stays permissive when only functions were supplied");

    // and with a real catalog present it is strict again, as it always was.
    let options = CompileOptions {
        providers: runinator_provider_catalog::metadata(),
        ..package_options(vec![catalog_entry(1)])
    };
    compile_str(src, &options).expect_err("a real catalog still rejects an unknown action");
}

#[test]
fn a_hyphenated_package_name_is_callable() {
    // manifests allow `-` in a package name (`image-tools` is the checked-in example), so the call
    // path has to survive it. this is the one character that could plausibly parse as an operator.
    let mut entry = catalog_entry(1);
    entry.package_name = "image-tools".into();
    let src = r#"
workflow "Resize" {

    do {
        packages.image-tools.resize(source: "a.png")
    }
}

"#;
    let action = action_of(&compile_packages(src, vec![entry]));
    assert_eq!(
        action.package_binding.map(|binding| binding.call_path()),
        Some("packages.image-tools.resize".to_string())
    );
}

#[test]
fn default_calls_follow_promotion_and_explicit_imports_survive_promotion_changes() {
    let mut old = catalog_entry(1);
    let mut promoted = catalog_entry(2);
    let mut newest = catalog_entry(3);
    old.aliases.clear();
    newest.aliases.clear();
    let first = compile_packages(SOURCE, vec![newest.clone(), old.clone(), promoted.clone()]);
    assert_eq!(action_of(&first).package_binding.unwrap().version, 2);
    let source = decompile(&first).unwrap();
    assert!(source.contains("@revision(2)"), "{source}");
    promoted.aliases.clear();
    newest.aliases.push("latest".into());
    let second = compile_packages(&source, vec![old, promoted, newest]);
    assert_eq!(first.definition, second.definition);
}

fn overridden_entry(version: i64) -> PackageCatalogEntry {
    let mut entry = catalog_entry(version);
    entry.namespace = Some("runinator.builtin".into());
    entry.package_name = "http".into();
    entry.provider = Some(runinator_models::providers::ProviderMetadata {
        name: "http".into(),
        actions: vec![entry.action_metadata().unwrap()],
        metadata: Default::default(),
    });
    entry
}

#[test]
fn provider_override_and_canonical_import_have_the_same_immutable_binding() {
    let entry = overridden_entry(4);
    let authored = compile_packages(
        r#"workflow "Provider" { do { http.resize(source: "a.png") compensate http.resize(source: "b.png") } }"#,
        vec![entry.clone()],
    );
    let canonical = compile_packages(
        r#"workflow "Provider" { import packages runinator.builtin.http @revision(4) as native_http do { native_http.resize(source: "a.png") } }"#,
        vec![entry.clone()],
    );
    let binding = action_of(&authored).package_binding.unwrap();
    assert_eq!(binding, action_of(&canonical).package_binding.unwrap());
    assert_eq!(binding.authoring_provider.as_deref(), Some("http"));
    let text = decompile(&authored).unwrap();
    assert!(
        text.contains("import packages runinator.builtin.http @revision(4)"),
        "{text}"
    );
    let mut promoted = overridden_entry(5);
    promoted.aliases.push("latest".into());
    let mut original = entry;
    original.aliases.clear();
    let recompiled = compile_packages(&text, vec![original, promoted]);
    assert_eq!(authored.definition, recompiled.definition);
}

#[test]
fn multiple_versions_of_one_package_round_trip_with_separate_exact_imports() {
    let mut old = catalog_entry(1);
    old.aliases.clear();
    let newer = catalog_entry(2);
    let source = r#"workflow "Versions" {
        import packages image_tools @revision(1) as previous
        import packages image_tools @revision(2) as current
        do { previous.resize(source: "a.png") compensate current.resize(source: "b.png") }
    }"#;
    let first = compile_packages(source, vec![old.clone(), newer.clone()]);
    let text = decompile(&first).unwrap();
    assert!(
        text.contains("image_tools @revision(1) as previous"),
        "{text}"
    );
    assert!(
        text.contains("image_tools @revision(2) as current"),
        "{text}"
    );
    let mut latest = catalog_entry(3);
    latest.aliases.push("latest".into());
    let second = compile_packages(&text, vec![old, newer, latest]);
    assert_eq!(first.definition, second.definition);
}

#[test]
fn invocation_package_lookup_names_do_not_leak_into_immutable_bindings() {
    let entry = overridden_entry(2);
    let source = r#"workflow "Compute" {
        import packages runinator.builtin.http @revision(2) as native_http
        do { compute { return native_http.resize(source: "a.png") } }
    }"#;
    let first = compile_packages(source, vec![entry.clone()]);
    let invocation = first
        .definition
        .nodes
        .iter()
        .find(|node| node.kind == runinator_models::workflows::WorkflowNodeKind::Invocation)
        .unwrap();
    let module: runinator_models::invocation::InvocationModule =
        invocation.parameters["module"].decode().unwrap();
    let target = module
        .entry
        .instructions
        .iter()
        .find_map(|instruction| match instruction {
            runinator_models::invocation::InvocationInstruction::Call {
                target: runinator_models::invocation::CallableTarget::Packaged { binding },
                ..
            } => Some(binding),
            _ => None,
        })
        .expect("immutable package invocation");
    assert_eq!(target, &entry.binding());
    assert_eq!(target.authoring_provider.as_deref(), Some("http"));
    let text = decompile(&first).unwrap();
    let mut newer = overridden_entry(3);
    newer.aliases.push("latest".into());
    let mut old = entry;
    old.aliases.clear();
    let second = compile_packages(&text, vec![old, newer]);
    assert_eq!(first.definition, second.definition, "{text}");
}

#[test]
fn implicit_workspace_checkpoint_keeps_its_release_when_promotions_change() {
    let mut checkpoint = overridden_entry(1);
    checkpoint.package_name = "workspace".into();
    checkpoint.export_name = "checkpoint".into();
    checkpoint.input.clear();
    checkpoint.output.clear();
    checkpoint.provider = Some(runinator_models::providers::ProviderMetadata {
        name: "workspace".into(),
        actions: vec![runinator_models::providers::ActionMetadata::new(
            "checkpoint",
            "save",
        )],
        metadata: Default::default(),
    });
    let first = compile_packages(
        r#"workflow "Workspace" { workspace { key: "repo" } do { wait 1s } }"#,
        vec![checkpoint.clone()],
    );
    let pinned: runinator_models::packages::PackageBinding =
        first.definition.metadata["execution_packages"]["workspace.checkpoint"]
            .decode()
            .unwrap();
    assert_eq!(pinned, checkpoint.binding());
    let text = decompile(&first).unwrap();
    assert!(
        text.contains("@revision(1) as execution_workspace_checkpoint"),
        "{text}"
    );
    let mut newer = checkpoint.clone();
    newer.version = 2;
    newer.version_id = Uuid::from_u128(102);
    newer.export_id = Uuid::from_u128(202);
    checkpoint.aliases.clear();
    let second = compile_packages(&text, vec![checkpoint, newer]);
    assert_eq!(first.definition, second.definition, "{text}");
}

#[test]
fn compute_package_arguments_keep_names_and_omit_optional_holes() {
    let mut entry = catalog_entry(1);
    entry.input = vec![
        ParameterMetadata::required("source", RuninatorType::String),
        ParameterMetadata::optional("width", RuninatorType::Integer),
        ParameterMetadata::required("format", RuninatorType::String),
    ];
    let source = r#"workflow "Named" {
        import packages image_tools @revision(1) as images
        do { compute { return images.resize("a.png", format: "webp") } }
    }"#;
    let first = compile_packages(source, vec![entry.clone()]);
    let invocation = first
        .definition
        .nodes
        .iter()
        .find(|node| node.kind == runinator_models::workflows::WorkflowNodeKind::Invocation)
        .unwrap();
    let module = invocation.parameters["module"].decode().unwrap();
    let catalog = runinator_compute::CallableCatalog::builtin();
    let step = runinator_compute::start(
        &module,
        &runinator_compute::VmEnv::pure(&Value::Null, &catalog),
    );
    let runinator_models::invocation::InvocationStep::Yield { effect, .. } = step else {
        panic!("expected package yield: {step:?}");
    };
    assert_eq!(
        effect.to_parameters(),
        runinator_models::json!({"source":"a.png", "format":"webp"})
    );
    assert_eq!(
        effect.target,
        runinator_models::invocation::CallableTarget::Packaged {
            binding: entry.binding()
        }
    );
    let text = decompile(&first).unwrap();
    assert!(
        text.contains("source: \"a.png\", format: \"webp\""),
        "{text}"
    );
    let second = compile_packages(&text, vec![entry]);
    assert_eq!(first.definition, second.definition, "{text}");
}

#[test]
fn compute_package_calls_reject_wrong_types_and_missing_required_named_parameters() {
    let mut entry = catalog_entry(1);
    entry
        .input
        .push(ParameterMetadata::required("format", RuninatorType::String));
    for (call, expected) in [
        ("images.resize(source: 7, format: \"webp\")", "source"),
        ("images.resize(source: \"a.png\")", "format"),
    ] {
        let source = format!(
            "workflow \"Invalid\" {{ import packages image_tools @revision(1) as images do {{ compute {{ return {call} }} }} }}"
        );
        let error = compile_str(&source, &package_options(vec![entry.clone()]))
            .expect_err("invalid package parameters");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn whole_workflow_input_spreads_preserve_omissions_defaults_and_exact_releases() {
    let mut entry = catalog_entry(1);
    entry.input.push(
        ParameterMetadata::optional("env", RuninatorType::Map(Box::new(RuninatorType::String)))
            .with_default(runinator_models::json!({})),
    );
    let source = r#"workflow "Whole" {
        params {source: string, width?: integer, env?: map<string> = {}}
        import packages image_tools @revision(1) as images
        do { images.resize(...params) compensate images.resize(...params) }
    }"#;
    let first = compile_packages(source, vec![entry.clone()]);
    assert_eq!(
        first.input_type,
        entry.action_metadata().unwrap().parameters_type()
    );
    let action = action_of(&first);
    assert_eq!(
        action.configuration["input"],
        runinator_models::json!({"$ref":{"params":[]}})
    );
    let context = runinator_models::json!({"input":{"source":"a.png"}});
    let input =
        runinator_workflows::resolve_value_refs(&action.configuration["input"], &context).unwrap();
    assert_eq!(input, runinator_models::json!({"source":"a.png"}));
    let text = decompile(&first).unwrap();
    assert!(text.contains("env: map<string> = {}"), "{text}");
    assert_eq!(text.matches("...params").count(), 2, "{text}");
    let second = compile_packages(&text, vec![entry]);
    assert_eq!(first.input_type, second.input_type);
    assert_eq!(first.definition, second.definition);
    assert_eq!(format_str(&text).unwrap().trim(), text.trim());
}

#[test]
fn whole_input_spreads_reject_optional_required_fields_and_wrong_types() {
    for fields in ["source?: string", "source: integer", "width: integer"] {
        let source = format!(
            "workflow \"Invalid\" {{ params {{{fields}}} import packages image_tools @revision(1) as images do {{images.resize(...params)}} }}"
        );
        let error = compile_str(&source, &package_options(vec![catalog_entry(1)]))
            .expect_err("whole-input contract mismatch");
        assert!(error.to_string().contains("source"), "{error}");
    }
}

#[test]
fn static_header_aliases_keep_their_existing_spread_semantics() {
    let source = r#"workflow "Alias" {
        import packages image_tools @revision(1) as images
        alias params = {source: "a.png"}
        do {images.resize(...params)}
    }"#;
    let first = compile_packages(source, vec![catalog_entry(1)]);
    assert_eq!(
        action_of(&first).configuration["input"],
        runinator_models::json!({"source":"a.png"})
    );
    let text = decompile(&first).unwrap();
    let second = compile_packages(&text, vec![catalog_entry(1)]);
    assert_eq!(first.definition, second.definition);
}

fn std_entry(version: i64) -> PackageCatalogEntry {
    let action = runinator_compute::intrinsic_catalog()
        .into_iter()
        .find(|action| action.function_name == "http_get")
        .unwrap();
    PackageCatalogEntry {
        implementation: Default::default(),
        package_id: Uuid::from_u128(10_000),
        package_name: "std".into(),
        namespace: Some("runinator.builtin".into()),
        version_id: Uuid::from_u128(10_100 + version as u128),
        version,
        export_id: Uuid::from_u128(10_200 + version as u128),
        export_name: "http_get".into(),
        artifact_digest: format!("sha256:{}", "a".repeat(64)),
        description: action.description.clone(),
        input: action.parameters.clone(),
        output: action.results.clone(),
        provider: Some(runinator_models::providers::ProviderMetadata {
            name: "std".into(),
            actions: vec![action],
            metadata: Default::default(),
        }),
        aliases: vec!["latest".into()],
    }
}

fn invocation_module(
    definition: &WorkflowDefinition,
) -> runinator_models::invocation::InvocationModule {
    definition
        .definition
        .nodes
        .iter()
        .find(|node| node.kind == runinator_models::workflows::WorkflowNodeKind::Invocation)
        .unwrap()
        .parameters["module"]
        .decode()
        .unwrap()
}

#[test]
fn durable_std_calls_keep_distinct_exact_releases_after_promotion_and_round_trip() {
    let mut old = std_entry(1);
    old.aliases.clear();
    let promoted = std_entry(2);
    let source = r#"workflow "Std Releases" {
        import packages runinator.builtin.std @revision(1) as previous
        do { compute {
            let old = previous.http_get(url: "https://old.test")
            return std.exec.http_get("https://new.test")
        } }
    }"#;
    let first = compile_packages(source, vec![old.clone(), promoted.clone()]);
    let module = invocation_module(&first);
    let versions: Vec<_> = module
        .entry
        .instructions
        .iter()
        .filter_map(|instruction| match instruction {
            runinator_models::invocation::InvocationInstruction::Call {
                target: runinator_models::invocation::CallableTarget::Packaged { binding },
                ..
            } => Some(binding.version),
            _ => None,
        })
        .collect();
    assert_eq!(versions, vec![1, 2]);
    let text = decompile(&first).unwrap();
    assert!(text.contains("@revision(1) as previous"), "{text}");
    assert!(text.contains("@revision(2)"), "{text}");
    let mut prior = promoted;
    prior.aliases.clear();
    let second = compile_packages(&text, vec![old, prior, std_entry(3)]);
    assert_eq!(first.definition, second.definition, "{text}");
}

#[test]
fn durable_std_calls_use_the_promoted_contract_for_typing_and_named_omissions() {
    let mut entry = std_entry(2);
    entry.input[0].ty = RuninatorType::Integer;
    entry.input.push(ParameterMetadata::required(
        "credential",
        RuninatorType::String,
    ));
    entry.provider.as_mut().unwrap().actions[0].parameters = entry.input.clone();
    let source = r#"workflow "Std Contract" {
        do { compute { return std.exec.http_get(url: 7, credential: "token") } }
    }"#;
    let definition = compile_packages(source, vec![entry.clone()]);
    let module = invocation_module(&definition);
    let catalog = runinator_compute::CallableCatalog::builtin();
    let runinator_models::invocation::InvocationStep::Yield { effect, .. } =
        runinator_compute::start(
            &module,
            &runinator_compute::VmEnv::pure(&Value::Null, &catalog),
        )
    else {
        panic!("package call must yield")
    };
    assert_eq!(
        effect.to_parameters(),
        runinator_models::json!({"url":7,"credential":"token"})
    );
    let error = compile_str(
        &source.replace("url: 7", "url: \"wrong\""),
        &package_options(vec![entry]),
    )
    .expect_err("promoted contract must reject the static intrinsic's old type");
    assert!(error.to_string().contains("url"), "{error}");
}

#[test]
fn durable_std_calls_in_retained_user_functions_use_exact_imports() {
    let source = r#"fn fetch(url: string) -> any = {
        let response = std.exec.http_get(url)
        return response
    }
    workflow "Std Helper" {
        params {url: string}
        do { compute { return fetch(params.url) } }
    }"#;
    let first = compile_packages(source, vec![std_entry(2)]);
    assert_eq!(
        first.definition.metadata["functions"][0]["program"][0]["value"]["$call"],
        Value::from("packages.runinator.builtin.std@2.http_get")
    );
    let text = decompile(&first).unwrap();
    let mut prior = std_entry(2);
    prior.aliases.clear();
    let second = compile_packages(&text, vec![prior, std_entry(3)]);
    assert_eq!(first.definition, second.definition, "{text}");
}

#[test]
fn unused_retained_package_functions_have_exact_imports_without_invocation_nodes() {
    let source = r#"fn fetch(url: string) -> any = std.exec.http_get(url)
    workflow "Unused Helper" { do { wait 1s } }"#;
    let first = compile_packages(source, vec![std_entry(2)]);
    assert!(
        !first
            .definition
            .nodes
            .iter()
            .any(|node| node.kind == runinator_models::workflows::WorkflowNodeKind::Invocation)
    );
    let text = decompile(&first).unwrap();
    assert!(text.contains("@revision(2)"), "{text}");
    let mut prior = std_entry(2);
    prior.aliases.clear();
    let second = compile_packages(&text, vec![prior, std_entry(3)]);
    assert_eq!(first.definition, second.definition, "{text}");
}

#[test]
fn lexical_callable_shadows_do_not_rebind_std_packages() {
    let source = r#"workflow "Local Callable" {
        import std.exec
        do { compute {
            let remote = http_get("https://remote.test")
            let http_get = (url) => url
            let local = http_get("local")
            return local
        } }
    }"#;
    let first = compile_packages(source, vec![std_entry(2)]);
    let module = invocation_module(&first);
    assert_eq!(
        module
            .entry
            .instructions
            .iter()
            .filter(|instruction| matches!(
                instruction,
                runinator_models::invocation::InvocationInstruction::Call {
                    target: runinator_models::invocation::CallableTarget::Packaged { .. },
                    ..
                }
            ))
            .count(),
        1
    );
    assert!(module.entry.instructions.iter().any(|instruction| matches!(
        instruction,
        runinator_models::invocation::InvocationInstruction::Apply { .. }
    )));
    let catalog = runinator_compute::CallableCatalog::builtin();
    let environment = runinator_compute::VmEnv::pure(&Value::Null, &catalog);
    let runinator_models::invocation::InvocationStep::Yield { continuation, .. } =
        runinator_compute::start(&module, &environment)
    else {
        panic!("one remote effect must yield")
    };
    assert!(
        matches!(runinator_compute::resume(&module, *continuation, runinator_models::invocation::InvocationEffectResult::ok(Value::Null), &environment), runinator_models::invocation::InvocationStep::Complete {value} if value == "local")
    );
    let text = decompile(&first).unwrap();
    let second = compile_packages(&text, vec![std_entry(2)]);
    assert_eq!(first.definition, second.definition, "{text}");
}

#[test]
fn implementation_metadata_survives_compilation_and_decompilation() {
    let mut entry = catalog_entry(3);
    entry.implementation = runinator_models::packages::PackageExportImplementation::InlineCode;
    let first = compile_packages(SOURCE, vec![entry.clone()]);
    assert_eq!(
        action_of(&first).package_binding.unwrap().implementation,
        entry.implementation
    );
    let source = decompile(&first).unwrap();
    let second = compile_packages(&source, vec![entry]);
    assert_eq!(first.definition, second.definition);
}

fn std_code_entry() -> PackageCatalogEntry {
    let mut action = runinator_compute::intrinsic_catalog()
        .into_iter()
        .find(|action| action.function_name == "http_get")
        .unwrap();
    action.function_name = "code".into();
    action.parameters = vec![
        ParameterMetadata::required("language", RuninatorType::String),
        ParameterMetadata::required("source", RuninatorType::String),
    ];
    let mut entry = std_entry(13);
    entry.implementation = runinator_models::packages::PackageExportImplementation::InlineCode;
    entry.export_name = "code".into();
    entry.input = action.parameters.clone();
    entry.provider = Some(runinator_models::providers::ProviderMetadata {
        name: "std".into(),
        actions: vec![action],
        metadata: Default::default(),
    });
    entry
}

#[test]
fn package_bound_foreign_compute_decompiles_from_its_handler_input() {
    let src = r#"
        workflow "Bound Foreign Compute" v1 {

            do {
                let result: { answer: integer } = compute "python" ```
def main(context):
    return {"answer": 42}
```
            }
        }
    "#;
    let first = compile_packages(src, vec![std_code_entry()]);
    let action = action_of(&first);
    assert!(
        action.package_binding.is_some(),
        "std.code must bind to its package"
    );
    assert_eq!(
        action.configuration.get("input").unwrap()["language"],
        "python"
    );

    let text = decompile(&first).expect("decompile a bound foreign compute");
    assert!(text.contains("compute \"python\""), "{text}");
    assert!(text.contains("return {\"answer\": 42}"), "{text}");
    let second = compile_packages(&text, vec![std_code_entry()]);
    assert_eq!(first.definition, second.definition, "{text}");
}

const BOUND_COMPUTE: &str = r#"
    workflow "Bound Compute" v1 {

        do {
            let result = compute "python" ```
def main(context):
    return 1
```
        }
    }
"#;

#[test]
fn foreign_compute_skips_a_promoted_release_that_predates_inline_code() {
    let mut legacy = std_code_entry();
    legacy.implementation = Default::default();
    legacy.version = 1;
    legacy.version_id = Uuid::from_u128(20_001);
    legacy.export_id = Uuid::from_u128(20_002);
    let mut inline = std_code_entry();
    inline.aliases = Vec::new();
    let definition = compile_packages(BOUND_COMPUTE, vec![legacy, inline.clone()]);
    let binding = action_of(&definition).package_binding.unwrap();
    assert_eq!(binding.export_id, inline.export_id);
    assert_eq!(
        binding.implementation,
        runinator_models::packages::PackageExportImplementation::InlineCode
    );
}

#[test]
fn foreign_compute_never_binds_a_handler_std_code_release() {
    let mut legacy = std_code_entry();
    legacy.implementation = Default::default();
    let error = compile_str(BOUND_COMPUTE, &package_options(vec![legacy])).unwrap_err();
    assert!(error.to_string().contains("std.code"), "{error}");
}
