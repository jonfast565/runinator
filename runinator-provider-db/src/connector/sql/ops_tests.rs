//! row decoding through pooled queries and transactional scripts.
use super::*;

#[cfg(feature = "sqlite")]
#[test]
fn sqlite_query_and_script_preserve_typed_rows_and_empty_metadata() {
    crate::helpers::build_runtime().unwrap().block_on(async {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        let timeout = std::time::Duration::from_secs(30);
        let text = "select 7 as id, 'first' as label, null as missing \
                    union all select 8, 'second', 'present'";
        let queried = sqlite::query(&pool, text, &[], timeout).await.unwrap();
        assert_eq!(
            queried.rows[0],
            vec![
                serde_json::json!(7),
                serde_json::json!("first"),
                Value::Null
            ]
        );
        assert_eq!(
            queried.rows[1],
            vec![
                serde_json::json!(8),
                serde_json::json!("second"),
                serde_json::json!("present")
            ]
        );

        let steps = [
            SqlStep {
                text: text.into(),
                params: vec![],
                returns_rows: true,
            },
            SqlStep {
                text: "select 7 as id where 0".into(),
                params: vec![],
                returns_rows: true,
            },
        ];
        for transactional in [false, true] {
            let outcomes = sqlite::script(&pool, &steps, transactional, timeout)
                .await
                .unwrap();
            let crate::rowset::StepOutcome::Rows(rows) = &outcomes[0] else {
                panic!("expected rows");
            };
            assert_eq!(rows.to_rows_json(), queried.to_rows_json());
            let crate::rowset::StepOutcome::Rows(empty) = &outcomes[1] else {
                panic!("expected an empty row set");
            };
            assert!(empty.rows.is_empty());
            // pooled queries describe empty results; transaction steps retain no metadata.
            if transactional {
                assert!(empty.columns.is_empty());
            } else {
                assert_eq!(empty.columns.len(), 1);
                assert_eq!(empty.columns[0].name, "id");
            }
        }
        pool.close().await;
    });
}
