//! completion and hover behaviour, driven against source buffers with a cursor marker.
//!
//! these moved out of `runinator-rexrap`'s suite with the modules they cover: they assert what an
//! editor offers at a position, which is independent of what the compiler makes of the program.

use runinator_models::providers::{
    ActionMetadata, ParameterMetadata, ProviderMetadata, ProviderRuntimeMetadata, ResultMetadata,
    RuninatorType,
};

use crate::{
    RexRapCompletionRequest, RexRapCompletionResponse, RexRapHoverRequest, RexRapHoverResponse,
    complete_source, hover_source,
};
use runinator_rexrap::analysis::GRAMMAR_KEYWORDS;

use crate::documentation::{
    TYPE_COMPLETION_WORDS, keyword_documentation, type_documentation, type_syntax,
};

fn completion_labels(src: &str, marker: &str) -> Vec<String> {
    completion_labels_with_providers(src, marker, completion_providers())
}

fn hover_at(src: &str, marker: &str) -> RexRapHoverResponse {
    let cursor = src.find(marker).expect("marker");
    let source = src.replacen(marker, "", 1);
    hover_source(RexRapHoverRequest {
        source,
        cursor_byte: cursor,
        providers: completion_providers(),
        settings: Vec::new(),
    })
    .expect("hover")
}

fn completion_labels_with_providers(
    src: &str,
    marker: &str,
    providers: Vec<ProviderMetadata>,
) -> Vec<String> {
    let cursor = src.find(marker).expect("marker");
    let source = src.replacen(marker, "", 1);
    complete_source(RexRapCompletionRequest {
        source,
        cursor_byte: cursor,
        providers,
        settings: Vec::new(),
    })
    .items
    .into_iter()
    .map(|item| item.label)
    .collect()
}

fn completion_providers() -> Vec<ProviderMetadata> {
    let issue_type = RuninatorType::open_structure(
        [
            ("key", RuninatorType::String),
            (
                "fields",
                RuninatorType::open_structure(
                    [("summary", RuninatorType::String)],
                    RuninatorType::Any,
                ),
            ),
        ],
        RuninatorType::Any,
    );
    vec![
        ProviderMetadata {
            name: "jira".into(),
            actions: vec![
                ActionMetadata::new("search", "Search Jira issues")
                    .with_parameters(vec![
                        ParameterMetadata::required("base_url", RuninatorType::String),
                        ParameterMetadata::required("token", RuninatorType::String).secret(),
                        ParameterMetadata::optional("email", RuninatorType::String),
                        ParameterMetadata::required("jql", RuninatorType::String),
                    ])
                    .with_results(vec![
                        ResultMetadata::new("issues", RuninatorType::array(issue_type)),
                        ResultMetadata::new("total", RuninatorType::Integer),
                    ]),
                ActionMetadata::new("transition", "Transition a Jira issue").with_parameters(vec![
                    ParameterMetadata::required("key", RuninatorType::String),
                ]),
            ],
            metadata: ProviderRuntimeMetadata::default(),
        },
        ProviderMetadata {
            name: "slack".into(),
            actions: vec![ActionMetadata::new("send_message", "Send a Slack message")],
            metadata: ProviderRuntimeMetadata::default(),
        },
    ]
}

#[test]
fn documents_every_grammar_keyword() {
    let undocumented = GRAMMAR_KEYWORDS
        .iter()
        .copied()
        .filter(|keyword| keyword_documentation(keyword).is_none())
        .collect::<Vec<_>>();
    assert!(
        undocumented.is_empty(),
        "undocumented keywords: {undocumented:?}"
    );
}

#[test]
fn documents_every_type_completion() {
    let undocumented = TYPE_COMPLETION_WORDS
        .iter()
        .copied()
        .filter(|type_name| type_documentation(type_name).is_none())
        .collect::<Vec<_>>();
    assert!(
        undocumented.is_empty(),
        "undocumented types: {undocumented:?}"
    );
}

#[test]
fn keyword_and_type_completions_include_documentation() {
    let response = complete_source(RexRapCompletionRequest {
        source: "workflow \"Docs\" { do {  } }".into(),
        cursor_byte: 24,
        providers: Vec::new(),
        settings: Vec::new(),
    });
    for label in ["workflow", "orchestration", "string", "map", "task"] {
        let item = response
            .items
            .iter()
            .find(|item| item.label == label)
            .unwrap_or_else(|| panic!("missing completion for {label}"));
        assert!(
            item.documentation.is_some(),
            "missing completion documentation for {label}"
        );
    }
}

