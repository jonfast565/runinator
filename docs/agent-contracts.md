# Specialized agent contracts

Read the sections relevant to the subsystem before changing it. These are the detailed contracts
referenced by the repository-wide `AGENTS.md`.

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
- `runinator-worker` stages immutable package bindings and executes their exports through
  `runinator-provider-packages` and `runinator-package-runtime`. Provider code does not schedule
  work or write control-plane persistence. Baseline source packages are installed before dispatch.
- `runinator-waker` is a stateless timer relay. It does not execute providers, decide settlements,
  call the web service, or write to the database.
- `runinator-command-center` is a Tauri/Vue control client. It never hosts a worker or executes
  provider actions; local execution belongs to `runinator-desktop-agent`.
- Inbound adapter polling/webhooks belong to `runinator-adapter-*`; outbound actions belong to
  code packages. Retained Rust provider crates are package source dependencies, not worker fallbacks.
- `runinator-platform` is the portable foundation for generic utilities, errors, validation,
  and optional native/runtime/HTTP support. It must not depend on models, observability, providers,
  or services. Models and observability may depend on platform. Observability owns telemetry
  startup and `ProcessResources`; platform owns generic `Shutdown`. `runinator-hash` independently
  owns hashing and digest primitives. Provider-support owns adapters to provider contracts.
  Keep crypto/plaintext persistence auditable inside `runinator-secrets`.
- `runinator-github` and `runinator-jira` own typed calls used by Rust inbound adapters: endpoint
  construction, response decoding, authentication, and client errors. Python outbound packages
  use maintained service libraries and own action/result mapping. Neither direction duplicates
  low-level request construction in consumers.
- New outbound service integrations are code packages with a maintained client dependency and
  complete immutable metadata. Shared Rust integrations needed by inbound adapters may use a
  purpose-named client crate with blocking/async views of the same operation contract. Keep
  pagination bounded, detect repeated cursors, and share the invocation deadline.
- Prefer one purpose-named context or request object when an operation needs several related inputs.
  Do not retain a long positional parameter list merely to avoid introducing a small domain type.

## Runtime and Transport Contract

- The engine drives durable continuations in `runinator-runtime`, drains durable effect dispatches,
  and publishes provider work through the broker. The same engine implementation runs embedded in
  the web service or inside `runinator-engine-worker`; never fork those execution paths.
- Provider effects travel engine -> `effect` -> worker -> `effect_result` -> engine. Timed
  infrastructure effects travel engine -> `wake` -> waker -> `ingress` -> engine and then use the
  ordinary effect-result settlement path. Do not add a second retry, timeout, or settlement path.
- `ingress` is the direction toward the engine. API control uses `control`; durable replica
  directives use `agent`. Never add direct worker-to-waker or waker-to-worker channels.
- The authenticated desktop relay permits effect, effect-result, control, and agent operations,
  plus payload-gated ingress publication for `AgentDirectiveResult`. Never expose unrestricted
  ingress publication to an agent principal.
- Broker messages remain serializable and backend-neutral. A channel or shared payload change must
  be implemented across every relevant backend, wire transport, delivery wrapper, producer, and
  consumer.
- Workers acknowledge work only after required durable processing. Worker results, logs, artifacts,
  and node status return as broker events consumed by the engine.
- Artifact bytes live in the object store, never on one replica's filesystem. The engine owns
  artifact storage and database rows; workers upload produced bytes before publishing the event
  that records the artifact.

## Persistence and API Guidance

- Add a persistence operation to the owning `runinator-store` role, then implement one generic
  `SqlStore<B>` body in the matching `runinator-database/src/operations/` module. Do not add domain
  operations directly to `DatabaseImpl`.
- Keep SQLx mapping in `runinator-database`, HTTP response mapping in the relevant handler crate,
  and orchestration behavior in `runinator-engine/src/repository/`.
- Put public payloads in shared model/API crates when multiple binaries or the command center use
  them.

### When a ws handler may call the store directly

A handler may call `db.*` only for the closed thin-CRUD allowlist enforced by
`runinator-ws/src/store_access_tests.rs`: identity authentication/org/billing handlers, authoring
credential/catalog handlers, and the runtime health readiness probe. Anything with orchestration
semantics—including runs, triggers, dispatches, notifications, pipelines, and replicas—goes through
`runinator-engine/src/repository/`, even when the current body is one call. Update the allowlist only
when deliberately changing this policy.

## Shared Contract Changes

When adding or renaming a shared field, inspect every boundary that serializes, persists, or maps it:

- `runinator-models` and `runinator-comm`.
- The owning `runinator-store` role or runtime-store trait.
- `runinator-database` mappers, generic operations, and all three SQL dialects.
- `runinator-runtime` host/interpreter tests when a VM store contract changes.
- `runinator-api`, `runinator-ctl` import/pack paths, and command-center models when user-facing.
- Broker backends and delivery wrappers when the payload crosses a broker channel.

## Authorization

Authorization is deny-by-default and hierarchical; `docs/permissions.md` is the full model.

- Use typed `Action`, `ScopeRef`, platform/organization/team roles, `require_scope_action`, and
  `AuthzChecker::require_resource`. Never add an admin boolean, principal-kind bypass, or second
  capability catalog.
- `is_platform_admin()` is the only administrative short-circuit. Machine traffic uses an explicit,
  non-assignable `SystemRole`, never service-key status alone.
- Owned resources use the generic ownership registry and `Permission` ladder. Resolve a child to
  its stored parent before authorization.
- Command-center gating is defense in depth and never replaces backend enforcement.

## Configuration, Errors, and Async

