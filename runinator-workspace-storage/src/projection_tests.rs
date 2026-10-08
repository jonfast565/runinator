//! Projection paths share namespace bounds while requiring a relative non-root path.
use super::*;

#[test]
fn projection_and_namespace_agree_on_components_and_bounds() {
    for path in ["file", "a/b", "a/世界"] {
        assert_eq!(
            path_parts(path).unwrap(),
            namespace::components(path).unwrap()
        );
    }
    for path in ["", "/", "/a", "a/", "a//b", "a/../b", "a\\b"] {
        assert!(path_parts(path).is_err(), "{path:?}");
    }
    assert!(path_parts(&vec!["a"; 129].join("/")).is_err());
    assert!(path_parts(&vec!["a".repeat(255); 20].join("/")).is_err());
}
