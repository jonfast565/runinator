use super::*;

#[test]
fn loads_and_filters_a_corpus() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("review.json"),
        r#"{"workflow":"Review","cases":[{"name":"approve","input":{},"expect":{"pointer":"/next","equals":"merge"}},{"name":"repair","input":{},"expect":{"pointer":"/next","equals":"repair"}}]}"#,
    )
    .unwrap();
    let cases = load_eval_cases(dir.path(), Some("approve")).unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].0.as_deref(), Some("Review"));
    assert_eq!(cases[0].1.name, "approve");
}