#[test]
fn hovers_type_constructor_documentation_in_type_positions() {
    let source = r#"
        workflow "Types" {
            params {
                values: map<string>,
                pending: task[string],
                mode: enum["fast", "safe"],
                callback: function<(string) -> string>,
                count: integer range 0..10,
            }
            do {}
        }
    "#;
    for type_name in ["map", "task", "enum", "function", "range"] {
        let cursor_byte = source.find(type_name).expect("type constructor");
        let hover = hover_source(RexRapHoverRequest {
            source: source.into(),
            cursor_byte,
            providers: Vec::new(),
            settings: Vec::new(),
        })
        .unwrap_or_else(|| panic!("missing hover for {type_name}"));
        assert_eq!(hover.kind, "type");
        assert_eq!(
            hover.documentation.as_deref(),
            type_documentation(type_name)
        );
        assert_eq!(hover.detail.as_deref(), type_syntax(type_name));
    }
}

#[test]
fn hovers_user_defined_type_documentation() {
    let hover = hover_at(
        r#"
        workflow "Types" {
            params { ticket: <>Ticket }
            type Ticket { key: string }
            do {}
        }
    "#,
        "<>",
    );
    assert_eq!(hover.kind, "type");
    assert_eq!(
        hover.documentation.as_deref(),
        Some("User-defined type declared in this workflow.")
    );
}

#[test]
fn completes_provider_names_at_action_position() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                ji<>
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"jira".to_string()));
    assert!(labels.contains(&"slack".to_string()));
}

#[test]
fn completes_language_constructs_at_bare_position() {
    let response = complete_source(RexRapCompletionRequest {
        source: r#"
        workflow "Complete" v1 {

            do {
                <>
            }
        }
    "#
        .replace("<>", ""),
        cursor_byte: r#"
        workflow "Complete" v1 {

            do {
                <>
            }
        }
    "#
        .find("<>")
        .expect("marker"),
        providers: completion_providers(),
        settings: Vec::new(),
    });
    let labels = response
        .items
        .iter()
        .map(|item| item.label.as_str())
        .collect::<Vec<_>>();
    assert!(labels.contains(&"let"), "labels: {labels:?}");
    assert!(labels.contains(&"do"), "labels: {labels:?}");
    assert!(labels.contains(&"if"), "labels: {labels:?}");
    assert!(labels.contains(&"for"), "labels: {labels:?}");
    assert!(labels.contains(&"trigger cron"), "labels: {labels:?}");
    assert!(labels.contains(&"gate condition"), "labels: {labels:?}");
    for generated in ["approve", "fail", "input", "race", "set", "until"] {
        assert!(
            labels.contains(&generated),
            "missing {generated}: {labels:?}"
        );
    }
    assert!(response.items.iter().any(|item| item.label == "let"
        && item.kind == "keyword"
        && item.is_snippet
        && item.insert_text.contains("provider")));
}

#[test]
fn completes_and_hovers_correlated_orchestration_authoring() {
    let labels = completion_labels(
        r#"
        pipeline "Correlated" {
            orchestration {
                <>
            }
        }
    "#,
        "<>",
    );
    for expected in [
        "ingress",
        "ingress start",
        "ingress dispatch",
        "orchestration",
        "intent",
        "budget",
        "phase",
        "phase workspace",
        "pipeline workflow",
        "pipeline link",
        "pipeline join",
        "pipeline trigger schedule",
        "exhausted",
        "resources_patch",
        "allow_self_originated",
    ] {
        assert!(
            labels.contains(&expected.to_string()),
            "missing {expected}: {labels:?}"
        );
    }

    let hover = hover_at(
        r#"pipeline "Correlated" { <>orchestration { intent "pause" effect suspend priority 60 } }"#,
        "<>",
    );
    assert_eq!(hover.title, "orchestration");
    assert!(
        hover
            .documentation
            .as_deref()
            .is_some_and(|documentation| documentation.contains("failure budgets"))
    );
}

