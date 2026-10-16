use super::*;
use uuid::Uuid;

fn catalog() -> Vec<PackageCatalogEntry> {
    let provider: runinator_models::providers::ProviderMetadata =
        serde_json::from_value(serde_json::json!({"name":"http", "actions":[]})).unwrap();
    [2, 1]
        .into_iter()
        .map(|version| PackageCatalogEntry {
            implementation: Default::default(),
            package_id: Uuid::from_u128(1),
            package_name: "http".into(),
            namespace: Some("runinator.builtin".into()),
            version_id: Uuid::from_u128(version as u128 + 1),
            version,
            export_id: Uuid::from_u128(version as u128 + 3),
            export_name: "request".into(),
            artifact_digest: "sha256:baseline".into(),
            description: None,
            input: vec![
                runinator_models::providers::ParameterMetadata::required(
                    "url",
                    runinator_models::types::RuninatorType::String,
                ),
                runinator_models::providers::ParameterMetadata::required(
                    "headers",
                    runinator_models::types::RuninatorType::String,
                ),
            ],
            output: vec![],
            aliases: if version == 2 {
                vec!["latest".into()]
            } else {
                vec![]
            },
            provider: Some(provider.clone()),
        })
        .collect()
}

#[test]
fn native_calls_pin_baseline_and_leave_user_input_untouched() {
    let mut value = serde_json::json!({"provider":"http", "function":"request", "configuration": {
        "function_binding":"user data", "provider":"http", "function":"request"
    }, "required_labels":{"runner":"operator-pool"}});
    let input = value["configuration"].clone();
    PackageCutover::new(&catalog()).rewrite(&mut value).unwrap();
    assert_eq!(value["provider"], "packages");
    assert_eq!(value["function"], "invoke");
    assert_eq!(value["package_binding"]["version"], 1);
    assert_eq!(value["configuration"]["input"], input);
    assert_eq!(value["required_labels"]["runner"], "operator-pool");
    let before = value.clone();
    PackageCutover::new(&catalog()).rewrite(&mut value).unwrap();
    assert_eq!(before, value, "rewriting a migrated call is idempotent");
}

#[test]
fn function_bindings_retain_exact_immutable_identity_and_labels_migrate() {
    let binding = catalog()[0].binding();
    let mut value = serde_json::json!({"provider":"functions", "function":"invoke", "input":{"input":{}},
        "function_binding":binding,"required_labels":{"runner":"functions"}});
    PackageCutover::new(&[]).rewrite(&mut value).unwrap();
    assert_eq!(
        value["package_binding"],
        serde_json::to_value(binding).unwrap()
    );
    assert!(value.get("function_binding").is_none());
    assert_eq!(value["required_labels"]["runner"], "packages");
    assert_eq!(value["input"], serde_json::json!({"input":{}}));
}

#[test]
fn compute_calls_and_dispatch_targets_migrate_without_rewriting_constants_or_results() {
    let mut value = serde_json::json!({"instructions":[
        {"op":"call","target":{"kind":"provider","provider":"http","function":"request"},"argc":1},
        {"op":"const","value":{"provider":"http","function":"request","function_binding":"data"}}
    ],"result":{"provider":"http","function":"request"},"target":{"kind":"labels","selector":{"runner":"functions"}}});
    let before = value.clone();
    PackageCutover::new(&catalog()).rewrite(&mut value).unwrap();
    assert_eq!(value["instructions"][0]["target"]["kind"], "packaged");
    assert_eq!(value["instructions"][0]["target"]["binding"]["version"], 1);
    assert_eq!(
        value["instructions"][0]["names"],
        serde_json::json!(["url"])
    );
    assert_eq!(value["instructions"][1], before["instructions"][1]);
    assert_eq!(value["result"], before["result"]);
    assert_eq!(value["target"]["selector"]["runner"], "packages");
}

#[test]
fn legacy_setup_is_a_single_cached_prepare_step() {
    let mut value = serde_json::json!({"runtime":"python3.13", "setup_script":"pip install example", "prepare":[["next"]]});
    PackageCutover::rewrite_runtime(&mut value).unwrap();
    assert_eq!(
        value["prepare"],
        serde_json::json!([["sh", "-eu", "-c", "pip install example"], ["next"]])
    );
    assert!(value.get("setup_script").is_none());
    let before = value.clone();
    PackageCutover::rewrite_runtime(&mut value).unwrap();
    assert_eq!(before, value);
}

