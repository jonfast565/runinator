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