#[test]
fn gate_completion_and_hover_follow_timeout_policy_syntax() {
    let response = complete_source(RexRapCompletionRequest {
        source: "workflow \"Gate\" { }".into(),
        cursor_byte: 18,
        providers: completion_providers(),
        settings: Vec::new(),
    });
    let gate = response
        .items
        .iter()
        .find(|item| item.label == "gate condition")
        .expect("gate completion");
    assert!(gate.insert_text.contains("on_timeout ${policy}"));

    let hover = hover_at(
        "workflow \"Gate\" { do { gate manual timeout 30s <>on_timeout continue } }",
        "<>",
    );
    assert_eq!(hover.title, "on_timeout");
    assert_eq!(hover.kind, "keyword");
}

#[test]
fn hovers_provider_action_docs_and_signature() {
    let hover = hover_at(
        r#"
        workflow "Hover" v1 {

            do {
                let search = jira.<>search(base_url: "", token: "", jql: "project = RUNI")
            }
        }
    "#,
        "<>",
    );
    assert_eq!(hover.title, "jira.search");
    assert_eq!(hover.kind, "action");
    assert_eq!(hover.documentation.as_deref(), Some("Search Jira issues"));
    assert!(
        hover
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("jql: string") && detail.contains("struct")),
        "detail: {:?}",
        hover.detail
    );
}

#[test]
fn hovers_inferred_node_result_field_type() {
    let hover = hover_at(
        r#"
        workflow "Hover" v1 {

            do {
                let search = jira.search(base_url: "", token: "", jql: "project = RUNI")
                let inspect = compute {
                    return search.<>issues
                }
            }
        }
    "#,
        "<>",
    );
    assert_eq!(hover.title, "issues");
    assert_eq!(hover.kind, "field");
    assert!(
        hover
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("optional") && detail.contains("[]")),
        "detail: {:?}",
        hover.detail
    );
}

#[test]
fn completes_std_modules_and_functions() {
    let modules = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                compute { return std.<> }
            }
        }
    "#,
        "<>",
    );
    assert!(
        modules.contains(&"strings".to_string()),
        "modules: {modules:?}"
    );
    assert!(
        modules.contains(&"collections".to_string()),
        "modules: {modules:?}"
    );

    let functions = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                compute { return std.strings.<> }
            }
        }
    "#,
        "<>",
    );
    assert!(
        functions.contains(&"upper".to_string()),
        "functions: {functions:?}"
    );
    assert!(
        !functions.contains(&"add".to_string()),
        "math leaked into strings: {functions:?}"
    );
}

#[test]
fn completes_std_modules_when_std_provider_metadata_exists() {
    let mut providers = completion_providers();
    providers.push(ProviderMetadata {
        name: "std".into(),
        actions: vec![
            ActionMetadata::new("run", "evaluate a pure compute program"),
            ActionMetadata::new("exec", "execute an effectful compute program"),
        ],
        metadata: ProviderRuntimeMetadata::default(),
    });
    let modules = completion_labels_with_providers(
        r#"
        workflow "Complete" v1 {

            do {
                compute { return std.<> }
            }
        }
    "#,
        "<>",
        providers,
    );
    assert!(
        modules.contains(&"collections".to_string()),
        "std provider metadata hid std modules: {modules:?}"
    );
    assert!(
        !modules.contains(&"run".to_string()),
        "std provider actions leaked into std module completion: {modules:?}"
    );
}

#[test]
fn completes_provider_actions_after_dot() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                jira.<>
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"search".to_string()));
    assert!(labels.contains(&"transition".to_string()));
}

#[test]
fn completes_aliased_std_module_leaves() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {
            import std.strings as s

            do {
                compute { return s.<> }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"upper".to_string()), "labels: {labels:?}");
    assert!(
        !labels.contains(&"add".to_string()),
        "math leaked through strings alias: {labels:?}"
    );
}

#[test]
fn completes_bare_intrinsics_from_unaliased_import() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {
            import std.strings

            do {
                compute { return up<> }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"upper".to_string()), "labels: {labels:?}");
    // a module that was not imported stays out of bare scope.
    assert!(
        !labels.contains(&"merge".to_string()),
        "un-imported module leaked into bare scope: {labels:?}"
    );
}

#[test]
fn does_not_complete_unimported_intrinsics_bare() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                compute { return up<> }
            }
        }
    "#,
        "<>",
    );
    assert!(
        !labels.contains(&"upper".to_string()),
        "unqualified intrinsic offered without import: {labels:?}"
    );
}

