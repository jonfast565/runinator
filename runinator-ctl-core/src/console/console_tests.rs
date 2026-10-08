//! covers portable console parsing and completion.

use super::*;

#[test]
fn parses_and_validates_clap_commands() {
    let parsed = parse_line(":runs list --status running --json").unwrap();
    let ParsedLine::Command {
        path, flags, json, ..
    } = parsed
    else {
        panic!("expected command");
    };
    assert_eq!(path, ["runs", "list"]);
    assert_eq!(flags["status"], ["running"]);
    assert!(json);
}

#[test]
fn completion_is_derived_from_clap() {
    assert_eq!(complete(":workfl").options, ["workflows"]);
    assert_eq!(
        complete(":settings list --kind ").options,
        ["config", "secret"]
    );
}

#[test]
fn parses_console_local_arguments_without_clap_validation() {
    let parsed =
        parse_line(r#":run workflow 'daily job' --debug --param x=1 --param y=2 with '{"x": 1}'"#)
            .unwrap();
    assert_eq!(
        serde_json::to_value(parsed).unwrap(),
        serde_json::json!({
            "kind": "command",
            "path": ["run", "workflow"],
            "args": ["daily job", "with", "{\"x\": 1}"],
            "raw_args": ["'daily job'", "with", "'{\"x\": 1}'"],
            "flags": {"param": ["x=1", "y=2"]},
            "switches": ["debug"],
            "json": false,
            "console_local": true
        })
    );
}

#[test]
fn rejects_partial_command_paths_and_preserves_parser_errors() {
    assert!(
        parse_line(":runs")
            .unwrap_err()
            .starts_with("unknown console command 'runs'")
    );
    assert!(
        parse_line(":runs list --missing")
            .unwrap_err()
            .contains("--missing")
    );
    assert_eq!(
        parse_line(":help 'unfinished").unwrap_err(),
        "unterminated quote"
    );
    assert_eq!(parse_line(" : ").unwrap(), ParsedLine::Empty);
}

#[test]
fn completes_nested_paths_and_hints_after_complete_paths() {
    assert_eq!(complete(":run ").options, ["pipeline", "workflow"]);
    assert_eq!(
        complete(":runs terminal ").options,
        ["close", "input", "resize"]
    );
    assert_eq!(
        complete(":run workflow ").hint.as_deref(),
        Some("<workflow>  workflow id or name")
    );
    assert_eq!(complete(":runs show ").hint.as_deref(), Some("<ID>"));
    assert_eq!(complete(":settings list --kind s").options, ["secret"]);
    assert_eq!(complete("  :workfl").start, 3);
    assert_eq!(
        complete("1 + 2"),
        Completion {
            start: 5,
            options: Vec::new(),
            hint: None
        }
    );
}
