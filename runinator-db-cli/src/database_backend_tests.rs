use super::DatabaseBackend;
use clap::ValueEnum;

#[test]
fn database_backend_labels_are_stable() {
    assert_eq!(DatabaseBackend::Sqlite.label(), "sqlite");
    assert_eq!(DatabaseBackend::Postgres.label(), "postgres");
    assert_eq!(DatabaseBackend::Mariadb.label(), "mariadb");
}

#[test]
fn retired_database_names_are_rejected() {
    assert!(DatabaseBackend::from_str("mariadb", true).is_ok());
    assert!(DatabaseBackend::from_str("mysql", true).is_err());
    assert!(DatabaseBackend::from_str("mongodb", true).is_err());
}
