use super::*;

#[test]
fn replacement_supports_a_filename_relative_to_the_working_directory() {
    let target = NamedTempFile::new_in(".").unwrap().into_temp_path();
    let filename = Path::new(target.file_name().unwrap());
    atomic_replace(filename, b"first").unwrap();
    atomic_replace(filename, b"replacement").unwrap();
    assert_eq!(fs::read(filename).unwrap(), b"replacement");
    assert_eq!(fs::read(&target).unwrap(), b"replacement");
}
#[test]
fn replacement_positional_reads_and_limits_keep_their_contracts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("metadata");
    atomic_replace(&path, b"original").unwrap();
    atomic_replace(&path, b"replacement").unwrap();
    assert_eq!(read_file_limited(&path, 11).unwrap(), b"replacement");
    assert!(matches!(
        read_file_limited(&path, 10),
        Err(FileError::ReadLimitBefore)
    ));
    assert!(matches!(
        read_limited(&mut &b"growth"[..], 2),
        Err(FileError::ReadLimitDuring)
    ));
    let file = File::open(&path).unwrap();
    let mut bytes = [0; 4];
    read_at(&file, &mut bytes, 2).unwrap();
    assert_eq!(&bytes, b"plac");
    assert!(matches!(
        read_at(&file, &mut bytes, 10),
        Err(FileError::Truncated)
    ));
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}
#[test]
fn copying_includes_nested_files_and_skips_symlinks() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source");
    let target = directory.path().join("target");
    fs::create_dir_all(source.join("nested")).unwrap();
    fs::write(source.join("nested/file"), b"bytes").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("nested/file", source.join("link")).unwrap();
    copy_dir_recursive(&source, &target).unwrap();
    assert_eq!(fs::read(target.join("nested/file")).unwrap(), b"bytes");
    assert!(!target.join("link").exists());
}