#[test]
fn foreign_setup_keeps_bash_syntax_during_the_explicit_upgrade() {
    let script = r#"values=(installed prepared); [[ ${values[1]} == prepared ]]; printf '%s' "${values[0]}""#;
    let mut setting = serde_json::json!({"image":"python:3.13", "setup_script":script});
    PackageCutover::rewrite_runtime_setting(&mut setting).unwrap();
    assert_eq!(
        setting["prepare"],
        serde_json::json!([["bash", "-eu", "-c", script]])
    );
    #[cfg(unix)]
    {
        let command = setting["prepare"][0]
            .as_array()
            .unwrap()
            .iter()
            .map(|part| part.as_str().unwrap())
            .collect::<Vec<_>>();
        let output = std::process::Command::new(command[0])
            .args(&command[1..])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.stdout, b"installed");
    }
}

#[test]
fn revision_pin_references_upgrade_but_user_metadata_does_not() {
    let mut cutover = PackageCutover::new(&[]);
    cutover.digests.insert("old".into(), "new".into());
    let mut value = serde_json::json!({"request":{"type":"child_run","workflow_revision_digest":"old"},
        "metadata":{"revision_digest":"old"},"input":{"revision_digest":"old"}});
    cutover.rewrite(&mut value).unwrap();
    assert_eq!(value["request"]["workflow_revision_digest"], "new");
    assert_eq!(value["metadata"]["revision_digest"], "old");
}

#[test]
fn compiled_compute_and_runtime_overrides_migrate_in_their_owned_locations() {
    let mut document = serde_json::json!({"nodes":[{"kind":"invocation", "parameters":{"module":{"version":1,"entry":{"instructions":[
        {"op":"call","target":{"kind":"provider","provider":"http","function":"request"},"argc":0}
    ]}},"untouched":{"provider":"http","function":"request"}}}],"locals":{"config":{"foreign_languages":{"python":{"setup_script":"install"}}},
        "input":{"runtime":{"setup_script":"user data"}}}});
    PackageCutover::new(&catalog())
        .rewrite(&mut document)
        .unwrap();
    assert_eq!(
        document["nodes"][0]["parameters"]["module"]["entry"]["instructions"][0]["target"]["kind"],
        "packaged"
    );
    assert_eq!(
        document["nodes"][0]["parameters"]["untouched"]["provider"],
        "http"
    );
    assert_eq!(
        document["locals"]["config"]["foreign_languages"]["python"]["prepare"],
        serde_json::json!([["bash", "-eu", "-c", "install"]])
    );
    assert_eq!(
        document["locals"]["input"]["runtime"]["setup_script"],
        "user data"
    );
    let mut effect = serde_json::json!({"type":"action","provider":"std","function":"code","input":{"runtime":{"setup_script":"compile"}}});
    PackageCutover::new(&[]).rewrite(&mut effect).unwrap();
    assert_eq!(
        effect["input"]["runtime"]["prepare"],
        serde_json::json!([["bash", "-eu", "-c", "compile"]])
    );
}

#[test]
fn runtime_config_schema_and_typed_artifact_refs_upgrade() {
    let mut config = serde_json::json!({"value":{"setup_script":""},"schema":{"type":"object","properties":{"setup_script":{"type":"string"}},"required":["setup_script"]}});
    PackageCutover::rewrite_runtime_setting(&mut config).unwrap();
    assert!(config["value"].get("setup_script").is_none());
    assert!(config["schema"]["properties"].get("setup_script").is_none());
    assert_eq!(
        config["schema"]["properties"]["prepare"]["items"]["items"]["type"],
        "string"
    );
    let mut graph = serde_json::json!({"nodes":[],"metadata":{"artifact_refs":{"functions":[{"kind":"function_package","id":Uuid::nil()}]}, "user":{"kind":"function_package","id":Uuid::nil()}}});
    PackageCutover::new(&[]).rewrite(&mut graph).unwrap();
    assert_eq!(
        graph["metadata"]["artifact_refs"]["packages"][0]["kind"],
        "code_package"
    );
    assert_eq!(graph["metadata"]["user"]["kind"], "function_package");
}

