use super::backend::{is_transient_delete_database_error, is_transient_delete_error};

#[test]
fn non_database_errors_are_not_transient_delete_errors() {
    assert!(!is_transient_delete_error(&sqlx::Error::RowNotFound));
    assert!(!is_transient_delete_error(&sqlx::Error::PoolTimedOut));
}

#[test]
fn backend_deadlock_and_lock_codes_are_transient_delete_errors() {
    for code in [
        "40001", "40P01", "55P03", "1205", "1213", "5", "6", "261", "262", "517", "518", "773",
    ] {
        assert!(
            is_transient_delete_database_error(Some(code), ""),
            "expected {code} to be retryable"
        );
    }
}

#[test]
fn permanent_database_errors_are_not_transient_delete_errors() {
    assert!(!is_transient_delete_database_error(
        Some("23503"),
        "foreign key violation"
    ));
    assert!(!is_transient_delete_database_error(
        Some("1062"),
        "duplicate entry"
    ));
}

#[test]
fn sqlite_lock_messages_are_transient_without_a_code() {
    assert!(is_transient_delete_database_error(
        None,
        "database is locked"
    ));
    assert!(is_transient_delete_database_error(None, "Database is busy"));
    assert!(is_transient_delete_database_error(
        None,
        "database table is locked"
    ));
}

#[tokio::test]
async fn extra_init_scripts_preserve_order_and_skip_other_extensions() {
    let directory = std::env::temp_dir().join(format!("runi-init-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let paths = ["one.sql", "skip.txt", "two.sql"].map(|name| directory.join(name));
    for (index, path) in paths.iter().enumerate() {
        std::fs::write(path, index.to_string()).unwrap();
    }
    let paths = paths.map(|path| path.to_str().unwrap().to_owned());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let captured = seen.clone();
    super::backend::run_init_scripts(&paths, |script| {
        captured.lock().unwrap().push(script);
        async { Ok(()) }
    })
    .await
    .unwrap();
    assert_eq!(*seen.lock().unwrap(), ["0", "2"]);
    std::fs::remove_dir_all(directory).unwrap();
}
