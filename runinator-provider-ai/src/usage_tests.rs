//! AI token and cost normalization.
use super::*;
use runinator_models::json;

#[test]
fn normalizes_claude_tokens_and_exact_cost() {
    let usage = claude_usage(
        &json!({
            "model": "claude-test",
            "usage": {
                "input_tokens": 10,
                "cache_read_input_tokens": 3,
                "cache_creation_input_tokens": 2,
                "output_tokens": 4
            },
            "total_cost_usd": 0.012345
        }),
        "fallback",
    )
    .unwrap();
    assert_eq!(usage.model, "claude-test");
    assert_eq!(usage.tokens.total_tokens(), 19);
    assert_eq!(usage.provider_cost_microusd, Some(12_345));
}

#[test]
fn normalizes_flat_and_nested_codex_usage() {
    let flat = codex_usage(
        &json!({"input_tokens": 4, "output_tokens": 2}),
        Some("gpt-test"),
    )
    .unwrap();
    assert_eq!(flat.tokens.input_tokens, 4);
    assert_eq!(flat.model, "gpt-test");

    let nested = codex_usage(
        &json!({"total":{"inputTokens":5,"cachedInputTokens":2,"outputTokens":3}}),
        None,
    )
    .unwrap();
    assert_eq!(nested.tokens.cached_input_tokens, 2);
}

#[test]
fn missing_or_malformed_usage_remains_unaccounted() {
    assert!(claude_usage(&json!({"result":"ok"}), "fallback").is_none());
    assert!(
        claude_usage(
            &json!({"usage":{"input_tokens":"many"},"total_cost_usd":"unknown"}),
            "fallback"
        )
        .is_none()
    );
    assert!(codex_usage(&json!({"total":{"inputTokens":"many"}}), None).is_none());
    assert!(copilot_usage(&json!({"inputTokens":"many"}), None).is_none());
}

#[test]
fn claude_cost_without_tokens_is_still_accounted() {
    let usage = claude_usage(
        &json!({"usage":{},"total_cost_usd":0.0000015}),
        "claude-test",
    )
    .unwrap();
    assert_eq!(usage.provider_cost_microusd, Some(2));
    assert!(usage.tokens.is_empty());
}

#[test]
fn normalizes_copilot_usage() {
    let usage = copilot_usage(
        &json!({
            "model": "copilot-test",
            "inputTokens": 9,
            "cachedInputTokens": 4,
            "outputTokens": 3,
        }),
        None,
    )
    .unwrap();
    assert_eq!(usage.provider, "github_copilot");
    assert_eq!(usage.tokens.input_tokens, 5);
    assert_eq!(usage.tokens.cached_input_tokens, 4);
    assert_eq!(usage.tokens.output_tokens, 3);
}
