use super::*;
use runinator_models::bundles::{SettingBundleEntry, SettingsBundle};
use runinator_models::pipelines::{
    PipelineLinkSelector, PipelineLinkSpec, PipelineMemberSpec, PipelineSpec,
};
use runinator_models::settings::SettingKind;
use runinator_models::value::Value;
use runinator_models::workflows::{WorkflowBundle, WorkflowDefinition};
use std::io::Write;

#[test]
fn pack_zip_round_trips() {
    let workflows = WorkflowBundle {
        workflows: vec![WorkflowDefinition {
            output_type: Default::default(),
            id: None,
            name: "demo".into(),
            key: Some("demo".into()),
            namespace: Some("runinator.test".into()),
            org_id: None,
            version: runinator_models::semver::SemVer::new(1, 0, 0),
            enabled: true,
            input_type: Default::default(),
            definition: Default::default(),
            created_at: None,
            updated_at: None,
        }],
        triggers: Vec::new(),
    };
    let settings = SettingsBundle {
        settings: vec![SettingBundleEntry {
            scope: "jira".into(),
            name: "token".into(),
            value: Value::from("abc"),
            schema: None,
            kind: SettingKind::Secret,
            expires_at: None,
            updated_at: None,
        }],
        ..Default::default()
    };

    let pipelines = PipelineBundle {
        pipelines: vec![PipelineSpec {
            name: "Core SDLC".into(),
            key: Some("core".into()),
            namespace: Some("runinator.test".into()),
            description: Some("demo pipeline".into()),
            defaults: Default::default(),
            members: vec![PipelineMemberSpec {
                workspace: None,
                name: "demo".into(),
                failure_mode: None,
            }],
            links: vec![PipelineLinkSpec {
                from: "demo".into(),
                to: "demo".into(),
                on: PipelineLinkSelector::Complete,
                enabled: true,
                parameters: Default::default(),
            }],
            joins: vec![],
            concurrency: Default::default(),
            metadata: runinator_models::json!({}),
            triggers: vec![],
        }],
    };

    let zipped = build_pack_zip(&workflows, Some(&settings), Some(&pipelines)).expect("zip");
    let mut archive = zip::ZipArchive::new(Cursor::new(&zipped)).expect("open zip");
    assert!(archive.by_name(SETTINGS_ENTRY).is_ok());
    let contents = read_pack_zip(&zipped).expect("unzip");
    assert_eq!(contents.workflows.workflows.len(), 1);
    assert_eq!(contents.workflows.workflows[0].name, "demo");
    let read_settings = contents.settings.expect("settings present");
    assert_eq!(read_settings.settings, settings.settings);
    assert_eq!(contents.pipelines.expect("pipelines present"), pipelines);

    // secrets and pipelines are optional.
    let contents =
        read_pack_zip(&build_pack_zip(&workflows, None, None).expect("zip")).expect("unzip");
    assert!(contents.settings.is_none());
    assert!(contents.pipelines.is_none());
}

#[test]
fn a_pack_carries_functions_and_their_artifacts() {
    use runinator_models::packages::{
        NewPackage, NewPackageExport, NewPackageVersion, PackageRuntimeSpec,
    };

    let workflows = WorkflowBundle {
        workflows: vec![],
        triggers: vec![],
    };
    let digest = format!("sha256:{}", "a".repeat(64));
    let publish = NewPackageVersion {
        package: NewPackage {
            name: "image-tools".into(),
            namespace: Some("runinator.test".into()),
            description: None,
            org_id: None,
        },
        artifact_digest: digest.clone(),
        manifest: Default::default(),
        runtime: PackageRuntimeSpec::new("python3.13"),
        exports: vec![NewPackageExport {
            implementation: Default::default(),
            name: "resize".into(),
            handler: "src.images.resize".into(),
            description: None,
            input: vec![],
            output: vec![],
            limits: Default::default(),
        }],
        alias: Some("latest".into()),
    };

    let zipped = PackBuilder::new(&workflows)
        .packages(vec![publish.clone()])
        .package_artifact(digest.clone(), b"archive bytes".to_vec())
        .build()
        .expect("zip");
    let contents = read_pack_zip(&zipped).expect("unzip");

    assert_eq!(contents.packages, vec![publish]);
    // the digest is recovered from the entry name, so the reader never has to trust a manifest to
    // tell it what bytes it is holding.
    assert_eq!(
        contents.package_artifacts.get(&digest).map(Vec::as_slice),
        Some(b"archive bytes".as_slice())
    );
}

