//! covers the code-package domain's derived views, canonical publication contracts, digest
//! validation, and the action deserializer's handling of a binding.

use super::*;
use crate::providers::{ParameterMetadata, ResultMetadata};
use crate::types::RuninatorType;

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
        aliases: vec!["production".into()],
    }
}

#[test]
fn derives_the_authoring_provider_name() {
    assert_eq!(entry().provider_name(), "packages.image_tools");

    let mut namespaced = entry();
    namespaced.namespace = Some("media".into());
    assert_eq!(namespaced.provider_name(), "packages.media.image_tools");
}

#[test]
fn catalog_binding_and_callable_preserve_authored_names() {
    use crate::invocation::CallableTarget;

    for (namespace, expected) in [
        (None, "packages.image_tools"),
        (Some("media"), "packages.media.image_tools"),
        (Some("acme.shared"), "packages.acme.shared.image_tools"),
        (Some(""), "packages..image_tools"),
    ] {
        let mut entry = entry();
        entry.namespace = namespace.map(str::to_string);
        let binding = entry.binding();
        let call_path = format!("{expected}.resize");
        assert_eq!(entry.provider_name(), expected);
        assert_eq!(binding.provider_name(), expected);
        assert_eq!(binding.call_path(), call_path);
        assert_eq!(
            CallableTarget::Packaged { binding }.display_name(),
            call_path
        );
    }
}

#[test]
fn derives_action_metadata_a_compiler_can_type_against() {
    let metadata = entry().action_metadata().unwrap();
    assert_eq!(metadata.function_name, "resize");
    assert_eq!(metadata.parameters.len(), 2);
    assert_eq!(metadata.results.len(), 1);
    // packaged code runs a container, so it can never be evaluated in the reducer.
    assert!(!metadata.pure);

    // the derived types are what author-time checking uses, so they must round-trip the required
    // and optional distinction the manifest declared.
    let parameters = metadata.parameters_type();
    assert!(format!("{parameters:?}").contains("source"));
}

#[test]
fn explicit_provider_contracts_never_derive_generic_export_metadata() {
    let base = entry();
    let action = base.action_metadata().unwrap();
    let provider = crate::providers::ProviderMetadata {
        name: "images".into(),
        actions: vec![action.clone()],
        metadata: Default::default(),
    };
    let mut explicit = base.clone();
    explicit.provider = Some(provider.clone());
    assert_eq!(explicit.action_metadata().unwrap(), action);

    for invalid in ["missing", "duplicate", "pure", "input", "output"] {
        let mut malformed = explicit.clone();
        let provider = malformed.provider.as_mut().unwrap();
        match invalid {
            "missing" => provider.actions.clear(),
            "duplicate" => provider.actions.push(action.clone()),
            "pure" => provider.actions[0].pure = true,
            "input" => provider.actions[0].parameters.clear(),
            "output" => provider.actions[0].results.clear(),
            _ => unreachable!(),
        }
        assert!(malformed.action_metadata().is_err(), "accepted {invalid}");
        let target = PackageInvocationTarget {
            package_id: malformed.package_id,
            package_name: malformed.package_name.clone(),
            namespace: malformed.namespace.clone(),
            version: malformed.version,
            artifact_digest: malformed.artifact_digest.clone(),
            runtime: PackageRuntimeSpec::new("python3.14.7"),
            export: PackageExport {
                implementation: Default::default(),
                id: malformed.export_id,
                version_id: malformed.version_id,
                name: malformed.export_name.clone(),
                handler: "actions.resize".into(),
                description: malformed.description.clone(),
                input: malformed.input.clone(),
                output: malformed.output.clone(),
                limits: Default::default(),
            },
            provider: malformed.provider,
        };
        assert!(
            target.action_metadata().is_err(),
            "target accepted {invalid}"
        );
    }
}

#[test]
fn binding_carries_enough_to_decompile_without_a_catalog() {
    let binding = entry().binding();
    assert_eq!(binding.call_path(), "packages.image_tools.resize");
    assert_eq!(binding.version, 3);
    // ids pin the exact code; names make the call renderable even if the package is later deleted.
    assert_eq!(binding.export_id, Uuid::from_u128(3));
}

