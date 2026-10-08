//! Effect output, workspace paths, deadlines, and terminal AI usage.

use super::*;
use runinator_models::ai_usage::{AiTokenUsage, AiUsage};

#[test]
fn terminal_usage_can_only_be_attached_once() {
    let retained = RetainedAiUsage::default();
    retained.retain(AiUsage {
        provider: "openai".into(),
        model: "gpt-test".into(),
        tokens: AiTokenUsage {
            input_tokens: 3,
            ..Default::default()
        },
        provider_cost_microusd: None,
    });

    assert_eq!(retained.take().unwrap().tokens.input_tokens, 3);
    assert!(retained.take().is_none());
}

use chrono::{Duration, Utc};

#[test]
fn workspace_keys_cannot_escape_the_configured_root() {
    assert!(validate_workspace_key("admissions/example/source/1-id").is_ok());
    assert!(validate_workspace_key("../outside").is_err());
    assert!(validate_workspace_key("/absolute").is_err());
    assert!(validate_workspace_key("").is_err());
}

#[test]
fn action_timeout_is_capped_by_the_messages_remaining_lifetime() {
    let now = Utc::now();
    assert_eq!(
        remaining_action_timeout(60, Some(now + Duration::seconds(12)), now),
        Some(12)
    );
    assert_eq!(remaining_action_timeout(60, None, now), Some(60));
}

#[test]
fn action_does_not_start_with_less_than_one_second_remaining() {
    let now = Utc::now();
    assert_eq!(
        remaining_action_timeout(60, Some(now + Duration::milliseconds(999)), now),
        None
    );
    assert_eq!(
        remaining_action_timeout(60, Some(now - Duration::seconds(1)), now),
        None
    );
}

#[test]
fn workspace_reference_preserves_outputs_and_replaces_stale_references() {
    let reference = runinator_models::json!({"key": "checkout", "version": 2});
    for output in [
        None,
        Some(Value::Null),
        Some(Value::from(7)),
        Some(runinator_models::json!([1, 2])),
    ] {
        let expected = output.clone().unwrap_or_default();
        let enriched = output_with_workspace(output, reference.clone());
        assert_eq!(enriched["result"], expected);
        assert_eq!(enriched["workspace"], reference);
    }
    assert_eq!(
        output_with_workspace(
            Some(runinator_models::json!({"answer": 42, "workspace": "stale"})),
            reference.clone(),
        ),
        runinator_models::json!({"answer": 42, "workspace": reference}),
    );
}