#[test]
fn a_pack_without_functions_reads_back_empty_rather_than_failing() {
    let workflows = WorkflowBundle {
        workflows: vec![],
        triggers: vec![],
    };
    // every existing pack in the wild has no `packages.json`, so absence has to be ordinary.
    let contents =
        read_pack_zip(&build_pack_zip(&workflows, None, None).expect("zip")).expect("unzip");
    assert!(contents.packages.is_empty());
    assert!(contents.package_artifacts.is_empty());
}

#[test]
fn a_pack_may_carry_a_publish_without_its_artifact() {
    use runinator_models::packages::{NewPackage, NewPackageVersion, PackageRuntimeSpec};

    let workflows = WorkflowBundle {
        workflows: vec![],
        triggers: vec![],
    };
    let publish = NewPackageVersion {
        package: NewPackage {
            name: "image-tools".into(),
            namespace: Some("runinator.test".into()),
            description: None,
            org_id: None,
        },
        artifact_digest: format!("sha256:{}", "b".repeat(64)),
        manifest: Default::default(),
        runtime: PackageRuntimeSpec::new("python3.13"),
        exports: vec![],
        alias: None,
    };

    // this is the normal case on a re-apply: the client asked first, the server already held the
    // bytes, so only the publish rides along. carrying every artifact every time would push
    // megabytes through the request limit to re-send what the server has.
    let zipped = PackBuilder::new(&workflows)
        .packages(vec![publish])
        .build()
        .expect("zip");
    let contents = read_pack_zip(&zipped).expect("unzip");
    assert_eq!(contents.packages.len(), 1);
    assert!(contents.package_artifacts.is_empty());
}

#[test]
fn old_unnamespaced_compiled_packs_are_rejected() {
    let workflows = WorkflowBundle {
        workflows: vec![WorkflowDefinition {
            output_type: Default::default(),
            id: None,
            name: "legacy".into(),
            key: None,
            namespace: None,
            org_id: None,
            version: Default::default(),
            enabled: true,
            input_type: Default::default(),
            definition: Default::default(),
            created_at: None,
            updated_at: None,
        }],
        triggers: Vec::new(),
    };

    let error = build_pack_zip(&workflows, None, None).expect_err("legacy pack must fail");
    assert!(error.to_string().contains("dotted namespace"));
}

fn raw_zip(entries: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in entries {
            zip.start_file(name, options).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap();
    }
    buffer
}

#[test]
fn rejects_too_many_archive_entries() {
    let entries = (0..=MAX_PACK_ENTRIES)
        .map(|index| (format!("unused/{index}"), Vec::new()))
        .collect();
    let zipped = raw_zip(entries);

    let error = read_pack_zip(&zipped).err().expect("entry flood must fail");
    assert!(error.to_string().contains("limit is"));
}

#[test]
fn rejects_an_oversized_uncompressed_entry() {
    let zipped = raw_zip(vec![(
        WORKFLOWS_ENTRY.into(),
        vec![b' '; MAX_PACK_ENTRY_BYTES as usize + 1],
    )]);

    let error = read_pack_zip(&zipped)
        .err()
        .expect("oversized entry must fail");
    assert!(error.to_string().contains("per-entry limit"));
}

