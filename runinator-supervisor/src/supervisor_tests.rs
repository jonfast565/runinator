use super::*;

fn temp_logs_dir(tag: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!(
        "runinator-supervisor-log-test-{tag}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn retention(max_age_days: u64, max_files: usize, max_bytes: u64) -> LogRetentionConfig {
    LogRetentionConfig {
        max_age_days,
        max_files,
        max_bytes,
    }
}

#[test]
fn pruning_enforces_file_count_without_deleting_active_log() {
    let dir = temp_logs_dir("count");
    let oldest = dir.join("a.log");
    let middle = dir.join("b.log");
    let active = dir.join("c.log");
    fs::write(&oldest, b"oldest").unwrap();
    fs::write(&middle, b"middle").unwrap();
    fs::write(&active, b"active").unwrap();
    fs::write(dir.join("keep.txt"), b"not a supervisor log").unwrap();

    let deleted = prune_logs(
        &dir,
        &retention(0, 2, 0),
        &HashSet::from([active.clone()]),
        SystemTime::now(),
    )
    .unwrap();

    assert_eq!(deleted, 1);
    assert!(!oldest.exists());
    assert!(middle.exists());
    assert!(active.exists());
    assert!(dir.join("keep.txt").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pruning_enforces_age_and_byte_limits() {
    let dir = temp_logs_dir("age-bytes");
    let old = dir.join("a.log");
    let excess = dir.join("b.log");
    let active = dir.join("c.log");
    fs::write(&old, b"four").unwrap();
    fs::write(&excess, b"four").unwrap();
    fs::write(&active, b"four").unwrap();
    let protected = HashSet::from([active.clone()]);

    let two_days_from_now = SystemTime::now() + Duration::from_secs(2 * 86_400);
    let deleted = prune_logs(&dir, &retention(1, 0, 5), &protected, two_days_from_now).unwrap();

    assert_eq!(deleted, 2);
    assert!(!old.exists());
    assert!(!excess.exists());
    assert!(active.exists());
    fs::remove_dir_all(dir).unwrap();
}
