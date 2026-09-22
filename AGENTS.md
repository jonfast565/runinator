# AGENTS.md

Repository-wide guidance for Runinator. Keep this file limited to rules that apply across the
workspace. Before changing a subsystem, read its scoped `AGENTS.md`; the routing table below names
family guides that also apply to sibling crates outside the guide's directory.

When adding guidance, put a rule here only if every workspace task needs it. Put ownership,
implementation invariants, and focused verification in the crate that owns them. Prefer a short
rule plus a source-of-truth path over implementation history.

## Development Workflow

### Versioning and Git

- Increment the build number for every new feature. Increment the minor version as well for a
  substantial, multi-phase feature.
- Commit every change and push it directly to `main`.
- Preserve unrelated user changes in a dirty worktree and keep generated/runtime artifacts out of
  commits, especially `build/`, `target/`, and `.runinator-supervisor/`.

### Deployment

Cluster deployment is optional and is not required to complete a task. Build and deploy only when
an operator explicitly requests it; otherwise, finish with local verification.

### Pack-only changes

- Add workflow packs under `packs/` and apply them explicitly with `runinatorctl workflows apply`.
  Kubernetes deployments never import packs automatically. When targeting a cluster, first start
  `scripts/port-forward-ws.sh` and point the CLI at that forwarded URL.

All agent-driven Kubernetes mutations must go through `cargo run -p xtask -- k8s ...`. Never call
`kubectl`, Helm, or `scripts/deploy-k8s.sh` directly for deployment. Mutating `xtask k8s` commands
hold the cluster-backed deployment Lease across build, push, apply, and rollout; do not create a
second deployment path that bypasses that serialization.

### Local Cluster Debugging

Before debugging the cluster with a locally running Command Center or `runinatorctl`, start
`scripts/port-forward-ws.sh` and point the client at that exact forwarded port. The CLI launcher
does not create the port-forward. The development-only bootstrap account is `admin` / `admin`;
production deployments must provide their own credentials.

### Verification Cycle

- Read nearby code before editing and mirror its naming, async style, and error conventions.
- Run compilation, Clippy, and tests at the end of a development cycle rather than after each edit.
- Start with the narrowest relevant check, then use workspace checks for shared contracts.
- Default workspace tests build default features only. Changes to optional broker/provisioner or
  deployed feature sets must compile the affected exact features with `--all-targets`.
- On macOS, run `cargo clean` only after all final compilation, Clippy, and test commands finish.

Typical final Rust checks are:

```bash
cargo fmt --all --check
cargo test -p <crate>
cargo test --workspace
```

Use `cargo check -p <crate>` when the crate has no tests or a full test is unnecessarily slow.
Scoped guides contain required backend, feature, UI, and cross-platform checks.

## Architecture and Task Routing

Runinator is a Rust workspace for authoring, scheduling, and executing workflows through a durable,
resumable state-machine runtime. `docs/architecture.md` explains the system; `docs/llm-map.md` is
the detailed routing index.

| Change area | Owning crate or family | Required scoped guide |
| --- | --- | --- |
| Shared domain and wire models | `runinator-models`, `runinator-comm` | This file |
| Cross-crate environment, time, digest, and external API clients | `runinator-platform`, `runinator-hash`, `runinator-provider-support`, `runinator-github`, `runinator-jira` | This file |
| Expressions and graph validation | `runinator-compute`, `runinator-workflows` | `runinator-workflows/AGENTS.md` |
| REXRAP syntax, semantics, codegen, and IDE seam | `runinator-rexrap*` | `runinator-rexrap/AGENTS.md` |
| Pack compilation and wire archives | `runinator-pack`, `runinator-pack-wire` | `runinator-pack/AGENTS.md` |
| Continuation interpreter and graph transitions | `runinator-runtime` | `runinator-runtime/AGENTS.md` |
| Durable orchestration and repositories | `runinator-engine`, `runinator-engine-worker` | `runinator-engine/AGENTS.md` |
| HTTP, middleware, and handler crates | `runinator-ws*` | `runinator-ws/AGENTS.md` |
| Persistence contract and SQL backends | `runinator-store`, `runinator-database` | Both local guides |
| Broker contract and transports | `runinator-broker-core`, `runinator-broker` | `runinator-broker/AGENTS.md` |
| Provider execution and desktop worker | `runinator-worker`, `runinator-desktop-agent`, plugins/providers | `runinator-worker/AGENTS.md` |
| Database action provider | `runinator-provider-db` | `runinator-provider-db/AGENTS.md` |
| Timer relay | `runinator-waker` | `runinator-waker/AGENTS.md` |
| Artifact storage | `runinator-blob-core`, `runinator-blob` | `runinator-blob/AGENTS.md` |
| Inbound orchestration adapters | `runinator-adapter-*` | `runinator-adapter-host/AGENTS.md` |
| CLI, native console, MCP, and browser command language | `runinator-ctl*` | `runinator-ctl/AGENTS.md` |
| REXRAP cell classification | `runinator-console` | `runinator-console/AGENTS.md` |
| Command Center UI | `runinator-command-center` | `runinator-command-center/AGENTS.md` |
| Sandboxed container execution | `runinator-sandbox` | `runinator-sandbox/AGENTS.md` |
| Packaged-function execution | `runinator-provider-functions` | `runinator-provider-functions/AGENTS.md` |

