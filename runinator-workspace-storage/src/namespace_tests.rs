//! Portable component names and bounded virtual paths.
use super::*;

#[test]
fn namespace_accepts_portable_names_and_virtual_root_paths() {
    for name in ["file", "a b", "世界", "a.txt"] {
        assert!(validate_name(name).is_ok());
    }
    assert_eq!(components("/").unwrap(), Vec::<&str>::new());
    assert_eq!(components("/a/b").unwrap(), vec!["a", "b"]);
    for name in ["", ".", "..", "a/b", "a\\b", "a\0b"] {
        assert!(validate_name(name).is_err(), "{name:?}");
    }
    assert!(validate_name(&"a".repeat(256)).is_err());
}

#[test]
fn namespace_bounds_depth_and_total_path_length() {
    assert!(components(&vec!["a"; 128].join("/")).is_ok());
    assert!(components(&vec!["a"; 129].join("/")).is_err());
    assert!(components(&vec!["a".repeat(255); 20].join("/")).is_err());
}
