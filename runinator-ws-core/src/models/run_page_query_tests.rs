use super::*;

#[test]
fn page_request_checks_filters_cursor_and_limit() {
    let query = RunPageQuery {
        status: Some("failed".into()),
        order: Some("asc".into()),
        limit: Some(usize::MAX),
        ..Default::default()
    };
    let search = query.search::<WorkflowRun>().unwrap();
    assert_eq!(search.status.as_deref(), Some("failed"));
    assert!(!search.descending);
    assert_eq!(search.limit, 101);
    assert!(
        RunPageQuery {
            cursor: Some("bad".into()),
            ..Default::default()
        }
        .search::<WorkflowRun>()
        .is_err()
    );
    assert!(
        RunPageQuery {
            status: Some("bogus".into()),
            ..Default::default()
        }
        .search::<WorkflowRun>()
        .is_err()
    );
    assert!(
        RunPageQuery {
            created_from: Some(5),
            created_to: Some(4),
            ..Default::default()
        }
        .search::<WorkflowRun>()
        .is_err()
    );
}