#[test]
fn implicit_workspace_checkpoint_and_queued_command_routing_are_pinned() {
    let mut entries = catalog();
    let mut workspace = entries[1].clone();
    workspace.package_name = "workspace".into();
    workspace.export_name = "checkpoint".into();
    workspace.provider.as_mut().unwrap().name = "workspace".into();
    let checkpoint = workspace.binding();
    entries.push(workspace);
    let mut graph = serde_json::json!({"nodes":[],"metadata":{"workspace":{}}});
    PackageCutover::new(&entries).rewrite(&mut graph).unwrap();
    assert_eq!(
        graph["metadata"]["execution_packages"]["workspace.checkpoint"],
        serde_json::to_value(checkpoint).unwrap()
    );
    let mut command = serde_json::json!({"request":{"type":"action","provider":"http","function":"request","input":{}},"target":{"kind":"any"}});
    PackageCutover::new(&entries).rewrite(&mut command).unwrap();
    assert_eq!(
        command["target"],
        serde_json::json!({"kind":"labels","selector":{"runner":"packages"}})
    );
}

#[test]
fn unpinned_legacy_function_calls_require_an_explicit_republish() {
    let mut call =
        serde_json::json!({"provider":"functions","function":"invoke","configuration":{}});
    let error = PackageCutover::new(&[]).rewrite(&mut call).unwrap_err();
    assert!(error.to_string().contains("no immutable package binding"));
}

#[test]
fn positional_and_named_compute_arguments_keep_the_baseline_parameter_names() {
    let mut call = serde_json::json!({"op":"call", "target":{"kind":"provider","provider":"http","function":"request"}, "argc":2,"names":["headers"]});
    let cutover = PackageCutover::new(&catalog());
    cutover.rewrite(&mut call).unwrap();
    assert_eq!(call["names"], serde_json::json!(["url", "headers"]));
    let migrated = call.clone();
    cutover.rewrite(&mut call).unwrap();
    assert_eq!(call, migrated);
    let mut duplicate = serde_json::json!({"op":"call", "target":{"kind":"provider","provider":"http","function":"request"}, "argc":2,"names":["url"]});
    assert!(
        cutover
            .rewrite(&mut duplicate)
            .unwrap_err()
            .to_string()
            .contains("duplicate")
    );
}

#[test]
fn owned_adapter_imports_and_compute_source_upgrade_without_changing_user_functions() {
    let mut graph = serde_json::json!({"nodes":[{"kind":"invocation","parameters":{"source":{"$call":"functions.tools.resize","args":[{"$literal":{"$call":"functions.user.data"}}]}}}], "metadata":{"managed_by":"functions","namespace":"functions","function":{"export":"resize"},"functions":{"authored":{"provider":"http"}},"rexrap":{"imports":[{"kind":"functions","path":"tools"}]}}});
    let user_functions = graph["metadata"]["functions"].clone();
    PackageCutover::new(&[]).rewrite(&mut graph).unwrap();
    assert_eq!(graph["metadata"]["managed_by"], "packages");
    assert_eq!(graph["metadata"]["namespace"], "packages");
    assert_eq!(graph["metadata"]["package"]["export"], "resize");
    assert!(graph["metadata"].get("function").is_none());
    assert_eq!(
        graph["metadata"]["rexrap"]["imports"][0]["kind"],
        "packages"
    );
    assert_eq!(graph["metadata"]["functions"], user_functions);
    assert_eq!(
        graph["nodes"][0]["parameters"]["source"]["$call"],
        "packages.tools.resize"
    );
    assert_eq!(
        graph["nodes"][0]["parameters"]["source"]["args"][0]["$literal"]["$call"],
        "functions.user.data"
    );
}

#[test]
fn retained_compute_statements_closures_and_function_bodies_upgrade() {
    let expression = serde_json::json!({"$call":"functions.tools.resize", "args":[{"$literal":{"$call":"functions.user.data"}}]});
    let mut graph = serde_json::json!({"nodes":[{"kind":"invocation","parameters":{"source":[{"$return":{"$apply":{"$lambda":{"params":[],"body":expression}},"args":[]}}]}}], "metadata":{"functions":[{"name":"helper", "params":[], "program":[{"$if":true,"then":[{"$return":expression}]}]}, {"name":"expression_helper", "body":expression}], "user":{"$call":"functions.user.metadata"}}});
    PackageCutover::new(&[]).rewrite(&mut graph).unwrap();
    assert_eq!(
        graph["nodes"][0]["parameters"]["source"][0]["$return"]["$apply"]["$lambda"]["body"]["$call"],
        "packages.tools.resize"
    );
    assert_eq!(
        graph["metadata"]["functions"][0]["program"][0]["then"][0]["$return"]["$call"],
        "packages.tools.resize"
    );
    assert_eq!(
        graph["metadata"]["functions"][1]["body"]["$call"],
        "packages.tools.resize"
    );
    assert_eq!(
        graph["metadata"]["functions"][1]["body"]["args"][0]["$literal"]["$call"],
        "functions.user.data"
    );
    assert_eq!(
        graph["metadata"]["user"]["$call"],
        "functions.user.metadata"
    );
}

