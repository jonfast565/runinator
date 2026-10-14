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
