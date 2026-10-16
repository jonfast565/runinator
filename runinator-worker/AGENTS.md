# AGENTS.md

Guidance for `runinator-worker`, `runinator-desktop-agent`, `runinator-plugin`, and provider crates.

## Ownership

`runinator-worker` consumes provider effects, stages immutable code-package bindings, executes
exports through the shared package runtime, and publishes results. The control plane installs
built-in source baselines and catalog metadata before dispatch; it does not depend on worker
availability. Workers do not calculate schedules or write workflow state directly.

`runinator-desktop-agent` is a standalone, exclusive desktop `WorkerRuntime` host with tray UI,
relay support, and sandboxed local-files access. Reusable execution behavior stays in the worker;
never move its lifecycle into the command center.

## Delivery and Artifact Invariants

- Acknowledge a broker delivery only after required terminal results/artifacts are durable in the
  broker or local result outbox.
- Replay treats a broker duplicate as an already durable result and acknowledges the local entry.
- Outbox fallback requires fsync before acknowledgement, draining before the action loop starts,
  and a hard size/count cap that puts the agent into draining state. Log chunks remain bounded
  best-effort data and are not buffered; `idempotency_key` protects failures outside the envelope.
- Publish outputs, logs, artifact metadata, and node status as result events for the engine. Never
  write them directly to the database.
- Relocate provider-produced artifact bytes through `POST /artifacts/content` before publishing the
  artifact event. The upload records no row; the engine's event path records it once.
- Enforce the worker-side action timeout in-process. The engine's later deadline wake is a backstop,
  not a replacement or a reason to retry locally.
- Provider effects and adapter polls share the in-flight registry. Dropped execution futures cancel
  blocking work and release the effect id; completed work unregisters without changing its outcome.
- Executor cancellation waits on the platform token. A primary timeout settles its timed-out
  result even though it cancels the underlying work; shutdown cancellation remains redeliverable.
- Keep blocking provider calls behind `spawn_blocking` or equivalent isolation.

## Provider and Plugin Boundaries

- Provider resolution stays in `runinator-worker`; native provider and event-sink traits stay in
  `runinator-plugin`. Workers resolve the configured `ProviderFactory`, whose production default
  contains only `PackagesProvider`. Embedding tests may inject fake providers through that factory.
- New outbound providers are code packages, in any supported language or with explicit preparation
  and invocation commands. `packages/AGENTS.md` owns source/manifest rules. The canonical manifest
  supplies provider/action metadata; Python decorators may generate it from typed code.
- Native source retained for AI, console, local files, workspace, and `std` is built on demand as a
  package executable. Workers and desktop hosts instantiate `PackagesProvider`; never add a second
  static built-in list or native-provider fallback.
- Providers perform outbound actions. They do not schedule, persist, or implement inbound adapter
  polling/webhooks. Prefer maintained client libraries over handwritten third-party semantics.
- Shared package preparation/runtime belongs to `runinator-package-runtime`; the worker owns
  authenticated staging/materialization and resource routing. Host services own credentials,
  workspace fences, process trees, PTY/ConPTY controls, and cancellation. Preparation receives no
  invocation credentials and writes only to its environment directory.
- Worker heartbeats carry bounded package preparation observations from the shared runtime.
  Reset observations for each activation; never include build output, credential values, or local
  cache paths. Readiness belongs to one exact cache identity on that worker.
- Workers have no provider DLL discovery, search-path option, or dynamic-library execution path.
  Generic ABI helpers stay in platform for the separate inbound adapter loader.
- `action_name`, `action_function`, and `action_configuration` remain compatible with existing
  import and execution paths.
- An action declares how it may authenticate through `ActionAuthenticationMetadata`. `Secrets` and
  `ExecutionProfile` are selectable and mutually exclusive unless the action sets `allow_multiple`.
  `LocalMachine` is a *fallback*, not a third choice: it is counted only when neither a stored
  secret nor a profile was supplied, so it never collides with one. Declare it only for a provider
  that genuinely authenticates from the host it runs on, such as an authenticated `gh` or `claude`
  CLI, because it is what lets a pack run under the personal operating profile, where execution
  profiles do not exist. Validation cannot confirm the login ahead of execution, so the provider
  still has to fail clearly when it is absent.
- The authenticated desktop relay is intentionally narrower than broker access: effect,
  effect-result, control, and agent operations, plus `PublishIngress` only for
  `AgentDirectiveResult`. Never allow an agent principal to publish arbitrary ingress commands.

## Where to Start

- Worker runtime/effect loop/provider resolution: `src/`.
- Native provider/event-sink traits: `../runinator-plugin/src/provider/`.
- Desktop lifecycle: `../runinator-desktop-agent/src/`.
- Provider metadata/action behavior: `../packages/builtin/`, `../sdk/`, and retained Rust
  source crates; package facade: `../runinator-provider-packages/`; shared execution:
  `../runinator-package-runtime/`.
- Container execution: `../runinator-sandbox/AGENTS.md`.

## Verification

```bash
cargo check -p runinator-worker
cargo test -p runinator-worker
```

Provider changes require focused source-package/runtime tests. Delivery, timeout, or shared
payload changes also require engine and broker checks; desktop-only changes use the desktop build
and do not trigger a cluster deployment unless shared cluster-owned code changed.

- Fetch execution policy through `ExecutionPolicySource` before materializing executable
  credentials. Retrieval failures use existing redelivery behavior. Authored inputs cannot supply
  policy. std.code is an ordinary inline_code export; never special-case it. Container backend
  configuration is operator-owned; unavailable backends cannot fall back to host.
