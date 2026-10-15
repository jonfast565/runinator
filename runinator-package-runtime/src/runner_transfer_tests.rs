use super::*;
#[test]
fn round_trip_preserves_workspace_edits_deletions_and_modes() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let target = temp.path().join("target");
    std::fs::create_dir(&source).unwrap();
    std::fs::create_dir(&target).unwrap();
    std::fs::write(source.join("changed"), "new contents").unwrap();
    std::fs::write(target.join("deleted"), "old contents").unwrap();
    let mut bytes = Vec::new();
    export_directory(&source, &mut bytes, Default::default()).unwrap();
    import_directory(bytes.as_slice(), &target, Default::default()).unwrap();
    assert_eq!(
        std::fs::read(target.join("changed")).unwrap(),
        b"new contents"
    );
    assert!(!target.join("deleted").exists());
}
#[test]
fn invalid_or_oversized_transfer_preserves_existing_workspace() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("old"), "keep").unwrap();
    assert!(import_directory(b"bad data".as_slice(), temp.path(), Default::default()).is_err());
    assert_eq!(std::fs::read(temp.path().join("old")).unwrap(), b"keep");
}

#[cfg(unix)]
#[test]
fn transfer_refuses_a_symlink_destination_without_touching_its_target() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("original");
    let source = temp.path().join("source");
    std::fs::create_dir(&original).unwrap();
    std::fs::create_dir(&source).unwrap();
    std::fs::write(original.join("keep"), "original").unwrap();
    std::fs::write(source.join("replacement"), "new").unwrap();
    let mut archive = Vec::new();
    export_directory(&source, &mut archive, Default::default()).unwrap();
    let link = temp.path().join("link");
    std::os::unix::fs::symlink(&original, &link).unwrap();
    assert!(import_directory(archive.as_slice(), &link, Default::default()).is_err());
    assert_eq!(std::fs::read(original.join("keep")).unwrap(), b"original");
    assert!(!original.join("replacement").exists());
}

#[cfg(unix)]
#[test]
fn replacement_preserves_read_only_root_and_file_modes() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let target = temp.path().join("target");
    std::fs::create_dir(&source).unwrap();
    std::fs::write(source.join("script"), "executable").unwrap();
    std::fs::set_permissions(
        source.join("script"),
        std::fs::Permissions::from_mode(0o555),
    )
    .unwrap();
    std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o555)).unwrap();
    let mut archive = Vec::new();
    export_directory(&source, &mut archive, Default::default()).unwrap();
    import_directory(archive.as_slice(), &target, Default::default()).unwrap();
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o555
    );
    assert_eq!(
        std::fs::metadata(target.join("script"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o555
    );
    // restore writable roots so the test's temporary directory can be removed.
    for root in [&source, &target] {
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}