#[test]
fn validates_artifact_digests() {
    assert!(runinator_hash::is_valid_digest(&format!(
        "sha256:{}",
        "a".repeat(64)
    )));
    assert!(!runinator_hash::is_valid_digest(&"a".repeat(64)));
    assert!(!runinator_hash::is_valid_digest("sha256:short"));
    assert!(!runinator_hash::is_valid_digest(&format!(
        "sha256:{}",
        "z".repeat(64)
    )));
    assert_eq!(runinator_hash::digest_from_hex("ABC"), "sha256:abc");
}

#[test]
fn resource_limits_default_to_a_bounded_sandbox() {
    let limits = PackageResourceLimits::default();
    // an omitted limit must mean "the default", never "unlimited".
    assert!(limits.timeout_seconds > 0);
    assert!(limits.memory_mb > 0);
    assert!(limits.pids > 0);
    assert!(!limits.network, "network must be opt-in");

    // a manifest that specifies nothing still deserializes to those defaults.
    let parsed: PackageResourceLimits = serde_json::from_str("{}").unwrap();
    assert_eq!(parsed, limits);
}

#[test]
fn a_workflow_action_round_trips_its_binding() {
    use crate::workflows::WorkflowAction;

    let action = WorkflowAction {
        provider: PACKAGES_PROVIDER.into(),
        function: PACKAGES_INVOKE.into(),
        timeout_seconds: 30,
        configuration: Default::default(),
        mcp_enabled: false,
        tags: Vec::new(),
        required_labels: Default::default(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        package_binding: Some(entry().binding()),
    };
    let encoded = serde_json::to_string(&action).unwrap();
    let decoded: WorkflowAction = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, action);

    // the binding must survive as a declared field rather than being folded into `configuration`,
    // which is what the deserializer does with any key it does not know.
    assert!(
        decoded
            .configuration
            .as_value()
            .get("package_binding")
            .is_none()
    );
    assert_eq!(
        decoded.package_binding.map(|binding| binding.call_path()),
        Some("packages.image_tools.resize".to_string())
    );
}

