# Web-service family guidance

- Applies to `runinator-ws` and sibling handler, middleware, and core crates.
- `runinator-ws` assembles router, server, WebSocket, OpenAPI, config, and binary; it hosts the
  engine by default but never duplicates engine, runtime, worker, waker, provider, or SQL behavior.
- Handler ownership: identity (`runinator-ws-identity`) = who may act; authoring
  (`runinator-ws-authoring`) = what can run; runtime (`runinator-ws-runtime`) = what is running.
  Handlers may depend on core/middleware, never on each other.
- `runinator-ws-middleware` owns auth, authz, rate limits, and overload;
  `runinator-ws-core` owns shared models, responses, events, JSON, and OpenAPI vocabulary.

## Endpoint layout

- Put each domain endpoint, its `routes<T: DatabaseImpl>(...)`, and `DOCS: &[EndpointDoc]` in one
  `handlers/<domain>.rs`. Register new domain modules in the owning handler crate's `handlers/mod.rs`.
- `src/router.rs` only merges route fragments and middleware; `src/openapi/mod.rs` only combines
  `DOCS` via `DOC_SETS` and enriches output. Neither knows individual endpoints.
- Shared OpenAPI constructors/parameters live in `../runinator-ws-core/src/openapi/docs.rs`;
  examples live in its `examples.rs`. `Router::merge` rejects duplicate method/path pairs;
  prefixes do not determine domain ownership.
- Preserve historical `runinator-ws/src/lib.rs` re-exports used by assembly/tests.
- `src/openapi/route_parity.rs` checks route/docs parity; add every handler module with `routes()`
  to `ROUTER_SOURCES`. `src/store_access_tests.rs` enforces the direct-store allowlist.
  Both discover handler crates through `runinator-ws::HANDLER_CRATES`.

## Persistence and authorization

- Handlers authorize, validate transport inputs, call engine application services, and map HTTP
  responses. SQL/mapping belong to `runinator-database`; orchestration belongs to
  `runinator-engine/src/repository/`.
- Direct `db.*` access is limited to identity auth/org/billing, authoring credentials/catalog,
  and runtime readiness. Runs, triggers, dispatches, notifications, pipelines, and replicas go
  through the engine even for a one-call delegation. Change `store_access_tests.rs` only when
  deliberately changing this policy.
- Follow `docs/agent-contracts.md` authorization rules: typed actions/scopes, stored-parent
  resolution, `SystemRole` for machine traffic, and backend enforcement. UI gating is only
  defense in depth; see `docs/permissions.md`.

## Verification

- Start with `cargo check -p runinator-ws` and `cargo test -p runinator-ws`.
- Endpoint changes must pass route/OpenAPI parity and store-access tests. Shared store/runtime
  contracts also need owning-crate tests and a workspace test when appropriate.
- Keep real-SQLite handler/engine/VM/persistence integration tests in the assembly crate.
