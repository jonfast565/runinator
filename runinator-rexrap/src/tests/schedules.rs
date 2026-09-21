//! schedule and notification policy headers: concurrency, catchup, and notify, with the option
//! combinations each policy rejects.

use super::*;

#[test]
fn lowers_notify_policies_into_metadata() {
    let src = r##"
        workflow "Nightly" v1 {
            notify on failure -> slack.send_message "#oncall"
            notify on sla -> email.send "ops@example.com" after 30m severity critical
            notify on parked -> teams.send_message "ops" after 5m interactive

            do {
                Console.run(command: "echo hi")
            }
        }
    "##;
    let def = compile(src);
    let policies = def
        .definition
        .metadata
        .pointer("/notifications")
        .and_then(Value::as_array)
        .expect("notifications in metadata");
    assert_eq!(policies.len(), 3);
    assert_eq!(policies[0].get("event"), Some(&Value::from("run_failed")));
    assert_eq!(policies[0].get("channel"), Some(&Value::from("provider")));
    assert_eq!(policies[0].get("provider"), Some(&Value::from("slack")));
    assert_eq!(policies[0].get("target"), Some(&Value::from("#oncall")));
    // severity defaults to warning when the source omits it.
    assert_eq!(policies[0].get("severity"), Some(&Value::from("warning")));
    assert_eq!(policies[0].get("threshold_seconds"), None);
    assert_eq!(
        policies[1].get("event"),
        Some(&Value::from("run_sla_breached"))
    );
    assert_eq!(policies[1].get("channel"), Some(&Value::from("provider")));
    assert_eq!(
        policies[1].get("threshold_seconds"),
        Some(&Value::from(1800))
    );
    assert_eq!(policies[1].get("severity"), Some(&Value::from("critical")));
    assert_eq!(policies[2].get("channel"), Some(&Value::from("provider")));
    assert_eq!(policies[2].get("provider"), Some(&Value::from("teams")));
    assert_eq!(
        policies[2].get("function"),
        Some(&Value::from("send_message"))
    );
    assert_eq!(policies[2].get("interactive"), Some(&Value::from(true)));
}
#[test]
fn round_trips_notify_policies() {
    let src = r##"
        workflow "Nightly" v1 {
            notify on failure -> slack.send_message "#oncall"
            notify on retry_exhausted -> app "ui" severity info
            notify on parked -> slack.send_message "#oncall" after 2h with { token: "secret://slack/alt" } disabled
            notify on parked -> teams.send_message "ops" after 5m interactive

            do {
                Console.run(command: "echo hi")
            }
        }
    "##;
    let def = compile(src);
    let rexrap = decompile(&def).expect("decompile");
    assert!(
        rexrap.contains(r##"notify on failure -> slack.send_message "#oncall""##),
        "{rexrap}"
    );
    assert!(rexrap.contains("after 2h"), "{rexrap}");
    assert!(rexrap.contains("disabled"), "{rexrap}");
    assert!(
        rexrap.contains("teams.send_message \"ops\" after 5m interactive"),
        "{rexrap}"
    );
    let second = compile_str(&rexrap, &CompileOptions::default()).expect("recompile");
    assert_eq!(
        def.definition.metadata.pointer("/notifications"),
        second.definition.metadata.pointer("/notifications"),
        "notifications diverged:\n{rexrap}"
    );
}
#[test]
fn lowers_concurrency_and_catchup_into_metadata() {
    let src = r##"
        workflow "Nightly" v1 {
            trigger cron "0 * * * *" catchup fire_all max 10
            concurrency 1 on_conflict queue

            do {
                Console.run(command: "echo hi")
            }
        }
    "##;
    let def = compile(src);
    assert_eq!(
        def.definition.metadata.pointer("/concurrency"),
        Some(&runinator_models::json!({
            "max_concurrent_runs": 1,
            "on_conflict": "queue"
        }))
    );
    let triggers = def
        .definition
        .metadata
        .pointer("/triggers")
        .and_then(Value::as_array)
        .expect("triggers in metadata");
    assert_eq!(
        triggers[0].get("catchup"),
        Some(&runinator_models::json!({ "policy": "fire_all", "max_slots": 10 }))
    );
}
#[test]
fn concurrency_defaults_to_skip_and_round_trips() {
    // writing a cap at all means the overlap is unwanted, so the bare form is `skip`; the
    // decompiler always names the policy so a reader never has to know that.
    let src = r##"
        workflow "Nightly" v1 {
            trigger cron "0 * * * *" catchup skip grace 5m
            concurrency 2

            do {
                Console.run(command: "echo hi")
            }
        }
    "##;
    let def = compile(src);
    assert_eq!(
        def.definition
            .metadata
            .pointer("/concurrency/on_conflict")
            .and_then(Value::as_str),
        Some("skip")
    );
    let rexrap = decompile(&def).expect("decompile");
    assert!(
        rexrap.contains("concurrency 2 on_conflict skip"),
        "{rexrap}"
    );
    assert!(rexrap.contains("catchup skip grace 5m"), "{rexrap}");
    let second = compile_str(&rexrap, &CompileOptions::default()).expect("recompile");
    assert_eq!(
        def.definition.metadata.pointer("/concurrency"),
        second.definition.metadata.pointer("/concurrency"),
        "concurrency diverged:\n{rexrap}"
    );
    assert_eq!(
        def.definition.metadata.pointer("/triggers"),
        second.definition.metadata.pointer("/triggers"),
        "catchup diverged:\n{rexrap}"
    );
    assert_eq!(format_str(&rexrap).expect("format"), rexrap);
}
#[test]
fn a_catchup_option_must_match_its_policy() {
    // `grace` only means something to `skip` and `max` only to `fire_all`; accepting the mismatch
    // would store a knob the runtime never reads.
    let src = r##"
        workflow "Nightly" v1 {
            trigger cron "0 * * * *" catchup fire_once grace 5m

            do {
                Console.run(command: "echo hi")
            }
        }
    "##;
    let err = compile_str(src, &CompileOptions::default()).expect_err("must reject");
    assert!(err.to_string().contains("grace"), "unexpected error: {err}");
}
#[test]
fn concurrency_must_be_at_least_one() {
    // `concurrency 0` reads as "no runs allowed" but would store as the unlimited sentinel, so it
    // is rejected rather than silently meaning the opposite of what it says.
    let src = r##"
        workflow "Nightly" v1 {
            concurrency 0

            do {
                Console.run(command: "echo hi")
            }
        }
    "##;
    let err = compile_str(src, &CompileOptions::default()).expect_err("must reject");
    assert!(
        err.to_string().contains("at least 1"),
        "unexpected error: {err}"
    );
}
#[test]
fn a_duration_notify_event_requires_a_threshold() {
    // `sla`/`parked` are evaluated by a periodic scan; without `after` they could never fire, so
    // this is rejected at compile time rather than importing a policy that is silently inert.
    let src = r##"
        workflow "Nightly" v1 {
            notify on sla -> slack.send_message "#oncall"

            do {
                Console.run(command: "echo hi")
            }
        }
    "##;
    let err = compile_str(src, &CompileOptions::default()).expect_err("must reject");
    assert!(err.to_string().contains("after"), "unexpected error: {err}");
}
