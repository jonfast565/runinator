# Kubernetes package executor

This crate implements the shared `InvocationRuntime` using Kubernetes APIs. It does not scale
workers, settle effects, authorize control-plane resources, or add retries. Preparation plans,
SDK services, source adapters, and transfer formats belong to the shared package runtime.

- One invocation Job belongs to one effect attempt. Use no Job retries, deadlines, bounded output,
  non-root/read-only payloads, and invocation-private volumes without service-account tokens.
- Builders receive immutable source and SDK files only. Never stage invocation credentials into
  build contexts. Registry authentication belongs to the external build-control session.
- Use Kubernetes exec/port-forward APIs, never shell `kubectl`. Keep Job and policy construction
  pure and testable. Preserve engine idempotency and workspace fences on returned files.
- Recover Jobs only after verifying invocation identity, all isolation settings, and owned Pod UIDs;
  reject conflicting NetworkPolicies and admission mutations. Serialize staging and collection with
  the effect-attempt lease. API and registry operations share the invocation deadline/cancellation.
- Registry credentials stay on the configured origin (plus Docker Hub's official token endpoint);
  bound responses and verify manifest bytes against their immutable digest before readiness.
- Cache leases protect active preparation and invocation references. Publish a prepared receipt
  only after verifying the immutable image digest. Clean owned resources on every exit path.
- Live cluster tests require explicit operator authorization and go through `xtask`.

Verify `cargo test -p runinator-executor-kubernetes`, Clippy, and the worker's `kubernetes` feature.