#[test]
fn rejects_unsupported_pack_entries() {
    let workflows = WorkflowBundle::default();
    let zipped = raw_zip(vec![
        (
            WORKFLOWS_ENTRY.into(),
            serde_json::to_vec(&workflows).unwrap(),
        ),
        ("secrets.json".into(), b"{}".to_vec()),
    ]);
    let error = read_pack_zip(&zipped)
        .err()
        .expect("unsupported entry must fail");
    assert!(
        error
            .to_string()
            .contains("unsupported entry 'secrets.json'")
    );
}

#[test]
fn artifact_digest_validation_preserves_case_and_rejects_invalid_hex() {
    let workflows = WorkflowBundle::default();
    let hex = "Ab".repeat(32);
    let digest = format!("sha256:{hex}");
    let zipped = PackBuilder::new(&workflows)
        .package_artifact(&digest, b"artifact".to_vec())
        .build()
        .unwrap();
    let contents = read_pack_zip(&zipped).unwrap();
    assert_eq!(contents.package_artifacts[&digest], b"artifact");

    for hex in ["a".repeat(63), "g".repeat(64), "é".repeat(32)] {
        let name = format!("{PACKAGE_ARTIFACT_PREFIX}{hex}.zip");
        let zipped = raw_zip(vec![(name.clone(), Vec::new())]);
        let error = read_pack_zip(&zipped).err().unwrap();
        assert_eq!(
            error.to_string(),
            format!("pack zip contains unsupported entry '{name}'")
        );
    }
}

#[test]
fn writer_preserves_entry_order_json_bytes_and_empty_pipeline_omission() {
    let workflows = WorkflowBundle::default();
    let settings = SettingsBundle::default();
    let pipelines = PipelineBundle::default();
    let first_digest = format!("sha256:{}", "a".repeat(64));
    let last_digest = format!("sha256:{}", "b".repeat(64));
    let zipped = PackBuilder::new(&workflows)
        .settings(Some(&settings))
        .pipelines(Some(&pipelines))
        .package_artifact(last_digest.clone(), b"last".to_vec())
        .package_artifact(first_digest.clone(), b"first".to_vec())
        .build()
        .unwrap();
    let expected = raw_zip(vec![
        (
            FORMAT_ENTRY.into(),
            serde_json::to_vec(
                &serde_json::json!({"format":"runinator-pack", "version":FORMAT_VERSION}),
            )
            .unwrap(),
        ),
        (
            WORKFLOWS_ENTRY.into(),
            serde_json::to_vec(&workflows).unwrap(),
        ),
        (
            SETTINGS_ENTRY.into(),
            serde_json::to_vec(&settings).unwrap(),
        ),
        (
            format!(
                "{PACKAGE_ARTIFACT_PREFIX}{}.zip",
                runinator_hash::hex_part(&first_digest)
            ),
            b"first".to_vec(),
        ),
        (
            format!(
                "{PACKAGE_ARTIFACT_PREFIX}{}.zip",
                runinator_hash::hex_part(&last_digest)
            ),
            b"last".to_vec(),
        ),
    ]);
    assert_eq!(zipped, expected);
}

#[test]
fn unversioned_or_wrong_version_packs_require_source_recompilation() {
    let workflows = WorkflowBundle::default();
    let entries = vec![(
        WORKFLOWS_ENTRY.into(),
        serde_json::to_vec(&workflows).unwrap(),
    )];
    assert!(
        read_pack_zip(&raw_zip(entries.clone()))
            .err()
            .unwrap()
            .to_string()
            .contains("no format version")
    );
    let mut entries = entries;
    entries.push((
        FORMAT_ENTRY.into(),
        br#"{"format":"runinator-pack","version":1}"#.to_vec(),
    ));
    assert!(
        read_pack_zip(&raw_zip(entries))
            .err()
            .unwrap()
            .to_string()
            .contains("unsupported compiled pack version")
    );
}
