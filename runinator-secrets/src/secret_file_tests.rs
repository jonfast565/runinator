//! atomic secret-file persistence.

use super::*;

#[test]
fn replaces_a_secret_without_leaving_a_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agent.key");
    write_secret_file_atomic(&path, b"first").unwrap();
    write_secret_file_atomic(&path, b"second").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"second");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn failed_replacement_cleans_up_the_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agent.key");
    std::fs::create_dir(&path).unwrap();
    let existing = path.join("existing");
    std::fs::write(&existing, b"preserved").unwrap();

    assert!(write_secret_file_atomic(&path, b"replacement").is_err());
    assert_eq!(std::fs::read(&existing).unwrap(), b"preserved");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn replacement_has_owner_only_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agent.key");
    std::fs::write(&path, b"old").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

    write_secret_file_atomic(&path, b"new").unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