#[test]
fn an_ordinary_action_still_has_no_binding() {
    use crate::workflows::WorkflowAction;

    let decoded: WorkflowAction =
        serde_json::from_str(r#"{"provider":"github","function":"issue","repo":"a/b"}"#).unwrap();
    assert!(decoded.package_binding.is_none());
    // and the unknown key still folds into configuration, as it did before the field existed.
    assert!(decoded.configuration.as_value().get("repo").is_some());
}

fn publication_manifest() -> serde_json::Value {
    serde_json::json!({
        "name": "image_tools", "namespace": "acme.media", "description": "image utilities",
        "runtime": {
            "runtime": "python3.14.7", "execution": "host",
            "prepare": [["{python}", "-m", "pip", "install", "--require-hashes", "-r", "requirements.lock"]],
            "command": ["{python}", "{source}/actions.py"]
        },
        "exports": [{
            "name": "resize", "handler": "actions.resize",
            "input": [{"name": "width", "type": {"type": "integer"}, "required": false, "default_value": 256}],
            "output": [{"name": "uri", "type": {"type": "string"}}]
        }]
    })
}

fn publication(manifest: serde_json::Value) -> Result<NewPackageVersion, ValidationError> {
    NewPackageVersion::from_manifest(Value::from(manifest), format!("sha256:{}", "a".repeat(64)))
}

#[test]
fn canonical_publication_preserves_runtime_schema_and_explicit_promotion_choices() {
    let manifest = publication_manifest();
    let mut request = publication(manifest.clone()).unwrap();
    assert_eq!(request.manifest, Value::from(manifest.clone()));
    assert_eq!(request.alias.as_deref(), Some(DEFAULT_ALIAS));
    assert_eq!(request.runtime.execution, PackageExecutionMode::Host);
    assert_eq!(request.runtime.prepare[0][4], "--require-hashes");
    assert_eq!(
        request.exports[0].input[0].default_value,
        Some(Value::from(256))
    );
    assert!(request.exports[0].limits.timeout_seconds > 0);
    assert!(!request.exports[0].limits.network);

    // Promotion is an operator choice outside immutable source metadata.
    request.alias = Some("production".into());
    request.validate().unwrap();
    let mut staged = manifest;
    staged["alias"] = serde_json::Value::Null;
    assert_eq!(publication(staged).unwrap().alias, None);
}

#[test]
fn immutable_manifest_identity_runtime_and_export_schema_cannot_be_overridden() {
    let original = publication(publication_manifest()).unwrap();
    let mut changed = original.clone();
    changed.package.name = "other".into();
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
    let mut changed = original.clone();
    changed.package.namespace = Some("other.namespace".into());
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
    let mut changed = original.clone();
    changed.package.description = Some("changed".into());
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
    let mut changed = original.clone();
    changed.runtime.execution = PackageExecutionMode::Container;
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
    let mut changed = original.clone();
    changed.runtime.prepare.push(vec!["other-build".into()]);
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
    let mut changed = original.clone();
    changed.exports[0].handler = "actions.other".into();
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
    let mut changed = original.clone();
    changed.exports[0].input[0].ty = RuninatorType::String;
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
    let mut changed = original;
    changed.exports[0].limits.timeout_seconds += 1;
    assert_eq!(changed.validate().unwrap_err().path, "manifest");
}

#[test]
fn canonical_runtime_rejects_obsolete_scripts_and_malformed_argv() {
    let mut manifest = publication_manifest();
    manifest["runtime"]["setup_script"] = serde_json::json!("ignored legacy setup");
    assert_eq!(publication(manifest).unwrap_err().path, "manifest.runtime");

    for prepare in [
        serde_json::json!([[]]),
        serde_json::json!([[""]]),
        serde_json::json!([["tool", "bad\0argument"]]),
    ] {
        let mut manifest = publication_manifest();
        manifest["runtime"]["prepare"] = prepare;
        assert!(publication(manifest).is_err());
    }
    let mut manifest = publication_manifest();
    manifest["runtime"]["command"] = serde_json::json!(["tool", 42]);
    assert_eq!(publication(manifest).unwrap_err().path, "manifest.runtime");
}

#[test]
fn publication_identifiers_have_the_same_addressable_segments_as_source_manifests() {
    for invalid in ["a.b", "a/b", "a:b", "1first", "_first", "", &"a".repeat(65)] {
        for field in ["package", "export", "alias"] {
            let mut manifest = publication_manifest();
            match field {
                "package" => manifest["name"] = serde_json::json!(invalid),
                "export" => manifest["exports"][0]["name"] = serde_json::json!(invalid),
                "alias" => manifest["alias"] = serde_json::json!(invalid),
                _ => unreachable!(),
            }
            assert!(
                publication(manifest).is_err(),
                "{field} accepted '{invalid}'"
            );
        }
    }
    for namespace in [
        "acme..tools",
        ".acme",
        "acme.",
        "acme/tools",
        "acme:tools",
        "acme.1tools",
    ] {
        let mut manifest = publication_manifest();
        manifest["namespace"] = serde_json::json!(namespace);
        assert!(
            publication(manifest).is_err(),
            "accepted namespace '{namespace}'"
        );
    }
    let mut manifest = publication_manifest();
    manifest["name"] = serde_json::json!("Image-tools_2");
    manifest["namespace"] = serde_json::json!("Acme.shared_tools");
    publication(manifest).unwrap();
}

#[test]
fn provider_actions_cover_every_export_exactly_once_and_preserve_full_contracts() {
    let mut manifest = publication_manifest();
    let second = serde_json::json!({"name": "inspect", "handler": "actions.inspect", "input": [], "output": []});
    manifest["exports"].as_array_mut().unwrap().push(second);
    let actions = vec![
        serde_json::json!({
            "function_name": "resize", "parameters": manifest["exports"][0]["input"], "results": manifest["exports"][0]["output"],
            "credential_scopes": ["images"], "authentication": {"required": true, "alternatives": [{"kind": "execution_profile"}]},
            "delivery_semantics": "reconcilable", "open_results": true
        }),
        serde_json::json!({"function_name": "inspect", "parameters": [], "results": [], "credential_scopes": []}),
    ];
    manifest["provider"] = serde_json::json!({"name": "images", "actions": actions, "metadata": {"execution_profile": "in_process", "credential_scopes": ["images"]}});
    let request = publication(manifest.clone()).unwrap();
    let provider = provider_metadata(&request.manifest).unwrap().unwrap();
    let action = export_action_metadata(
        Some(&provider),
        "resize",
        None,
        &request.exports[0].input,
        &request.exports[0].output,
    )
    .unwrap();
    assert!(action.open_results);
    assert!(action.authentication.unwrap().required);
    assert_eq!(action.credential_scopes, ["images"]);
    assert_eq!(
        action.delivery_semantics,
        crate::orchestration::DeliverySemantics::Reconcilable
    );

    let mut duplicate = manifest.clone();
    duplicate["provider"]["actions"][1] = duplicate["provider"]["actions"][0].clone();
    assert!(
        publication(duplicate)
            .unwrap_err()
            .path
            .contains("provider")
    );
    let mut pure = manifest.clone();
    pure["provider"]["actions"][0]["pure"] = serde_json::json!(true);
    assert!(publication(pure).unwrap_err().path.contains("provider"));
    let mut mismatch = manifest;
    mismatch["provider"]["actions"][0]["parameters"][0]["type"] =
        serde_json::json!({"type": "string"});
    assert!(publication(mismatch).unwrap_err().path.contains("provider"));
}

#[test]
fn explicit_catalog_revisions_never_fall_back_to_promoted_versions() {
    let mut promoted = entry();
    promoted.aliases = vec![DEFAULT_ALIAS.into()];
    assert!(promoted.matches_call("packages.image_tools", "resize"));
    assert!(promoted.matches_call("packages.image_tools@3", "resize"));
    for version in ["", "bogus", "0", "-1", "4", "9223372036854775808"] {
        assert!(
            !promoted.matches_call(&format!("packages.image_tools@{version}"), "resize"),
            "'{version}' selected the promoted version"
        );
    }
    promoted.aliases.clear();
    assert!(!promoted.matches_call("packages.image_tools", "resize"));
    assert!(promoted.matches_call("packages.image_tools@3", "resize"));
}

#[test]
fn latest_catalog_selector_follows_the_promoted_alias() {
    let mut release = entry();
    release.aliases = vec![DEFAULT_ALIAS.into()];
    assert!(release.matches_call("packages.image_tools@latest", "resize"));
    assert!(!release.matches_call("packages.image_tools@latest", "crop"));
    assert!(!release.matches_call("packages.image_tools@Latest", "resize"));
    release.aliases.clear();
    assert!(!release.matches_call("packages.image_tools@latest", "resize"));
    assert!(release.matches_call("packages.image_tools@3", "resize"));
}

#[test]
fn absent_provider_metadata_is_distinct_from_a_malformed_declared_contract() {
    let mut manifest = publication_manifest();
    assert_eq!(
        provider_metadata(&Value::from(manifest.clone())).unwrap(),
        None
    );
    manifest["provider"] = serde_json::Value::Null;
    assert_eq!(
        provider_metadata(&Value::from(manifest.clone())).unwrap(),
        None
    );
    publication(manifest.clone()).unwrap();

    for provider in [
        serde_json::json!({}),
        serde_json::json!("not a provider contract"),
        serde_json::json!({"name": "invalid name", "actions": []}),
        serde_json::json!({"name": "images", "metadata": {"execution_profile": "legacy_mode"}}),
    ] {
        manifest["provider"] = provider;
        assert_eq!(
            provider_metadata(&Value::from(manifest.clone()))
                .unwrap_err()
                .path,
            "manifest.provider"
        );
        assert!(publication(manifest.clone()).is_err());
    }
}
