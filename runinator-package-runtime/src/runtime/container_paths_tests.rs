use super::*;

#[test]
fn nested_invocation_directories_keep_distinct_transfer_roots() {
    let temp = tempfile::tempdir().unwrap();
    for name in ["workspace", "artifacts", "profile"] {
        std::fs::create_dir(temp.path().join(name)).unwrap();
    }
    let request = InvocationRequest {
        execution_policy: Default::default(),
        package_path: temp.path().into(),
        handler: "run".into(),
        runtime: runinator_models::packages::PackageRuntimeSpec::new("python"),
        limits: Default::default(),
        input: Default::default(),
        timeout_secs: 30,
        context: runinator_models::json!({"request":{
            "action_name":"test","action_function":"run","timeout_secs":30,
            "events_jsonl_path":temp.path().join("events.jsonl").to_string_lossy(),
            "artifact_dir":temp.path().join("artifacts").to_string_lossy(),
            "workspace_path":temp.path().join("workspace").to_string_lossy(),
            "execution_profile":{"profile_id":uuid::Uuid::new_v4(),"revision":1,
                "root":temp.path().join("profile").to_string_lossy(),"home":temp.path().join("profile").to_string_lossy(),
                "environment":{"HOME":temp.path().join("profile/override").to_string_lossy()}}
        }}),
    };
    let paths = ContainerPaths::new(&request, None).unwrap();
    assert_eq!(paths.mounts().len(), 4);
    let mapped = paths.request(&request).unwrap();
    assert_eq!(
        mapped.context["request"]["workspace_path"].as_str(),
        Some("/workspace")
    );
    assert_eq!(
        paths.to_container(&temp.path().join("workspace/file").to_string_lossy()),
        "/workspace/file"
    );
    assert_eq!(
        paths.to_host("/workspace/file"),
        temp.path().join("workspace/file").to_string_lossy()
    );
    assert_eq!(
        paths.apply(ContainerSpec::new("image", "run")).env["HOME"],
        "/profile/override"
    );
}
