//! File descriptors remain portable after worker materialization.

use super::*;

#[test]
fn materialized_paths_do_not_survive_descriptor_round_trips() {
    let descriptor = FileDescriptor {
        id: Uuid::from_u128(1),
        name: "report.csv".into(),
        path: "reports/report.csv".into(),
        mime_type: "text/csv".into(),
        size_bytes: 2,
        sha256: "a".repeat(64),
    };
    let portable = descriptor.to_value();
    assert_eq!(
        portable,
        crate::json!({
            "id": descriptor.id,
            "name": "report.csv",
            "path": "reports/report.csv",
            "mime_type": "text/csv",
            "size_bytes": 2,
            "sha256": "a".repeat(64),
        })
    );

    let materialized = with_local_path(&descriptor, "/tmp/effect/report.csv".into());
    assert_eq!(materialized["local_path"], "/tmp/effect/report.csv");
    let decoded = FileDescriptor::from_value(&materialized).unwrap();
    assert_eq!(decoded, descriptor);
    assert_eq!(decoded.to_value(), portable);
}
