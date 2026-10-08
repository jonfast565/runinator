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
