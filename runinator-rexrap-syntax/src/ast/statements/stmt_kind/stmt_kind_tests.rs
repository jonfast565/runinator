use super::*;

#[test]
fn mutex_children_are_visible_and_mutable() {
    let mut kind = StmtKind::Mutex(MutexStmt {
        name: "lock".into(),
        poll_interval: None,
        timeout: None,
        hold: None,
        release: false,
        body: Vec::new(),
    });
    assert_eq!(kind.child_blocks().len(), 1);
    let mut document = crate::parse_document(
        r#"workflow "test" v1 { do { let work = console.run(command: "go") } }"#,
    )
    .unwrap();
    kind.child_blocks_mut()[0].push(document.workflows.remove(0).body.remove(0));
    assert_eq!(kind.child_blocks()[0][0].label.as_deref(), Some("work"));
}