- For runtime option changes, inspect the owning `config.rs`/`cli.rs`,
  `runinator-supervisor.json`, relevant READMEs, Kubernetes manifests/overlays, service Dockerfiles,
  and `xtask` build/deploy plumbing.
- Preserve the local supervisor flow: `cargo build --workspace`, then
  `cargo run -p runinator-supervisor -- start|status|stop`.
- `tools/keychain-export` is a macOS execution-profile collector approved by complete configuration
  digest; never couple it to Kubernetes sync or provider mounts. Scalar secrets continue through
  `CredentialStore`, `SecretCipher`, and settings `secret://` references.
- Prefer `SendableError` and structured `RuntimeError` where already established. Do not use
  `unwrap`/`expect` in runtime paths unless the process truly cannot continue and nearby code uses
  that convention.
- Every Rust crate error uses a stable numbered `ErrorDescriptor` from the owning crate/family
  dictionary. Add the next code in that range; do not hand-roll one-off code strings. Keep
  `thiserror` literals synchronized with their dictionary entries. The command-center TypeScript
  client is outside this catalog.
- `REXRAP`, `WORKFLOW`, `BROKER`, and `BLOB` dictionaries are owned by their lowest shared/core
  crate and re-exported upward; do not create per-wrapper copies.
- Preserve existing domain prefixes and numeric ranges. `RUNI` is only the partitioned fallback for
  runtime crates without their own vocabulary; domain crates use their domain prefix.
- Library crates expose `pub mod errors;` so binaries can name descriptors. A binary-owned
  dictionary may allow dead code where public descriptors are intentionally unused locally.
- Keep blocking provider/plugin work behind `spawn_blocking` or equivalent isolation, preserve
  graceful shutdown, and never hold a lock across `.await`.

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
- `scripts/check-rust-type-layout.py` also rejects inline `#[cfg(test)]` modules. Its lexer and
  generated-directory pruning are covered by `scripts/test-rust-source-layout.py`.
- Keep changes scoped to the crate that owns the behavior. Avoid broad refactors and new workspace
  dependencies for small conveniences; do not move shared structs between crates casually.
- Update documentation and configuration examples in the same change as behavior.

Before adding code, confirm that the owning crate is correct, dependency direction still points
toward shared contracts, serializers/mappers/clients/config are updated, and the local supervisor
stack can still run.

Package invocation and host-process requests apply materialized profile home/environment and
credential injections under the worker boundary. Profile environment overrides the home default,
credential injections follow, and explicit host-request environment changes are scoped to that call.
Preparation receives no invocation credentials. Retained Rust AI code uses the same profile context.

Worker adapter polls use the same profile environment precedence and remaining delivery deadline as provider effects. The adapter's own default and maximum timeout still apply within that deadline; expired work is acknowledged without starting an external poll.

The AWS Python package exports profile credentials through the shared host-process service and
uses that same remaining deadline for client setup and DynamoDB work. Credential output stays
outside diagnostics; cancellation settles through the ordinary package invocation boundary.

Worker provider effects and adapter polls register through `InFlightEffects`. A dropped execution
future cancels its blocking work and releases the effect id. Completed execution unregisters
without changing its cancellation status; shutdown cancellation redelivers rather than settles.

Package JSON input/output and protocol/error frames are byte-bounded before decoding. Inline code
(`std.code` and every other `inline_code` export) applies its own authored output limit. Oversized
results fail explicitly rather than silently truncating successful data.

Invocation staging is owned by a directory guard and removed on every return path. Prepared
environments publish atomically and remain leased while used; partial preparation is removed after
failure/cancellation. Immutable source digests, toolchain identity, runtime specification, OS/architecture,
and runtime implementation identify preparation.

The package upgrade is explicit and runs with old writers stopped. Upgrade persisted executable
JSON structurally and preserve IDs/history/grants/artifact bytes. Do not accept old manifests,
serialized field aliases, duplicate catalogs, or native executors as runtime fallbacks.
Upgrade stored runtime and manifest JSON before builtin bootstrap performs typed package reads;
complete native binding and revision migration only after the baseline packages are installed.
The final cutover marker closes legacy remediation; later retired fields remain invalid data.

Native process requests reject an exhausted (zero) remaining timeout before spawning; preexisting
cancellation takes precedence over timeout.


## Unified executable invocation

Export metadata owns `PackageExportImplementation`: `handler` defaults preserve historical wire
bindings, and `inline_code` selects runtime-managed foreign source through a verified immutable
binding. The active profile owns `PackageExecutionPolicy`; workers retrieve its typed system-profile
projection before executable credential materialization and inject it separately from authored input.
Personal/Team allow the selected mode; Distributed forces container. Failed policy or executor
resolution cannot authorize host preparation.

`std.code` is an ordinary `inline_code` export with no handler wrapper or special runtime branch:
the interpreter, worker, and package provider key off the binding's implementation, never its
name. Foreign `compute "lang"` blocks bind only an `inline_code` export (the promoted one, else the
newest). Built-in std releases whose `code` export was a handler are retired: the package cutover
moves every stored pin of one (definitions, revisions, snapshots, modules, effects, dispatches,
broker payloads) to the newest inline release, matched by exact export id, and recomputes the
affected revision digests.

`runinator-package-runtime` owns source normalization, `PreparationPlan`, `InvocationServices`,
cache identities/leases, and internal runner protocol 1. SDK processes execute within the invocation
boundary. Docker mechanics stay in sandbox. Kubernetes Jobs/BuildKit sessions live in
`runinator-executor-kubernetes`, independently of worker provisioning. Builds receive no invocation
credentials. Workers retain event forwarding, artifact upload, workspace fencing, and ordinary
results; the engine remains the only owner of retries, idempotency, deadlines, and settlement.