Crates without a scoped guide follow this file and the ownership boundaries in
`docs/architecture.md`. If a change requires a dependency from a shared/low-level crate back into a
service crate, stop and redesign the boundary.

## Cross-Cutting Boundaries

- `runinator-models` contains shared domain and wire structs, not services, database details,
  transports, or runtime configuration.
- `runinator-comm` owns broker/discovery contracts. Payloads crossing worker, waker, agent, engine,
  or web-service boundaries must use these shared types end to end; do not create local duplicates.
- `runinator-store` owns persistence traits and plain exchange types. `runinator-database` owns SQL,
  row mapping, migrations, and concrete SQLite/Postgres/MariaDB implementations.
- `runinator-api` owns web-service URL discovery behind locator types. Do not spread raw endpoint
  construction through workers or CLI commands.
- `runinator-runtime` owns graph interpretation through a durable host boundary. It must not gain
  HTTP, concrete broker transports, service hosting, or SQLx.
- `runinator-engine` owns durable orchestration, background loops, and repository application
  behavior. The web service may host it but must not duplicate it.
- `runinator-ws` and its sibling handler crates own HTTP/WebSocket transport, authentication,
  authorization, validation, and response mapping; handlers delegate orchestrated work to the
  engine.
- `runinator-worker` resolves and executes providers. Workers and providers do not schedule work or
  write directly to the database.
- `runinator-waker` is a stateless timer relay. It does not execute providers, decide settlements,
  call the web service, or write to the database.
- `runinator-command-center` is a Tauri/Vue control client. It never hosts a worker or executes
  provider actions; local execution belongs to `runinator-desktop-agent`.
- Inbound adapter polling/webhooks belong to `runinator-adapter-*`; outbound actions belong to
  `runinator-provider-*`. Do not combine the two directions.
- `runinator-platform` owns application paths/process lifecycle and reusable environment/time
  helpers and may depend on `runinator-observability`; observability must not depend back on
  platform, application paths, or secrets. `runinator-hash` owns plain SHA-256 generation,
  validation, and digest parsing; `runinator-provider-support` owns provider-neutral helpers.
  Keep crypto/plaintext persistence auditable inside `runinator-secrets`.
- `runinator-github` and `runinator-jira` own typed third-party API calls, endpoint construction,
  response decoding, and client errors. Providers map those results into actions; adapters map them
  into inbound events. Do not construct GitHub or Jira requests in provider or adapter crates.
- When adding a new external service, first create a purpose-named internal client crate that owns
  its typed operations, authentication, endpoint construction, transport, response decoding, and
  error dictionary. Expose blocking and async clients over the same operation contract, then use
  that crate from every provider, adapter, and other consumer. Implement pagination or polling with
  the generic `runinator-provider-support::polling` helpers over a supplied fetch function; do not
  duplicate service-specific calling or polling loops in consumers.
- Prefer one purpose-named context or request object when an operation needs several related inputs.
  Do not retain a long positional parameter list merely to avoid introducing a small domain type.

## Specialized contracts

Read the matching section of `docs/agent-contracts.md` before changing runtime or broker
transport, persistence or API behavior, shared payloads, authorization, or runtime configuration,
errors, and async execution. Keep the architecture boundaries above and the scoped crate guide in
view for every subsystem change.

## Coding and Change Hygiene

- Build UI workflows with purpose-built, rich editors for their domain inputs. Do not make a raw JSON
  form the primary experience; reserve JSON for clearly labeled advanced or escape-hatch inputs.
- Before adding a function, type, or other item, look for an existing implementation and depend on
  or re-export its owning library rather than duplicating it. Create a new implementation only when
  the existing one cannot meet the required contract, and put it in the crate that owns that behavior.
- Keep each Rust source file to one file-scope `struct`, `trait`, or `enum`. Keep that type's inherent and
  trait implementations with its definition; supporting enums, aliases, constants, functions, and
  nested modules may remain alongside it when they are genuinely shared. Name the file after the
  primary type in snake case. Run `scripts/check-rust-type-layout.py` when adding or moving Rust
  types; CI enforces the same check.
- Require guard clauses for preconditions, missing/invalid values, and inapplicable work: use early
  `return`, `continue`, or Rust `let ... else` to keep the main path flat. Do not nest the main path
  inside success-only `if`/`else` branches when a guard preserves behavior. Extract a focused helper
  when guards would otherwise skip required cleanup or later work. Retain branching when it
  produces a value or when flattening would change evaluation order, resource lifetimes, or behavior.
- Prefer traits for behavior with multiple implementations.
- Keep comments lower case, single-line, and punctuated where practical. Keep public RustDoc short,
  dense, and dispassionate.
- Split libraries into focused modules. Prefer one primary struct, trait, or enum per file; treat
  500 lines as a review threshold, not a mechanical limit.
- Keep unit tests out of production files. Pair `module.rs` with `module_tests.rs`, or use a focused
  `<subject>_tests/` directory whose child modules start with `use super::*;` and a `//!` subject
  description. Do not add generic unit-test `tests.rs` files/directories; Cargo integration tests
  remain in top-level `tests/`.
- Keep changes scoped to the crate that owns the behavior. Avoid broad refactors and new workspace
  dependencies for small conveniences; do not move shared structs between crates casually.
- Update documentation and configuration examples in the same change as behavior.

Before adding code, confirm that the owning crate is correct, dependency direction still points
toward shared contracts, serializers/mappers/clients/config are updated, and the local supervisor
stack can still run.
