# Specialized agent contracts

Read the sections relevant to the subsystem before changing it. These are the detailed contracts
referenced by the repository-wide `AGENTS.md`.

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