#[test]
fn durable_std_targets_upgrade_to_baseline_without_promoting_local_or_pure_intrinsics() {
    let mut entries = catalog();
    for entry in &mut entries {
        entry.package_name = "std".into();
        entry.provider.as_mut().unwrap().name = "std".into();
        entry.export_name = "http_get".into();
    }
    let mut module = serde_json::json!({"instructions":[
        {"op":"call","target":{"kind":"intrinsic","name":"http_get"},"argc":1},
        {"op":"call","target":{"kind":"intrinsic","name":"upper"},"argc":1},
        {"op":"call","target":{"kind":"intrinsic","name":"env"},"argc":1}
    ]});
    PackageCutover::new(&entries).rewrite(&mut module).unwrap();
    assert_eq!(module["instructions"][0]["target"]["kind"], "packaged");
    assert_eq!(module["instructions"][0]["target"]["binding"]["version"], 1);
    assert_eq!(
        module["instructions"][0]["names"],
        serde_json::json!(["url"])
    );
    assert_eq!(module["instructions"][1]["target"]["kind"], "intrinsic");
    assert_eq!(module["instructions"][2]["target"]["kind"], "intrinsic");
    let mut missing =
        serde_json::json!({"op":"call","target":{"kind":"intrinsic","name":"http_get"},"argc":1});
    assert!(PackageCutover::new(&[]).rewrite(&mut missing).is_err());
}

#[test]
fn existing_packaged_compute_calls_keep_their_pin_and_gain_named_arguments() {
    let entries = catalog();
    let binding = entries[0].binding();
    let mut call = serde_json::json!({"op":"call","target":{"kind":"packaged","binding":binding},"argc":2,"names":["headers"]});
    let cutover = PackageCutover::new(&entries);
    cutover.rewrite(&mut call).unwrap();
    assert_eq!(
        call["target"]["binding"],
        serde_json::to_value(&binding).unwrap()
    );
    assert_eq!(call["names"], serde_json::json!(["url", "headers"]));
    let migrated = call.clone();
    cutover.rewrite(&mut call).unwrap();
    assert_eq!(call, migrated);
}

#[test]
fn retained_function_source_uses_the_same_exact_std_binding_as_migrated_bytecode() {
    use runinator_models::invocation::{
        CallableTarget, InvocationFunction, InvocationInstruction, InvocationModule,
        InvocationProgram,
    };
    let mut entries = catalog();
    for entry in &mut entries {
        entry.package_name = "std".into();
        entry.provider.as_mut().unwrap().name = "std".into();
        entry.export_name = "http_get".into();
    }
    let mut module = InvocationModule::new(InvocationProgram::new(vec![
        InvocationInstruction::Call {
            target: CallableTarget::Local {
                name: "helper".into(),
            },
            argc: 0,
            names: vec![],
            policy: None,
        },
        InvocationInstruction::Return,
    ]));
    module.functions.push(InvocationFunction {
        name: "helper".into(),
        params: vec![],
        body: InvocationProgram::new(vec![
            InvocationInstruction::Const {
                value: "https://example.test".into(),
            },
            InvocationInstruction::Call {
                target: CallableTarget::Intrinsic {
                    name: "http_get".into(),
                },
                argc: 1,
                names: vec![],
                policy: None,
            },
            InvocationInstruction::Return,
        ]),
        max_depth: None,
    });
    let mut graph = serde_json::json!({"nodes":[{"kind":"invocation","parameters":{"module":module,"source":[{"$return":{"$call":"helper","args":[]}}]}}],"metadata":{"functions":[{"name":"helper","body":{"$call":"http_get","args":["https://example.test"]}}]}});
    PackageCutover::new(&entries).rewrite(&mut graph).unwrap();
    assert_eq!(
        graph["metadata"]["functions"][0]["body"]["$call"],
        "packages.runinator.builtin.std@1.http_get"
    );
    assert_eq!(
        graph["metadata"]["functions"][0]["body"]["names"],
        serde_json::json!(["url"])
    );
    assert_eq!(
        graph["nodes"][0]["parameters"]["source"][0]["$return"]["$call"],
        "helper"
    );
}

