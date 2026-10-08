use super::*;

#[test]
fn required_url_preserves_supplied_values() {
    for url in ["postgres://db", "mysql://db", "", "  "] {
        assert_eq!(required_database_url(Some(url.into())).unwrap(), url);
    }
}

#[test]
fn required_url_preserves_missing_url_error() {
    assert_eq!(
        required_database_url(None).unwrap_err().to_string(),
        "--database-url must be provided when --database=postgres/mariadb"
    );
}

#[test]
fn sqlite_path_creates_parents_without_creating_database() {
    let root = std::env::temp_dir().join(format!(
        "runinator-db-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let path = root.join("nested").join("database.sqlite");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let result = runtime.block_on(prepare_sqlite_path(path.clone()));
    let parent_exists = path.parent().unwrap().is_dir();
    let database_exists = path.exists();
    std::fs::remove_dir_all(&root).unwrap();

    assert_eq!(result.unwrap(), path.to_string_lossy());
    assert!(parent_exists);
    assert!(!database_exists);
}

#[test]
fn sqlite_path_without_parent_is_returned_unchanged() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    assert_eq!(
        runtime
            .block_on(prepare_sqlite_path(PathBuf::new()))
            .unwrap(),
        ""
    );
}
