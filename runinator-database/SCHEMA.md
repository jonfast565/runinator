# Persistence schema invariants

The greenfield Runinator schema contains 107 application tables in each SQL dialect. The SQLite
schema tests pin that budget and the normalization rules below so derived storage cannot quietly
return.

## Consolidated ownership

- `workflow_runs` owns both run lifecycle data and the workflow VM execution-state payload.
- `organizations` owns its quota limits and quota metadata.
- `role_assignments` is the sole membership/role relation. Its candidate key is
  `(principal_kind, principal_id, scope_key, role)`; scope type and identifier are derived from the
  canonical `scope_key`.
- `package_aliases` identifies a code-package version through `version_id`; the human version
  string is derived from `package_versions`.
- `workflow_effects` derives its run through `continuation_id`, and effect output events derive both
  continuation and run through `effect_id`.
- `ingress_admissions` uses `org_scope` as its canonical optional-organization key, has exactly one
  typed target (`workflow_id` or `pipeline_id`), and enforces the target with a foreign key.
- `orchestration_bindings` derives organization, scope, correlation key, and pipeline from its
  admission. Correlation aliases derive generation from their binding.

## Important candidate keys

- ingress admission: `(org_scope, scope, correlation_key)`
- orchestration binding generation: `(admission_id, generation)`
- correlated pipeline run: `(orchestration_binding_id, execution_epoch)`
- workflow effect: `(continuation_id, sequence, attempt)` and `idempotency_key`
- workflow output event: `(effect_id, attempt)`

The removed legacy relations are `runs`, `run_chunks`, `run_artifacts`, `org_memberships`,
`team_members`, `org_quotas`, and `workflow_run_execution_states`.

## Code-package cutover

Migration `20261013000001` renames the six function-package relations and the ownership/grant
resource kind without replacing their UUIDs, versions, aliases, digests, or artifact locations.
`package_cutover_state` serializes the one-time executable-data upgrade across startup replicas.
After builtin source packages are installed and before dispatch starts, `PackageStore` migrates
graphs, immutable revisions, VM snapshots, continuations, effects, queued commands and broker
history in one transaction. Existing bindings keep their exact versions; old native provider
calls pin the installed baseline. Changed revisions receive a new contract digest, and child
revision pins update in dependency order. User inputs, outputs, metadata and artifact bytes retain
their original contents. This upgrade requires stopped writers and has no runtime compatibility
deserializers or native-provider fallback.