#[test]
fn completes_user_functions_bare() {
    let labels = completion_labels(
        r#"
        fn shout(text: string) -> string = text
        workflow "Complete" v1 {

            do {
                compute { return sh<> }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"shout".to_string()), "labels: {labels:?}");
}

#[test]
fn completes_node_labels_bare() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets = jira.search(base_url: "https://jira", token: "t", jql: "x")
                output { emit "tickets" { total: <> } }
            }
        }
    "#,
        "<>",
    );
    assert!(
        labels.contains(&"tickets".to_string()),
        "labels: {labels:?}"
    );
}

#[test]
fn completes_node_labels_as_transition_targets() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let first = console.run(command: "one")
                    routes {
                        on success {
                            continue <>
                        }
                    }
                let cleanup = console.run(command: "cleanup")
            }
        }
    "#,
        "<>",
    );
    assert!(
        labels.contains(&"cleanup".to_string()),
        "labels: {labels:?}"
    );
}

#[test]
fn completes_route_outcomes_in_routes_blocks() {
    let response = complete_source(RexRapCompletionRequest {
        source: r#"
        workflow "Complete" v1 {

            do {
                let first = console.run(command: "one")
                routes {
                    <>
                }
                let cleanup = console.run(command: "cleanup")
            }
        }
    "#
        .replace("<>", ""),
        cursor_byte: r#"
        workflow "Complete" v1 {

            do {
                let first = console.run(command: "one")
                routes {
                    <>
                }
                let cleanup = console.run(command: "cleanup")
            }
        }
    "#
        .find("<>")
        .expect("marker"),
        providers: completion_providers(),
        settings: Vec::new(),
    });
    let labels = response
        .items
        .iter()
        .map(|item| item.label.as_str())
        .collect::<Vec<_>>();
    assert!(labels.contains(&"on success"), "labels: {labels:?}");
    assert!(labels.contains(&"when"), "labels: {labels:?}");
    assert!(response.items.iter().any(|item| item.label == "on success"
        && item.kind == "route"
        && item.is_snippet
        && item.insert_text == "on success {\n    continue ${target}\n}"));
}

#[test]
fn completes_terminal_and_node_targets_after_arrow() {
    let response = complete_source(RexRapCompletionRequest {
        source: r#"
        workflow "Complete" v1 {

            do {
                let first = console.run(command: "one")
                    routes {
                        on success {
                            continue <>
                        }
                    }
                let cleanup = console.run(command: "cleanup")
            }
        }
    "#
        .replace("<>", ""),
        cursor_byte: r#"
        workflow "Complete" v1 {

            do {
                let first = console.run(command: "one")
                    routes {
                        on success {
                            continue <>
                        }
                    }
                let cleanup = console.run(command: "cleanup")
            }
        }
    "#
        .find("<>")
        .expect("marker"),
        providers: completion_providers(),
        settings: Vec::new(),
    });
    let labels = response
        .items
        .iter()
        .map(|item| item.label.as_str())
        .collect::<Vec<_>>();
    assert!(labels.contains(&"end"), "labels: {labels:?}");
    assert!(labels.contains(&"fail"), "labels: {labels:?}");
    assert!(labels.contains(&"cleanup"), "labels: {labels:?}");
    assert!(
        response
            .items
            .iter()
            .any(|item| item.label == "cleanup" && item.kind == "node")
    );
    assert!(
        response
            .items
            .iter()
            .any(|item| item.label == "end" && item.kind == "target")
    );
}

#[test]
fn completes_missing_action_arguments() {
    let response = complete_source(RexRapCompletionRequest {
        source: r#"
        workflow "Complete" v1 {

            do {
                jira.search(base_url: params.base, <>)
            }
        }
        "#
        .replace("<>", ""),
        cursor_byte: r#"
        workflow "Complete" v1 {

            do {
                jira.search(base_url: params.base, <>)
            }
        }
        "#
        .find("<>")
        .expect("marker"),
        providers: completion_providers(),
        settings: Vec::new(),
    });
    let labels = response
        .items
        .iter()
        .map(|item| item.label.as_str())
        .collect::<Vec<_>>();
    assert!(!labels.contains(&"base_url"));
    assert!(labels.contains(&"token"));
    // token is a required string, so the snippet pre-fills quotes with an editable field inside.
    assert!(response.items.iter().any(|item| item.label == "token"
        && item.is_snippet
        && item.insert_text == "token: \"${}\""));
}

