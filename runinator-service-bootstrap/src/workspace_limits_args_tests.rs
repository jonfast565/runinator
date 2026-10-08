use super::*;
use clap::Parser;

#[derive(Parser)]
struct HostArgs {
    #[command(flatten)]
    workspace_limits: WorkspaceLimitsArgs,
}

fn probe(mode: &str) {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "workspace_limits_args::tests::environment_probe",
            "--nocapture",
        ])
        .env("RUNINATOR_WORKSPACE_ARGS_PROBE", mode);
    for name in [
        "RUNINATOR_WORKSPACE_MAX_BYTES",
        "RUNINATOR_WORKSPACE_MAX_ENTRIES",
        "RUNINATOR_WORKSPACE_MAX_RESULTS_BYTES",
    ] {
        command.env_remove(name);
    }
    if mode == "env" || mode == "override" {
        command
            .env("RUNINATOR_WORKSPACE_MAX_BYTES", "1234")
            .env("RUNINATOR_WORKSPACE_MAX_ENTRIES", "23")
            .env("RUNINATOR_WORKSPACE_MAX_RESULTS_BYTES", "456");
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("workspace limits probe checked"));
}

#[test]
fn defaults_match_the_model() {
    probe("defaults");
}
#[test]
fn environment_values_override_defaults() {
    probe("env");
}
#[test]
fn flags_override_environment_and_zero_is_rejected() {
    probe("override");
}

#[test]
fn environment_probe() {
    let Ok(mode) = std::env::var("RUNINATOR_WORKSPACE_ARGS_PROBE") else {
        return;
    };
    let argv = if mode == "override" {
        vec![
            "host",
            "--workspace-max-bytes",
            "999",
            "--workspace-max-entries",
            "99",
            "--workspace-max-results-bytes",
            "888",
        ]
    } else {
        vec!["host"]
    };
    let parsed = HostArgs::try_parse_from(argv)
        .unwrap()
        .workspace_limits
        .limits()
        .unwrap();
    let expected = match mode.as_str() {
        "defaults" => WorkspaceLimits::default(),
        "env" => WorkspaceLimits {
            max_bytes: 1234,
            max_entries: 23,
            max_results_bytes: 456,
        },
        _ => WorkspaceLimits {
            max_bytes: 999,
            max_entries: 99,
            max_results_bytes: 888,
        },
    };
    assert_eq!(parsed, expected);
    for flag in [
        "--workspace-max-bytes",
        "--workspace-max-entries",
        "--workspace-max-results-bytes",
    ] {
        assert!(HostArgs::try_parse_from(["host", flag, "0"]).is_err());
    }
    println!("workspace limits probe checked");
}
