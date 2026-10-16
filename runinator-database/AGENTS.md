# AGENTS.md

Guidance for `runinator-database`. Read `runinator-store/AGENTS.md` first when changing a persistence
contract.

## Ownership

`runinator-database` owns the concrete SQLite, Postgres, and MariaDB implementations of
`runinator-store`: SQL, migrations, backend plumbing, and row conversion. Persistence traits and
plain exchange types belong to `runinator-store`; HTTP and orchestration behavior belong elsewhere.

## Boundaries and Invariants

- Add an operation to the owning store role first, then implement the body once on `SqlStore<B>` in
  the matching `operations/<role>.rs`. `SqliteDb`, `PostgresDb`, and `MariaDb` remain aliases.
- Keep shared SQLx row mapping in `src/mappers.rs` and shared dialect plumbing in
  `src/operations/mod.rs`.
- Each role implementation deliberately repeats the SQLx `where` bounds. Do not hide them in a
  macro or bundle trait: Rust does not treat a trait's `where` clause as implied bounds, and macro
  errors would lose useful source locations.
- Add every migration to the SQLite, Postgres, and MariaDB migration directories.
  `migration_parity_tests.rs` enforces matching versions; document a genuine dialect-only migration
  in its `DIALECT_ONLY` list.
- SQLite connects in WAL mode with `synchronous = NORMAL`. The embedded standalone topology points
  a web service, an engine loop, a waker, and a worker at one file, and the default rollback
  journal makes a writer block every reader, which surfaced as `database is locked` on longer
  writes such as a pack import. Keep WAL, and keep the pool's connection count at the driver
  default; SQLite still serializes writers.
- A nullable `org_id` needs two unique indexes, not one: a partial index per owner kind on SQLite
  and Postgres, and on MariaDB a generated `platform_owner` discriminator whose NULLs keep
  organization rows out of the platform index. `settings`, `execution_profiles`, and
  `orchestration_adapters` all use this shape; copy it rather than inventing a third.
- Add lifecycle coverage to shared `src/dialect_parity.rs`, not one backend's private suite.
  SQLite runs it unconditionally; live Postgres/MariaDB runs prove parity.
- Code-package startup first upgrades raw runtime/manifest JSON before any typed package reads.
  Native cutover runs once after baseline packages are installed and before dispatch starts.
  Upgrade executable JSON structurally, preserve artifact bytes and existing immutable bindings
  (except retired handler `std.code` pins, which move to the newest inline std release by exact
  export id), and recompute changed revision digests and dependent pins in the same transaction.
  Reopening the cutover is a migration that resets `package_cutover_state`; every rewrite must stay
  idempotent on already-upgraded data. Never add
  legacy JSON aliases, duplicate tables, or runtime native-provider fallbacks.
- During cutover, old VM modules freeze the workflow workspace default from their run snapshot as
  `workspace_affinity`; retain an existing frozen field and never infer it from an action override.

MariaDB uses SQLx's MySQL-protocol types and `mysql://` URLs. This crate's three backend
implementations must nevertheless expose the same persistence behavior. Database action-provider
decoding, including MariaDB JSON/boolean and exact decimals, is owned by
`packages/builtin/db/AGENTS.md`, not this persistence crate.

## Where to Start

- Contract roles: `../runinator-store/src/roles/`.
- Backend wrapper and shared query plumbing: `src/backend.rs`, `src/operations/mod.rs`.
- Row/type mapping: `src/mappers.rs`.
- Migrations: `migrations/{sqlite,postgres,mariadb}/`.
- Shared behavior: `src/dialect_parity.rs` and mapper tests.

## Verification

```bash
cargo check -p runinator-database
cargo test -p runinator-database
```

For schema or operation changes, run all live dialects:

```bash
docker compose -f runinator-database/tests/docker-compose.yml up -d --wait
RUNINATOR_TEST_POSTGRES_URL=postgres://runi:runi@127.0.0.1:55433/runi \
RUNINATOR_TEST_MARIADB_URL=mysql://root:runi@127.0.0.1:53307/runi \
  cargo test -p runinator-database --features sqlite,postgres,mariadb
docker compose -f runinator-database/tests/docker-compose.yml down -v
```
