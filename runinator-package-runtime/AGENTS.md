# Shared package runtime guidance

This crate owns the one preparation and execution path for code packages and REXRAP foreign code.
It depends on shared models/platform/sandbox/SDK data; it must not depend on workers, providers,
stores, or control-plane services. `runinator-sandbox` owns Docker mechanics and hardening.

- Load manifests passively. Source execution for describe, preparation, or invocation is explicit.
- Preparation keys include immutable source, handler where compilation depends on it, runtime and
  toolchain identity, adapter ABI, SDK, platform, and build version. Build outputs belong in the
  environment directory. Preparation cannot mutate source or inherit invocation credentials.
- Preparation observers use worker-injected immutable bindings, bounded snapshots, and dictionary
  error summaries. Toolchain/image resolution has no cache identity yet. Canceled waiters must not
  overwrite an active shared build; cache-marker eviction invalidates readiness in snapshots.
- Hold cross-process cache leases throughout preparation and invocation. Publish readiness only
  after successful preparation; clean failures. Evict only unleased entries and remove their owned
  Docker tags before forgetting metadata. Account for prepared image bytes as well as files.
- Host execution is trusted native execution with deadline, cancellation, process-tree cleanup,
  and output bounds. Memory/CPU/PID/tmp/network budgets are enforced by container execution.
- Container builders receive no invocation credentials or profile mounts. They may modify their
  private image filesystem during dependency installation; published invocation images are pinned
  by ID and run with a read-only root, dropped capabilities, no new privileges, and an unprivileged
  worker UID. Fenced workspace/effect/artifact/profile mounts are invocation-only.
- Default language adapters compile once and invoke prepared outputs. Do not introduce a second
  compiler or an executor fallback. Unknown languages use explicit commands (and explicit images
  in container mode).
- Package input is `{protocol:1, kind:"invoke", input, context}`. REXRAP's explicit foreign-code ABI
  receives the complete workflow context in `RUNINATOR_CONTEXT`. All handlers write exactly one
  JSON value to `RUNINATOR_OUTPUT`; streaming event/RPC and error frames are versioned separately.
- Managed Python is checksum-pinned in release bundles; development may explicitly set
  `RUNINATOR_PYTHON`. Rust components are checksum-pinned and provisioned on first need; development
  may explicitly set `RUNINATOR_RUST_TOOLCHAIN`. Native Rust still requires the platform C linker
  and build tools. Do not silently select ambient Python or an unpinned Rust compiler.

Verify focused runtime/sandbox/std tests and Clippy, plus affected worker/provider compilation.
Run the ignored container preparation test with Docker available. Preserve cancellation and timeout
error identities even when subprocess diagnostics are present.

- `InlineInvocation` normalizes verified `inline_code` exports; names never select implementations.
  `PreparationPlan` owns adapter staging and commands for all backends. `InvocationServices` owns
  process RPC within the selected boundary. Host entry points require trusted `AllowHost` policy.
  The runner protocol is internal and versioned independently of effect/event/result protocols.

- Keep profile-home, profile-environment, and credential precedence in one shared mapper for
  invocation and SDK processes. Nested container roots retain distinct workspace/artifact/profile
  mappings. Transfers stage complete replacements before touching existing workspace contents;
  reject symlink roots and preserve recovery files if replacement rollback fails.
