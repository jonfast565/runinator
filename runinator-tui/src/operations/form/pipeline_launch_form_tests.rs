//! Guided pipeline defaults and typed overrides.
use super::*;

#[test]
fn guided_form_seeds_defaults_and_accepts_typed_overrides() {
    let pipeline: runinator_models::pipelines::Pipeline =
        serde_json::from_value(serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000001", "name": "sample",
            "defaults": {"default_parameters": {"count": 2, "region": "east"}}
        }))
        .expect("pipeline fixture");
    let mut form = PipelineLaunchForm::new(&pipeline).expect("guided form");
    assert!(form.prompt().contains("count"));
    form.buffer = "3".into();
    assert!(!form.advance().expect("first field"));
    assert!(form.prompt().contains("region"));
    assert!(form.advance().expect("use default"));
    let (_, value) = form.finish();
    let value: serde_json::Value = value.into();
    assert_eq!(value, serde_json::json!({"count": 3, "region": "east"}));
}
