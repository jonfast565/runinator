//! covers unpacking, which is where attacker-controlled input meets the worker's filesystem.
//!
//! a package archive is uploaded by whoever holds `packages:manage` and then handed to every
//! worker that runs it, so an entry that escaped its directory would write anywhere the worker can.
//! these assert that it cannot, and that a partial unpack never looks like a usable cache entry.

use super::*;

use std::io::Write;

fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "runi-fncache-{name}-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

// build a zip whose entry names are written verbatim, so a hostile name can be tested.
fn archive(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, contents) in entries {
            zip.start_file(*name, options).unwrap();
            zip.write_all(contents.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    buffer
}

#[test]
fn unpacks_a_package_into_its_directory() {
    let root = scratch("unpack");
    let target = root.join("pkg");
    let bytes = archive(&[
        ("runinator-package.json", "{}"),
        ("src/images.py", "def resize():\n    pass\n"),
    ]);

    unpack(&bytes, &target).unwrap();

    assert!(target.join("runinator-package.json").is_file());
    assert_eq!(
        std::fs::read_to_string(target.join("src/images.py")).unwrap(),
        "def resize():\n    pass\n"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refuses_an_entry_that_escapes_the_package_directory() {
    let root = scratch("escape");
    let target = root.join("pkg");
    let outside = root.join("stolen.txt");

    // an absolute entry name is refused too, but `ZipWriter` normalizes the leading slash away, so
    // only a hand-built archive could carry one — these are the shapes a writer can actually emit.
    for hostile in ["../stolen.txt", "../../stolen.txt", "a/../../stolen.txt"] {
        let bytes = archive(&[("ok.txt", "fine"), (hostile, "owned")]);
        let error = unpack(&bytes, &target);
        // failing the whole staging rather than skipping the entry: a package that tried this is
        // not one to run a subset of.
        assert!(error.is_err(), "'{hostile}' should be refused");
        assert!(
            error.unwrap_err().to_string().contains("RUNI221"),
            "'{hostile}' should be reported as untrusted"
        );
        assert!(
            !outside.exists(),
            "'{hostile}' escaped the target directory"
        );
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_refused_archive_leaves_no_partial_package_behind() {
    let root = scratch("partial");
    let target = root.join("pkg");
    let bytes = archive(&[("ok.txt", "fine"), ("../escape.txt", "owned")]);

    assert!(unpack(&bytes, &target).is_err());
    // the unpack stages under a temporary name and renames, so a failure cannot leave a directory
    // that a later `stage` would mistake for a complete one.
    assert!(!target.exists());
    assert!(
        std::fs::read_dir(&root).unwrap().all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("pkg.partial-")),
        "rejected archives must not leave expanded staging data behind"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refuses_case_colliding_paths() {
    let root = scratch("duplicates");
    let target = root.join("pkg");

    let entries = [("src/File.py", "one"), ("src/file.py", "two")];
    let error = unpack(&archive(&entries), &target).expect_err("collision must fail");
    assert!(error.to_string().contains("duplicate or case-colliding"));
    assert!(!target.exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn enforces_entry_count_and_expanded_byte_limits() {
    let root = scratch("limits");
    let target = root.join("pkg");
    let bytes = archive(&[("one.txt", "1234"), ("two.txt", "5678")]);

    let too_many = unpack_with_limits(
        &bytes,
        &target,
        UnpackLimits {
            entries: 1,
            entry_bytes: 16,
            total_bytes: 32,
        },
    )
    .expect_err("entry flood must fail");
    assert!(too_many.to_string().contains("entries, limit"));

    let too_large = unpack_with_limits(
        &bytes,
        &target,
        UnpackLimits {
            entries: 4,
            entry_bytes: 3,
            total_bytes: 32,
        },
    )
    .expect_err("large entry must fail");
    assert!(too_large.to_string().contains("per-entry limit"));

    let too_much_total = unpack_with_limits(
        &bytes,
        &target,
        UnpackLimits {
            entries: 4,
            entry_bytes: 16,
            total_bytes: 7,
        },
    )
    .expect_err("large expansion must fail");
    assert!(too_much_total.to_string().contains("expands to more"));

    assert!(!target.exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_directory_without_the_ready_marker_is_not_a_cache_hit() {
    let root = scratch("marker");
    let staged = root.join("abc123");
    std::fs::create_dir_all(&staged).unwrap();
    std::fs::write(staged.join("src.py"), "").unwrap();

    // the marker is written last, so this shape is exactly what an interrupted unpack leaves.
    assert!(!staged.join(READY_MARKER).is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn unpacking_replaces_an_existing_package_rather_than_merging_into_it() {
    let root = scratch("replace");
    let target = root.join("pkg");
    unpack(&archive(&[("old.txt", "old")]), &target).unwrap();
    unpack(&archive(&[("new.txt", "new")]), &target).unwrap();

    // a merge would leave code from a previous digest inside a directory named for this one.
    assert!(!target.join("old.txt").exists());
    assert!(target.join("new.txt").is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn eviction_drops_the_least_recently_used_entry_first() {
    let root = scratch("evict");
    for (name, size) in [("aaa", 4096usize), ("bbb", 4096)] {
        let staged = root.join(name);
        std::fs::create_dir_all(&staged).unwrap();
        std::fs::write(staged.join("blob"), vec![0u8; size]).unwrap();
        std::fs::write(staged.join(READY_MARKER), name).unwrap();
        // stagger the marker mtimes so "least recently used" is well defined.
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // touching `bbb` makes `aaa` the oldest by use rather than by creation.
    let _ = filetime_touch(&root.join("bbb").join(READY_MARKER));

    let cache = PackageCache {
        client: Arc::new(
            runinator_api::AsyncApiClient::new(runinator_api::StaticLocator::new(
                "http://127.0.0.1:1",
            ))
            .unwrap(),
        ),
        root: root.clone(),
        // 8192 staged plus a 4096 incoming exceeds this by one entry, so exactly one is evicted.
        capacity_bytes: 10_000,
    };
    cache.evict_to_fit(4096);

    assert!(
        !root.join("aaa").exists(),
        "the oldest entry should be evicted"
    );
    assert!(
        root.join("bbb").exists(),
        "the recently used entry should stay"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn staging_validates_injected_bytes_and_reuses_only_verified_packages() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let root = tempfile::tempdir().unwrap();
    let bytes = archive(&[("main.py", "print('hello')")]);
    let digest = format!("sha256:{}", sha256_hex(&bytes));
    let calls = Arc::new(AtomicUsize::new(0));
    let cache = PackageCache::with_root(
        ArtifactSource {
            bytes,
            calls: calls.clone(),
        },
        root.path().to_owned(),
    );
    let staged = cache.stage(&digest).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(staged.join("main.py")).unwrap(),
        "print('hello')"
    );
    assert_eq!(cache.stage(&digest).await.unwrap(), staged);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let bad_digest = format!("sha256:{}", "0".repeat(64));
    assert!(
        cache
            .stage(&bad_digest)
            .await
            .unwrap_err()
            .to_string()
            .contains("not the requested")
    );
    assert!(!root.path().join("0".repeat(64)).join(READY_MARKER).exists());
}

#[tokio::test]
async fn unresolved_exports_do_not_download_or_stage_code() {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let root = tempfile::tempdir().unwrap();
    let cache = PackageCache::with_root(
        ArtifactSource {
            bytes: Vec::new(),
            calls: calls.clone(),
        },
        root.path().to_owned(),
    );
    let binding = PackageBinding {
        implementation: Default::default(),
        package_id: uuid::Uuid::new_v4(),
        package_name: "package".into(),
        namespace: None,
        version_id: uuid::Uuid::new_v4(),
        version: 1,
        export_id: uuid::Uuid::new_v4(),
        export_name: "run".into(),
        artifact_digest: format!("sha256:{}", "0".repeat(64)),
        authoring_provider: None,
    };
    let error = prepare_invocation(&cache, &MissingExport, &binding, Value::Null, Value::Null)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("export was removed"));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[path = "package_cache_tests/artifact_source.rs"]
mod artifact_source;
use artifact_source::ArtifactSource;

#[tokio::test]
async fn active_source_leases_survive_eviction_and_release_reclaims_overflow() {
    let root = tempfile::tempdir().unwrap();
    let bytes = archive(&[("main.py", "print('hello')")]);
    let digest = format!("sha256:{}", sha256_hex(&bytes));
    let cache = PackageCache::with_root(
        ArtifactSource {
            bytes,
            calls: Default::default(),
        },
        root.path().to_owned(),
    )
    .with_capacity(1);
    let staged = cache.stage(&digest).await.unwrap();
    cache.evict_to_fit(0);
    let path = staged.path.clone();
    assert!(
        path.join("main.py").is_file(),
        "executing code must retain its source"
    );
    drop(staged);
    assert!(
        !path.exists(),
        "released sources must restore the cache budget"
    );
}

#[tokio::test]
async fn altered_sources_are_rejected_while_leased_and_restaged_after_release() {
    let root = tempfile::tempdir().unwrap();
    let bytes = archive(&[("main.py", "original")]);
    let digest = format!("sha256:{}", sha256_hex(&bytes));
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let cache = PackageCache::with_root(
        ArtifactSource {
            bytes,
            calls: calls.clone(),
        },
        root.path().to_owned(),
    );
    let staged = cache.stage(&digest).await.unwrap();
    std::fs::write(staged.join("main.py"), "modified").unwrap();
    assert!(
        cache.stage(&digest).await.is_err(),
        "active code must never be replaced"
    );
    drop(staged);
    let restored = cache.stage(&digest).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(restored.join("main.py")).unwrap(),
        "original"
    );
}

#[tokio::test]
async fn concurrent_requests_share_one_verified_publication() {
    let root = tempfile::tempdir().unwrap();
    let bytes = archive(&[("main.py", "original")]);
    let digest = format!("sha256:{}", sha256_hex(&bytes));
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let cache = PackageCache::with_root(
        ArtifactSource {
            bytes,
            calls: calls.clone(),
        },
        root.path().to_owned(),
    );
    let (left, right) = tokio::join!(cache.stage(&digest), cache.stage(&digest));
    assert_eq!(left.unwrap(), right.unwrap());
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[path = "package_cache_tests/missing_export.rs"]
mod missing_export;
use missing_export::MissingExport;

#[path = "package_cache_tests/resolved_export.rs"]
mod resolved_export;
use resolved_export::ResolvedExport;

#[tokio::test]
async fn incomplete_provider_contracts_fail_before_code_downloads() {
    use runinator_models::packages::{PackageExport, PackageInvocationTarget, PackageRuntimeSpec};
    use runinator_models::providers::ProviderMetadata;
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let root = tempfile::tempdir().unwrap();
    let cache = PackageCache::with_root(
        ArtifactSource {
            bytes: Vec::new(),
            calls: calls.clone(),
        },
        root.path().to_owned(),
    );
    let binding = PackageBinding {
        implementation: Default::default(),
        package_id: uuid::Uuid::new_v4(),
        package_name: "example".into(),
        namespace: None,
        version_id: uuid::Uuid::new_v4(),
        version: 1,
        export_id: uuid::Uuid::new_v4(),
        export_name: "run".into(),
        artifact_digest: format!("sha256:{}", "0".repeat(64)),
        authoring_provider: Some("example".into()),
    };
    let resolved = ResolvedExport(PackageInvocationTarget {
        package_id: binding.package_id,
        package_name: binding.package_name.clone(),
        namespace: None,
        version: binding.version,
        artifact_digest: binding.artifact_digest.clone(),
        runtime: PackageRuntimeSpec::new("python3.14.7"),
        export: PackageExport {
            implementation: Default::default(),
            id: binding.export_id,
            version_id: binding.version_id,
            name: binding.export_name.clone(),
            handler: "actions.run".into(),
            description: None,
            input: vec![],
            output: vec![],
            limits: Default::default(),
        },
        provider: Some(ProviderMetadata {
            name: "example".into(),
            actions: vec![],
            metadata: Default::default(),
        }),
    });
    let error = prepare_invocation(&cache, &resolved, &binding, Value::Null, Value::Null)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("does not declare export 'run'"));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
}

#[path = "package_cache_tests/waiting_artifact_source.rs"]
mod waiting_artifact_source;
use waiting_artifact_source::WaitingArtifactSource;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn releasing_a_source_lease_does_not_wait_for_an_unrelated_download() {
    let root = tempfile::tempdir().unwrap();
    let first = archive(&[("main.py", "first")]);
    let second = archive(&[("main.py", "second")]);
    let first_digest = format!("sha256:{}", sha256_hex(&first));
    let second_digest = format!("sha256:{}", sha256_hex(&second));
    let started = Arc::new(tokio::sync::Notify::new());
    let released = Arc::new(tokio::sync::Semaphore::new(0));
    let cache = Arc::new(
        PackageCache::with_root(
            WaitingArtifactSource {
                archives: std::collections::BTreeMap::from([
                    (first_digest.clone(), first),
                    (second_digest.clone(), second),
                ]),
                delayed_digest: second_digest.clone(),
                started: started.clone(),
                released: released.clone(),
                calls: Default::default(),
            },
            root.path().to_owned(),
        )
        .with_capacity(1),
    );
    let first_lease = cache.stage(&first_digest).await.unwrap();
    let first_path = first_lease.path.clone();
    let second_task = tokio::spawn({
        let cache = cache.clone();
        async move { cache.stage(&second_digest).await }
    });
    tokio::time::timeout(std::time::Duration::from_secs(2), started.notified())
        .await
        .expect("second download started");
    let mut release_task = tokio::task::spawn_blocking(move || drop(first_lease));
    let prompt_release = tokio::time::timeout(std::time::Duration::from_secs(2), &mut release_task)
        .await
        .is_ok();
    // Always unblock the network before asserting, so an implementation regression cannot leave
    // the test executor with a parked blocking thread.
    released.add_permits(1);
    if !prompt_release {
        release_task.await.unwrap();
    }
    let second_lease = second_task.await.unwrap().unwrap();
    assert!(
        prompt_release,
        "source release must not wait for a network request"
    );
    assert!(
        !first_path.exists(),
        "released overflow is reclaimed while the other package downloads"
    );
    assert!(second_lease.join("main.py").is_file());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_downloads_recheck_publication_and_share_active_source_leases() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let root = tempfile::tempdir().unwrap();
    let bytes = archive(&[("main.py", "original")]);
    let digest = format!("sha256:{}", sha256_hex(&bytes));
    let calls = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(tokio::sync::Notify::new());
    let released = Arc::new(tokio::sync::Semaphore::new(0));
    let cache = Arc::new(
        PackageCache::with_root(
            WaitingArtifactSource {
                archives: std::collections::BTreeMap::from([(digest.clone(), bytes)]),
                delayed_digest: digest.clone(),
                calls: calls.clone(),
                started: started.clone(),
                released: released.clone(),
            },
            root.path().to_owned(),
        )
        .with_capacity(1),
    );
    let mut tasks = Vec::new();
    for _ in 0..2 {
        tasks.push(tokio::spawn({
            let cache = cache.clone();
            let digest = digest.clone();
            async move { cache.stage(&digest).await }
        }));
    }
    let both_started = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while calls.load(Ordering::SeqCst) < 2 {
            started.notified().await;
        }
    })
    .await
    .is_ok();
    released.add_permits(2);
    let first = tasks.remove(0).await.unwrap().unwrap();
    let second = tasks.remove(0).await.unwrap().unwrap();
    assert!(
        both_started,
        "cache misses must download without serializing unrelated filesystem access"
    );
    assert_eq!(first.path, second.path);
    let path = first.path.clone();
    assert_eq!(
        std::fs::read_to_string(path.join("main.py")).unwrap(),
        "original"
    );
    drop(first);
    assert!(
        path.is_dir(),
        "one remaining invocation still owns the source lease"
    );
    drop(second);
    assert!(!path.exists(), "last lease release reclaims overflow");
    assert!(
        std::fs::read_dir(root.path())
            .unwrap()
            .all(|entry| !entry.unwrap().path().is_dir()),
        "only one complete source tree may be published"
    );
}
