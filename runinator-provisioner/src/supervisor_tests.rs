use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use runinator_models::provisioning::{NodeSpec, ProvisionBackend};
use runinator_models::replicas::ReplicaKind;
use runinator_supervisor::control::{drain, ControlCommand};
use runinator_supervisor::snapshot::{write_snapshot, ProcessSnapshot, StateSnapshot};

use crate::supervisor::{SupervisorNodeTemplate, SupervisorProvisioner};
use crate::traits::Provisioner;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "runinator-provisioner-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn worker_snapshot(names: &[(&str, &str)]) -> StateSnapshot {
    StateSnapshot {
        supervisor_pid: 1,
        config_path: "cfg".into(),
        started_at: "now".into(),
        updated_at: "now".into(),
        processes: names
            .iter()
            .map(|(name, status)| ProcessSnapshot {
                name: name.to_string(),
                status: status.to_string(),
                pid: None,
                restarts: 0,
                uptime_seconds: None,
                last_exit_code: None,
                last_error: None,
                started_at: None,
                command: "cmd".into(),
                cwd: "cwd".into(),
                log_file: "log".into(),
            })
            .collect(),
    }
}

fn provisioner(dir: &Path) -> SupervisorProvisioner {
    let control_dir = dir.join("control");
    let state_file = dir.join("state.json");
    SupervisorProvisioner::new(control_dir, state_file).with_template(
        ReplicaKind::Worker,
        SupervisorNodeTemplate {
            command: "./worker".into(),
            args: vec!["--broker-backend".into(), "tcp".into()],
            env: BTreeMap::new(),
            cwd: None,
        },
    )
}

fn webservice_template() -> SupervisorNodeTemplate {
    SupervisorNodeTemplate {
        command: "./ws".into(),
        args: vec!["--port".into(), "8081".into()],
        env: BTreeMap::new(),
        cwd: None,
    }
}