#[test]
fn completes_nested_input_fields() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {
            params {
                jira: { base_url: string, token: string }
            }

            do {
                jira.search(base_url: params.jira.<>, token: params.jira.token, jql: "x")
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"base_url".to_string()));
    assert!(labels.contains(&"token".to_string()));
}

#[test]
fn completes_provider_result_outputs() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets = jira.search(base_url: "https://jira", token: "t", jql: "x")
                output { emit "tickets" { issues: tickets.<> } }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"issues".to_string()));
    assert!(labels.contains(&"total".to_string()));
}

#[test]
fn explicit_binding_type_overrides_provider_results() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets: { custom: string } = jira.search(base_url: "https://jira", token: "t", jql: "x")
                output { emit "tickets" { value: tickets.<> } }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"custom".to_string()));
    assert!(!labels.contains(&"issues".to_string()));
}

#[test]
fn completes_loop_variable_fields_from_array_source() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets = jira.search(base_url: "https://jira", token: "t", jql: "x")
                for item in tickets.issues limit 10 {
                    output { emit "ticket" { key: item.<> } }
                }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"key".to_string()));
    assert!(labels.contains(&"fields".to_string()));
}

#[test]
fn completes_prev_output_fields_after_action() {
    // `prev` resolves to the source-order predecessor node's output type.
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets = jira.search(base_url: "https://jira", token: "t", jql: "x")
                output { emit "prev" { total: prev.<> } }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"issues".to_string()));
    assert!(labels.contains(&"total".to_string()));
}

#[test]
fn prev_has_no_fields_at_first_node() {
    // the first node has no predecessor, so `prev` stays opaque (Any) with no known fields.
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                output { emit "prev" { total: prev.<> } }
            }
        }
    "#,
        "<>",
    );
    assert!(!labels.contains(&"issues".to_string()));
    assert!(!labels.contains(&"total".to_string()));
}

#[test]
fn prev_has_no_fields_after_control_flow() {
    // after a loop, the predecessor is ambiguous, so `prev` falls back to Any.
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets = jira.search(base_url: "https://jira", token: "t", jql: "x")
                for item in tickets.issues limit 10 {
                    output { emit "ticket" { key: item.key } }
                }
                output { emit "prev" { total: prev.<> } }
            }
        }
    "#,
        "<>",
    );
    assert!(!labels.contains(&"issues".to_string()));
    assert!(!labels.contains(&"total".to_string()));
}

#[test]
fn completes_loop_variable_fields_from_prev_array() {
    // `prev` typing composes with loop-variable element typing: iterating `prev.issues` binds the
    // loop variable to the array element struct.
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets = jira.search(base_url: "https://jira", token: "t", jql: "x")
                for item in prev.issues limit 10 {
                    output { emit "ticket" { key: item.<> } }
                }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"key".to_string()));
    assert!(labels.contains(&"fields".to_string()));
}

#[test]
fn completes_provider_actions_in_incomplete_source() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                jira.<>
            }
    "#,
        "<>",
    );
    assert!(labels.contains(&"search".to_string()));
}

#[test]
fn suppresses_completion_inside_plain_string() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                output { emit "jira.<>" }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.is_empty());
}

#[test]
fn completes_map_result_element_fields() {
    // completion infers a higher-order result element type (through namespace resolution), so the
    // projected struct's fields are offered on the loop variable.
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                let tickets = jira.search(base_url: "https://jira", token: "t", jql: "x")
                for row in std.collections.map(tickets.issues, i => { title: i.key }) limit 10 {
                    output { emit "row" { t: row.<> } }
                }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"title".to_string()), "labels: {labels:?}");
}

#[test]
fn completes_run_context_fields() {
    let labels = completion_labels(
        r#"
        workflow "Complete" v1 {

            do {
                output { emit "run" { id: run.<> } }
            }
        }
    "#,
        "<>",
    );
    assert!(labels.contains(&"run_id".to_string()));
    assert!(labels.contains(&"workflow_id".to_string()));
}

