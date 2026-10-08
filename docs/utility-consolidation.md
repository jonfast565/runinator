# Shared Rust utilities

`runinator-platform` is a portable dependency of models and observability. It has no dependency
back on either crate. Its default features contain no native process runtime or HTTP transport.
Native consumers explicitly enable `native` or `runtime`; HTTP support is independently gated.

Generic error primitives and validation now use `runinator_platform::errors` and
`runinator_platform::validation`. Domain error dictionaries remain in their owning crates.
The custom model `Value` implements the borrowed `ValueTree` validation interface; validation
walks that representation directly without cloning or converting the entire input.

Telemetry startup and `ProcessResources` now use `runinator_observability::startup`.
Generic shutdown remains `runinator_platform::startup::Shutdown`.
The old utility exports are removed; update imports rather than introducing compatibility aliases.

## Foundation verification

The model, platform, and hash unit suites pass, and every workspace crate compiles with all targets.
This document will also record the subsequent primitive, HTTP, and native migrations.

## Primitive migration

Platform now owns UTF-8-safe byte truncation, character truncation, filename sanitization,
strict and tolerant percent/base64 codecs, UTC date parsing, checked date arithmetic, explicit
timeout defaults, cancellation tokens, and bounded synchronous/asynchronous pagination.
The compatibility codec modes retain their original alphabets, padding, whitespace, and plus
sign behavior. Filename limits continue to count bytes; display truncation counts characters.

Hash owns incremental SHA-256, fixed-buffer reader hashing, digest/checksum encodings, HMAC
generation and verification, maintained constant-time comparison, and the stable 63-bit FNV-1a
compute algorithm. Models and blob-core no longer export duplicate digest helpers. SigV4 and
webhook/bearer protocol interpretation remain in their domain crates and call these primitives.

Focused platform/hash/model/compute/adapter/blob/provider suites pass, including SQLite and
optional AWS consumers. Tests cover Unicode boundaries, codec contracts, date limits, HMAC
vectors and malformed UTF-8 signatures, streaming equivalence, and polling budgets.

## HTTP migration

`http` provides resolved `RequestSpec`, ordered query pairs, headers, JSON/form/text/byte bodies,
header validation and precedence, auth formatting, response header access, and separate relative
join and append-under-base URL operations. `http-async` and `http-blocking` add execution over
caller-supplied reqwest clients, native builders, bounded response readers, and JSON decoding.
Native streaming and multipart bodies retain ownership through reqwest without a cloning or
buffering requirement.

GitHub/Jira operation builders now produce the shared specification. API, adapter, broker, blob,
observability, provider HTTP, and Tauri callers use shared construction or execution mechanics.
Endpoint selection, credentials, tracing, status mapping, SSRF, redirect rules, circuit breakers,
response envelopes, and retry behavior remain with each caller.

Local fixtures verify blocking/async body/query parity, validation before header overrides,
per-request timeouts, caller-owned redirect policies, byte limits, JSON decoding, and non-cloneable
streaming builders. Existing consumer suites preserve their error mappings and circuit behavior.

## Native support and audit completion

Generic process runners and line capture now live in platform behind `native`; provider support
adapts generic chunks into provider events. Platform owns bounded/positional reads, durable sibling
temporary-file replacement, explicit Unix file mode, recursive copy, PATH lookup, process lifecycle
probes/signals, and readiness polling. Storage and secrets keep typed errors, content identities,
private-mode policy, immutable-install checks, and their directory layout.

Platform also owns reusable table/byte/command formatting and borrowed UTF-8 byte prefixes.
Filename filters and display labels remain caller-selected. Hash owns the existing rollout
polynomial algorithm, BLAKE3, incremental HMAC and the OCI hashing writer. The superseded workspace
digest, supervisor process exports, and provider-support utility exports are removed.

The [migration inventory](utility-migration-inventory.md) covers every workspace member and records
helper destinations and retained domain responsibilities. `scripts/check-utility-ownership.py`
enforces dependency direction, removed exports, codec/crypto ownership, and inventory coverage.
CI now explicitly builds portable platform and CLI WASM and tests native utilities on macOS/Windows.

## Verification

Focused utility and migrated-consumer suites, workspace checks/tests/build, formatting, type layout,
compatibility guard, and Clippy pass. Destination crates pass Clippy with warnings denied; the
workspace retains existing unrelated Clippy warnings. The existing deployed RabbitMQ/Kubernetes,
Kafka, WebSocket, and driverless database compile matrix and affected optional features pass.
Portable platform (default and `http`) and `runinator-ctl-wasm` compile for WASM; native platform
with lifecycle support compiles for Windows MSVC. Local fixtures exercise HTTP transport policies,
process deadlines/cancellation, file replacement/limits, and hash/codec compatibility.

Server-backed database and ignored Kafka/RabbitMQ tests require the CI services; local default
workspace tests do not establish live-server behavior. Windows runtime execution is covered by
the native CI job rather than the macOS cross-compile. No cluster deployment is part of this change.

Local verification completed with 2570 workspace tests passing and 27 existing ignored tests,
plus the explicit 57-test platform and 10-test hash feature suites. The operator confirmed that
monthly GitHub Actions quota is exhausted and requested that hosted checks be skipped. Native
Windows compilation is verified; Windows runtime execution and live-server integration tests
remain unexecuted here. CI configuration includes those checks for a future run.

Portable `BoundedLine` owns draining newline-delimited reads and payload byte limits. Interactive AI providers share it while retaining their own frame parsing, truncation display, and numbered protocol errors. Line terminators do not consume the payload budget; oversized frames are drained before the next frame is read.

Native `ConfinedRoot` centralizes lexical and canonical path checks for desktop directives and local-files operations. Write resolution checks existing leaf symlinks and the nearest existing parent before creating directories; optional probes retain missing-path behavior inside the root.

The shared `CancellationToken` offers a portable async cancellation wait. Blocking/native code and async futures observe the same sticky flag; registration and cancellation share a locked waiter registry to avoid lost wakeups. Dropped waits remove their wakers, and the token layout stays consistent across Cargo feature sets.
