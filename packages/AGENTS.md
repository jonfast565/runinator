# Code package source guidance

`packages/builtin` owns the editable source releases and canonical manifests for built-in providers.
The worker family guide covers execution/delivery; `runinator-package-runtime` owns preparation and
host/container execution, and `sdk/<language>` owns typed exports and invocation services. SDK project dispatch stays in the shared runtime; `runinator-package-sdk` embeds versioned source bundles and templates.

- Native signatures and concrete records own callable schemas, including JavaScript JSDoc and Ruby
  RBS. Passive analysis does not require runtime SDK selection. Bash/Perl and opaque/custom JSON
  codecs require explicit wire contracts; never guess their shape. Retained Rust built-ins own their complete
  JSON API in root `runinator-api.rs`. Every Packages publication regenerates from source and
  fails on missing or unsupported signatures/contracts. Root `runinator-api.*` scopes both typed and
  explicit declarations. No manifest-schema fallback is permitted. Built-in
  decorators read presentation, credential, and delivery policies from `runinator-package.json`;
  publish regeneration updates both export and provider schemas. Keep every Python export typed
  and non-variadic. Rust catalog projections read the canonical manifest.
- Keep provider identities, action names, authentication alternatives/scopes, delivery semantics,
  result shapes, domain error numbers, idempotency markers, and artifact metadata stable.
- Prefer maintained third-party libraries. Lock transitive dependencies with hashes in
  `requirements.lock`; account for supported operating systems and pinned CPython3.14.7.
- Write build/environment output outside immutable source. Rust preparation uses pinned
  Rust1.98.1 through `{cargo}`, `Cargo.lock`, and `{environment}`.
- All built-in effects execute as bound package exports. Do not add native worker fallbacks,
  legacy manifests, alias serializers, or duplicate metadata builders.
- Host services own workspace fences, credentials, process trees, PTY/ConPTY controls, and
  cancellation. Providers do not schedule, persist control-plane state, or implement inbound adapters.
- Python provider tests live in `builtin/tests`; SDK tests live in `../sdk/python/tests`. Use the
  focused fixtures plus reachable PostgreSQL and MariaDB for SQL decode changes. A skipped live
  suite does not prove dialect behavior.

- std.code uses inline_code metadata and has no Rust handler; other built-ins remain handlers.
  CLI built-ins select the managed execution-tools image in container mode and use explicit
  authentication. Updating the baseline publishes a new immutable version; never rewrite pinned
  historical workflows (retired handler std.code pins are the one cutover-owned exception).