fn setting_completion(src: &str, marker: &str) -> RexRapCompletionResponse {
    use runinator_models::settings::{SettingKind, SettingSummary};
    let cursor = src.find(marker).expect("marker");
    let source = src.replacen(marker, "", 1);
    let settings = vec![
        SettingSummary {
            org_id: None,
            id: uuid::Uuid::nil(),
            scope: "github".into(),
            name: "token".into(),
            kind: SettingKind::Secret,
            expires_at: None,
        },
        SettingSummary {
            org_id: None,
            id: uuid::Uuid::nil(),
            scope: "github".into(),
            name: "base_url".into(),
            kind: SettingKind::Config,
            expires_at: None,
        },
        SettingSummary {
            org_id: None,
            id: uuid::Uuid::nil(),
            scope: "slack".into(),
            name: "webhook".into(),
            kind: SettingKind::Secret,
            expires_at: None,
        },
    ];
    complete_source(RexRapCompletionRequest {
        source,
        cursor_byte: cursor,
        providers: completion_providers(),
        settings,
    })
}

#[test]
fn completes_secret_scopes() {
    let labels = setting_completion(
        r#"
        workflow "Complete" v1 {

            do {
                output { emit "out" { token: secret.<> } }
            }
        }
    "#,
        "<>",
    )
    .items
    .into_iter()
    .map(|item| item.label)
    .collect::<Vec<_>>();
    assert!(labels.contains(&"github".to_string()));
    assert!(labels.contains(&"slack".to_string()));
}

#[test]
fn completes_secret_names_within_scope() {
    let labels = setting_completion(
        r#"
        workflow "Complete" v1 {

            do {
                output { emit "out" { token: secret.github.<> } }
            }
        }
    "#,
        "<>",
    )
    .items
    .into_iter()
    .map(|item| item.label)
    .collect::<Vec<_>>();
    // only the secret-kind name in the github scope is suggested, not the config slot.
    assert_eq!(labels, vec!["token".to_string()]);
}

#[test]
fn completes_config_scopes_separately_from_secrets() {
    let labels = setting_completion(
        r#"
        workflow "Complete" v1 {

            do {
                output { emit "out" { url: config.github.<> } }
            }
        }
    "#,
        "<>",
    )
    .items
    .into_iter()
    .map(|item| item.label)
    .collect::<Vec<_>>();
    assert_eq!(labels, vec!["base_url".to_string()]);
}

#[test]
fn parameter_defaults_use_typed_placeholders() {
    use runinator_models::providers::{
        ActionMetadata, ParameterMetadata, ProviderMetadata, ProviderRuntimeMetadata, RuninatorType,
    };
    let providers = vec![ProviderMetadata {
        name: "demo".into(),
        actions: vec![ActionMetadata::new("run", "demo").with_parameters(vec![
            ParameterMetadata::required("count", RuninatorType::Integer),
            ParameterMetadata::required("flag", RuninatorType::Boolean),
            ParameterMetadata::optional("name", RuninatorType::String).with_default("ada"),
        ])],
        metadata: ProviderRuntimeMetadata::default(),
    }];
    let src = "workflow \"D\" v1 {\n\n    compute {\n        demo.run()\n    }\n}";
    let cursor = src.find("()").expect("marker") + 1;
    let inserts = complete_source(RexRapCompletionRequest {
        source: src.to_string(),
        cursor_byte: cursor,
        providers,
        settings: Vec::new(),
    })
    .items
    .into_iter()
    .map(|item| (item.label, item.insert_text))
    .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(
        inserts.get("count").map(String::as_str),
        Some("count: ${0}")
    );
    assert_eq!(
        inserts.get("flag").map(String::as_str),
        Some("flag: ${false}")
    );
    // a concrete default becomes a pre-selected literal.
    assert_eq!(
        inserts.get("name").map(String::as_str),
        Some("name: ${\"ada\"}")
    );
}

// a package provider is an ordinary dotted-name provider as far as the editor is
// concerned, which is the point: the catalog carries `packages.<pkg>` and nothing here needs to
// know it came from a published package rather than a running worker.
fn package_providers() -> Vec<ProviderMetadata> {
    vec![ProviderMetadata {
        name: "packages.image_tools".into(),
        actions: vec![
            ActionMetadata::new("resize", "Resize an image")
                .with_parameters(vec![
                    ParameterMetadata::required("source", RuninatorType::String),
                    ParameterMetadata::optional("width", RuninatorType::Integer),
                ])
                .with_results(vec![ResultMetadata::new("uri", RuninatorType::String)]),
        ],
        metadata: ProviderRuntimeMetadata::default(),
    }]
}

