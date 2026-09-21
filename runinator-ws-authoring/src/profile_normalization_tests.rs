//! dropping execution-profile bindings a profile cannot honour.

use super::*;

fn workflow_with_profiles() -> WorkflowDefinition {
    // built by deserializing because `WorkflowAction` has no `Default` and most node fields do.
    serde_json::from_value(serde_json::json!({
        "name": "bound",
        "definition": {
            "nodes": [
                {
                    "id": "plan",
                    "kind": "action",
                    "action": {
                        "provider": "ai-command",
                        "function": "claude_code",
                        "execution_profile": {
                            "reference": {
                                "kind": "execution_profile",
                                "id": "00000000-0000-0000-0000-000000000001",
                                "authored_path": { "key": "claude" }
                            }
                        }
                    },
                    "compensation": {
                        "provider": "github",
                        "function": "ensure_comment",
                        "execution_profile": {
                            "reference": {
                                "kind": "execution_profile",
                                "id": "00000000-0000-0000-0000-000000000002",
                                "authored_path": { "key": "github-default" }
                            }
                        }
                    }
                },
                { "id": "end", "kind": "end" }
            ]
        }
    }))
    .expect("the fixture deserializes")
}

fn bindings(workflow: &WorkflowDefinition) -> usize {
    workflow
        .definition
        .nodes
        .iter()
        .flat_map(|node| [node.action.as_ref(), node.compensation.as_ref()])
        .flatten()
        .filter(|action| action.execution_profile.is_some())
        .count()
}

#[test]
fn personal_drops_every_binding_including_compensations() {
    let mut workflow = workflow_with_profiles();
    assert_eq!(bindings(&workflow), 2, "the fixture starts with two");

    let dropped = strip_unsupported_execution_profiles(OperatingProfile::Personal, &mut workflow);

    assert_eq!(dropped, 2);
    assert_eq!(
        bindings(&workflow),
        0,
        "a compensation resolves the same way an action does, so it cannot keep a binding"
    );
}

#[test]
fn a_profile_that_supports_execution_profiles_leaves_the_graph_alone() {
    for profile in [OperatingProfile::Team, OperatingProfile::Distributed] {
        let mut workflow = workflow_with_profiles();
        let dropped = strip_unsupported_execution_profiles(profile, &mut workflow);
        assert_eq!(dropped, 0, "{profile} supports execution profiles");
        assert_eq!(bindings(&workflow), 2);
    }
}

#[test]
fn stripping_is_idempotent_and_reports_nothing_the_second_time() {
    let mut workflow = workflow_with_profiles();
    strip_unsupported_execution_profiles(OperatingProfile::Personal, &mut workflow);
    assert_eq!(
        strip_unsupported_execution_profiles(OperatingProfile::Personal, &mut workflow),
        0,
        "re-importing an already normalized pack must not report fresh drops"
    );
}