#[test]
fn unused_function_std_calls_freeze_to_baseline_without_rewriting_literals_or_local_shadows() {
    let mut entries = catalog();
    for entry in &mut entries {
        entry.package_name = "std".into();
        entry.provider.as_mut().unwrap().name = "std".into();
        entry.export_name = "http_get".into();
    }
    let source = serde_json::json!({"$call":"http_get","args":["https://example.test"]});
    let mut graph = serde_json::json!({"nodes":[],"metadata":{"functions":[{"name":"unused","body":source},{"name":"literal","body":{"$literal":source}}]}});
    PackageCutover::new(&entries).rewrite(&mut graph).unwrap();
    assert_eq!(
        graph["metadata"]["functions"][0]["body"]["$call"],
        "packages.runinator.builtin.std@1.http_get"
    );
    assert_eq!(
        graph["metadata"]["functions"][1]["body"]["$literal"],
        source
    );
    let mut shadow = serde_json::json!({"nodes":[],"metadata":{"functions":[{"name":"http_get","body":0},{"name":"helper","body":source}]}});
    PackageCutover::new(&entries).rewrite(&mut shadow).unwrap();
    assert_eq!(shadow["metadata"]["functions"][1]["body"], source);
}

// std releases 1-2 ran `code` through the retired handler wrapper; 3-4 are inline_code.
fn std_code_catalog() -> Vec<PackageCatalogEntry> {
    let mut entries = Vec::new();
    for version in 1..=4 {
        let mut entry = catalog().remove(0);
        entry.package_name = "std".into();
        entry.provider.as_mut().unwrap().name = "std".into();
        entry.export_name = "code".into();
        entry.version = version;
        entry.version_id = Uuid::from_u128(100 + version as u128);
        entry.export_id = Uuid::from_u128(200 + version as u128);
        if version > 2 {
            entry.implementation = PackageExportImplementation::InlineCode;
        }
        entries.push(entry);
    }
    let mut http_get = catalog().remove(0);
    http_get.package_name = "std".into();
    http_get.provider.as_mut().unwrap().name = "std".into();
    http_get.export_name = "http_get".into();
    entries.push(http_get);
    entries
}

#[test]
fn legacy_std_code_pins_move_to_the_newest_inline_release_wherever_they_are_stored() {
    let entries = std_code_catalog();
    let legacy = serde_json::to_value(entries[0].binding()).unwrap();
    let http_get = serde_json::to_value(entries[4].binding()).unwrap();
    let mut graph = serde_json::json!({"nodes":[
        {"id":"bound","kind":"action","action":{"provider":"packages","function":"invoke",
            "configuration":{"input":{"language":"python","source":"def main(c): return 1"}},
            "package_binding":legacy}},
        {"id":"unbound","kind":"action","action":{"provider":"std","function":"code",
            "configuration":{"language":"python","source":"def main(c): return 1"}}},
        {"id":"other","kind":"action","action":{"provider":"packages","function":"invoke",
            "configuration":{"input":{"url":"https://example.test"}},"package_binding":http_get}}
    ]});
    let mut module = serde_json::json!({"instructions":[
        {"op":"call","target":{"kind":"packaged","binding":legacy},"argc":0}
    ]});
    let cutover = PackageCutover::new(&entries);
    cutover.rewrite(&mut graph).unwrap();
    cutover.rewrite(&mut module).unwrap();
    let inline = serde_json::to_value(entries[3].binding()).unwrap();
    assert_eq!(graph["nodes"][0]["action"]["package_binding"], inline);
    assert_eq!(graph["nodes"][1]["action"]["package_binding"], inline);
    assert_eq!(graph["nodes"][2]["action"]["package_binding"], http_get);
    assert_eq!(module["instructions"][0]["target"]["binding"], inline);
    let before = graph.clone();
    cutover.rewrite(&mut graph).unwrap();
    assert_eq!(before, graph, "rebinding is idempotent");
}

#[test]
fn legacy_std_code_pins_need_an_inline_release_to_move_to() {
    let entries: Vec<_> = std_code_catalog()
        .into_iter()
        .filter(|entry| entry.implementation != PackageExportImplementation::InlineCode)
        .collect();
    let mut binding = serde_json::to_value(entries[0].binding()).unwrap();
    assert!(PackageCutover::new(&entries).rewrite(&mut binding).is_err());
}