fn hover_with(
    src: &str,
    marker: &str,
    providers: Vec<ProviderMetadata>,
) -> Option<RexRapHoverResponse> {
    let cursor = src.find(marker).expect("marker");
    let source = src.replacen(marker, "", 1);
    hover_source(RexRapHoverRequest {
        source,
        cursor_byte: cursor,
        providers,
        settings: Vec::new(),
    })
}

#[test]
fn hovers_a_three_segment_packaged_function_call() {
    let hover = hover_with(
        r#"
        workflow "Hover" v1 {

            do {
                packages.image_tools.re<>size(source: "a.png")
            }
        }
    "#,
        "<>",
        package_providers(),
    )
    .expect("hover");

    // the split is on the *last* dot, matching the grammar: everything before it is the provider.
    // splitting on the first would look for an action named `image_tools.resize` on a provider
    // named `packages`, and find neither.
    assert_eq!(hover.title, "packages.image_tools.resize");
    assert_eq!(hover.kind, "action");
    assert_eq!(hover.documentation.as_deref(), Some("Resize an image"));
}

#[test]
fn hovering_the_package_half_reports_the_provider() {
    let hover = hover_with(
        r#"
        workflow "Hover" v1 {

            do {
                packages.image<>_tools.resize(source: "a.png")
            }
        }
    "#,
        "<>",
        package_providers(),
    )
    .expect("hover");

    assert_eq!(hover.title, "packages.image_tools");
    assert_eq!(hover.kind, "provider");
}

#[test]
fn completes_packaged_function_exports() {
    let labels = completion_labels_with_providers(
        r#"
        workflow "Complete" v1 {

            do {
                packages.image_tools.<>
            }
        }
    "#,
        "<>",
        package_providers(),
    );
    assert!(
        labels.iter().any(|label| label == "resize"),
        "expected the export among {labels:?}"
    );
}

#[test]
fn completes_arguments_inside_a_three_segment_call() {
    let labels = completion_labels_with_providers(
        r#"
        workflow "Complete" v1 {

            do {
                packages.image_tools.resize(<>)
            }
        }
    "#,
        "<>",
        package_providers(),
    );
    // the call context walks the provider back over every dotted segment too; reading only one
    // would look up a provider named `image_tools` and offer nothing.
    assert!(
        labels.iter().any(|label| label == "source"),
        "expected the declared arguments among {labels:?}"
    );
    assert!(labels.iter().any(|label| label == "width"), "{labels:?}");
}

#[test]
fn a_dotted_value_path_is_still_not_mistaken_for_a_provider() {
    // removing the "no dotted providers" guard could have made `config.x.<cursor>` complete as an
    // action member. what keeps it honest is that the prefix has to resolve to a real provider.
    let labels = completion_labels_with_providers(
        r#"
        workflow "Complete" v1 {

            do {
                let a = packages.image_tools.resize(source: config.database.<>)
            }
        }
    "#,
        "<>",
        package_providers(),
    );
    assert!(
        !labels.iter().any(|label| label == "resize"),
        "a config path must not offer function exports: {labels:?}"
    );
}

fn versioned_package_providers() -> Vec<ProviderMetadata> {
    [
        ("packages.tests.images@1", "old_source"),
        ("packages.tests.images@2", "new_source"),
        ("packages.tests.images", "new_source"),
    ]
    .into_iter()
    .map(|(name, parameter)| ProviderMetadata {
        name: name.into(),
        actions: vec![
            ActionMetadata::new("resize", format!("Resize using {parameter}")).with_parameters(
                vec![ParameterMetadata::required(
                    parameter,
                    RuninatorType::String,
                )],
            ),
        ],
        metadata: Default::default(),
    })
    .collect()
}

#[test]
fn revision_selectors_complete_latest_and_catalogued_revisions() {
    let labels = completion_labels_with_providers(
        r#"workflow "Pick" {
        import packages tests.images @revision(<>) as images
        do { return }
    }"#,
        "<>",
        versioned_package_providers(),
    );
    assert_eq!(
        labels.first().map(String::as_str),
        Some("latest"),
        "{labels:?}"
    );
    assert!(labels.iter().any(|label| label == "2"), "{labels:?}");
    assert!(labels.iter().any(|label| label == "1"), "{labels:?}");
}

