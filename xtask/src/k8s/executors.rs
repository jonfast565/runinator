use crate::{K8sExecutorArgs, exec};
use anyhow::{Result, ensure};
use std::path::Path;

pub(crate) fn install(workspace: &Path, args: &K8sExecutorArgs) -> Result<()> {
    for name in [
        &args.namespace,
        &args.build_namespace,
        &args.worker_namespace,
    ] {
        ensure!(
            !name.is_empty()
                && name.len() <= 63
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
            "executor namespaces must be DNS labels"
        );
    }
    ensure!(
        args.namespace != args.build_namespace,
        "execution and build namespaces must be separate"
    );
    ensure!(
        !args.runner_image.is_empty() && !args.runner_image.chars().any(char::is_whitespace),
        "runner image must be an image reference"
    );
    let yaml = std::fs::read_to_string(workspace.join("deploy/k8s/executors/executor.yaml"))?
        .replace("EXECUTION_NAMESPACE", &args.namespace)
        .replace("BUILD_NAMESPACE", &args.build_namespace)
        .replace("WORKER_NAMESPACE", &args.worker_namespace)
        .replace("RUNNER_IMAGE", &args.runner_image);
    if args.render_only {
        print!("{yaml}");
        return Ok(());
    }
    let mut command = Vec::new();
    if let Some(context) = &args.kube_context {
        command.extend(["--context", context]);
    }
    command.extend(["apply", "-f", "-"]);
    exec::run_with_stdin("kubectl", &command, workspace, &yaml)
}
