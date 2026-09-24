use std::{fs, process::Command};

use super::inspect_source;

#[test]
fn local_git_source_uses_head_and_reports_uncommitted_work() {
    let folder = std::env::temp_dir().join(format!(
        "runinator-personal-source-{}",
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&folder).unwrap();
    for args in [
        vec!["init"],
        vec![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    ] {
        let output = Command::new("git")
            .arg("-C")
            .arg(&folder)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let clean = inspect_source(&folder).unwrap();
    assert_eq!(clean["dirty"], false);
    assert_eq!(
        clean["repository"],
        folder.canonicalize().unwrap().to_string_lossy().to_string()
    );
    assert_eq!(clean["revision"].as_str().unwrap().len(), 40);

    fs::write(folder.join("uncommitted.txt"), "not in the task").unwrap();
    let dirty = inspect_source(&folder).unwrap();
    assert_eq!(dirty["dirty"], true);
    assert_eq!(dirty["revision"], clean["revision"]);
    fs::remove_dir_all(folder).unwrap();
}