#[test]
fn latest_package_imports_complete_against_the_latest_contract() {
    let mut providers = versioned_package_providers();
    providers.push(ProviderMetadata {
        name: "packages.tests.images@latest".into(),
        actions: vec![
            ActionMetadata::new("resize", "Resize using new_source").with_parameters(vec![
                ParameterMetadata::required("new_source", RuninatorType::String),
            ]),
        ],
        metadata: Default::default(),
    });
    let labels = completion_labels_with_providers(
        r#"workflow "Latest" {
        import packages tests.images @revision(latest) as images
        do { images.resize(<>) }
    }"#,
        "<>",
        providers,
    );
    assert!(
        labels.iter().any(|label| label == "new_source"),
        "{labels:?}"
    );
}

#[test]
fn exact_package_imports_use_the_pinned_contract_in_completion_and_hover() {
    let source = r#"workflow "First" {
        import packages tests.images @revision(1) as images
        do { images.resize(<>) }
    }
    workflow "Second" {
        import packages tests.images @revision(2) as images
        do { images.resize(new_source: "b.png") }
    }"#;
    let labels = completion_labels_with_providers(source, "<>", versioned_package_providers());
    assert!(
        labels.iter().any(|label| label == "old_source"),
        "{labels:?}"
    );
    assert!(
        !labels.iter().any(|label| label == "new_source"),
        "{labels:?}"
    );
    let hover = hover_with(
        &source.replace(
            "images.resize(<>)",
            "images.re<>size(old_source: \"a.png\")",
        ),
        "<>",
        versioned_package_providers(),
    )
    .unwrap();
    assert_eq!(hover.title, "packages.tests.images@1.resize");
    assert_eq!(
        hover.documentation.as_deref(),
        Some("Resize using old_source")
    );
    let hover = hover_with(
        &source.replace(
            "images.resize(<>)",
            "images.resize(old_<>source: \"a.png\")",
        ),
        "<>",
        versioned_package_providers(),
    )
    .unwrap();
    assert_eq!(hover.title, "old_source");
    assert_eq!(hover.detail.as_deref(), Some("required string"));
}

#[test]
fn package_export_completion_resolves_typed_aliases_without_using_the_promoted_contract() {
    let mut providers = versioned_package_providers();
    providers[1].actions[0].function_name = "modern_resize".into();
    providers[2].actions[0].function_name = "modern_resize".into();
    let labels = completion_labels_with_providers(
        r#"workflow "Exports" {
        import packages tests.images @revision(1) as images
        do { images.<> }
    }"#,
        "<>",
        providers,
    );
    assert!(labels.iter().any(|label| label == "resize"), "{labels:?}");
    assert!(
        !labels.iter().any(|label| label == "modern_resize"),
        "{labels:?}"
    );
}

#[test]
fn package_versions_complete_through_authored_aliases_instead_of_internal_selector_names() {
    let labels = completion_labels_with_providers(
        r#"workflow "Aliases" {
            import packages tests.images @revision(1) as images
            do { <> }
        }"#,
        "<>",
        versioned_package_providers(),
    );
    assert!(labels.iter().any(|label| label == "images"), "{labels:?}");
    assert!(
        !labels.iter().any(|label| label.contains('@')),
        "{labels:?}"
    );
}

#[test]
fn editor_payload_validation_accepts_only_valid_package_version_contracts() {
    use runinator_platform::validation::Validate;
    let mut request = RexRapCompletionRequest {
        source: String::new(),
        cursor_byte: 0,
        providers: versioned_package_providers(),
        settings: Vec::new(),
    };
    request.validate().unwrap();
    RexRapHoverRequest {
        source: request.source.clone(),
        cursor_byte: request.cursor_byte,
        providers: request.providers.clone(),
        settings: Vec::new(),
    }
    .validate()
    .unwrap();
    for name in [
        "packages.tests.images@0",
        "packages.tests.images@-1",
        "packages.tests.images@bad",
        "packages.tests.images@Latest",
        "jira@1",
        "jira@latest",
        "packages.tests.images@@1",
    ] {
        request.providers[0].name = name.into();
        assert!(request.validate().is_err(), "{name}");
    }
    request.providers[0].name = "packages.tests.images@latest".into();
    request.validate().unwrap();
    request.providers[0].name = "packages.tests.images@1".into();
    request.providers[0].actions[0].parameters[0].name = "bad parameter".into();
    assert!(request.validate().is_err());
}