#[tokio::test]
async fn scale_up_enqueues_add_for_each_missing_node() {
    let dir = temp_dir("up");
    write_snapshot(
        &dir.join("state.json"),
        &worker_snapshot(&[("prov-worker-a", "running")]),
    )
    .unwrap();

    let prov = provisioner(&dir);
    let group = prov
        .scale(ReplicaKind::Worker, 3, &NodeSpec::default())
        .await
        .unwrap();
    assert_eq!(group.desired, 3);
    assert_eq!(group.backend, ProvisionBackend::Supervisor);

    let commands = drain(&dir.join("control"));
    let adds = commands
        .iter()
        .filter(|c| matches!(c, ControlCommand::Add { .. }))
        .count();
    assert_eq!(adds, 2, "should add the two missing workers");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn scale_down_removes_extra_nodes() {
    let dir = temp_dir("down");
    write_snapshot(
        &dir.join("state.json"),
        &worker_snapshot(&[
            ("prov-worker-b", "starting"),
            ("unmanaged-worker", "running"),
            ("prov-worker-c", "stopped"),
            ("prov-worker-a", "running"),
        ]),
    )
    .unwrap();

    let prov = provisioner(&dir);
    let group = prov
        .scale(ReplicaKind::Worker, 1, &NodeSpec::default())
        .await
        .unwrap();
    assert_eq!(group.available, 1);

    let commands = drain(&dir.join("control"));
    let removes: Vec<&str> = commands
        .iter()
        .filter_map(|c| match c {
            ControlCommand::Remove { name } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    // highest-sorted names are removed first, regardless of snapshot order or liveness.
    assert_eq!(removes, ["prov-worker-c", "prov-worker-b"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn add_process_carries_generated_worker_id_and_labels() {
    let dir = temp_dir("args");
    write_snapshot(&dir.join("state.json"), &worker_snapshot(&[])).unwrap();

    let prov = provisioner(&dir);
    let mut spec = NodeSpec::default();
    spec.labels.insert("pool".into(), "gpu".into());
    prov.scale(ReplicaKind::Worker, 1, &spec).await.unwrap();

    let commands = drain(&dir.join("control"));
    let ControlCommand::Add { process } = &commands[0] else {
        panic!("expected an add-process command");
    };
    assert!(process.name.starts_with("prov-worker-"));
    assert_eq!(process.name, process.args[process.args.len() - 1]);
    assert!(process.args.contains(&"--worker-id".to_string()));
    assert_eq!(
        process.env.get("RUNINATOR_WORKER_LABELS"),
        Some(&"pool=gpu".to_string())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn org_group_scales_an_independent_labeled_pool() {
    let dir = temp_dir("group");
    // an existing default-pool worker must not be counted against the org's own group.
    write_snapshot(
        &dir.join("state.json"),
        &worker_snapshot(&[("prov-worker-a", "running")]),
    )
    .unwrap();

    let prov = provisioner(&dir);
    let mut spec = NodeSpec {
        group: Some("org-acme-worker".into()),
        ..Default::default()
    };
    spec.labels.insert("org".into(), "acme".into());
    let group = prov.scale(ReplicaKind::Worker, 2, &spec).await.unwrap();
    assert_eq!(group.name, "org-acme-worker");
    assert_eq!(group.desired, 2);

    let commands = drain(&dir.join("control"));
    let adds: Vec<&str> = commands
        .iter()
        .filter_map(|c| match c {
            ControlCommand::Add { process } => Some(process.name.as_str()),
            _ => None,
        })
        .collect();
    // two fresh org-pool processes are added (the default-pool worker is untouched).
    assert_eq!(adds.len(), 2);
    assert!(adds
        .iter()
        .all(|name| name.starts_with("prov-org-acme-worker-")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn list_reports_every_kind_ghosting_the_unconfigured_ones() {
    let dir = temp_dir("list-all");
    write_snapshot(
        &dir.join("state.json"),
        &worker_snapshot(&[("prov-worker-a", "running")]),
    )
    .unwrap();

    // only a worker template is configured.
    let prov = provisioner(&dir);
    let groups = prov.list().await.unwrap();

    // every kind is present, in the canonical order.
    assert_eq!(groups.len(), ReplicaKind::ALL.len());
    for (group, kind) in groups.iter().zip(ReplicaKind::ALL.iter()) {
        assert_eq!(group.kind, *kind);
    }

    let worker = groups
        .iter()
        .find(|g| g.kind == ReplicaKind::Worker)
        .unwrap();
    assert!(worker.manageable, "configured kind is manageable");
    assert_eq!(worker.desired, 1);

    let archiver = groups
        .iter()
        .find(|g| g.kind == ReplicaKind::Archiver)
        .unwrap();
    assert!(!archiver.manageable, "unconfigured kind is a ghost row");
    assert_eq!(archiver.desired, 0);

    // control-plane kinds report a floor of one, others report zero.
    let webservice = groups
        .iter()
        .find(|g| g.kind == ReplicaKind::Webservice)
        .unwrap();
    assert_eq!(webservice.min_desired, 1);
    assert_eq!(worker.min_desired, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn supervisor_backend_supports_webservice_when_template_is_configured() {
    let dir = temp_dir("ws");
    write_snapshot(&dir.join("state.json"), &worker_snapshot(&[])).unwrap();

    let prov = SupervisorProvisioner::new(dir.join("control"), dir.join("state.json"))
        .with_template(ReplicaKind::Webservice, webservice_template());

    let group = prov
        .scale(ReplicaKind::Webservice, 1, &NodeSpec::default())
        .await
        .unwrap();
    assert_eq!(group.kind, ReplicaKind::Webservice);

    let commands = drain(&dir.join("control"));
    let ControlCommand::Add { process } = &commands[0] else {
        panic!("expected an add-process command");
    };
    assert!(process.name.starts_with("prov-webservice-"));
    assert!(process.args.contains(&"--instance-id".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}
