# Runinator

Runinator is an agentic workflow harness for scheduling and consistently executing durable software-development and automation missions. It scales from a private single-binary tool to a shared host and, when needed, a distributed runtime.

Runinator is open source software released under the BSD 3-Clause License. See [LICENSE](LICENSE).

For the packaged Personal edition, open **Runinator Command Center**. It starts or reconnects to
the bundled local runtime. Choose **Start task**, describe the work, select a local Git folder or
repository URL, and review the task before it runs. Closing the window leaves active work running.

For development, start the single-process local stack with:

    bash scripts/run-local.sh start

Open the operations console in a second terminal:

    bash scripts/run-local.sh tui

Press `:` and choose **Workflows**, **Workflow Runs**, **Pipelines**, or **Pipeline Runs**.
`start --tui` opens the runtime dashboard instead of the operations console.

## Screenshots

![Command Center workflow editor](docs/images/command-center-workflows.png)

![Command Center schedules](docs/images/command-center-schedules.png)

![Command Center packages](docs/images/command-center-packages.png)

Then use the task-oriented guides below. The previous single-file README has been split so setup, authoring, deployment, and operational details are easier to find and maintain.

## Help guides

### Start and operate

- [Local development and runtime](docs/help/local-development.md) — prerequisites, local startup, authentication, runtime topology, transports, dashboards, and the cross-platform local runner.
- [Operating profiles](docs/help/operating-profiles.md) — choose Personal, Team, or Distributed boundaries without maintaining separate products.
- [Workflow authoring and import](docs/help/workflow-authoring.md) — REXRAP packs, testing and simulation, control flow, pipelines, correlated orchestration, ingress adapters, notifications, schedules, and settings.
- [AI missions](docs/help/missions.md) — set up Claude Code credentials and start, inspect, steer, and troubleshoot bounded coding and research/report loops.
- [Console and MCP](docs/help/console-and-mcp.md) — terminal and browser consoles plus Model Context Protocol integration.
- [Code packages](docs/help/code-packages.md) — package, publish, invoke, and operate immutable provider and function code.
- [Observability](docs/help/observability.md) — logs, metrics, traces, local telemetry, and incident records.

### Deploy and use clients

- [Kubernetes deployment](docs/help/kubernetes.md) — cluster topology, object storage, image builds, bootstrap, key rotation, and rollout.
- [Command center](docs/help/command-center.md) — run the Tauri control-plane client locally or against Kubernetes.
- [Desktop agent](docs/help/desktop-agent.md) — the exclusive desktop worker, connectivity, discovery, relay, and fleet behavior.
- [Releases and macOS packaging](docs/help/releases-and-packaging.md) — workspace versioning and macOS app bundles.
- [Verification](docs/help/verification.md) — workflow-pack checks, local sync and smoke helpers, and end-to-end validation.

See the complete [help-guide index](docs/help/README.md) for the same directory organized by task.

## Reference

- [Architecture](docs/architecture.md)
- [Permissions](docs/permissions.md)
- [Server settings](docs/server-settings.md)
- [Jargon](docs/JARGON.md)
- [LLM map](docs/llm-map.md)
