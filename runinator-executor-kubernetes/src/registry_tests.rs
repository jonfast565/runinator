use super::*;
#[test]
fn image_references_follow_oci_registry_defaults() {
    assert_eq!(
        reference("python:3.14").unwrap(),
        (
            "registry-1.docker.io".into(),
            "library/python".into(),
            "3.14".into()
        )
    );
    assert_eq!(
        reference("library/python").unwrap(),
        (
            "registry-1.docker.io".into(),
            "library/python".into(),
            "latest".into()
        )
    );
    assert_eq!(
        reference("localhost:5000/prepared:v1").unwrap(),
        ("localhost:5000".into(), "prepared".into(), "v1".into())
    );
    assert!(reference("python@sha256:bad").is_err());
}
