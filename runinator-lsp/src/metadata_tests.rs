//! partial refreshes retain the last successful metadata independently.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
struct Source {
    fail: AtomicBool,
}
#[tower_lsp::async_trait]
impl MetadataSource for Source {
    async fn providers(&self) -> runinator_api::Result<Vec<ProviderMetadata>> {
        if self.fail.load(Ordering::SeqCst) {
            return Ok(vec![ProviderMetadata {
                name: "fresh".into(),
                actions: vec![],
                metadata: Default::default(),
            }]);
        }
        Err(runinator_api::ApiError::UnexpectedResponse(
            "offline".into(),
        ))
    }
    async fn settings(&self) -> runinator_api::Result<Vec<SettingSummary>> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(runinator_api::ApiError::UnexpectedResponse(
                "offline".into(),
            ));
        }
        Ok(vec![serde_json::from_value(serde_json::json!({ "id": "00000000-0000-0000-0000-000000000001", "scope": "global", "name": "new" })).unwrap()])
    }
    async fn packages(&self) -> runinator_api::Result<Vec<PackageCatalogEntry>> {
        if !self.fail.load(Ordering::SeqCst) {
            return Err(runinator_api::ApiError::UnexpectedResponse(
                "offline".into(),
            ));
        }
        Ok(vec![package(2, "new_source")])
    }
}
#[tokio::test]
async fn successful_half_updates_and_failure_keeps_stale_snapshot() {
    let source = Arc::new(Source {
        fail: AtomicBool::new(false),
    });
    let cache = MetadataCache::with_source(source.clone());
    cache.snapshot.write().unwrap().providers = vec![ProviderMetadata {
        name: "cached".into(),
        actions: vec![],
        metadata: Default::default(),
    }];
    cache.snapshot.write().unwrap().packages = vec![package(1, "old_source")];
    cache.refresh().await;
    assert_eq!(cache.snapshot().providers[0].name, "cached");
    assert_eq!(cache.snapshot().settings[0].name, "new");
    assert_eq!(cache.snapshot().packages[0].version, 1);
    source.fail.store(true, Ordering::SeqCst);
    cache.refresh().await;
    assert_eq!(cache.snapshot().providers[0].name, "fresh");
    assert_eq!(cache.snapshot().settings[0].name, "new");
    assert_eq!(cache.snapshot().packages[0].version, 2);
}

fn package(version: i64, parameter: &str) -> PackageCatalogEntry {
    serde_json::from_value(serde_json::json!({
        "package_id": "00000000-0000-0000-0000-000000000001",
        "package_name": "images", "namespace": "demo",
        "version_id": "00000000-0000-0000-0000-000000000002", "version": version,
        "export_id": "00000000-0000-0000-0000-000000000003", "export_name": "resize",
        "artifact_digest": format!("sha256:{}", "a".repeat(64)),
        "input": [{ "name": parameter, "type": { "type": "string" }, "required": true }],
        "output": [{ "name": "uri", "type": { "type": "string" } }],
        "aliases": if version == 2 { vec!["latest"] } else { vec![] },
    }))
    .unwrap()
}

#[test]
fn live_packages_drive_pinned_completion_hover_and_save_diagnostics() {
    let metadata = MetadataSnapshot {
        packages: vec![
            package(1, "old_source"),
            package(2, "new_source"),
            package(3, "staged_source"),
        ],
        ..Default::default()
    };
    for (version, parameter) in [(1, "old_source"), (2, "new_source"), (3, "staged_source")] {
        let prefix = format!(
            "namespace demo workflow \"Pinned\" {{ key pinned import packages demo.images @revision({version}) as images do {{ images.resize("
        );
        let marked = format!("{prefix}) }} }}");
        let response = crate::completion::complete(
            &marked,
            tower_lsp::lsp_types::Position::new(0, prefix.len() as u32),
            &metadata,
        );
        let tower_lsp::lsp_types::CompletionResponse::List(list) = response else {
            panic!("completion list");
        };
        assert_eq!(
            list.items
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            [parameter]
        );
        let valid = format!("{prefix}{parameter}: \"a.png\") }} }}");
        let hover_at = valid.find("resize").unwrap() + 2;
        let hover = crate::hover::hover(
            &valid,
            None,
            tower_lsp::lsp_types::Position::new(0, hover_at as u32),
            &metadata,
        )
        .unwrap();
        let tower_lsp::lsp_types::HoverContents::Markup(content) = hover.contents else {
            panic!("markup hover");
        };
        assert!(content.value.contains(parameter), "{}", content.value);
        let diagnostics = crate::diagnostics::compute(&valid, None, true, &metadata);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }
}

#[test]
fn promoted_catalog_overrides_a_stale_registered_contract_for_unpinned_imports() {
    let metadata = MetadataSnapshot {
        providers: vec![ProviderMetadata {
            name: "packages.demo.images".into(),
            actions: vec![package(1, "old_source").action_metadata().unwrap()],
            metadata: Default::default(),
        }],
        packages: vec![package(2, "new_source")],
        ..Default::default()
    };
    let prefix = "namespace demo workflow \"Latest\" { key latest import packages demo.images as images do { images.resize(";
    let response = crate::completion::complete(
        &format!("{prefix}) }} }}"),
        tower_lsp::lsp_types::Position::new(0, prefix.len() as u32),
        &metadata,
    );
    let tower_lsp::lsp_types::CompletionResponse::List(list) = response else {
        panic!("completion list");
    };
    assert_eq!(
        list.items
            .iter()
            .map(|item| item.label.as_str())
            .collect::<Vec<_>>(),
        ["new_source"]
    );
}
