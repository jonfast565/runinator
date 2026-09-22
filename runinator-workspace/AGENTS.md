# Workspace integration

- `runinator-workspace` delegates storage algorithms to `runinator-workspace-storage`. It owns
  named-result encoding/resolution, local reconciliation/materialization, and ordinary archive
  projection; it does not publish cluster versions, own SQL, authorize, or implement transports.
- Apply server-issued limits with checked accounting. Preserve hard-link groups, sparse logical
  lengths, and safe relative symlinks. Never infer unchanged content from timestamps alone.
- Run `cargo test -p runinator-workspace` and storage tests; provider-directory changes also need
  worker integration coverage.
