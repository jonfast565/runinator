use super::*;

#[test]
fn relative_reads_and_writes_stay_under_the_canonical_root() {
    let root = tempfile::tempdir().unwrap();
    let boundary = ConfinedRoot::new(root.path()).unwrap();
    assert_eq!(
        boundary.resolve_optional("nested/missing.txt").unwrap(),
        None
    );
    let file = boundary.resolve_for_write("nested/file.txt").unwrap();
    fs::write(&file, b"content").unwrap();
    assert_eq!(
        boundary.resolve_existing("./nested/file.txt").unwrap(),
        file
    );
    for path in ["../outside", "/outside", "nested/../file.txt"] {
        assert!(matches!(
            boundary.resolve_for_write(path),
            Err(PathBoundaryError::OutsideRoot)
        ));
    }
}

#[cfg(unix)]
#[test]
fn external_symlinks_are_rejected_before_any_parent_is_created() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("file.txt"), b"original").unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("directory-link")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("file.txt"),
        root.path().join("file-link"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("missing.txt"),
        root.path().join("dangling-link"),
    )
    .unwrap();
    let boundary = ConfinedRoot::new(root.path()).unwrap();
    for relative in ["directory-link/new/file.txt", "file-link"] {
        assert!(matches!(
            boundary.resolve_for_write(relative),
            Err(PathBoundaryError::OutsideRoot)
        ));
    }
    assert!(boundary.resolve_for_write("dangling-link").is_err());
    assert!(matches!(
        boundary.resolve_optional("directory-link/missing.txt"),
        Err(PathBoundaryError::OutsideRoot)
    ));
    assert!(!outside.path().join("new").exists());
    assert!(!outside.path().join("missing.txt").exists());
    assert_eq!(
        fs::read(outside.path().join("file.txt")).unwrap(),
        b"original"
    );
}

#[cfg(unix)]
#[test]
fn existing_internal_symlinks_and_a_symlinked_root_resolve_to_the_same_boundary() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("file.txt"), b"original").unwrap();
    std::os::unix::fs::symlink(&root, temp.path().join("root-alias")).unwrap();
    std::os::unix::fs::symlink(root.join("file.txt"), root.join("file-link")).unwrap();
    let boundary = ConfinedRoot::new(temp.path().join("root-alias")).unwrap();
    let resolved = boundary.resolve_for_write("file-link").unwrap();
    assert_eq!(resolved, fs::canonicalize(root.join("file.txt")).unwrap());
    fs::write(resolved, b"updated").unwrap();
    assert_eq!(fs::read(root.join("file.txt")).unwrap(), b"updated");
}
