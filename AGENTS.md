# Runinator agent guidance

- Read this file for workspace rules. Before editing a subsystem, read its scoped `AGENTS.md`;
  family guides below also cover sibling crates. Use `docs/llm-map.md` for detailed routing.
- Keep universal rules here; put subsystem invariants in its guide and detailed contracts in
  `docs/agent-contracts.md`. Preserve dependency direction from shared crates toward services.

## Workflow

- Read nearby code; follow its naming, async, and error conventions. Find an existing owner before
  adding behavior. Keep changes focused and update docs/config examples with behavior.
- Increment the build for every new feature, and the minor version for substantial multi-phase
  features. Commit every change and push directly to `main`.
- Preserve unrelated work; exclude generated/runtime files, especially `build/`, `target/`, and
  `.runinator-supervisor/`.
- Verify at the end: start with focused compilation, Clippy, and tests; use workspace checks for
  shared contracts. Default workspace tests omit optional features; compile affected feature sets
  with `--all-targets`. On macOS, run `cargo clean` only after final checks.
- Typical checks: `cargo fmt --all --check`, `cargo test -p <crate>`, then
  `cargo test --workspace` when shared contracts changed. Use `cargo check -p <crate>` when suitable.
- Default local integration and UI testing uses native Tauri with `runinator-standalone`:
  run `bash scripts/dev-command-center.sh`. It rebuilds/restarts a dedicated Personal stack with
  SQLite, embedded engine/worker/waker, broker, and blob storage; state and pinned Python stay in
  ignored `.runinator-dev/`. It builds a missing `runinator-package-runner:<version>` image when
  Docker is running, and waits for API readiness and the started worker before opening Tauri. Verify the
  changed UI/API behavior and an actual package/workflow run.
  Web and Tauri share HTTP/WebSocket transports and may use the same Vite server on port 1420.
  The launcher supports `--web` and `--backend-only` for working with already-open clients.
  Rerun the launcher after backend changes. Use Docker for container-specific behavior or external
  database dialect checks, and supervisor when testing multi-process composition.
- Build/deploy to a cluster only on explicit operator request. For any Kubernetes mutation use
  `cargo run -p xtask -- k8s ...`; never invoke `kubectl`, Helm, or `scripts/deploy-k8s.sh` directly.
- Apply packs explicitly with `runinatorctl workflows apply`; Kubernetes does not import them.
  For cluster-facing CLI or cluster-connected Command Center debugging, first run
  `scripts/port-forward-ws.sh` and use that exact forwarded URL. Development bootstrap is
  `admin` / `admin`; production must supply credentials. Native standalone testing connects directly
  to its loopback URL (`http://127.0.0.1:8080/` by default) and does not use cluster port forwarding.

## Guide routing

- Shared models/comm, platform/hash/provider-support, GitHub/Jira clients: this file and
  `docs/agent-contracts.md` as relevant.
- Expressions/graph validation: `runinator-workflows/AGENTS.md`; REXRAP family:
  `runinator-rexrap/AGENTS.md`; packs/wire: `runinator-pack/AGENTS.md`.
- Interpreter: `runinator-runtime/AGENTS.md`; orchestration/engine worker:
  `runinator-engine/AGENTS.md`; HTTP handler/middleware family: `runinator-ws/AGENTS.md`.
- Store and SQL: both `runinator-store/AGENTS.md` and `runinator-database/AGENTS.md`;
  broker/core: `runinator-broker/AGENTS.md`; blob/core: `runinator-blob/AGENTS.md`.
- Code packages: `packages/AGENTS.md`; Python SDK: the worker family guide.
- Worker, desktop agent, plugins, and providers: `runinator-worker/AGENTS.md`; database package:
  `packages/builtin/db/AGENTS.md`; package executor: `runinator-provider-packages/AGENTS.md`.
- Shared package adapters, preparation, services and runner: `runinator-package-runtime/AGENTS.md`;
  Kubernetes executor: `runinator-executor-kubernetes/AGENTS.md`.
- Timer relay: `runinator-waker/AGENTS.md`; inbound adapters: `runinator-adapter-host/AGENTS.md`;
  sandbox: `runinator-sandbox/AGENTS.md`.
- CLI/core/WASM: `runinator-ctl/AGENTS.md`; terminal UI: `runinator-tui/AGENTS.md`;
  cell classifier: `runinator-console/AGENTS.md`; UI: `runinator-command-center/AGENTS.md`.
- Workspaces: `runinator-workspace/AGENTS.md` and
  `runinator-workspace-storage/AGENTS.md`. Other crates use this guide and `docs/architecture.md`.

## Contracts and code

- Read the relevant section of `docs/agent-contracts.md` before changing shared ownership,
  transport, persistence, API behavior, shared payloads, authorization, configuration, errors,
  async execution, or source layout. `docs/permissions.md` owns the full authorization model.
- Use purpose-built UI editors; keep raw JSON as an advanced input. Reuse owned types/functions
  rather than duplicating them; prefer a context/request object over long positional arguments.
- Keep one file-scope Rust `struct`, `trait`, or `enum` per file with its implementations; name the
  file for the type. Run `scripts/check-rust-type-layout.py` when adding/moving types.
- Use guard clauses for invalid/inapplicable paths; keep tests outside production files in paired
  files or focused subject directories. Keep libraries focused and comments concise.
- Before coding, confirm ownership, dependency direction, contract mappers/serializers/clients,
  and local supervisor compatibility. The supervisor flow is `cargo build --workspace`, then
  `cargo run -p runinator-supervisor -- start|status|stop`.
