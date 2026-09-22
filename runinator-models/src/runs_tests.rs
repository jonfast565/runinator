use super::*;

#[test]
fn run_page_truncates_at_boundary_and_rejects_bad_cursors() {
    let ids = [Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7()];
    let page = RunPage::from_rows(ids.to_vec(), 2, |id| format!("123:{id}"));
    assert_eq!(page.items, ids[..2]);
    assert_eq!(
        RunPage::<Uuid>::parse_cursor(page.next_cursor.as_deref().unwrap()),
        Some((123, ids[1]))
    );
    assert_eq!(RunPage::<Uuid>::parse_cursor("123:not-a-uuid"), None);
    assert!(
        RunPage::from_rows(ids[..2].to_vec(), 2, |id| id.to_string())
            .next_cursor
            .is_none()
    );
}
